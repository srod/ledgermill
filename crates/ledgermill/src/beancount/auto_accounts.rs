//! The `beancount.plugins.auto_accounts` plugin: an `open` for every account that is used and has
//! none (spec/beancount/auto-accounts.md).

use super::check::Kept;
use super::plain::{Day, Item};
use std::collections::{BTreeMap, HashSet};

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.auto_accounts";

/// Note a use of `account` on `date`, keeping the earliest.
fn used<'a>(first_use: &mut BTreeMap<&'a str, Day>, account: &'a str, date: Day) {
    first_use
        .entry(account)
        .and_modify(|first| *first = (*first).min(date))
        .or_insert(date);
}

/// Account uses from directives (apart from transactions, which must be booked first).
pub(super) fn uses_in(item: &Item) -> impl Iterator<Item = (&str, Day)> {
    let (first, second) = match item {
        Item::Pad {
            date,
            account,
            source,
            ..
        } => (
            Some((account.as_str(), *date)),
            Some((source.as_str(), *date)),
        ),
        Item::Balance { date, account, .. }
        | Item::Note { date, account, .. }
        | Item::Document { date, account, .. }
        | Item::Close { date, account, .. } => (Some((account.as_str(), *date)), None),
        Item::Open { .. }
        | Item::Commodity { .. }
        | Item::Price { .. }
        | Item::Transaction(_)
        | Item::Refused { .. } => (None, None),
    };
    first.into_iter().chain(second)
}

/// The directive passed to the checks; the plugin's diagnostic rank is not a journal line.
pub(super) fn open(account: &str, date: Day) -> Item {
    Item::Open {
        date,
        line: 0,
        account: account.to_owned(),
        currencies: vec![],
        method: None,
    }
}

/// The `open` directives the plugin adds, each on the day its account is first used. A use is a
/// posting of a transaction booking kept (one it rejected is not seen), either account of a `pad`,
/// and a `balance`, `note`, `document` or `close`. An account with an `open` anywhere in the files
/// is left alone, even if the `open` comes late: the error that follows is the reference's own.
pub(super) fn opens(files: &[&[Item]], kept: &[Kept]) -> Vec<Item> {
    let mut first_use: BTreeMap<&str, Day> = BTreeMap::new();
    let mut declared: HashSet<&str> = HashSet::new();
    for item in files.iter().flat_map(|items| items.iter()) {
        if let Item::Open { account, .. } = item {
            declared.insert(account);
        }
        for (account, date) in uses_in(item) {
            used(&mut first_use, account, date);
        }
    }
    for transaction in kept {
        for posting in &transaction.postings {
            used(&mut first_use, &posting.account, transaction.date);
        }
    }
    let mut added = Vec::new();
    for (account, date) in first_use {
        if declared.contains(account) {
            continue;
        }
        added.push(open(account, date));
    }
    added
}
