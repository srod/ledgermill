//! Booking one transaction the way the reference tool does: per-unit prices and costs, the
//! amount of an elided posting, the balance check, and the order of the postings.
//! See spec/beancount/numbers-and-interpolation.md and spec/beancount/lots-and-booking.md.
//!
//! The lot matching itself is the booking crate's (through `lima.rs`); the figures are ours.

use super::lima::{Books, Feed, FeedCost};
use super::plain::{BookFailure, Day, Lot, RawPosting, RawPrice, RawTransaction, Row};
use super::pydec::Num as Decimal;
use crate::diagnostic::BookingReason;
use crate::problem::Unsupported;
use foldhash::HashMap;
use std::borrow::Cow;

/// A posting after booking: one row of the postings table.
#[derive(Debug, Clone)]
pub(super) struct BookedPosting {
    pub account: String,
    pub flag: Option<char>,
    pub line: u32,
    pub units: Decimal,
    /// The units are a zero worked out from a negative amount: Decimal keeps that sign and
    /// prints `-0.00` (an elided posting that rounds to zero, numbers-and-interpolation.md).
    pub negative_zero: bool,
    /// The amount was left out in the source and worked out here.
    pub elided: bool,
    pub currency: String,
    pub lot: Option<Lot>,
    /// The price per unit and its currency.
    pub price: Option<(Decimal, String)>,
}

pub(super) struct Booked {
    pub postings: Vec<BookedPosting>,
    /// Currencies whose postings do not add up to zero, with the residual.
    pub residuals: Vec<(String, Decimal)>,
}

/// `number / |units|`, the per-unit figure of a total.
fn per_unit(total: &Decimal, units: &Decimal) -> Option<Decimal> {
    total.div(&units.abs())
}

/// The posting's cost as the crate is given it: per unit, a written total divided by the units.
fn cost_of(p: &RawPosting) -> Result<Option<FeedCost>, BookFailure> {
    let Some(c) = &p.cost else {
        return Ok(None);
    };
    let from_total = match (&c.total, p.units.as_ref()) {
        (Some(total), Some(units)) => {
            // A cost per unit is written plainly, unlike a price per unit.
            Some(
                per_unit(total, units)
                    .ok_or(BookFailure::TooPrecise)?
                    .without_positive_exponent(),
            )
        }
        _ => None,
    };
    let per = match (&c.per_unit, from_total) {
        (Some(p), Some(t)) => Some(p.add(&t)),
        (Some(p), None) => Some(p.clone()),
        (None, t) => t,
    };
    Ok(Some(FeedCost {
        per_unit: per,
        currency: c.currency.clone(),
        date: c.date,
        label: c.label.clone(),
    }))
}

/// What matching lots reads of a posting, which may still lack what balancing gives: a total that
/// cannot be divided is left out, and only a price's currency counts.
fn feed_to_match(p: &RawPosting) -> Feed {
    let cost = cost_of(p).unwrap_or_else(|_| {
        p.cost.as_ref().map(|c| FeedCost {
            per_unit: None,
            currency: c.currency.clone(),
            date: c.date,
            label: c.label.clone(),
        })
    });
    let price = p
        .price
        .as_ref()
        .and_then(|price| Some((Decimal::zero(), price.currency.clone()?)));
    Feed {
        account: p.account.clone(),
        units: p.units.clone(),
        currency: p.currency.clone(),
        cost,
        price,
    }
}

fn feed_of(p: &RawPosting) -> Result<Feed, BookFailure> {
    let cost = cost_of(p)?;
    let price = match &p.price {
        None => None,
        Some(RawPrice {
            number: Some(number),
            total,
            currency: Some(currency),
        }) => {
            if *total {
                let units = p.units.as_ref().ok_or(BookFailure::TooPrecise)?;
                let value = per_unit(number, units).ok_or(BookFailure::TooPrecise)?;
                Some((value, currency.clone()))
            } else {
                Some((number.clone(), currency.clone()))
            }
        }
        // `infer` fills every part in before a posting is fed.
        Some(_) => return Err(BookFailure::Unsupported(Unsupported::InferredPrice)),
    };
    Ok(Feed {
        account: p.account.clone(),
        units: p.units.clone(),
        currency: p.currency.clone(),
        cost,
        price,
    })
}

