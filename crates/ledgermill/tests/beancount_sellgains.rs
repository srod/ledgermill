//! `plugin "beancount.plugins.sellgains"`: a sale whose cash is not units times price is reported
//! (spec/beancount/sellgains.md). Every journal is a probe of the spec, and each expected line is
//! the reference's own, as recorded in the note.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Finding, load};
use serde_json::{Value, json};
use support::*;

/// `(60 EUR, 5 USD)` for the `[{commodity, quantity}]` of a finding's details; `()` when empty.
fn sums(list: &Value) -> String {
    let items: Vec<String> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            format!(
                "{} {}",
                a["quantity"].as_str().unwrap(),
                a["commodity"].as_str().unwrap()
            )
        })
        .collect();
    format!("({})", items.join(", "))
}

/// `LINE: (expected) vs. (proceeds); difference: (difference)` of each sale finding, as the
/// reference prints it after the file name, in the order reported.
fn reports(found: &[Finding], named: bool) -> Value {
    Value::Array(
        found
            .iter()
            .filter(|f| f.code == "proceeds-mismatch")
            .map(|f| {
                let d = &f.details;
                let place = if named {
                    format!("{}:{}", f.file, f.line)
                } else {
                    f.line.to_string()
                };
                json!(format!(
                    "{place}: {} vs. {}; difference: {}",
                    sums(&d["expected"]),
                    sums(&d["proceeds"]),
                    sums(&d["difference"])
                ))
            })
            .collect(),
    )
}

fn sales(journal: &str) -> Value {
    reports(load(&[file("p.beancount", journal)]).check(), false)
}

fn sales_of(name: &str) -> Value {
    sales(&probe(name))
}

/// `[line, code]` of every finding, in the order reported.
fn codes(journal: &str) -> Value {
    Value::Array(
        findings("p.beancount", journal)
            .as_array()
            .unwrap()
            .iter()
            .map(|f| json!([f["line"], f["code"]]))
            .collect(),
    )
}

#[test]
fn a_sale_whose_cash_is_not_units_times_price_is_reported_on_its_header() {
    // 22 and 27 the cash off either way, 42 the purchase, 55 `!`, 60 `txn`, 65 a sale over two
    // postings; the match (17), a cost with no price (32), a price with no cost (37), a purchase
    // with a loss (46) and a sale at its cost (51) give nothing.
    assert_eq!(
        sales_of("sellgains"),
        json!([
            "22: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "27: (60 EUR) vs. (61 EUR); difference: (-1 EUR)",
            "42: (-60 EUR) vs. (-55 EUR); difference: (-5 EUR)",
            "55: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "60: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "65: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
        ])
    );
}

#[test]
fn only_the_postings_that_are_proceeds_are_added_up() {
    assert_eq!(
        sales_of("sellgains-proceeds"),
        json!([
            "36: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "41: (60 EUR) vs. (50 EUR); difference: (10 EUR)",
            "51: (60 EUR) vs. (40 EUR); difference: (20 EUR)",
            "74: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "85: (60 EUR) vs. (63.0 EUR); difference: (-3.0 EUR)",
            "114: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "125: (10 EUR) vs. (9.999999999999999999999999999 EUR); difference: (0.000000000000000000000000001 EUR)",
        ])
    );
}

#[test]
fn the_limit_is_one_unit_of_the_last_place_of_the_coarsest_amount_of_each_currency() {
    assert_eq!(
        sales_of("sellgains-tolerance"),
        json!([
            "22: (12.001 EUR) vs. (12 EUR); difference: (0.001 EUR)",
            "32: (12.11 EUR) vs. (12.0 EUR); difference: (0.11 EUR)",
            "42: (12.0101 EUR) vs. (12.00 EUR); difference: (0.0101 EUR)",
            "52: (11.9899 EUR) vs. (12.00 EUR); difference: (-0.0101 EUR)",
            "62: (12.0011 EUR) vs. (12.000 EUR); difference: (0.0011 EUR)",
            "72: (60 EUR) vs. (60.0101 EUR); difference: (-0.0101 EUR)",
            "87: (12.02 EUR) vs. (12 EUR); difference: (0.02 EUR)",
            "92: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)",
            "97: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)",
            "102: (12.0100 EUR) vs. (12 EUR); difference: (0.0100 EUR)",
            "107: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)",
            "122: (60 EUR) vs. (60.011 EUR); difference: (-0.011 EUR)",
            "146: (55.110 USD, 60 EUR) vs. (55.0 USD, 60.01 EUR); difference: (0.110 USD, -0.01 EUR)",
            "154: (9.999999999999999999999999999 EUR) vs. (10 EUR); difference: (-0.000000000000000000000000001 EUR)",
        ])
    );
}

