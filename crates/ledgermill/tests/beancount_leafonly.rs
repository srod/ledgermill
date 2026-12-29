//! Public behavior of `plugin "beancount.plugins.leafonly"` (spec/beancount/leafonly.md).
#![allow(clippy::unwrap_used)]

mod support;

use ledgermill::{Ledger, format, load};
use serde_json::{Value, json};
use std::fmt::Write as _;
use support::{file, probe};

const PLUGIN: &str = "plugin \"beancount.plugins.leafonly\"\n";

#[test]
fn reports_each_used_parent_in_component_order_without_dropping_postings() {
    let name = "leafonly.beancount";
    let journal = probe("leafonly");
    let loaded = load(&[file(name, &journal)]);
    let expected: Vec<Value> = [
        ("Assets:Alpha", 4),
        ("Assets:Deep", 8),
        ("Assets:Z", 48),
        ("Assets:Z:Below", 46),
        ("Assets:Z-Other", 44),
        ("Assets:Zulu", 3),
    ]
    .into_iter()
    .map(|(account, line)| {
        json!({
            "code": "non-leaf-account",
            "severity": "error",
            "file": name,
            "line": line,
            "details": {"account": account},
            "message": format!("The non-leaf account {account} is used directly.")
        })
    })
    .collect();
    assert_eq!(
        serde_json::to_value(loaded.check()).unwrap(),
        json!(expected)
    );

    let disabled = load(&[file(name, &journal.replacen(PLUGIN, "\n", 1))]);
    assert!(disabled.check().is_empty());
    assert_eq!(loaded.transactions(), disabled.transactions());
    assert_eq!(loaded.postings(), disabled.postings());
    assert_eq!(loaded.transactions().len(), 7);
    assert_eq!(loaded.postings().len(), 18);
}

fn offenses(ledger: &Ledger) -> Vec<(&str, u32, &str)> {
    ledger
        .check()
        .iter()
        .filter(|f| f.code == "non-leaf-account")
        .map(|f| {
            (
                f.file.as_str(),
                f.line,
                f.details["account"].as_str().unwrap(),
            )
        })
        .collect()
}

#[test]
fn directive_use_excludes_balances_and_only_reads_typed_custom_arguments() {
    let name = "leafonly-directives.beancount";
    let journal = probe("leafonly-directives").replace(
        "custom \"account-argument\" Assets:Custom",
        "custom \"account-argument\" \"Assets:CustomMetadata\" Assets:Custom",
    );
    let loaded = load(&[file(name, &journal)]);
    assert_eq!(
        offenses(&loaded),
        [
            (name, 13, "Assets:Close"),
            (name, 15, "Assets:Custom"),
            (name, 11, "Assets:Document"),
            (name, 5, "Assets:Note"),
            (name, 7, "Assets:PadTarget"),
            (name, 20, "Assets:UnusedPad"),
            (name, 9, "Equity:PadSource"),
        ]
    );
    let disabled = load(&[file(name, &journal.replacen(PLUGIN, "\n", 1))]);
    assert_eq!(loaded.transactions(), disabled.transactions());
    assert_eq!(loaded.postings(), disabled.postings());
    assert_eq!(loaded.postings().len(), 2);
    assert_eq!(loaded.postings()[0].account, "Assets:PadTarget");
    assert_eq!(loaded.postings()[1].account, "Equity:PadSource");
    assert_eq!(loaded.check().last().unwrap().code, "unused-pad");
}

#[test]
fn only_runs_after_auto_accounts_see_its_opens_ranked_by_full_name() {
    let name = "leafonly-auto-accounts.beancount";
    let loaded = load(&[file(name, &probe("leafonly-auto-accounts"))]);
    assert_eq!(
        offenses(&loaded),
        [
            (name, 5, "Assets:Declared"),
            ("<leafonly>", 0, "Assets:Generated"),
            (name, 5, "Assets:Declared"),
            ("<auto_accounts>", 2, "Assets:Generated"),
        ]
    );
    assert_eq!(loaded.check().len(), 4);

    let loaded = load(&[file("rank.beancount", &probe("leafonly-generated-lines"))]);
    assert_eq!(
        offenses(&loaded),
        [
            ("<auto_accounts>", 0, "Assets:A"),
            ("<auto_accounts>", 4, "Assets:Z"),
            ("<auto_accounts>", 7, "Assets:Z:Below"),
            ("<auto_accounts>", 5, "Assets:Z-Other"),
        ]
    );
    assert_eq!(loaded.check().len(), 4);
}

