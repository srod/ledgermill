//! The built-in plugins a `plugin` line can name: the one table of them, so that a new plugin adds
//! its own module and one entry here, and the prescan, the refusal text and `format` all follow.

use super::{
    auto_accounts, check_closing, check_commodity, close_tree, implicit_prices, leafonly,
    noduplicates, sellgains, unique_prices,
};
use crate::problem::Unsupported;

/// Upper bound on the errors one plugin reports over all its runs, so a file repeating the plugin
/// line cannot exhaust memory.
pub(super) const MAX_FINDINGS: usize = 1_000_000;

/// A plugin ledgermill runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plugin {
    AutoAccounts,
    CheckClosing(usize),
    CheckCommodity,
    CloseTree,
    ImplicitPrices,
    LeafOnly,
    NoDuplicates,
    SellGains,
    UniquePrices,
}

enum Repeat {
    Once,
    Closing,
    /// Only a new open from `auto_accounts` can make another run change anything.
    PerOpenStage,
    Limited {
        lines: usize,
        construct: Unsupported,
    },
}

pub(super) struct Supported {
    pub module: &'static str,
    plugin: Plugin,
    repeat: Repeat,
}

/// Every supported module, in the order the refusal text names them.
pub(super) const SUPPORTED: &[Supported] = &[
    Supported {
        module: auto_accounts::MODULE,
        plugin: Plugin::AutoAccounts,
        repeat: Repeat::Once,
    },
    Supported {
        module: check_closing::MODULE,
        plugin: Plugin::CheckClosing(1),
        repeat: Repeat::Closing,
    },
    Supported {
        module: check_commodity::MODULE,
        plugin: Plugin::CheckCommodity,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::CHECK_COMMODITY_LIMIT,
        },
    },
    Supported {
        module: close_tree::MODULE,
        plugin: Plugin::CloseTree,
        repeat: Repeat::PerOpenStage,
    },
    Supported {
        module: implicit_prices::MODULE,
        plugin: Plugin::ImplicitPrices,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::IMPLICIT_PRICES_LIMIT,
        },
    },
    Supported {
        module: leafonly::MODULE,
        plugin: Plugin::LeafOnly,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::LEAF_ONLY_LIMIT,
        },
    },
    Supported {
        module: noduplicates::MODULE,
        plugin: Plugin::NoDuplicates,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::NO_DUPLICATES_LIMIT,
        },
    },
    Supported {
        module: sellgains::MODULE,
        plugin: Plugin::SellGains,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::SELL_GAINS_LIMIT,
        },
    },
    Supported {
        module: unique_prices::MODULE,
        plugin: Plugin::UniquePrices,
        repeat: Repeat::Limited {
            lines: 256,
            construct: Unsupported::UNIQUE_PRICES_LIMIT,
        },
    },
];

/// The entry of a module name as written, if it is supported.
pub(super) fn named(module: &str) -> Option<&'static Supported> {
    SUPPORTED.iter().find(|s| s.module == module)
}

/// The effective plugin schedule, bounded even if the journal repeats a line indefinitely.
#[derive(Default)]
pub(super) struct Schedule {
    pub(super) plugins: Vec<Plugin>,
    expanded: bool,
}

impl Schedule {
    /// Record a plugin at its declaration, returning a refusal only on the first excess line.
    pub(super) fn record(&mut self, supported: &Supported) -> Option<Unsupported> {
        let plugin = supported.plugin;
        match supported.repeat {
            Repeat::Once if !self.plugins.contains(&plugin) => {
                self.plugins.push(plugin);
                if plugin == Plugin::AutoAccounts {
                    self.expanded = false;
                }
            }
            Repeat::Closing => {
                if let Some(Plugin::CheckClosing(runs)) = self.plugins.last_mut() {
                    *runs += 1;
                } else {
                    self.plugins.push(plugin);
                }
            }
            Repeat::PerOpenStage if !self.expanded => {
                self.plugins.push(plugin);
                self.expanded = true;
            }
            Repeat::Limited { lines, construct } => {
                let seen = lines_of(&self.plugins, plugin);
                if seen <= lines {
                    self.plugins.push(plugin);
                    return (seen == lines).then_some(construct);
                }
            }
            _ => {}
        }
        None
    }
}

/// How many scheduled runs of `plugin` appear in `plugins`.
pub(super) fn lines_of(plugins: &[Plugin], plugin: Plugin) -> usize {
    plugins.iter().filter(|&&p| p == plugin).count()
}

/// The message of a refused `plugin` line: the supported modules are named from the table.
pub(crate) fn refusal_message() -> String {
    let names: Vec<&str> = SUPPORTED.iter().map(|s| s.module).collect();
    let list = match names.split_last() {
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    };
    format!("This plugin is not supported: only {list} are, without a configuration string.")
}
