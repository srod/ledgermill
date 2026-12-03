//! `plugin "beancount.plugins.unique_prices"`: a day on which one commodity has two different rates in
//! one quote currency is reported once per group (spec/beancount/unique-prices.md). Every journal is
//! a probe of the spec, and each expected line is the reference's own, as recorded in the note.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Finding, Severity, SourceFile, load};
use serde_json::json;
use support::*;

/// A finding as the reference's loader lists it: where it points, the message, and each entry of the
/// group as `date commodity rate quote @line`.
fn said(f: &Finding) -> String {
    assert_eq!(f.severity, Severity::Error);
    let d = &f.details;
    assert_eq!(
        f.message,
        format!(
            "The price entries of {} in {} on {} disagree.",
            d["commodity"].as_str().unwrap(),
            d["currency"].as_str().unwrap(),
            d["date"].as_str().unwrap()
        )
    );
    let entries: Vec<String> = d["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {} {} {} @{}",
                d["date"].as_str().unwrap(),
                d["commodity"].as_str().unwrap(),
                e["rate"].as_str().unwrap(),
                d["currency"].as_str().unwrap(),
                e["line"]
            )
        })
        .collect();
    // The line the reference prints, whose message is not ledgermill's.
    format!(
        "{}:{}: Disagreeing price entries [{}]",
        f.file,
        f.line,
        entries.join("; ")
    )
}

fn disagreements(files: &[SourceFile]) -> Vec<String> {
    load(files)
        .check()
        .iter()
        .filter(|f| f.code == "disagreeing-prices")
        .map(said)
        .collect()
}

fn disagreements_of_probe(name: &str) -> Vec<String> {
    disagreements(&[file(&format!("{name}.beancount"), &probe(name))])
}

/// The lines the errors point at, in the order reported.
fn lines_of_probe(name: &str) -> Vec<u32> {
    load(&[file(&format!("{name}.beancount"), &probe(name))])
        .check()
        .iter()
        .filter(|f| f.code == "disagreeing-prices")
        .map(|f| f.line)
        .collect()
}

#[test]
fn two_rates_on_one_day_are_one_error_on_the_first_entry_and_equal_rates_are_not_reported() {
    // The same rate twice (ETH) and one rate a day (LTC) make no error.
    assert_eq!(
        disagreements_of_probe("unique-prices"),
        [
            "unique-prices.beancount:5: Disagreeing price entries [2026-01-02 BTC 100 EUR @5; 2026-01-02 BTC 101 EUR @6]"
        ]
    );
}

