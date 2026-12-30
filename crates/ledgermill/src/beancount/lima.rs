//! The seam to the two crates we build on: `beancount-parser-lima` (reads the text) and
//! `limabean-booking` (matches reductions to lots). Both are our forks, pinned by commit.
//!
//! Nothing outside this module names a type of either crate: they come in as text and plain
//! values and go out as the plain values of `plain.rs`. The parser gives `rust_decimal::Decimal`, the
//! booking crate computes with [`Figure`]; numbers cross the seam as `pydec::Num`.
//!
//! Only the booking algorithm is taken from the booking crate. Every figure that reaches the
//! output from a written figure (per-unit prices, interpolated amounts) is derived by `book.rs`;
//! what the crate works out it computes with the reference tool's arithmetic
//! (spec/beancount/numbers-and-interpolation.md).

use super::book::fewest_places;
use super::expr::Expressions;
use super::figure::Figure;
use super::plain::{
    BookFailure, Closing, Day, Fingerprint, IssueKind, Item, Lot, Method, ParseIssue, RawCost,
    RawPosting, RawPrice, RawTransaction, Read, Row, Written,
};
use super::pydec::Num as Number;
use super::tag_lines::{self, is_posting_line};
use super::text::{line_of, line_starts};
use crate::diagnostic::{BookingReason, EntryKind, MetadataScope, Pushed};
use crate::problem::Unsupported;
use beancount_parser_lima as parser;
use beancount_parser_lima::Report;
use foldhash::HashMap;
use limabean_booking as booking;
use limabean_booking::Number as _;
use std::cell::OnceCell;
use std::sync::Arc;

// ───────────── reading ─────────────

fn number(d: rust_decimal::Decimal) -> Number {
    Number::from_scaled_i128(d.mantissa(), d.scale())
}

/// The value of a number as the parser read it: a plain literal, a sign, a sum or a difference
/// (`1 + 2 EUR`, which the parser evaluates safely), or the placeholder of an expression that
/// `expr.rs` cut out and evaluated. `None` for a product or a quotient: those lines are cut out
/// first, so none comes this way, and the parser's own evaluation of one is never trusted.
fn evaluated(expr: &parser::Expr, found: &Expressions) -> Option<Number> {
    use parser::Expr as E;
    match expr {
        E::Value(d) => Some(
            found
                .value_of(d.mantissa(), d.scale())
                .unwrap_or_else(|| number(*d)),
        ),
        E::Neg(inner) => Some(evaluated(inner, found)?.negated()),
        E::Paren(inner) => evaluated(inner, found),
        E::Add(left, right) => Some(evaluated(left, found)?.add(&evaluated(right, found)?)),
        E::Sub(left, right) => Some(evaluated(left, found)?.sub(&evaluated(right, found)?)),
        E::Mul(..) | E::Div(..) => None,
    }
}

fn literal(value: &parser::ExprValue, found: &Expressions) -> Option<Number> {
    evaluated(value.expr(), found)
}

/// The parser's date type is not exported, so this reads it through a macro.
macro_rules! day {
    ($date:expr) => {{
        let d = $date.item();
        Day {
            year: d.year(),
            month: u8::from(d.month()),
            day: d.day(),
        }
    }};
}

/// The text of an account or a currency. `to_string` goes through `Display`, which is slow
/// for one copy of a string per posting.
fn owned(name: &impl AsRef<str>) -> String {
    name.as_ref().to_owned()
}

fn flag_char(flag: parser::Flag) -> char {
    match flag {
        parser::Flag::Asterisk => '*',
        parser::Flag::Exclamation => '!',
        parser::Flag::Ampersand => '&',
        parser::Flag::Hash => '#',
        parser::Flag::Question => '?',
        parser::Flag::Percent => '%',
        parser::Flag::Letter(letter) => letter.char(),
    }
}

fn method(booking: parser::Booking) -> Method {
    match booking {
        parser::Booking::Strict => Method::Strict,
        parser::Booking::StrictWithSize => Method::StrictWithSize,
        parser::Booking::None => Method::None,
        parser::Booking::Average => Method::Average,
        parser::Booking::Fifo => Method::Fifo,
        parser::Booking::Lifo => Method::Lifo,
        parser::Booking::Hifo => Method::Hifo,
    }
}

fn scoped(value: &parser::ScopedExprValue) -> (&parser::ExprValue, bool) {
    match value {
        parser::ScopedExprValue::PerUnit(v) => (v, false),
        parser::ScopedExprValue::Total(v) => (v, true),
    }
}

fn closing_marker(metadata: &parser::Metadata<'_>, found: &Expressions) -> Closing {
    use parser::{MetaValue as M, SimpleValue as S};
    let marked = metadata
        .key_values()
        .find(|(key, _)| key.item().as_ref() == "closing")
        .is_some_and(|(_, value)| match value.item() {
            M::Simple(S::Null | S::Link(_)) => false,
            M::Simple(S::Bool(value)) => *value,
            M::Simple(S::String(value)) => !value.is_empty(),
            M::Simple(S::Expr(value)) => literal(value, found).is_some_and(|n| !n.is_zero()),
            M::Amount(value) => literal(value.number().item(), found).is_some_and(|n| !n.is_zero()),
            M::Simple(S::Currency(_) | S::Account(_) | S::Tag(_) | S::Date(_)) => true,
        });
    if marked {
        Closing::Marked
    } else {
        Closing::Unmarked
    }
}

