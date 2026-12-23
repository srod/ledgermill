//! The `beancount.plugins.unique_prices` plugin: an error for every day on which one commodity has
//! two different rates in one quote currency (spec/beancount/unique-prices.md).
//!
//! One finding per group of entries (day, commodity, quote currency) that disagrees, pointing at
//! the last entry whose rate equals the group's first entry's. Nothing is changed: the entries are
//! only looked at.
//!
//! The entries are sorted and grouped once. A run of the plugin sees the directives and the entries
//! of the `implicit_prices` lines written before it, which are one run's entries repeated, so a
//! group's list is made by merging the repeated run into the directives of that group.

use super::implicit_prices;
use super::plain::{Day, Item};
use super::plugins::{self, Plugin};
use super::pydec::Num;
use crate::model::{Finding, SourceFile};
use crate::problem::Unsupported;
use foldhash::HashMap;
use serde_json::{Value, json};
use std::cmp::Ordering;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.unique_prices";

/// What a group is told apart by: the day, the priced commodity and the quote currency.
type Key<'a> = (Day, &'a str, &'a str);

/// A `price` entry as the plugin walks it.
#[derive(Clone, Copy)]
struct Entry<'a> {
    file: usize,
    line: u32,
    rate: &'a Num,
    /// Where the entry stands among those of its day and line before sorting: the directives in
    /// file order, then the entries of one `implicit_prices` run.
    rank: usize,
}

/// All the entries of one commodity in one quote currency on one day, each list in walk order.
struct Slot<'a> {
    date: Day,
    currency: &'a str,
    quote: &'a str,
    /// The `price` directives.
    base: Vec<Entry<'a>>,
    /// The entries one `implicit_prices` run makes.
    implicit: Vec<Entry<'a>>,
}

/// The walk of the checks: by line, a line shared by two files in file order, then as written.
fn walk_order(entry: &Entry) -> (u32, usize, usize) {
    (entry.line, entry.file, entry.rank)
}

impl<'a> Slot<'a> {
    /// Where the group starts in the walk, which orders the findings.
    fn first(&self, with_run: bool) -> Option<(Day, u32, usize, usize)> {
        let run = if with_run {
            self.implicit.first()
        } else {
            None
        };
        let (line, file, rank) = self
            .base
            .first()
            .into_iter()
            .chain(run)
            .map(walk_order)
            .min()?;
        Some((self.date, line, file, rank))
    }

    /// Whether the rates are not all one value, without the run or with it.
    fn disagrees(&self, with_run: bool) -> bool {
        let run: &[Entry] = if with_run { &self.implicit } else { &[] };
        let mut all = self.base.iter().chain(run);
        let Some(first) = all.next() else {
            return false;
        };
        all.any(|e| e.rate.cmp_value(first.rate) != Ordering::Equal)
    }

    /// The entries of the group as the walk lists them after `runs` runs of `implicit_prices`: the
    /// run's entries come once for each run, a line's worth after the directives of that line.
    fn walk(&self, runs: usize) -> Vec<Entry<'a>> {
        let mut out = Vec::with_capacity(
            self.base
                .len()
                .saturating_add(self.implicit.len().saturating_mul(runs)),
        );
        let mut base = self.base.iter().peekable();
        let mut rest: &[Entry] = if runs == 0 { &[] } else { &self.implicit };
        while let Some(first) = rest.first() {
            let line = (first.line, first.file);
            let len = rest.iter().take_while(|e| (e.line, e.file) == line).count();
            let (block, tail) = rest.split_at(len);
            while let Some(b) = base.next_if(|b| (b.line, b.file) <= line) {
                out.push(*b);
            }
            for _ in 0..runs {
                out.extend_from_slice(block);
            }
            rest = tail;
        }
        out.extend(base.copied());
        out
    }
}

/// A group whose rates do not all agree.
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

/// Every `price` entry, grouped.
struct Walk<'a> {
    slots: Vec<Slot<'a>>,
    /// The slots that disagree on the directives alone, in the order of their first entry.
    alone: Vec<usize>,
    /// The slots that disagree once the entries of a run are in, in the order of their first entry.
    with_run: Vec<usize>,
}

/// The `price` entries of `items`, each with its group, sorted by the walk.
fn prices<'a>(
    items: impl Iterator<Item = (usize, &'a Item)>,
    first_rank: usize,
) -> Vec<(Key<'a>, usize, Entry<'a>)> {
    let mut found: Vec<(Key<'a>, usize, Entry<'a>)> = items
        .filter_map(|(file, item)| match item {
            Item::Price {
                date,
                line,
                currency,
                number,
                quote,
            } => Some((
                (*date, currency.as_str(), quote.as_str()),
                file,
                *line,
                number,
            )),
            _ => None,
        })
        .enumerate()
        .map(|(at, (key, file, line, rate))| {
            let rank = first_rank + at;
            (
                key,
                rank,
                Entry {
                    file,
                    line,
                    rate,
                    rank,
                },
            )
        })
        .collect();
    // Stable, and by day first: the day is part of the key.
    found.sort_by_key(|(key, _, entry)| (key.0, walk_order(entry)));
    found
}

