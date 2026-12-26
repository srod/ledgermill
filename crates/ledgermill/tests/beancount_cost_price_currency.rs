//! A posting whose cost and price write two different currencies is reported as the file is read
//! (spec/beancount/check-errors.md, "Cost and price in two currencies"). Every expected line is the
//! reference's own, as recorded in the note or printed by `spec/beancount/show.sh`.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::{Value, json};
use support::*;

const CURRENCIES: &str = "cost-and-price-currencies-differ";

fn found(name: &str) -> Value {
    short_findings("p.beancount", &probe(name))
}

fn booking(line: u32, reason: &str) -> Value {
    json!([line, "booking-error", reason])
}

fn differ(lines: &[u32]) -> Vec<Value> {
    lines
        .iter()
        .map(|&line| booking(line, CURRENCIES))
        .collect()
}

/// `LINE ACCOUNT NUMBER CURRENCY [{cost}] [@ price]` of each posting of the transactions kept, in
/// the order listed.
fn rows(name: &str) -> Vec<String> {
    beancount_rows("p.beancount", &probe(name))
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|t| t[5].as_array().unwrap().clone())
        .map(|p| {
            let text = |v: &Value| v.as_str().unwrap().to_string();
            let mut row = format!("{} {} {} {}", p[3], text(&p[0]), text(&p[1]), text(&p[2]));
            if let Some(lot) = p[5].as_str() {
                row += &format!(" {{{lot}}}");
            }
            if let Some(price) = p[4].as_str() {
                row += &format!(" @ {price}");
            }
            row
        })
        .collect()
}

#[test]
fn every_form_that_writes_both_currencies_is_an_error_on_its_posting() {
    let mut expected = differ(&[
        11, 15, 19, 23, 27, 31, 35, 40, 44, 48, 52, 56, 60, 64, 68, 77, 81, 82,
    ]);
    expected.push(booking(40, "too-many-missing-numbers"));
    assert_eq!(found("cost-price-currency-forms"), Value::Array(expected));
}

#[test]
fn the_transaction_stays_listed_with_its_lot_and_its_price() {
    let name = "cost-price-currency-forms";
    let listed = beancount_rows("p.beancount", &probe(name));
    let headers: Vec<u64> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t[4].as_u64().unwrap())
        .collect();
    // The purchase with nothing to work the cost out from (line 39) is the only one left out,
    // header included.
    assert_eq!(
        headers,
        [
            6, 10, 14, 18, 22, 26, 30, 34, 43, 47, 51, 55, 59, 63, 67, 71, 76, 80
        ]
    );
    let rows = rows(name);
    for expected in [
        "11 Assets:S 6 BBB {2 EUR 2026-01-03} @ 9 USD",
        "15 Assets:S 6 BBB {2 EUR 2026-01-04} @ 1.5 USD",
        "35 Assets:S 6 BBB {2 EUR 2026-01-02 lot} @ 9 USD",
        "48 Assets:S -3 AAA {2 EUR 2026-01-02} @ 3 USD",
        "64 Assets:S -3 AAA {2 EUR 2026-01-02} @ 0 USD",
        "68 Assets:S -3 AAA {2 EUR 2026-01-02} @ 9 AAA",
        "77 Assets:S -5 DDD {2 EUR 2026-01-19} @ 9 USD",
        "77 Assets:S -5 DDD {3 EUR 2026-01-19} @ 9 USD",
        "81 Assets:S -1 AAA {2 EUR 2026-01-02} @ 9 USD",
        "82 Assets:S 2 BBB {2 GBP 2026-01-21} @ 9 CHF",
    ] {
        assert!(rows.iter().any(|r| r == expected), "{expected}: {rows:#?}");
    }
}

#[test]
fn units_left_out_or_zero_make_no_difference() {
    let mut expected = differ(&[16, 20, 24, 28, 32, 36]);
    expected.extend([
        booking(28, "zero-amount-at-cost"),
        booking(32, "zero-amount-at-cost"),
        booking(36, "too-many-missing-numbers"),
    ]);
    assert_eq!(found("cost-price-currency-units"), Value::Array(expected));
    let rows = rows("cost-price-currency-units");
    for line in [16, 20, 24] {
        let row = rows
            .iter()
            .find(|r| r.starts_with(&format!("{line} ")))
            .unwrap();
        assert!(row.contains(" -3 AAA {2 EUR"), "{row}");
        assert!(row.ends_with(" @ 9 USD"), "{row}");
    }
}

#[test]
fn a_total_price_on_units_left_out_is_dropped_before_the_currencies_are_compared() {
    assert_eq!(
        found("cost-price-currency-total-units-left-out"),
        json!([
            booking(15, "cannot-infer-units"),
            booking(19, "negative-price"),
            booking(19, "cannot-infer-units"),
            booking(23, "negative-price"),
            booking(23, CURRENCIES),
        ])
    );
}

#[test]
fn a_total_price_without_a_number_on_units_left_out_is_dropped_too() {
    assert_eq!(
        found("cost-price-currency-total-units-left-out-bare"),
        json!([
            booking(16, "cannot-infer-units"),
            booking(20, "cannot-infer-units"),
            booking(24, "cannot-infer-units"),
            booking(28, "cannot-infer-units"),
            [27, "unbalanced-transaction", null],
        ])
    );
    let rows = rows("cost-price-currency-total-units-left-out-bare");
    for line in [16, 20, 24] {
        let row = format!("{line} Assets:");
        let row = rows.iter().find(|r| r.starts_with(&row)).unwrap();
        assert!(row.contains(" -3 AAA {2 EUR"), "{row}");
        assert!(!row.contains(" @ "), "{row}");
    }
}

