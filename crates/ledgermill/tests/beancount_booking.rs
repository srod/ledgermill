//! Expected values are what `bean-query` 0.2.0 (Beancount 3.2.3) reports for the probe journals
//! (see spec/beancount/lots-and-booking.md); they are written out by hand, not computed.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::{Value, json};
use support::*;

/// Lines and lots of the postings of the transaction at `index`: `[account, units, line, lot]`.
fn postings_of(rows: &Value, index: usize) -> Vec<Value> {
    rows[index][5]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| json!([p[0], p[1], p[3], p[5]]))
        .collect()
}

fn sell_two(method: &str) -> Vec<Value> {
    let path = format!("../../spec/beancount/probes/booking-{method}.beancount");
    let journal = std::fs::read_to_string(path).unwrap();
    assert_eq!(findings("b.beancount", &journal), json!([]), "{method}");
    postings_of(&beancount_rows("b.beancount", &journal), 3)
}

#[test]
fn fifo_takes_the_oldest_lots_and_gives_one_posting_per_lot() {
    assert_eq!(
        sell_two("fifo"),
        vec![
            json!(["Assets:Stock", "-1", 15, "10 EUR 2026-01-02"]),
            json!(["Assets:Stock", "-1", 15, "30 EUR 2026-01-03"]),
            json!(["Assets:Bank", "100", 16, null]),
            json!(["Income:Gain", "-60", 17, null]),
        ]
    );
}

#[test]
fn lifo_takes_the_newest_lots() {
    assert_eq!(
        sell_two("lifo"),
        vec![
            json!(["Assets:Stock", "-1", 15, "20 EUR 2026-01-04"]),
            json!(["Assets:Stock", "-1", 15, "30 EUR 2026-01-03"]),
            json!(["Assets:Bank", "100", 16, null]),
            json!(["Income:Gain", "-50", 17, null]),
        ]
    );
}

#[test]
fn hifo_takes_the_dearest_lots() {
    assert_eq!(
        sell_two("hifo"),
        vec![
            json!(["Assets:Stock", "-1", 15, "30 EUR 2026-01-03"]),
            json!(["Assets:Stock", "-1", 15, "20 EUR 2026-01-04"]),
            json!(["Assets:Bank", "100", 16, null]),
            json!(["Income:Gain", "-50", 17, null]),
        ]
    );
}

#[test]
fn the_next_sale_sees_what_the_last_one_left() {
    let journal =
        std::fs::read_to_string("../../spec/beancount/probes/booking-fifo.beancount").unwrap();
    let rows = beancount_rows("b.beancount", &journal);
    assert_eq!(
        postings_of(&rows, 4)[0],
        json!(["Assets:Stock", "-1", 19, "20 EUR 2026-01-04"])
    );
}

/// The postings of the transactions from `first` on of the probe `name`, which `bean-check` accepts.
fn sales_of(name: &str, first: usize) -> Vec<Vec<Value>> {
    let journal = probe(name);
    assert_eq!(findings("b.beancount", &journal), json!([]), "{name}");
    let rows = beancount_rows("b.beancount", &journal);
    (first..rows.as_array().unwrap().len())
        .map(|at| postings_of(&rows, at))
        .collect()
}

#[test]
fn lifo_sells_one_commodity_over_several_lots_twice_and_leaves_the_other() {
    assert_eq!(
        sales_of("booking-lifo-several-lots-twice", 2),
        vec![
            vec![
                json!(["Assets:Stock", "-10", 13, "2 EUR 2026-01-03"]),
                json!(["Assets:Stock", "-2", 13, "1 EUR 2026-01-02"]),
                json!(["Assets:Bank", "36", 14, null]),
                json!(["Income:Gain", "-14", 15, null]),
            ],
            vec![
                json!(["Assets:Stock", "-4", 17, "1 EUR 2026-01-02"]),
                json!(["Assets:Bank", "12", 18, null]),
                json!(["Income:Gain", "-8", 19, null]),
            ],
            vec![
                json!(["Assets:Stock", "-5", 21, "7 EUR 2026-01-02"]),
                json!(["Assets:Bank", "45", 22, null]),
                json!(["Income:Gain", "-10", 23, null]),
            ],
        ]
    );
}

#[test]
fn fifo_sells_another_commodity_after_part_of_one_with_several_lots() {
    assert_eq!(
        sales_of("booking-fifo-then-another-commodity", 3),
        vec![vec![
            json!(["Assets:Stock", "-4", 17, "7 EUR 2026-01-02"]),
            json!(["Assets:Bank", "36", 18, null]),
            json!(["Income:Gain", "-8", 19, null]),
        ]]
    );
}

#[test]
fn hifo_sells_another_commodity_at_cost_from_the_lot_it_was_bought_in() {
    assert_eq!(
        sales_of("booking-hifo-then-another-commodity-at-cost", 3),
        vec![vec![
            json!(["Assets:Stock", "-4", 17, "7 EUR 2026-01-02"]),
            json!(["Assets:Bank", "36", 18, null]),
            json!(["Income:Gain", "-8", 19, null]),
        ]]
    );
}

#[test]
fn a_short_sale_is_booked_after_a_sale_over_several_lots() {
    assert_eq!(
        sales_of("booking-fifo-several-lots-then-short-sale", 2),
        vec![vec![
            json!(["Assets:Stock", "-10", 12, "1 EUR 2026-01-02"]),
            json!(["Assets:Stock", "-2", 12, "2 EUR 2026-01-03"]),
            json!(["Assets:Stock", "-4", 13, "5 EUR 2026-01-10"]),
            json!(["Assets:Bank", "34", 14, null]),
        ]]
    );
}

#[test]
fn tied_lots_are_taken_in_the_order_they_were_added() {
    let sale = |account: &str, units: &str, line: u32, lot: &str| {
        json!([format!("Assets:{account}"), units, line, lot])
    };
    let cash = |units: &str, line: u32| json!(["Assets:Bank", units, line, null]);
    assert_eq!(
        sales_of("booking-tied-lots", 5),
        vec![
            vec![
                sale("Fifo", "-1", 55, "3 EUR 2026-01-02"),
                json!(["Assets:Fifo", "-1", 56, "9 EUR 2026-01-02"]),
                cash("12", 57),
            ],
            vec![sale("Kept", "-2", 60, "3 EUR 2026-01-02"), cash("6", 61)],
            vec![sale("Again", "-1", 64, "2 EUR 2026-01-02"), cash("2", 65)],
            vec![sale("Booked", "-1", 68, "3 EUR 2026-01-04"), cash("3", 69)],
            vec![
                sale("Lifo", "-1", 72, "2 EUR 2026-01-02"),
                sale("Lifo", "-1", 72, "3 EUR 2026-01-02"),
                cash("5", 73),
            ],
            vec![
                sale("Hifo", "-1", 76, "3 EUR 2026-01-02 z"),
                sale("Hifo", "-1", 76, "3 EUR 2026-01-01 a"),
                cash("6", 77),
            ],
            vec![sale("Sized", "-2", 80, "3 EUR 2026-01-02"), cash("6", 81)],
            vec![
                sale("All", "-1", 84, "3 EUR 2026-01-02"),
                sale("All", "-1", 84, "2 EUR 2026-01-01"),
                sale("All", "-1", 84, "4 EUR 2026-01-02"),
                cash("9", 85),
            ],
            vec![sale("Short", "1", 88, "3 EUR 2026-01-02"), cash("-3", 89)],
        ]
    );
}

#[test]
fn a_cost_without_a_currency_matches_only_lots_of_the_currency_it_balances_in() {
    let posting = |account: &str, units: &str, line: u32, lot: Option<&str>| {
        json!([account, units, line, lot])
    };
    assert_eq!(
        sales_of("booking-cost-without-currency", 1),
        vec![
            vec![
                posting("Assets:Empty", "-4", 30, Some("1 EUR 2026-01-02")),
                posting("Assets:Bank", "4", 31, None),
            ],
            vec![
                posting("Assets:Dated", "-10", 34, Some("1 EUR 2026-01-02")),
                posting("Assets:Bank", "10", 35, None),
            ],
            vec![
                posting("Assets:Labelled", "-4", 38, Some("2 USD 2026-01-02 x")),
                posting("Assets:Bank", "8", 39, None),
            ],
            vec![
                posting("Assets:Price", "-4", 42, Some("1 EUR 2026-01-02")),
                posting("Assets:Bank", "12", 43, None),
                posting("Income:Gain", "-8", 44, None),
            ],
            vec![
                posting("Assets:Lifo", "-4", 47, Some("2 USD 2026-01-02")),
                posting("Assets:Bank", "8", 48, None),
            ],
            vec![
                posting("Assets:Short", "4", 51, Some("1 EUR 2026-01-02")),
                posting("Assets:Bank", "-4", 52, None),
            ],
            vec![
                posting("Assets:Beside", "3", 55, Some("1.25 USD 2026-01-02")),
                posting("Assets:Bank", "-3.75", 58, None),
                posting("Assets:Beside", "-8", 56, Some("1 EUR 2026-01-02")),
                posting("Assets:Beside", "-5", 56, Some("2 EUR 2026-01-02")),
                posting("Assets:Bank", "18", 57, None),
            ],
        ]
    );
    // the purchase and the sale by date were refused on some loads only
    let journal = probe("booking-cost-without-currency");
    for load in 0..200 {
        assert_eq!(findings("b.beancount", &journal), json!([]), "load {load}");
    }
}