/// A posting, or the construct that makes it unreadable for now.
fn posting(
    p: &parser::Spanned<parser::Posting<'_>>,
    text: &str,
    starts: &[usize],
    found: &Expressions,
) -> Result<RawPosting, Unsupported> {
    let units = match p.amount() {
        Some(value) => Some(literal(value.item(), found).ok_or(Unsupported::NUMBER_EXPRESSION)?),
        None => None,
    };
    let cost = match p.cost_spec() {
        Some(spec) => {
            let spec = spec.item();
            let per_unit = match spec.per_unit() {
                Some(v) => Some(literal(v.item(), found).ok_or(Unsupported::NUMBER_EXPRESSION)?),
                None => None,
            };
            let total = match spec.total() {
                Some(v) => Some(literal(v.item(), found).ok_or(Unsupported::NUMBER_EXPRESSION)?),
                None => None,
            };
            Some(RawCost {
                per_unit,
                total,
                currency: spec.currency().map(|c| owned(c.item())),
                date: spec.date().map(|d| day!(d)),
                label: spec.label().map(|l| (*l.item()).to_string()),
                merge: spec.merge(),
            })
        }
        None => None,
    };
    // A price without a number does not say whether it is a total one, which only matters with
    // no units: the text does.
    let total_with_no_number =
        |at: usize| units.is_none() && text.get(at..).is_some_and(|price| price.starts_with("@@"));
    let price = match p.price_annotation() {
        None => None,
        Some(spec) => Some(match spec.item() {
            parser::PriceSpec::CurrencyAmount(s, currency) => {
                let (value, total) = scoped(s);
                RawPrice {
                    number: Some(literal(value, found).ok_or(Unsupported::NUMBER_EXPRESSION)?),
                    total,
                    currency: Some(owned(currency)),
                }
            }
            parser::PriceSpec::BareAmount(s) => {
                let (value, total) = scoped(s);
                RawPrice {
                    number: Some(literal(value, found).ok_or(Unsupported::NUMBER_EXPRESSION)?),
                    total,
                    currency: None,
                }
            }
            parser::PriceSpec::BareCurrency(currency) => RawPrice {
                number: None,
                total: total_with_no_number(spec.span().start),
                currency: Some(currency.to_string()),
            },
            parser::PriceSpec::Unspecified => RawPrice {
                number: None,
                total: total_with_no_number(spec.span().start),
                currency: None,
            },
        }),
    };
    let total_without_units = price
        .as_ref()
        .filter(|x| units.is_none() && x.total)
        .map(|x| {
            if x.number.as_ref().is_some_and(Number::is_negative) {
                Written::Negative
            } else {
                Written::NotNegative
            }
        });
    Ok(RawPosting {
        account: owned(p.account().item()),
        flag: p.flag().map(|f| flag_char(*f.item())),
        line: line_of(starts, p.span().start),
        units,
        currency: p.currency().map(|c| owned(c.item())),
        cost,
        price: price.filter(|_| total_without_units.is_none()),
        total_without_units,
        closing: closing_marker(p.metadata(), found),
    })
}

/// The name of a tag or metadata key as the reference prints it. The parser's span may cover the
/// whole pragma (`poptag #name`) or only the name.
fn bare(written: &str) -> String {
    let mut words = written.split_whitespace().peekable();
    if words
        .peek()
        .is_some_and(|w| w.starts_with("push") || w.starts_with("pop"))
    {
        words.next();
    }
    words
        .next()
        .unwrap_or("")
        .trim_start_matches('#')
        .trim_end_matches(':')
        .to_string()
}

/// Slice of the 0-based line `index` in `text`, using precomputed `starts` (without `\n`).
fn line_slice<'a>(text: &'a str, starts: &[usize], index: usize) -> Option<&'a str> {
    let start = *starts.get(index)?;
    let end = starts
        .get(index + 1)
        .map_or(text.len(), |next| next.saturating_sub(1));
    text.get(start..end)
}

/// For each line of a file, the header line of the entry it belongs to and whether a posting
/// stands between the two (so a metadata key there is a posting's). Built in one pass, as an
/// entry with thousands of errors would otherwise be walked back to its header for each of them.
struct Entries(Vec<(u32, bool)>);

impl Entries {
    fn new(text: &str, starts: &[usize]) -> Self {
        let mut header = None;
        let mut posting = false;
        let mut of = Vec::with_capacity(starts.len());
        for index in 0..starts.len() {
            let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
            of.push((header.unwrap_or(line), posting));
            let Some(here) = line_slice(text, starts, index) else {
                continue;
            };
            if here.starts_with([' ', '\t']) || here.trim().is_empty() {
                posting |= is_posting_line(here);
            } else {
                header = Some(line);
                posting = false;
            }
        }
        Self(of)
    }

    /// The header line of the entry `line` belongs to (its own line when none stands above it),
    /// and whether a posting stands between them.
    fn of(&self, line: u32) -> (u32, bool) {
        let at = usize::try_from(line).unwrap_or(1).saturating_sub(1);
        self.0.get(at).copied().unwrap_or((line, false))
    }
}

/// One parser error as the plain issue the rest of the code reports. `entries` is built the first
/// time a line has to be placed in its entry.
fn issue(
    reason: &str,
    span: parser::Span,
    text: &str,
    starts: &[usize],
    entries: &OnceCell<Entries>,
) -> ParseIssue {
    let line = line_of(starts, span.start);
    let written = text.get(span.start..span.end).unwrap_or("");
    let (kind, line) = if reason.starts_with("unknown account type") {
        (IssueKind::InvalidAccount(written.to_string()), line)
    } else if reason == "missing corresponding pushtag"
        || reason == "missing corresponding pushmeta"
    {
        let kind = if reason.ends_with("pushmeta") {
            Pushed::Metadata
        } else {
            Pushed::Tag
        };
        let name = bare(written);
        (IssueKind::PopWithoutPush { kind, name }, line)
    } else if reason == "missing corresponding poptag" || reason == "missing corresponding popmeta"
    {
        let kind = if reason.ends_with("popmeta") {
            Pushed::Metadata
        } else {
            Pushed::Tag
        };
        let name = bare(written);
        (IssueKind::PushNotPopped { kind, name }, 0)
    } else if let Some(key) = reason.strip_prefix("duplicate key ") {
        let (header, posting) = entries.get_or_init(|| Entries::new(text, starts)).of(line);
        let scope = if posting {
            MetadataScope::Posting
        } else {
            MetadataScope::Entry
        };
        (
            IssueKind::DuplicateMetadata {
                key: key.to_string(),
                scope,
            },
            header,
        )
    } else if reason.starts_with(r"found '\n'")
        && text
            .get(span.start..)
            .is_some_and(|rest| rest.contains('\n'))
    {
        // The reference's tokenizer reads the newline as a token that belongs to the next line,
        // so a directive cut short by it is reported there (even when that line is empty). The
        // parser also reports a newline at the end of a file with none (after a comment, or on a
        // lone line); there the error stays on the directive's own line, as in the reference.
        (IssueKind::Syntax, line.saturating_add(1))
    } else {
        (IssueKind::Syntax, line)
    };
    ParseIssue {
        line,
        reason: reason.to_string(),
        kind,
    }
}

/// The line of the entry that holds `line`: its own when it starts an entry, else the header above.
fn entry_start(text: &str, starts: &[usize], line: u32, entries: &OnceCell<Entries>) -> u32 {
    let index = usize::try_from(line).unwrap_or(1).saturating_sub(1);
    let starts_entry = line_slice(text, starts, index).is_some_and(|l| !l.starts_with([' ', '\t']));
    if starts_entry {
        line
    } else {
        entries
            .get_or_init(|| Entries::new(text, starts))
            .of(line)
            .0
    }
}

