//! The account directives visible at each plugin line.

use super::auto_accounts::{self, Account, Open};
use super::check::Kept;
use super::close_tree::{self, Closes};
use super::leafonly::{self, Offense};
use super::plain::{Item, Read};
use super::plugins::{MAX_FINDINGS, Plugin};
use foldhash::HashMap;
use std::collections::BTreeMap;

/// The written directives, or the effective closes with this prefix of generated directives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Stage {
    Written,
    Expanded(usize),
}

/// At most two expansions matter: only `auto_accounts` can add opens between them.
pub(super) struct AccountPlugins<'a> {
    closes: Closes,
    expansions: [Option<(usize, Stage)>; 2],
    at_auto: Option<(Stage, Vec<(&'a str, Account)>)>,
    pub(super) added: Vec<Item>,
}

impl<'a> AccountPlugins<'a> {
    pub(super) fn new(
        plugins: &[Plugin],
        items: &[&[Item]],
        reads: &'a [Read],
        kept: &'a [Kept],
    ) -> Self {
        let auto = plugins.iter().position(|&p| p == Plugin::AutoAccounts);
        let mut closes = Closes::default();
        let mut trees = plugins
            .iter()
            .enumerate()
            .filter_map(|(line, &p)| (p == Plugin::CloseTree).then_some(line));
        let first = trees.next();
        let before = first
            .filter(|&line| auto.is_none_or(|auto| line < auto))
            .map(|line| (line, Stage::Expanded(closes.expand(items, &[]))));
        let mut at_auto = auto.map(|_| {
            let stage = before.map_or(Stage::Written, |(_, stage)| stage);
            (
                stage,
                auto_accounts::collect(reads, kept, Self::view(&closes, stage)),
            )
        });
        let added = at_auto
            .as_mut()
            .map_or_else(Vec::new, |(_, accounts)| auto_accounts::opens(accounts));
        let expansions = match before {
            None => [
                first.map(|line| (line, Stage::Expanded(closes.expand(items, &added)))),
                None,
            ],
            Some(before) => {
                let next = if added.is_empty() { None } else { trees.next() };
                [
                    Some(before),
                    next.map(|line| (line, Stage::Expanded(closes.expand(items, &added)))),
                ]
            }
        };
        Self {
            closes,
            expansions,
            at_auto,
            added,
        }
    }

    pub(super) fn stage(&self, line: usize) -> Stage {
        self.expansions
            .iter()
            .rev()
            .flatten()
            .find_map(|&(at, stage)| (at < line).then_some(stage))
            .unwrap_or(Stage::Written)
    }

    pub(super) fn closes_at(&self, line: usize) -> Option<close_tree::View<'_>> {
        Self::view(&self.closes, self.stage(line))
    }

    fn view(closes: &Closes, stage: Stage) -> Option<close_tree::View<'_>> {
        match stage {
            Stage::Written => None,
            Stage::Expanded(generated) => Some(closes.view(generated)),
        }
    }

    /// Compute one report for each distinct close view, paying for every line that emits it.
    pub(super) fn leaf_reports(
        &mut self,
        plugins: &[Plugin],
        reads: &'a [Read],
        kept: &'a [Kept],
    ) -> Option<BTreeMap<Stage, Vec<Offense<'a>>>> {
        let mut counts = BTreeMap::new();
        for (line, &plugin) in plugins.iter().enumerate() {
            if plugin == Plugin::LeafOnly {
                *counts.entry(self.stage(line)).or_insert(0) += 1;
            }
        }
        let mut at_auto = self.at_auto.take();
        let generated: HashMap<_, _> = at_auto
            .as_ref()
            .filter(|(at_auto, _)| counts.keys().any(|stage| stage > at_auto))
            .into_iter()
            .flat_map(|(_, accounts)| accounts)
            .filter_map(|&(name, ref state)| match state.open {
                Some(open @ Open::Generated(_)) => Some((name, open)),
                _ => None,
            })
            .collect();
        let mut budget = MAX_FINDINGS;
        let mut reports = BTreeMap::new();
        for (stage, runs) in counts {
            let accounts = if let Some((_, accounts)) = at_auto.take_if(|(at, _)| *at == stage) {
                accounts
            } else {
                let mut accounts =
                    auto_accounts::collect(reads, kept, Self::view(&self.closes, stage));
                for (name, state) in &mut accounts {
                    state.open = state.open.or_else(|| generated.get(name).copied());
                }
                accounts
            };
            let offenses = leafonly::offenses(accounts, budget / runs)?;
            budget -= offenses.len() * runs;
            reports.insert(stage, offenses);
        }
        Some(reports)
    }
}