#[test]
fn too_many_findings_refuse_the_ledger_before_expansion() {
    let mut journal = PLUGIN.repeat(256);
    journal.push_str("2026-01-01 open Assets:Cash\n2026-01-01 open Equity:Offset\n\n2026-01-02 * \"Keep unless refused\"\n  Assets:Cash 1 USD\n  Equity:Offset -1 USD\n");
    // 3,907 supported findings per run would exceed one million after 256 runs.
    for i in 0..3_907 {
        writeln!(journal, "2026-01-01 open Assets:A{i}\n2026-01-01 open Assets:A{i}:Child\n2026-01-02 note Assets:A{i} \"used\"").unwrap();
    }
    let loaded = load(&[file("many.beancount", &journal)]);
    assert_eq!(loaded.check().len(), 1);
    let refusal = &loaded.check()[0];
    assert_eq!(refusal.code, "unsupported-syntax");
    assert_eq!(refusal.file, "many.beancount");
    assert_eq!(refusal.line, 0);
    assert_eq!(refusal.details, json!({"construct": "leafonly-limit"}));
    assert!(loaded.transactions().is_empty());
    assert!(loaded.postings().is_empty());
}

#[test]
fn runs_between_booking_and_validation_in_plugin_line_order() {
    let name = "leafonly-order.beancount";
    let loaded = load(&[file(name, &probe("leafonly-order"))]);
    let order: Vec<_> = loaded
        .check()
        .iter()
        .map(|f| (f.line, f.code.as_str()))
        .collect();
    assert_eq!(
        order,
        [
            (30, "booking-error"),
            (17, "ignored-syntax"),
            (22, "non-leaf-account"),
            (32, "duplicate-entry"),
            (15, "duplicate-entry"),
            (22, "non-leaf-account"),
            (18, "assertion-failed"),
            (32, "duplicate-open"),
            (5, "duplicate-open"),
            (20, "duplicate-open"),
            (10, "unbalanced-transaction"),
        ]
    );
    assert_eq!(offenses(&loaded), [(name, 22, "Assets:Before"); 2]);
    assert_eq!(loaded.transactions().len(), 1);
    assert_eq!(loaded.transactions()[0].source.line, 10);
    assert_eq!(loaded.postings().len(), 2);
}

#[test]
fn accounts_without_an_open_still_count_on_either_side_of_the_check() {
    let name = "leafonly-implicit.beancount";
    let journal = probe("leafonly-implicit");
    let loaded = load(&[file(name, &journal)]);
    assert_eq!(
        offenses(&loaded),
        [
            ("<leafonly>", 0, "Assets:AbsentParent"),
            (name, 8, "Assets:ChildBalance"),
            (name, 7, "Assets:ChildNote"),
            (name, 6, "Assets:UndeclaredChild"),
        ]
    );
    let disabled = load(&[file(name, &journal.replacen(PLUGIN, "\n", 1))]);
    assert!(!disabled.check().is_empty());
    assert_eq!(&loaded.check()[4..], disabled.check());
}