#[test]
fn a_cost_without_a_currency_is_refused_without_a_lot_of_the_currency_it_balances_in() {
    assert_eq!(
        short_findings(
            "b.beancount",
            &probe("booking-cost-without-currency-errors")
        ),
        json!([
            [12, "booking-error", "not-enough-lots"],
            [16, "booking-error", "no-matching-lot"],
            [20, "booking-error", "no-matching-lot"],
        ])
    );
}

#[test]
fn only_a_sale_of_exactly_everything_takes_every_lot() {
    assert_eq!(
        sales_of("booking-sells-everything", 2),
        vec![
            vec![
                json!(["Assets:Fifo", "-1.01", 16, "1 EUR 2026-01-02"]),
                json!(["Assets:Fifo", "-0.99", 16, "2 EUR 2026-01-03"]),
                json!(["Assets:Cash", "2.99", 17, null]),
            ],
            vec![
                json!(["Assets:Strict", "-1.01", 20, "1 EUR 2026-01-02"]),
                json!(["Assets:Strict", "-1.02", 20, "2 EUR 2026-01-03"]),
                json!(["Assets:Cash", "3.05", 21, null]),
            ],
        ]
    );
}

const FULL_SALE_LOT: &str = "33.33333333333333333333333333 EUR 2026-01-02";

fn assert_full_sale(journal: &str, units: [&str; 2], first_lot: &str) {
    assert_eq!(findings("b.beancount", journal), json!([]));
    let rows = beancount_rows("b.beancount", journal);
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(
        postings_of(&rows, 1)[..2],
        [
            json!(["Assets:Fund", units[0], 10, first_lot]),
            json!(["Assets:Fund", units[1], 10, FULL_SALE_LOT]),
        ]
    );
}

#[test]
fn strict_full_sale_matches_the_rounded_sum_of_dated_lots() {
    let journal = probe("booking-full-sale-precision").replace("STRICT_WITH_SIZE", "STRICT");
    assert_full_sale(
        &journal,
        ["-8.000000000000000000000000005", "-3"],
        "2 EUR 2026-01-02",
    );
}

#[test]
fn strict_with_size_full_sale_matches_the_rounded_sum_with_an_undated_lot() {
    let journal = probe("booking-full-sale-precision").replace(", 2026-01-02}", "}");
    assert_full_sale(&journal, ["-8.000000000000000000000000005", "-3"], "2 EUR");
}

#[test]
fn strict_full_buyback_matches_the_rounded_sum_of_short_lots() {
    let journal = probe("booking-full-sale-precision")
        .replace("STRICT_WITH_SIZE", "STRICT")
        .replace(" 3 ABC", " -3 ABC")
        .replace("-116 EUR", "116 EUR")
        .replace("-11 ABC", "11 ABC");
    assert_full_sale(
        &journal,
        ["8.000000000000000000000000005", "3"],
        "2 EUR 2026-01-02",
    );
}

#[test]
fn strict_full_sale_sums_in_acquisition_order_without_tolerance() {
    let journal = probe("booking-full-sale-sum-order");
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([[21, "booking-error", "ambiguous-lot-match"]])
    );
    let rows = beancount_rows("b.beancount", &journal);
    assert_eq!(rows.as_array().unwrap().len(), 3);
    assert_eq!(
        postings_of(&rows, 2)[..3],
        [
            json!(["Assets:LargeFirst", "-10", 18, "1 EUR 2026-01-02"]),
            json!(["Assets:LargeFirst", "-5E-27", 18, "1 EUR 2026-01-02 first"]),
            json!(["Assets:LargeFirst", "-5E-27", 18, "1 EUR 2026-01-02 second"]),
        ]
    );
}

#[test]
fn ordered_methods_leave_the_units_beyond_the_requested_sale() {
    for method in ["FIFO", "LIFO", "HIFO"] {
        let journal = probe("booking-full-sale-precision").replace("STRICT_WITH_SIZE", method);
        let journal = format!(
            "{journal}\n2026-01-04 * \"Sell remainder\"\n  Assets:Fund  (-0.000000000000005 / 1000000000000) ABC {{}}\n  Assets:Cash\n"
        );
        assert_eq!(findings("b.beancount", &journal), json!([]), "{method}");
        let rows = beancount_rows("b.beancount", &journal);
        let cheap = "2 EUR 2026-01-02";
        let (sold, remaining_lot) = if method == "HIFO" {
            ([("-3", FULL_SALE_LOT), ("-8", cheap)], cheap)
        } else {
            (
                [
                    ("-8.000000000000000000000000005", cheap),
                    ("-2.999999999999999999999999995", FULL_SALE_LOT),
                ],
                FULL_SALE_LOT,
            )
        };
        assert_eq!(
            postings_of(&rows, 1)[..2],
            sold.map(|(units, lot)| json!(["Assets:Fund", units, 10, lot])),
            "{method}"
        );
        assert_eq!(
            postings_of(&rows, 2)[0],
            json!(["Assets:Fund", "-5E-27", 14, remaining_lot]),
            "{method}"
        );
    }
}

#[test]
fn an_unbalanced_sale_takes_only_what_it_asks_for() {
    let journal = probe("booking-sells-everything-errors");
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [32, "booking-error", "ambiguous-lot-match"],
            [36, "booking-error", "ambiguous-lot-match"],
            [88, "booking-error", "not-enough-lots"],
            [93, "booking-error", "not-enough-lots"],
            [98, "booking-error", "not-enough-lots"],
            [103, "booking-error", "no-matching-lot"],
            [40, "unbalanced-transaction", null],
            [44, "unbalanced-transaction", null],
            [48, "unbalanced-transaction", null],
            [52, "unbalanced-transaction", null],
            [56, "unbalanced-transaction", null],
            [61, "unbalanced-transaction", null],
        ])
    );
    let residuals: Vec<Value> = findings("b.beancount", &journal)
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["details"].get("residual").cloned())
        .collect();
    let euros = |quantity: &str| json!([{"commodity": "EUR", "quantity": quantity}]);
    assert_eq!(residuals, ["1", "-12", "1", "-1", "-3", "1"].map(euros));

    let rows = beancount_rows("b.beancount", &journal);
    let booked: Vec<Vec<Value>> = (2..rows.as_array().unwrap().len())
        .map(|at| postings_of(&rows, at))
        .collect();
    let lot = |account: &str, units: &str, line: u32, lot: &str| {
        json!([format!("Assets:{account}"), units, line, lot])
    };
    let cash = |units: &str, line: u32| json!(["Assets:Cash", units, line, null]);
    let one = "1 EUR 2026-01-02";
    let two = "2 EUR 2026-01-03";
    assert_eq!(
        booked,
        vec![
            vec![lot("Fifo", "-3", 41, one), cash("4", 42)],
            vec![
                lot("Over", "-10", 45, one),
                lot("Over", "-3", 45, two),
                cash("4", 46),
            ],
            vec![lot("Sized", "-3", 49, one), cash("4", 50)],
            vec![lot("Short", "3", 53, one), cash("-4", 54)],
            vec![
                lot("Two", "-3", 57, one),
                lot("Two", "-4", 58, one),
                cash("4", 59),
            ],
            vec![
                cash("1", 62),
                lot("Units", "3", 63, "2 USD"),
                cash("-6", 64),
            ],
            vec![
                lot("Fifo", "-1", 67, one),
                lot("Over", "-1", 68, two),
                lot("Short", "1", 69, one),
                lot("Two", "-1", 70, one),
                cash("3", 71),
            ],
            vec![
                lot("Named", "1.02", 79, "3 USD 2026-01-07 l1"),
                lot("Filter", "1", 80, "3 USD 2026-01-07"),
                lot("Filter", "1", 81, "4 USD 2026-01-07"),
                lot("Currencies", "5", 83, "4 USD 2026-01-07"),
                lot("Gone", "5", 84, "3 USD 2026-01-07"),
                json!(["Assets:Other", "-10", 85, null]),
                json!(["Assets:Other", "-35.06", 86, null]),
                lot("Currencies", "5", 82, "3 EUR 2026-01-07"),
                json!(["Assets:Other", "-15", 86, null]),
            ],
        ]
    );
}

#[test]
fn a_posting_with_its_units_left_out_adds_a_lot_at_the_cost_as_written() {
    let lot = |account: &str, units: &str, line: u32, lot: &str| {
        json!([format!("Assets:{account}"), units, line, lot])
    };
    let cash = |units: &str, line: u32| json!(["Assets:Cash", units, line, null]);
    assert_eq!(
        sales_of("booking-units-left-out", 1),
        vec![
            vec![lot("New", "3", 20, "2 USD 2026-01-04"), cash("-6", 21)],
            vec![
                lot("Dated", "3", 24, "2.00 USD 2026-01-02 x"),
                cash("-6", 25)
            ],
            vec![lot("Short", "-3", 28, "2.00 USD 2026-01-04"), cash("6", 29)],
            vec![lot("Held", "3", 32, "2 USD 2026-01-02"), cash("-6", 33)],
            vec![lot("Other", "2", 36, "3 USD 2026-01-04"), cash("-6", 37)],
            vec![
                lot("Sold", "-2", 40, "2.00 USD 2026-01-02"),
                lot("Sold", "3.00", 41, "2 USD 2026-01-04"),
                cash("-2", 42),
            ],
            vec![
                lot("First", "3.00", 45, "2 USD 2026-01-04"),
                lot("First", "-2", 46, "2.00 USD 2026-01-02"),
                cash("-2", 47),
            ],
            vec![
                lot("Beside", "1", 50, "2 USD 2026-01-04"),
                lot("Beside", "2", 51, "3 USD 2026-01-04"),
                cash("-8", 52),
            ],
        ]
    );
    assert_eq!(
        short_findings("b.beancount", &probe("booking-units-left-out-errors")),
        json!([
            [10, "booking-error", "cannot-infer-currency"],
            [17, "booking-error", "ambiguous-lot-match"],
        ])
    );
}

