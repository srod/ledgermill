//! Accounts used directly even though they have descendants (spec/beancount/leafonly.md).

use super::auto_accounts;
use super::check::{At, Kept};
use super::plain::{Day, Item, Read};
use crate::diagnostic::Diagnostic;
use crate::model::Finding;
use foldhash::HashMap;

pub(super) const MODULE: &str = "beancount.plugins.leafonly";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Open {
    Written { date: Day, line: u32, file: usize },
    Generated(u32),
}

#[derive(Default)]
struct Account {
    open: Option<Open>,
    directly_used: bool,
    /// A `balance` counts here, but a `custom` account argument does not.
    first_auto_use: Option<Day>,
}

impl Account {
    fn used(&mut self, date: Day, directly: bool) {
        self.first_auto_use = Some(self.first_auto_use.map_or(date, |first| first.min(date)));
        self.directly_used |= directly;
    }
}

pub(super) struct Offense<'a> {
    account: &'a str,
    open: Option<Open>,
}

impl Offense<'_> {
    pub(super) fn finding<'a>(
        &self,
        name_of: impl FnOnce(At) -> &'a str,
        auto_accounts_ran: bool,
    ) -> Finding {
        let (file, line) = match self.open {
            Some(Open::Written { file, line, .. }) => (name_of(At { file, line }), line),
            Some(Open::Generated(line)) if auto_accounts_ran => ("<auto_accounts>", line),
            _ => ("<leafonly>", 0),
        };
        Diagnostic::NonLeafAccount {
            account: self.account.to_owned(),
        }
        .at(file, line, None)
    }
}

/// The accounts named before padding. Both plugins can use this index without another scan.
pub(super) struct Index<'a>(Vec<(&'a str, Account)>);

impl<'a> Index<'a> {
    pub(super) fn new(reads: &'a [Read], kept: &'a [Kept]) -> Self {
        let mut accounts: HashMap<&str, Account> = HashMap::default();
        for (file, read) in reads.iter().enumerate() {
            for item in &read.items {
                if let Item::Open {
                    account,
                    date,
                    line,
                    ..
                } = item
                {
                    let entry = accounts.entry(account).or_default();
                    let next = Open::Written {
                        date: *date,
                        line: *line,
                        file,
                    };
                    entry.open = Some(entry.open.map_or(next, |first| first.min(next)));
                }
                for (account, date) in auto_accounts::uses_in(item) {
                    let directly = !matches!(item, Item::Balance { .. });
                    accounts.entry(account).or_default().used(date, directly);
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
        Self(accounts.into_iter().collect())
    }

    pub(super) fn opens(&mut self) -> Vec<Item> {
        self.0.sort_unstable_by_key(|&(account, _)| account);
        let ranked = self
            .0
            .iter_mut()
            .filter(|(_, state)| state.open.is_some() || state.first_auto_use.is_some());
        let mut added = Vec::new();
        for (rank, (account, state)) in ranked.enumerate() {
            if let (None, Some(date)) = (state.open, state.first_auto_use) {
                state.open = Some(Open::Generated(u32::try_from(rank).unwrap_or(u32::MAX)));
                added.push(auto_accounts::open(account, date));
            }
        }
        added
    }

    pub(super) fn offenses(mut self, per_run: usize) -> Option<Vec<Offense<'a>>> {
        self.0
            .sort_unstable_by(|(a, _), (b, _)| a.split(':').cmp(b.split(':')));
        // In component order all descendants are contiguous and start just after their parent.
        let matches = self.0.windows(2).filter_map(|pair| {
            let [(account, state), (next, _)] = pair else {
                return None;
            };
            let descendant = next
                .strip_prefix(account)
                .is_some_and(|tail| tail.starts_with(':'));
            (state.directly_used && descendant).then_some(Offense {
                account,
                open: state.open,
            })
        });
        let mut offenses = Vec::new();
        for offense in matches {
            if offenses.len() == per_run {
                return None;
            }
            offenses.push(offense);
        }
        Some(offenses)
    }
}