#[test]
fn several_sales_and_currencies_make_one_report_with_every_currency_in_it() {
    assert_eq!(
        sales_of("sellgains-currencies"),
        json!([
            "36: (115 EUR) vs. (114 EUR); difference: (1 EUR)",
            "48: (5 EUR) vs. (4 EUR); difference: (1 EUR)",
            "62: (55 USD, 60 EUR) vs. (55 USD, 59 EUR); difference: (1 EUR)",
            "70: (55 USD, 60 EUR) vs. (54 USD, 59 EUR); difference: (1 USD, 1 EUR)",
            "78: (60 EUR) vs. (70 USD); difference: (-70 USD, 60 EUR)",
            "84: (60 EUR) vs. (2 USD, 60 EUR); difference: (-2 USD)",
            "96: () vs. (1 EUR); difference: (-1 EUR)",
            "101: (60 EUR) vs. (); difference: (60 EUR)",
        ])
    );
}

#[test]
fn the_currencies_come_out_in_the_order_of_the_reference() {
    // `USD`, `EUR`, `JPY`, `CAD`, `GBP`, then the others as the postings were written.
    assert_eq!(
        sales_of("sellgains-currencies-order"),
        json!([
            "22: (55 USD, 60 EUR, 75 JPY, 80 CAD, 65 GBP, 70 AAA, 85 BBB) vs. (); difference: (55 USD, 60 EUR, 75 JPY, 80 CAD, 65 GBP, 70 AAA, 85 BBB)"
        ])
    );
}

#[test]
fn the_cost_is_not_how_it_is_written_and_the_price_is_booked_per_unit() {
    assert_eq!(
        sales_of("sellgains-forms"),
        json!([
            "20: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "25: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "35: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "40: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "45: (-60 EUR) vs. (-50 EUR); difference: (-10 EUR)",
            "49: (-60 EUR) vs. (-61 EUR); difference: (1 EUR)",
            "74: (7.50 EUR) vs. (7 EUR); difference: (0.50 EUR)",
        ])
    );
}

#[test]
fn a_sale_over_several_lots_is_still_a_sale() {
    assert_eq!(
        sales_of("sellgains-lots"),
        json!(["28: (144 EUR) vs. (143 EUR); difference: (1 EUR)"])
    );
    assert_eq!(
        sales_of("sellgains-lots-none"),
        json!(["20: (60 EUR) vs. (59 EUR); difference: (1 EUR)"])
    );
}

#[test]
fn a_negative_price_is_used_without_its_sign() {
    // The booking errors stand on the postings (16, 21), the report on the header of the second.
    let journal = probe("sellgains-negative-price");
    assert_eq!(
        sales(&journal),
        json!(["20: (60 EUR) vs. (-60 EUR); difference: (120 EUR)"])
    );
    assert_eq!(
        codes(&journal),
        json!([
            [16, "booking-error"],
            [21, "booking-error"],
            [20, "proceeds-mismatch"],
        ])
    );
    // The transaction is kept, whatever the plugin.
    let loaded = load(&[file("p.beancount", &journal)]);
    assert_eq!(loaded.transactions().len(), 3);
}