#[test]
fn inferred_units_leave_the_lot_undated_through_reduction() {
    assert_eq!(
        sales_of("booking-units-left-out-undated", 1),
        vec![
            vec![
                json!(["Assets:New", "3", 10, "2 USD"]),
                json!(["Assets:Cash", "-6", 11, null]),
            ],
            vec![
                json!(["Assets:Short", "-3", 14, "2.00 USD"]),
                json!(["Assets:Cash", "6", 15, null]),
            ],
            vec![
                json!(["Assets:Fifo", "3", 21, "4 USD"]),
                json!(["Assets:Cash", "-12", 22, null]),
            ],
            vec![
                json!(["Assets:Hifo", "2", 25, "3 USD"]),
                json!(["Assets:Cash", "-6", 26, null]),
            ],
            vec![
                json!(["Assets:Fifo", "2", 29, "3 USD 2026-01-07"]),
                json!(["Assets:Hifo", "4", 30, "3 USD 2026-01-07"]),
                json!(["Assets:Cash", "-18", 31, null]),
            ],
            vec![
                json!(["Assets:Fifo", "-1", 34, "4 USD"]),
                json!(["Assets:Cash", "4", 35, null]),
            ],
            vec![
                json!(["Assets:Fifo", "-2", 38, "3 USD 2026-01-07"]),
                json!(["Assets:Cash", "6", 39, null]),
            ],
            vec![
                json!(["Assets:Fifo", "-2", 42, "4 USD"]),
                json!(["Assets:Cash", "8", 43, null]),
            ],
            vec![
                json!(["Assets:Hifo", "-2", 46, "3 USD"]),
                json!(["Assets:Hifo", "-2", 46, "3 USD 2026-01-07"]),
                json!(["Assets:Cash", "12", 47, null]),
            ],
        ]
    );
}

#[test]
fn a_date_selector_cannot_reduce_an_undated_lot() {
    for method in ["STRICT", "STRICT_WITH_SIZE", "FIFO", "LIFO", "HIFO", "NONE"] {
        let cash = if method == "NONE" { "2 USD" } else { "" };
        let journal = format!(
            r#"2026-01-01 open Assets:Stock BBB "{method}"
2026-01-01 open Assets:Cash USD

2026-01-02 * "Buy without units"
  Assets:Stock BBB {{2 USD}}
  Assets:Cash -6 USD

2026-01-03 * "Select the buy date"
  Assets:Stock -1 BBB {{2026-01-02}}
  Assets:Cash {cash}

2026-01-04 * "Sell at cost"
  Assets:Stock -3 BBB {{2 USD}}
  Assets:Cash
"#
        );
        let rows = beancount_rows("b.beancount", &journal);
        assert_eq!(
            postings_of(&rows, 0)[0],
            json!(["Assets:Stock", "3", 5, "2 USD"]),
            "{method}"
        );
        if method == "NONE" {
            assert_eq!(short_findings("b.beancount", &journal), json!([]));
            assert_eq!(rows.as_array().unwrap().len(), 3);
            assert_eq!(
                postings_of(&rows, 1)[0],
                json!(["Assets:Stock", "-1", 9, "2 USD 2026-01-02"])
            );
            assert_eq!(
                postings_of(&rows, 2)[0],
                json!(["Assets:Stock", "-3", 13, "2 USD 2026-01-04"])
            );
        } else {
            assert_eq!(
                short_findings("b.beancount", &journal),
                json!([[8, "booking-error", "no-matching-lot"]]),
                "{method}"
            );
            assert_eq!(rows.as_array().unwrap().len(), 2, "{method}");
            assert_eq!(
                postings_of(&rows, 1)[0],
                json!(["Assets:Stock", "-3", 13, "2 USD"]),
                "{method}"
            );
        }
    }
}

#[test]
fn refusing_date_ordering_rolls_back_earlier_reductions_in_the_transaction() {
    for method in ["FIFO", "LIFO", "STRICT_WITH_SIZE"] {
        let journal = format!(
            r#"2026-01-01 open Assets:Stock BBB "{method}"
2026-01-01 open Assets:Cash USD

2026-01-02 * "Undated lot"
  Assets:Stock BBB {{2 USD}}
  Assets:Cash -8 USD

2026-01-03 * "Dated lot"
  Assets:Stock 3 BBB {{1 USD}}
  Assets:Cash

2026-01-04 * "Reduce once, then order tied candidates"
  Assets:Stock -1 BBB {{2 USD}}
  Assets:Stock -3 BBB {{}}
  Assets:Cash

2026-01-05 * "Sell both lots by cost"
  Assets:Stock -4 BBB {{2 USD}}
  Assets:Stock -3 BBB {{1 USD}}
  Assets:Cash
"#
        );
        assert_eq!(
            short_findings("b.beancount", &journal),
            json!([[12, "booking-error", "ambiguous-lot-match"]]),
            "{method}"
        );
        let rows = beancount_rows("b.beancount", &journal);
        assert_eq!(rows.as_array().unwrap().len(), 3, "{method}");
        assert_eq!(
            postings_of(&rows, 2),
            vec![
                json!(["Assets:Stock", "-4", 18, "2 USD"]),
                json!(["Assets:Stock", "-3", 19, "1 USD 2026-01-03"]),
                json!(["Assets:Cash", "11", 20, null]),
            ],
            "{method}"
        );
    }
}

