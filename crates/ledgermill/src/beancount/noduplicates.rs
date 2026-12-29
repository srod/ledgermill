//! The `beancount.plugins.noduplicates` plugin: an error on every entry that is equal to one seen
//! before it, any kind but `price` (spec/beancount/noduplicates.md).
//!
//! Entries are told apart by a key made of their own fields, as a string: the metadata is left
//! out, tags and links are sets, the postings of a transaction a multiset, and a number is its
//! text as written, places included.

use super::book::BookedPosting;
use super::check::At;
use super::close_tree;
use super::plain::{Day, Fingerprint, RawTransaction};
use super::plugins::MAX_FINDINGS;
use crate::diagnostic::{Diagnostic, EntryKind};
use crate::model::Finding;
use foldhash::HashMap;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.noduplicates";

/// An entry as the plugin walks it.
pub(super) struct Seen {
    pub file: usize,
    pub print: Fingerprint,
}

/// Where an entry stands in the walk of the checks (spec/beancount/check-order.md): `open`, then
/// `balance`, then the rest by line, then `close` and `document`. Kept in step with `check.rs`.
fn group(kind: EntryKind) -> u8 {
    match kind {
        EntryKind::Open => 0,
        EntryKind::Balance => 1,
        EntryKind::Close | EntryKind::Document => 3,
        EntryKind::Commodity
        | EntryKind::Custom
        | EntryKind::Event
        | EntryKind::Note
        | EntryKind::Pad
        | EntryKind::Query
        | EntryKind::Transaction => 2,
    }
}

/// The text of a posting list and header of a transaction after booking, equal for equal
/// transactions: the postings in any order, an amount by its text, a cost and a price as booked.
pub(super) fn transaction_key(tx: &RawTransaction, postings: &[BookedPosting]) -> String {
    let mut rows: Vec<String> = postings
        .iter()
        .map(|p| {
            let units = if p.negative_zero {
                format!("-{}", p.units)
            } else {
                p.units.to_string()
            };
            let lot = p.lot.as_ref().map(|lot| {
                (
                    lot.per_unit.to_string(),
                    &lot.currency,
                    lot.date.to_string(),
                    &lot.label,
                )
            });
            let price = p.price.as_ref().map(|(n, c)| (n.to_string(), c));
            format!("{:?}", (&p.account, p.flag, units, &p.currency, lot, price))
        })
        .collect();
    rows.sort_unstable();
    format!(
        "{:?}",
        (
            tx.flag,
            &tx.payee,
            &tx.narration,
            tx.header_strings,
            &tx.tags,
            &tx.links,
            rows
        )
    )
}

/// The key of a directive that is not a transaction: its kind and fields.
pub(super) fn key(kind: EntryKind, fields: &[String]) -> String {
    format!("{}{fields:?}", kind.id())
}

/// Duplicate findings before and after the first `close_tree` run. A set of equal closes is
/// kept or removed together, and generated opens and closes cannot duplicate existing entries.
/// Walk once, but pay for each finding as many times as it will be emitted.
pub(super) fn reports<'a>(
    mut entries: Vec<Seen>,
    runs: [usize; 2],
    closes: Option<close_tree::View<'_>>,
    name_of: impl Fn(At) -> &'a str,
) -> Option<[Vec<Finding>; 2]> {
    // Stable: entries of one date, group and line in two files keep the order of the files.
    entries.sort_by_key(|e| (e.print.date, group(e.print.kind), e.print.line, e.file));
    let mut last: HashMap<(Day, &str), At> = HashMap::default();
    let mut found = [Vec::new(), Vec::new()];
    let mut budget = MAX_FINDINGS;
    for entry in &entries {
        let here = At {
            file: entry.file,
            line: entry.print.line,
        };
        let Some(previous) = last.insert((entry.print.date, &entry.print.key), here) else {
            continue;
        };
        let retained = !matches!(entry.print.kind, EntryKind::Close)
            || closes.is_none_or(|closes| closes.retains(here.file, here.line));
        let visible = [runs[0], if retained { runs[1] } else { 0 }];
        budget = budget.checked_sub(visible.iter().sum())?;
        for (report, runs) in found.iter_mut().zip(visible) {
            if runs > 0 {
                report.push(
                    Diagnostic::DuplicateEntry {
                        kind: entry.print.kind,
                        previous: previous.line,
                        previous_file: name_of(previous).to_owned(),
                    }
                    .at(name_of(here), here.line, None),
                );
            }
        }
    }
    Some(found)
}
