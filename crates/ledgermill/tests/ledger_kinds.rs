//! What each kind of ledger answers: none, hledger only, Beancount only, and both
//! (spec/beancount/several-files.md, spec/hledger/cost.md, spec/hledger/value-prices.md).
//!
//! Figures are worked out by hand from the journals below. The ones that depend on the reference
//! tools (which same-day price wins, the order of the Beancount price table, the checks' order) were
//! checked with hledger 1.52.4 and `spec/beancount/run-ref.sh`.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{
    AccountRoots, Finding, Holding, HoldingsQuery, Ledger, Quantity, SourceFile, Transaction, load,
};
use serde_json::{Value, json};
use support::{file, short_lines};

// Every transaction and price below is dated 2026-01-05, so only the tie rules order them.

/// Its price (30) is on line 9, `b2`'s (20) on line 1: the Beancount price table goes by line.
fn b1() -> SourceFile {
    file(
        "b1.beancount",
        "2026-01-01 open Assets:Stock\n2026-01-01 open Assets:Bank\n\n2026-01-05 * \"b1\"\n  Assets:Stock   2 STOCK {10 EUR}\n  Assets:Bank  -20 EUR\n\n\n2026-01-05 price STOCK 30 EUR\n",
    )
}

fn b2() -> SourceFile {
    file(
        "b2.beancount",
        "2026-01-05 price STOCK 20 EUR\n\n2026-01-05 * \"b2\"\n  Assets:Stock   3 STOCK {10 EUR}\n  Assets:Bank  -30 EUR\n",
    )
}

fn h1() -> SourceFile {
    file(
        "h1.journal",
        "2026-01-05 h1\n    Assets:Stock   5 STOCK @ 7 EUR\n    Assets:Bank\n\nP 2026-01-05 STOCK 40 EUR\n",
    )
}

fn h2() -> SourceFile {
    file(
        "h2.journal",
        "P 2026-01-05 STOCK 50 EUR\n\n2026-01-05 h2\n    Assets:Stock   7 STOCK @ 7 EUR\n    Assets:Bank\n",
    )
}

fn empty_journal() -> SourceFile {
    file("empty.journal", "")
}

fn empty_beancount() -> SourceFile {
    file("empty.beancount", "")
}

fn query(commodity: &str, end: Option<&str>, today: &str) -> HoldingsQuery {
    HoldingsQuery {
        commodity: commodity.into(),
        end: end.map(Into::into),
        today: today.into(),
    }
}

fn eur_query() -> HoldingsQuery {
    query("EUR", None, "2026-02-01")
}

/// `Assets:Bank` in EUR and `Assets:Stock` in STOCK: the only holdings of the journals above.
fn bank_and_stock(bought: u32, units: u32, value: u32) -> Vec<Holding> {
    let eur = |n: String| {
        vec![Quantity {
            commodity: "EUR".into(),
            quantity: n,
        }]
    };
    let spent = format!("-{bought}");
    vec![
        Holding {
            account: "Assets:Bank".into(),
            commodity: "EUR".into(),
            units: spent.clone(),
            cost: eur(spent.clone()),
            value: eur(spent.clone()),
            cost_value: eur(spent),
        },
        Holding {
            account: "Assets:Stock".into(),
            commodity: "STOCK".into(),
            units: units.to_string(),
            cost: eur(bought.to_string()),
            value: eur(value.to_string()),
            cost_value: eur(bought.to_string()),
        },
    ]
}

/// One transaction as `at_cost` or `value` gives it, from the two numbers of its postings.
fn line(stock: u32, bank: u32) -> String {
    format!("2026-01-05  Assets:Stock: EUR {stock} | Assets:Bank: EUR -{bank}")
}

fn names(transactions: &[Transaction]) -> Vec<&str> {
    transactions
        .iter()
        .map(|t| t.description.as_str())
        .collect()
}

fn price_rows(l: &Ledger) -> Vec<(&str, &str)> {
    l.prices()
        .iter()
        .map(|p| (p.file.as_str(), p.rate.quantity.as_str()))
        .collect()
}

