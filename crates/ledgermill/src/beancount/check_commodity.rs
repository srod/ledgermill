//! The `beancount.plugins.check_commodity` plugin: an error for every currency that is used and that
//! no `commodity` directive declares (spec/beancount/check-commodity.md).
//!
//! One finding per currency, naming the smallest account that uses it, or no account when only
//! `price` directives do. Nothing is changed: the entries are only looked at.

use super::book::BookedPosting;
use super::plain::Item;
use foldhash::{HashMap, HashSet};

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.check_commodity";

/// The file the reference gives these errors: they belong to no file of the journal, and keeping
/// its name makes the first error comparable with `bean-check`'s (spec/beancount/check-commodity.md).
pub(super) const PLACE: &str = "<check_commodity>";

/// What the message says in place of an account for a currency only `price` directives use.
pub(super) const PRICE_CONTEXT: &str = "Price Directive Context";

/// A currency that is used and not declared.
pub(super) struct Missing {
    pub currency: String,
    /// The smallest account that uses it; `None` when only `price` directives do.
    pub account: Option<String>,
}

/// The currencies declared and used so far.
#[derive(Default)]
pub(super) struct Uses {
    declared: HashSet<String>,
    /// The smallest account (by code point) each currency is used on.
    on_account: HashMap<String, String>,
    in_prices: HashSet<String>,
}

impl Uses {
    fn use_on(&mut self, account: &str, currency: &str) {
        match self.on_account.get_mut(currency) {
            Some(smallest) if smallest.as_str() <= account => {}
            Some(smallest) => account.clone_into(smallest),
            None => {
                self.on_account
                    .insert(currency.to_string(), account.to_string());
            }
        }
    }

    /// The currencies of a transaction as booking left it: units, cost and price.
    pub(super) fn transaction(&mut self, postings: &[BookedPosting]) {
        for p in postings {
            self.use_on(&p.account, &p.currency);
            if let Some(lot) = &p.lot {
                self.use_on(&p.account, &lot.currency);
            }
            if let Some((_, currency)) = &p.price {
                self.use_on(&p.account, currency);
            }
        }
    }

    /// The directives that are not transactions.
    pub(super) fn item(&mut self, item: &Item) {
        match item {
            Item::Commodity { currency, .. } => {
                if !self.declared.contains(currency) {
                    self.declared.insert(currency.clone());
                }
            }
            Item::Open {
                account,
                currencies,
                ..
            } => {
                for currency in currencies {
                    self.use_on(account, currency);
                }
            }
            Item::Balance {
                account, currency, ..
            } => self.use_on(account, currency),
            Item::Price {
                currency, quote, ..
            } => {
                for c in [currency, quote] {
                    if !self.in_prices.contains(c) {
                        self.in_prices.insert(c.clone());
                    }
                }
            }
            _ => {}
        }
    }

    /// What one run reports: the currencies with an account by that account and then by name, then
    /// those only prices use by name. Byte order of UTF-8 is code point order.
    pub(super) fn missing(self) -> Vec<Missing> {
        let Self {
            declared,
            on_account,
            mut in_prices,
        } = self;
        in_prices.retain(|c| !on_account.contains_key(c));
        let mut found: Vec<Missing> = on_account
            .into_iter()
            .map(|(currency, account)| (currency, Some(account)))
            .chain(in_prices.into_iter().map(|c| (c, None)))
            .filter(|(currency, _)| !declared.contains(currency))
            .map(|(currency, account)| Missing { currency, account })
            .collect();
        found.sort_by(|a, b| {
            (a.account.is_none(), &a.account, &a.currency).cmp(&(
                b.account.is_none(),
                &b.account,
                &b.currency,
            ))
        });
        found
    }
}