/// Journals whose answer depended on the order of a hash map, each with the lines and reasons of
/// `bean-check`'s errors (the first of each transaction that booking rejects).
fn once_unstable() -> [(&'static str, String, Value); 3] {
    // Line 43 of the sellgains probe, which sells 5, sells nothing instead.
    let sellgains: String = probe("sellgains-currencies")
        .lines()
        .enumerate()
        .map(|(index, line)| match index {
            42 => "  Assets:Stock    -0 STOCK {10 EUR} @ 12 EUR\n".to_string(),
            _ => format!("{line}\n"),
        })
        .collect();
    let mismatch = |line: u32| json!([line, "proceeds-mismatch", null]);
    [
        (
            "booking-currency-groups-fifo-lots",
            probe("booking-currency-groups-fifo-lots"),
            json!([]),
        ),
        (
            "booking-currency-groups-errors",
            probe("booking-currency-groups-errors"),
            json!([
                [11, "booking-error", "not-enough-lots"],
                [16, "booking-error", "no-matching-lot"],
                [21, "booking-error", "no-matching-lot"],
            ]),
        ),
        (
            "sellgains-currencies, a sale of nothing",
            sellgains,
            json!([
                [43, "booking-error", "zero-amount-at-cost"],
                mismatch(36),
                mismatch(42),
                mismatch(48),
                mismatch(62),
                mismatch(70),
                mismatch(78),
                mismatch(84),
                mismatch(96),
                mismatch(101),
                [42, "unbalanced-transaction", null],
            ]),
        ),
    ]
}

#[test]
fn every_load_of_a_journal_with_two_currency_groups_gives_the_reference_answer() {
    for (name, journal, expected) in once_unstable() {
        let mut first = None;
        for load in 0..200 {
            assert_eq!(
                short_findings("b.beancount", &journal),
                expected,
                "{name}, load {load}"
            );
            let rows = beancount_rows("b.beancount", &journal);
            assert_eq!(
                &rows,
                first.get_or_insert_with(|| rows.clone()),
                "{name}, load {load}"
            );
        }
    }
}

#[test]
fn fifo_buys_back_a_short_position_over_several_lots() {
    let rows = sales_of("booking-fifo-short-lots", 3);
    assert_eq!(
        rows[0],
        vec![
            json!(["Assets:Stock", "10", 16, "1 EUR 2026-01-02"]),
            json!(["Assets:Stock", "4", 16, "1 EUR 2026-01-03"]),
            json!(["Assets:Bank", "-14", 17, null]),
        ]
    );
    // The other commodity is as it was.
    assert_eq!(
        rows[1][0],
        json!(["Assets:Stock", "-5", 19, "7 EUR 2026-01-02"])
    );
    assert_eq!(
        rows[2],
        vec![
            json!(["Assets:Stock", "6", 22, "1 EUR 2026-01-03"]),
            json!(["Assets:Stock", "10", 22, "2 EUR 2026-01-04"]),
            json!(["Assets:Stock", "5", 23, "3 EUR 2026-01-12"]),
            json!(["Assets:Bank", "-41", 24, null]),
        ]
    );
}

#[test]
fn lifo_buys_back_the_newest_short_lots_first() {
    assert_eq!(
        sales_of("booking-lifo-short-lots", 2),
        vec![
            vec![
                json!(["Assets:Stock", "10", 12, "2 EUR 2026-01-03"]),
                json!(["Assets:Stock", "4", 12, "1 EUR 2026-01-02"]),
                json!(["Assets:Bank", "-14", 13, null]),
                json!(["Income:Gain", "-10", 14, null]),
            ],
            vec![
                json!(["Assets:Stock", "6", 16, "1 EUR 2026-01-02"]),
                json!(["Assets:Bank", "-6", 17, null]),
            ],
        ]
    );
}

#[test]
fn hifo_buys_back_the_dearest_short_lots_first() {
    assert_eq!(
        sales_of("booking-hifo-short-lots", 3),
        vec![vec![
            json!(["Assets:Stock", "10", 14, "3 EUR 2026-01-03"]),
            json!(["Assets:Stock", "4", 14, "2 EUR 2026-01-04"]),
            json!(["Assets:Bank", "-38", 15, null]),
        ]]
    );
}

#[test]
fn once_everything_is_sold_out_the_next_posting_adds_a_lot() {
    let rows = sales_of("booking-sold-out-then-more", 2);
    let stock = |transaction: usize| -> Vec<Value> {
        rows[transaction]
            .iter()
            .filter(|row| row[0] != "Assets:Bank")
            .map(|row| json!([row[1], row[2], row[3]]))
            .collect()
    };
    let expected = [
        // at a new cost, twice
        json!([
            ["-10", 30, "1.00 EUR 2026-01-02"],
            ["-5", 31, "2 EUR 2026-01-04"],
            ["-2", 32, "2 EUR 2026-01-04"]
        ]),
        // at a cost left to balancing
        json!([
            ["-10", 35, "1.00 EUR 2026-01-02"],
            ["-5", 36, "1.00 EUR 2026-01-04"]
        ]),
        // the digits as written, though an equal lot was held
        json!([
            ["-10", 39, "1.00 EUR 2026-01-02"],
            ["-5", 40, "1.0 EUR 2026-01-04"]
        ]),
        // over two lots, in two postings
        json!([
            ["-10", 43, "1 EUR 2026-01-02"],
            ["-4", 43, "2 EUR 2026-01-03"],
            ["-6", 44, "2 EUR 2026-01-03"],
            ["-5", 45, "3 EUR 2026-01-04"]
        ]),
        // a short position bought back, then bought
        json!([
            ["10", 48, "1 EUR 2026-01-02"],
            ["5", 49, "1.0 EUR 2026-01-04"]
        ]),
        json!([
            ["10", 52, "1 EUR 2026-01-02"],
            ["5", 53, "2 EUR 2026-01-04"]
        ]),
        // sold short, then part of that bought: no lot of the other sign was held
        json!([
            ["-10", 56, "1 EUR 2026-01-02"],
            ["-5", 57, "2 EUR 2026-01-04"],
            ["2", 58, "2 EUR 2026-01-04"]
        ]),
        // an empty cost in the place it was written
        json!([
            ["-10", 61, "1 EUR 2026-01-02"],
            ["-10", 62, "2 EUR 2026-01-03"],
            ["-5", 63, "3 EUR 2026-01-04"]
        ]),
        // another cost currency, with nothing held before
        json!([
            ["5", 66, "1 EUR 2026-01-04"],
            ["-3", 67, "1 USD 2026-01-04"]
        ]),
        // the lot added with other digits shows them when it is reduced later
        json!([["5", 71, "1.0 EUR 2026-01-04"]]),
    ];
    assert_eq!(rows.len(), expected.len());
    for (at, expected) in expected.iter().enumerate() {
        assert_eq!(&json!(stock(at)), expected, "transaction {at}");
    }
}

#[test]
fn a_lot_added_after_selling_out_gives_a_price_with_the_digits_written() {
    let ledger = ledgermill::load(&[file("b.beancount", &probe("booking-sold-out-then-more"))]);
    let added: Vec<String> = ledger
        .prices()
        .iter()
        .filter(|p| p.date == "2026-01-04" && ["CCC", "DDD"].contains(&&*p.commodity))
        .map(|p| format!("{} {}", p.commodity, p.rate.quantity))
        .collect();
    assert_eq!(added, ["DDD 1.0", "CCC 1.0"]);
}

#[test]
fn booking_refuses_what_the_reference_refuses() {
    for (name, line, reason) in [
        ("booking-short-lots-not-enough", 10, "not-enough-lots"),
        ("booking-sold-out-lot-left", 8, "no-matching-lot"),
        ("booking-sold-out-other-currency", 7, "no-matching-lot"),
        ("booking-bought-back-other-currency", 7, "no-matching-lot"),
        (
            "booking-sold-short-before-selling-out",
            7,
            "no-matching-lot",
        ),
        ("booking-empty-cost-written-first", 10, "no-matching-lot"),
        ("booking-lots-of-both-signs", 14, "not-enough-lots"),
        (
            "booking-sold-out-open-cost-and-gain",
            10,
            "too-many-missing-numbers",
        ),
    ] {
        assert_eq!(
            short_findings("b.beancount", &probe(name)),
            json!([[line, "booking-error", reason]]),
            "{name}"
        );
    }
}

#[test]
fn lots_of_both_signs_are_each_reduced_only_by_the_other_sign() {
    let rows = beancount_rows("b.beancount", &probe("booking-lots-of-both-signs"));
    assert_eq!(
        postings_of(&rows, 1)[0],
        json!(["Assets:Stock", "1", 9, "2 EUR 2026-01-02"])
    );
    assert_eq!(
        postings_of(&rows, 2)[0],
        json!(["Assets:Stock", "-7", 12, "1 EUR 2026-01-02"])
    );
}

#[test]
fn two_open_costs_after_selling_out_reduce_and_then_add_a_short_lot() {
    let journal = probe("booking-sold-out-two-open-costs");
    assert_eq!(short_findings("b.beancount", &journal), json!([]));
    assert_eq!(
        postings_of(&beancount_rows("b.beancount", &journal), 1),
        [
            json!(["Assets:Stock", "-10", 8, "1 EUR 2026-01-02"]),
            json!(["Assets:Stock", "-5", 9, "1 EUR 2026-01-04"]),
            json!(["Assets:Bank", "15", 10, null]),
        ]
    );
}

// The sale is in dollars, the purchase left open in euros: each is worked out in its own group.
#[test]
fn the_cash_places_a_cost_or_price_left_open_beside_an_open_sale() {
    for (bought, price, lot) in [
        ("5 CCC {EUR}", json!(null), json!("1 EUR 2026-01-04")),
        ("5 CCC @ EUR", json!("1 EUR"), json!(null)),
    ] {
        let journal = format!(
            "2026-01-01 open Assets:S\n2026-01-01 open Assets:X\n2026-01-01 open Assets:C\n\
             2026-01-02 *\n  Assets:S  2 AAA {{1 USD}}\n  Assets:C\n\
             2026-01-04 *\n  Assets:S  -1 AAA {{}}\n  Assets:X  {bought}\n  Assets:C  -5 EUR\n  Assets:C  1 USD\n"
        );
        assert_eq!(
            short_findings("b.beancount", &journal),
            json!([]),
            "{bought}"
        );
        let rows = beancount_rows("b.beancount", &journal);
        // Euros are written first: the sale's dollars are only the account's to supply.
        let row = &rows[1][5][0];
        assert_eq!([&row[1], &row[4], &row[5]], [&json!("5"), &price, &lot]);
    }
}

// Which postings reduce is told by matching them, not by adding up the units held.
#[test]
fn an_account_with_lots_of_both_signs_or_none_to_reduce_is_booked() {
    let lot = |account: &str, units: &str, line: u32, lot: &str| {
        json!([format!("Assets:{account}"), units, line, lot])
    };
    let cash = |units: &str, line: u32| json!(["Assets:Cash", units, line, null]);
    assert_eq!(
        sales_of("booking-roles", 1),
        vec![
            vec![
                lot("Named", "2", 13, "2 EUR 2026-01-02"),
                lot("Named", "1", 14, "3 EUR 2026-01-02 s"),
                cash("-7", 15),
            ],
            vec![
                lot("Both", "-5", 18, "2 EUR 2026-01-02"),
                lot("Both", "2", 18, "4 EUR 2026-01-02"),
                lot("Both", "-1", 19, "4 EUR 2026-01-04"),
                cash("6", 20),
            ],
            vec![
                lot("Strict", "5", 26, "1 EUR 2026-01-05"),
                lot("Strict", "-5", 27, "1 EUR 2026-01-05"),
                lot("Fifo", "5", 28, "1 EUR 2026-01-05"),
                lot("Fifo", "-5", 29, "1 EUR 2026-01-05"),
            ],
            vec![
                lot("Strict", "3", 32, "2 EUR 2026-01-06"),
                lot("Fifo", "3", 33, "2 EUR 2026-01-06"),
                cash("-12", 34),
            ],
            vec![
                lot("Strict", "-1", 37, "2 EUR 2026-01-06"),
                lot("Fifo", "-1", 38, "2 EUR 2026-01-06"),
                cash("4", 39),
            ],
            vec![lot("Fifo", "-1", 42, "2 EUR 2026-01-06"), cash("2", 43)],
        ]
    );
    // no units reduce nothing, so no cost has to be found for them among the short lots; and
    // numbers missing from the journal are its error, which leaves out one transaction only
    let journal = probe("booking-roles-errors");
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [10, "booking-error", "zero-amount-at-cost"],
            [26, "booking-error", "too-many-missing-numbers"],
            [36, "booking-error", "not-enough-lots"],
            [43, "booking-error", "not-enough-lots"],
        ])
    );
    assert_eq!(
        beancount_rows("b.beancount", &journal)
            .as_array()
            .unwrap()
            .len(),
        5
    );
}

