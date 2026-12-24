//! The seam to the two crates we build on: `beancount-parser-lima` (reads the text) and
//! `limabean-booking` (matches reductions to lots). Both are our forks, pinned by commit.
//!
//! Nothing outside this module names a type of either crate: they come in as text and plain
//! values and go out as the plain values of `plain.rs`. Numbers are `rust_decimal::Decimal` here
//! because the booking crate needs it; they cross the seam as `pydec::Num`.
//!
//! Only the booking algorithm is taken from the booking crate. Every figure that reaches the
//! output (per-unit prices, interpolated amounts) is derived by `book.rs`, because the crate's
//! arithmetic differs from the reference tool's (spec/beancount/numbers-and-interpolation.md).

use super::expr::Expressions;
use super::plain::{
    BookFailure, Day, Fingerprint, IssueKind, Item, Lot, Method, ParseIssue, RawCost, RawPosting,
    RawPrice, RawTransaction, Read, Row,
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

/// A posting, or the construct that makes it unreadable for now.
fn posting(
    p: &parser::Spanned<parser::Posting<'_>>,
    starts: &[usize],
    found: &Expressions,
) -> Result<RawPosting, Unsupported> {
    let units = match p.amount() {
        Some(value) => Some(literal(value.item(), found).ok_or(Unsupported::NumberExpression)?),
        None => None,
    };
    let cost = match p.cost_spec() {
        Some(spec) => {
            let spec = spec.item();
            let per_unit = match spec.per_unit() {
                Some(v) => Some(literal(v.item(), found).ok_or(Unsupported::NumberExpression)?),
                None => None,
            };
            let total = match spec.total() {
                Some(v) => Some(literal(v.item(), found).ok_or(Unsupported::NumberExpression)?),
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
    let price = match p.price_annotation() {
        None => None,
        Some(spec) => Some(match spec.item() {
            parser::PriceSpec::CurrencyAmount(s, currency) => {
                let (value, total) = scoped(s);
                RawPrice {
                    number: Some(literal(value, found).ok_or(Unsupported::NumberExpression)?),
                    total,
                    currency: Some(owned(currency)),
                }
            }
            parser::PriceSpec::BareAmount(s) => {
                let (value, total) = scoped(s);
                RawPrice {
                    number: Some(literal(value, found).ok_or(Unsupported::NumberExpression)?),
                    total,
                    currency: None,
                }
            }
            parser::PriceSpec::BareCurrency(currency) => RawPrice {
                number: None,
                total: false,
                currency: Some(currency.to_string()),
            },
            parser::PriceSpec::Unspecified => RawPrice {
                number: None,
                total: false,
                currency: None,
            },
        }),
    };
    // A price to work out next to a cost is not mapped by the reference (nor by us).
    if cost.is_some()
        && price
            .as_ref()
            .is_some_and(|p| p.number.is_none() || p.currency.is_none())
    {
        return Err(Unsupported::InferredPrice);
    }
    Ok(RawPosting {
        account: owned(p.account().item()),
        flag: p.flag().map(|f| flag_char(*f.item())),
        line: line_of(starts, p.span().start),
        units,
        currency: p.currency().map(|c| owned(c.item())),
        cost,
        price,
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
            vec![
                account.clone(),
                expected.to_string(),
                format!("{:?}", tolerance.as_ref().map(ToString::to_string)),
                currency.clone(),
            ],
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

/// The prices written with a minus sign in a file that does not read, on the lines no other
/// error is on: the reference reports them with the parser's errors, in file order (the postings
/// of a file that reads are looked at after, `book::negative_prices`).
fn negative_prices(text: &str, taken: &foldhash::HashSet<u32>) -> Vec<ParseIssue> {
    super::text::negative_price_lines(text)
        .into_iter()
        .filter(|line| !taken.contains(line))
        .map(|line| ParseIssue {
            line,
            reason: "a price written with a minus sign".into(),
            kind: IssueKind::NegativePrice,
        })
        .collect()
}

/// Read one file's text. `text` has no `include` line (the caller refuses those first).
/// `bad_root_names` are the lines of a `name_*` option whose value is not a root name.
/// `fingerprints` asks for what a plugin that compares entries needs.
pub(super) fn read(
    text: &str,
    bad_root_names: &[u32],
    fingerprints: bool,
) -> Result<Read, Vec<ParseIssue>> {
    // Offsets from the parser refer to the rewritten text, so lines are counted in it too.
    let rewritten = super::text::normalize(text);
    let (normalized, found, negative_tolerance) = (
        rewritten.text,
        rewritten.expressions,
        rewritten.negative_tolerance,
    );
    let starts = line_starts(&normalized);
    let entries = OnceCell::new();
    let sources = parser::BeancountSources::from(normalized.as_str());
    let reader = parser::BeancountParser::new(&sources);
    let parsed = reader.parse();
    let glued = super::text::glued_currency_errors(text);
    // The reference counts quiet tokens from each of its syntax errors, so the stray lines depend
    // on where the other errors are.
    let mut restarts: Vec<u32> = found.syntax.iter().chain(&glued).copied().collect();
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
        .filter(|line| !stray_silent.contains(line) && !stray_reported.contains(line))
        .map(|&line| ParseIssue {
            line,
            reason: "an arithmetic expression that is not one".into(),
            kind: IssueKind::Syntax,
        })
        .chain(stray.reported.iter().map(|&line| ParseIssue {
            line,
            reason: "an indented line after a blank line or a comment".into(),
            kind: IssueKind::Syntax,
        }))
        .chain(bad_root_names.iter().map(|&line| ParseIssue {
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
            margin.extend(negative_prices(text, &taken));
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
            issues.extend(negative_prices(text, &taken));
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
        construct: Unsupported::NumberExpression,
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
                    // The negative prices above the failing line are reported, those below are not
                    // (spec/beancount/number-expressions.md).
                    errors.extend(
                        t.postings()
                            .filter_map(|p| posting(p, &starts, &found).ok())
                            .filter(|p| p.line < failing && super::book::has_negative_price(p))
                            .map(|p| ParseIssue {
                                line: p.line,
                                reason: "a price written with a minus sign".into(),
                                kind: IssueKind::NegativePrice,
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
                    match posting(p, &starts, &found) {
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
                        construct: Unsupported::NumberExpression,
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
                        construct: Unsupported::NumberExpression,
                    }),
                }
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
    })
}

// ───────────── booking ─────────────

/// One posting handed to the booking algorithm. The numbers are already per unit.
#[derive(Debug, Clone)]
pub(super) struct Feed {
    pub account: String,
    pub units: Option<Number>,
    pub currency: Option<String>,
    pub cost: Option<FeedCost>,
    pub price: Option<(Number, String)>,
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
    type Number = rust_decimal::Decimal;
    type Label = Arc<str>;
}

/// For the crate, which only matches lots and tests balance with it: more than 28 places are
/// rounded away (`rust_decimal` holds no more).
fn to_decimal(n: &Number) -> Option<rust_decimal::Decimal> {
    let n = if n.places() > 28 {
        n.quantized(28)
    } else {
        n.clone()
    };
    let (mantissa, places) = n.scaled_i128()?;
    rust_decimal::Decimal::try_from_i128_with_scale(mantissa, places).ok()
}

#[derive(Debug, Clone)]
struct PostingIn {
    account: Arc<str>,
    units: Option<rust_decimal::Decimal>,
    currency: Option<Arc<str>>,
    cost: Option<CostIn>,
    price: Option<PriceIn>,
}

#[derive(Debug, Clone)]
struct CostIn {
    per_unit: Option<rust_decimal::Decimal>,
    currency: Option<Arc<str>>,
    date: Option<Day>,
    label: Option<Arc<str>>,
}

#[derive(Debug, Clone)]
struct PriceIn {
    per_unit: rust_decimal::Decimal,
    currency: Arc<str>,
}

impl booking::PostingSpec for PostingIn {
    type Types = Types;
    type CostSpec = CostIn;
    type PriceSpec = PriceIn;

    fn account(&self) -> Arc<str> {
        self.account.clone()
    }

    fn units(&self) -> Option<rust_decimal::Decimal> {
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
}

impl booking::CostSpec for CostIn {
    type Types = Types;

    fn date(&self) -> Option<Day> {
        self.date
    }

    fn per_unit(&self) -> Option<rust_decimal::Decimal> {
        self.per_unit
    }

    fn total(&self) -> Option<rust_decimal::Decimal> {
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

    fn per_unit(&self) -> Option<rust_decimal::Decimal> {
        Some(self.per_unit)
    }

    fn total(&self) -> Option<rust_decimal::Decimal> {
        None
    }

    fn currency(&self) -> Option<Arc<str>> {
        Some(self.currency.clone())
    }
}

/// The reference tool's default tolerance rule, as the booking crate reads it: half of the last
/// place written, and none where no place is written. The crate uses it for the figures it works
/// out; `book.rs` judges the balance itself.
#[derive(Debug, Clone)]
struct Tolerance;

impl booking::Tolerance for Tolerance {
    type Types = Types;

    fn inferred_tolerance_default(&self, _currency: &Arc<str>) -> Option<rust_decimal::Decimal> {
        None
    }

    fn inferred_tolerance_multiplier(&self) -> Option<rust_decimal::Decimal> {
        Some(rust_decimal::Decimal::new(5, 1))
    }
}

fn failure(error: &booking::BookingError) -> BookFailure {
    use booking::{BookingError as E, PostingBookingError as P, TransactionBookingError as T};
    match error {
        E::Transaction(T::UnsupportedBookingMethod(..)) => {
            BookFailure::Booking(BookingReason::UnsupportedBookingMethod)
        }
        E::Transaction(T::TooManyMissingNumbers) => {
            BookFailure::Booking(BookingReason::TooManyMissingNumbers)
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
        E::Posting(_, P::CannotInferAnything) => {
            BookFailure::Booking(BookingReason::CannotInferAnything)
        }
        E::Posting(_, P::CannotInferPricePerUnit | P::CannotInferPrice) => {
            BookFailure::Booking(BookingReason::CannotInferPrice)
        }
        E::Posting(_, P::CannotInferPriceCurrency) => {
            BookFailure::Booking(BookingReason::CannotInferPriceCurrency)
        }
    }
}

/// What each account holds, from the transactions booked so far.
pub(super) struct Books {
    inventory: HashMap<Arc<str>, booking::Positions<Types>>,
    /// The cost of each lot as first written (the crate keeps it as `rust_decimal`, which loses
    /// the exponent the output shows). Keyed by account, cost currency, date, label and value.
    costs: HashMap<(String, String, Day, Option<String>, String), Number>,
    methods: HashMap<String, Method>,
    default: Method,
}

fn cost_key(
    account: &str,
    currency: &str,
    date: Day,
    label: Option<&str>,
    per_unit: &rust_decimal::Decimal,
) -> (String, String, Day, Option<String>, String) {
    (
        account.to_string(),
        currency.to_string(),
        date,
        label.map(str::to_string),
        per_unit.normalize().to_string(),
    )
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
            costs: HashMap::default(),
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

    /// The lots of the commodity which units of this sign would reduce.
    fn opposite_lots<'a>(
        &'a self,
        account: &str,
        currency: &'a str,
        negative: bool,
    ) -> impl Iterator<Item = &'a booking::Position<Types>> {
        self.inventory
            .get(account)
            .into_iter()
            .flat_map(|positions| positions.iter())
            .filter(move |p| {
                &*p.currency == currency
                    && !p.units.is_zero()
                    && p.units.is_sign_negative() != negative
            })
    }

    /// For each posting of a transaction, in the order written, whether it adds a lot: its account
    /// holds none of the commodity with the opposite sign (which the posting would reduce), or the
    /// earlier postings have reduced all of it. `None` stands for a posting that has no cost or
    /// lacks its currency, or that has neither units nor a cost currency; it adds none. One whose
    /// units are left out otherwise always adds a lot: they are worked out after lots are
    /// matched, so it cannot reduce any.
    ///
    /// The booking crate decides the same from the earlier postings of the same currency group and
    /// the lots held in other cost currencies, which that group cannot touch
    /// (spec/beancount/lots-and-booking.md). The groups need no telling apart here: the crate
    /// refuses a posting that reduces while its own group has no lot left for it, so in a booked
    /// transaction both give one answer.
    pub(super) fn adds_lots<'a>(
        &self,
        postings: impl Iterator<Item = Option<(&'a str, &'a str, Option<&'a Number>)>>,
    ) -> Vec<bool> {
        // By account, commodity and the postings' own sign: what the postings so far took from
        // the lots, and what those lots held. Only a later posting needs the latter, so that
        // a first one stops at the first lot it finds.
        let mut tallies: HashMap<(&str, &str, bool), (rust_decimal::Decimal, Option<_>)> =
            HashMap::default();
        postings
            .map(|posting| {
                let Some((account, currency, units)) = posting else {
                    return false;
                };
                let Some(units) = units else {
                    return true;
                };
                let negative = units.is_negative();
                let opposite = || self.opposite_lots(account, currency, negative);
                let (taken, held) = tallies.entry((account, currency, negative)).or_default();
                let adds = if taken.is_zero() {
                    opposite().next().is_none()
                } else {
                    *taken
                        >= *held.get_or_insert_with(|| {
                            opposite().fold(rust_decimal::Decimal::ZERO, |sum, p| {
                                sum.saturating_add(p.units.abs())
                            })
                        })
                };
                // Under NONE booking nothing is matched, so nothing is taken.
                if !adds && self.method_of(account) != Method::None {
                    // Units the crate cannot hold are refused when the postings are booked.
                    let units = to_decimal(units).map_or(rust_decimal::Decimal::MAX, |d| d.abs());
                    *taken = taken.saturating_add(units);
                }
                adds
            })
            .collect()
    }

    /// Book the postings of a transaction that has no cost and no price, without the booking
    /// crate: every posting has its units and currency, except for at most one that has nothing
    /// and then every other posting is in one currency. The crate would give each posting as
    /// written (the elided one takes the currency of the others and what is left to balance, or
    /// nothing when that is within half the finest place written), and add the units to what each
    /// account holds; this does the same. `None` when the transaction is not of that shape or
    /// the crate would refuse a number, and the crate then takes it.
    pub(super) fn book_plain(&mut self, postings: &[RawPosting]) -> Option<Vec<Row>> {
        let mut elided = None;
        let mut first: Option<&str> = None;
        let mut several = false;
        // Every number as the crate would be given it: nothing is changed before all are known.
        let mut units = Vec::with_capacity(postings.len());
        let mut sum = rust_decimal::Decimal::ZERO;
        // The finest place written, which sets what is too small to leave over.
        let mut places: Option<u32> = None;
        for (i, p) in postings.iter().enumerate() {
            if p.cost.is_some() || p.price.is_some() || self.averages(&p.account) {
                return None;
            }
            match (&p.units, &p.currency) {
                (Some(written), Some(own)) => {
                    let d = to_decimal(written)?;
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
                    units.push(rust_decimal::Decimal::ZERO);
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
                Some(places) => {
                    let half = rust_decimal::Decimal::new(5, 1);
                    sum.abs() >= rust_decimal::Decimal::new(1, places).checked_mul(half)?
                }
                None => !sum.is_zero(),
            };
            let left = if beyond {
                -sum
            } else {
                rust_decimal::Decimal::ZERO
            };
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
            // As written, not through `rust_decimal`: the result of an expression can have
            // more places than it holds.
            rows.push(Row {
                origin,
                units: p.units.clone().unwrap_or_else(|| number(units)),
                currency: own.to_string(),
                lot: None,
            });
        }
        for (account, positions) in staged {
            self.inventory.insert(Arc::from(account), positions);
        }
        Some(rows)
    }

    /// Why the lots held do not allow what these postings reduce, if they don't. Nothing is booked.
    pub(super) fn lot_refusal(&self, date: Day, feed: &[Feed]) -> Option<BookFailure> {
        // Most purchases reduce nothing, and need not be booked twice.
        let reduces = |f: &Feed| match (&f.units, &f.currency) {
            (Some(units), Some(currency)) => self
                .opposite_lots(&f.account, currency, units.is_negative())
                .next()
                .is_some(),
            _ => false,
        };
        if !feed.iter().any(reduces) || feed.iter().any(|f| self.averages(&f.account)) {
            return None;
        }
        let postings: Vec<PostingIn> = feed.iter().map(to_posting).collect::<Option<_>>()?;
        let refs: Vec<&PostingIn> = postings.iter().collect();
        let inventory = &self.inventory;
        let lookup = |account: Arc<str>| inventory.get(&account);
        let method = |account: Arc<str>| {
            booking_method(self.method_of(&account)).unwrap_or(booking::Booking::Strict)
        };
        let error = booking::book_with_residuals(date, &refs, &Tolerance, lookup, method).err()?;
        Some(failure(&error)).filter(|refusal| {
            matches!(
                refusal,
                BookFailure::Booking(
                    BookingReason::AmbiguousLotMatch
                        | BookingReason::NotEnoughLots
                        | BookingReason::NoMatchingLot
                )
            )
        })
    }

    /// Book one transaction's postings; on success the inventory moves on.
    pub(super) fn book(&mut self, date: Day, feed: &[Feed]) -> Result<Vec<Row>, BookFailure> {
        // Refuse AVERAGE here, before any call that could reach the crate's `todo!`.
        if let Some(f) = feed.iter().find(|f| self.averages(&f.account)) {
            return Err(BookFailure::Average(f.account.clone()));
        }
        // A lot added here shows the cost as written, even when an equal lot is held with other
        // digits; a reduction shows the digits of the lot held.
        let adds = self.adds_lots(feed.iter().map(|f| match (&f.cost, &f.currency) {
            (Some(cost), Some(currency)) if f.units.is_some() || cost.currency.is_some() => {
                Some((f.account.as_str(), currency.as_str(), f.units.as_ref()))
            }
            _ => None,
        }));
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
        let booked = booking::book_with_residuals(date, &refs, &Tolerance, lookup, method)
            .map_err(|e| failure(&e))?
            .bookings;
        // Remember the written cost of every new lot before looking any up.
        for (f, adds) in feed.iter().zip(&adds) {
            // A reduction that names a cost does not write the cost of a lot (under NONE booking
            // every cost is a lot's).
            if !adds && self.method_of(&f.account) != Method::None {
                continue;
            }
            let Some(cost) = &f.cost else { continue };
            let (Some(per_unit), Some(currency)) = (&cost.per_unit, &cost.currency) else {
                continue;
            };
            if let Some(value) = to_decimal(per_unit) {
                let key = cost_key(
                    &f.account,
                    currency,
                    cost.date.unwrap_or(date),
                    cost.label.as_deref(),
                    &value,
                );
                self.costs.entry(key).or_insert_with(|| per_unit.clone());
            }
        }
        let mut rows = Vec::new();
        for (origin, p) in booked.interpolated_postings.iter().enumerate() {
            let units_currency = p.currency.to_string();
            match &p.cost {
                Some(costs) => {
                    let account = feed.get(origin).map_or("", |f| f.account.as_str());
                    for (cost_currency, c) in costs.iter() {
                        let label = c.label.as_ref().map(|l| l.to_string());
                        let key = cost_key(
                            account,
                            cost_currency.as_ref(),
                            c.date,
                            label.as_deref(),
                            &c.per_unit,
                        );
                        // Every new lot was written or filled in by `book.rs` and remembered above.
                        let written = feed
                            .get(origin)
                            .and_then(|f| f.cost.as_ref())
                            .and_then(|c| c.per_unit.clone())
                            .filter(|_| adds.get(origin) == Some(&true));
                        let per_unit = match written {
                            Some(written) => written,
                            None => self
                                .costs
                                .get(&key)
                                .cloned()
                                .ok_or(BookFailure::Unsupported(Unsupported::InferredCost))?,
                        };
                        // A lot added by a posting is that posting's units as written.
                        let units = match (adds.get(origin), feed.get(origin)) {
                            (Some(true), Some(f)) => f.units.clone(),
                            _ => None,
                        };
                        rows.push(Row {
                            origin,
                            units: units.unwrap_or_else(|| number(c.units)),
                            currency: units_currency.clone(),
                            lot: Some(Lot {
                                per_unit,
                                currency: cost_currency.to_string(),
                                date: c.date,
                                label: c.label.as_ref().map(|l| l.to_string()),
                                // Under NONE booking a posting never reduces a lot (no lot is matched), so each cost adds one.
                                opened: adds.get(origin) == Some(&true)
                                    || self.method_of(account) == Method::None,
                            }),
                        });
                    }
                }
                None => rows.push(Row {
                    origin,
                    units: feed
                        .get(origin)
                        .and_then(|f| f.units.clone())
                        .unwrap_or_else(|| number(p.units)),
                    currency: units_currency,
                    lot: None,
                }),
            }
        }
        for (account, positions) in booked.updated_inventory {
            self.inventory.insert(account, positions);
        }
        Ok(rows)
    }
}

fn to_posting(f: &Feed) -> Option<PostingIn> {
    let cost = match &f.cost {
        Some(c) => Some(CostIn {
            per_unit: match &c.per_unit {
                Some(n) => Some(to_decimal(n)?),
                None => None,
            },
            currency: c.currency.as_deref().map(Arc::from),
            date: c.date,
            label: c.label.as_deref().map(Arc::from),
        }),
        None => None,
    };
    let price = match &f.price {
        Some((n, currency)) => Some(PriceIn {
            per_unit: to_decimal(n)?,
            currency: Arc::from(currency.as_str()),
        }),
        None => None,
    };
    Some(PostingIn {
        account: Arc::from(f.account.as_str()),
        units: match &f.units {
            Some(n) => Some(to_decimal(n)?),
            None => None,
        },
        currency: f.currency.as_deref().map(Arc::from),
        cost,
        price,
    })
}
