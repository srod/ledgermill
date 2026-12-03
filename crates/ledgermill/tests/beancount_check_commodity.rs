//! `plugin "beancount.plugins.check_commodity"`: a currency that is used and that no `commodity`
//! directive declares is reported once (spec/beancount/check-commodity.md). Every journal is a
//! probe of the spec, and each expected line is the reference's own, as recorded in the note.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Finding, Severity, load};
use serde_json::{Value, json};
use support::*;

/// `details.account`: a string, or null (present all the same) for a currency only `price` directives use.
fn account_of(f: &Finding) -> Option<&str> {
    let account = f
        .details
        .get("account")
        .expect("details.account is always there");
    assert!(account.is_null() || account.is_string(), "{account}");
    account.as_str()
}

/// The report of a finding as the reference prints it, without the entry it has none of.
fn said(f: &Finding) -> String {
    assert_eq!(f.severity, Severity::Error);
    let account = account_of(f).unwrap_or("Price Directive Context");
    format!(
        "{}:{}: Missing Commodity directive for '{}' in '{account}'",
        f.file,
        f.line,
        f.details["commodity"].as_str().unwrap()
    )
}

/// The reports of a set of files, in the order made.
fn reports_of(files: &[ledgermill::SourceFile]) -> Value {
    json!(
        load(files)
            .check()
            .iter()
            .filter(|f| f.code == "missing-commodity")
            .map(said)
            .collect::<Vec<_>>()
    )
}

fn reports(journal: &str) -> Value {
    reports_of(&[file("p.beancount", journal)])
}

fn reports_of_probe(name: &str) -> Value {
    reports(&probe(name))
}

#[test]
fn a_currency_used_and_not_declared_is_reported_once_on_the_smallest_account() {
    // `USD` is used four times and `GBP` twice, `EUR` is declared.
    assert_eq!(
        reports_of_probe("check-commodity"),
        json!([
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'",
        ])
    );
}

/// `{currency} in {account}` of each report, in the order made, for the probes with many.
fn short(name: &str) -> Vec<String> {
    short_of(&probe(name))
}

fn short_of(journal: &str) -> Vec<String> {
    load(&[file("p.beancount", journal)])
        .check()
        .iter()
        .filter(|f| f.code == "missing-commodity")
        .map(|f| {
            assert_eq!(f.severity, Severity::Error);
            format!(
                "{} {}",
                f.details["commodity"].as_str().unwrap(),
                account_of(f).unwrap_or("-")
            )
        })
        .collect()
}

#[test]
fn every_place_that_uses_a_currency_counts_and_the_others_do_not() {
    // Units, zero units, `@` and `@@`, `{}` and `{{}}`, a `balance`, an `open`'s currencies, a `price`
    // directive (both sides); not a `custom` value nor any metadata.
    assert_eq!(
        short("check-commodity-uses"),
        [
            "BAL Assets:Bal",
            "CST Assets:Cost",
            "OPA Assets:Open",
            "OPB Assets:Open",
            "ZER Assets:Other",
            "PRC Assets:Price",
            "PRT Assets:Price",
            "CSQ Assets:Total",
            "UNI Assets:Units",
            "PRB -",
            "PRQ -",
        ]
    );
}

#[test]
fn a_plugin_line_with_no_configuration_string_is_the_baseline_the_string_probes_change() {
    assert_eq!(
        short("check-commodity-no-config"),
        ["USD Assets:A", "USDX Assets:AB", "YYY -", "ZZZ -"]
    );
}

#[test]
fn options_metadata_text_a_late_commodity_and_a_tolerance_use_nothing() {
    // The only finding is the `balance` that a `pad` makes.
    assert_eq!(short("check-commodity-others"), ["PDB Assets:Pad"]);
}

#[test]
fn the_account_named_is_the_smallest_whichever_use_comes_first() {
    assert_eq!(
        short("check-commodity-which"),
        [
            "XA Assets:A",
            "XB Assets:A",
            "XD Assets:A",
            "XC Assets:B",
            "XE Assets:M",
            "EUR -",
        ]
    );
}