#[test]
fn a_negative_price_comes_out_with_the_parse_errors_before_the_booking_errors() {
    // With or without a cost, in file order: lines 14, 18 and 31, then the two booking errors. The
    // reference prints one more, the balance error of line 13 (the price with no cost, kept without
    // its sign); ledgermill leaves that transaction out and says nothing more (check-errors.md).
    assert_eq!(
        codes(&probe("negative-price-order-readable")),
        json!([
            [14, "booking-error"],
            [18, "booking-error"],
            [31, "booking-error"],
            [11, "booking-error"],
            [28, "booking-error"],
        ])
    );
    let findings = findings("p.beancount", &probe("negative-price-order-readable"));
    let negative: Vec<u64> = findings
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["details"]["reason"] == "negative-price")
        .map(|f| f["line"].as_u64().unwrap())
        .collect();
    // One each, not one more when booking looks at the transaction.
    assert_eq!(negative, [14, 18, 31]);
}

#[test]
fn a_price_that_starts_with_a_minus_sign_is_negative_only_when_its_value_is() {
    // `@ -1 + 3 EUR` (line 8) is 2 EUR: the token on line 12 is the first error, and the prices
    // written as one signed number come after it.
    assert_eq!(
        codes(&probe("negative-price-expression")),
        json!([
            [12, "parse-error"],
            [16, "booking-error"],
            [20, "booking-error"],
            [24, "booking-error"],
            [28, "booking-error"],
        ])
    );
}

#[test]
fn the_lines_of_a_stray_run_say_nothing_about_their_negative_prices() {
    // Only the first line of the run is reported, as a syntax error; the reference drops the three
    // lines whole, with the parser reading the file or not.
    assert_eq!(
        codes(&probe("negative-price-stray-run")),
        json!([[10, "parse-error"]])
    );
    assert_eq!(
        codes(&probe("negative-price-stray-run-token")),
        json!([[10, "parse-error"], [15, "parse-error"]])
    );
}

#[test]
fn a_negative_price_above_a_division_by_zero_is_reported_and_one_below_is_not() {
    // The reference drops the entry at the failing posting: lines 9 and 20 come out before the
    // divisions at 10 and 21; 11, 16 and 26 are below a failing line and say nothing.
    assert_eq!(
        codes(&probe_refused(
            "number-expression-division-by-zero-negative-price"
        )),
        json!([
            [9, "booking-error"],
            [10, "division-by-zero"],
            [15, "division-by-zero"],
            [20, "booking-error"],
            [21, "division-by-zero"],
            [25, "division-by-zero"],
        ])
    );
}

#[test]
fn a_negative_price_before_an_unreadable_token_is_the_first_error() {
    // The reference reports the negative prices at 16, 20 and 33 with the token at 24, in file order.
    let found = codes(&probe("negative-price-order"));
    assert_eq!(
        found,
        json!([
            [16, "booking-error"],
            [20, "booking-error"],
            [24, "parse-error"],
            [33, "booking-error"],
        ])
    );
}

#[test]
fn a_transaction_booking_rejects_is_not_looked_at_and_one_that_does_not_balance_is() {
    // Three booking errors, the reports of 30 and 35, then the balance error of 35 last.
    let journal = probe("sellgains-rejected");
    assert_eq!(
        sales(&journal),
        json!([
            "30: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "35: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
        ])
    );
    assert_eq!(
        codes(&journal),
        json!([
            [15, "booking-error"],
            [20, "booking-error"],
            [28, "booking-error"],
            [30, "proceeds-mismatch"],
            [35, "proceeds-mismatch"],
            [35, "unbalanced-transaction"],
        ])
    );
}

#[test]
fn the_reports_stand_after_booking_and_documents_and_before_the_pad_step_by_date() {
    // The sale of 01-02 on line 57 comes before the one of 01-04 on line 27. The last three
    // lines of the probe (a bad root, the parse error of the reference) are left out: ledgermill
    // stops at it, as the reference's own first error does.
    let full = probe("sellgains-order");
    assert_eq!(codes(&full), json!([[63, "invalid-account-name"]]));
    let journal = full.split_once("2026-01-02 * \"an account root").unwrap().0;
    assert_eq!(
        codes(journal),
        json!([
            [55, "booking-error"],
            [51, "ignored-syntax"],
            [57, "proceeds-mismatch"],
            [27, "proceeds-mismatch"],
            [50, "unused-pad"],
            [49, "assertion-failed"],
            [48, "duplicate-open"],
            [45, "account-not-open"],
            [42, "currency-not-allowed"],
            [41, "duplicate-assertion"],
            [36, "duplicate-commodity"],
            [32, "unbalanced-transaction"],
        ])
    );
}