#[test]
fn every_booking_method_reports_the_currencies() {
    assert_eq!(
        found("cost-price-currency-methods"),
        Value::Array(differ(&[16, 24, 32, 40, 48, 56]))
    );
    assert_eq!(rows("cost-price-currency-methods").len(), 24);
}

#[test]
fn a_cost_without_a_currency_is_never_an_error_of_this_kind() {
    let mut expected: Vec<Value> = [10, 14, 18, 22]
        .iter()
        .map(|&line| booking(line, "no-matching-lot"))
        .collect();
    expected.extend(
        [26, 30, 34, 38]
            .iter()
            .map(|&line| json!([line, "unbalanced-transaction", null])),
    );
    assert_eq!(
        found("cost-price-currency-no-cost-currency"),
        Value::Array(expected)
    );
    assert_eq!(found("cost-price-currency-accepted"), json!([]));
}

#[test]
fn implicit_prices_still_adds_the_price_of_the_posting() {
    assert_eq!(
        found("cost-price-currency-implicit"),
        Value::Array(differ(&[11, 15]))
    );
    assert_eq!(
        price_lines(&[("p.beancount", &probe("cost-price-currency-implicit"))]),
        [
            "2026-01-02 AAA 2 EUR",
            "2026-01-03 AAA 9 USD",
            "2026-01-04 BBB 1.5 USD",
        ]
    );
}

#[test]
fn sellgains_reports_beside_it() {
    let mut expected = differ(&[12, 17]);
    expected.push(json!([11, "proceeds-mismatch", null]));
    assert_eq!(
        found("cost-price-currency-sellgains"),
        Value::Array(expected)
    );
}

/// `[line, code, reason]`, without the parser's own wording of a parse error.
fn found_unreadable(name: &str) -> Value {
    let mut rows = found(name);
    for row in rows.as_array_mut().unwrap() {
        if row[1] == "parse-error" {
            row[2] = Value::Null;
        }
    }
    rows
}

#[test]
fn a_file_that_does_not_read_reports_it_in_file_order_with_the_parse_errors() {
    let mut expected = differ(&[11]);
    expected.push(json!([12, "parse-error", null]));
    expected.extend(differ(&[15]));
    assert_eq!(
        found_unreadable("cost-price-currency-syntax"),
        Value::Array(expected)
    );
}

/// Whatever the dates, and the negative price of a posting first. Booking is not reached, so the
/// booking errors the reference prints after these are not.
#[test]
fn the_reading_errors_come_in_file_order_the_negative_price_of_a_posting_first() {
    let mut expected = differ(&[15, 19]);
    for line in [23, 27] {
        expected.push(booking(line, "negative-price"));
        expected.push(booking(line, CURRENCIES));
    }
    expected.push(booking(31, CURRENCIES));
    expected.push(booking(32, "negative-price"));
    expected.extend(differ(&[36, 40, 44]));
    expected.push(json!([45, "invalid-account-name", null]));
    expected.push(json!([47, "unbalanced-push", "pop-without-push"]));
    expected.extend(differ(&[52]));
    expected.push(json!([0, "unbalanced-push", "push-not-popped"]));
    assert_eq!(
        found_unreadable("cost-price-currency-order"),
        Value::Array(expected)
    );
}

/// Strings, comments, labels holding `@` or `}`, dates, expressions and odd commodity names. The
/// total prices on units left out (lines 21 and 22) are not found in such a file.
#[test]
fn only_written_currencies_count_in_a_file_that_does_not_read() {
    let mut expected = differ(&[13, 14, 15, 16, 19, 20, 23]);
    expected.push(json!([27, "parse-error", null]));
    assert_eq!(
        found_unreadable("cost-price-currency-syntax-forms"),
        Value::Array(expected)
    );
}

/// `/6J` and `/7J` are two commodities, `6/2 EUR` is a number in EUR and `6/2EUR` is 6 of `/2EUR`.
/// A flag before the account is not the units: a total price is an error with them (line 13) and
/// not without (line 14).
#[test]
fn a_slashed_commodity_is_read_whole_in_a_file_that_does_not_read() {
    let mut expected = differ(&[7, 10, 11, 12, 13]);
    expected.push(json!([18, "parse-error", null]));
    assert_eq!(
        found_unreadable("cost-price-currency-syntax-slashed"),
        Value::Array(expected)
    );
}

/// ledgermill refuses these forms. A refused set is listed by line, its own order; a total-only
/// cost is refused before the file is read, so nothing is said of its currencies.
#[test]
fn the_forms_ledgermill_refuses_report_the_currencies_when_the_file_is_read() {
    let refused = |line: u32, construct: &str| json!([line, "unsupported-syntax", construct]);
    assert_eq!(
        found("refused/cost-price-currency-average"),
        json!([refused(5, "average-booking"), booking(10, CURRENCIES)])
    );
    assert_eq!(
        found("refused/cost-price-currency-total-only"),
        json!([refused(6, "cost-partial")])
    );
    assert_eq!(
        found("refused/cost-price-currency-price-number"),
        json!([
            refused(10, "inferred-price"),
            booking(11, CURRENCIES),
            refused(14, "inferred-price"),
            booking(15, CURRENCIES),
            refused(18, "inferred-price"),
            booking(19, CURRENCIES),
            refused(22, "inferred-price"),
        ])
    );
    let without = found("refused/cost-price-currency-price-without-currency");
    assert!(
        !without.to_string().contains(CURRENCIES),
        "a price without a currency takes the cost's: {without}"
    );
}
