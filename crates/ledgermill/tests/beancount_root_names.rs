//! Renamed account roots: `option "name_assets" "Actifs"` and the four like it
//! (spec/beancount/root-names.md), and `Ledger::roots()`.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{AccountRoots, load};
use serde_json::json;
use support::*;

macro_rules! probe {
    ($name:literal) => {
        include_str!(concat!(
            "../../../spec/beancount/probes/",
            $name,
            ".beancount"
        ))
    };
}

macro_rules! several {
    ($name:literal) => {
        include_str!(concat!(
            "../../../spec/beancount/probes/several-files/",
            $name,
            ".beancount"
        ))
    };
}

fn roots(strings: [&str; 5]) -> AccountRoots {
    let [assets, liabilities, equity, income, expenses] = strings.map(String::from);
    AccountRoots {
        assets,
        liabilities,
        equity,
        income,
        expenses,
    }
}

/// `[line, code]` of each finding, in order.
fn lines_and_codes(name: &str, content: &str) -> serde_json::Value {
    let found = findings(name, content);
    json!(
        found
            .as_array()
            .unwrap()
            .iter()
            .map(|f| json!([f["line"], f["code"]]))
            .collect::<Vec<_>>()
    )
}

fn root_names_of(name: &str, content: &str) -> AccountRoots {
    load(&[file(name, content)]).roots().unwrap().clone()
}

fn accounts(name: &str, content: &str) -> Vec<String> {
    load(&[file(name, content)])
        .postings()
        .iter()
        .map(|p| p.account.clone())
        .collect()
}

#[test]
fn all_five_roots_renamed_in_french_are_accepted() {
    let journal = probe!("root-names-french");
    assert_eq!(findings("f.beancount", journal), json!([]));
    assert_eq!(
        accounts("f.beancount", journal),
        [
            "Actifs:Banque",
            "Capitaux-Propres:Ouverture",
            "Actifs:Banque",
            "Revenus:Salaire",
            "Depenses:Courses",
            "Passifs:Carte"
        ]
    );
    assert_eq!(
        root_names_of("f.beancount", journal),
        roots([
            "Actifs",
            "Passifs",
            "Capitaux-Propres",
            "Revenus",
            "Depenses"
        ])
    );
}

#[test]
fn two_roots_renamed_in_english_leave_the_others_alone() {
    let journal = probe!("root-names-english");
    assert_eq!(findings("e.beancount", journal), json!([]));
    assert_eq!(
        root_names_of("e.beancount", journal),
        roots(["Holdings", "Liabilities", "Equity", "Revenue", "Expenses"])
    );
}

#[test]
fn the_old_name_of_a_renamed_root_is_refused_where_it_is_used() {
    let journal = probe!("root-names-old-name");
    // One error per entry: the parser stops at the first bad account of the transaction (line 14),
    // where the reference also reports the second (line 16).
    assert_eq!(
        lines_and_codes("o.beancount", journal),
        json!([
            [7, "invalid-account-name"],
            [9, "invalid-account-name"],
            [14, "invalid-account-name"]
        ])
    );
    assert!(
        load(&[file("o.beancount", journal)])
            .transactions()
            .is_empty()
    );
    let first = &findings("o.beancount", journal)[0];
    assert_eq!(first["details"]["account"], json!("Assets:Banque"));
    assert_eq!(
        first["message"],
        json!(
            "The first part of an account name must be Actifs, Liabilities, Equity, Revenus or Expenses."
        )
    );
}

#[test]
fn an_invalid_root_in_an_account_is_an_account_error() {
    for account in ["Act²:Banque", "ActⅫ:Banque"] {
        let journal = format!("2026-01-01 open {account}\n");
        let found = findings("bad.beancount", &journal);
        assert_eq!(found[0]["code"], json!("invalid-account-name"));
        assert_eq!(found[0]["details"]["account"], json!(account));
    }
}

#[test]
fn without_a_rename_the_message_names_the_default_roots() {
    let found = findings("d.beancount", "2026-01-01 open Asset:Typo\n");
    assert_eq!(
        found[0]["message"],
        json!(
            "The first part of an account name must be Assets, Liabilities, Equity, Income or Expenses."
        )
    );
}