fn posting_rows(l: &Ledger) -> Vec<(&str, u32)> {
    l.postings()
        .iter()
        .map(|p| (p.file.as_str(), p.line))
        .collect()
}

fn finding_rows(l: &Ledger) -> Vec<(&str, &str, u32)> {
    l.check()
        .iter()
        .map(|f| (f.file.as_str(), f.code.as_str(), f.line))
        .collect()
}

/// What a test compares of an error: `(file, line, details)`.
fn error_of<T: std::fmt::Debug>(result: Result<T, Finding>) -> (String, u32, Value) {
    let f = result.unwrap_err();
    (f.file, f.line, serde_json::to_value(f.details).unwrap())
}

fn argument(name: &str, value: &str) -> (String, u32, Value) {
    (
        String::new(),
        0,
        json!({ "argument": name, "value": value }),
    )
}

fn no_commodity() -> (String, u32, Value) {
    (
        String::new(),
        0,
        json!({ "construct": "value-without-commodity" }),
    )
}

#[test]
fn no_input_answers_with_nothing_and_still_checks_the_arguments() {
    for l in [load(&[]), Ledger::default()] {
        assert!(l.transactions().is_empty());
        assert!(l.postings().is_empty());
        assert!(l.prices().is_empty());
        assert!(l.check().is_empty());
        assert!(l.roots().is_none());
        assert_eq!(l.at_cost().unwrap(), []);
        assert_eq!(l.value("2026-01-05", "EUR").unwrap(), []);
        assert_eq!(l.holdings(&eur_query()).unwrap(), []);
        assert_eq!(
            error_of(l.value("2026-02-30", "")),
            argument("date", "2026-02-30")
        );
        assert_eq!(error_of(l.value("2026-01-05", "")), no_commodity());
        assert_eq!(
            error_of(l.holdings(&query("", Some("soon"), "later"))),
            argument("end", "soon")
        );
        assert_eq!(
            error_of(l.holdings(&query("", None, "later"))),
            argument("today", "later")
        );
        assert_eq!(
            error_of(l.holdings(&query("", None, "2026-02-01"))),
            no_commodity()
        );
    }
}

#[test]
fn an_empty_file_of_either_format_holds_nothing_and_only_beancount_has_roots() {
    for (files, roots) in [
        (vec![empty_journal()], None),
        (vec![empty_beancount()], Some(AccountRoots::default())),
        (
            vec![empty_journal(), empty_beancount()],
            Some(AccountRoots::default()),
        ),
        (
            vec![empty_beancount(), empty_journal()],
            Some(AccountRoots::default()),
        ),
    ] {
        let l = load(&files);
        assert_eq!(l.roots(), roots.as_ref());
        assert!(l.check().is_empty() && l.transactions().is_empty());
        assert!(l.postings().is_empty() && l.prices().is_empty());
        assert_eq!(l.at_cost().unwrap(), []);
        assert_eq!(l.value("2026-01-05", "EUR").unwrap(), []);
        assert_eq!(l.holdings(&eur_query()).unwrap(), []);
    }
}

/// The lists and answers of one manifest. `at_cost` and `value` are `(stock, bank)` per
/// transaction, in the order of the transactions; `holdings` is `(bought, units, value)`.
struct Expected {
    files: Vec<SourceFile>,
    names: &'static [&'static str],
    postings: &'static [(&'static str, u32)],
    prices: &'static [(&'static str, &'static str)],
    at_cost: &'static [(u32, u32)],
    value: &'static [(u32, u32)],
    holdings: (u32, u32, u32),
}

fn assert_answers(e: &Expected) {
    let l = load(&e.files);
    let manifest: Vec<&str> = e.files.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(l.check(), [], "{manifest:?}");
    assert_eq!(names(l.transactions()), e.names, "{manifest:?}");
    assert_eq!(posting_rows(&l), e.postings, "{manifest:?}");
    assert_eq!(price_rows(&l), e.prices, "{manifest:?}");
    for (answer, expected) in [
        (l.at_cost().unwrap(), e.at_cost),
        (l.value("2026-01-05", "EUR").unwrap(), e.value),
    ] {
        let lines: Vec<String> = expected.iter().map(|&(s, b)| line(s, b)).collect();
        assert_eq!(short_lines(&answer), lines, "{manifest:?}");
        // Result `i` is for transaction `i`.
        for (got, listed) in answer.iter().zip(l.transactions()) {
            assert_eq!(got.source, listed.source, "{manifest:?}");
        }
    }
    let (bought, units, value) = e.holdings;
    assert_eq!(
        l.holdings(&eur_query()).unwrap(),
        bank_and_stock(bought, units, value),
        "{manifest:?}"
    );
}