fn is_auto(p: &RawPosting) -> bool {
    p.units.is_none() && p.currency.is_none() && p.cost.is_none() && p.price.is_none()
}

/// The posting the reference blames when several have no amount: the last of them
/// (spec/beancount/check-errors.md, "Which line a booking error is on").
fn last_auto(postings: &[RawPosting]) -> usize {
    postings.iter().rposition(is_auto).unwrap_or(0)
}

/// A row's currency for balancing: its lot's cost currency, else its price's, else its own.
fn weight_currency(
    row_currency: &str,
    lot: Option<&Lot>,
    price: Option<&(Decimal, String)>,
) -> String {
    match (lot, price) {
        (Some(lot), _) => lot.currency.clone(),
        (None, Some((_, currency))) => currency.clone(),
        (None, None) => row_currency.to_string(),
    }
}

/// A cost with no number at all (`{}`, `{EUR}`, `{"label"}`, `{date}`).
fn open_cost(p: &RawPosting) -> bool {
    p.cost
        .as_ref()
        .is_some_and(|c| c.per_unit.is_none() && c.total.is_none())
}

/// Whether every open cost of the transaction is on negative units, and nothing else is open.
fn sells_at_open_cost(tx: &RawTransaction) -> bool {
    let mut open = tx.postings.iter().filter(|p| open_cost(p)).peekable();
    open.peek().is_some()
        && open.all(|p| p.units.as_ref().is_some_and(Decimal::is_negative))
        && !tx.postings.iter().any(open_price)
}

/// A price missing its number, its currency or both.
fn open_price(p: &RawPosting) -> bool {
    p.price
        .as_ref()
        .is_some_and(|p| p.number.is_none() || p.currency.is_none())
}

/// The currency a posting balances in and its weight; a cost or price must be complete.
fn weight_of(p: &RawPosting) -> Result<(String, Decimal), BookFailure> {
    let (Some(units), Some(currency)) = (&p.units, &p.currency) else {
        return Err(BookFailure::Booking(BookingReason::TooManyMissingNumbers));
    };
    let feed = feed_of(p)?;
    match (feed.cost, feed.price) {
        (
            Some(FeedCost {
                per_unit: Some(value),
                currency: Some(cost_currency),
                ..
            }),
            _,
        ) => Ok((cost_currency, units.mul(&value))),
        (Some(_), _) => Err(BookFailure::Unsupported(Unsupported::InferredCost)),
        (None, Some((value, price_currency))) => Ok((price_currency, units.mul(&value))),
        (None, None) => Ok((currency.clone(), units.clone())),
    }
}

