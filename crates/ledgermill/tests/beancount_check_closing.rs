//! Public behavior of `plugin "beancount.plugins.check_closing"` (spec/beancount/check-closing.md).
#![allow(clippy::unwrap_used)]

mod support;

use ledgermill::{Ledger, load};
use serde_json::{Value, json};
use support::{file, probe};

const PLUGIN: &str = "plugin \"beancount.plugins.check_closing\"\n";
const SOURCE: &str = "<check_closing>";
const JOURNAL: &str = "shop.beancount";

fn failures(ledger: &Ledger) -> Vec<Value> {
    ledger
        .check()
        .iter()
        .filter(|f| f.code == "assertion-failed")
        .map(|f| {
            json!([
                f.file,
                f.line,
                f.details["account"],
                f.details["currency"],
                f.details["expected"],
                f.details["accumulated"]
            ])
        })
        .collect()
}

#[test]
fn only_truthy_closing_values_on_postings_trigger_assertions() {
    let journal = probe("check-closing-markers");
    let ledger = load(&[file(JOURNAL, &journal)]);
    assert_eq!(
        failures(&ledger),
        [
            json!([SOURCE, 0, "Assets:Brass", "USD", "0", "0.01"]),
            json!([SOURCE, 0, "Assets:Lead", "USD", "0", "1"]),
            json!([SOURCE, 0, "Assets:Gold", "USD", "0", "1"]),
            json!([SOURCE, 0, "Assets:Aluminum", "USD", "0", "1"]),
        ]
    );
    assert_eq!(ledger.check().len(), 4);
    let disabled = load(&[file(JOURNAL, &journal.replacen(PLUGIN, "\n", 1))]);
    assert!(disabled.check().is_empty());
    assert_eq!(ledger.transactions(), disabled.transactions());
    assert_eq!(ledger.postings(), disabled.postings());
}

#[test]
fn a_metadata_amount_uses_its_evaluated_number_but_asserts_the_booked_currency() {
    let ledger = load(&[file(JOURNAL, &probe("check-closing-expressions"))]);
    assert_eq!(
        failures(&ledger),
        [
            json!([SOURCE, 0, "Assets:NonzeroExpression", "EUR", "0", "1"]),
            json!([SOURCE, 0, "Assets:NegativeAmount", "EUR", "0", "1"]),
            json!([SOURCE, 0, "Assets:Currency", "EUR", "0", "1"]),
            json!([SOURCE, 0, "Assets:Tag", "EUR", "0", "1"]),
            json!([SOURCE, 0, "Assets:Account", "EUR", "0", "1"]),
        ]
    );
    assert_eq!(ledger.check().len(), 5);
}

#[test]
fn split_lots_and_inferred_currencies_trigger_per_booked_posting_but_rejected_entries_do_not() {
    let ledger = load(&[file(JOURNAL, &probe("check-closing-booking"))]);
    let booking = &ledger.check()[0];
    assert_eq!(
        (&*booking.file, booking.line, &*booking.code),
        (JOURNAL, 32, "booking-error")
    );
    assert_eq!(booking.details["reason"], "ambiguous-auto-posting");
    assert_eq!(
        failures(&ledger),
        [
            json!([SOURCE, 0, "Assets:Supplies", "BOX", "0", "5"]),
            json!([SOURCE, 0, "Assets:Tickets", "TIX", "0", "2"]),
            json!([SOURCE, 0, "Assets:Supplies", "BOX", "0", "1"]),
            json!([SOURCE, 0, "Assets:Supplies", "BOX", "0", "1"]),
            json!([SOURCE, 0, "Assets:Slips", "EUR", "0", "-6"]),
            json!([SOURCE, 0, "Assets:Slips", "CHF", "0", "-7"]),
        ]
    );
    assert_eq!(ledger.check().len(), 7);
}

fn codes(ledger: &Ledger) -> Vec<(&str, u32, &str)> {
    ledger
        .check()
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.code.as_str()))
        .collect()
}

