//! The `beancount.plugins.noduplicates` plugin: an error on every entry that is equal to one seen
//! before it, any kind but `price` (spec/beancount/noduplicates.md).
//!
//! Entries are told apart by a key made of their own fields, as a string: the metadata is left
//! out, tags and links are sets, the postings of a transaction a multiset, and a number is its
//! text as written, places included.

use super::book::BookedPosting;
use super::plain::{Day, Fingerprint, RawTransaction};
use crate::diagnostic::EntryKind;
use foldhash::HashMap;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.noduplicates";

/// An entry as the plugin walks it.
pub(super) struct Seen {
    pub file: usize,
    pub print: Fingerprint,
}

/// A copy and the copy just before it.
pub(super) struct Duplicate {
    pub file: usize,
    pub line: u32,
    pub kind: EntryKind,
    pub previous_file: usize,
    pub previous_line: u32,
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

/// Walk the entries in the order of the checks and report each one equal to an earlier one,
/// naming the copy just before it. Nothing is changed: the entries are only looked at. `None` when
/// there are more than `limit` of them, found without collecting more than that.
pub(super) fn find(mut entries: Vec<Seen>, limit: usize) -> Option<Vec<Duplicate>> {
    // Stable: entries of one date, group and line in two files keep the order of the files.
    entries.sort_by_key(|e| (e.print.date, group(e.print.kind), e.print.line, e.file));
    let mut last: HashMap<(Day, &str), (usize, u32)> = HashMap::default();
    let mut found = Vec::new();
    for entry in &entries {
        let here = (entry.file, entry.print.line);
        if let Some((previous_file, previous_line)) =
            last.insert((entry.print.date, &entry.print.key), here)
        {
            if found.len() == limit {
                return None;
            }
            found.push(Duplicate {
                file: entry.file,
                line: entry.print.line,
                kind: entry.print.kind,
                previous_file,
                previous_line,
            });
        }
    }
    Some(found)
}