// No units at an open cost add nothing and have no row, beside a short lot too.
#[test]
fn no_units_at_an_open_cost_add_nothing() {
    for (postings, line, code, reason) in [
        (
            "  Assets:S  1 AAA {}\n  Assets:S  0 AAA {}\n  Assets:C  2 USD\n",
            7,
            "unbalanced-transaction",
            None,
        ),
        (
            "  Assets:S  0 AAA {}\n  Assets:S  0 AAA {2 USD}\n",
            9,
            "booking-error",
            Some("zero-amount-at-cost"),
        ),
    ] {
        let journal = format!(
            "2026-01-01 open Assets:S\n2026-01-01 open Assets:C\n2026-01-01 open Assets:D\n\
             2026-01-02 *\n  Assets:S  -5 AAA {{2 USD}}\n  Assets:D\n\
             2026-01-06 *\n{postings}\
             2026-01-07 *\n  Assets:C  1 USD\n  Assets:D  -1 USD\n"
        );
        assert_eq!(
            short_findings("b.beancount", &journal),
            json!([[line, code, reason]]),
            "{postings}"
        );
        let rows = beancount_rows("b.beancount", &journal);
        assert_eq!(rows.as_array().unwrap().len(), 3, "{postings}");
    }
}

/// Ten AAA held at 1 EUR, then `postings` from line 9 on, in a transaction of their own.
fn after_ten_held(postings: &str) -> String {
    format!(
        "2026-01-01 open Assets:S\n2026-01-01 open Assets:X\n2026-01-01 open Assets:Cash\n\
         2026-01-01 open Assets:N \"NONE\"\n\
         2026-01-02 *\n  Assets:S  10 AAA {{1 EUR}}\n  Assets:Cash  -10 EUR\n\
         2026-01-04 *\n{postings}"
    )
}

// What balancing gives is worked out from the lots the transaction matches and the prices as
// written, so none of these is an error.
#[test]
fn a_cost_is_worked_out_from_what_the_other_postings_weigh_once_booked() {
    for (postings, expected) in [
        (
            "  Assets:S  -10 AAA {}\n  Assets:Cash  -100 USD @ 0.9 EUR\n  Assets:Cash  50 EUR\n  Assets:X  5 BBB {EUR}\n",
            json!([["-10", "1"], ["-100", null], ["50", null], ["5", "10.0"]]),
        ),
        (
            "  Assets:S  -10 AAA {}\n  Assets:S  -5 AAA {}\n  Assets:Cash  15 EUR\n",
            json!([["-10", "1"], ["-5", "1"], ["15", null]]),
        ),
        (
            "  Assets:S  -5 AAA {}\n  Assets:X  0 BBB {EUR}\n  Assets:Cash  5 EUR\n",
            json!([["-5", "1"], ["5", null]]),
        ),
        (
            "  Assets:S  AAA {5}\n  Assets:Cash  -10 EUR\n  Assets:Cash  -3 USD\n  Assets:Cash  3 USD\n",
            json!([["2", "5"], ["-10", null], ["-3", null], ["3", null]]),
        ),
        (
            "  Assets:N  10 AAA {1 EUR}\n  Assets:Cash  -10 EUR\n\
             2026-01-05 *\n  Assets:N  -5 AAA {}\n  Assets:N  1 AAA {3}\n  Assets:Cash  2 EUR\n",
            json!([["-5", "1"], ["1", "3"], ["2", null]]),
        ),
        (
            "  Assets:X  5 BBB {EUR}\n  Assets:X  5 CCC {USD}\n  Assets:Cash  -10 EUR\n  Assets:Cash  -10 USD\n",
            json!([["5", "2"], ["-10", null], ["5", "2"], ["-10", null]]),
        ),
    ] {
        let journal = after_ten_held(postings);
        assert_eq!(
            short_findings("b.beancount", &journal),
            json!([]),
            "{postings}"
        );
        let rows = beancount_rows("b.beancount", &journal);
        let got: Vec<Value> = rows.as_array().unwrap().last().unwrap()[5]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let cost = p[5].as_str().and_then(|lot| lot.split(' ').next());
                json!([p[1], cost])
            })
            .collect();
        assert_eq!(json!(got), expected, "{postings}");
    }
}

// Each currency group is matched and then worked out before the next, after all postings have
// been given their currency.
#[test]
fn the_first_error_is_that_of_the_first_group_that_fails() {
    for (postings, line, reason) in [
        (
            "  Assets:X  5 BBB {EUR}\n  Assets:X  1 CCC {EUR}\n  Assets:Cash  -5 EUR\n  Assets:S  -50 AAA {1 USD}\n  Assets:Cash  50 USD\n",
            9,
            "too-many-missing-numbers",
        ),
        (
            "  Assets:X  5 BBB {EUR}\n  Assets:Cash  5 EUR\n  Assets:S  -50 AAA {1 USD}\n  Assets:Cash  50 USD\n",
            9,
            "negative-cost",
        ),
        (
            "  Assets:X  BBB {EUR}\n  Assets:X  5 CCC {USD}\n  Assets:Cash  -10 EUR\n  Assets:Cash  -10 USD\n",
            9,
            "too-many-missing-numbers",
        ),
    ] {
        let journal = after_ten_held(postings);
        assert_eq!(
            short_findings("b.beancount", &journal),
            json!([[line, "booking-error", reason]]),
            "{postings}"
        );
    }
}

// `{}` of a commodity held at costs in two currencies says nothing of its own, so it cannot be
// given a currency, which fails before any lot is matched.
#[test]
fn a_posting_no_currency_can_be_told_for_fails_before_the_lots() {
    let journal = after_ten_held(
        "  Assets:S  1 AAA {2 USD}\n  Assets:Cash  -2 USD\n\
         2026-01-05 *\n  Assets:S  5 AAA {}\n  Assets:S  -50 AAA {1 EUR}\n  Assets:Cash  50 EUR\n  Assets:Cash  -1 USD\n",
    );
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([[12, "booking-error", "cannot-infer-currency"]])
    );
}

// A total which cannot be divided is ours to refuse, but lots refused beside it are the error of
// the transaction. The reference crashes on the total alone, so no probe has it.
#[test]
fn lots_are_refused_before_a_total_which_cannot_be_divided() {
    let journal = after_ten_held(
        "  Assets:S  -50 AAA {1 EUR}\n  Assets:S  0 BBB {{10 EUR}}\n  Assets:S  1 DDD {EUR}\n  Assets:Cash  1 EUR\n",
    );
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([[8, "booking-error", "not-enough-lots"]])
    );
}

// The probes hold several currency groups, each with something to work out or a reason of its own
// to fail, and a sale which finds plain units and a zero of them held without a cost.
#[test]
fn several_currency_groups_are_booked_one_after_another() {
    let journal = probe("booking-open-costs");
    assert_eq!(short_findings("b.beancount", &journal), json!([]));
    assert_eq!(
        postings_of(&beancount_rows("b.beancount", &journal), 8),
        [
            json!(["Assets:F", "-10", 52, "1 EUR 2026-01-05"]),
            json!(["Assets:F", "-5", 52, "2 EUR 2026-01-05"]),
            json!(["Assets:F", "-4", 53, "3 EUR 2026-01-06"]),
            json!(["Assets:Cash", "32", 54, null]),
        ]
    );
    // The purchase is written first, but its currency is only the account's to supply.
    assert_eq!(
        postings_of(&beancount_rows("b.beancount", &journal), 10),
        [
            json!(["Assets:Cash", "-4", 62, null]),
            json!(["Assets:Cash", "4", 63, null]),
            json!(["Assets:N", "1", 61, "2 EUR 2026-01-08"]),
            json!(["Assets:Cash", "-2", 64, null]),
        ]
    );
    // A posting with a currency and no amount writes its currency, also when it has no row.
    let rows = beancount_rows("b.beancount", &journal);
    let order = |index: usize| -> Vec<u64> {
        let postings = rows[index][5].as_array().unwrap();
        postings.iter().map(|p| p[3].as_u64().unwrap()).collect()
    };
    assert_eq!(order(11), [67, 70, 68, 69]);
    assert_eq!(order(12), [74, 73, 75]);
    assert_eq!(order(13), [81, 82, 79, 80]);
    assert_eq!(
        short_findings("b.beancount", &probe("booking-open-costs-errors")),
        json!([
            [10, "booking-error", "too-many-missing-numbers"],
            [17, "booking-error", "negative-cost"],
            [23, "booking-error", "too-many-missing-numbers"],
            [33, "booking-error", "cannot-infer-currency"],
        ])
    );
}

#[test]
fn a_method_on_the_open_directive_beats_the_option() {
    let journal = include_str!("../../../spec/beancount/probes/booking-option.beancount");
    let rows = beancount_rows("o.beancount", journal);
    // LIFO from the option takes the lot at 30; FIFO from the open directive takes the lot at 10.
    assert_eq!(postings_of(&rows, 2)[0][3], json!("30 EUR 2026-01-03"));
    assert_eq!(postings_of(&rows, 3)[0][3], json!("10 EUR 2026-01-02"));
}

#[test]
fn strict_is_the_default_and_refuses_an_ambiguous_sale() {
    for probe in [
        include_str!("../../../spec/beancount/probes/booking-default-is-strict.beancount"),
        include_str!("../../../spec/beancount/probes/booking-strict-ambiguous.beancount"),
    ] {
        let found = short_findings("s.beancount", probe);
        assert_eq!(found, json!([[9, "booking-error", "ambiguous-lot-match"]]));
    }
}

