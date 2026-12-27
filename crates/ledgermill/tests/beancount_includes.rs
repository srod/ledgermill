//! In-memory Beancount includes, through the public loader.

use ledgermill::{SourceFile, load};

fn file(name: &str, content: &str) -> SourceFile {
    SourceFile {
        name: name.into(),
        content: content.into(),
    }
}

#[test]
fn a_child_listed_first_is_booked_with_its_roots_settings() {
    let ledger = load(&[
        file(
            "activity.bean",
            include_str!("../../../spec/beancount/probes/includes/controls/activity.bean"),
        ),
        file(
            "root-main.bean",
            include_str!("../../../spec/beancount/probes/includes/controls/root-main.bean"),
        ),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let sale = &ledger.transactions()[2];
    assert_eq!(sale.description, "Sell compass");
    assert_eq!(
        (sale.source.file.as_str(), sale.source.line),
        ("activity.bean", 9)
    );
    let lot = sale.postings[0].amounts[0]
        .lot
        .as_ref()
        .and_then(|lot| lot.cost.as_ref());
    assert_eq!(lot.map(|cost| cost.quantity.as_str()), Some("10"));
}

#[test]
fn only_top_level_directives_reach_the_supplied_files() {
    for directive in [
        "  include \"child.bean\"",
        "include",
        "include; no path",
        "include child.bean",
        "include 'child.bean'",
        "Include \"child.bean\"",
        "include bean:\"child.bean\"",
        "include \"child.bean\" \"extra\"",
        "include \"child.bean\" extra:",
        "2026-01-02 include \"child.bean\"",
    ] {
        let ledger = load(&[
            file("main.bean", &format!("; comment\r\n{directive}\r\n")),
            file("child.bean", "2026-01-01 * \"A child\"\n"),
        ]);
        let found: Vec<_> = ledger
            .check()
            .iter()
            .map(|f| (f.file.as_str(), f.line, f.code.as_str()))
            .collect();
        assert_eq!(found, [("main.bean", 2, "parse-error")], "{directive}");
        assert!(ledger.transactions().is_empty(), "{directive}");
    }
}

#[test]
fn comments_strings_and_a_metadata_key_do_not_request_includes() {
    let ledger = load(&[file(
        "main.bean",
        concat!(
            "!include \"ignored.bean\"\r\n",
            "; include \"also-ignored.bean\"\r\n",
            "2026-01-01 open Assets:Cash\r\n",
            "2026-01-01 open Equity:Float\r\n",
            "2026-01-02 * \"begin\r\n",
            "include \\\"inside-string.bean\\\"\r\n",
            "end\"\r\n",
            "  include: \"inside-metadata.bean\"\r\n",
            "  Assets:Cash  1 EUR\r\n",
            "  Equity:Float\r\n",
            "!include \"ignored-at-eof.bean\""
        ),
    )]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.transactions()[0].source.line, 5);
    assert!(
        ledger.transactions()[0]
            .description
            .contains("include \"inside-string.bean\"")
    );
    assert_eq!(ledger.postings()[0].line, 9);
}