#[test]
fn only_later_noduplicates_runs_see_balances_and_a_second_closing_run_adds_none() {
    let journal = probe("check-closing-order");
    let ledger = load(&[file(JOURNAL, &journal)]);
    assert_eq!(
        codes(&ledger),
        [
            (SOURCE, 0, "duplicate-entry"),
            (SOURCE, 0, "duplicate-entry"),
            (JOURNAL, 10, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 11, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 12, "assertion-failed"),
            (JOURNAL, 33, "account-not-open"),
            (JOURNAL, 11, "duplicate-assertion"),
            (JOURNAL, 12, "duplicate-assertion"),
            (JOURNAL, 14, "unbalanced-transaction"),
        ]
    );
    let failures = failures(&ledger);
    let generated: Vec<_> = failures
        .iter()
        .filter(|f| f[0] == SOURCE)
        .map(|f| (&f[2], &f[5]))
        .collect();
    assert_eq!(
        generated,
        [
            (&json!("Assets:South"), &json!("2")),
            (&json!("Assets:South"), &json!("2")),
            (&json!("Assets:North"), &json!("4")),
            (&json!("Assets:South"), &json!("2")),
            (&json!("Assets:North"), &json!("6")),
        ]
    );
}

#[test]
fn a_balance_sees_descendants_and_the_rest_of_the_marked_day_but_not_its_own_day() {
    let journal = probe("check-closing-day").replacen(
        PLUGIN,
        &format!("{PLUGIN}plugin \"beancount.plugins.noduplicates\"\n"),
        1,
    );
    let ledger = load(&[file(JOURNAL, &journal)]);
    // The duplicate proves the generated balance exists, even though neither balance failed.
    assert_eq!(codes(&ledger), [(JOURNAL, 27, "duplicate-entry")]);
    assert_eq!(ledger.check()[0].details["previous_file"], SOURCE);
}

#[test]
fn only_the_root_enables_the_plugin_and_it_reads_markers_in_includes() {
    const CHILD: &str = "check-closing-included.beancount";
    let child = file(CHILD, &probe("several-files/check-closing-included"));
    let root = file(JOURNAL, &probe("several-files/check-closing-root"));
    let root_off = file(JOURNAL, &probe("several-files/check-closing-root-off"));
    let enabled = load(&[child.clone(), root]);
    let disabled = load(&[child, root_off]);
    assert_eq!(
        failures(&enabled),
        [json!([SOURCE, 0, "Assets:Parcel", "USD", "0", "5"])]
    );
    assert_eq!(enabled.check().len(), 1);
    assert!(disabled.check().is_empty());
    assert_eq!(enabled.transactions().len(), 2);
    assert_eq!(enabled.transactions(), disabled.transactions());
    assert_eq!(enabled.postings(), disabled.postings());
}

#[test]
fn a_balance_rolls_over_leap_day_month_and_year_and_can_duplicate_a_written_balance() {
    let ledger = load(&[file(JOURNAL, &probe("check-closing-rollover"))]);
    assert_eq!(
        codes(&ledger),
        [
            (JOURNAL, 12, "duplicate-entry"),
            (JOURNAL, 18, "duplicate-entry"),
            (JOURNAL, 24, "duplicate-entry"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 12, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 18, "assertion-failed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 24, "assertion-failed"),
        ]
    );
    for duplicate in &ledger.check()[..3] {
        assert_eq!(
            duplicate.details,
            json!({
                "type": "Balance", "previous_file": SOURCE, "previous": 0,
            })
        );
    }
    let actual: Vec<_> = ledger.check()[3..]
        .iter()
        .map(|f| f.details["accumulated"].as_str())
        .collect();
    assert_eq!(
        actual,
        [
            Some("1"),
            Some("1"),
            Some("3"),
            Some("3"),
            Some("7"),
            Some("7")
        ]
    );
}

#[test]
fn a_last_day_marker_aborts_its_run_and_is_consumed_before_the_next_run() {
    let journal = probe("check-closing-max-date");
    let ledger = load(&[file(JOURNAL, &journal)]);
    assert_eq!(codes(&ledger), [("<load>", 0, "plugin-error")]);
    assert_eq!(ledger.transactions().len(), 2);
    assert_eq!(
        ledger.check()[0].details,
        json!({"name": "beancount.plugins.check_closing", "reason": "date-overflow"})
    );

    let repeated = format!("{}{journal}", PLUGIN.repeat(1024));
    let ledger = load(&[file(JOURNAL, &repeated)]);
    assert_eq!(codes(&ledger), [("<load>", 0, "plugin-error"); 2]);
    assert_eq!(ledger.transactions().len(), 2);

    let interleaved = journal.replacen(
        PLUGIN,
        &format!("{PLUGIN}plugin \"beancount.plugins.check_commodity\"\n{PLUGIN}"),
        1,
    );
    assert_eq!(
        codes(&load(&[file(JOURNAL, &interleaved)])),
        [
            ("<load>", 0, "plugin-error"),
            ("<check_commodity>", 0, "missing-commodity"),
            ("<load>", 0, "plugin-error"),
        ]
    );

    let before_last_day = journal.lines().take(12).collect::<Vec<_>>().join("\n");
    let ledger = load(&[file(JOURNAL, &before_last_day)]);
    assert_eq!(
        failures(&ledger),
        [json!([SOURCE, 0, "Assets:Earlier", "USD", "0", "3"])]
    );
}

#[test]
fn a_generated_balance_consumes_a_pad_and_its_postings_follow_real_files() {
    let journal = format!(
        "{}\n2026-06-02 * \"Unrelated cash\"\n  Assets:Crate  7 EUR\n  Equity:Stockroom  -7 EUR\n",
        probe("check-closing-pad")
    );
    let ledger = load(&[file(JOURNAL, &journal)]);
    assert_eq!(
        codes(&ledger),
        [
            (JOURNAL, 8, "unused-pad"),
            (JOURNAL, 18, "assertion-failed")
        ]
    );
    let postings: Vec<_> = ledger
        .postings()
        .iter()
        .filter(|p| p.date == "2026-06-02")
        .map(|p| {
            (
                p.flag.as_str(),
                p.account.as_str(),
                p.number.as_str(),
                p.file.as_str(),
                p.line,
            )
        })
        .collect();
    assert_eq!(
        postings,
        [
            ("*", "Assets:Crate", "7", JOURNAL, 21),
            ("*", "Equity:Stockroom", "-7", JOURNAL, 22),
            ("P", "Assets:Crate", "-5", SOURCE, 0),
            ("P", "Equity:Stockroom", "5", SOURCE, 0),
        ]
    );
    let pad = &ledger.transactions()[0];
    assert_eq!(pad.flag.as_deref(), Some("P"));
    assert_eq!((&*pad.source.file, pad.source.line), (JOURNAL, 7));
}

#[test]
fn a_failed_balance_precedes_a_written_balance_account_that_opens_later() {
    let ledger = load(&[file(JOURNAL, &probe("check-closing-late-open"))]);
    assert_eq!(
        codes(&ledger),
        [
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 5, "account-not-open"),
        ]
    );
    assert_eq!(ledger.check()[1].details["reason"], "not-yet-open");
}

