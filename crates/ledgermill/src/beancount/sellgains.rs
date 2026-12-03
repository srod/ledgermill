//! The `beancount.plugins.sellgains` plugin: an error on a transaction whose cash and gains are not
//! what the prices of its sales say (spec/beancount/sellgains.md).
//!
//! Per transaction it adds up what the postings at a cost and a price should bring in (`expected`)
//! and the weight of the postings that are money (`proceeds`), and reports the transaction when the
//! two differ in some currency by more than one unit of the last place of the coarsest amount
//! written in it. Nothing is changed: the entries are only looked at.

use super::book::BookedPosting;
use super::check;
use super::pydec::Num;
use crate::model::AccountRoots;
use serde_json::{Value, json};

/// The module name that turns the plugin on.
pub(super) const MODULE: &str = "beancount.plugins.sellgains";

/// An amount per currency, no currency twice and no zero.
type Sums = Vec<(String, Num)>;

/// What a reported transaction expected, got, and how far apart the two are.
pub(super) struct Mismatch {
    expected: Sums,
    proceeds: Sums,
    difference: Sums,
}

impl Mismatch {
    /// The three sums for a finding: a list of `{commodity, quantity}` each.
    pub(super) fn details(&self) -> Value {
        let list = |sums: &Sums| -> Vec<Value> {
            sums.iter()
                .map(|(c, n)| json!({ "commodity": c, "quantity": n.plain() }))
                .collect()
        };
        json!({
            "expected": list(&self.expected),
            "proceeds": list(&self.proceeds),
            "difference": list(&self.difference),
        })
    }
}

/// Add `value` to the sum of `currency`. A sum that reaches zero is dropped, so the places of the
/// terms before it are forgotten, as booking does (numbers-and-interpolation.md).
fn add(sums: &mut Sums, currency: &str, value: Num) {
    match sums.iter_mut().position(|(c, _)| c == currency) {
        Some(at) => {
            if let Some((_, sum)) = sums.get_mut(at) {
                *sum = sum.add(&value);
                if sum.is_zero() {
                    sums.remove(at);
                }
            }
        }
        None if value.is_zero() => {}
        None => sums.push((currency.to_string(), value)),
    }
}

fn of<'a>(sums: &'a Sums, currency: &str) -> Option<&'a Num> {
    sums.iter().find(|(c, _)| c == currency).map(|(_, n)| n)
}

/// The message lists these currencies first, in this order, and the others as written.
fn rank(currency: &str) -> usize {
    ["USD", "EUR", "JPY", "CAD", "GBP"]
        .iter()
        .position(|c| *c == currency)
        .unwrap_or(5)
}

/// Whether the posting's account is under one of the roots whose postings are money: not
/// `Income`, and not a root that is none of the four. Tested on the names the file ends with.
fn is_proceeds(account: &str, roots: &AccountRoots) -> bool {
    let root = account.split(':').next().unwrap_or(account);
    [
        &roots.assets,
        &roots.liabilities,
        &roots.equity,
        &roots.expenses,
    ]
    .iter()
    .any(|name| name.as_str() == root)
}

/// One unit of the last place of the coarsest amount written in `currency` (integers do not
/// count), which is twice the tolerance the transaction balances with; zero when none has a
/// decimal place. An amount worked out does not count: the places a sum of weights leaves in it
/// would forgive the rest of a total price that does not divide (`sellgains-proceeds.beancount`,
/// line 125).
fn limit(postings: &[BookedPosting], currency: &str) -> Num {
    postings
        .iter()
        .filter(|p| !p.elided && p.currency == currency && p.units.places() > 0)
        .min_by_key(|p| p.units.places())
        .map_or_else(Num::zero, |p| check::tolerance(&p.units, None))
}

/// Check one transaction as booking left it. `None` when it is fine, has no sale, or has a posting
/// at a cost and no price (such a transaction is not checked at all).
pub(super) fn check(postings: &[BookedPosting], roots: &AccountRoots) -> Option<Mismatch> {
    if postings
        .iter()
        .any(|p| p.lot.is_some() && p.price.is_none())
    {
        return None;
    }
    // A price of zero expects nothing but the transaction is a sale all the same.
    if !postings
        .iter()
        .any(|p| p.lot.is_some() && p.price.is_some())
    {
        return None;
    }
    let mut expected = Sums::new();
    let mut proceeds = Sums::new();
    for p in postings {
        match (&p.lot, &p.price) {
            // The price counts without its sign: a negative one is a booking error the plugin
            // does not look at.
            (Some(_), Some((price, currency))) => {
                add(&mut expected, currency, p.units.negated().mul(&price.abs()));
            }
            (None, _) if is_proceeds(&p.account, roots) => match &p.price {
                Some((price, currency)) => add(&mut proceeds, currency, p.units.mul(price)),
                None => add(&mut proceeds, &p.currency, p.units.clone()),
            },
            _ => {}
        }
    }

    let mut difference = Sums::new();
    let mut reported = false;
    let currencies = expected.iter().chain(&proceeds).map(|(c, _)| c.as_str());
    let mut seen: Vec<&str> = Vec::new();
    for currency in currencies {
        if seen.contains(&currency) {
            continue;
        }
        seen.push(currency);
        let gap = match (of(&expected, currency), of(&proceeds, currency)) {
            (Some(e), Some(p)) => e.sub(p),
            (Some(e), None) => e.clone(),
            (None, Some(p)) => p.negated(),
            (None, None) => continue,
        };
        if !check::within_tolerance(&gap, &limit(postings, currency)) {
            reported = true;
        }
        add(&mut difference, currency, gap);
    }
    if !reported {
        return None;
    }
    for sums in [&mut expected, &mut proceeds, &mut difference] {
        sums.sort_by_key(|(c, _)| rank(c));
    }
    Some(Mismatch {
        expected,
        proceeds,
        difference,
    })
}
