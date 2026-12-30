//! The `beancount.plugins.noduplicates` plugin: an error on every entry that is equal to one seen
//! before it, any kind but `price` (spec/beancount/noduplicates.md).
//!
//! Entries are told apart by a key made of their own fields, as a string: the metadata is left
//! out, tags and links are sets, the postings of a transaction a multiset, and a number is its
//! text as written, places included.

use super::book::BookedPosting;
use super::check::At;
use super::close_tree;
use super::plain::{Day, Fingerprint, Item, RawTransaction};
use super::plugins::MAX_FINDINGS;
use super::pydec::Num;
use crate::diagnostic::{Diagnostic, EntryKind};
use crate::model::Finding;
use foldhash::HashMap;
use std::collections::BTreeMap;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.noduplicates";

/// An entry as the plugin walks it.
pub(super) struct Seen {
    pub file: usize,
    pub print: Fingerprint,
}

/// Which transformations have run before a duplicate check.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Stage {
    pub expanded_closes: bool,
    pub closing_balances: bool,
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

/// Use the same fields for written and generated balances so they can be compared.
pub(super) fn balance_fields(
    account: &str,
    expected: &Num,
    tolerance: Option<&Num>,
    currency: &str,
) -> Vec<String> {
    vec![
        account.to_owned(),
        expected.to_string(),
        format!("{:?}", tolerance.map(ToString::to_string)),
        currency.to_owned(),
    ]
}

fn closing_entries(balances: &[Item]) -> impl Iterator<Item = Seen> {
    balances.iter().filter_map(|item| {
        let Item::Balance {
            date,
            line,
            account,
            expected,
            tolerance,
            currency,
        } = item
        else {
            return None;
        };
        let kind = EntryKind::Balance;
        let fields = balance_fields(account, expected, tolerance.as_ref(), currency);
        Some(Seen {
            file: At::CHECK_CLOSING_FILE,
            print: Fingerprint {
                date: *date,
                line: *line,
                kind,
                key: key(kind, &fields),
            },
        })
    })
}

/// Sort once and walk once per distinct view, not once per declaration. Generated opens and
/// closes cannot duplicate existing entries. Pay for each finding as often as it will be emitted.
pub(super) fn reports<'a>(
    mut entries: Vec<Seen>,
    stages: impl Iterator<Item = Stage>,
    closes: Option<close_tree::View<'_>>,
    balances: &[Item],
    name_of: impl Fn(At) -> &'a str,
) -> Option<BTreeMap<Stage, Vec<Finding>>> {
    let mut runs = BTreeMap::new();
    for stage in stages {
        *runs.entry(stage).or_insert(0) += 1;
    }
    if runs.keys().any(|stage| stage.closing_balances) {
        entries.extend(closing_entries(balances));
    }
    entries.sort_by_key(|e| (e.print.date, group(e.print.kind), e.print.line, e.file));
    let mut last: HashMap<(Day, &str), At> = HashMap::default();
    let mut found = BTreeMap::new();
    let mut budget = MAX_FINDINGS;
    for (stage, runs) in runs {
        last.clear();
        let mut report = Vec::new();
        for entry in &entries {
            let here = At {
                file: entry.file,
                line: entry.print.line,
            };
            if (!stage.closing_balances && here.file == At::CHECK_CLOSING_FILE)
                || (stage.expanded_closes
                    && matches!(entry.print.kind, EntryKind::Close)
                    && closes.is_some_and(|closes| !closes.retains(here.file, here.line)))
            {
                continue;
            }
            let Some(previous) = last.insert((entry.print.date, &entry.print.key), here) else {
                continue;
            };
            budget = budget.checked_sub(runs)?;
            report.push(
                Diagnostic::DuplicateEntry {
                    kind: entry.print.kind,
                    previous: previous.line,
                    previous_file: name_of(previous).to_owned(),
                }
                .at(name_of(here), here.line, None),
            );
        }
        found.insert(stage, report);
    }
    Some(found)
}