impl<'a> Walk<'a> {
    /// The directives of `items` (one list per file, in load order) and the entries `run` makes.
    fn new(items: &[&'a [Item]], run: &'a [(usize, Item)]) -> Walk<'a> {
        let written = items
            .iter()
            .enumerate()
            .flat_map(|(file, items)| items.iter().map(move |item| (file, item)));
        let base = prices(written, 0);
        let implicit = prices(run.iter().map(|(file, item)| (*file, item)), base.len());
        let mut index: HashMap<Key<'a>, usize> = HashMap::default();
        let mut slots: Vec<Slot<'a>> = Vec::new();
        let tagged = base
            .into_iter()
            .map(|(key, _, entry)| (key, entry, false))
            .chain(
                implicit
                    .into_iter()
                    .map(|(key, _, entry)| (key, entry, true)),
            );
        for (key, entry, from_run) in tagged {
            let at = *index.entry(key).or_insert_with(|| {
                slots.push(Slot {
                    date: key.0,
                    currency: key.1,
                    quote: key.2,
                    base: Vec::new(),
                    implicit: Vec::new(),
                });
                slots.len() - 1
            });
            if let Some(slot) = slots.get_mut(at) {
                if from_run {
                    slot.implicit.push(entry);
                } else {
                    slot.base.push(entry);
                }
            }
        }
        let ordered = |with_run: bool| {
            let mut list: Vec<_> = slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.disagrees(with_run))
                .filter_map(|(at, slot)| Some((at, slot.first(with_run)?)))
                .collect();
            list.sort_by_key(|&(_, first)| first);
            list.into_iter().map(|(at, _)| at).collect::<Vec<_>>()
        };
        let (alone, with_run) = (ordered(false), ordered(true));
        Walk {
            slots,
            alone,
            with_run,
        }
    }

    /// The groups that disagree after `runs` runs of `implicit_prices`, in the order of their first
    /// entry; `None` when the entries they hold are more than `limit`.
    fn report(&self, runs: usize, limit: usize) -> Option<Vec<Disagreement<'a>>> {
        let list = if runs == 0 {
            &self.alone
        } else {
            &self.with_run
        };
        let mut held = 0usize;
        let mut found = Vec::new();
        for slot in list.iter().filter_map(|&at| self.slots.get(at)) {
            let size = slot
                .implicit
                .len()
                .checked_mul(runs)?
                .checked_add(slot.base.len())?;
            held = held.checked_add(size)?;
            if held > limit {
                return None;
            }
            let entries = slot.walk(runs);
            let Some(first) = entries.first() else {
                continue;
            };
            let same = |e: &Entry| e.rate.cmp_value(first.rate) == Ordering::Equal;
            let blamed = entries.iter().rfind(|e| same(e)).unwrap_or(first);
            found.push(Disagreement {
                file: blamed.file,
                line: blamed.line,
                date: slot.date,
                currency: slot.currency,
                quote: slot.quote,
                entries: entries.iter().map(|e| (e.file, e.line, e.rate)).collect(),
            });
        }
        Some(found)
    }
}

/// The findings of each `unique_prices` line of `root_plugins`, in the order of the lines. A line
/// sees the entries of the `implicit_prices` lines written before it and no others, so two lines
/// with as many of those before them report the same. The errors of all the lines together hold at
/// most [`plugins::MAX_FINDINGS`] price entries (each group's entries are copied into every line's
/// finding, so this bounds the memory); the `Err` is the `construct` of the refusal when a limit is
/// passed.
pub(super) fn findings_by_line(
    root_plugins: &[Plugin],
    items: &[&[Item]],
    implicit: Option<&implicit_prices::Run>,
    files: &[&SourceFile],
) -> Result<Vec<Vec<Finding>>, Unsupported> {
    // For each line, how many `implicit_prices` lines come before it.
    let mut before = 0;
    let mut runs_before: Vec<usize> = Vec::new();
    for plugin in root_plugins {
        match plugin {
            Plugin::ImplicitPrices => before += 1,
            Plugin::UniquePrices => runs_before.push(before),
            _ => {}
        }
    }
    if runs_before.is_empty() {
        return Ok(Vec::new());
    }
    if implicit.is_some_and(|run| !run.fits(before)) {
        return Err(Unsupported::ImplicitPricesLimit);
    }
    let mut lines_left: HashMap<usize, usize> = HashMap::default();
    for runs in &runs_before {
        *lines_left.entry(*runs).or_default() += 1;
    }
    let walk = Walk::new(items, implicit.map_or(&[], implicit_prices::Run::entries));
    // Each distinct report is found once and paid for as many times as it is made.
    let mut budget = plugins::MAX_FINDINGS;
    let mut reports: HashMap<usize, Vec<Finding>> = HashMap::default();
    for (&runs, &lines) in &lines_left {
        let limit = budget.checked_div(lines).unwrap_or(0);
        let found = walk
            .report(runs, limit)
            .ok_or(Unsupported::UniquePricesLimit)?;
        let held: usize = found.iter().map(|d| d.entries.len()).sum();
        budget = budget.saturating_sub(held.saturating_mul(lines));
        reports.insert(runs, found.iter().map(|d| to_finding(d, files)).collect());
    }
    Ok(runs_before
        .iter()
        .map(|runs| match lines_left.get_mut(runs) {
            Some(left) if *left > 1 => {
                *left -= 1;
                reports.get(runs).cloned().unwrap_or_default()
            }
            _ => reports.remove(runs).unwrap_or_default(),
        })
        .collect())
}

fn to_finding(d: &Disagreement, files: &[&SourceFile]) -> Finding {
    let name_of = |file: usize| files.get(file).map_or("", |f| f.name.as_str());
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
}
