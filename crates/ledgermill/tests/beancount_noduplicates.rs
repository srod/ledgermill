//! `plugin "beancount.plugins.noduplicates"`: the later of two equal entries is reported
//! (spec/beancount/noduplicates.md). Every journal is a probe of the spec.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::load;
use serde_json::{Value, json};
use support::*;

/// `[line, kind, line of the earlier copy]` of each duplicate, in the order reported.
fn duplicates(journal: &str) -> Value {
    Value::Array(
        findings("p.beancount", journal)
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["code"] == json!("duplicate-entry"))
            .map(|f| json!([f["line"], f["details"]["type"], f["details"]["previous"]]))
            .collect(),
    )
}

#[test]
fn the_later_copy_is_reported_naming_the_one_just_before_it_and_every_copy_is_kept() {
    let journal = probe("noduplicates");
    assert_eq!(
        duplicates(&journal),
        json!([
            [12, "Transaction", 8],
            [37, "Note", 36],
            [20, "Transaction", 16],
            [28, "Transaction", 24],
            // The third copy names the second.
            [32, "Transaction", 28],
        ])
    );
    // Nothing is dropped: the seven transactions are listed and the assertion of 35 EUR holds.
    let loaded = load(&[file("p.beancount", &journal)]);
    assert_eq!(loaded.transactions().len(), 7);
    assert_eq!(loaded.check().len(), 5, "only the duplicates");
}

#[test]
fn tags_and_links_are_sets_and_a_pushed_tag_counts() {
    // The same set in another order (45), a tag written twice (53), links out of order (85); the
    // flag, the payee against a narration with a bar in it, another tag and another link give
    // nothing.
    assert_eq!(
        duplicates(&probe("noduplicates-header")),
        json!([
            [45, "Transaction", 41],
            [53, "Transaction", 49],
            [85, "Transaction", 81]
        ])
    );
}

#[test]
fn metadata_and_comments_are_not_part_of_an_entry() {
    assert_eq!(
        duplicates(&probe("noduplicates-metadata")),
        json!([
            [11, "Transaction", 7],
            [21, "Transaction", 16],
            [30, "Transaction", 26],
            [38, "Transaction", 34],
            [48, "Transaction", 43]
        ])
    );
}

#[test]
fn postings_are_a_multiset_and_an_amount_is_compared_as_written() {
    // Out of order (13, 22) and an elided amount booked to the written one (49, 57); a posting
    // repeated, other places, a posting flag and another account give nothing.
    assert_eq!(
        duplicates(&probe("noduplicates-postings")),
        json!([
            [13, "Transaction", 9],
            [22, "Transaction", 17],
            [49, "Transaction", 45],
            [57, "Transaction", 53]
        ])
    );
}

#[test]
fn a_cost_and_a_price_are_compared_as_booked() {
    // The cost (13), `{}` against `{10 EUR}` (45), `@@` against `@` (61); the date, places and
    // label of a cost, the places of a price and a cost against a price give nothing.
    assert_eq!(
        duplicates(&probe("noduplicates-costs")),
        json!([
            [13, "Transaction", 9],
            [45, "Transaction", 41],
            [61, "Transaction", 57]
        ])
    );
}

#[test]
fn every_kind_of_entry_but_price_is_compared_and_reported_in_the_walk_order() {
    // The walk goes by date, then `open`, `balance`, the rest by line, then `close` and
    // `document`; the two `price` directives (46, 47) give nothing.
    assert_eq!(
        duplicates(&probe("noduplicates-directives")),
        json!([
            [6, "Open", 5],
            [24, "Balance", 23],
            [15, "Pad", 14],
            [18, "Note", 17],
            [21, "Event", 20],
            [12, "Close", 11],
            [27, "Commodity", 26],
            [30, "Custom", 29],
            [36, "Query", 35],
            [42, "Transaction", 38],
            [33, "Document", 32],
        ])
    );
}

#[test]
fn a_directive_is_compared_on_its_own_fields_and_the_places_of_its_numbers() {
    // Only the two `open` lines that list the same currencies in another order are one entry: a
    // number with other places (a `balance`, its tolerance, a `custom` value), a value of another
    // kind, another account, text or booking method differ.
    assert_eq!(
        duplicates(&probe("noduplicates-directive-fields")),
        json!([[10, "Open", 9]])
    );
}