#[test]
fn strict_lets_one_lot_match_a_partial_sale_and_selectors_pick_lots() {
    let journal =
        include_str!("../../../spec/beancount/probes/booking-strict-single-lot.beancount");
    assert_eq!(findings("s.beancount", journal), json!([]));
    let rows = beancount_rows("s.beancount", journal);
    assert_eq!(postings_of(&rows, 1)[0][3], json!("10 EUR 2026-01-02"));
    assert_eq!(postings_of(&rows, 3)[0][3], json!("20 EUR 2026-01-11"));
    assert_eq!(postings_of(&rows, 4)[0][3], json!("10 EUR 2026-01-02"));
}

#[test]
fn strict_with_size_takes_the_lot_of_the_same_size() {
    let journal = include_str!("../../../spec/beancount/probes/booking-strict-with-size.beancount");
    let rows = beancount_rows("s.beancount", journal);
    assert_eq!(postings_of(&rows, 2)[0][3], json!("20 EUR 2026-01-03"));
}

#[test]
fn none_never_matches_lots() {
    let journal = include_str!("../../../spec/beancount/probes/booking-none.beancount");
    assert_eq!(findings("n.beancount", journal), json!([]));
    let rows = beancount_rows("n.beancount", journal);
    assert_eq!(postings_of(&rows, 2)[0][3], json!("15 EUR 2026-01-10"));
    assert_eq!(rows[3][5][0][4], json!("20 EUR"));
}

#[test]
fn labels_and_dates_select_lots() {
    let journal = include_str!("../../../spec/beancount/probes/booking-selectors.beancount");
    assert_eq!(findings("l.beancount", journal), json!([]));
    let rows = beancount_rows("l.beancount", journal);
    assert_eq!(
        postings_of(&rows, 3)[0][3],
        json!("10 EUR 2026-01-03 second")
    );
    assert_eq!(postings_of(&rows, 4)[0][3], json!("12 EUR 2026-01-04"));
    // A price on a reduction stays a price.
    assert_eq!(rows[5][5][0][4], json!("20 EUR"));
}

#[test]
fn a_negative_posting_with_a_cost_and_no_lot_adds_a_negative_lot() {
    let journal =
        include_str!("../../../spec/beancount/probes/lots-negative-without-lot.beancount");
    assert_eq!(findings("n.beancount", journal), json!([]));
    let rows = beancount_rows("n.beancount", journal);
    assert_eq!(postings_of(&rows, 0)[0][3], json!("2 BTC 2026-01-02"));
    assert_eq!(postings_of(&rows, 1)[0][3], json!("4 BTC 2026-01-03"));
    assert_eq!(postings_of(&rows, 2)[0][3], json!("2 BTC 2026-01-02"));
}

#[test]
fn average_booking_is_refused_without_a_panic() {
    let journal = include_str!("../../../spec/beancount/probes/refused/average-booking.beancount");
    let l = ledgermill::load(&[file("a.beancount", journal)]);
    assert!(l.transactions().is_empty());
    assert_eq!(
        short_findings("a.beancount", journal),
        json!([[5, "unsupported-syntax", "average-booking"]])
    );
}

#[test]
fn a_large_high_precision_unbalanced_cost_transaction_is_kept_and_reported_unbalanced() {
    let journal = concat!(
        "2026-01-01 open Assets:A\n",
        "2026-01-01 open Assets:Cash\n",
        "2026-01-01 * \"unbalanced\"\n",
        "  Assets:A  10000.0000 AAPL {1.0000 EUR}\n",
        "  Assets:Cash  -1.0000 EUR\n",
    );
    let ledger = ledgermill::load(&[file("u.beancount", journal)]);
    assert_eq!(ledger.transactions().len(), 1);
    assert_eq!(ledger.check().len(), 1);
    assert_eq!(ledger.check()[0].code, "unbalanced-transaction");
    assert_eq!(ledger.check()[0].line, 3);
    assert_eq!(
        ledger.check()[0].details["residual"],
        json!([{ "commodity": "EUR", "quantity": "9999.00000000" }])
    );
}

#[test]
fn a_huge_unbalanced_cost_transaction_is_kept_and_reported_unbalanced() {
    // bean-check 3.2.3 prints `(999999999999999999999999.0000 EUR)` for this journal.
    let journal = concat!(
        "2026-01-01 open Assets:A\n",
        "2026-01-01 open Assets:Cash\n",
        "\n",
        "2026-01-02 * \"big\"\n",
        "  Assets:A  (1000000000000 * 1000000000000) AAPL {1.0000 EUR}\n",
        "  Assets:Cash  -1.0000 EUR\n",
    );
    let ledger = ledgermill::load(&[file("u.beancount", journal)]);
    assert_eq!(ledger.transactions().len(), 1);
    assert_eq!(
        short_findings("u.beancount", journal),
        json!([[4, "unbalanced-transaction", null]])
    );
    assert_eq!(
        ledger.check()[0].details["residual"],
        json!([{ "commodity": "EUR", "quantity": "999999999999999999999999.0000" }])
    );
}

#[test]
fn a_huge_unbalanced_cost_transaction_with_a_negative_residual_or_many_places_is_kept() {
    // (units, cost, cash, residual): each residual is what bean-check 3.2.3 prints for the journal.
    let cases = [
        (
            "-(1000000000000 * 1000000000000)",
            "1.0000",
            "1.0000",
            "-999999999999999999999999.0000",
        ),
        (
            "(1000000000000 * 1000000000000)",
            "1.0000000000",
            "-1.0000000000",
            "999999999999999999999999.0000",
        ),
        (
            "(1000000000000 * 1000000000000)",
            "1",
            "-1",
            "999999999999999999999999",
        ),
        (
            "(100000000000000 * 100000000000000)",
            "1",
            "-1.0000",
            "9999999999999999999999999999",
        ),
    ];
    for (units, cost, cash, residual) in cases {
        let journal = format!(
            "2026-01-01 open Assets:A\n2026-01-01 open Assets:Cash\n\n2026-01-02 * \"big\"\n  Assets:A  {units} AAPL {{{cost} EUR}}\n  Assets:Cash  {cash} EUR\n"
        );
        let ledger = ledgermill::load(&[file("u.beancount", &journal)]);
        assert_eq!(ledger.transactions().len(), 1, "{units} {cost} {cash}");
        assert_eq!(
            ledger.check()[0].details["residual"],
            json!([{ "commodity": "EUR", "quantity": residual }]),
            "{units} {cost} {cash}"
        );
    }
}

/// Four accounts open on lines 1-4, a blank line, so the first transaction starts on line 6.
const OPENED: &str = "2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n2026-01-01 open Assets:Cash\n2026-01-01 open Income:X\n\n";
/// About 5e28, which fits `Decimal` (7.9e28), written as an expression because a literal of more
/// than 22 characters is refused. Two of them do not fit.
const HALF_MAX: &str = "(50000000000000 * 1000000000000000)";
/// About 3e28: two of them fit, three do not.
const THIRD_MAX: &str = "(30000000000000 * 1000000000000000)";
/// 1e19: two of them multiplied do not fit `Decimal`.
const TEN_E19: &str = "10000000000000000000";

/// The findings of `body` under the accounts of [`OPENED`], and the last posting of its last
/// transaction. These figures are past what a 96-bit decimal holds; the reference (bean-check
/// 3.2.3) computes them.
fn booked(body: &str) -> (Value, Value) {
    let journal = format!("{OPENED}{body}");
    let rows = beancount_rows("o.beancount", &journal);
    let last = rows.as_array().unwrap().last().unwrap();
    let posting = last[5].as_array().unwrap().last().unwrap();
    (
        short_findings("o.beancount", &journal),
        json!([posting[1], posting[2]]),
    )
}

#[test]
fn weights_past_96_bits_are_balanced_as_the_reference_balances_them() {
    let unbalanced = json!([[6, "unbalanced-transaction", null]]);
    let half = format!("{HALF_MAX} EUR");
    for postings in [
        format!("  Assets:A  {TEN_E19} AAPL {{{TEN_E19} EUR}}\n  Assets:Cash  -1 EUR\n"),
        format!("  Assets:A  -{TEN_E19} AAPL @ {TEN_E19} EUR\n  Assets:Cash  1 EUR\n"),
        format!("  Assets:A  {half}\n  Assets:B  {half}\n  Assets:Cash  {half}\n"),
        format!(
            "  Assets:A  2 AAPL {{{half}}}\n  Assets:B  1 MSFT @ {half}\n  Assets:Cash  -1 EUR\n"
        ),
    ] {
        let (findings, _) = booked(&format!("2026-01-02 * \"t\"\n{postings}"));
        assert_eq!(findings, unbalanced, "{postings}");
    }
}

#[test]
fn an_elided_posting_takes_a_sum_past_96_bits() {
    let half = format!("{HALF_MAX} EUR");
    for (postings, left) in [
        (
            format!("  Assets:A  {half}\n  Assets:B  {half}\n"),
            "-1.000000000000000000000000000E+29",
        ),
        (
            format!("  Assets:A  {TEN_E19} AAPL {{{TEN_E19} EUR}}\n"),
            "-1.000000000000000000000000000E+38",
        ),
    ] {
        let body = format!("2026-01-02 * \"t\"\n{postings}  Assets:Cash\n");
        assert_eq!(booked(&body), (json!([]), json!([left, "EUR"])));
    }
}