#[test]
fn accounts_and_currencies_are_ordered_by_code_point() {
    assert_eq!(
        short("check-commodity-sort"),
        [
            "SSS Assets:A-B",
            "UUU Assets:AB",
            "AAA Assets:Zed",
            "CCC Assets:Zed",
            "MMM Assets:Zed",
            "TTT Assets:Zed",
            "K Assets:Zz",
            "K'B Assets:Zz",
            "K-B Assets:Zz",
            "K.B Assets:Zz",
            "K1 Assets:Zz",
            "KB Assets:Zz",
            "K_B Assets:Zz",
            "NNN Assets:Zz",
        ]
    );
}

#[test]
fn a_price_directive_never_competes_with_an_account_and_its_group_comes_last() {
    assert_eq!(
        short("check-commodity-roots"),
        ["QQQ Zeta:Cash", "AAA -", "EUR -", "RRR -", "ZZZ -",]
    );
}

#[test]
fn what_booking_worked_out_counts_as_written_on_the_account_it_filled_in() {
    let found = short("check-commodity-booked");
    assert_eq!(found, ["ELD Assets:A", "INF Assets:M"]);
}

#[test]
fn an_account_that_is_closed_or_not_open_is_named_all_the_same() {
    let found = short("check-commodity-accounts");
    assert_eq!(
        found,
        [
            "CLO Assets:Closed",
            "LAT Assets:Late",
            "NEV Assets:Nada",
            "BNO Assets:Nobody",
        ]
    );
}

#[test]
fn the_padding_is_not_seen_and_a_rejected_transaction_is_not_there() {
    assert_eq!(short("check-commodity-pad"), ["PDB Liabilities:T"]);
    // `REJ` is only in the transaction booking rejects; `USD` names the kept ones.
    assert_eq!(short("check-commodity-rejected"), ["USD Assets:C"]);
}

#[test]
fn each_plugin_line_runs_it_once_more() {
    assert_eq!(
        reports_of_probe("check-commodity-twice"),
        json!([
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'",
        ])
    );
}

#[test]
fn implicit_prices_and_auto_accounts_change_no_finding_in_either_order() {
    let expected = [
        "BTC Assets:X",
        "USD Assets:X",
        "DAI Assets:Y",
        "ETH Assets:Y",
    ];
    assert_eq!(short("check-commodity-implicit"), expected);
    assert_eq!(short("check-commodity-implicit-reversed"), expected);
}

#[test]
fn a_parse_error_stops_the_checks_so_no_finding_follows_it() {
    let loaded = load(&[file("p.beancount", &probe("check-commodity-parse"))]);
    let codes: Vec<&str> = loaded.check().iter().map(|f| f.code.as_str()).collect();
    // The reference runs the plugin on what its parser kept, after the errors of the line; a file
    // ledgermill's parser rejects is not booked at all, as for `noduplicates`, so only the errors
    // of the parser come out.
    assert_eq!(codes.first(), Some(&"parse-error"));
    assert!(!codes.contains(&"missing-commodity"));
}

#[test]
fn the_plugin_stands_in_the_order_of_the_plugin_lines_among_the_others() {
    let order = |name: &str| -> Vec<String> {
        load(&[file("p.beancount", &probe(name))])
            .check()
            .iter()
            .map(|f| f.code.clone())
            .collect()
    };
    assert_eq!(
        order("check-commodity-plugins-first"),
        ["missing-commodity", "proceeds-mismatch", "duplicate-entry"]
    );
    assert_eq!(
        order("check-commodity-plugins-middle"),
        ["duplicate-entry", "missing-commodity", "proceeds-mismatch"]
    );
    assert_eq!(
        order("check-commodity-plugins-last"),
        ["proceeds-mismatch", "duplicate-entry", "missing-commodity"]
    );
}

#[test]
fn it_stands_after_the_booking_error_and_the_document_and_before_the_later_steps() {
    let found = load(&[file("p.beancount", &probe("check-commodity-order"))])
        .check()
        .to_vec();
    let at = |code: &str| found.iter().position(|f| f.code == code).unwrap();
    let first_missing = at("missing-commodity");
    assert!(at("booking-error") < first_missing);
    assert!(at("ignored-syntax") < first_missing);
    assert!(first_missing < at("duplicate-entry"));
    assert!(first_missing < at("proceeds-mismatch"));
    assert!(first_missing < at("unused-pad"));
    assert!(first_missing < at("assertion-failed"));
    // Two currencies, as the reference lists: `USD` on an account, then the price directive's.
    assert_eq!(
        found
            .iter()
            .filter(|f| f.code == "missing-commodity")
            .map(said)
            .collect::<Vec<_>>(),
        [
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cur'",
            "<check_commodity>:0: Missing Commodity directive for 'PDG' in 'Price Directive Context'",
        ]
    );
}