/// Work out the one cost (on a posting that adds a lot) or price that is left to balancing, as
/// the figure that makes the other postings of its currency add up to zero
/// (spec/beancount/inferred-cost-and-price.md). Returns the transaction with it filled in.
fn infer<'t>(
    books: &Books,
    date: Day,
    tx: &'t RawTransaction,
) -> Result<Cow<'t, RawTransaction>, BookFailure> {
    // The lots of an AVERAGE account are not tracked, and `book` refuses them anyway.
    if tx.postings.iter().any(|p| books.averages(&p.account)) {
        return Ok(Cow::Borrowed(tx));
    }
    if !tx.postings.iter().any(|p| open_price(p) || open_cost(p)) {
        return Ok(Cow::Borrowed(tx));
    }
    // The reference refuses lots before it works anything out.
    let feeds: Vec<Feed> = tx.postings.iter().map(feed_to_match).collect();
    let reducing = books.reducing(&feeds).map_err(|failure| match failure {
        BookFailure::OnPosting(reason @ BookingReason::AmbiguousAutoPosting, _) => {
            BookFailure::OnPosting(reason, last_auto(&tx.postings))
        }
        other => other,
    })?;
    // An open cost is one to work out unless the posting reduces lots, which give theirs.
    let wanted: Vec<usize> = tx
        .postings
        .iter()
        .zip(reducing)
        .enumerate()
        .filter(|(_, (p, reducing))| open_price(p) || (open_cost(p) && !reducing))
        .map(|(i, _)| i)
        .collect();
    let Some(&at) = wanted.first() else {
        return Ok(Cow::Borrowed(tx));
    };
    // What the crate objects to, with the costs left open, is the journal's error and comes before
    // anything we would say. It names no posting for a count of missing numbers: `at` is it.
    let objected = |otherwise| match objection(books, date, tx, &feeds) {
        Some(BookFailure::Booking(BookingReason::TooManyMissingNumbers)) => {
            BookFailure::OnPosting(BookingReason::TooManyMissingNumbers, at)
        }
        Some(failure) => failure,
        None => otherwise,
    };
    if wanted.len() > 1 {
        return Err(objected(BookFailure::OnPosting(
            BookingReason::TooManyMissingNumbers,
            at,
        )));
    }
    let target = &tx.postings[at];
    let is_cost = open_cost(target);
    let construct = if is_cost {
        Unsupported::InferredCost
    } else {
        Unsupported::InferredPrice
    };
    let Some(units) = &target.units else {
        return Err(BookFailure::OnPosting(
            BookingReason::TooManyMissingNumbers,
            at,
        ));
    };
    let others = || tx.postings.iter().enumerate().filter(|(i, _)| *i != at);
    // A reduction with an open cost weighs what its lots cost, known only after matching.
    if others().any(|(_, p)| open_cost(p)) {
        return Err(objected(BookFailure::Unsupported(construct)));
    }
    // The reference blames the first posting of the group that lacks a number.
    if let Some((first, _)) = others().find(|(_, p)| is_auto(p) || p.units.is_none()) {
        return Err(BookFailure::OnPosting(
            if is_cost {
                BookingReason::CannotInferCurrency
            } else {
                BookingReason::TooManyMissingNumbers
            },
            at.min(first),
        ));
    }
    let mut sums: Vec<(String, Decimal)> = Vec::new();
    for (index, p) in others() {
        let (currency, weight) = weight_of(p).map_err(|e| e.on(at.min(index)))?;
        match sums.iter_mut().find(|(c, _)| *c == currency) {
            Some((_, sum)) => *sum = sum.add(&weight),
            None => sums.push((currency, weight)),
        }
    }
    let written = if is_cost {
        target
            .cost
            .as_ref()
            .and_then(|c| c.currency.clone())
            .or_else(|| target.price.as_ref().and_then(|p| p.currency.clone()))
    } else {
        target.price.as_ref().and_then(|p| p.currency.clone())
    };
    let group = match (written, sums.as_slice()) {
        (Some(currency), _) => currency,
        (None, [(currency, _)]) => currency.clone(),
        _ => {
            return Err(BookFailure::OnPosting(
                BookingReason::CannotInferCurrency,
                at,
            ));
        }
    };
    let sum = sums
        .iter()
        .find(|(c, _)| *c == group)
        .map_or_else(Decimal::zero, |(_, s)| s.clone());
    // A price written with its number needs no figure, only the currency.
    let needs_figure = is_cost || target.price.as_ref().is_some_and(|p| p.number.is_none());
    let value = if !needs_figure {
        Decimal::zero()
    } else if units.is_zero() {
        // Nothing is added, so a payment is left unbalanced (the reference says so). With a price,
        // or with nothing to pay, the reference crashes or was not probed: refuse.
        if is_cost && !sum.is_zero() {
            Decimal::zero()
        } else {
            return Err(objected(BookFailure::Unsupported(construct)));
        }
    } else if sum.is_zero() {
        Decimal::zero()
    } else {
        sum.negated().div(units).ok_or(BookFailure::TooPrecise)?
    };
    let mut out = tx.clone();
    let slot = &mut out.postings[at];
    if is_cost {
        if value.is_negative() {
            return Err(BookFailure::OnPosting(BookingReason::NegativeCost, at));
        }
        if let Some(cost) = slot.cost.as_mut() {
            cost.per_unit = Some(value);
            cost.currency = Some(group);
        }
    } else if let Some(price) = slot.price.as_mut() {
        if price.number.is_none() {
            price.number = Some(value.abs());
            price.total = false;
        }
        price.currency = Some(group);
    }
    Ok(Cow::Owned(out))
}