#[test]
fn only_the_root_enables_the_plugin_but_both_files_supply_accounts() {
    let included_name = "leafonly-included.beancount";
    let included = file(included_name, &probe("several-files/leafonly-included"));
    let root_name = "leafonly-root.beancount";
    let enabled_root = file(root_name, &probe("several-files/leafonly-root"));
    // Keep source lines fixed when comparing outputs with the root plugin switched off.
    let disabled_root = file(
        root_name,
        &format!("\n{}", probe("several-files/leafonly-root-off")),
    );
    // The include still determines the root when the files are supplied in reverse order.
    let enabled = load(&[included.clone(), enabled_root]);
    let disabled = load(&[included, disabled_root]);
    assert_eq!(
        offenses(&enabled),
        [
            (included_name, 3, "Assets:Other"),
            (root_name, 4, "Assets:Root")
        ]
    );
    assert_eq!(enabled.check().len(), 2);
    assert!(disabled.check().is_empty());
    assert_eq!(enabled.transactions().len(), 2);
    assert_eq!(enabled.postings().len(), 4);
    assert_eq!(enabled.transactions(), disabled.transactions());
    assert_eq!(enabled.postings(), disabled.postings());
}

#[test]
fn the_plugin_line_keeps_posting_alignment_available() {
    let name = "fmt.beancount";
    let journal = probe("leafonly");
    let without_plugin = journal.strip_prefix(PLUGIN).unwrap();
    let formatted = format(&file(name, &journal));
    assert_ne!(formatted, journal);
    assert_eq!(
        formatted,
        format!("{PLUGIN}{}", format(&file(name, without_plugin)))
    );
    assert_eq!(format(&file(name, &formatted)), formatted);
}

#[test]
fn a_configuration_string_refuses_leafonly_even_when_empty() {
    let journal = include_str!("../../../spec/beancount/probes/refused/leafonly-config.beancount");
    let loaded = load(&[file("config.beancount", journal)]);
    assert_eq!(loaded.check().len(), 2);
    for (finding, line) in loaded.check().iter().zip([1, 2]) {
        assert_eq!(finding.file, "config.beancount");
        assert_eq!(finding.line, line);
        assert_eq!(finding.code, "unsupported-syntax");
        assert_eq!(
            finding.details,
            json!({"construct": "plugin", "name": "beancount.plugins.leafonly"})
        );
    }
    assert!(loaded.transactions().is_empty());
    assert!(loaded.postings().is_empty());
}

#[test]
fn the_257th_plugin_line_refuses_the_ledger() {
    let loaded = load(&[file("limit.beancount", &PLUGIN.repeat(256))]);
    assert!(loaded.check().is_empty());

    let loaded = load(&[file("limit.beancount", &PLUGIN.repeat(258))]);
    assert_eq!(loaded.check().len(), 1);
    let refusal = &loaded.check()[0];
    assert_eq!(refusal.file, "limit.beancount");
    assert_eq!(refusal.line, 257);
    assert_eq!(refusal.code, "unsupported-syntax");
    assert_eq!(refusal.details, json!({"construct": "leafonly-limit"}));
}

#[test]
fn chooses_the_first_open_by_date_then_line_then_include_order() {
    let root = concat!(
        "plugin \"beancount.plugins.leafonly\"\n",
        "include \"z-first.beancount\"\ninclude \"a-second.beancount\"\n\n",
        "2026-01-01 open Assets:Tie:Child\n2026-01-01 open Assets:Line:Child\n2026-01-01 open Assets:Date:Child\n",
        "2026-01-03 note Assets:Tie \"used\"\n2026-01-03 note Assets:Line \"used\"\n2026-01-03 note Assets:Date \"used\"\n",
    );
    let z =
        "2026-01-01 open Assets:Tie\n2026-01-02 open Assets:Date\n\n2026-01-01 open Assets:Line\n";
    let a =
        "2026-01-01 open Assets:Tie\n2026-01-01 open Assets:Line\n\n2026-01-01 open Assets:Date\n";
    let loaded = load(&[
        file("a-second.beancount", a),
        file("z-first.beancount", z),
        file("root.beancount", root),
    ]);
    assert_eq!(
        offenses(&loaded),
        [
            ("a-second.beancount", 4, "Assets:Date"),
            ("a-second.beancount", 2, "Assets:Line"),
            ("z-first.beancount", 1, "Assets:Tie"),
        ]
    );
}