#[test]
fn nothing_is_dropped_and_every_probe_lists_what_it_lists_without_the_line() {
    for name in [
        "check-commodity",
        "check-commodity-uses",
        "check-commodity-which",
        "check-commodity-booked",
        "check-commodity-twice",
        "check-commodity-order",
    ] {
        let journal = probe(name);
        // The `plugin` lines blanked, the line numbers kept.
        let without: String = journal
            .lines()
            .map(|l| if l.starts_with("plugin") { "" } else { l })
            .collect::<Vec<_>>()
            .join("\n");
        let rows = |text: &str| {
            let loaded = load(&[file("p.beancount", text)]);
            (
                serde_json::to_value(loaded.transactions()).unwrap(),
                serde_json::to_value(loaded.prices()).unwrap(),
            )
        };
        assert_eq!(rows(&journal), rows(&without), "{name}");
    }
}

fn set(names: &[&str]) -> Vec<ledgermill::SourceFile> {
    names
        .iter()
        .map(|n| {
            let path = format!(
                "{}/../../spec/beancount/probes/several-files/{n}.beancount",
                env!("CARGO_MANIFEST_DIR")
            );
            file(
                &format!("{n}.beancount"),
                &std::fs::read_to_string(path).unwrap(),
            )
        })
        .collect()
}

#[test]
fn the_root_plugin_line_checks_every_file_and_a_declaration_in_any_file_declares() {
    assert_eq!(
        reports_of(&set(&[
            "check-commodity-a",
            "check-commodity-b",
            "check-commodity-c"
        ])),
        json!([
            "<check_commodity>:0: Missing Commodity directive for 'CAD' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'JPY' in 'Assets:A'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Z'",
        ])
    );
    // `a` alone: `DECL` is not declared without `b`.
    assert_eq!(
        reports_of(&set(&["check-commodity-a"])),
        json!([
            "<check_commodity>:0: Missing Commodity directive for 'DECL' in 'Assets:Y'",
            "<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:Z'",
            "<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Z'",
        ])
    );
}

#[test]
fn a_plugin_line_only_in_an_included_file_runs_nothing() {
    assert_eq!(
        reports_of(&set(&[
            "check-commodity-b",
            "check-commodity-c",
            "check-commodity-a"
        ])),
        json!([])
    );
}

#[test]
fn a_configuration_string_of_any_kind_is_refused_by_name() {
    for text in [
        "\"\"",
        "\"{}\"",
        "\"{'Assets:A': 'USD'}\"",
        "\"[]\"",
        "\"abc\"",
    ] {
        let journal = format!("plugin \"beancount.plugins.check_commodity\" {text}\n");
        let found = findings("p.beancount", &journal);
        assert_eq!(found.as_array().unwrap().len(), 1, "{text}");
        assert_eq!(found[0]["code"], json!("unsupported-syntax"), "{text}");
        assert_eq!(found[0]["details"]["construct"], json!("plugin"), "{text}");
        assert_eq!(
            found[0]["details"]["name"],
            json!("beancount.plugins.check_commodity"),
            "{text}"
        );
    }
    let dir = format!(
        "{}/../../spec/beancount/probes/refused",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut seen = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if !name.starts_with("check-commodity-config-") {
            continue;
        }
        seen += 1;
        let journal = std::fs::read_to_string(&path).unwrap();
        let found = findings("p.beancount", &journal);
        let refusals = found
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["code"] == json!("unsupported-syntax"))
            .count();
        assert_eq!(refusals, 1, "{name}");
    }
    assert_eq!(seen, 10);
}

#[test]
fn many_plugin_lines_are_refused_before_they_multiply_the_errors() {
    let journal = format!(
        "{}2026-01-01 open Assets:A EUR\n",
        "plugin \"beancount.plugins.check_commodity\"\n".repeat(300)
    );
    let found = findings("p.beancount", &journal);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        found[0]["details"]["construct"],
        json!("check-commodity-limit")
    );
}
