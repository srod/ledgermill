//! The `beancount.plugins.unique_prices` plugin: an error for every day on which one commodity has
//! two different rates in one quote currency (spec/beancount/unique-prices.md).
//!
//! One finding per group of entries (day, commodity, quote currency) that disagrees, pointing at
//! the last entry whose rate equals the group's first entry's. Nothing is changed: the entries are
//! only looked at.

use super::plain::{Day, Item};
use super::pydec::Num;
use foldhash::HashMap;
use std::cmp::Ordering;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.unique_prices";

/// A `price` entry as the plugin walks it.
struct Entry<'a> {
    file: usize,
    line: u32,
    date: Day,
    currency: &'a str,
    quote: &'a str,
    rate: &'a Num,
}

/// A group of entries of one day, commodity and quote currency that do not all have one rate.
pub(super) struct Disagreement<'a> {
    /// The file (index in load order) and line of the entry the error points at.
    pub file: usize,
    pub line: u32,
    pub date: Day,
    pub currency: &'a str,
    pub quote: &'a str,
    /// Every entry of the group in walk order: file, line and rate.
    pub entries: Vec<(usize, u32, &'a Num)>,
}

/// The groups that disagree among the `price` entries of `items` (one list per file, in load
/// order) and `added` (the entries `implicit_prices` runs made, each with its file), in the order
/// of each group's first entry. `None` when more than `limit` of them are found.
pub(super) fn find<'a>(
    items: &[&'a [Item]],
    added: impl Iterator<Item = &'a (usize, Item)>,
    limit: usize,
) -> Option<Vec<Disagreement<'a>>> {
    let written = items
        .iter()
        .enumerate()
        .flat_map(|(file, items)| items.iter().map(move |item| (file, item)));
    let mut entries: Vec<Entry<'a>> = written
        .chain(added.map(|(file, item)| (*file, item)))
        .filter_map(|(file, item)| match item {
            Item::Price {
                date,
                line,
                currency,
                number,
                quote,
            } => Some(Entry {
                file,
                line: *line,
                date: *date,
                currency,
                quote,
                rate: number,
            }),
            _ => None,
        })
        .collect();
    // The walk of the checks: by date, then line, a line shared by two files in file order.
    entries.sort_by_key(|e| (e.date, e.line, e.file));

    let mut index: HashMap<(Day, &str, &str), usize> = HashMap::default();
    let mut groups: Vec<Vec<&Entry<'a>>> = Vec::new();
    for entry in &entries {
        let key = (entry.date, entry.currency, entry.quote);
        let at = *index.entry(key).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        if let Some(group) = groups.get_mut(at) {
            group.push(entry);
        }
    }

    let mut found = Vec::new();
    for group in groups {
        let Some((first, rest)) = group.split_first() else {
            continue;
        };
        let same = |e: &Entry| e.rate.cmp_value(first.rate) == Ordering::Equal;
        if rest.iter().all(|e| same(e)) {
            continue;
        }
        if found.len() == limit {
            return None;
        }
        let blamed = group.iter().rfind(|e| same(e)).unwrap_or(first);
        found.push(Disagreement {
            file: blamed.file,
            line: blamed.line,
            date: first.date,
            currency: first.currency,
            quote: first.quote,
            entries: group.iter().map(|e| (e.file, e.line, e.rate)).collect(),
        });
    }
    Some(found)
}
