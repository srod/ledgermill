//! In-memory Beancount includes, through the public loader.

use ledgermill::{HoldingsQuery, SourceFile, load};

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

#[test]
fn a_wildcard_uses_manifest_order_for_price_ties() {
    let a = file("parts/a.bean", "2034-05-03 price ITEM 1 EUR\n");
    let z = file("parts/z.bean", "2034-05-03 price ITEM 9 EUR\n");
    let main = file("main.bean", "include \"parts/*.bean\"\n");
    for (first, last) in [(&z, &a), (&a, &z)] {
        let ledger = load(&[first.clone(), main.clone(), last.clone()]);
        assert!(ledger.check().is_empty(), "{:?}", ledger.check());
        let prices: Vec<_> = ledger.prices().iter().map(|p| p.file.as_str()).collect();
        assert_eq!(prices, [first.name.as_str(), last.name.as_str()]);
    }
}

#[test]
fn wildcards_match_components_without_feeding_hidden_paths_to_implicit_stars() {
    let candidates = [
        "parts/shelf2/a.bean",
        "parts/.shelf/a.bean",
        "parts/[open.bean",
        "parts/a.bean",
        "parts/.a.bean",
        "parts/shelf1/deep/a.bean",
        "parts/shelf1/b.bean",
        "parts/[tag].bean",
    ];
    for (pattern, matched) in [
        ("parts/**/*.bean", &[0, 2, 3, 5, 6, 7][..]),
        ("parts/**.bean", &[2, 3, 7]),
        ("parts/*/*.bean", &[0, 6]),
        ("parts/shelf[1-2]/[!b].bean", &[0]),
        ("parts/[a].bean", &[3]),
        ("parts/?.bean", &[3]),
        ("parts/.*.bean", &[4]),
        ("parts/.*/?.bean", &[1]),
        ("parts/[[]tag].bean", &[7]),
        ("parts/[open.bean", &[2]),
    ] {
        let price = "2034-05-03 price ITEM 1 EUR\n";
        let mut files = vec![file(
            "main.bean",
            &format!("include \"{pattern}\"\ninclude \"marker.bean\"\n"),
        )];
        files.extend(candidates.iter().map(|name| file(name, price)));
        files.push(file("marker.bean", price));
        let ledger = load(&files);
        assert!(ledger.check().is_empty(), "{pattern}: {:?}", ledger.check());
        let before_marker: Vec<_> = ledger
            .prices()
            .iter()
            .map(|p| p.file.as_str())
            .take_while(|name| *name != "marker.bean")
            .collect();
        let expected: Vec<_> = matched.iter().map(|&i| candidates[i]).collect();
        assert_eq!(before_marker, expected, "{pattern}");
    }
    let ledger = load(&[
        file("main.bean", "include \"parts/[.]a.bean\"\n"),
        file("parts/.a.bean", ""),
    ]);
    assert_eq!(ledger.check()[0].code, "include-not-found");
}

#[test]
fn a_wildcard_can_skip_itself_but_a_literal_self_include_is_a_cycle() {
    let ledger = load(&[file(
        "main.bean",
        "2026-01-02 price ITEM 1 EUR\ninclude \"*.bean\"\n",
    )]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.prices().len(), 1);
    let ledger = load(&[file(
        "main.bean",
        "2026-01-02 price ITEM 1 EUR\ninclude \"gone/.././main.bean\"\n",
    )]);
    assert_eq!(
        (ledger.check()[0].code.as_str(), ledger.check()[0].line),
        ("include-cycle", 2)
    );
    assert!(ledger.prices().is_empty());
}

#[test]
fn a_wildcard_with_too_much_matching_work_refuses_the_ledger() {
    let main = format!(
        "2026-01-02 price ITEM 1 EUR\ninclude \"*{}b.bean\"\n",
        "a".repeat(3_072)
    );
    let name = format!("{}.bean", "a".repeat(12_000));
    let ledger = load(&[file("main.bean", &main), file(&name, "")]);
    assert_eq!(ledger.check().len(), 1);
    let finding = &ledger.check()[0];
    assert_eq!(
        (finding.file.as_str(), finding.line, finding.code.as_str()),
        ("main.bean", 2, "unsupported-syntax")
    );
    assert_eq!(finding.details["construct"], "include-limit");
    assert!(ledger.prices().is_empty());
}

#[test]
fn wildcard_syntax_is_applied_after_unescaping_the_path() {
    let price = "2034-05-03 price ITEM 1 EUR\n";
    let ledger = load(&[
        file("parts/a\u{c}.bean", price),
        file("parts/star*.bean", price),
        file("parts/starfish.bean", price),
        file(
            "main.bean",
            "include \"parts/a\\f.bean\"\ninclude \"parts/star\\*.bean\"\ninclude \"parts/star[*].bean\"\n",
        ),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let prices: Vec<_> = ledger.prices().iter().map(|p| p.file.as_str()).collect();
    assert_eq!(
        prices,
        [
            "parts/a\u{c}.bean",
            "parts/star*.bean",
            "parts/starfish.bean"
        ]
    );
}

#[test]
fn holdings_add_tied_transactions_in_discovery_order_not_public_order() {
    let receipt = |name, amount| {
        file(
            name,
            &format!("2034-05-02 * \"Receipt\"\n  Assets:Cash  {amount} EUR\n  Equity:Float\n"),
        )
    };
    let ledger = load(&[
        receipt("large.bean", "1000000000000000000"),
        file(
            "main.bean",
            concat!(
                "2034-05-01 open Assets:Cash\n2034-05-01 open Equity:Float\n",
                "include \"tiny1.bean\"\ninclude \"tiny2.bean\"\ninclude \"large.bean\"\n",
            ),
        ),
        receipt("tiny1.bean", "0.0000000004"),
        receipt("tiny2.bean", "0.0000000004"),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.transactions()[0].source.file, "large.bean");
    let holdings = ledger.holdings(&HoldingsQuery {
        commodity: "EUR".into(),
        end: None,
        today: "2034-05-31".into(),
    });
    let Ok(rows) = holdings else {
        panic!("{holdings:?}")
    };
    let cash = &rows[0];
    assert_eq!(cash.account, "Assets:Cash");
    let expected = "1000000000000000000.000000001";
    assert_eq!(cash.units, expected);
    for cell in [&cash.cost, &cash.cost_value, &cash.value] {
        assert_eq!(cell[0].quantity, expected);
    }
}