#[test]
fn the_errors_stand_after_booking_and_documents_and_before_the_pad_step() {
    let codes: Vec<Value> = findings("p.beancount", &probe("noduplicates-order"))
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["line"], f["code"]]))
        .collect();
    assert_eq!(
        codes,
        [
            json!([48, "booking-error"]),
            json!([44, "ignored-syntax"]),
            json!([50, "duplicate-entry"]),
            json!([55, "duplicate-entry"]),
            json!([43, "unused-pad"]),
            json!([42, "assertion-failed"]),
            json!([41, "duplicate-open"]),
            json!([38, "account-not-open"]),
            json!([35, "currency-not-allowed"]),
            json!([34, "duplicate-assertion"]),
            json!([29, "duplicate-commodity"]),
            json!([25, "unbalanced-transaction"]),
        ]
    );
    // The copy of line 50 names the one of line 21, three notes before it.
    assert_eq!(
        duplicates(&probe("noduplicates-order")),
        json!([[50, "Transaction", 21], [55, "Note", 54]])
    );
}

#[test]
fn a_parse_error_stops_the_checks_so_no_duplicate_follows_it() {
    let found = findings("p.beancount", &probe("noduplicates-order-parse"));
    assert_eq!(found[0]["code"], json!("invalid-account-name"));
    assert_eq!(duplicates(&probe("noduplicates-order-parse")), json!([]));
}

#[test]
fn a_transaction_booking_rejects_is_not_compared() {
    // The pair booking rejects gives its booking errors only; the pair it keeps gives line 22.
    let journal = probe("noduplicates-rejected");
    assert_eq!(duplicates(&journal), json!([[22, "Transaction", 18]]));
    let codes: Vec<Value> = findings("p.beancount", &journal)
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["line"], f["code"]]))
        .collect();
    assert_eq!(
        codes,
        [
            json!([11, "booking-error"]),
            json!([16, "booking-error"]),
            json!([22, "duplicate-entry"])
        ]
    );
}

#[test]
fn each_plugin_line_runs_the_check_again() {
    assert_eq!(
        duplicates(&probe("noduplicates-twice")),
        json!([
            [13, "Transaction", 9],
            [13, "Transaction", 9],
            [13, "Transaction", 9]
        ])
    );
}

#[test]
fn a_padding_transaction_is_not_compared() {
    let journal = probe("noduplicates-pad");
    assert_eq!(duplicates(&journal), json!([[16, "Transaction", 12]]));
    // The padding transaction of line 10 is listed all the same.
    let loaded = load(&[file("p.beancount", &journal)]);
    assert_eq!(loaded.transactions().len(), 3);
}

#[test]
fn beside_the_other_plugins_in_either_order_the_duplicate_is_reported_once() {
    for name in ["noduplicates-plugins", "noduplicates-plugins-reversed"] {
        let journal = probe(name);
        assert_eq!(
            duplicates(&journal),
            json!([[10, "Transaction", 6]]),
            "{name}"
        );
        let loaded = load(&[file("p.beancount", &journal)]);
        // One price entry: the duplicate makes no second one, and no price is a duplicate.
        assert_eq!(loaded.prices().len(), 1, "{name}");
        assert!(
            loaded.check().iter().all(|f| f.code == "duplicate-entry"),
            "{name}"
        );
    }
}

#[test]
fn a_configuration_string_is_refused_by_name() {
    let found = findings("p.beancount", &probe_refused("noduplicates-config"));
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(found[0]["code"], json!("unsupported-syntax"));
    assert_eq!(found[0]["details"]["construct"], json!("plugin"));
    assert_eq!(
        found[0]["details"]["name"],
        json!("beancount.plugins.noduplicates")
    );
}

