//! Booking one transaction the way the reference tool does: per-unit prices and costs, the
//! amount of an elided posting, the balance check, and the order of the postings.
//! See spec/beancount/numbers-and-interpolation.md and spec/beancount/lots-and-booking.md.
//!
//! The lot matching itself is the booking crate's (through `lima.rs`); the figures are ours.

use super::lima::{Books, Feed, FeedCost, FeedPrice, Rows};
use super::plain::{BookFailure, Closing, Day, Lot, RawPosting, RawTransaction, Written};
use super::pydec::Num as Decimal;
use crate::diagnostic::BookingReason;
use crate::problem::Unsupported;
use foldhash::HashMap;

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
    pub closing: Closing,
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

/// The precision of each currency among the amounts written in it: the fewest places, those
/// written as integers aside. What is left out is rounded to it.
pub(super) fn fewest_places<'a>(
    written: impl Iterator<Item = (Option<&'a Decimal>, Option<&'a str>)>,
) -> HashMap<&'a str, u32> {
    let mut places: HashMap<&str, u32> = HashMap::default();
    for (units, currency) in written {
        if let (Some(units), Some(currency)) = (units, currency)
            && units.places() > 0
        {
            let entry = places.entry(currency).or_insert(units.places());
            *entry = (*entry).min(units.places());
        }
    }
    places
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

/// The posting as booking is given it, what it leaves out still open.
///
/// What is ours to refuse hides the whole journal, so it is not refused here: the errors booking
/// finds are the journal's own and come first. The posting goes in all the same, marked.
fn feed_of(p: &RawPosting) -> Feed {
    let mut refused = None;
    // A total which cannot be divided stands as it is for the figure of each unit.
    let cost = cost_of(p).unwrap_or_else(|_| {
        refused = Some(Unsupported::NUMBER_TOO_PRECISE);
        p.cost.as_ref().map(|c| FeedCost {
            per_unit: c.total.clone(),
            currency: c.currency.clone(),
            date: c.date,
            label: c.label.clone(),
        })
    });
    let price = p.price.as_ref().map(|price| {
        let number = match &price.number {
            // On no units it is a price of nothing, which no division gives.
            Some(_) if price.total && p.units.as_ref().is_some_and(Decimal::is_zero) => {
                Some(Decimal::zero())
            }
            Some(number) if price.total => {
                let divided = p.units.as_ref().and_then(|units| per_unit(number, units));
                if divided.is_none() {
                    refused = Some(Unsupported::NUMBER_TOO_PRECISE);
                }
                Some(divided.unwrap_or_else(|| number.clone()))
            }
            number => number.clone(),
        };
        // The reference does not map a price to work out next to a cost, and crashes on no units
        // with one.
        let open = price.number.is_none() || price.currency.is_none();
        let no_units = price.number.is_none() && p.units.as_ref().is_some_and(Decimal::is_zero);
        if (open && p.cost.is_some()) || no_units {
            refused = Some(Unsupported::INFERRED_PRICE);
        }
        FeedPrice {
            per_unit: number,
            currency: price.currency.clone(),
        }
    });
    Feed {
        account: p.account.clone(),
        units: p.units.clone(),
        currency: p.currency.clone(),
        cost,
        price,
        refused,
        stands_in: false,
    }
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

/// Lines of the postings with zero units and a cost written per unit (`0 BTC {10 EUR}`): the
/// reference rejects each as a booking error but still lists the transaction
/// (spec/beancount/check-errors.md, "Zero units at a cost"). So it does for units left out which
/// round to zero, of which `booked` has a row.
///
/// A cost with a total (`{{10 EUR}}`, or `{1 # 5 EUR}`) is left out on purpose: the reference
/// crashes on zero units with a total cost, so the rule was never probed for it. Such a posting
/// cannot reach here anyway, because `feed_of` divides the total by the units and marks it to be
/// refused (`number-too-precise`) when they are zero. We refuse what we cannot check rather than guess.
pub(super) fn zero_units_at_cost<'a>(
    tx: &'a RawTransaction,
    booked: &'a Booked,
) -> impl Iterator<Item = u32> + 'a {
    tx.postings
        .iter()
        .filter(|p| {
            let zero = match &p.units {
                Some(units) => units.is_zero(),
                None => booked
                    .postings
                    .iter()
                    .any(|b| b.line == p.line && b.units.is_zero()),
            };
            zero && p
                .cost
                .as_ref()
                .is_some_and(|c| c.per_unit.is_some() && c.total.is_none())
        })
        .map(|p| p.line)
}

/// What the reference says of a posting as it reads the file, before it books anything, in its
/// order.
///
/// A price written with a minus sign (`@ -12 EUR`, `@@ -60 EUR`) is reported with the parse errors,
/// in file order and before every booking error (spec/beancount/check-order.md,
/// `negative-price-order.beancount`). Next to a cost the transaction is kept, with the price
/// without its sign (`negative-price-beside-cost.beancount`); without one booking
/// rejects it. So is a total price on units left out
/// (spec/beancount/lots-and-booking.md, `booking-negative-total-units-left-out.beancount`).
///
/// A cost and a price that write two different currencies are reported the same way, after the
/// negative price, and the transaction is booked as without the error
/// (spec/beancount/check-errors.md, `cost-price-currency-forms.beancount`). Such a total price is
/// dropped before this is looked at (`cost-price-currency-total-units-left-out.beancount`).
pub(super) fn said_on_reading(p: &RawPosting) -> impl Iterator<Item = BookingReason> + use<> {
    let negative = has_negative_price(p).then_some(BookingReason::NegativePrice);
    let currencies = has_two_currencies(p).then_some(BookingReason::CostAndPriceCurrenciesDiffer);
    let total = p
        .total_without_units
        .map(|_| BookingReason::CannotInferUnits);
    negative.into_iter().chain(currencies).chain(total)
}