#[test]
fn a_ledger_of_one_hledger_file_has_no_roots() {
    let expected = Expected {
        files: vec![h1()],
        names: &["h1"],
        postings: &[("h1.journal", 2), ("h1.journal", 3)],
        prices: &[("h1.journal", "40")],
        at_cost: &[(35, 35)],
        value: &[(200, 35)],
        holdings: (35, 5, 200),
    };
    assert_answers(&expected);
    assert!(load(&expected.files).roots().is_none());
}

#[test]
fn several_hledger_files_are_one_ledger_and_the_price_read_last_wins() {
    let forward = Expected {
        files: vec![h1(), h2()],
        names: &["h1", "h2"],
        postings: &[
            ("h1.journal", 2),
            ("h1.journal", 3),
            ("h2.journal", 4),
            ("h2.journal", 5),
        ],
        prices: &[("h1.journal", "40"), ("h2.journal", "50")],
        at_cost: &[(35, 35), (49, 49)],
        value: &[(250, 35), (350, 49)],
        holdings: (84, 12, 600),
    };
    let backward = Expected {
        files: vec![h2(), h1()],
        names: &["h2", "h1"],
        postings: &[
            ("h2.journal", 4),
            ("h2.journal", 5),
            ("h1.journal", 2),
            ("h1.journal", 3),
        ],
        prices: &[("h2.journal", "50"), ("h1.journal", "40")],
        at_cost: &[(49, 49), (35, 35)],
        value: &[(280, 49), (200, 35)],
        holdings: (84, 12, 480),
    };
    for expected in [forward, backward] {
        assert_answers(&expected);
        assert!(load(&expected.files).roots().is_none());
    }
}

#[test]
fn a_beancount_ledger_lists_same_day_prices_by_line_before_file() {
    let one = Expected {
        files: vec![b1()],
        names: &["b1"],
        postings: &[("b1.beancount", 5), ("b1.beancount", 6)],
        prices: &[("b1.beancount", "30")],
        at_cost: &[(20, 20)],
        value: &[(60, 20)],
        holdings: (20, 2, 60),
    };
    let two = Expected {
        files: vec![b1(), b2()],
        names: &["b1", "b2"],
        postings: &[
            ("b1.beancount", 5),
            ("b1.beancount", 6),
            ("b2.beancount", 4),
            ("b2.beancount", 5),
        ],
        prices: &[("b2.beancount", "20"), ("b1.beancount", "30")],
        at_cost: &[(20, 20), (30, 30)],
        value: &[(60, 20), (90, 30)],
        holdings: (50, 5, 150),
    };
    for expected in [one, two] {
        assert_answers(&expected);
        assert_eq!(
            load(&expected.files).roots(),
            Some(&AccountRoots::default())
        );
    }
}

// In a mix, the Beancount ledger still values at 30, the last of its own price table, although the
// merged list puts its 20 after its 30 when `b1` is before `b2` in the manifest.