/// Whether an error of the parser is a syntax error in the reference too. The parser's own
/// checks (a booking method that does not exist, a cost given twice) are the reference's after
/// the parse, and so is a third string on a transaction (a note or an event takes two in the
/// grammar): those restart nothing.
fn is_syntax_in_reference(reason: &str, text: &str, starts: &[usize], span: parser::Span) -> bool {
    let line = usize::try_from(line_of(starts, span.start)).map_or(0, |l| l.saturating_sub(1));
    let before = starts
        .get(line)
        .and_then(|&s| text.get(s..span.start))
        .unwrap_or("");
    // A string right after the others in a header; after a tag or a link it is a syntax error.
    let third_string = reason.starts_with("found '\"")
        && before.trim_end().ends_with('"')
        && super::text::is_untagged_transaction_header(before);
    reason.starts_with("found ") && !third_string
}

/// The tags and the links of a directive, each as a sorted set of its text.
fn labels(metadata: &parser::Metadata<'_>) -> (Vec<String>, Vec<String>) {
    labels_with(metadata, &[])
}

/// [`labels`], and `lines`: the tags and links (with their `#` and `^`) of the lines of their own
/// that the parser did not see.
fn labels_with(metadata: &parser::Metadata<'_>, lines: &[&str]) -> (Vec<String>, Vec<String>) {
    let mut tags: Vec<String> = metadata.tags().map(|t| t.item().to_string()).collect();
    let mut links: Vec<String> = metadata.links().map(|l| l.item().to_string()).collect();
    for &label in lines {
        let set = if label.starts_with('#') {
            &mut tags
        } else {
            &mut links
        };
        set.push(label.to_string());
    }
    for set in [&mut tags, &mut links] {
        set.sort_unstable();
        set.dedup();
    }
    (tags, links)
}

/// A value of a `custom` directive as text: its kind is part of it, so `"1"` and `1` differ, and a
/// number keeps the places written.
fn meta_value(value: &parser::MetaValue<'_>, found: &Expressions) -> String {
    use parser::{MetaValue as M, SimpleValue as S};
    match value {
        M::Simple(S::Expr(e)) => {
            literal(e, found).map_or_else(|| format!("{e:?}"), |number| format!("number {number}"))
        }
        M::Amount(a) => format!(
            "amount {:?} {}",
            literal(a.number().item(), found).map(|n| n.to_string()),
            a.currency().item()
        ),
        other => other.to_string(),
    }
}

/// How many strings a transaction header has, from the text that starts at it: the parser reads an
/// empty payee or narration as none, but `"" "x"` and `"x"` are different entries
/// (spec/beancount/noduplicates.md).
fn written_strings(text: &str) -> usize {
    let mut rest = text;
    let mut count = 0;
    while let Some(at) = rest.find(['"', '\n', ';']) {
        let Some(found) = rest.get(at..) else { break };
        if !found.starts_with('"') {
            break;
        }
        let Some((_, after)) = found.get(1..).and_then(super::text::string_at) else {
            break;
        };
        count += 1;
        rest = after;
    }
    count
}

/// What a plugin that compares entries needs of a directive that is not a transaction or a
/// `price`: `pushed` is the item the directive was read into, for the kinds that have one. The
/// metadata is left out, tags and links are sets, a number is as written
/// (spec/beancount/noduplicates.md).
fn fingerprint(
    directive: &parser::Directive<'_>,
    line: u32,
    pushed: Option<&Item>,
    found: &Expressions,
) -> Option<Fingerprint> {
    use parser::DirectiveVariant as V;
    let (kind, mut fields): (EntryKind, Vec<String>) = match (directive.variant(), pushed) {
        (V::Event(e), _) => (
            EntryKind::Event,
            vec![
                e.event_type().item().to_string(),
                e.description().item().to_string(),
            ],
        ),
        (V::Query(q), _) => (
            EntryKind::Query,
            vec![q.name().item().to_string(), q.content().item().to_string()],
        ),
        (V::Custom(c), _) => {
            let mut fields = vec![c.type_().item().to_string()];
            fields.extend(c.values().map(|v| meta_value(v.item(), found)));
            (EntryKind::Custom, fields)
        }
        (V::Note(n), _) => (
            EntryKind::Note,
            vec![
                n.account().item().to_string(),
                n.comment().item().to_string(),
            ],
        ),
        (V::Document(d), _) => (
            EntryKind::Document,
            vec![d.account().item().to_string(), d.path().item().to_string()],
        ),
        (
            _,
            Some(Item::Open {
                account,
                currencies,
                method,
                ..
            }),
        ) => {
            let mut currencies = currencies.clone();
            currencies.sort_unstable();
            currencies.dedup();
            (
                EntryKind::Open,
                vec![account.clone(), format!("{currencies:?} {method:?}")],
            )
        }
        (_, Some(Item::Close { account, .. })) => (EntryKind::Close, vec![account.clone()]),
        (_, Some(Item::Commodity { currency, .. })) => {
            (EntryKind::Commodity, vec![currency.clone()])
        }
        (
            _,
            Some(Item::Pad {
                account, source, ..
            }),
        ) => (EntryKind::Pad, vec![account.clone(), source.clone()]),
        (
            _,
            Some(Item::Balance {
                account,
                expected,
                tolerance,
                currency,
                ..
            }),
        ) => (
            EntryKind::Balance,
            super::noduplicates::balance_fields(account, expected, tolerance.as_ref(), currency),
        ),
        _ => return None,
    };
    // Only these three kinds carry tags and links: a tag a `pushtag` gives to the others is not theirs.
    if matches!(kind, EntryKind::Note | EntryKind::Document) {
        fields.push(format!("{:?}", labels(directive.metadata())));
    }
    Some(Fingerprint {
        date: day!(directive.date()),
        line,
        kind,
        key: super::noduplicates::key(kind, &fields),
    })
}

/// What is said of the postings of a file that does not read, on the lines no other error is
/// on: the reference reports it with the parser's errors, in file order (the postings of a file
/// that reads are looked at after, `book::said_on_reading`).
fn said_in_the_text(text: &str, taken: &foldhash::HashSet<u32>) -> Vec<ParseIssue> {
    super::text::said_on_reading_lines(text)
        .into_iter()
        .filter(|(line, _)| !taken.contains(line))
        .map(|(line, reason)| ParseIssue {
            line,
            reason: String::new(),
            kind: IssueKind::Booking(reason),
        })
        .collect()
}

