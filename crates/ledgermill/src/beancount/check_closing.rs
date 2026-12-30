//! Next-day zero balances for postings marked `closing` (spec/beancount/check-closing.md).

use super::check::Kept;
use super::plain::{Closing, Day, Item};
use super::plugins::{MAX_FINDINGS, Plugin};
use super::pydec::Num;
use crate::diagnostic::Diagnostic;
use crate::model::Finding;
use crate::problem::Unsupported;

pub(super) const MODULE: &str = "beancount.plugins.check_closing";
pub(super) const SOURCE: &str = "<check_closing>";

pub(super) enum Run {
    Disabled,
    Generated { at: usize, balances: Vec<Item> },
    Aborted { errors_left: usize },
}

impl Run {
    pub(super) fn plan(plugins: &[Plugin], kept: &[Kept]) -> Result<Self, Unsupported> {
        let Some(at) = plugins
            .iter()
            .position(|p| matches!(p, Plugin::CheckClosing(_)))
        else {
            return Ok(Self::Disabled);
        };
        // Booking walks transactions in date order and appends the ones it keeps.
        let overflow = kept[kept.partition_point(|tx| tx.date < Day::LAST)..]
            .iter()
            .flat_map(|tx| &tx.postings)
            .filter(|p| p.closing == Closing::Marked)
            .count();
        if overflow == 0 {
            return Ok(Self::Generated {
                at,
                balances: balances(kept),
            });
        }
        // Each failed run discards its balances but consumes the markers through the one that
        // overflowed. All surviving markers are on the last day, so only their number matters.
        let scheduled: usize = plugins[at..]
            .iter()
            .filter_map(|p| match p {
                Plugin::CheckClosing(runs) => Some(runs),
                _ => None,
            })
            .sum();
        let errors_left = scheduled.min(overflow);
        if errors_left > MAX_FINDINGS {
            return Err(Unsupported::CHECK_CLOSING_LIMIT);
        }
        Ok(Self::Aborted { errors_left })
    }

    pub(super) fn balances(&self) -> &[Item] {
        match self {
            Self::Generated { balances, .. } => balances,
            _ => &[],
        }
    }

    pub(super) fn generated_at(&self) -> Option<usize> {
        match self {
            Self::Generated { at, balances } if !balances.is_empty() => Some(*at),
            _ => None,
        }
    }

    pub(super) fn findings(&mut self, runs: usize) -> impl Iterator<Item = Finding> {
        let errors = match self {
            Self::Aborted { errors_left } => {
                let errors = runs.min(*errors_left);
                *errors_left -= errors;
                errors
            }
            _ => 0,
        };
        (0..errors).map(|_| Diagnostic::PluginDateOverflow { name: MODULE }.at("<load>", 0, None))
    }
}

fn balances(kept: &[Kept]) -> Vec<Item> {
    kept.iter()
        .filter_map(|tx| Some((tx.date.next()?, &tx.postings)))
        .flat_map(|(date, postings)| {
            postings
                .iter()
                .filter(|p| p.closing == Closing::Marked)
                .map(move |p| Item::Balance {
                    date,
                    line: 0,
                    account: p.account.clone(),
                    expected: Num::zero(),
                    tolerance: None,
                    currency: p.currency.clone(),
                })
        })
        .collect()
}