#[test]
fn an_option_is_read_in_place_and_a_repeat_changes_the_name_from_its_line() {
    let repeated = probe!("root-names-repeated");
    assert_eq!(findings("r.beancount", repeated), json!([]));
    assert_eq!(
        root_names_of("r.beancount", repeated).assets,
        "Biens".to_string()
    );
    let stale = probe!("root-names-repeated-stale");
    assert_eq!(
        lines_and_codes("s.beancount", stale),
        json!([[4, "invalid-account-name"]])
    );
    // The message names the roots in force on the line of the account.
    assert!(
        findings("s.beancount", stale)[0]["message"]
            .as_str()
            .unwrap()
            .contains("Biens,")
    );
    assert_eq!(
        findings("t.beancount", probe!("root-names-repeated-same")),
        json!([])
    );
}

#[test]
fn names_used_above_the_option_stay_valid_and_the_new_name_above_it_is_not_yet() {
    let after = probe!("root-names-after-use");
    assert_eq!(findings("a.beancount", after), json!([]));
    assert_eq!(
        accounts("a.beancount", after),
        [
            "Assets:Banque",
            "Equity:Opening",
            "Actifs:Epargne",
            "Equity:Opening"
        ]
    );
    assert_eq!(
        lines_and_codes("b.beancount", probe!("root-names-before-option")),
        json!([[2, "invalid-account-name"]])
    );
}

#[test]
fn a_value_that_is_not_a_root_name_is_an_error_on_its_line() {
    let journal = probe!("root-names-invalid-values");
    assert_eq!(
        lines_and_codes("v.beancount", journal),
        json!([
            [2, "parse-error"],
            [3, "parse-error"],
            [4, "parse-error"],
            [5, "parse-error"],
            [6, "parse-error"]
        ])
    );
    assert_eq!(
        root_names_of("v.beancount", journal),
        AccountRoots::default()
    );
}

#[test]
fn a_root_with_a_non_decimal_number_mark_or_underscore_is_an_error() {
    for value in ["Act\u{b2}", "Act\u{301}", "Ⅻ", "Act_"] {
        let journal = format!("option \"name_assets\" \"{value}\"\n");
        assert_eq!(
            lines_and_codes("n.beancount", &journal),
            json!([[1, "parse-error"]]),
            "{value}"
        );
    }
}

#[test]
fn names_may_be_one_capital_end_in_a_hyphen_or_digit_and_hold_accented_letters() {
    let journal = probe!("root-names-characters");
    assert_eq!(findings("c.beancount", journal), json!([]));
    assert_eq!(
        root_names_of("c.beancount", journal),
        roots(["A", "Passifs2", "Capitaux-Propres-", "REVENUS", "Dépenses"])
    );
}

#[test]
fn the_account_options_do_not_depend_on_the_names_of_the_roots() {
    let journal = probe!("root-names-account-options");
    assert_eq!(findings("p.beancount", journal), json!([]));
}

#[test]
fn a_pad_pads_between_renamed_accounts() {
    let journal = probe!("root-names-pad");
    assert_eq!(findings("p.beancount", journal), json!([]));
    let l = load(&[file("p.beancount", journal)]);
    let padding: Vec<(&str, &str)> = l
        .postings()
        .iter()
        .filter(|p| p.flag == "P")
        .map(|p| (p.account.as_str(), p.number.as_str()))
        .collect();
    assert_eq!(
        padding,
        [
            ("Actifs:Banque", "95"),
            ("Capitaux-Propres:Ouverture", "-95"),
            ("Actifs:Epargne", "20"),
            ("Capitaux-Propres:Autre", "-20")
        ]
    );
}

#[test]
fn the_checks_come_in_the_same_order_with_renamed_roots() {
    assert_eq!(
        lines_and_codes("c.beancount", probe!("root-names-check-findings")),
        json!([
            [10, "unused-pad"],
            [19, "assertion-failed"],
            [6, "duplicate-open"],
            [15, "account-not-open"],
            [15, "currency-not-allowed"]
        ])
    );
}

#[test]
fn unicode_capitals_start_root_names() {
    let journal = probe!("root-names-non-ascii-initial");
    assert_eq!(findings("u.beancount", journal), json!([]));
    assert_eq!(
        accounts("u.beancount", journal),
        ["Épargne:Banque", "Ωmega:Courses"]
    );
    assert_eq!(
        root_names_of("u.beancount", journal),
        roots(["Épargne", "Liabilities", "Equity", "Income", "Ωmega"])
    );
}

