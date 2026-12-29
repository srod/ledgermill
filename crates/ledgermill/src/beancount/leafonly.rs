//! Accounts used directly even though they have descendants (spec/beancount/leafonly.md).

use super::auto_accounts::{Account, Open};
use super::check::At;
use crate::diagnostic::Diagnostic;
use crate::model::Finding;

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.leafonly";

/// A directly used parent. Its reported location depends on the order of the plugins.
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

/// Find directly used parents in component order, bounded to one plugin run's limit.
pub(super) fn offenses(
    mut accounts: Vec<(&str, Account)>,
    per_run: usize,
) -> Option<Vec<Offense<'_>>> {
    accounts.sort_unstable_by(|(a, _), (b, _)| a.split(':').cmp(b.split(':')));
    // In component order all descendants are contiguous and start just after their parent.
    let matches = accounts.windows(2).filter_map(|pair| {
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
