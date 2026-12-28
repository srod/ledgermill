//! In-memory Beancount includes, through the public loader.

use ledgermill::{HoldingsQuery, Ledger, Severity, SourceFile, load};

macro_rules! probe {
    ($path:literal) => {
        file(
            $path,
            include_str!(concat!("../../../spec/beancount/probes/includes/", $path)),
        )
    };
}

fn file(name: &str, content: &str) -> SourceFile {
    SourceFile {
        name: name.into(),
        content: content.into(),
    }
}

fn found(ledger: &Ledger) -> Vec<(&str, u32, &str)> {
    ledger
        .check()
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.code.as_str()))
        .collect()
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
        "include \"child.bean\"\r include \"child.bean\"",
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
fn an_ignored_include_does_not_change_a_supplied_files_discovery_position() {
    let price = "2034-05-03 price ITEM 1 EUR\n";
    let ledger = load(&[
        file(
            "main.bean",
            "!include \"ignored.bean\"\ninclude \"explicit.bean\"\n",
        ),
        file("ignored.bean", price),
        file("explicit.bean", price),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let names: Vec<_> = ledger.prices().iter().map(|p| p.file.as_str()).collect();
    assert_eq!(names, ["explicit.bean", "ignored.bean"]);
}

#[test]
fn a_bom_on_an_include_line_is_still_a_parse_error() {
    let ledger = load(&[
        file("main.bean", "\u{feff}include \"child.bean\"\r\n"),
        file("child.bean", "2034-05-03 price ITEM 1 EUR\n"),
    ]);
    assert_eq!(ledger.check().len(), 1);
    let f = &ledger.check()[0];
    assert_eq!(
        (f.file.as_str(), f.line, f.code.as_str()),
        ("main.bean", 1, "parse-error")
    );
    assert!(ledger.prices().is_empty());
}

#[test]
fn a_quoted_include_path_can_span_lines_without_shifting_entries() {
    let ledger = load(&[
        file("child\nnote.bean", "2034-05-02 price ITEM 1 EUR\n"),
        file(
            "main.bean",
            concat!(
                "; begin\r\n",
                "include \"child\n",
                "note.bean\" ; comment\r\n",
                "2034-05-02 price ITEM 2 EUR",
            ),
        ),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let locations: Vec<_> = ledger
        .prices()
        .iter()
        .map(|p| (p.file.as_str(), p.line))
        .collect();
    assert_eq!(locations, [("child\nnote.bean", 1), ("main.bean", 4)]);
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
fn identical_manifest_paths_count_once_in_first_supplied_order() {
    let activity = concat!(
        "2034-05-04 * \"Ticket sale\"\n",
        "  Assets:Cash  9 EUR\n",
        "  Income:Tickets\n",
    );
    let branch = "2034-05-03 price ITEM 9 EUR\ninclude \"../activity.bean\"\n";
    let ledger = load(&[
        file("./parts/z.bean", branch),
        file("parts/z.bean", branch),
        file("./activity.bean", activity),
        file("activity.bean", activity),
        file(
            "main.bean",
            concat!(
                "plugin \"beancount.plugins.auto_accounts\"\n",
                "include \"parts/*.bean\"\n",
                "include \"parts/z.bean\"\n",
            ),
        ),
        file("parts/a.bean", "2034-05-03 price ITEM 1 EUR\n"),
        file("./parts/a.bean", "2034-05-03 price ITEM 1 EUR\n"),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let price_files: Vec<_> = ledger.prices().iter().map(|p| p.file.as_str()).collect();
    assert_eq!(price_files, ["./parts/z.bean", "parts/a.bean"]);
    assert_eq!(ledger.transactions().len(), 1);
    assert_eq!(ledger.transactions()[0].source.file, "./activity.bean");
    assert_eq!(ledger.postings().len(), 2);
    assert!(
        ledger
            .postings()
            .iter()
            .all(|p| p.file == "./activity.bean")
    );
}

#[test]
fn conflicting_manifest_paths_refuse_the_whole_include_set() {
    let activity = concat!(
        "2034-05-01 open Assets:Cash\n2034-05-01 open Income:Tickets\n",
        "2034-05-02 * \"Ticket sale\"\n  Assets:Cash  9 EUR\n  Income:Tickets\n",
        "2034-05-03 price ITEM 9 EUR\n",
    );
    let include = "include \"activity.bean\"\n";
    for (first, later) in [(include, ""), ("", include)] {
        let ledger = load(&[
            file("gone/.././main.bean", first),
            file("activity.bean", activity),
            file("main.bean", later),
        ]);
        assert_eq!(ledger.check().len(), 1);
        let finding = &ledger.check()[0];
        assert_eq!(finding.severity, Severity::Error);
        assert_eq!(finding.code, "include-conflict");
        assert_eq!((finding.file.as_str(), finding.line), ("main.bean", 0));
        assert_eq!(finding.details["path"], "gone/.././main.bean");
        assert!(ledger.transactions().is_empty());
        assert!(ledger.postings().is_empty());
        assert!(ledger.prices().is_empty());
        assert_eq!(ledger.at_cost().as_ref(), Err(finding));
        assert_eq!(ledger.value("2034-05-31", "EUR").as_ref(), Err(finding));
        let holdings = ledger.holdings(&HoldingsQuery {
            commodity: "EUR".into(),
            end: None,
            today: "2034-05-31".into(),
        });
        assert_eq!(holdings.as_ref(), Err(finding));
    }
}

#[test]
fn identical_manifest_paths_report_each_include_and_refusal_once() {
    let content = "include \"missing.bean\"\nplugin \"example.unsupported\"\n";
    let ledger = load(&[file("./main.bean", content), file("main.bean", content)]);
    let findings: Vec<_> = ledger
        .check()
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.code.as_str()))
        .collect();
    assert_eq!(
        findings,
        [
            ("./main.bean", 1, "include-not-found"),
            ("./main.bean", 2, "unsupported-syntax"),
        ]
    );
}

#[test]
fn flat_manifests_keep_files_that_share_a_normalised_path() {
    let first = "2034-05-03 price ITEM 9 EUR\n; include \"ignored.bean\"\n";
    let ledger = load(&[
        file("./prices.bean", first),
        file("prices.bean", first),
        file("folder/../prices.bean", "2034-05-03 price ITEM 1 EUR\n"),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let prices: Vec<_> = ledger
        .prices()
        .iter()
        .map(|p| (p.file.as_str(), p.rate.quantity.as_str()))
        .collect();
    assert_eq!(
        prices,
        [
            ("./prices.bean", "9"),
            ("prices.bean", "9"),
            ("folder/../prices.bean", "1")
        ]
    );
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
    let wildcard = "2026-01-02 price ITEM 1 EUR\ninclude \"*.bean\"\n";
    let ledger = load(&[file("./main.bean", wildcard), file("main.bean", wildcard)]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.prices().len(), 1);
    assert_eq!(ledger.prices()[0].file, "./main.bean");
    let literal = "2026-01-02 price ITEM 1 EUR\ninclude \"gone/.././main.bean\"\n";
    let ledger = load(&[file("./main.bean", literal), file("main.bean", literal)]);
    assert_eq!(ledger.check().len(), 1);
    let finding = &ledger.check()[0];
    assert_eq!(
        (finding.code.as_str(), finding.file.as_str(), finding.line),
        ("include-cycle", "./main.bean", 2)
    );
    assert!(ledger.prices().is_empty());
}

#[test]
fn a_wildcard_with_too_much_matching_work_refuses_the_ledger() {
    let main = format!(
        "2026-01-02 price ITEM 1 EUR\ninclude \"*{}b.bean\"\nnonsense\n",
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

#[test]
fn a_cycle_below_a_start_does_not_hide_a_disconnected_rootless_cycle() {
    let ledger = load(&[
        probe!("rootless-cycle/main.bean"),
        probe!("rooted-cycle/main.bean"),
        probe!("rooted-cycle/first.bean"),
        probe!("rootless-cycle/peer.bean"),
        probe!("rooted-cycle/second.bean"),
    ]);
    let locations: Vec<_> = ledger
        .check()
        .iter()
        .map(|f| {
            (
                f.file.as_str(),
                f.line,
                f.code.as_str(),
                f.details["path"].as_str(),
            )
        })
        .collect();
    assert_eq!(
        locations,
        [
            (
                "rootless-cycle/peer.bean",
                1,
                "include-cycle",
                Some("main.bean")
            ),
            (
                "rooted-cycle/second.bean",
                1,
                "include-cycle",
                Some("first.bean")
            ),
        ]
    );
    assert!(ledger.transactions().is_empty());
    assert!(ledger.postings().is_empty());

    let ledger = load(&[
        probe!("rootless-cycle/main.bean"),
        file("unrelated.bean", "2034-05-01 price ITEM 4 EUR\n"),
        probe!("rootless-cycle/peer.bean"),
    ]);
    assert_eq!(ledger.check().len(), 1);
    assert_eq!(ledger.check()[0].file, "rootless-cycle/peer.bean");
    assert!(ledger.prices().is_empty());
}

#[test]
fn a_cycle_at_the_end_of_a_deep_chain_reports_its_closing_directive() {
    let last = 9_999;
    let mut files: Vec<_> = (0..last)
        .map(|i| {
            file(
                &format!("{i}.bean"),
                &format!("include \"{}.bean\"\n", i + 1),
            )
        })
        .collect();
    files.push(file("9999.bean", "include \"9998.bean\"\n"));
    let ledger = load(&files);
    assert_eq!(ledger.check().len(), 1);
    let f = &ledger.check()[0];
    assert_eq!(
        (f.file.as_str(), f.line, f.code.as_str()),
        ("9999.bean", 1, "include-cycle")
    );
    assert_eq!(f.details["path"], "9998.bean");
}

#[test]
fn a_shared_target_is_counted_once_even_when_reached_from_two_starts() {
    let ledger = load(&[
        probe!("shared/bolt.bean"),
        probe!("shared/right/branch.bean"),
        probe!("shared/left/branch.bean"),
        file(
            "declarations.bean",
            concat!(
                "2034-05-01 open Assets:Bolts\n2034-05-01 open Equity:Bolts\n",
                "2034-05-04 balance Assets:Bolts  6 EUR\n",
            ),
        ),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let descriptions: Vec<_> = ledger
        .transactions()
        .iter()
        .map(|t| t.description.as_str())
        .collect();
    assert_eq!(descriptions, ["Shared bolt", "Right branch", "Left branch"]);

    let ledger = load(&[probe!("repeats/ticket.bean"), probe!("repeats/main.bean")]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.transactions().len(), 1);
}

#[test]
fn later_starts_are_discovered_after_the_first_roots_direct_includes() {
    let price = "2034-05-03 price ITEM 1 EUR\n";
    let ledger = load(&[
        file("deep.bean", &format!("\n{price}")),
        file("later-leaf.bean", &format!("\n{price}")),
        file("main.bean", &format!("include \"first.bean\"\n{price}")),
        file(
            "later.bean",
            &format!("include \"later-leaf.bean\"\n{price}"),
        ),
        file("first.bean", &format!("include \"deep.bean\"\n{price}")),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let names: Vec<_> = ledger.prices().iter().map(|p| p.file.as_str()).collect();
    assert_eq!(
        names,
        [
            "main.bean",
            "first.bean",
            "later.bean",
            "deep.bean",
            "later-leaf.bean"
        ]
    );
}

#[test]
fn fifo_books_a_siblings_lot_before_a_grandchilds_tied_lot() {
    let purchase = |name, cost| {
        file(
            name,
            &format!(
                "; align the headers\n2034-05-02 * \"Purchase\"\n  Assets:Compass  1 ITEM {{{cost} EUR}}\n  Assets:Reserve\n"
            ),
        )
    };
    let ledger = load(&[
        purchase("deep.bean", 14),
        file("branch.bean", "include \"deep.bean\"\n"),
        file(
            "main.bean",
            concat!(
                "option \"booking_method\" \"FIFO\"\n",
                "2034-05-01 open Assets:Compass\n",
                "2034-05-01 open Assets:Reserve EUR\n",
                "include \"branch.bean\"\ninclude \"sibling.bean\"\n",
                "2034-05-03 * \"Sale\"\n  Assets:Compass  -1 ITEM {}\n  Assets:Reserve\n",
            ),
        ),
        purchase("sibling.bean", 10),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.transactions()[0].source.file, "deep.bean");
    let sale = &ledger.transactions()[2];
    assert_eq!(sale.description, "Sale");
    let cost = sale.postings[0].amounts[0]
        .lot
        .as_ref()
        .and_then(|lot| lot.cost.as_ref());
    assert_eq!(cost.map(|cost| cost.quantity.as_str()), Some("10"));
}

#[test]
fn only_the_first_start_supplies_settings_when_two_starts_share_activity() {
    let activity = probe!("controls/activity.bean");
    let root = probe!("controls/root-main.bean");
    let child = probe!("controls/child-main.bean");
    let settings = probe!("controls/settings.bean");
    let good = load(&[
        activity.clone(),
        root.clone(),
        child.clone(),
        settings.clone(),
    ]);
    assert!(good.check().is_empty(), "{:?}", good.check());
    assert_eq!(good.transactions().len(), 4);
    let bad = load(&[activity, child, root, settings]);
    let findings: Vec<_> = bad
        .check()
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.code.as_str()))
        .collect();
    assert_eq!(
        findings,
        [
            ("controls/activity.bean", 9, "booking-error"),
            ("controls/activity.bean", 12, "account-not-open")
        ]
    );
}

#[test]
fn an_included_file_uses_its_own_account_names() {
    let ledger = load(&[
        probe!("scope/names-child.bean"),
        probe!("scope/names-main.bean"),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.roots().map(|r| r.assets.as_str()), Some("Holdings"));
    let rows: Vec<_> = ledger
        .postings()
        .iter()
        .map(|p| (p.file.as_str(), p.line, p.account.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("scope/names-child.bean", 6, "Assets:ChildJar"),
            ("scope/names-child.bean", 7, "Outlays:Supplies"),
            ("scope/names-main.bean", 7, "Holdings:Jar"),
            ("scope/names-main.bean", 8, "Expenses:Receipts"),
        ]
    );
}

#[test]
fn a_balance_and_a_parse_error_keep_their_child_locations() {
    let ledger = load(&[probe!("findings/child.bean"), probe!("findings/main.bean")]);
    assert_eq!(ledger.transactions().len(), 2);
    assert_eq!(ledger.check().len(), 1);
    let f = &ledger.check()[0];
    assert_eq!(
        (f.file.as_str(), f.line, f.code.as_str()),
        ("findings/child.bean", 5, "assertion-failed")
    );
    assert_eq!(f.details["accumulated"], "5");

    let ledger = load(&[
        probe!("findings/parse/main.bean"),
        probe!("findings/parse/child.bean"),
    ]);
    assert!(ledger.transactions().is_empty());
    assert_eq!(ledger.check().len(), 1);
    let f = &ledger.check()[0];
    assert_eq!(
        (f.file.as_str(), f.line, f.code.as_str()),
        ("findings/parse/child.bean", 2, "parse-error")
    );
}

#[test]
fn bad_targets_report_the_original_path_on_the_referring_line() {
    for (written, code) in [
        ("/root/child.bean", "include-outside-set"),
        ("../../child.bean", "include-outside-set"),
        ("~/child.bean", "include-outside-set"),
        ("other.journal", "include-not-found"),
        ("*.journal", "include-not-found"),
        ("dir/..", "include-not-found"),
        ("dir/", "include-not-found"),
        ("child\\q.bean", "include-not-found"),
    ] {
        let ledger = load(&[
            file(
                "sub/main.bean",
                &format!("2034-05-01 price ITEM 1 EUR\ninclude \"{written}\"\n"),
            ),
            file("child.bean", ""),
            file("sub/other.journal", ""),
        ]);
        assert_eq!(ledger.check().len(), 1, "{written}");
        let f = &ledger.check()[0];
        assert_eq!(
            (f.file.as_str(), f.line, f.code.as_str()),
            ("sub/main.bean", 2, code)
        );
        assert_eq!(f.details["path"], written);
        assert!(ledger.prices().is_empty());
    }
}

#[test]
fn mixed_public_rows_take_the_position_of_their_beancount_source_file() {
    let ledger = load(&[
        probe!("order/branch/deep/middle.bean"),
        probe!("order/a-sibling.bean"),
        file(
            "separate.journal",
            "2034-05-08 Separate\n  assets:till  7 EUR\n  equity:float\n",
        ),
        probe!("order/branch/z-first.bean"),
        probe!("order/main.bean"),
    ]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let titles: Vec<_> = ledger
        .transactions()
        .iter()
        .map(|t| (t.description.as_str(), t.source.line))
        .collect();
    assert_eq!(
        titles,
        [
            ("Nested earlier date", 9),
            ("Nested tie", 5),
            ("Sibling earlier line", 1),
            ("Sibling tie", 5),
            ("Separate", 1),
            ("First child tie", 5),
            ("Main before includes", 5),
            ("Main after includes", 11),
        ]
    );
    let cash: Vec<_> = ledger
        .postings()
        .iter()
        .filter(|p| p.account.ends_with("Till") || p.account == "assets:till")
        .map(|p| (p.file.as_str(), p.line))
        .collect();
    assert_eq!(
        cash,
        [
            ("order/branch/deep/middle.bean", 10),
            ("order/branch/deep/middle.bean", 6),
            ("order/a-sibling.bean", 2),
            ("order/a-sibling.bean", 6),
            ("separate.journal", 2),
            ("order/branch/z-first.bean", 6),
            ("order/main.bean", 6),
            ("order/main.bean", 12),
        ]
    );
}

#[test]
fn a_bom_prefixed_include_line_asks_for_no_file() {
    for target in ["missing.bean", "main.bean"] {
        let ledger = load(&[file(
            "main.bean",
            &format!("\u{feff}include \"{target}\"\n"),
        )]);
        assert_eq!(
            found(&ledger),
            [("main.bean", 1, "parse-error")],
            "{target}"
        );
    }
}

#[test]
fn an_odd_run_of_backslashes_cannot_continue_a_quoted_path() {
    for (written, name) in [
        ("part\\\nfile.bean", "part\nfile.bean"),
        ("part\\\\\\\nfile.bean", "part\\\nfile.bean"),
    ] {
        let ledger = load(&[
            file("main.bean", &format!("include \"{written}\"\n")),
            file(name, ""),
        ]);
        assert_eq!(
            found(&ledger),
            [("main.bean", 1, "parse-error")],
            "{name:?}"
        );
    }
}

#[test]
fn an_even_run_or_a_carriage_return_still_lets_a_quoted_path_span_lines() {
    for (written, name) in [
        ("part\\\\\nfile.bean", "part\\\nfile.bean"),
        ("part\\\r\nfile.bean", "part\r\nfile.bean"),
    ] {
        let ledger = load(&[
            file("main.bean", &format!("include \"{written}\"\n")),
            file(name, "2034-05-03 price ITEM 1 EUR\n"),
        ]);
        assert!(ledger.check().is_empty(), "{name:?}: {:?}", ledger.check());
        assert_eq!(ledger.prices().len(), 1, "{name:?}");
    }
}

#[test]
fn an_include_failure_does_not_hide_parse_errors_elsewhere() {
    for (main, child, expected) in [
        (
            "include \"child.bean\"\ninclude \"missing.bean\"\n",
            file("child.bean", "\n\nnonsense\n"),
            &[
                ("child.bean", 3, "parse-error"),
                ("main.bean", 2, "include-not-found"),
            ][..],
        ),
        (
            "include \"child.bean\"\n",
            file("child.bean", "include \"main.bean\"\n\nnonsense\n"),
            &[
                ("child.bean", 3, "parse-error"),
                ("main.bean", 1, "include-cycle"),
            ],
        ),
        // The child parses: what is wrong in it is said as it is read.
        (
            "include \"child.bean\"\ninclude \"missing.bean\"\n",
            file(
                "child.bean",
                concat!(
                    "2034-05-01 open Assets:Cash\n2034-05-01 open Assets:Float\n",
                    "2034-05-03 * \"Signed price\"\n  Assets:Cash  1 ITEM @ -2 EUR\n  Assets:Float\n",
                    "2034-05-04 * \"Divided\"\n  Assets:Cash  (1 / 0) + 1 EUR\n  Assets:Float\n",
                ),
            ),
            &[
                ("child.bean", 4, "booking-error"),
                ("child.bean", 7, "division-by-zero"),
                ("main.bean", 2, "include-not-found"),
            ],
        ),
    ] {
        let ledger = load(&[child, file("main.bean", main)]);
        let mut all = found(&ledger);
        all.sort_unstable();
        assert_eq!(all, expected);
        assert!(ledger.transactions().is_empty());
        assert!(ledger.postings().is_empty());
        assert!(ledger.prices().is_empty());
        assert!(ledger.at_cost().is_err());
        assert!(ledger.value("2034-05-31", "EUR").is_err());
        let holdings = ledger.holdings(&HoldingsQuery {
            commodity: "EUR".into(),
            end: None,
            today: "2034-05-31".into(),
        });
        assert!(holdings.is_err(), "{holdings:?}");
    }
}

#[test]
fn an_incomplete_ledger_is_neither_booked_nor_checked() {
    let ledger = load(&[file(
        "main.bean",
        concat!(
            "include \"missing.bean\"\n",
            "2034-05-02 * \"Unopened and unbalanced\"\n",
            "  Assets:Cash  1 EUR\n",
            "  Equity:Float  2 EUR\n",
        ),
    )]);
    assert_eq!(found(&ledger), [("main.bean", 1, "include-not-found")]);
}

#[test]
fn a_margin_note_that_mentions_include_is_not_an_ignored_include() {
    for note in [
        "! This includes a coffee",
        "! This contains a coffee",
        "& include \"child.bean\"",
        "!includes \"child.bean\"",
    ] {
        let ledger = load(&[file("main.bean", &format!("{note}\n"))]);
        assert_eq!(found(&ledger), [("main.bean", 1, "parse-error")], "{note}");
    }
}

#[test]
fn a_whole_bang_include_line_is_ignored_unless_a_bom_starts_it() {
    for line in ["!include missing.bean", "!include\t\"a.bean\" extra ; note"] {
        let ledger = load(&[file(
            "main.bean",
            &format!("{line}\n2032-02-02 price AAA 4 EUR\n"),
        )]);
        assert!(ledger.check().is_empty(), "{line}: {:?}", ledger.check());
        assert_eq!(ledger.prices().len(), 1, "{line}");
    }
    let ledger = load(&[file("main.bean", "\u{feff}!include \"missing.bean\"\n")]);
    assert_eq!(found(&ledger), [("main.bean", 1, "parse-error")]);
}