// The pinned parser does not export its token enum. Obtain its Include variant from the same
// lexer the source constructor uses, so a metadata key (`include:`) is not mistaken for one.
fn remaining_includes(text: &str, starts: &[usize]) -> Vec<ParseIssue> {
    if !text.contains("include") {
        return Vec::new();
    }
    let keyword = parser::lex_with_source(Default::default(), "include");
    let mut issues: Vec<_> = parser::lex_with_source(Default::default(), text)
        .into_iter()
        .filter(|(token, span)| {
            text.get(span.start..span.end) == Some("include")
                && keyword.first().is_none_or(|(include, _)| token == include)
        })
        .map(|(_, span)| ParseIssue {
            line: line_of(starts, span.start),
            reason: "include must be a top-level directive with one quoted path".into(),
            kind: IssueKind::Syntax,
        })
        .collect();
    issues.dedup_by_key(|issue| issue.line);
    issues
}

// Lima accepts a link here. Scan before using its parse result so the error is not lost when
// Lima rejects a later line, and skip occurrences inside quoted text.
fn closing_link_lines(text: &str) -> Vec<u32> {
    use super::text::{LineKind, entry_lines, is_label_char};

    if !text.contains("closing:") || !text.contains('^') {
        return Vec::new();
    }
    entry_lines(text)
        .filter(|line| line.kind == LineKind::Indented)
        .filter_map(|line| {
            let value = line
                .body
                .trim_start()
                .strip_prefix("closing:")?
                .trim_start();
            let first = value.strip_prefix('^')?.chars().next()?;
            is_label_char(first).then_some(line.number)
        })
        .collect()
}