#[test]
fn a_mix_breaks_same_day_ties_by_manifest_position_beancount_first() {
    for expected in [
        Expected {
            files: vec![b1(), b2(), h1(), h2()],
            names: &["b1", "b2", "h1", "h2"],
            postings: &[
                ("b1.beancount", 5),
                ("b1.beancount", 6),
                ("b2.beancount", 4),
                ("b2.beancount", 5),
                ("h1.journal", 2),
                ("h1.journal", 3),
                ("h2.journal", 4),
                ("h2.journal", 5),
            ],
            prices: &[
                ("b1.beancount", "30"),
                ("b2.beancount", "20"),
                ("h1.journal", "40"),
                ("h2.journal", "50"),
            ],
            at_cost: &[(20, 20), (30, 30), (35, 35), (49, 49)],
            value: &[(60, 20), (90, 30), (250, 35), (350, 49)],
            holdings: (134, 17, 750),
        },
        Expected {
            files: vec![b1(), h1(), b2(), h2()],
            names: &["b1", "h1", "b2", "h2"],
            postings: &[
                ("b1.beancount", 5),
                ("b1.beancount", 6),
                ("h1.journal", 2),
                ("h1.journal", 3),
                ("b2.beancount", 4),
                ("b2.beancount", 5),
                ("h2.journal", 4),
                ("h2.journal", 5),
            ],
            prices: &[
                ("b1.beancount", "30"),
                ("h1.journal", "40"),
                ("b2.beancount", "20"),
                ("h2.journal", "50"),
            ],
            at_cost: &[(20, 20), (35, 35), (30, 30), (49, 49)],
            value: &[(60, 20), (250, 35), (90, 30), (350, 49)],
            holdings: (134, 17, 750),
        },
    ] {
        assert_answers(&expected);
    }
}

#[test]
fn a_mix_breaks_same_day_ties_by_manifest_position_hledger_first() {
    for expected in [
        Expected {
            files: vec![h1(), h2(), b1(), b2()],
            names: &["h1", "h2", "b1", "b2"],
            postings: &[
                ("h1.journal", 2),
                ("h1.journal", 3),
                ("h2.journal", 4),
                ("h2.journal", 5),
                ("b1.beancount", 5),
                ("b1.beancount", 6),
                ("b2.beancount", 4),
                ("b2.beancount", 5),
            ],
            prices: &[
                ("h1.journal", "40"),
                ("h2.journal", "50"),
                ("b1.beancount", "30"),
                ("b2.beancount", "20"),
            ],
            at_cost: &[(35, 35), (49, 49), (20, 20), (30, 30)],
            value: &[(250, 35), (350, 49), (60, 20), (90, 30)],
            holdings: (134, 17, 750),
        },
        Expected {
            files: vec![h1(), b1(), h2(), b2()],
            names: &["h1", "b1", "h2", "b2"],
            postings: &[
                ("h1.journal", 2),
                ("h1.journal", 3),
                ("b1.beancount", 5),
                ("b1.beancount", 6),
                ("h2.journal", 4),
                ("h2.journal", 5),
                ("b2.beancount", 4),
                ("b2.beancount", 5),
            ],
            prices: &[
                ("h1.journal", "40"),
                ("b1.beancount", "30"),
                ("h2.journal", "50"),
                ("b2.beancount", "20"),
            ],
            at_cost: &[(35, 35), (20, 20), (49, 49), (30, 30)],
            value: &[(250, 35), (60, 20), (350, 49), (90, 30)],
            holdings: (134, 17, 750),
        },
    ] {
        assert_answers(&expected);
    }
}

#[test]
fn a_mix_with_an_empty_side_answers_for_the_other_and_keeps_beancount_roots() {
    let hledger_only = |files| Expected {
        files,
        names: &["h1"],
        postings: &[("h1.journal", 2), ("h1.journal", 3)],
        prices: &[("h1.journal", "40")],
        at_cost: &[(35, 35)],
        value: &[(200, 35)],
        holdings: (35, 5, 200),
    };
    let beancount_only = |files| Expected {
        files,
        names: &["b1"],
        postings: &[("b1.beancount", 5), ("b1.beancount", 6)],
        prices: &[("b1.beancount", "30")],
        at_cost: &[(20, 20)],
        value: &[(60, 20)],
        holdings: (20, 2, 60),
    };
    for expected in [
        hledger_only(vec![empty_beancount(), h1()]),
        hledger_only(vec![h1(), empty_beancount()]),
        beancount_only(vec![empty_journal(), b1()]),
        beancount_only(vec![b1(), empty_journal()]),
    ] {
        assert_answers(&expected);
        assert_eq!(
            load(&expected.files).roots(),
            Some(&AccountRoots::default())
        );
    }
}

// ───────────── findings ─────────────