#[test]
fn shared_and_swapped_roots_keep_the_written_accounts() {
    for (journal, assets, liabilities, expected) in [
        (
            probe!("root-names-same-name"),
            "Biens",
            "Biens",
            ["Biens:Banque", "Biens:Carte"],
        ),
        (
            probe!("root-names-swap"),
            "Liabilities",
            "Assets",
            ["Liabilities:Banque", "Assets:Carte"],
        ),
    ] {
        assert_eq!(findings("s.beancount", journal), json!([]));
        assert_eq!(accounts("s.beancount", journal), expected);
        assert_eq!(
            root_names_of("s.beancount", journal),
            roots([assets, liabilities, "Equity", "Income", "Expenses"])
        );
    }
    let journal = probe!("root-names-takes-default");
    assert_eq!(findings("d.beancount", journal), json!([]));
    assert_eq!(
        root_names_of("d.beancount", journal),
        roots(["Equity", "Liabilities", "Equity", "Income", "Expenses"])
    );
}

#[test]
fn root_escapes_are_decoded_before_validation() {
    let journal = probe!("root-names-backslash");
    assert_eq!(findings("b.beancount", journal), json!([]));
    assert_eq!(
        accounts("b.beancount", journal),
        ["Actifs:Banque", "Ax42:Opening"]
    );
    assert_eq!(
        root_names_of("b.beancount", journal),
        roots(["Actifs", "Liabilities", "Ax42", "Income", "Expenses"])
    );
    let invalid = probe!("root-names-invalid-escapes");
    assert_eq!(
        lines_and_codes("i.beancount", invalid),
        json!([[2, "parse-error"], [3, "parse-error"]])
    );
    assert_eq!(root_names_of("i.beancount", invalid).assets, "Actifs");
}

#[test]
fn roots_of_a_ledger_without_a_rename_are_the_default_names() {
    assert_eq!(
        root_names_of("d.beancount", "2026-01-01 open Assets:A\n"),
        AccountRoots::default()
    );
}

#[test]
fn roots_are_there_for_a_refused_ledger_and_are_none_for_hledger() {
    let refused =
        "option \"name_income\" \"Revenue\"\noption \"inferred_tolerance_multiplier\" \"0.8\"\n";
    let l = load(&[file("r.beancount", refused)]);
    assert!(!l.check().is_empty());
    assert_eq!(l.roots().unwrap().income, "Revenue");
    assert!(
        load(&[file("j.journal", "2026-01-01 x\n  a  1\n  b\n")])
            .roots()
            .is_none()
    );
    assert!(load(&[]).roots().is_none());
}

#[test]
fn a_set_of_both_ledgers_has_the_roots_of_the_beancount_one() {
    let l = load(&[
        file("j.journal", "2026-01-01 x\n  a  1\n  b\n"),
        file("f.beancount", probe!("root-names-english")),
    ]);
    assert_eq!(l.roots().unwrap().assets, "Holdings");
}

fn set(files: &[(&str, &str)]) -> ledgermill::Ledger {
    let files: Vec<_> = files.iter().map(|(n, c)| file(n, c)).collect();
    load(&files)
}

#[test]
fn each_file_of_a_set_is_read_with_its_own_names_and_the_ledgers_are_the_roots() {
    let actifs = ("root-actifs.beancount", several!("root-actifs"));
    let assets = ("uses-assets.beancount", several!("uses-assets"));
    let biens = ("renames-biens.beancount", several!("renames-biens"));
    let plain = ("root-plain.beancount", several!("root-plain"));
    let uses_actifs = ("uses-actifs.beancount", several!("uses-actifs"));

    // A file with no option writes the default names, whatever the root says.
    let l = set(&[actifs, assets]);
    assert_eq!(l.check(), []);
    assert_eq!(l.roots().unwrap().assets, "Actifs");
    assert_eq!(l.postings().len(), 4);

    // A file that renames to another name is read under its own; the root's names are the ledger's.
    let l = set(&[actifs, biens]);
    assert_eq!(l.check(), []);
    assert_eq!(l.roots().unwrap().assets, "Actifs");
    let l = set(&[biens, actifs]);
    assert_eq!(l.check(), []);
    assert_eq!(l.roots().unwrap().assets, "Biens");
    let l = set(&[plain, biens]);
    assert_eq!(l.check(), []);
    assert_eq!(l.roots().unwrap().assets, "Assets");

    // The root's new name is not the other file's.
    for files in [[actifs, uses_actifs], [plain, uses_actifs]] {
        let l = set(&files);
        let first = &l.check()[0];
        assert_eq!(
            (first.file.as_str(), first.line, first.code.as_str()),
            ("uses-actifs.beancount", 2, "invalid-account-name")
        );
        assert!(l.transactions().is_empty());
    }
}