/// Read one file after its recognised includes have been resolved.
/// `fingerprints` asks for what a plugin that compares entries needs.
pub(super) fn read(
    text: &str,
    scan: &super::text::Prescan<'_>,
    fingerprints: bool,
    leafonly: bool,
) -> Result<Read, Vec<ParseIssue>> {
    // Offsets from the parser refer to the rewritten text, so lines are counted in it too.
    let rewritten = super::text::normalize(text, &scan.includes);
    let (normalized, found, negative_tolerance) = (
        rewritten.text,
        rewritten.expressions,
        rewritten.negative_tolerance,
    );
    let starts = line_starts(&normalized);
    // The source constructor can follow any Include token, even in otherwise invalid syntax.
    let includes = remaining_includes(&normalized, &starts);
    if !includes.is_empty() {
        return Err(includes);
    }
    let entries = OnceCell::new();
    let sources = parser::BeancountSources::from(normalized.as_str());
    let reader = parser::BeancountParser::new(&sources);
    let parsed = reader.parse();
    let glued = super::text::glued_currency_errors(text);
    let closing_links = closing_link_lines(text);
    // The reference counts quiet tokens from each of its syntax errors, so the stray lines depend
    // on where the other errors are.
    let mut restarts: Vec<u32> = found
        .syntax
        .iter()
        .chain(&glued)
        .chain(&closing_links)
        .copied()
        .collect();
    // Each error with the line of its token, which is not always the line it is reported on (a
    // directive cut short is reported on the next one).
    let mut from_parser: Vec<(u32, ParseIssue)> = Vec::new();
    if let Err(failure) = &parsed {
        for e in &failure.errors {
            let at = line_of(&starts, e.span().start);
            if is_syntax_in_reference(e.reason(), &normalized, &starts, e.span()) {
                restarts.push(at);
            }
            from_parser.push((
                at,
                issue(e.reason(), e.span(), &normalized, &starts, &entries),
            ));
        }
    }
    restarts.sort_unstable();
    restarts.dedup();
    // Tags and links on lines of their own. The reference says nothing of a misplaced line in an
    // entry it dropped for a syntax error; one under a directive is a syntax error itself.
    let tag_lines = tag_lines::scan(text);
    let quiet = |m: &tag_lines::Misplaced| {
        restarts
            .iter()
            .any(|line| (m.first..=m.last).contains(line))
    };
    let issue_of = |m: &tag_lines::Misplaced, reason: &str| ParseIssue {
        line: m.line,
        reason: reason.into(),
        kind: IssueKind::Syntax,
    };
    // The transaction is kept without the late tags: these errors do not stop the read.
    let late: Vec<ParseIssue> = tag_lines
        .late
        .iter()
        .filter(|m| !quiet(m))
        .map(|m| issue_of(m, "tags or links after the first posting"))
        .collect();
    let under_directive: Vec<&tag_lines::Misplaced> = tag_lines
        .under_directive
        .iter()
        .filter(|m| !quiet(m))
        .collect();
    let tag_errors: Vec<ParseIssue> = under_directive
        .iter()
        .map(|m| issue_of(m, "tags or links under a directive that takes none"))
        .collect();
    restarts.extend(under_directive.iter().map(|m| m.line));
    restarts.sort_unstable();
    restarts.dedup();
    // Lines the parser reads but the reference does not, found in the text; they join the parser's
    // errors below so the first one is the first in the file, whichever found it.
    let stray = super::text::stray_indent_errors(text, &restarts);
    let mut margin: Vec<ParseIssue> = stray
        .margin
        .iter()
        .map(|&line| ParseIssue {
            line,
            reason: "a lone `*`, `#`, `!`, `&`, `?`, `%` or `:`, or a tag, at the margin".into(),
            kind: IssueKind::Syntax,
        })
        .chain(glued.iter().map(|&line| ParseIssue {
            line,
            reason: "a one-letter currency glued to the next character".into(),
            kind: IssueKind::Syntax,
        }))
        .collect();
    margin.sort_by_key(|i| i.line);
    let stray_silent: foldhash::HashSet<u32> = stray.silent.iter().copied().collect();
    let stray_reported: foldhash::HashSet<u32> = stray
        .reported
        .iter()
        .chain(&stray.margin)
        .copied()
        .collect();
    // The reference drops a stray line (or a lone margin character) whole: on one after the first
    // of its run it says nothing, and on the first only the stray error, not what is read there.
    let scanned: Vec<ParseIssue> = found
        .syntax
        .iter()
        .map(|&line| (line, "an arithmetic expression that is not one"))
        .chain(
            closing_links
                .into_iter()
                .map(|line| (line, "a link is not a closing metadata value")),
        )
        .filter(|(line, _)| !stray_silent.contains(line) && !stray_reported.contains(line))
        .map(|(line, reason)| ParseIssue {
            line,
            reason: reason.into(),
            kind: IssueKind::Syntax,
        })
        .chain(stray.reported.iter().map(|&line| ParseIssue {
            line,
            reason: "an indented line after a blank line or a comment".into(),
            kind: IssueKind::Syntax,
        }))
        .chain(scan.bad_root_names.iter().map(|&line| ParseIssue {
            line,
            reason: "the value of a name_* option is not an account root name".into(),
            kind: IssueKind::Syntax,
        }))
        .chain(tag_errors)
        .collect();
    let success = match parsed {
        Ok(success) if margin.is_empty() && scanned.is_empty() => success,
        Ok(_) => {
            margin.extend(scanned);
            margin.extend(late);
            // A quiet stray line is dropped whole: nothing is reported on it.
            let taken: foldhash::HashSet<u32> = margin
                .iter()
                .map(|i| i.line)
                .chain(stray_silent.iter().copied())
                .collect();
            margin.extend(said_in_the_text(text, &taken));
            margin.sort_by_key(|i| i.line);
            return Err(margin);
        }
        Err(_) => {
            // The text scans name the line's error better than the parser does: one error per line.
            let margin_lines: foldhash::HashSet<u32> = margin.iter().map(|i| i.line).collect();
            // By the line of the token: a directive cut short is reported on the next line, which
            // may be a quiet one, and the error is still its own.
            let mut issues: Vec<ParseIssue> = from_parser
                .into_iter()
                .filter(|(at, i)| {
                    !(margin_lines.contains(at) && matches!(i.kind, IssueKind::Syntax))
                })
                .filter(|(at, i)| {
                    !(stray_silent.contains(at)
                        || (stray_reported.contains(at) && !matches!(i.kind, IssueKind::Syntax)))
                })
                .map(|(_, i)| i)
                .collect();
            // The parser may have objected to the same line (`2 ^ 3`): one error per line.
            let seen: foldhash::HashSet<u32> = issues.iter().map(|i| i.line).collect();
            issues.extend(margin);
            issues.extend(scanned.into_iter().filter(|i| !seen.contains(&i.line)));
            issues.extend(late);
            let taken: foldhash::HashSet<u32> = issues
                .iter()
                .map(|i| i.line)
                .chain(stray_silent.iter().copied())
                .collect();
            issues.extend(said_in_the_text(text, &taken));
            // The reference reports in file order, and the pushes left open last, after the file:
            // tags before metadata.
            issues.sort_by_key(|i| match i.kind {
                IssueKind::PushNotPopped { kind, .. } => (true, 0, kind),
                _ => (false, i.line, Pushed::Tag),
            });
            return Err(issues);
        }
    };
    let default_method = success
        .options
        .booking_method()
        .map_or(Method::Strict, |m| method(*m.item()));
    let mut items = Vec::new();
    let mut left_out = Vec::new();
    let mut prints = Vec::new();
    let mut custom_accounts = Vec::new();
    // An entry with a division by zero is left out; the others are read.
    // Each with the first line that fails: the reference reads a dropped transaction down to it.
    let mut dropped: foldhash::HashMap<u32, u32> = foldhash::HashMap::default();
    for &line in &found.zero_division {
        let first = dropped
            .entry(entry_start(&normalized, &starts, line, &entries))
            .or_insert(line);
        *first = (*first).min(line);
    }
    let mut errors: Vec<ParseIssue> = found
        .zero_division
        .iter()
        .map(|&line| ParseIssue {
            line,
            reason: "division by zero".into(),
            kind: IssueKind::DivisionByZero,
        })
        .chain(late)
        .collect();
    items.extend(found.unsupported.iter().map(|&line| Item::Refused {
        line,
        construct: Unsupported::NUMBER_EXPRESSION,
    }));
    // By value: each directive is freed once converted, so the parse result and the items are
    // never both whole in memory (that was the peak on a big ledger).
    for directive in success.directives {
        let line = line_of(&starts, directive.span().start);
        if let Some(&failing) = dropped.get(&line) {
            // Left out of the ledger, but still a posting, a `balance` or a `price` to `format`.
            match directive.variant() {
                parser::DirectiveVariant::Transaction(t) => {
                    left_out.extend(t.postings().map(|p| line_of(&starts, p.span().start)));
                    // What is said of the postings above the failing line is reported, not of
                    // those below (spec/beancount/number-expressions.md).
                    errors.extend(
                        t.postings()
                            .filter_map(|p| posting(p, &normalized, &starts, &found).ok())
                            .filter(|p| p.line < failing)
                            .flat_map(|p| {
                                super::book::said_on_reading(&p).map(move |reason| ParseIssue {
                                    line: p.line,
                                    reason: String::new(),
                                    kind: IssueKind::Booking(reason),
                                })
                            }),
                    );
                }
                parser::DirectiveVariant::Balance(_) | parser::DirectiveVariant::Price(_) => {
                    left_out.push(line);
                }
                _ => {}
            }
            continue;
        }
        let before = items.len();
        match directive.variant() {
            parser::DirectiveVariant::Transaction(t) => {
                let mut postings = Vec::new();
                let mut refused = None;
                for p in t.postings() {
                    match posting(p, &normalized, &starts, &found) {
                        Ok(p) => postings.push(p),
                        Err(construct) => {
                            refused = Some(construct);
                            break;
                        }
                    }
                }
                if let Some(construct) = refused {
                    items.push(Item::Refused { line, construct });
                    continue;
                }
                let (header_strings, (tags, links)) = if fingerprints {
                    (
                        normalized
                            .get(directive.span().start..)
                            .map_or(0, written_strings),
                        labels_with(
                            directive.metadata(),
                            tag_lines.joined.get(&line).map_or(&[][..], Vec::as_slice),
                        ),
                    )
                } else {
                    (0, (Vec::new(), Vec::new()))
                };
                items.push(Item::Transaction(RawTransaction {
                    date: day!(directive.date()),
                    line,
                    flag: flag_char(*t.flag().item()),
                    payee: t.payee().map(|s| (*s.item()).to_string()),
                    narration: t.narration().map(|s| (*s.item()).to_string()),
                    header_strings,
                    tags,
                    links,
                    postings,
                }));
            }
            parser::DirectiveVariant::Open(open) => items.push(Item::Open {
                date: day!(directive.date()),
                line,
                account: open.account().item().to_string(),
                currencies: open.currencies().map(|c| c.item().to_string()).collect(),
                method: open.booking().map(|b| method(*b.item())),
            }),
            parser::DirectiveVariant::Close(close) => items.push(Item::Close {
                date: day!(directive.date()),
                line,
                account: close.account().item().to_string(),
            }),
            parser::DirectiveVariant::Commodity(commodity) => items.push(Item::Commodity {
                date: day!(directive.date()),
                line,
                currency: commodity.currency().item().to_string(),
            }),
            parser::DirectiveVariant::Price(price) => {
                let amount = price.amount().item();
                match literal(amount.number().item(), &found) {
                    Some(number) => items.push(Item::Price {
                        date: day!(directive.date()),
                        line,
                        currency: price.currency().item().to_string(),
                        number,
                        quote: amount.currency().item().to_string(),
                    }),
                    None => items.push(Item::Refused {
                        line,
                        construct: Unsupported::NUMBER_EXPRESSION,
                    }),
                }
            }
            parser::DirectiveVariant::Note(note) => items.push(Item::Note {
                date: day!(directive.date()),
                line,
                account: note.account().item().to_string(),
            }),
            parser::DirectiveVariant::Document(document) => items.push(Item::Document {
                date: day!(directive.date()),
                line,
                account: document.account().item().to_string(),
            }),
            parser::DirectiveVariant::Pad(pad) => items.push(Item::Pad {
                date: day!(directive.date()),
                line,
                account: pad.account().item().to_string(),
                source: pad.source().item().to_string(),
            }),
            parser::DirectiveVariant::Balance(balance) => {
                let atol = balance.atol().item();
                let amount = atol.amount().item();
                match literal(amount.number().item(), &found) {
                    Some(expected) => items.push(Item::Balance {
                        date: day!(directive.date()),
                        line,
                        account: balance.account().item().to_string(),
                        expected,
                        tolerance: atol.tolerance().map(|t| {
                            let d = *t.item();
                            // An expression carries its sign in its value.
                            if let Some(value) = found.value_of(d.mantissa(), d.scale()) {
                                value
                            } else if negative_tolerance.contains(&line) {
                                number(d).negated()
                            } else {
                                number(d)
                            }
                        }),
                        currency: amount.currency().item().to_string(),
                    }),
                    None => items.push(Item::Refused {
                        line,
                        construct: Unsupported::NUMBER_EXPRESSION,
                    }),
                }
            }
            parser::DirectiveVariant::Custom(custom) if leafonly => {
                custom_accounts.extend(custom.values().filter_map(|value| match value.item() {
                    parser::MetaValue::Simple(parser::SimpleValue::Account(account)) => {
                        Some(account.to_string())
                    }
                    _ => None,
                }));
            }
            // These do not change what transactions and postings report.
            _ => {}
        }
        if fingerprints {
            prints.extend(fingerprint(&directive, line, items.get(before), &found));
        }
    }
    Ok(Read {
        items,
        default_method,
        errors,
        left_out,
        fingerprints: prints,
        custom_accounts,
    })
}