#[test]
fn rates_are_compared_by_value_not_by_the_places_written() {
    // The pairs of 28 and 32 places (lines 25 to 29) are numbers of more than 22 characters, which
    // ledgermill refuses whole (number-expressions.md): the journal is refused as it stands, and with
    // the 32-place pair left out and the 28-place one cut to 19 places the rest is compared.
    let whole = probe("unique-prices-places");
    let refused = findings("p.beancount", &whole);
    assert_eq!(refused.as_array().unwrap().len(), 2);
    assert_eq!(
        refused[0]["details"]["construct"],
        json!("number-too-large")
    );
    let journal: String = whole
        .lines()
        .enumerate()
        .map(|(at, l)| match at + 1 {
            26 => "2026-01-09 price JJJ 0.1000000000000000001 EUR",
            28 | 29 => "",
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        disagreements(&[file("unique-prices-places.beancount", &journal)]),
        [
            "unique-prices-places.beancount:25: Disagreeing price entries [2026-01-09 JJJ 0.1 EUR @25; 2026-01-09 JJJ 0.1000000000000000001 EUR @26]",
            "unique-prices-places.beancount:31: Disagreeing price entries [2026-01-11 LLL -1 EUR @31; 2026-01-11 LLL 1 EUR @32]",
        ]
    );
}

#[test]
fn a_group_is_judged_as_a_whole_and_the_error_holds_every_entry_of_it() {
    // `DDD 1 1 1` is no error; `BBB`, `CCC` and `GGG` point at a later entry than the first.
    assert_eq!(
        disagreements_of_probe("unique-prices-three"),
        [
            "unique-prices-three.beancount:4: Disagreeing price entries [2026-01-02 AAA 1 EUR @4; 2026-01-02 AAA 2 EUR @5; 2026-01-02 AAA 3 EUR @6]",
            "unique-prices-three.beancount:9: Disagreeing price entries [2026-01-03 BBB 1 EUR @8; 2026-01-03 BBB 1 EUR @9; 2026-01-03 BBB 2 EUR @10]",
            "unique-prices-three.beancount:14: Disagreeing price entries [2026-01-04 CCC 1 EUR @12; 2026-01-04 CCC 2 EUR @13; 2026-01-04 CCC 1 EUR @14]",
            "unique-prices-three.beancount:20: Disagreeing price entries [2026-01-06 EEE 1 EUR @20; 2026-01-06 EEE 2 EUR @21; 2026-01-06 EEE 3 EUR @22; 2026-01-06 EEE 4 EUR @23]",
            "unique-prices-three.beancount:25: Disagreeing price entries [2026-01-07 FFF 1 EUR @25; 2026-01-07 FFF 2 EUR @26; 2026-01-07 FFF 2 EUR @27; 2026-01-07 FFF 2 EUR @28]",
            "unique-prices-three.beancount:31: Disagreeing price entries [2026-01-08 GGG 1 EUR @30; 2026-01-08 GGG 1 EUR @31; 2026-01-08 GGG 2 EUR @32; 2026-01-08 GGG 2 EUR @33]",
        ]
    );
}

#[test]
fn the_error_points_at_the_last_entry_that_has_the_rate_of_the_first_entry() {
    // 1 2 1 2 (7), 1 1 1 2 (13), 1 2 2 1 (20), 2 1 1 3 (23), 1.0 1.00 2 (30), 1 2 2 2 1 1 (39), 1 2 3 3 (42).
    assert_eq!(
        lines_of_probe("unique-prices-blamed"),
        [7, 13, 20, 23, 30, 39, 42]
    );
}

#[test]
fn the_errors_come_in_the_order_of_each_groups_first_entry_not_of_the_lines_they_point_at() {
    assert_eq!(
        disagreements_of_probe("unique-prices-blamed-order"),
        [
            "unique-prices-blamed-order.beancount:9: Disagreeing price entries [2026-01-02 XXX 1 EUR @6; 2026-01-02 XXX 1 EUR @9; 2026-01-02 XXX 2 EUR @10]",
            "unique-prices-blamed-order.beancount:7: Disagreeing price entries [2026-01-02 YYY 1 EUR @7; 2026-01-02 YYY 2 EUR @8]",
            "unique-prices-blamed-order.beancount:12: Disagreeing price entries [2026-01-03 YYY 1 EUR @12; 2026-01-03 YYY 2 EUR @16]",
            "unique-prices-blamed-order.beancount:14: Disagreeing price entries [2026-01-03 XXX 1 EUR @13; 2026-01-03 XXX 1 EUR @14; 2026-01-03 XXX 2 EUR @15]",
        ]
    );
    assert_eq!(
        disagreements_of_probe("unique-prices-groups"),
        [
            "unique-prices-groups.beancount:24: Disagreeing price entries [2026-01-02 NNN 1 EUR @24; 2026-01-02 NNN 2 EUR @27]",
            "unique-prices-groups.beancount:18: Disagreeing price entries [2026-01-03 MMM 1 USD @18; 2026-01-03 MMM 2 USD @20]",
            "unique-prices-groups.beancount:19: Disagreeing price entries [2026-01-03 MMM 1 EUR @19; 2026-01-03 MMM 2 EUR @21]",
            "unique-prices-groups.beancount:12: Disagreeing price entries [2026-01-04 ZZZ 1 EUR @12; 2026-01-04 ZZZ 2 EUR @14]",
            "unique-prices-groups.beancount:13: Disagreeing price entries [2026-01-04 AAA 1 EUR @13; 2026-01-04 AAA 2 EUR @15]",
            "unique-prices-groups.beancount:6: Disagreeing price entries [2026-01-05 ZZZ 1 EUR @6; 2026-01-05 ZZZ 2 EUR @7]",
            "unique-prices-groups.beancount:8: Disagreeing price entries [2026-01-05 AAA 1 EUR @8; 2026-01-05 AAA 2 EUR @9]",
            "unique-prices-groups.beancount:30: Disagreeing price entries [2026-01-06 ZZZ 1 EUR @30; 2026-01-06 ZZZ 2 EUR @33]",
            "unique-prices-groups.beancount:31: Disagreeing price entries [2026-01-06 AAA 1 EUR @31; 2026-01-06 AAA 2 EUR @32]",
        ]
    );
}

#[test]
fn the_entries_an_error_holds_come_in_the_order_written_not_by_rate() {
    assert_eq!(
        disagreements_of_probe("unique-prices-order-written"),
        [
            "unique-prices-order-written.beancount:5: Disagreeing price entries [2026-01-02 AAA 1 EUR @5; 2026-01-02 AAA 2 EUR @6]",
            "unique-prices-order-written.beancount:8: Disagreeing price entries [2026-01-02 BBB 3 EUR @8; 2026-01-02 BBB 1 EUR @9; 2026-01-02 BBB 2 EUR @10]",
            "unique-prices-order-written.beancount:12: Disagreeing price entries [2026-01-02 CCC 9 EUR @12; 2026-01-02 CCC 8 EUR @13]",
        ]
    );
}

#[test]
fn both_directions_other_currencies_other_commodities_and_other_days_are_other_groups() {
    assert_eq!(
        disagreements_of_probe("unique-prices-pairs"),
        Vec::<String>::new()
    );
}

#[test]
fn metadata_under_a_directive_changes_nothing() {
    assert_eq!(
        disagreements_of_probe("unique-prices-metadata"),
        [
            "unique-prices-metadata.beancount:4: Disagreeing price entries [2026-01-02 AAA 1 EUR @4; 2026-01-02 AAA 2 EUR @6]"
        ]
    );
}

#[test]
fn implicit_prices_entries_count_only_when_that_plugin_runs_first() {
    assert_eq!(
        disagreements_of_probe("unique-prices-implicit-reversed"),
        [
            "unique-prices-implicit-reversed.beancount:9: Disagreeing price entries [2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 101 EUR @13]",
            "unique-prices-implicit-reversed.beancount:23: Disagreeing price entries [2026-01-04 ETH 10 EUR @23; 2026-01-04 ETH 11 EUR @23]",
            "unique-prices-implicit-reversed.beancount:29: Disagreeing price entries [2026-01-05 LTC 5 EUR @29; 2026-01-05 LTC 6 EUR @33]",
            "unique-prices-implicit-reversed.beancount:42: Disagreeing price entries [2026-01-06 XRP 7 EUR @42; 2026-01-06 XRP 8 EUR @46]",
        ]
    );
    // The lines swapped, and with no `implicit_prices` line at all: the plugin does not see them.
    assert_eq!(
        disagreements_of_probe("unique-prices-implicit"),
        Vec::<String>::new()
    );
    assert_eq!(
        disagreements_of_probe("unique-prices-implicit-off"),
        Vec::<String>::new()
    );
}

#[test]
fn a_run_of_implicit_prices_on_each_side_and_two_runs_before_are_seen_as_they_stand() {
    // Only the first run is before the line; the table lists the second run's entry too.
    assert_eq!(
        disagreements_of_probe("unique-prices-implicit-sandwich"),
        [
            "unique-prices-implicit-sandwich.beancount:10: Disagreeing price entries [2026-01-02 BTC 100 EUR @10; 2026-01-02 BTC 101 EUR @14]"
        ]
    );
    // Both runs are before it: the equal entry is there twice.
    assert_eq!(
        disagreements_of_probe("unique-prices-implicit-twice"),
        [
            "unique-prices-implicit-twice.beancount:9: Disagreeing price entries [2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 101 EUR @13]"
        ]
    );
    let loaded = load(&[file(
        "s.beancount",
        &probe("unique-prices-implicit-sandwich"),
    )]);
    let rates: Vec<String> = loaded
        .prices()
        .iter()
        .map(|p| format!("{} {}", p.rate.quantity, p.line))
        .collect();
    assert_eq!(rates, ["100 10", "100 10", "101 14"]);
}

#[test]
fn each_plugin_line_runs_it_once_more() {
    let once = [
        "unique-prices-twice.beancount:5: Disagreeing price entries [2026-01-02 BTC 100 EUR @5; 2026-01-02 BTC 101 EUR @6]",
        "unique-prices-twice.beancount:8: Disagreeing price entries [2026-01-03 ETH 50 EUR @8; 2026-01-03 ETH 51 EUR @9]",
    ];
    assert_eq!(
        disagreements_of_probe("unique-prices-twice"),
        [once, once, once].concat()
    );
}

#[test]
fn a_parse_error_stops_the_checks_so_no_finding_follows_it() {
    let loaded = load(&[file("p.beancount", &probe("unique-prices-parse"))]);
    let codes: Vec<&str> = loaded.check().iter().map(|f| f.code.as_str()).collect();
    // The reference runs the plugin on what its parser kept; ledgermill reports the parser's errors only.
    assert_eq!(codes.first(), Some(&"parse-error"));
    assert!(!codes.contains(&"disagreeing-prices"));
}

#[test]
fn the_plugin_stands_in_the_order_of_the_plugin_lines_among_the_others() {
    let order = |name: &str| -> Vec<(String, u32)> {
        load(&[file("p.beancount", &probe(name))])
            .check()
            .iter()
            .map(|f| (f.code.clone(), f.line))
            .collect()
    };
    let at = |code: &str, line: u32| (code.to_string(), line);
    assert_eq!(
        order("unique-prices-plugins-first"),
        [
            at("disagreeing-prices", 30),
            at("proceeds-mismatch", 17),
            at("duplicate-entry", 26)
        ]
    );
    assert_eq!(
        order("unique-prices-plugins-middle"),
        [
            at("duplicate-entry", 26),
            at("disagreeing-prices", 30),
            at("proceeds-mismatch", 17)
        ]
    );
    assert_eq!(
        order("unique-prices-plugins-last"),
        [
            at("proceeds-mismatch", 17),
            at("duplicate-entry", 26),
            at("disagreeing-prices", 30)
        ]
    );
}

#[test]
fn it_stands_after_the_booking_error_and_the_document_and_before_the_later_steps() {
    let found = load(&[file("p.beancount", &probe("unique-prices-order"))])
        .check()
        .to_vec();
    let at = |code: &str| found.iter().position(|f| f.code == code).unwrap();
    let disagreeing = at("disagreeing-prices");
    assert_eq!(found[disagreeing].line, 11);
    assert!(at("booking-error") < disagreeing);
    assert!(at("ignored-syntax") < disagreeing);
    // `check_commodity` is the next plugin line, then `noduplicates` and `sellgains`.
    assert!(disagreeing < at("missing-commodity"));
    assert!(disagreeing < at("duplicate-entry"));
    assert!(disagreeing < at("proceeds-mismatch"));
    assert!(disagreeing < at("unused-pad"));
    assert!(disagreeing < at("assertion-failed"));
}

#[test]
fn nothing_is_dropped_and_every_probe_lists_what_it_lists_without_the_line() {
    for name in [
        "unique-prices",
        "unique-prices-three",
        "unique-prices-groups",
        "unique-prices-implicit-reversed",
        "unique-prices-implicit-twice",
        "unique-prices-value",
    ] {
        let journal = probe(name);
        // The `unique_prices` lines blanked, the line numbers kept.
        let without: String = journal
            .lines()
            .map(|l| {
                if l.starts_with("plugin \"beancount.plugins.unique_prices\"") {
                    ""
                } else {
                    l
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let rows = |text: &str| {
            let loaded = load(&[file("p.beancount", text)]);
            (
                serde_json::to_value(loaded.transactions()).unwrap(),
                serde_json::to_value(loaded.postings()).unwrap(),
                serde_json::to_value(loaded.prices()).unwrap(),
            )
        };
        assert_eq!(rows(&journal), rows(&without), "{name}");
    }
    // Both entries of a disagreement and a duplicate stay in the table.
    let loaded = load(&[file("p.beancount", &probe("unique-prices"))]);
    let table: Vec<String> = loaded
        .prices()
        .iter()
        .map(|p| format!("{} {} {}", p.date, p.commodity, p.rate.quantity))
        .collect();
    assert_eq!(
        table,
        [
            "2026-01-02 BTC 100",
            "2026-01-02 BTC 101",
            "2026-01-03 ETH 50",
            "2026-01-03 ETH 50",
            "2026-01-04 LTC 10",
            "2026-01-05 LTC 11",
        ]
    );
}

#[test]
fn valuation_takes_the_later_entry_of_two_rates_as_without_the_plugin() {
    let journal = probe("unique-prices-value");
    // 2 BTC at 101 and 3 ETH at 6, the later entry of each pair.
    assert_eq!(
        valued(&[("p.beancount", &journal)], "2026-01-02", "EUR"),
        ["2026-01-02  Assets:A: EUR 202 | Assets:A: EUR 18 | Equity:O: EUR -5"]
    );
}

fn set(names: &[&str]) -> Vec<SourceFile> {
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
fn the_root_plugin_line_checks_every_file_and_the_error_can_point_into_an_included_file() {
    let found = disagreements(&set(&[
        "unique-prices-a",
        "unique-prices-b",
        "unique-prices-c",
    ]));
    assert_eq!(
        found,
        [
            "unique-prices-b.beancount:2: Disagreeing price entries [2026-01-02 BTC 101 EUR @2; 2026-01-02 BTC 100 EUR @7]",
            "unique-prices-b.beancount:4: Disagreeing price entries [2026-01-02 ETH 5 EUR @4; 2026-01-02 ETH 6 EUR @4]",
        ]
    );
    // The files of the entries a group holds.
    let loaded = load(&set(&[
        "unique-prices-a",
        "unique-prices-b",
        "unique-prices-c",
    ]));
    let btc = loaded
        .check()
        .iter()
        .find(|f| f.code == "disagreeing-prices")
        .unwrap()
        .details["entries"]
        .clone();
    assert_eq!(
        btc,
        json!([
            { "file": "unique-prices-b.beancount", "line": 2, "rate": "101" },
            { "file": "unique-prices-a.beancount", "line": 7, "rate": "100" },
        ])
    );
}

#[test]
fn a_line_shared_by_two_files_goes_in_file_order_and_a_plugin_line_of_an_included_file_runs_nothing()
 {
    assert_eq!(
        disagreements(&set(&["unique-prices-a", "unique-prices-d"])),
        [
            "unique-prices-a.beancount:7: Disagreeing price entries [2026-01-02 BTC 100 EUR @7; 2026-01-02 BTC 102 EUR @7]"
        ]
    );
    assert_eq!(
        disagreements(&set(&["unique-prices-b", "unique-prices-a"])),
        Vec::<String>::new()
    );
    assert_eq!(
        disagreements(&set(&["unique-prices-d", "unique-prices-a"])),
        Vec::<String>::new()
    );
}

#[test]
fn a_configuration_string_of_any_kind_is_refused_by_name() {
    for text in [
        "\"\"",
        "\"{}\"",
        "\"{'a': 1}\"",
        "\"[]\"",
        "\"abc\"",
        "\"5\"",
    ] {
        let journal = format!("plugin \"beancount.plugins.unique_prices\" {text}\n");
        let found = findings("p.beancount", &journal);
        assert_eq!(found.as_array().unwrap().len(), 1, "{text}");
        assert_eq!(found[0]["code"], json!("unsupported-syntax"), "{text}");
        assert_eq!(found[0]["details"]["construct"], json!("plugin"), "{text}");
        assert_eq!(
            found[0]["details"]["name"],
            json!("beancount.plugins.unique_prices"),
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
        if !name.starts_with("unique-prices-config-") {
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
    assert_eq!(seen, 6);
}

#[test]
fn many_plugin_lines_are_refused_before_they_multiply_the_errors() {
    let journal = format!(
        "{}2026-01-01 price BTC 1 EUR\n2026-01-01 price BTC 2 EUR\n",
        "plugin \"beancount.plugins.unique_prices\"\n".repeat(300)
    );
    let found = findings("p.beancount", &journal);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        found[0]["details"]["construct"],
        json!("unique-prices-limit")
    );
}

/// `count` commodities with two rates each on 2026-01-02, written as directives.
fn two_rates(count: usize) -> String {
    (0..count)
        .map(|i| format!("2026-01-02 price C{i} 2 EUR\n2026-01-02 price C{i} 3 EUR\n"))
        .collect()
}

#[test]
fn the_budget_of_findings_is_the_total_over_all_the_lines_not_a_share_of_each() {
    // 255 lines before `implicit_prices` see nothing wrong; the one after sees 4,000 groups, which
    // is more than a 256th of 1,000,000 but far below the total.
    let transactions: String = (0..4000)
        .map(|i| {
            format!(
                "2026-01-02 price C{i} 2 EUR\n2026-01-02 * \"t\"\n  Assets:A  1 C{i} @ 1 EUR\n  Assets:B  -1 EUR\n"
            )
        })
        .collect();
    let journal = format!(
        "{}plugin \"beancount.plugins.implicit_prices\"\nplugin \"beancount.plugins.unique_prices\"\n\n2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n{transactions}",
        "plugin \"beancount.plugins.unique_prices\"\n".repeat(255)
    );
    let found = findings("p.beancount", &journal);
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 4000);
    assert!(
        found
            .iter()
            .all(|f| f["code"] == json!("disagreeing-prices")),
        "only the line after implicit_prices reports"
    );
}

fn refused_for_the_limit(journal: &str) -> bool {
    let found = findings("p.beancount", journal);
    let found = found.as_array().unwrap();
    found.len() == 1 && found[0]["details"]["construct"] == json!("unique-prices-limit")
}

#[test]
fn the_errors_of_all_the_lines_may_hold_a_million_entries_between_them() {
    // Each group of two entries is copied into the error of every line: 256 lines of 1,954 groups
    // hold 1,000,448 entries, over the million, though only 500,224 errors (a count of errors would
    // let them through); 100 groups are far under it.
    let lines = "plugin \"beancount.plugins.unique_prices\"\n".repeat(256);
    assert!(refused_for_the_limit(&format!(
        "{lines}{}",
        two_rates(1954)
    )));
    let found = findings("p.beancount", &format!("{lines}{}", two_rates(100)));
    assert_eq!(found.as_array().unwrap().len(), 256 * 100);
}
