//! The built-in plugins a `plugin` line can name: the one table of them, so that a new plugin adds
//! its own module and one entry here, and the prescan, the refusal text and `format` all follow.

use super::{
    auto_accounts, check_commodity, implicit_prices, leafonly, noduplicates, sellgains,
    unique_prices,
};
use crate::problem::Unsupported;

/// Upper bound on the errors one plugin reports over all its runs, so a file repeating the plugin
/// line cannot exhaust memory.
pub(super) const MAX_FINDINGS: usize = 1_000_000;

/// A plugin ledgermill runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Plugin {
    AutoAccounts,
    CheckCommodity,
    ImplicitPrices,
    LeafOnly,
    NoDuplicates,
    SellGains,
    UniquePrices,
}

/// How many `plugin` lines naming one module are read before the ledger is refused, so that
/// repeating a line thousands of times cannot exhaust memory.
pub(super) struct Limit {
    pub lines: usize,
    /// The `construct` of the refusal.
    pub construct: Unsupported,
}

pub(super) struct Supported {
    pub module: &'static str,
    pub plugin: Plugin,
    /// Naming it again changes nothing: one entry in the list of plugins asked for is enough.
    pub once: bool,
    pub limit: Option<Limit>,
}

/// Every supported module, in the order the refusal text names them.
pub(super) const SUPPORTED: &[Supported] = &[
    Supported {
        module: auto_accounts::MODULE,
        plugin: Plugin::AutoAccounts,
        once: true,
        limit: None,
    },
    Supported {
        module: check_commodity::MODULE,
        plugin: Plugin::CheckCommodity,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::CHECK_COMMODITY_LIMIT,
        }),
    },
    Supported {
        module: implicit_prices::MODULE,
        plugin: Plugin::ImplicitPrices,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::IMPLICIT_PRICES_LIMIT,
        }),
    },
    Supported {
        module: leafonly::MODULE,
        plugin: Plugin::LeafOnly,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::LEAF_ONLY_LIMIT,
        }),
    },
    Supported {
        module: noduplicates::MODULE,
        plugin: Plugin::NoDuplicates,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::NO_DUPLICATES_LIMIT,
        }),
    },
    Supported {
        module: sellgains::MODULE,
        plugin: Plugin::SellGains,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::SELL_GAINS_LIMIT,
        }),
    },
    Supported {
        module: unique_prices::MODULE,
        plugin: Plugin::UniquePrices,
        once: false,
        limit: Some(Limit {
            lines: 256,
            construct: Unsupported::UNIQUE_PRICES_LIMIT,
        }),
    },
];

/// The entry of a module name as written, if it is supported.
pub(super) fn named(module: &str) -> Option<&'static Supported> {
    SUPPORTED.iter().find(|s| s.module == module)
}

/// How many times `plugin` is asked for in `plugins` (one entry per `plugin` line).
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