/// An account nobody opened: a validation, which comes after the balance assertions.
fn unopened() -> SourceFile {
    file(
        "unopened.beancount",
        "2026-01-01 open Assets:A\n\n2026-01-02 * \"gift\"\n  Assets:A      5 EUR\n  Income:Gift  -5 EUR\n",
    )
}

fn failed_balance() -> SourceFile {
    file(
        "balance.beancount",
        "2026-01-01 open Assets:B\n2026-01-01 open Equity:O\n2026-01-02 balance Assets:B  1 EUR\n",
    )
}

fn unbalanced(name: &str) -> SourceFile {
    file(name, "2026-01-02 does not balance\n    a   5\n    b  -4\n")
}

#[test]
fn the_beancount_findings_stay_one_block_where_the_file_of_the_first_one_is() {
    // The block is the balance failure, then the unopened account, whatever the manifest says.
    let balance = ("balance.beancount", "assertion-failed", 3);
    let open = ("unopened.beancount", "account-not-open", 3);
    let first = ("1.journal", "unbalanced-transaction", 1);
    let second = ("2.journal", "unbalanced-transaction", 1);
    let h1 = || unbalanced("1.journal");
    let h2 = || unbalanced("2.journal");
    for (files, expected) in [
        (
            vec![unopened(), h1(), failed_balance(), h2()],
            [first, balance, open, second],
        ),
        (
            vec![failed_balance(), h1(), unopened(), h2()],
            [balance, open, first, second],
        ),
        (
            vec![h1(), unopened(), h2(), failed_balance()],
            [first, second, balance, open],
        ),
        (
            vec![h1(), failed_balance(), unopened(), h2()],
            [first, balance, open, second],
        ),
    ] {
        assert_eq!(finding_rows(&load(&files)), expected);
    }
}

#[test]
fn a_finding_outside_the_files_takes_the_place_of_its_ledgers_first_file() {
    let checked = || {
        file(
            "c.beancount",
            "plugin \"beancount.plugins.check_commodity\"\n2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n\n2026-01-02 * \"t\"\n  Assets:A   1 EUR\n  Assets:B  -1 EUR\n",
        )
    };
    let beancount = ("<check_commodity>", "missing-commodity", 0);
    let hledger = ("1.journal", "unbalanced-transaction", 1);
    assert_eq!(
        finding_rows(&load(&[unbalanced("1.journal"), checked()])),
        [hledger, beancount]
    );
    assert_eq!(
        finding_rows(&load(&[checked(), unbalanced("1.journal")])),
        [beancount, hledger]
    );
}

// ───────────── refused reads ─────────────

/// The whole Beancount ledger is refused; the root's renamed account root is still read.
fn refused_beancount() -> SourceFile {
    file(
        "r.beancount",
        "option \"name_assets\" \"Actifs\"\nplugin \"beancount.plugins.leakage\"\n",
    )
}

fn plugin_refusal() -> (String, u32, Value) {
    (
        "r.beancount".into(),
        2,
        json!({ "construct": "plugin", "name": "beancount.plugins.leakage" }),
    )
}

/// hledger reads and lists it, and `at_cost` and `holdings` refuse it.
fn refused_at_cost() -> SourceFile {
    file(
        "c.journal",
        "2026-01-01 kept\n    a  = 5 EUR\n    equity:conversion  -1 EUR\n    equity:conversion  1 EUR\n    b\n",
    )
}

fn cost_refusal() -> (String, u32, Value) {
    (
        "c.journal".into(),
        1,
        json!({ "construct": "cost-conversion-postings" }),
    )
}

/// A price of zero in a pair priced both ways: `value` and `holdings` refuse it.
fn zero_price() -> SourceFile {
    file(
        "z.beancount",
        include_str!("../../../spec/beancount/probes/refused/price-both-ways-zero.beancount"),
    )
}

fn zero_price_refusal() -> (String, u32, Value) {
    (
        "z.beancount".into(),
        7,
        json!({ "construct": "price-both-ways" }),
    )
}