#[test]
fn the_plugin_lines_decide_the_order_with_other_plugins() {
    // `sellgains` first: its two reports, then the duplicate; `noduplicates` first: the other
    // way round. `auto_accounts` and `implicit_prices` add no error.
    assert_eq!(
        codes(&probe("sellgains-plugins")),
        json!([
            [13, "proceeds-mismatch"],
            [18, "proceeds-mismatch"],
            [18, "duplicate-entry"],
        ])
    );
    assert_eq!(
        codes(&probe("sellgains-plugins-reversed")),
        json!([
            [17, "duplicate-entry"],
            [12, "proceeds-mismatch"],
            [17, "proceeds-mismatch"],
        ])
    );
}

#[test]
fn each_plugin_line_is_a_run_that_reports_every_sale_again() {
    let report_16 = "16: (60 EUR) vs. (59 EUR); difference: (1 EUR)";
    let report_21 = "21: (60 EUR) vs. (61 EUR); difference: (-1 EUR)";
    assert_eq!(
        sales_of("sellgains-twice"),
        json!([
            report_16, report_21, report_16, report_21, report_16, report_21
        ])
    );
}

#[test]
fn the_names_of_the_roots_at_the_end_of_the_file_say_which_postings_are_proceeds() {
    assert_eq!(
        sales_of("sellgains-roots-income"),
        json!(["22: (60 EUR) vs. (59 EUR); difference: (1 EUR)"])
    );
    assert_eq!(
        sales_of("sellgains-roots-others"),
        json!([
            "24: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
            "35: (60 EUR) vs. (59 EUR); difference: (1 EUR)",
        ])
    );
    // The sale at 17 has its gain under the name `Income` had before: left out, and the cash
    // is right.
    assert_eq!(
        sales_of("sellgains-roots-after"),
        json!(["22: (60 EUR) vs. (59 EUR); difference: (1 EUR)"])
    );
}

#[test]
fn an_account_under_a_root_that_was_renamed_away_is_the_parse_error_and_nothing_else() {
    // The reference reports the sale of line 17 next to it; ledgermill stops at the bad
    // account, as for every entry (spec/beancount/sellgains.md, "Not settled").
    let journal = probe("sellgains-roots-unknown");
    assert_eq!(codes(&journal), json!([[19, "invalid-account-name"]]));
}

// Several files in one set (spec/beancount/several-files.md): only the root's line counts.

macro_rules! in_set {
    ($name:literal) => {
        file(
            $name,
            include_str!(concat!(
                "../../../spec/beancount/probes/several-files/",
                $name
            )),
        )
    };
}

fn set_sales(files: &[ledgermill::SourceFile]) -> Value {
    reports(load(files).check(), true)
}

#[test]
fn the_root_line_makes_the_check_run_over_every_file_by_date_then_line() {
    let (a, b, c) = (
        in_set!("sellgains-a.beancount"),
        in_set!("sellgains-b.beancount"),
        in_set!("sellgains-c.beancount"),
    );
    let a14 = "sellgains-a.beancount:14: (60 EUR) vs. (59 EUR); difference: (1 EUR)";
    let b3 = "sellgains-b.beancount:3: (60 EUR) vs. (61 EUR); difference: (-1 EUR)";
    let c6 = "sellgains-c.beancount:6: (60 EUR) vs. (59 EUR); difference: (1 EUR)";
    assert_eq!(set_sales(&[a.clone(), b.clone()]), json!([a14, b3]));
    // `b` has no line: as the root, nothing is checked, whatever follows.
    assert_eq!(set_sales(&[b.clone(), a.clone()]), json!([]));
    // `c`'s sale is on a day `a` shares, on line 6: the file does not come in.
    assert_eq!(
        set_sales(&[a.clone(), c.clone(), b.clone()]),
        json!([c6, a14, b3])
    );
    assert_eq!(
        set_sales(&[a.clone(), b.clone(), c.clone()]),
        json!([c6, a14, b3])
    );
    assert_eq!(set_sales(&[c, a, b.clone()]), json!([c6, a14, b3]));
    assert_eq!(set_sales(&[b]), json!([]));
}

