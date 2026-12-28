//! `format`: realign the posting lines of an hledger journal (`spec/hledger/format.md`).

use crate::chars::is_blank;
use crate::kind::{Beancount, Hledger};
use crate::model::{Finding, SourceFile};
use crate::parse::{self, PostingLayout};
use crate::{Ledger, beancount, load};

/// Posting lines start with this many spaces.
const INDENT: usize = 4;
/// The least space between an account and its amount.
const GAP: usize = 2;
/// Floor on allowed formatted output size before refusing quadratic alignment padding.
const MIN_FORMAT_BUDGET: usize = 16 * 1024 * 1024;

/// The most bytes `format` may return for an input of `input_len` bytes: four times the input, at
/// least 16 MiB. Alignment that would grow past it leaves the file as it was.
pub(crate) fn format_budget(input_len: usize) -> usize {
    input_len.saturating_mul(4).max(MIN_FORMAT_BUDGET)
}

/// Format an hledger journal: postings indented by 4 spaces, and in each transaction the amounts
/// of its postings ending in one column, at least 2 spaces after the account.
///
/// Only whitespace changes. Comments, directives, prices, line order, blank lines, number
/// notation and line endings (CRLF, BOM, a missing final newline) are kept; so is everything
/// ledgermill does not read as a transaction. If the result would not give the same transactions,
/// postings, prices and findings (a finding's column and message aside), the file is returned as
/// it was. Formatting the result again changes nothing.
///
/// A Beancount file (`.beancount`, `.bean`) is formatted like `bean-format` does
/// (`spec/beancount/format.md`): postings, `balance` and `price` lines get the amounts of the
/// whole file in one column and the file's usual indent. A file with an `include`, a refused
/// construct or a parse error is returned as it was.
pub fn format(file: &SourceFile) -> String {
    // The first read of the file serves both the rewrite and the "before" side of the comparison.
    if beancount::is_beancount(&file.name) {
        let mut loaded = beancount::load_with_amount_lines(file);
        let Some(lines) = loaded.amount_lines.take() else {
            return file.content.clone();
        };
        keep_if_same(file, beancount::realign(file, &lines), || {
            Beancount::from_loaded(loaded, 0).into()
        })
    } else {
        let mut out = parse::Output::new(file.content.len());
        // A set of one: what it includes is not there, as when the result is loaded again.
        parse::parse_files(&[file], &mut out);
        keep_if_same(file, realign(file, &out.layouts), || {
            Hledger::from_parsed(out, 0).into()
        })
    }
}

/// `formatted` when it differs from the file and reads as the same ledger as `before`, which is
/// the file as loaded; else the file as it was. `before` is only built when it is needed.
fn keep_if_same(file: &SourceFile, formatted: String, before: impl FnOnce() -> Ledger) -> String {
    if formatted != file.content && same_ledger(&before(), &formatted, &file.name) {
        formatted
    } else {
        file.content.clone()
    }
}

/// The file with its posting lines rewritten, given the layouts the parser found in it.
fn realign(file: &SourceFile, layouts: &[Vec<PostingLayout>]) -> String {
    let (bom, text) = match file.content.strip_prefix('\u{feff}') {
        Some(text) => ("\u{feff}", text),
        None => ("", file.content.as_str()),
    };
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let budget = format_budget(file.content.len());
    let mut projected = file.content.len();
    for tx in layouts {
        let Some((rewritten, delta)) =
            rewrite_transaction(&lines, tx, budget.saturating_sub(projected))
        else {
            return file.content.clone();
        };
        projected = projected.saturating_add(delta);
        if projected > budget {
            return file.content.clone();
        }
        for (index, text) in rewritten {
            if let Some(line) = lines.get_mut(index) {
                *line = text;
            }
        }
    }
    format!("{bom}{}", lines.join("\n"))
}