/// Lines of the postings with zero units and a cost written per unit (`0 BTC {10 EUR}`): the
/// reference rejects each as a booking error but still lists the transaction
/// (spec/beancount/check-errors.md, "Zero units at a cost").
///
/// A cost with a total (`{{10 EUR}}`, or `{1 # 5 EUR}`) is left out on purpose: the reference
/// crashes on zero units with a total cost, so the rule was never probed for it. Such a posting
/// cannot reach here anyway, because `feed_of` divides the total by the units and refuses
/// (`number-too-precise`) when they are zero. We refuse what we cannot check rather than guess.
pub(super) fn zero_units_at_cost(tx: &RawTransaction) -> impl Iterator<Item = u32> + '_ {
    tx.postings
        .iter()
        .filter(|p| {
            p.units.as_ref().is_some_and(Decimal::is_zero)
                && p.cost
                    .as_ref()
                    .is_some_and(|c| c.per_unit.is_some() && c.total.is_none())
        })
        .map(|p| p.line)
}

/// The lines of the postings with a price written with a minus sign (`@ -12 EUR`, `@@ -60 EUR`).
/// The reference reports each as it reads the file, with the parse errors in file order and before
/// every booking error (spec/beancount/check-order.md, `negative-price-order.beancount`). Next to a
/// cost it keeps the transaction, with the price as it is (spec/beancount/sellgains.md,
/// `sellgains-negative-price.beancount`); without one booking rejects it.
pub(super) fn negative_prices(tx: &RawTransaction) -> impl Iterator<Item = u32> + '_ {
    tx.postings
        .iter()
        .filter(|p| has_negative_price(p))
        .map(|p| p.line)
}

/// Whether the posting has a price with a number below zero.
pub(super) fn has_negative_price(p: &RawPosting) -> bool {
    p.price
        .as_ref()
        .and_then(|price| price.number.as_ref())
        .is_some_and(Decimal::is_negative)
}

/// The fed postings with the elided one repeated for each currency, and which posting each comes
/// from. `None` without an elided posting.
fn expand_auto(
    tx: &RawTransaction,
    feeds: &[Feed],
    currencies: &[String],
) -> Option<(Vec<Feed>, Vec<usize>)> {
    let at = tx.postings.iter().position(is_auto)?;
    let mut expanded = Vec::new();
    let mut origins = Vec::new();
    for (i, feed) in feeds.iter().enumerate() {
        if i == at {
            for currency in currencies {
                expanded.push(Feed {
                    currency: Some(currency.clone()),
                    ..feed.clone()
                });
                origins.push(i);
            }
        } else {
            expanded.push(feed.clone());
            origins.push(i);
        }
    }
    Some((expanded, origins))
}

/// What the crate objects to in the transaction with its costs still open, the elided posting
/// repeated for each currency. Nothing is booked.
fn objection(books: &Books, date: Day, tx: &RawTransaction, feeds: &[Feed]) -> Option<BookFailure> {
    let mut tried = books.try_book(date, feeds);
    if let Err(BookFailure::SeveralCurrencies(currencies)) = &tried
        && let Some((expanded, _)) = expand_auto(tx, feeds, currencies)
    {
        tried = books.try_book(date, &expanded);
    }
    tried.err()
}

/// The rows, the postings fed to the crate and where each comes from.
type Crate = (Vec<Row>, Vec<Feed>, Vec<usize>);