fn probe_refused(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../spec/beancount/probes/refused/{name}.beancount",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

#[test]
fn many_plugin_lines_are_refused_before_they_multiply_the_errors() {
    let journal = format!(
        "{}{}",
        "plugin \"beancount.plugins.noduplicates\"\n".repeat(300),
        "2026-01-01 open Assets:A\n"
    );
    let found = findings("p.beancount", &journal);
    assert_eq!(found.as_array().unwrap().len(), 1);
    assert_eq!(
        found[0]["details"]["construct"],
        json!("noduplicates-limit")
    );
}

#[test]
fn a_tag_or_link_written_twice_is_read_once_with_or_without_the_plugin() {
    let journal = "2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n\n\
                   2026-01-02 * \"x #y\" #a #a ^l ^l\n  Assets:A  1 EUR\n  Assets:B\n";
    let with_plugin = format!("plugin \"beancount.plugins.noduplicates\"\n{journal}");
    for text in [journal.to_string(), with_plugin.clone()] {
        assert_eq!(findings("p.beancount", &text), json!([]));
        assert_eq!(load(&[file("p.beancount", &text)]).transactions().len(), 1);
    }
    // With the plugin the repeat is no other tag: the same header with each written once is the same entry.
    let once = "2026-01-03 * \"x #y\" #a ^l\n  Assets:A  1 EUR\n  Assets:B\n";
    let moved = with_plugin.replace("2026-01-02", "2026-01-03");
    assert_eq!(
        duplicates(&format!("{moved}\n{once}")),
        json!([[9, "Transaction", 5]])
    );
}

#[test]
fn a_pushed_tag_counts_only_on_a_transaction_a_note_and_a_document() {
    // The copies inside the `pushtag` block of every other kind are the same entry as the ones outside it; the note (34),
    // the document (35) and the transaction (36) carry the tag and differ.
    assert_eq!(
        duplicates(&probe("noduplicates-pushtag")),
        json!([
            [26, "Open", 6],
            [28, "Balance", 12],
            [27, "Pad", 11],
            [29, "Commodity", 13],
            [30, "Event", 14],
            [31, "Custom", 15],
            [32, "Query", 16],
            [33, "Close", 17],
        ])
    );
}

#[test]
fn an_empty_payee_is_not_no_payee() {
    // `"" "coffee"` and `"coffee"` differ, two `"" "tea"` are one, and `"" ""` differs from `""`.
    assert_eq!(
        duplicates(&probe("noduplicates-payee")),
        json!([[20, "Transaction", 16]])
    );
}

#[test]
fn the_plugin_line_changes_nothing_the_ledger_lists() {
    let journal = probe("noduplicates");
    let plugin = "plugin \"beancount.plugins.noduplicates\"";
    // The line becomes a comment: every other line stays where it was.
    let without = journal.replace(plugin, "; no plugin");
    assert_ne!(journal, without);
    let (with, bare) = (
        load(&[file("p.beancount", &journal)]),
        load(&[file("p.beancount", &without)]),
    );
    let lists = |l: &ledgermill::Ledger| json!([l.transactions(), l.postings(), l.prices()]);
    assert_eq!(lists(&with), lists(&bare));
    assert!(!with.postings().is_empty());
    assert_eq!(
        ledgermill::format(&file("p.beancount", &journal)).replace(plugin, "; no plugin"),
        ledgermill::format(&file("p.beancount", &without))
    );
}

// The same transaction in two files of one set (spec/beancount/several-files.md).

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

/// `[file, line, previous file, previous line]` of each duplicate of a set.
fn set_duplicates(files: &[ledgermill::SourceFile]) -> Value {
    Value::Array(
        load(files)
            .check()
            .iter()
            .filter(|f| f.code == "duplicate-entry")
            .map(|f| {
                json!([
                    f.file,
                    f.line,
                    f.details["previous_file"],
                    f.details["previous"]
                ])
            })
            .collect(),
    )
}

#[test]
fn a_copy_in_another_file_is_blamed_on_the_file_the_walk_reaches_last() {
    let (a, b) = (
        in_set!("noduplicates-a.beancount"),
        in_set!("noduplicates-b.beancount"),
    );
    // b's copy is on line 3, before a's on line 6: a is blamed. Then the pair of each file.
    assert_eq!(
        set_duplicates(&[a.clone(), b.clone()]),
        json!([
            ["noduplicates-a.beancount", 6, "noduplicates-b.beancount", 3],
            [
                "noduplicates-a.beancount",
                14,
                "noduplicates-a.beancount",
                10
            ],
            [
                "noduplicates-b.beancount",
                11,
                "noduplicates-b.beancount",
                7
            ],
        ])
    );
    // Only the root's plugin line counts: with b first nothing is reported.
    assert_eq!(set_duplicates(&[b, a]), json!([]));
}

#[test]
fn the_same_date_and_line_in_two_files_blames_the_file_loaded_later() {
    let (one, two) = (
        in_set!("noduplicates-same-line-1.beancount"),
        in_set!("noduplicates-same-line-2.beancount"),
    );
    assert_eq!(
        set_duplicates(&[one.clone(), two.clone()]),
        json!([[
            "noduplicates-same-line-2.beancount",
            7,
            "noduplicates-same-line-1.beancount",
            7
        ]])
    );
    assert_eq!(
        set_duplicates(&[two, one]),
        json!([[
            "noduplicates-same-line-1.beancount",
            7,
            "noduplicates-same-line-2.beancount",
            7
        ]])
    );
}
