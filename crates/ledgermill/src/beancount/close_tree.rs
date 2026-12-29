//! The effective closes after `close_tree` (spec/beancount/close-tree.md).

use super::plain::{Day, Item};
use foldhash::{HashMap, HashSet};

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.close_tree";
/// The source of a generated close.
pub(super) const SOURCE: &str = "<beancount.plugins.close_tree>";

/// Which written closes disappear and which closes the plugin adds.
#[derive(Default)]
pub(super) struct Closes {
    removed: HashSet<(usize, u32)>,
    generated: Vec<Item>,
}

/// A plugin sees only the closes generated before its own line.
#[derive(Clone, Copy)]
pub(super) struct View<'a> {
    removed: &'a HashSet<(usize, u32)>,
    pub(super) generated: &'a [Item],
}

#[derive(Default)]
struct Account {
    opened: bool,
    closed: Option<Day>,
}

impl Closes {
    pub(super) fn expand(&mut self, items: &[&[Item]], added: &[Item]) -> usize {
        let written = || {
            items
                .iter()
                .enumerate()
                .flat_map(|(file, items)| items.iter().map(move |item| (file, item)))
        };
        let mut accounts: HashMap<&str, Account> = HashMap::default();
        for item in written()
            .filter(|&(file, item)| self.view(self.generated.len()).retains_item(file, item))
            .map(|(_, item)| item)
            .chain(&self.generated)
            .chain(added)
        {
            match item {
                Item::Open { account, .. } => accounts.entry(account).or_default().opened = true,
                Item::Close { account, date, .. } => {
                    let closed = &mut accounts.entry(account).or_default().closed;
                    *closed = Some(closed.map_or(*date, |previous| previous.min(*date)));
                }
                _ => {}
            }
        }
        if accounts.values().all(|state| state.closed.is_none()) {
            return self.generated.len();
        }
        self.removed.extend(written().filter_map(|(file, item)| {
            match item {
                Item::Close { account, line, .. }
                    if accounts
                        .get(account.as_str())
                        .is_some_and(|state| !state.opened) =>
                {
                    Some((file, *line))
                }
                _ => None,
            }
        }));

        // Component order puts each subtree in one contiguous run. The stack carries the
        // earliest close of the ancestors, including closes that will themselves disappear.
        let mut ordered: Vec<_> = accounts.into_iter().collect();
        ordered.sort_unstable_by(|(a, _), (b, _)| a.split(':').cmp(b.split(':')));
        let mut ancestors: Vec<(&str, Day)> = Vec::new();
        let mut generated = Vec::new();
        for (account, state) in ordered {
            while ancestors.last().is_some_and(|(parent, _)| {
                !account
                    .strip_prefix(parent)
                    .is_some_and(|tail| tail.starts_with(':'))
            }) {
                ancestors.pop();
            }
            let inherited = ancestors.last().map(|&(_, date)| date);
            if let Some(date) = state.closed {
                ancestors.push((
                    account,
                    inherited.map_or(date, |earliest| earliest.min(date)),
                ));
            } else if let Some(date) = inherited.filter(|_| state.opened) {
                generated.push(Item::Close {
                    date,
                    line: 0,
                    account: account.to_owned(),
                });
            }
        }
        self.generated.extend(generated);
        self.generated.len()
    }

    pub(super) fn view(&self, generated: usize) -> View<'_> {
        View {
            removed: &self.removed,
            generated: &self.generated[..generated],
        }
    }
}

impl View<'_> {
    pub(super) fn retains_item(self, file: usize, item: &Item) -> bool {
        match item {
            Item::Close { line, .. } => self.retains(file, *line),
            _ => true,
        }
    }

    /// Whether a written close survives this plugin run.
    pub(super) fn retains(self, file: usize, line: u32) -> bool {
        !self.removed.contains(&(file, line))
    }
}
