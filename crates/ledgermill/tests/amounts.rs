//! Amount forms and decimal places. Expected values: hledger 1.52.4 on the named probes
//! (mantissa and places from `show.sh`, written here as exact decimal strings).
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::json;
use support::*;

#[test]
fn amount_forms_give_commodity_and_quantity() {
    let probe = include_str!("../../../spec/hledger/probes/amount-forms.journal");
    assert_eq!(
        amounts("amount-forms.journal", probe),
        json!([
            [1, [["a", "", "3"], ["b", "", "-3"]]],
            [5, [["a", "$", "3.50"], ["b", "$", "-3.50"]]],
            [9, [["a", "$", "-3.50"], ["b", "$", "3.50"]]],
            [13, [["a", "EUR", "3.50"], ["b", "EUR", "-3.50"]]],
            [17, [["a", "EUR", "3.50"], ["b", "EUR", "-3.50"]]],
            [21, [["a", "EUR", "3.50"], ["b", "EUR", "-3.50"]]],
            [25, [["a", "EUR", "-3.50"], ["b", "EUR", "3.50"]]],
            [29, [["a", "€", "3.50"], ["b", "€", "-3.50"]]],
            [33, [["a", "руб", "3"], ["b", "руб", "-3"]]],
            [37, [["a", "元", "1"], ["b", "元", "-1"]]],
            [41, [["a", "eur", "3"], ["b", "eur", "-3"]]],
            [45, [["a", "E", "2"], ["b", "E", "-2"]]]
        ])
    );
    assert_eq!(findings("amount-forms.journal", probe), json!([]));
}

#[test]
fn a_commodity_directive_without_a_sample_clears_the_commoditys_mark() {
    let probe = include_str!("../../../spec/hledger/probes/directive-commodity-cleared.journal");
    assert_eq!(
        amounts("directive-commodity-cleared.journal", probe),
        json!([
            [3, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [9, [["a", "EUR", "12.5"], ["b", "EUR", "-12.5"]]],
            [16, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [23, [["a", "EUR", "12.5"], ["b", "EUR", "-12.5"]]],
            [31, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [38, [["a", "", "12.5"], ["b", "", "-12.5"]]],
            [45, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [51, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [59, [["a", "EUR", "125"], ["b", "EUR", "-125"]]]
        ])
    );
    assert_eq!(
        findings("directive-commodity-cleared.journal", probe),
        json!([])
    );
}

#[test]
fn format_lines_are_read_with_the_mark_from_before_the_directive() {
    let probe =
        include_str!("../../../spec/hledger/probes/directive-commodity-format-block.journal");
    assert_eq!(
        amounts("directive-commodity-format-block.journal", probe),
        json!([
            [5, [["a", "EUR", "12.5"], ["b", "EUR", "-12.5"]]],
            [13, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [21, [["a", "EUR", "125"], ["b", "EUR", "-125"]]],
            [29, [["a", "USD", "12.5"], ["b", "USD", "-12.5"]]]
        ])
    );
    assert_eq!(
        findings("directive-commodity-format-block.journal", probe),
        json!([])
    );
    // The point groups digits here, so the sample has no decimal mark: hledger rejects it.
    let rejected = "commodity 1.000,00 EUR\ncommodity EUR\n  format 1000.00 EUR\n";
    let rejected = findings("rejected.journal", rejected);
    assert_eq!(rejected[0]["line"], 3);
    assert_eq!(rejected[0]["code"], "parse-error");
}

#[test]
fn a_comma_starts_a_number_only_after_a_symbol() {
    let probe = include_str!("../../../spec/hledger/probes/amount-leading-comma.journal");
    assert_eq!(
        amounts("amount-leading-comma.journal", probe),
        json!([
            [1, [["a", "EUR", "0.5"], ["b", "EUR", "-0.5"]]],
            [5, [["a", "EUR", "0.500"], ["b", "EUR", "-0.500"]]],
            [
                9,
                [
                    ["a", "EUR", "-0.5"],
                    ["b", "EUR", "-0.5"],
                    ["c", "EUR", "1.0"]
                ]
            ],
            [14, [["a", "X1", "0.5"], ["b", "X1", "-0.5"]]],
            [18, [["a", "EUR", "5"], ["b", "EUR", "-5"]]],
            [22, [["a", "EUR,", "5"], ["b", "EUR,", "-5"]]],
            [26, [["a", ",", "5"], ["b", ",", "-5"]]],
            [30, [["a", "EUR", "0.5"], ["b", "USD", "-0.25"]]],
            [36, [["a", "EUR", "0.500"], ["b", "EUR", "-0.500"]]],
            [42, [["a", "GBP", "125"], ["b", "GBP", "-125"]]],
            [49, [["a", "CHF", "125"], ["b", "CHF", "-125"]]],
            [55, [["a", "SEK", "125"], ["b", "SEK", "-125"]]]
        ])
    );
    assert_eq!(findings("amount-leading-comma.journal", probe), json!([]));
    // No digit right after it, or a second mark: hledger rejects these.
    for amount in ["EUR ,", "EUR ,5,", "EUR ,5.0", ",5 EUR"] {
        let journal = format!("2026-01-01 x\n  a  {amount}\n  b\n");
        assert_eq!(
            findings("rejected.journal", &journal)[0]["code"],
            "parse-error",
            "{amount}"
        );
    }
}

#[test]
fn quantities_keep_the_places_as_written() {
    let probe = include_str!("../../../spec/hledger/probes/decimal-places.journal");
    assert_eq!(
        amounts("decimal-places.journal", probe),
        json!([
            [1, [["a", "", "0.30"], ["b", "", "0.7"], ["c", "", "-1"]]],
            [6, [["a", "", "0.00"], ["b", "", "0"]]],
            [10, [["a", "EUR", "0.000"], ["b", "EUR", "0"]]],
            [
                14,
                [
                    ["a", "EUR", "1234567.8901234"],
                    ["b", "EUR", "-1234567.8901234"]
                ]
            ]
        ])
    );
    assert_eq!(findings("decimal-places.journal", probe), json!([]));
}