#[test]
fn a_refused_beancount_ledger_fails_every_answer_and_hledger_is_still_listed() {
    for files in [[refused_beancount(), h1()], [h1(), refused_beancount()]] {
        let l = load(&files);
        assert_eq!(names(l.transactions()), ["h1"]);
        assert_eq!(posting_rows(&l), [("h1.journal", 2), ("h1.journal", 3)]);
        assert_eq!(price_rows(&l), [("h1.journal", "40")]);
        assert_eq!(l.roots().unwrap().assets, "Actifs");
        assert_eq!(error_of(l.at_cost()), plugin_refusal());
        assert_eq!(error_of(l.value("2026-01-05", "EUR")), plugin_refusal());
        assert_eq!(error_of(l.holdings(&eur_query())), plugin_refusal());
    }
}

#[test]
fn a_transaction_hledger_cannot_cost_fails_a_mix_but_not_its_value() {
    for files in [[refused_at_cost(), b1()], [b1(), refused_at_cost()]] {
        let l = load(&files);
        assert_eq!(l.transactions().len(), 2);
        assert_eq!(error_of(l.at_cost()), cost_refusal());
        assert_eq!(error_of(l.holdings(&eur_query())), cost_refusal());
        assert_eq!(l.value("2026-01-05", "EUR").unwrap().len(), 2);
    }
}

#[test]
fn when_both_ledgers_fail_the_error_is_the_one_of_the_first_file() {
    let beancount_first = load(&[refused_beancount(), refused_at_cost()]);
    assert_eq!(error_of(beancount_first.at_cost()), plugin_refusal());
    assert_eq!(
        error_of(beancount_first.holdings(&eur_query())),
        plugin_refusal()
    );
    assert_eq!(
        error_of(beancount_first.value("2026-01-05", "")),
        plugin_refusal()
    );

    let hledger_first = load(&[refused_at_cost(), refused_beancount()]);
    assert_eq!(error_of(hledger_first.at_cost()), cost_refusal());
    assert_eq!(
        error_of(hledger_first.holdings(&eur_query())),
        cost_refusal()
    );
    assert_eq!(
        error_of(hledger_first.value("2026-01-05", "")),
        no_commodity()
    );

    let beancount_first = load(&[zero_price(), refused_at_cost()]);
    assert_eq!(
        error_of(beancount_first.holdings(&query("CCC", None, "2026-02-01"))),
        zero_price_refusal()
    );
    let hledger_first = load(&[refused_at_cost(), zero_price()]);
    assert_eq!(
        error_of(hledger_first.holdings(&query("CCC", None, "2026-02-01"))),
        cost_refusal()
    );
    // hledger values it, so the Beancount error is the only one in either order.
    for l in [beancount_first, hledger_first] {
        assert_eq!(error_of(l.value("2026-01-03", "CCC")), zero_price_refusal());
    }
}

#[test]
fn a_bad_argument_comes_before_a_refusal_and_a_refusal_before_an_empty_commodity() {
    for files in [
        vec![refused_beancount()],
        vec![refused_beancount(), h1()],
        vec![h1(), refused_beancount()],
    ] {
        let l = load(&files);
        assert_eq!(error_of(l.value("soon", "")), argument("date", "soon"));
        assert_eq!(
            error_of(l.holdings(&query("", Some("soon"), "later"))),
            argument("end", "soon")
        );
        assert_eq!(
            error_of(l.holdings(&query("", None, "later"))),
            argument("today", "later")
        );
    }
    let l = load(&[refused_beancount()]);
    assert_eq!(error_of(l.value("2026-01-05", "")), plugin_refusal());
    assert_eq!(
        error_of(l.holdings(&query("", None, "2026-02-01"))),
        plugin_refusal()
    );
}

#[test]
fn an_empty_commodity_comes_before_the_price_and_cost_refusals() {
    for source in [zero_price(), refused_at_cost()] {
        let l = load(&[source]);
        assert_eq!(error_of(l.value("2026-01-03", "")), no_commodity());
        assert_eq!(
            error_of(l.holdings(&query("", None, "2026-02-01"))),
            no_commodity()
        );
        assert_eq!(error_of(l.value("soon", "CCC")), argument("date", "soon"));
        assert_eq!(
            error_of(l.holdings(&query("CCC", Some("soon"), "2026-02-01"))),
            argument("end", "soon")
        );
    }
}