// What stays refused.

fn probe_refused(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../spec/beancount/probes/refused/{name}.beancount",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn a_configuration_string_is_refused_by_name() {
    let found = findings("p.beancount", &probe_refused("sellgains-config"));
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["code"], json!("unsupported-syntax"));
    assert_eq!(found[0]["details"]["construct"], json!("plugin"));
    assert_eq!(
        found[0]["details"]["name"],
        json!("beancount.plugins.sellgains")
    );
}

#[test]
fn a_shared_income_root_counts_when_another_root_is_proceeds() {
    let difference = "16: (60 EUR) vs. (50 EUR); difference: (10 EUR)";
    assert_eq!(
        sales_of("sellgains-roots-income-takes-expenses"),
        json!([
            difference,
            "21: (60 EUR) vs. (50 EUR); difference: (10 EUR)"
        ])
    );
    assert_eq!(
        sales_of("sellgains-roots-income-takes-assets"),
        json!(["15: (60 EUR) vs. (50 EUR); difference: (10 EUR)"])
    );
    for name in [
        "sellgains-roots-expenses-takes-income",
        "sellgains-roots-equity-takes-income",
    ] {
        assert_eq!(sales_of(name), json!([difference]));
    }
    assert_eq!(sales_of("sellgains-roots-swap"), json!([]));
}

#[test]
fn what_the_reference_cannot_run_or_ledgermill_cannot_limit_is_refused() {
    // A price to work out next to a cost crashes the plugin; tolerance options are not built.
    for name in [
        "sellgains-inferred-price",
        "sellgains-tolerance-multiplier",
        "sellgains-tolerance-multiplier-old-name",
        "sellgains-tolerance-options",
        "sellgains-tolerance-default-star",
        "sellgains-tolerance-cost",
    ] {
        let loaded = load(&[file("p.beancount", &probe_refused(name))]);
        assert!(
            loaded
                .check()
                .iter()
                .any(|f| f.code == "unsupported-syntax"),
            "{name}"
        );
        assert!(loaded.transactions().is_empty(), "{name}");
    }
}

#[test]
fn many_plugin_lines_are_refused_before_they_multiply_the_errors() {
    let journal = format!(
        "{}{}",
        "plugin \"beancount.plugins.sellgains\"\n".repeat(300),
        "2026-01-01 open Assets:A\n"
    );
    let found = findings("p.beancount", &journal);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["details"]["construct"], json!("sellgains-limit"));
}

#[test]
fn the_plugin_line_changes_nothing_the_ledger_lists() {
    let plugin = "plugin \"beancount.plugins.sellgains\"";
    for name in ["sellgains", "sellgains-proceeds", "sellgains-rejected"] {
        let journal = probe(name);
        // The line becomes a comment: every other line stays where it was.
        let without = journal.replace(plugin, "; no plugin");
        assert_ne!(journal, without);
        let (with, bare) = (
            load(&[file("p.beancount", &journal)]),
            load(&[file("p.beancount", &without)]),
        );
        let lists = |l: &ledgermill::Ledger| json!([l.transactions(), l.postings(), l.prices()]);
        assert_eq!(lists(&with), lists(&bare), "{name}");
        assert!(!with.postings().is_empty());
        assert_eq!(
            ledgermill::format(&file("p.beancount", &journal)).replace(plugin, "; no plugin"),
            ledgermill::format(&file("p.beancount", &without)),
            "{name}"
        );
    }
}
