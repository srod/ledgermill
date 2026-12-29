//! The `beancount.plugins.auto_accounts` plugin: an `open` for every account that is used and has
//! none (spec/beancount/auto-accounts.md). `leafonly` shares the account index so it can locate
//! both written and generated opens.

use super::check::Kept;
use super::close_tree;
use super::plain::{Day, Item, Read};
use foldhash::HashMap;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.auto_accounts";

/// The location of an account's first written or generated open.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Open {
    Written { date: Day, line: u32, file: usize },
    Generated(u32),
}

/// An account named before padding, as seen by both account plugins.
#[derive(Default)]
pub(super) struct Account {
    /// The earliest written open, or the generated open if there was none.
    pub(super) open: Option<Open>,
    /// Whether a non-leaf account warrants a finding in `leafonly`.
    pub(super) directly_used: bool,
    /// Balances count here, but custom account arguments do not.
    first_use: Option<Day>,
}

impl Account {
    fn used(&mut self, date: Day, directly: bool) {
        self.first_use = Some(self.first_use.map_or(date, |first| first.min(date)));
        self.directly_used |= directly;
    }
}

/// Index the account names borrowed from the parsed directives and kept postings.
pub(super) fn collect<'a>(
    reads: &'a [Read],
    kept: &'a [Kept],
    closes: Option<close_tree::View<'_>>,
) -> Vec<(&'a str, Account)> {
    let mut accounts: HashMap<&str, Account> = HashMap::default();
    for (file, read) in reads.iter().enumerate() {
        for item in read
            .items
            .iter()
            .filter(|item| closes.is_none_or(|closes| closes.retains_item(file, item)))
        {
            match item {
                Item::Open {
                    account,
                    date,
                    line,
                    ..
                } => {
                    let entry = accounts.entry(account).or_default();
                    let next = Open::Written {
                        date: *date,
                        line: *line,
                        file,
                    };
                    entry.open = Some(entry.open.map_or(next, |first| first.min(next)));
                }
                Item::Pad {
                    date,
                    account,
                    source,
                    ..
                } => {
                    accounts.entry(account).or_default().used(*date, true);
                    accounts.entry(source).or_default().used(*date, true);
                }
                Item::Balance { date, account, .. } => {
                    // A balance needs an open but can assert the total of an entire subtree.
                    accounts.entry(account).or_default().used(*date, false);
                }
                Item::Note { date, account, .. }
                | Item::Document { date, account, .. }
                | Item::Close { date, account, .. } => {
                    accounts.entry(account).or_default().used(*date, true);
                }
                Item::Commodity { .. }
                | Item::Price { .. }
                | Item::Transaction(_)
                | Item::Refused { .. } => {}
            }
        }
        for account in &read.custom_accounts {
            accounts.entry(account).or_default().directly_used = true;
        }
    }
    for tx in kept {
        for posting in &tx.postings {
            accounts
                .entry(&posting.account)
                .or_default()
                .used(tx.date, true);
        }
    }
    for item in closes.into_iter().flat_map(|closes| closes.generated) {
        // Every generated close belongs to a written open or an existing use that auto-opened it.
        if let Item::Close { account, .. } = item
            && let Some(state) = accounts.get_mut(account.as_str())
        {
            state.directly_used = true;
        }
    }
    accounts.into_iter().collect()
}

/// Generate opens dated to first use, leaving existing opens alone even if dated later.
pub(super) fn opens(accounts: &mut [(&str, Account)]) -> Vec<Item> {
    accounts.sort_unstable_by_key(|&(account, _)| account);
    let ranked = accounts
        .iter_mut()
        .filter(|(_, state)| state.open.is_some() || state.first_use.is_some());
    let mut added = Vec::new();
    for (rank, (account, state)) in ranked.enumerate() {
        if let (None, Some(date)) = (state.open, state.first_use) {
            state.open = Some(Open::Generated(u32::try_from(rank).unwrap_or(u32::MAX)));
            added.push(Item::Open {
                date,
                // The diagnostic rank is not a journal line.
                line: 0,
                account: (*account).to_owned(),
                currencies: vec![],
                method: None,
            });
        }
    }
    added
}