/// The posting lines of one transaction, rewritten: `(index into lines, new text)` and the net
/// byte growth, or `None` if padding would exceed `remaining_budget`.
fn rewrite_transaction(
    lines: &[String],
    tx: &[PostingLayout],
    remaining_budget: usize,
) -> Option<(Vec<(usize, String)>, usize)> {
    let pieces: Option<Vec<Pieces>> = tx.iter().map(|p| Pieces::of(lines, p)).collect();
    let Some(pieces) = pieces else {
        return Some((Vec::new(), 0));
    };
    // shortcut: char count, not display width (CJK/emoji misalign), upgrade if users report it
    let column = pieces
        .iter()
        .filter_map(|p| p.amount.map(|a| INDENT + width(p.head) + GAP + width(a)))
        .max()
        .unwrap_or(0);
    // Check total growth before allocating any padding string so a pathological line cannot OOM.
    let mut growth = 0usize;
    for p in &pieces {
        let pad = p
            .amount
            .map_or(0, |a| column - INDENT - width(p.head) - width(a));
        let new_len = INDENT
            .saturating_add(p.head.len())
            .saturating_add(pad)
            .saturating_add(p.tail.len())
            .saturating_add(usize::from(p.carriage_return));
        let old_len = lines.get(p.index).map_or(0, String::len);
        growth = growth.saturating_add(new_len.saturating_sub(old_len));
        if growth > remaining_budget {
            return None;
        }
    }
    let rewritten = pieces
        .iter()
        .map(|p| {
            let pad = p
                .amount
                .map_or(0, |a| column - INDENT - width(p.head) - width(a));
            let mut text = String::with_capacity(
                INDENT + p.head.len() + pad + p.tail.len() + usize::from(p.carriage_return),
            );
            text.extend(std::iter::repeat_n(' ', INDENT));
            text.push_str(p.head);
            if p.amount.is_some() {
                text.extend(std::iter::repeat_n(' ', pad));
            }
            text.push_str(p.tail);
            if p.carriage_return {
                text.push('\r');
            }
            (p.index, text)
        })
        .collect();
    Some((rewritten, growth))
}

fn width(text: &str) -> usize {
    text.chars().count()
}

/// A posting line cut where `format` needs it.
struct Pieces<'a> {
    index: usize,
    /// Status, brackets and account, as written.
    head: &'a str,
    /// The amount alone, if the posting has one.
    amount: Option<&'a str>,
    /// What follows the head (no amount) or starts at the amount (its cost, comment, ...), as
    /// written, without trailing spaces and tabs.
    tail: &'a str,
    carriage_return: bool,
}

impl<'a> Pieces<'a> {
    /// `None` when the parser's offsets do not cut this line (they always should): the caller then
    /// leaves the whole transaction as written rather than misalign it.
    fn of(lines: &'a [String], p: &PostingLayout) -> Option<Pieces<'a>> {
        let index = usize::try_from(p.line).ok()?.checked_sub(1)?;
        let raw = lines.get(index)?;
        let carriage_return = raw.ends_with('\r');
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let content = line.trim_start_matches(is_blank);
        let head = content.get(..p.account_end)?;
        let (amount, from) = match p.amount {
            Some((start, end)) => (Some(content.get(start..end)?), start),
            None => (None, p.account_end),
        };
        let tail = content.get(from..)?.trim_end_matches([' ', '\t']);
        Some(Pieces {
            index,
            head,
            amount,
            tail,
            carriage_return,
        })
    }
}

/// Whether `formatted`, which has the name `name`, reads as the same ledger as `before`.
fn same_ledger(before: &Ledger, formatted: &str, name: &str) -> bool {
    let after = load(&[SourceFile {
        name: name.to_string(),
        content: formatted.to_string(),
    }]);
    before.transactions() == after.transactions()
        && before.postings() == after.postings()
        && before.prices() == after.prices()
        && findings(before) == findings(&after)
}

/// The findings without what moves with the posting lines (the column and the message), sorted
/// so the comparison does not hang on the order in which the findings of one line are listed.
fn findings(ledger: &Ledger) -> Vec<Finding> {
    let mut found: Vec<Finding> = ledger
        .check()
        .iter()
        .map(|f| Finding {
            column: None,
            message: String::new(),
            ..f.clone()
        })
        .collect();
    found.sort_by_cached_key(|f| (f.line, f.code.clone(), f.details.to_string()));
    found
}
