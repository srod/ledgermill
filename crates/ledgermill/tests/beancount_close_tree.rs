//! Public behavior of `plugin "beancount.plugins.close_tree"` (spec/beancount/close-tree.md).
#![allow(clippy::unwrap_used)]

mod support;

use ledgermill::{Ledger, load};
use serde_json::{Value, json};
use support::{file, probe};

const PLUGIN: &str = "plugin \"beancount.plugins.close_tree\"\n";

fn findings(ledger: &Ledger) -> Vec<Value> {
    ledger
        .check()
        .iter()
        .map(|f| {
            json!([
                f.file,
                f.line,
                f.code,
                f.details["account"],
                f.details["reason"]
            ])
        })
        .collect()
}

#[test]
fn an_unopened_parent_closes_only_its_open_descendants() {
    let journal = probe("close-tree-unopened");
    let name = "market.beancount";
    let enabled = load(&[file(name, &journal)]);
    assert_eq!(
        findings(&enabled),
        [
            json!([name, 7, "account-not-open", "Assets:Market:Stall", "closed"]),
            json!([
                name,
                11,
                "account-not-open",
                "Assets:Market:Shelf",
                "never-opened"
            ]),
        ]
    );

    let disabled = load(&[file(name, &journal.replacen(PLUGIN, "\n", 1))]);
    assert_eq!(enabled.transactions().len(), 2);
    assert_eq!(enabled.transactions(), disabled.transactions());
    assert_eq!(enabled.postings(), disabled.postings());
}

#[test]
fn a_generated_close_before_the_open_is_reported_but_does_not_inactivate_it() {
    let name = "market.beancount";
    let ledger = load(&[file(name, &probe("close-tree-auto-accounts"))]);
    assert_eq!(
        findings(&ledger),
        [
            json!([
                "<beancount.plugins.close_tree>",
                0,
                "close-without-open",
                "Assets:Market:Future",
                null
            ]),
            json!([
                name,
                13,
                "account-not-open",
                "Assets:Market:Stall",
                "closed"
            ]),
            json!([
                name,
                13,
                "account-not-open",
                "Assets:Market:Shelf",
                "closed"
            ]),
        ]
    );
}

#[test]
fn auto_accounts_cannot_open_an_account_from_a_removed_close() {
    let name = "market.beancount";
    for (probe_name, line) in [
        ("close-tree-auto-accounts-reversed", 13),
        ("close-tree-auto-accounts-repeat", 14),
    ] {
        let ledger = load(&[file(name, &probe(probe_name))]);
        assert_eq!(
            findings(&ledger),
            [json!([
                name,
                line,
                "account-not-open",
                "Assets:Market:Stall",
                "closed"
            ])],
            "{probe_name}"
        );
    }
}

#[test]
fn leafonly_sees_the_closes_present_at_each_run() {
    let name = "library.beancount";
    let leaf = "plugin \"beancount.plugins.leafonly\"\n";
    let journal = format!("{leaf}{}", probe("close-tree-leafonly"));
    let ledger = load(&[file(name, &journal)]);
    assert_eq!(
        findings(&ledger),
        [
            json!(["<leafonly>", 0, "non-leaf-account", "Assets:Library", null]),
            json!([name, 5, "non-leaf-account", "Assets:Library:Wing", null]),
        ]
    );
}

#[test]
fn noduplicates_sees_removed_closes_only_before_the_transformation() {
    let name = "cellar.beancount";
    let ledger = load(&[file(name, &probe("close-tree-noduplicates"))]);
    assert_eq!(
        findings(&ledger),
        [
            json!([name, 11, "duplicate-entry", null, null]),
            json!([name, 13, "duplicate-entry", null, null]),
            json!([name, 13, "duplicate-entry", null, null]),
            json!([name, 14, "assertion-failed", "Assets:Cellar:Rack", null]),
            json!([
                "<beancount.plugins.close_tree>",
                0,
                "close-without-open",
                "Assets:Cellar:Reserve",
                null
            ]),
            json!([name, 13, "duplicate-close", "Assets:Cellar", null]),
        ]
    );
}

#[test]
fn written_closes_are_still_duplicates_after_an_unopened_close() {
    let name = "annex.beancount";
    let ledger = load(&[file(name, &probe("close-tree-explicit-before-open"))]);
    assert_eq!(
        findings(&ledger),
        [
            json!([name, 2, "close-without-open", "Assets:Annex", null]),
            json!([name, 3, "duplicate-close", "Assets:Annex", null]),
            json!([name, 9, "duplicate-close", "Assets:Annex", null]),
            json!([name, 10, "account-not-open", "Assets:Annex", "closed"]),
        ]
    );
}

