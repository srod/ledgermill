//! The `beancount.plugins.unique_prices` plugin: an error for every day on which one commodity has
//! two different rates in one quote currency (spec/beancount/unique-prices.md).
//!
//! One finding per group of entries (day, commodity, quote currency) that disagrees, pointing at
//! the last entry whose rate equals the group's first entry's. Nothing is changed: the entries are
//! only looked at.

use super::implicit_prices;
use super::plain::{Day, Item};
use super::plugins::{self, Plugin};
use super::pydec::Num;
use crate::model::{Finding, SourceFile};
use foldhash::HashMap;
use serde_json::{Value, json};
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
struct Disagreement<'a> {
    /// The file (index in load order) and line of the entry the error points at.
    file: usize,
    line: u32,
    date: Day,
    currency: &'a str,
    quote: &'a str,
    /// Every entry of the group in walk order: file, line and rate.
    entries: Vec<(usize, u32, &'a Num)>,
}

/// What the findings of every `unique_prices` line of `root_plugins` are, by the number of
/// `implicit_prices` lines written before the line: a run sees the entries of those runs and no
/// others. The `Err` is the `construct` of the refusal when a limit is passed.
pub(super) fn findings_by_run(
    root_plugins: &[Plugin],
    items: &[&[Item]],
    implicit: Option<&implicit_prices::Run>,
    files: &[&SourceFile],
) -> Result<HashMap<usize, Vec<Finding>>, &'static str> {
    let lines = plugins::lines_of(root_plugins, Plugin::UniquePrices);
    let per_run = plugins::MAX_FINDINGS.checked_div(lines).unwrap_or(0);
    let name_of = |file: usize| files.get(file).map_or("", |f| f.name.as_str());
    let mut by_run: HashMap<usize, Vec<Finding>> = HashMap::default();
    let mut before = 0;
    for plugin in root_plugins {
        match plugin {
            Plugin::ImplicitPrices => before += 1,
            Plugin::UniquePrices if !by_run.contains_key(&before) => {
                if implicit.is_some_and(|run| !run.fits(before)) {
                    return Err("implicit-prices-limit");
                }
                let added = implicit.into_iter().flat_map(|run| run.runs(before));
                let found = find(items, added, per_run).ok_or("unique-prices-limit")?;
                let found = found.iter().map(|d| {
                    let entries: Vec<Value> = d
                        .entries
                        .iter()
                        .map(|&(file, line, rate)| {
                            json!({ "file": name_of(file), "line": line, "rate": rate.to_string() })
                        })
                        .collect();
                    super::finding(
                        name_of(d.file),
                        d.line,
                        "disagreeing-prices",
                        json!({
                            "commodity": d.currency,
                            "currency": d.quote,
                            "date": d.date.to_string(),
                            "entries": entries,
                        }),
                        format!(
                            "The price entries of {} in {} on {} disagree.",
                            d.currency, d.quote, d.date
                        ),
                    )
                });
                by_run.insert(before, found.collect());
            }
            _ => {}
        }
    }
    Ok(by_run)
}

/// The groups that disagree among the `price` entries of `items` (one list per file, in load
/// order) and `added` (the entries `implicit_prices` runs made, each with its file), in the order
/// of each group's first entry. `None` when more than `limit` of them are found.
fn find<'a>(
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