#[test]
fn an_account_holds_and_sells_more_than_96_bits_of_weight() {
    let day = |d: u32, units: &str, cash: &str| {
        format!("2026-01-0{d} * \"t\"\n  Assets:A  {units}\n  Assets:Cash  {cash}\n\n")
    };
    let cash = format!("-{THIRD_MAX} EUR");
    for units in [
        format!("{THIRD_MAX} EUR"),
        format!("{THIRD_MAX} AAPL {{1 EUR}}"),
    ] {
        let body: String = (2..=4).map(|d| day(d, &units, &cash)).collect();
        assert_eq!(booked(&body).0, json!([]), "{units}");
    }
    // Two lots of 5e28 bought with different money: the sale weighs both.
    let body = format!(
        "2026-01-02 * \"b\"\n  Assets:A  1 AAPL {{{HALF_MAX} EUR}}\n  Assets:Cash  -{HALF_MAX} EUR\n\n\
         2026-01-03 * \"b\"\n  Assets:A  1 AAPL {{{HALF_MAX} EUR, 2026-01-03}}\n  Assets:B  -{HALF_MAX} EUR\n\n\
         2026-01-04 * \"sale\"\n  Assets:A  -2 AAPL {{}}\n  Assets:Cash  1 EUR\n  Income:X\n"
    );
    let left = "1.000000000000000000000000000E+29";
    assert_eq!(booked(&body), (json!([]), json!([left, "EUR"])));
}

#[test]
fn figures_that_fit_decimal_exactly_are_still_booked() {
    let journal = format!(
        "{OPENED}2026-01-02 * \"t\"\n  Assets:A  1000000000 AAPL {{1000000000 EUR}}\n  Assets:Cash  -1000000000000000000 EUR\n\n\
         2026-01-03 * \"t\"\n  Assets:A  {HALF_MAX} EUR\n  Assets:Cash  -{HALF_MAX} EUR\n"
    );
    assert_eq!(findings("f.beancount", &journal), json!([]));
    assert_eq!(
        transactions("f.beancount", &journal)
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

// Prices, costs and lots far below one: every figure has the reference's digits, a lot is found at
// the cost it was written or worked out with, and equal lots keep their own digits.
#[test]
fn figures_keep_every_digit_the_reference_gives_them() {
    let journal = probe("booking-exact-figures");
    assert_eq!(short_findings("b.beancount", &journal), json!([]));
    let rows = beancount_rows("b.beancount", &journal);
    let lots: Vec<Value> = rows
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|t| t[5].as_array().unwrap())
        .filter(|p| !p[5].is_null())
        .map(|p| json!([p[3], p[1], p[5]]))
        .collect();
    let lot = |line: u32, units: &str, lot: &str| json!([line, units, lot]);
    let third = "0.006666666666666666666666666667 EUR";
    assert_eq!(
        lots,
        [
            lot(8, "10", "2.50000000000000000000000000 EUR 2026-01-02"),
            lot(11, "-10", "2.50000000000000000000000000 EUR 2026-01-02"),
            lot(15, "-3000", &format!("{third} 2026-01-04")),
            lot(16, "10", "2.00000000000000000000000000 EUR 2026-01-04"),
            lot(19, "3000", &format!("{third} 2026-01-05")),
            lot(23, "-3000", &format!("{third} 2026-01-05")),
            lot(24, "10", "2.00000000000000000000000000 EUR 2026-01-06"),
            lot(27, "2", "2.00 EUR 2026-01-07"),
            lot(28, "3", "2 EUR 2026-01-07"),
            lot(33, "-2", "2.00 EUR 2026-01-07"),
            lot(34, "-3", "2 EUR 2026-01-07"),
            lot(41, "3", "2 EUR 2026-01-09"),
            lot(53, "1", "1234567890123457.673456789012 EUR 2026-01-11"),
            lot(58, "1.25", "33.33 EUR 2026-01-12"),
            lot(
                59,
                "3000",
                "0.002333333333333333333333333333 EUR 2026-01-12"
            ),
            lot(64, "-1.25", "33.33 EUR 2026-01-12"),
            lot(
                64,
                "-5.75",
                "0.002333333333333333333333333333 EUR 2026-01-12"
            ),
            lot(
                65,
                "-2783807.588075880758807588076",
                "0.00000123 EUR 2026-01-13",
            ),
        ]
    );
    // added up one lot at a time; a lot after the other it would end in 073
    assert_eq!(rows[11][5][3][1], json!("-2783807.588075880758807588076"));
    assert_eq!(rows[8][5][3][4], json!("2 EUR"));
}

// Units left out are rounded to the fewest places written for their commodity, and weigh what they
// were rounded to. None at all is no row; a quantity which only rounds to zero is one.
#[test]
fn units_left_out_are_rounded_to_the_places_written_for_the_commodity() {
    let journal = probe("booking-units-rounded");
    let worked_out: Vec<Value> = beancount_rows("b.beancount", &journal)
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|t| t[5].as_array().unwrap())
        .filter(|p| [10, 16, 21, 25, 31, 36, 42, 47, 52].contains(&p[3].as_u64().unwrap()))
        .map(|p| json!([p[3], p[1]]))
        .collect();
    assert_eq!(
        worked_out,
        [
            json!([10, "30.3"]),
            json!([16, "33.3"]),
            json!([21, "32.66666666666666666666666667"]),
            json!([25, "33.3"]),
            json!([42, "0.0"]),
            json!([47, "-0.0"]),
            json!([52, "0.0"]),
        ]
    );
    let mut reported: Vec<(u64, String)> = short_findings("b.beancount", &journal)
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            (
                f[0].as_u64().unwrap(),
                f[2].as_str().or(f[1].as_str()).unwrap().into(),
            )
        })
        .collect();
    reported.sort();
    let unbalanced = |line| (line, "unbalanced-transaction".to_string());
    let zero = |line| (line, "zero-amount-at-cost".to_string());
    assert_eq!(
        reported,
        [
            unbalanced(5),
            unbalanced(13),
            unbalanced(24),
            unbalanced(40),
            zero(42),
            unbalanced(45),
            zero(47),
            unbalanced(50),
        ]
    );
}

// A price which names no currency is in the one the account's lots cost, never in that of cash or
// units it holds.
#[test]
fn a_price_without_a_currency_takes_the_cost_currency_of_the_lots_held() {
    let journal = probe("booking-price-without-currency");
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [39, "booking-error", "cannot-infer-currency"],
            [45, "booking-error", "cannot-infer-currency"],
        ])
    );
    let rows = beancount_rows("b.beancount", &journal);
    let priced: Vec<Value> = rows
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|t| t[5].as_array().unwrap())
        .filter(|p| !p[4].is_null())
        .map(|p| json!([p[3], p[4]]))
        .collect();
    assert_eq!(
        priced,
        [
            json!([20, "20 USD"]),
            json!([26, "20 USD"]),
            json!([32, "20 USD"]),
            json!([33, "2 USD"]),
        ]
    );
}

// What ledgermill refuses hides the whole journal, so it is refused only where booking finds no
// error of the journal's own.
#[test]
fn booking_is_asked_before_a_posting_is_refused() {
    let journal = probe("booking-refusals-after-errors");
    let not_enough = |line: u32| json!([line, "booking-error", "not-enough-lots"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [11, "booking-error", "cannot-infer-units"],
            [7, "booking-error", "too-many-missing-numbers"],
            not_enough(9),
            not_enough(13),
            not_enough(17),
            not_enough(21),
        ])
    );
    assert_eq!(
        beancount_rows("b.beancount", &journal)
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // With nothing else to report, each is still refused.
    let opened = "2026-01-01 open Assets:S\n2026-01-01 open Assets:C\n2026-01-04 *\n";
    for (postings, construct) in [
        (
            "  Assets:C  0 DDD @ EUR\n  Assets:C  5 EUR\n",
            "inferred-price",
        ),
        (
            "  Assets:S  0 BBB {{10 EUR}}\n  Assets:C\n",
            "number-too-precise",
        ),
        (
            "  Assets:S  5 BBB {1 EUR} @ EUR\n  Assets:C  -5 EUR\n",
            "inferred-price",
        ),
    ] {
        assert_eq!(
            short_findings("b.beancount", &format!("{opened}{postings}")),
            json!([[3, "unsupported-syntax", construct]]),
            "{postings}"
        );
    }
    // A total price on units left out is the journal's own error, which hides nothing.
    let units_out = "  Assets:C  AAA @@ 10 EUR\n  Assets:C  -100.00 EUR\n";
    assert_eq!(
        short_findings("b.beancount", &format!("{opened}{units_out}")),
        json!([
            [4, "booking-error", "cannot-infer-units"],
            [3, "unbalanced-transaction", null],
        ])
    );
}

// Postings are listed in the order booking took their currency groups, which a posting with no row,
// an elided one and `{}` with neither units nor currency each have a say in.
#[test]
fn postings_are_listed_in_the_order_their_currency_groups_were_booked() {
    let journal = probe("booking-group-order");
    let missing = |line: u32| json!([line, "booking-error", "too-many-missing-numbers"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            missing(32),
            missing(36),
            [40, "booking-error", "not-enough-lots"],
        ])
    );
    let rows = beancount_rows("b.beancount", &journal);
    let order = |index: usize| -> Vec<Value> {
        let postings = rows[index][5].as_array().unwrap();
        postings.iter().map(|p| json!([p[3], p[1]])).collect()
    };
    let lines =
        |index: usize| -> Vec<Value> { order(index).iter().map(|row| row[0].clone()).collect() };
    assert_eq!(lines(1), [15, 16, 13, 14]);
    assert_eq!(lines(2), [22, 23, 20, 21]);
    assert_eq!(
        order(3),
        [
            json!([26, "5"]),
            json!([27, "-5"]),
            json!([26, "-3"]),
            json!([28, "-5"]),
            json!([29, "2"]),
        ]
    );
}