#[test]
fn rerunning_after_auto_accounts_uses_the_retained_and_generated_parent_closes() {
    let name = "depot.beancount";
    let journal = probe("close-tree-auto-accounts-expand-again");
    for (repeated, extra) in [(1, 0), (1_024, 1_023)] {
        let ledger = load(&[file(
            name,
            &journal.replace(PLUGIN, &PLUGIN.repeat(repeated)),
        )]);
        assert_eq!(
            findings(&ledger),
            [
                json!([
                    name,
                    7 + 2 * extra,
                    "non-leaf-account",
                    "Assets:Depot:Bay",
                    null
                ]),
                json!([
                    name,
                    8 + 2 * extra,
                    "non-leaf-account",
                    "Assets:Plaza",
                    null
                ]),
                json!([
                    name,
                    7 + 2 * extra,
                    "non-leaf-account",
                    "Assets:Depot:Bay",
                    null
                ]),
                json!([
                    name,
                    8 + 2 * extra,
                    "non-leaf-account",
                    "Assets:Plaza",
                    null
                ]),
                json!([
                    "<auto_accounts>",
                    3,
                    "non-leaf-account",
                    "Assets:Plaza:Warehouse",
                    null
                ]),
                json!([
                    name,
                    19 + 2 * extra,
                    "account-not-open",
                    "Assets:Depot:Bay:Bin",
                    "closed"
                ]),
            ]
        );
    }
}

#[test]
fn explicit_closes_win_and_only_true_descendants_close() {
    let name = "studio.beancount";
    let ledger = load(&[file(name, &probe("close-tree-explicit"))]);
    assert_eq!(
        findings(&ledger),
        [
            json!([
                name,
                16,
                "account-not-open",
                "Assets:Studio:Earlier",
                "closed"
            ]),
            json!([
                name,
                21,
                "account-not-open",
                "Assets:Studio:SameAfter",
                "closed"
            ]),
        ]
    );
    let ledger = load(&[file(name, &probe("close-tree"))]);
    assert!(ledger.check().is_empty());
    assert_eq!(ledger.postings().len(), 6);
}

#[test]
fn nested_closes_choose_the_earliest_ancestor_even_if_it_disappears() {
    let name = "museum.beancount";
    let mut journal = probe("close-tree-nested");
    journal.push_str(
        r#"
2026-04-01 open Equity:Seed
2026-04-08 * "Before the inner close takes effect"
  Assets:Museum:Room:Case:Tray  1 USD
  Equity:Seed
2026-04-09 * "After the inner close"
  Assets:Museum:Room:Case:Tray  1 USD
  Assets:Museum:Store:Crate  1 USD
  Assets:Museum:LaterWing:Desk  1 USD
  Assets:Museum-Depot  1 USD
  Equity:Seed
2026-04-12 * "After the outer close"
  Assets:Museum:LaterWing:Desk  1 USD
  Equity:Seed
"#,
    );
    let ledger = load(&[file(name, &journal)]);
    assert_eq!(
        findings(&ledger),
        [
            json!([
                "<beancount.plugins.close_tree>",
                0,
                "close-without-open",
                "Assets:Museum:Room:Late",
                null
            ]),
            json!([name, 18, "duplicate-close", "Assets:Museum", null]),
            json!([name, 17, "duplicate-close", "Assets:Museum:Room", null]),
            json!([
                name,
                30,
                "account-not-open",
                "Assets:Museum:Room:Case:Tray",
                "closed"
            ]),
            json!([
                name,
                30,
                "account-not-open",
                "Assets:Museum:Store:Crate",
                "closed"
            ]),
            json!([
                name,
                36,
                "account-not-open",
                "Assets:Museum:LaterWing:Desk",
                "closed"
            ]),
        ]
    );
}

#[test]
fn only_the_root_enables_the_plugin_and_closes_can_cross_files() {
    let included_name = "close-tree-included.beancount";
    let root_name = "close-tree-root.beancount";
    let included = file(included_name, &probe("several-files/close-tree-included"));
    let root = probe("several-files/close-tree-root");
    let enabled = load(&[included.clone(), file(root_name, &root)]);
    let disabled = load(&[included, file(root_name, &root.replacen(PLUGIN, "\n", 1))]);
    assert_eq!(
        findings(&enabled),
        [
            json!([
                included_name,
                8,
                "account-not-open",
                "Assets:Gallery:Prints",
                "closed"
            ]),
            json!([
                root_name,
                9,
                "account-not-open",
                "Assets:Archive:Ledger",
                "closed"
            ]),
        ]
    );
    assert!(disabled.check().is_empty());
    assert_eq!(enabled.transactions().len(), 2);
    assert_eq!(enabled.transactions(), disabled.transactions());
    assert_eq!(enabled.postings(), disabled.postings());
}

#[test]
fn a_configuration_string_refuses_the_plugin_even_if_empty() {
    let journal = probe("refused/close-tree-config");
    let name = "config.beancount";
    let ledger = load(&[file(name, &journal)]);
    assert_eq!(ledger.check().len(), 2);
    for (finding, line) in ledger.check().iter().zip([1, 2]) {
        assert_eq!((finding.file.as_str(), finding.line), (name, line));
        assert_eq!(finding.code, "unsupported-syntax");
        assert_eq!(
            finding.details,
            json!({"construct": "plugin", "name": "beancount.plugins.close_tree"})
        );
    }
    assert!(ledger.transactions().is_empty());
    assert!(ledger.postings().is_empty());
}