// ───────────── booking ─────────────

/// One posting handed to the booking algorithm, what it leaves out still open. The numbers are
/// per unit.
#[derive(Debug, Clone)]
pub(super) struct Feed {
    pub account: String,
    pub units: Option<Number>,
    pub currency: Option<String>,
    pub cost: Option<FeedCost>,
    pub price: Option<FeedPrice>,
    /// Why the posting is refused, if booking finds no error of the journal's own.
    pub refused: Option<Unsupported>,
    /// Added for one currency of an elided posting.
    pub stands_in: bool,
}

#[derive(Debug, Clone)]
pub(super) struct FeedPrice {
    pub per_unit: Option<Number>,
    pub currency: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct FeedCost {
    pub per_unit: Option<Number>,
    pub currency: Option<String>,
    pub date: Option<Day>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Types;

impl booking::BookingTypes for Types {
    type Account = Arc<str>;
    type Date = Day;
    type Currency = Arc<str>;
    type Number = Figure;
    type Label = Arc<str>;
}

#[derive(Debug, Clone)]
struct PostingIn {
    account: Arc<str>,
    units: Option<Figure>,
    currency: Option<Arc<str>>,
    cost: Option<CostIn>,
    price: Option<PriceIn>,
    stands_in: bool,
}

#[derive(Debug, Clone)]
struct CostIn {
    per_unit: Option<Figure>,
    currency: Option<Arc<str>>,
    date: Option<Day>,
    label: Option<Arc<str>>,
}

#[derive(Debug, Clone)]
struct PriceIn {
    per_unit: Option<Figure>,
    currency: Option<Arc<str>>,
}

impl booking::PostingSpec for PostingIn {
    type Types = Types;
    type CostSpec = CostIn;
    type PriceSpec = PriceIn;

    fn account(&self) -> Arc<str> {
        self.account.clone()
    }

    fn units(&self) -> Option<Figure> {
        self.units
    }

    fn currency(&self) -> Option<Arc<str>> {
        self.currency.clone()
    }

    fn cost(&self) -> Option<&CostIn> {
        self.cost.as_ref()
    }

    fn price(&self) -> Option<&PriceIn> {
        self.price.as_ref()
    }

    fn stands_in_for_auto(&self) -> bool {
        self.stands_in
    }
}

impl booking::CostSpec for CostIn {
    type Types = Types;

    fn date(&self) -> Option<Day> {
        self.date
    }

    fn per_unit(&self) -> Option<Figure> {
        self.per_unit
    }

    fn total(&self) -> Option<Figure> {
        None
    }

    fn currency(&self) -> Option<Arc<str>> {
        self.currency.clone()
    }

    fn label(&self) -> Option<Arc<str>> {
        self.label.clone()
    }

    fn merge(&self) -> bool {
        false
    }
}

impl booking::PriceSpec for PriceIn {
    type Types = Types;

    fn per_unit(&self) -> Option<Figure> {
        self.per_unit
    }

    fn total(&self) -> Option<Figure> {
        None
    }

    fn currency(&self) -> Option<Arc<str>> {
        self.currency.clone()
    }
}

/// What the booking crate asks of the reference tool's arithmetic, beyond that of [`Figure`]. Its
/// default tolerance is half of the last place written, and none where no place is written; the
/// crate uses it for the figures it works out, and `book.rs` judges the balance itself.
#[derive(Debug, Clone)]
struct Reference<'a> {
    /// The places units left out of each commodity are rounded to.
    places: HashMap<&'a str, u32>,
}

impl booking::Tolerance for Reference<'_> {
    type Types = Types;

    /// The product as it is: the crate would round it to the places of the units.
    fn weight(&self, units: Figure, per_unit: Figure) -> Option<Figure> {
        units.checked_mul(per_unit)
    }

    fn units_left_out(
        &self,
        weight: Figure,
        per_unit: Figure,
        currency: Option<&Arc<str>>,
    ) -> Option<Figure> {
        let units = weight.checked_div(per_unit)?;
        match currency.and_then(|c| self.places.get(&**c)) {
            Some(&places) => units.rounded_to(places),
            None => Some(units),
        }
    }

    fn inferred_tolerance_default(&self, _currency: &Arc<str>) -> Option<Figure> {
        None
    }

    fn inferred_tolerance_multiplier(&self) -> Option<Figure> {
        Some(Figure::new(5, 1))
    }
}