/// What the booking crate makes of a transaction: the rows, the postings it was fed and, for each,
/// the posting as written it comes from.
fn through_the_crate(
    books: &mut Books,
    date: Day,
    tx: &RawTransaction,
) -> Result<Crate, BookFailure> {
    let mut feeds: Vec<Feed> = tx.postings.iter().map(feed_of).collect::<Result<_, _>>()?;
    // Which posting as written each fed posting comes from.
    let mut origins: Vec<usize> = (0..feeds.len()).collect();
    let mut rows = books.book(date, &feeds);
    // The elided posting stands for one posting per currency still to balance, in the order the
    // other postings name them, which is the order the groups are booked in.
    if let Err(BookFailure::SeveralCurrencies(currencies)) = &rows
        && let Some((expanded, expanded_origins)) = expand_auto(tx, &feeds, currencies)
    {
        feeds = expanded;
        origins = expanded_origins;
        rows = books.book(date, &feeds);
    }
    // The crate counts the postings it was fed; the reference blames them as written.
    let rows = rows.map_err(|failure| match failure {
        BookFailure::OnPosting(reason @ BookingReason::AmbiguousAutoPosting, _) => {
            BookFailure::OnPosting(reason, last_auto(&tx.postings))
        }
        BookFailure::OnPosting(reason, fed) => {
            BookFailure::OnPosting(reason, origins.get(fed).copied().unwrap_or(fed))
        }
        other => other,
    })?;
    Ok((rows, feeds, origins))
}