// A total price on no units is a price of nothing, and hides nothing. `{}` and `@` alone take the
// commodity of their account, and there is none to take unless it holds exactly one.
#[test]
fn a_total_price_on_no_units_and_postings_with_neither_units_nor_currency() {
    let journal = probe("booking-zero-units-total-price");
    let currency = |line: u32| json!([line, "booking-error", "cannot-infer-currency"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            // reported as the file is read, so before every booking error
            [26, "booking-error", "cannot-infer-units"],
            currency(14),
            currency(18),
            [22, "booking-error", "too-many-missing-numbers"],
        ])
    );
    let rows = beancount_rows("b.beancount", &journal);
    let posting = &rows[1][5][0];
    assert_eq!([&posting[1], &posting[4]], [&json!("0"), &json!("0 EUR")]);
}

// NONE matches no lot, but holds one position per cost, so a lot sold in full is not held: it
// gives no currency to a later price which names none.
#[test]
fn under_none_a_lot_sold_in_full_is_not_held() {
    let journal = probe("booking-none-cancelled");
    let currency = |line: u32| json!([line, "booking-error", "cannot-infer-currency"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([currency(25), currency(31)])
    );
}

// The reference says both of a negative total price on units left out, in this order, as it reads
// the file, also of an entry which a division by zero below then drops.
#[test]
fn a_negative_total_price_on_units_left_out_has_both_errors() {
    let both = |line: u32| {
        [
            json!([line, "booking-error", "negative-price"]),
            json!([line, "booking-error", "cannot-infer-units"]),
        ]
    };
    let unbalanced = |line: u32| json!([line, "unbalanced-transaction", null]);
    let [a, b] = both(5);
    let [c, d] = both(13);
    let [e, f] = both(17);
    assert_eq!(
        short_findings(
            "b.beancount",
            &probe("booking-negative-total-units-left-out")
        ),
        json!([
            a,
            b,
            [9, "booking-error", "cannot-infer-units"],
            c,
            d,
            e,
            f,
            unbalanced(4),
            unbalanced(8),
            unbalanced(12),
        ])
    );
    let dropped = "2026-01-01 open Assets:S\n2026-01-01 open Assets:C\n2026-01-02 *\n  Assets:S  BBB @@ -10 EUR\n  Assets:C  (1/0) + 1 EUR\n";
    let [a, b] = both(4);
    assert_eq!(
        short_findings("b.beancount", dropped),
        json!([a, b, [5, "division-by-zero", null]])
    );
}

// A posting with a cost or price and no commodity needs one from its account, with units or
// without: after a second elided posting is objected to, and before anything is booked.
#[test]
fn a_commodity_nothing_says_is_asked_for_in_the_order_of_the_reference() {
    let journal = probe("booking-commodity-nothing-says");
    let currency = |line: u32| json!([line, "booking-error", "cannot-infer-currency"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [13, "booking-error", "ambiguous-auto-posting"],
            currency(17),
            currency(21),
            currency(25),
        ])
    );
}

// Of several postings with no commodity to take, the one blamed is the first of the first currency
// group, a posting whose group was inferred coming after those which name theirs.
#[test]
fn a_missing_commodity_is_blamed_group_by_group() {
    let journal = probe("booking-commodity-blamed");
    let currency = |line: u32| json!([line, "booking-error", "cannot-infer-currency"]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([currency(8), currency(13), currency(17)])
    );
}

// A posting with a cost or price may leave out its commodity: it takes the one its account held
// before the transaction, with units or without.
#[test]
fn a_posting_takes_the_commodity_its_account_holds() {
    let journal = probe("booking-commodity-from-account");
    assert_eq!(short_findings("b.beancount", &journal), json!([]));
    let rows = beancount_rows("b.beancount", &journal);
    let taken = |transaction: usize| -> Vec<(String, String)> {
        let postings = rows[transaction][5].as_array().unwrap();
        postings
            .iter()
            .filter(|p| p[0] != json!("Assets:C") && p[0] != json!("Income:G"))
            .map(|p| (p[0].to_string(), p[2].to_string()))
            .collect()
    };
    let posting =
        |account: &str, commodity: &str| (format!("\"{account}\""), format!("\"{commodity}\""));
    let (s, t) = (posting("Assets:S", "AAA"), posting("Assets:T", "BBB"));
    assert_eq!(taken(1), [s.clone(), s.clone(), s.clone()]);
    assert_eq!(taken(2), [s.clone(), t.clone()]);
    assert_eq!(taken(3), [s.clone(), t.clone()]);
    assert_eq!(taken(4), [t]);
    assert_eq!(taken(5), [posting("Assets:S", "CCC"), s]);
}

// What is left over is added up with every posting in its place, the elided one at its own: the
// 28th digit of the sum depends on the order.
#[test]
fn what_is_left_over_is_added_up_in_the_order_of_the_postings() {
    let journal = probe("booking-residual-in-posting-order");
    let unbalanced = |line: u32| json!([line, "unbalanced-transaction", null]);
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            unbalanced(5),
            unbalanced(10),
            unbalanced(20),
            unbalanced(25),
            unbalanced(31),
        ])
    );
}

// The row of a lot taken whole has the digits it was held in, not those of the sale, and what is
// worked out from it follows.
#[test]
fn a_lot_taken_whole_is_written_as_it_was_held() {
    let rows = beancount_rows("b.beancount", &probe("booking-whole-lot-digits"));
    let units: Vec<Vec<String>> = rows.as_array().unwrap()[1..]
        .iter()
        .map(|t| {
            let postings = t[5].as_array().unwrap().iter();
            postings
                .map(|p| p[1].as_str().unwrap().to_string())
                .collect()
        })
        .collect();
    assert_eq!(
        units,
        [
            vec!["-2.00", "-3.0", "8.00"],
            vec!["-2.0", "-3.00", "5.00"],
            vec!["2", "-2"],
            vec!["-1.000", "3.000"],
            vec!["5.00", "-5.00", "-9", "9.00"],
            vec!["5.00", "-5.00"],
            vec!["-10.00", "10.00"],
        ]
    );
}

// A lot added to at a cost written with other digits shows those of the last posting applied to it,
// in the order written. A sale counts too, with the digits its row has.
#[test]
fn a_lot_shows_the_cost_digits_of_the_last_posting_applied_to_it() {
    let journal = probe("booking-lot-cost-digits");
    assert_eq!(findings("b.beancount", &journal), json!([]));
    let rows = beancount_rows("b.beancount", &journal);
    let last = rows.as_array().unwrap().last().unwrap();
    let costs: Vec<(&str, &str)> = last[5]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p[0] != json!("Assets:C"))
        .map(|p| (p[0].as_str().unwrap(), p[5].as_str().unwrap()))
        .collect();
    assert_eq!(
        costs,
        [
            ("Assets:A", "7.0000 EUR 2026-01-02"),
            ("Assets:B", "7.0 EUR 2026-01-02"),
            ("Assets:D", "7.00 EUR 2026-01-02"),
            ("Assets:E", "7.00 EUR 2026-01-02"),
            ("Assets:F", "7.0000 EUR 2026-01-02"),
            ("Assets:G", "7.0 EUR 2026-01-02"),
            ("Assets:H", "7.00 EUR 2026-01-02"),
            ("Assets:I", "7.0000 EUR 2026-01-02"),
            ("Assets:J", "7.0000 EUR 2026-01-02"),
            ("Assets:Q", "7.0000 EUR 2026-01-02"),
            ("Assets:Q", "8.0 EUR 2026-01-02"),
            ("Assets:N", "7 EUR 2026-01-02"),
            ("Assets:W", "7.00 EUR 2026-01-02"),
            ("Assets:W", "7.00000 EUR 2026-01-02"),
        ]
    );
}

// The tolerance of a currency comes from the postings as booked, whether or not they wrote it: the
// commodity of the account, a plain amount without one, the lots a sale took. A posting with its
// cost or price worked out does not count.
#[test]
fn an_amount_without_its_currency_counts_for_the_tolerance() {
    let journal = probe("booking-tolerance-without-currency");
    assert_eq!(
        short_findings("b.beancount", &journal),
        json!([
            [33, "unbalanced-transaction", null],
            [43, "unbalanced-transaction", null],
            [49, "unbalanced-transaction", null]
        ])
    );
}

// A lot topped up and sold from in one transaction keeps its place among the others; only one which
// reaches zero on the way, applying the postings as written, comes back last.
#[test]
fn a_lot_topped_up_and_sold_from_keeps_its_place() {
    let rows = beancount_rows("b.beancount", &probe("booking-lots-keep-their-places"));
    let last = rows.as_array().unwrap().last().unwrap();
    let taken: Vec<(&str, &str)> = last[5]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p[0] != json!("Assets:C"))
        .map(|p| (p[0].as_str().unwrap(), p[1].as_str().unwrap()))
        .collect();
    assert_eq!(
        taken,
        [
            ("Assets:A", "-7"),
            ("Assets:A", "-2"),
            ("Assets:B", "-2"),
            ("Assets:B", "-7"),
            ("Assets:D", "7"),
            ("Assets:D", "2"),
        ]
    );
}