fn failure(error: &booking::BookingError) -> BookFailure {
    use booking::{BookingError as E, PostingBookingError as P, TransactionBookingError as T};
    match error {
        E::Transaction(T::UnsupportedBookingMethod(..)) => {
            BookFailure::Booking(BookingReason::UnsupportedBookingMethod)
        }
        E::Transaction(T::Unbalanced(_)) => BookFailure::Booking(BookingReason::Unbalanced),
        E::Transaction(T::CannotDetermineCurrencyForBalancing) => {
            BookFailure::Booking(BookingReason::CannotDetermineCurrency)
        }
        E::Transaction(T::AutoPostMultipleBuckets(currencies)) => {
            BookFailure::SeveralCurrencies(currencies.clone())
        }
        // The reference has no limit here; a figure the booking code cannot hold is refused as
        // `number-too-precise`, like the result of arithmetic that needs too many digits
        // (spec/beancount/refused.md). `number-too-large` is for a written number of more than 22
        // characters, which this is not: each figure here was accepted.
        E::Transaction(T::Overflow) => BookFailure::TooPrecise,
        // Matching a reduction against the lots is reported at the transaction.
        E::Posting(_, P::AmbiguousMatches) => {
            BookFailure::Booking(BookingReason::AmbiguousLotMatch)
        }
        E::Posting(_, P::MultipleCostCurrenciesMatch) => {
            BookFailure::Booking(BookingReason::SeveralCostCurrenciesMatch)
        }
        E::Posting(_, P::NotEnoughLotsToReduce) => {
            BookFailure::Booking(BookingReason::NotEnoughLots)
        }
        E::Posting(_, P::NoPositionMatches) => BookFailure::Booking(BookingReason::NoMatchingLot),
        // Probed (spec/beancount/check-errors.md): these are reported at their posting.
        E::Posting(at, P::AmbiguousAutoPost) => {
            BookFailure::OnPosting(BookingReason::AmbiguousAutoPosting, *at)
        }
        E::Posting(at, P::CannotInferCurrency) => {
            BookFailure::OnPosting(BookingReason::CannotInferCurrency, *at)
        }
        E::Posting(at, P::InferredNegativeCostPerUnit) => {
            BookFailure::OnPosting(BookingReason::NegativeCost, *at)
        }
        E::Posting(at, P::InferredNegativePricePerUnit) => {
            BookFailure::OnPosting(BookingReason::NegativePrice, *at)
        }
        // No probe journal produces these (ordinary shapes are caught earlier, the others make the
        // reference crash), so they keep the transaction's line rather than a guess.
        E::Posting(_, P::CannotInferUnits) => BookFailure::Booking(BookingReason::CannotInferUnits),
        // Nothing says which currency group it is in: the reference fails to categorize it.
        E::Posting(at, P::CannotInferAnything) => {
            BookFailure::OnPosting(BookingReason::CannotInferCurrency, *at)
        }
        E::Posting(at, P::TooManyMissingNumbers) => {
            BookFailure::OnPosting(BookingReason::TooManyMissingNumbers, *at)
        }
        E::Posting(_, P::CannotInferPricePerUnit | P::CannotInferPrice) => {
            BookFailure::Booking(BookingReason::CannotInferPrice)
        }
        E::Posting(_, P::CannotInferPriceCurrency) => {
            BookFailure::Booking(BookingReason::CannotInferPriceCurrency)
        }
    }
}

/// The rows of a booked transaction, and the currencies of its groups in the order they were
/// booked: the order the reference lists the postings in. A group may have no row.
pub(super) struct Rows {
    pub rows: Vec<Row>,
    pub currencies: Vec<String>,
}

/// What each account holds, from the transactions booked so far.
pub(super) struct Books {
    inventory: HashMap<Arc<str>, booking::Positions<Types>>,
    methods: HashMap<String, Method>,
    default: Method,
}

fn booking_method(m: Method) -> Option<booking::Booking> {
    Some(match m {
        Method::Strict => booking::Booking::Strict,
        Method::StrictWithSize => booking::Booking::StrictWithSize,
        Method::None => booking::Booking::None,
        Method::Fifo => booking::Booking::Fifo,
        Method::Lifo => booking::Booking::Lifo,
        Method::Hifo => booking::Booking::Hifo,
        // The crate does not implement it (its code stops with `todo!`): never hand it over.
        Method::Average => return None,
    })
}

impl Books {
    pub(super) fn new(methods: HashMap<String, Method>, default: Method) -> Books {
        Books {
            inventory: HashMap::default(),
            methods,
            default,
        }
    }

    fn method_of(&self, account: &str) -> Method {
        self.methods.get(account).copied().unwrap_or(self.default)
    }

    /// Whether the account books by AVERAGE, which `book` refuses before anything else.
    pub(super) fn averages(&self, account: &str) -> bool {
        self.method_of(account) == Method::Average
    }

    /// Book the postings of a transaction that has no cost and no price, without the booking
    /// crate: every posting has its units and currency, except for at most one that has nothing
    /// and then every other posting is in one currency. The crate would give each posting as
    /// written (the elided one takes the currency of the others and what is left to balance, or
    /// nothing when that is within half the finest place written), and add the units to what each
    /// account holds; this does the same. `None` when the transaction is not of that shape or
    /// the crate would refuse a number, and the crate then takes it.
    pub(super) fn book_plain(&mut self, postings: &[RawPosting]) -> Option<Rows> {
        let mut elided = None;
        let mut first: Option<&str> = None;
        let mut several = false;
        // Every number as the crate would be given it: nothing is changed before all are known.
        let mut units = Vec::with_capacity(postings.len());
        let mut sum = Figure::zero();
        // The finest place written, which sets what is too small to leave over.
        let mut places: Option<u32> = None;
        for (i, p) in postings.iter().enumerate() {
            if p.cost.is_some() || p.price.is_some() || self.averages(&p.account) {
                return None;
            }
            match (&p.units, &p.currency) {
                (Some(written), Some(own)) => {
                    let d = Figure::of(written)?;
                    sum = sum.checked_add(d)?;
                    if d.scale() > 0 {
                        places = Some(places.map_or(d.scale(), |finest| finest.min(d.scale())));
                    }
                    units.push(d);
                    match first {
                        Some(other) if other != own => several = true,
                        _ => first = Some(own),
                    }
                }
                (None, None) if elided.is_none() => {
                    elided = Some(i);
                    units.push(Figure::zero());
                }
                _ => return None,
            }
        }
        if let Some(at) = elided {
            // The elided posting needs one currency to take, from at least one other posting.
            if several || first.is_none() {
                return None;
            }
            let beyond = match places {
                Some(places) => sum.abs() >= Figure::new(5, places.checked_add(1)?),
                None => sum != Figure::zero(),
            };
            let left = if beyond { -sum } else { Figure::zero() };
            *units.get_mut(at)? = left;
        }
        let mut rows = Vec::with_capacity(postings.len());
        // Added to copies, so that a sum that overflows leaves the inventory as it was, for the
        // crate to report.
        let mut staged: HashMap<&str, booking::Positions<Types>> = HashMap::default();
        for (origin, (p, units)) in postings.iter().zip(units).enumerate() {
            let own = p.currency.as_deref().or(first).unwrap_or_default();
            let method =
                booking_method(self.method_of(&p.account)).unwrap_or(booking::Booking::Strict);
            let positions = staged.entry(p.account.as_str()).or_insert_with(|| {
                self.inventory
                    .get(p.account.as_str())
                    .cloned()
                    .unwrap_or_default()
            });
            // The currency is shared with the position that holds it, when there is one.
            let shared = positions
                .iter()
                .find(|held| &*held.currency == own)
                .map(|held| held.currency.clone());
            positions
                .accumulate(
                    units,
                    shared.unwrap_or_else(|| Arc::from(own)),
                    None,
                    method,
                )
                .ok()?;
            rows.push(Row {
                origin,
                units: p.units.clone().unwrap_or_else(|| units.num()),
                currency: own.to_string(),
                lot: None,
                price: None,
            });
        }
        for (account, positions) in staged {
            self.inventory.insert(Arc::from(account), positions);
        }
        // Without a cost or a price the groups are the currencies, in the order written; an
        // elided posting takes the only one there is.
        let mut currencies: Vec<String> = Vec::new();
        for currency in postings.iter().filter_map(|p| p.currency.as_ref()) {
            if !currencies.contains(currency) {
                currencies.push(currency.clone());
            }
        }
        Some(Rows { rows, currencies })
    }