pub(super) fn book(
    books: &mut Books,
    date: Day,
    tx: &RawTransaction,
) -> Result<Booked, BookFailure> {
    // A sale at an open cost needs nothing worked out, which booking itself tells: `infer` would
    // run the reductions once more. A failure books nothing, and is found again below.
    let as_written = sells_at_open_cost(tx)
        .then(|| through_the_crate(books, date, tx).ok())
        .flatten();
    let filled = match as_written {
        Some(_) => Cow::Borrowed(tx),
        None => infer(books, date, tx)?,
    };
    // The reference does not list a posting of zero units whose cost was left to work out (such a
    // transaction is always rejected, as nothing balances the payment: inferred-cost-and-price.md).
    let empty_lots: Vec<usize> = tx
        .postings
        .iter()
        .enumerate()
        .filter(|(_, p)| open_cost(p) && p.units.as_ref().is_some_and(Decimal::is_zero))
        .map(|(i, _)| i)
        .collect();
    let tx = filled.as_ref();
    if tx.postings.iter().all(is_auto) {
        // Nothing to balance: a lone elided posting vanishes, two cannot be told apart.
        return match tx.postings.len() {
            0 | 1 => Ok(Booked {
                postings: Vec::new(),
                residuals: Vec::new(),
            }),
            _ => Err(BookFailure::OnPosting(
                BookingReason::AmbiguousAutoPosting,
                last_auto(&tx.postings),
            )),
        };
    }
    // A transaction of plain postings is booked without the crate.
    let (rows, feeds, origins) = match as_written {
        Some(booked) => booked,
        None => match books.book_plain(&tx.postings) {
            // No feeds: such postings have no price, and each is the posting as written.
            Some(rows) => (rows, Vec::new(), Vec::new()),
            None => through_the_crate(books, date, tx)?,
        },
    };

    // Weights, by the currency they balance in.
    struct Slot {
        origin: usize,
        units: Decimal,
        currency: String,
        lot: Option<Lot>,
        price: Option<(Decimal, String)>,
        group: String,
        elided: bool,
        negative_zero: bool,
        exact_zero: bool,
    }
    let mut slots: Vec<Slot> = rows
        .into_iter()
        .map(|row| {
            let origin = origins.get(row.origin).copied().unwrap_or(row.origin);
            let raw = &tx.postings[origin];
            let price = feeds.get(row.origin).and_then(|feed| feed.price.as_ref());
            let elided = raw.units.is_none() && raw.cost.is_none() && raw.price.is_none();
            let group = weight_currency(&row.currency, row.lot.as_ref(), price);
            Slot {
                origin,
                units: row.units,
                currency: row.currency,
                lot: row.lot,
                price: price.cloned(),
                group,
                elided,
                negative_zero: false,
                exact_zero: false,
            }
        })
        .collect();

    let weight = |s: &Slot| -> Decimal {
        match (&s.lot, &s.price) {
            (Some(lot), _) => s.units.mul(&lot.per_unit),
            (None, Some((price, _))) => s.units.mul(price),
            (None, None) => s.units.clone(),
        }
    };

    // Precision of each currency: the fewest places among the amounts written in it.
    let mut places: HashMap<&str, u32> = HashMap::default();
    for p in &tx.postings {
        if let (Some(units), Some(currency)) = (&p.units, &p.currency)
            && units.places() > 0
        {
            let entry = places.entry(currency.as_str()).or_insert(units.places());
            *entry = (*entry).min(units.places());
        }
    }

    let mut sums: HashMap<String, Decimal> = HashMap::default();
    for s in slots.iter().filter(|s| !s.elided) {
        let w = weight(s);
        // The first term is the sum as it is: adding it to a zero would drop the positive exponent
        // of `(50 / 0.5)` (`1.0E+2`).
        let sum = match sums.get(&s.group) {
            Some(sum) => sum.add(&w),
            None => w,
        };
        // A sum that reaches zero starts again: the places of the terms before it are forgotten
        // (numbers-and-interpolation.md, "A sum that reaches zero").
        if sum.is_zero() {
            sums.remove(&s.group);
        } else {
            sums.insert(s.group.clone(), sum);
        }
    }
    for s in slots.iter_mut().filter(|s| s.elided) {
        let sum = sums.get(&s.group).cloned().unwrap_or_else(Decimal::zero);
        let value = sum.negated();
        s.units = match places.get(s.group.as_str()) {
            Some(&p) => value.quantized(p),
            None => value.clone(),
        };
        s.negative_zero = s.units.is_zero() && value.is_negative();
        s.exact_zero = value.is_zero();
        let entry = sums.entry(s.group.clone()).or_insert_with(Decimal::zero);
        *entry = entry.add(&s.units);
    }
    // An elided posting whose amount is exactly zero is not kept; one that only rounds to zero
    // stays, as `0.00` or `-0.00` (numbers-and-interpolation.md).
    slots.retain(|s| !(s.elided && s.exact_zero) && !empty_lots.contains(&s.origin));

    // Balance: every currency within half of its last written place; none written means exact.
    let mut residuals: Vec<(String, Decimal)> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for s in &slots {
        if !seen.contains(&s.group.as_str()) {
            seen.push(&s.group);
        }
    }
    for currency in seen {
        let residual = sums.get(currency).cloned().unwrap_or_else(Decimal::zero);
        let magnitude = residual.abs();
        let over = match places.get(currency) {
            // |residual| > 5 * 10^-(places + 1)
            Some(&p) => {
                let five = Decimal::new(5.into(), -i64::from(p + 1));
                magnitude.cmp_value(&five) == std::cmp::Ordering::Greater
            }
            None => !magnitude.is_zero(),
        };
        if over {
            residuals.push((currency.to_string(), residual));
        }
    }

    // Postings of one currency stay together, in the order the currencies first appear among the
    // postings that have an amount.
    let mut order: Vec<String> = Vec::new();
    for s in slots
        .iter()
        .filter(|s| !s.elided)
        .chain(slots.iter().filter(|s| s.elided))
    {
        if !order.contains(&s.group) {
            order.push(s.group.clone());
        }
    }
    let rank = |group: &str| order.iter().position(|g| g == group).unwrap_or(usize::MAX);
    slots.sort_by_key(|s| rank(&s.group));

    let postings = slots
        .into_iter()
        .map(|s| {
            let raw = &tx.postings[s.origin];
            BookedPosting {
                account: raw.account.clone(),
                flag: raw.flag,
                line: raw.line,
                units: s.units,
                negative_zero: s.negative_zero,
                elided: s.elided,
                currency: s.currency,
                lot: s.lot,
                price: s.price,
            }
        })
        .collect();
    Ok(Booked {
        postings,
        residuals,
    })
}