/// Whether the cost and the price both write a currency, and not the same one.
fn has_two_currencies(p: &RawPosting) -> bool {
    let cost = p.cost.as_ref().and_then(|cost| cost.currency.as_ref());
    let price = p.price.as_ref().and_then(|price| price.currency.as_ref());
    matches!((cost, price), (Some(cost), Some(price)) if cost != price)
}

/// Whether the posting has a price written with a number below zero.
pub(super) fn has_negative_price(p: &RawPosting) -> bool {
    p.total_without_units == Some(Written::Negative)
        || p.price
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
                    stands_in: true,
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

/// The rows and, for each posting fed to the crate, the posting as written it comes from.
type Crate = (Rows, Vec<usize>);

/// What the booking crate makes of a transaction.
fn through_the_crate(
    books: &mut Books,
    date: Day,
    tx: &RawTransaction,
) -> Result<Crate, BookFailure> {
    let mut feeds: Vec<Feed> = tx.postings.iter().map(feed_of).collect();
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
    Ok((rows, origins))
}

/// Add a weight to the sum of its currency. The first term is the sum as it is: adding it to a
/// zero would drop the positive exponent of `(50 / 0.5)` (`1.0E+2`). A sum that reaches zero starts
/// again: the places of the terms before it are forgotten (numbers-and-interpolation.md, "A sum
/// that reaches zero").
fn add_weight(sums: &mut HashMap<String, Decimal>, currency: &str, weight: Decimal) {
    let sum = match sums.get(currency) {
        Some(sum) => sum.add(&weight),
        None => weight,
    };
    if sum.is_zero() {
        sums.remove(currency);
    } else {
        sums.insert(currency.to_string(), sum);
    }
}

/// Whether booking filled in a number of this posting: its units, its price, or the cost of a lot
/// it opens. A sale at `{}` takes its cost from the lots held, which is not working it out.
fn worked_out(raw: &RawPosting, lot: Option<&Lot>) -> bool {
    raw.units.is_none()
        || raw.price.as_ref().is_some_and(|p| p.number.is_none())
        || lot.is_some_and(|lot| lot.opened)
            && raw
                .cost
                .as_ref()
                .is_some_and(|c| c.per_unit.is_none() && c.total.is_none())
}

pub(super) fn book(
    books: &mut Books,
    date: Day,
    tx: &RawTransaction,
) -> Result<Booked, BookFailure> {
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
    let (Rows { rows, currencies }, origins) = match books.book_plain(&tx.postings) {
        // Each row is the posting as written.
        Some(rows) => (rows, Vec::new()),
        None => through_the_crate(books, date, tx)?,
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
            let elided = raw.units.is_none() && raw.cost.is_none() && raw.price.is_none();
            let group = weight_currency(&row.currency, row.lot.as_ref(), row.price.as_ref());
            Slot {
                origin,
                units: row.units,
                currency: row.currency,
                lot: row.lot,
                price: row.price,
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

    let places = fewest_places(
        tx.postings
            .iter()
            .map(|p| (p.units.as_ref(), p.currency.as_deref())),
    );

    // What an elided posting takes is what the others leave.
    let mut sums: HashMap<String, Decimal> = HashMap::default();
    for slot in slots.iter().filter(|s| !s.elided) {
        add_weight(&mut sums, &slot.group, weight(slot));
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
    }

    // An elided posting whose amount is exactly zero is not kept; one that only rounds to zero
    // stays, as `0.00` or `-0.00` (numbers-and-interpolation.md).
    slots.retain(|s| !(s.elided && s.exact_zero));

    // What is left over is added up again, with every posting in its place, the elided one at its
    // own: a sum is kept to 28 digits, and its last one depends on the order.
    let mut sums: HashMap<String, Decimal> = HashMap::default();
    for slot in &slots {
        add_weight(&mut sums, &slot.group, weight(slot));
    }

    // The tolerance is judged on the postings as booked, in the currency they are in, whether or
    // not they wrote it: a commodity taken from the account, a plain amount without one, the lots
    // a sale took. One in which a number was worked out does not count.
    let tolerated = fewest_places(
        slots
            .iter()
            .filter(|s| !worked_out(&tx.postings[s.origin], s.lot.as_ref()))
            .map(|s| (Some(&s.units), Some(s.currency.as_str()))),
    );

    // Balance: every currency within half of its last place; none written means exact.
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
        let over = match tolerated.get(currency) {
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

    // Postings of one currency stay together, in the order booking took the groups.
    slots.sort_by_key(|s| {
        currencies
            .iter()
            .position(|currency| *currency == s.group)
            .unwrap_or(usize::MAX)
    });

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
                closing: raw.closing,
                // One written with a minus sign is reported, and counts without it.
                price: s.price.map(|(price, currency)| (price.abs(), currency)),
            }
        })
        .collect();
    Ok(Booked {
        postings,
        residuals,
    })
}