#[test]
fn a_link_as_closing_metadata_is_a_parse_error_and_generates_no_balance() {
    let journal = probe("check-closing-link-metadata");
    let ledger = load(&[file(JOURNAL, &journal)]);
    assert_eq!(codes(&ledger), [(JOURNAL, 6, "parse-error")]);
    assert!(ledger.transactions().is_empty());

    let with_later_error = format!("{journal}\n2026-12-31 balance\n");
    let ledger = load(&[file(JOURNAL, &with_later_error)]);
    assert_eq!(codes(&ledger).first(), Some(&(JOURNAL, 6, "parse-error")));
}

#[test]
fn a_generated_balance_participates_in_both_account_checks() {
    let journal = probe("check-closing-auto-accounts");
    let auto = "plugin \"beancount.plugins.auto_accounts\"\n";
    let reversed = journal.replacen(&format!("{PLUGIN}{auto}"), &format!("{auto}{PLUGIN}"), 1);
    for input in [&journal, &reversed] {
        let ledger = load(&[file(JOURNAL, input)]);
        assert_eq!(
            codes(&ledger),
            [
                (SOURCE, 0, "assertion-failed"),
                (SOURCE, 0, "currency-not-allowed"),
                (SOURCE, 0, "assertion-failed"),
                (JOURNAL, 7, "currency-not-allowed"),
            ]
        );
    }
    let no_auto = journal.replacen(auto, "\n", 1);
    let ledger = load(&[file(JOURNAL, &no_auto)]);
    assert_eq!(
        codes(&ledger),
        [
            (SOURCE, 0, "account-not-open"),
            (SOURCE, 0, "assertion-failed"),
            (SOURCE, 0, "currency-not-allowed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 7, "account-not-open"),
            (SOURCE, 0, "account-not-open"),
            (JOURNAL, 7, "currency-not-allowed"),
        ]
    );

    let late_open = format!("{no_auto}\n2026-09-04 open Assets:Unlisted\n");
    let ledger = load(&[file(JOURNAL, &late_open)]);
    assert_eq!(
        codes(&ledger),
        [
            (SOURCE, 0, "assertion-failed"),
            (SOURCE, 0, "currency-not-allowed"),
            (SOURCE, 0, "assertion-failed"),
            (JOURNAL, 7, "account-not-open"),
            (SOURCE, 0, "account-not-open"),
            (JOURNAL, 7, "currency-not-allowed"),
        ]
    );
    assert_eq!(ledger.check()[4].details["reason"], "not-yet-open");
}