    /// Book one transaction's postings; on success the inventory moves on.
    pub(super) fn book(&mut self, date: Day, feed: &[Feed]) -> Result<Rows, BookFailure> {
        // Refuse AVERAGE here, before any call that could reach the crate's `todo!`.
        if let Some(f) = feed.iter().find(|f| self.averages(&f.account)) {
            return Err(BookFailure::Average(f.account.clone()));
        }
        let postings: Vec<PostingIn> = feed
            .iter()
            .map(to_posting)
            .collect::<Option<_>>()
            .ok_or(BookFailure::TooPrecise)?;
        let refs: Vec<&PostingIn> = postings.iter().collect();
        let inventory = &self.inventory;
        let lookup = |account: Arc<str>| inventory.get(&account);
        let method = |account: Arc<str>| {
            booking_method(self.method_of(&account)).unwrap_or(booking::Booking::Strict)
        };
        // Not `booking::book`, which refuses an unbalanced transaction: `book.rs` decides what is
        // unbalanced, and such a transaction is still listed and reported (balancing.md).
        let reference = Reference {
            places: fewest_places(
                feed.iter()
                    .map(|f| (f.units.as_ref(), f.currency.as_deref())),
            ),
        };
        let booking::BookingsAndResiduals {
            bookings: booked,
            reducing,
            currencies,
            ..
        } = booking::book_with_residuals(date, &refs, &reference, lookup, method).map_err(|e| {
            use booking::{BookingError as E, PostingBookingError as P};
            // No price can be worked out for no units: the failure is the refusal's own.
            match e {
                E::Posting(at, P::CannotInferPricePerUnit) => feed
                    .get(at)
                    .and_then(|f| f.refused)
                    .map_or_else(|| failure(&e), BookFailure::Unsupported),
                e => failure(&e),
            }
        })?;
        if let Some(refused) = feed.iter().find_map(|f| f.refused) {
            return Err(BookFailure::Unsupported(refused));
        }
        let mut rows = Vec::new();
        for (origin, p) in booked.interpolated_postings.iter().enumerate() {
            let units_currency = p.currency.to_string();
            let fed = feed.get(origin);
            // Units left out with nothing left for them: at a price no row, as at a cost, where
            // booking gives no lot for them.
            if p.price.is_none()
                && p.units.sign().is_none()
                && fed.is_some_and(|f| f.units.is_none() && f.price.is_some())
            {
                continue;
            }
            // A price as written, its missing parts as booking worked them out.
            let price = fed.and_then(|f| f.price.as_ref()).and_then(|written| {
                let worked_out = p.price.as_ref();
                let per_unit = match &written.per_unit {
                    Some(number) => number.clone(),
                    None => worked_out?.per_unit.num().abs(),
                };
                let currency = match &written.currency {
                    Some(currency) => currency.clone(),
                    None => worked_out?.currency.to_string(),
                };
                Some((per_unit, currency))
            });
            match &p.cost {
                Some(costs) => {
                    // A lot added here has the posting's own cost and units; a reduction has
                    // those of the lot held. Under NONE booking no lot is matched.
                    let opened = reducing.get(origin) == Some(&false);
                    for (cost_currency, c) in costs.iter() {
                        let units = fed.filter(|_| opened).and_then(|f| f.units.clone());
                        rows.push(Row {
                            origin,
                            units: units.unwrap_or_else(|| c.units.num()),
                            currency: units_currency.clone(),
                            lot: Some(Lot {
                                per_unit: c.per_unit.num(),
                                currency: cost_currency.to_string(),
                                date: c.date,
                                label: c.label.as_ref().map(|l| l.to_string()),
                                opened,
                            }),
                            price: price.clone(),
                        });
                    }
                }
                None => rows.push(Row {
                    origin,
                    units: fed
                        .and_then(|f| f.units.clone())
                        .unwrap_or_else(|| p.units.num()),
                    currency: units_currency,
                    lot: None,
                    price,
                }),
            }
        }
        for (account, positions) in booked.updated_inventory {
            self.inventory.insert(account, positions);
        }
        let currencies = currencies.iter().map(|c| c.to_string()).collect();
        Ok(Rows { rows, currencies })
    }
}

fn to_posting(f: &Feed) -> Option<PostingIn> {
    let cost = match &f.cost {
        Some(c) => Some(CostIn {
            per_unit: match &c.per_unit {
                Some(n) => Some(Figure::of(n)?),
                None => None,
            },
            currency: c.currency.as_deref().map(Arc::from),
            date: c.date,
            label: c.label.as_deref().map(Arc::from),
        }),
        None => None,
    };
    let price = match &f.price {
        Some(p) => Some(PriceIn {
            per_unit: match &p.per_unit {
                Some(n) => Some(Figure::of(n)?),
                None => None,
            },
            currency: p.currency.as_deref().map(Arc::from),
        }),
        None => None,
    };
    Some(PostingIn {
        account: Arc::from(f.account.as_str()),
        units: match &f.units {
            Some(n) => Some(Figure::of(n)?),
            None => None,
        },
        currency: f.currency.as_deref().map(Arc::from),
        cost,
        price,
        stands_in: f.stands_in,
    })
}
