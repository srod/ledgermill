//! `include` in hledger journals: the supplied files are one ledger (spec/includes.md). The trees
//! are the probes of spec/hledger/includes.md, supplied with their paths inside the probe folder;
//! the expected rows and errors are hledger 1.52.4's on the main file.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Ledger, SourceFile, load};
use support::*;

/// The files `names` of `spec/hledger/probes/includes/DIR`, in the order given.
fn probe_set(dir: &str, names: &[&str]) -> Ledger {
    let files: Vec<SourceFile> = names
        .iter()
        .map(|name| {
            let path = format!(
                "{}/../../spec/hledger/probes/includes/{dir}/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            file(name, &std::fs::read_to_string(path).unwrap())
        })
        .collect();
    load(&files)
}

fn set(files: &[(&str, &str)]) -> Ledger {
    let files: Vec<SourceFile> = files.iter().map(|(n, c)| file(n, c)).collect();
    load(&files)
}

/// `FILE:LINE DESCRIPTION` of each transaction.
fn listed(ledger: &Ledger) -> Vec<String> {
    ledger
        .transactions()
        .iter()
        .map(|t| format!("{}:{} {}", t.source.file, t.source.line, t.description))
        .collect()
}

/// `DESCRIPTION | ACCOUNT COMMODITY QUANTITY` of each transaction's first posting.
fn first_postings(ledger: &Ledger) -> Vec<String> {
    ledger
        .transactions()
        .iter()
        .map(|t| {
            let p = &t.postings[0];
            let a = &p.amounts[0];
            format!(
                "{} | {} {} {}",
                t.description, p.account, a.commodity, a.quantity
            )
        })
        .collect()
}

/// `FILE:LINE CODE` of each finding, then the path it names or its construct.
fn found(ledger: &Ledger) -> Vec<String> {
    ledger
        .check()
        .iter()
        .map(|f| {
            let what = f
                .details
                .get("path")
                .or_else(|| f.details.get("construct"))
                .and_then(|v| v.as_str())
                .map(|w| format!(" {w}"))
                .unwrap_or_default();
            format!("{}:{} {}{what}", f.file, f.line, f.code)
        })
        .collect()
}

const NONE: [&str; 0] = [];

/// One balanced transaction called `name`.
fn entry(name: &str) -> String {
    format!("2026-01-01 {name}\n    a  1 EUR\n    b\n")
}

fn descriptions(ledger: &Ledger) -> Vec<&str> {
    ledger
        .transactions()
        .iter()
        .map(|t| t.description.as_str())
        .collect()
}

#[test]
fn the_commodity_mark_of_a_child_does_not_read_the_numbers_written_without_a_commodity() {
    let ledger = set(&[
        (
            "main.journal",
            "D 1,000.00 EUR\ninclude marks.journal\n2026-01-01 bare\n    a  1,000\n    b\n\
             2026-01-02 written\n    a  1,000 EUR\n    b\n",
        ),
        ("marks.journal", "commodity 1.000,00 EUR\n"),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        ["bare | a EUR 1000", "written | a EUR 1.000"]
    );
}

// ───────────── mixed sets, format, bounds ─────────────

#[test]
fn in_a_mixed_set_a_child_stands_where_its_start_does() {
    let part = "P 2026-01-01 A 2 EUR\n2026-01-01 child\n    a  1\n    b\n\
                2026-01-01 bad child\n    a  1 EUR\n    b  1 EUR\n";
    let ledger = set(&[
        ("part.journal", part),
        (
            "x.beancount",
            "2026-01-01 price A 3 EUR\n2026-01-01 open Assets:A\n\
                         2026-01-01 open Assets:B\n2026-01-01 * \"beancount\"\n  \
                         Assets:A  1 EUR\n  Assets:B\n2026-01-01 * \"unbalanced\"\n  \
                         Assets:A  1 EUR\n",
        ),
        (
            "main.journal",
            "P 2026-01-01 A 1 EUR\n2026-01-01 before\n    a  1\n    b\n\
             include part.journal\nP 2026-01-01 A 4 EUR\n2026-01-01 after\n    a  1\n    b\n\
             2026-01-01 bad parent\n    a  1 EUR\n    b  1 EUR\n",
        ),
    ]);
    let ours = ["before", "child", "bad child", "after", "bad parent"];
    let merged: Vec<&str> = ["beancount", "unbalanced"]
        .into_iter()
        .chain(ours)
        .collect();
    assert_eq!(descriptions(&ledger), merged);
    let mut narrations: Vec<&str> = ledger
        .postings()
        .iter()
        .map(|p| p.narration.as_str())
        .collect();
    narrations.dedup();
    assert_eq!(narrations, merged);
    let rates: Vec<&str> = ledger
        .prices()
        .iter()
        .map(|p| p.rate.quantity.as_str())
        .collect();
    assert_eq!(rates, ["3", "1", "2", "4"]);
    let files: Vec<&str> = ledger.check().iter().map(|f| f.file.as_str()).collect();
    assert_eq!(files, ["x.beancount", "part.journal", "main.journal"]);
}

#[test]
fn format_realigns_a_file_whose_includes_it_cannot_see() {
    let journal = "include accounts.journal\n\n2026-01-01 t\n  a  1 EUR\n  bbbbbb  -1 EUR\n";
    assert_eq!(
        ledgermill::format(&file("main.journal", journal)),
        "include accounts.journal\n\n2026-01-01 t\n    a        1 EUR\n    bbbbbb  -1 EUR\n"
    );
}

#[test]
fn a_very_deep_chain_of_includes_needs_no_call_depth() {
    const DEPTH: usize = 20_000;
    let mut files: Vec<SourceFile> = (0..DEPTH)
        .map(|i| {
            let next = format!("include {}.journal\n", i + 1);
            file(&format!("{i}.journal"), &next)
        })
        .collect();
    files.push(file(
        &format!("{DEPTH}.journal"),
        &format!("{}include 0.journal\n", entry("deepest")),
    ));
    // A browser's stack is small.
    let found = std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || {
            let ledger = load(&files);
            (ledger.transactions().len(), found(&ledger))
        })
        .unwrap()
        .join()
        .unwrap();
    let cycle = format!("{DEPTH}.journal:4 include-cycle 0.journal");
    assert_eq!(found, (1, vec![cycle]));
}

#[test]
fn thousands_of_aliases_and_includes_do_not_multiply() {
    let count = 5_000;
    let mut main = String::from("apply account top\n");
    let mut files = Vec::new();
    for i in 0..count {
        main += &format!("alias /never{}/ = x\n", i % 4);
        main += &format!("alias old{i} = new{i}\n");
    }
    for i in 0..count {
        main += &format!("include {i}.journal\n");
        files.push(file(
            &format!("{i}.journal"),
            "alias mine = x\nend apply account\n",
        ));
    }
    files.push(file("main.journal", &main));
    let ledger = load(&files);
    // The regex aliases are past their own limit; nothing else is wrong.
    assert!(
        ledger
            .check()
            .iter()
            .all(|f| f.details["construct"] == "alias-too-large")
    );
}

#[test]
fn reading_the_same_files_again_and_again_is_bounded() {
    let declared: String = (0..2_000)
        .map(|i| format!("commodity 1.000,00 \"C{i}\"\n"))
        .collect();
    let main = "include shared.journal\n".repeat(2_000);
    let ledger = set(&[("main.journal", &main), ("shared.journal", &declared)]);
    let first = &ledger.check()[0];
    assert_eq!(first.details["construct"], "include-limit", "{first:?}");
    // A year of files sharing an accounts file is far below the limit.
    let month = "include shared.journal\n";
    let months: Vec<(String, &str)> = (1..=24).map(|m| (format!("{m}.journal"), month)).collect();
    let mut files: Vec<(&str, &str)> = months.iter().map(|(n, c)| (n.as_str(), *c)).collect();
    let accounts: String = declared
        .lines()
        .take(300)
        .map(|l| format!("{l}\n"))
        .collect();
    files.push(("shared.journal", &accounts));
    assert_eq!(found(&set(&files)), NONE);
}

// ───────────── order, starts, counting ─────────────

#[test]
fn an_included_file_is_read_where_the_directive_stands_wherever_it_is_listed() {
    let ledger = probe_set(
        "order",
        &[
            "branch/deep/part.journal",
            "branch/entry.journal",
            "main.journal",
        ],
    );
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        listed(&ledger),
        [
            "branch/deep/part.journal:3 Nested earlier date",
            "main.journal:1 Before include",
            "branch/entry.journal:3 Before nested include",
            "branch/deep/part.journal:7 Nested same date",
            "branch/entry.journal:9 After nested include",
            "main.journal:7 After include",
        ]
    );
}

#[test]
fn a_file_is_read_once_however_many_directives_name_it() {
    let shared = probe_set(
        "shared",
        &[
            "receipt.journal",
            "left.journal",
            "right.journal",
            "main.journal",
        ],
    );
    assert_eq!(found(&shared), NONE);
    assert_eq!(
        descriptions(&shared),
        ["Left branch", "Shared receipt", "Right branch"]
    );
    let repeats = probe_set("repeats", &["main.journal", "receipt.journal"]);
    assert_eq!(found(&repeats), NONE);
    assert_eq!(
        descriptions(&repeats),
        ["Repeated receipt", "Between repeats"]
    );
}

#[test]
fn the_starts_keep_their_order_and_the_first_visit_wins() {
    let ledger = probe_set(
        "shared",
        &["receipt.journal", "right.journal", "left.journal"],
    );
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        descriptions(&ledger),
        ["Right branch", "Shared receipt", "Left branch"]
    );
}

// ───────────── paths ─────────────

#[test]
fn a_path_is_taken_from_the_including_file() {
    for root in ["", "/tmp/set/"] {
        let main = format!("{root}books/main.journal");
        let part = format!("{root}books/sub/part.journal");
        let other = format!("{root}other.journal");
        for target in [
            "sub/part.journal",
            "./sub//part.journal",
            "gone/../sub/part.journal",
            "journal:sub/part.journal",
            "sub/part.journal;a comment",
        ] {
            let ledger = set(&[
                (
                    &main,
                    &format!("include {target}\ninclude ../other.journal\n"),
                ),
                (&part, &entry("part")),
                (&other, &entry("other")),
            ]);
            assert_eq!(found(&ledger), NONE, "{root}{target}");
            assert_eq!(descriptions(&ledger), ["part", "other"], "{root}{target}");
        }
    }
}

#[test]
fn a_target_that_is_not_a_supplied_hledger_file_is_not_found() {
    let ledger = probe_set("missing", &["main.journal"]);
    assert_eq!(
        found(&ledger),
        ["main.journal:5 include-not-found absent.journal"]
    );
    for target in [
        "Part.journal",
        "part.journal/",
        "part.journal/.",
        ".",
        "x.beancount",
        "journal: part.journal",
        "\"part.journal\"",
        "foo:part.journal",
    ] {
        let ledger = set(&[
            ("main.journal", &format!("!include {target}\n")),
            ("part.journal", ""),
            ("x.beancount", ""),
        ]);
        assert_eq!(
            found(&ledger),
            [format!("main.journal:1 include-not-found {target}")]
        );
    }
}

#[test]
fn a_target_outside_the_set_is_refused() {
    let ledger = probe_set("out-of-set/supplied", &["main.journal"]);
    assert_eq!(
        found(&ledger),
        ["main.journal:5 include-outside-set ../outside/receipt.journal"]
    );
    assert_eq!(descriptions(&ledger), ["Supplied receipt"]);
    for target in [
        "/x.journal",
        "~/x.journal",
        "~x.journal",
        "journal:/x.journal",
        "../x.journal",
        "sub/../../x.journal",
        "../main.journal",
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("x.journal", ""),
        ]);
        assert_eq!(
            found(&ledger),
            [format!("main.journal:1 include-outside-set {target}")]
        );
    }
}

#[test]
fn an_include_without_a_path_is_a_parse_error() {
    for line in ["include", "include   ", "include ; x", "include journal:"] {
        let ledger = set(&[("main.journal", line)]);
        assert_eq!(found(&ledger), ["main.journal:1 parse-error"], "{line}");
    }
}

// ───────────── wildcards ─────────────

/// What `include TARGET` in `main.journal` reads, and the findings, when `paths` are supplied too,
/// each holding one transaction named after its path. They are supplied in reverse order, after
/// the main file, so the files no directive reaches come after `end`.
fn included(main: &str, target: &str, paths: &[&str]) -> (Vec<String>, Vec<String>) {
    let text = format!("include {target}\n{}", entry("end"));
    let entries: Vec<String> = paths.iter().rev().map(|p| entry(p)).collect();
    let mut files = vec![file(main, &text)];
    files.extend(paths.iter().rev().zip(&entries).map(|(p, c)| file(p, c)));
    let ledger = load(&files);
    let read = descriptions(&ledger)
        .into_iter()
        .take_while(|d| *d != "end")
        .map(str::to_string)
        .collect();
    (read, found(&ledger))
}

fn reads(target: &str, paths: &[&str], expected: &[&str]) {
    let (read, findings) = included("main.journal", target, paths);
    assert_eq!(findings, NONE, "{target}");
    assert_eq!(read, expected, "{target}");
}

/// The names of the `wildcard forms` section of spec/hledger/show-includes.sh.
const NAMES: [&str; 17] = [
    "p/10.journal",
    "p/9.journal",
    "p/B.journal",
    "p/[k].journal",
    "p/].journal",
    "p/a-b.journal",
    "p/a.journal",
    "p/ab.journal",
    "p/z.journal",
    "p/{a,b}.journal",
    "p/é.journal",
    "p/x01.journal",
    "p/x1.journal",
    "p/a/x.journal",
    "p/sub/c.journal",
    "p/sub/deep/d.journal",
    "p/n.txt",
];

#[test]
fn a_wildcard_reads_the_matching_files_in_code_point_order() {
    let direct = [
        "p/10.journal",
        "p/9.journal",
        "p/B.journal",
        "p/[k].journal",
        "p/].journal",
        "p/a-b.journal",
        "p/a.journal",
        "p/ab.journal",
        "p/x01.journal",
        "p/x1.journal",
        "p/z.journal",
        "p/{a,b}.journal",
        "p/é.journal",
    ];
    reads("p/*.journal", &NAMES, &direct);
    reads("./p//*.journal", &NAMES, &direct);
    reads("gone/../p/*.journal", &NAMES, &direct);
    reads("p/*", &NAMES, &{
        let mut all = direct.to_vec();
        all.insert(8, "p/n.txt");
        all
    });
    reads(
        "p/?.journal",
        &NAMES,
        &[
            "p/9.journal",
            "p/B.journal",
            "p/].journal",
            "p/a.journal",
            "p/z.journal",
            "p/é.journal",
        ],
    );
    reads("p/[az].journal", &NAMES, &["p/a.journal", "p/z.journal"]);
    reads("p/[a-c].journal", &NAMES, &["p/a.journal"]);
    reads("p/[-a].journal", &NAMES, &["p/a.journal"]);
    reads("p/[]a].journal", &NAMES, &["p/].journal", "p/a.journal"]);
    for negated in ["p/[!a].journal", "p/[^a].journal"] {
        reads(
            negated,
            &NAMES,
            &[
                "p/9.journal",
                "p/B.journal",
                "p/].journal",
                "p/z.journal",
                "p/é.journal",
            ],
        );
    }
    reads("p/{a,b}*.journal", &NAMES, &["p/{a,b}.journal"]);
    reads(
        "p/*/*.journal",
        &NAMES,
        &["p/a/x.journal", "p/sub/c.journal"],
    );
    reads("p/*/./c.journal", &NAMES, &["p/sub/c.journal"]);
    reads("p*/a.journal", &NAMES, &["p/a.journal"]);
}

#[test]
fn two_stars_cover_any_number_of_directories() {
    let below = ["a.journal", "a/x.journal", "d/b.journal", "d/e/f.journal"];
    let names = [
        "a.journal",
        "d/b.journal",
        "a/x.journal",
        "d/e/f.journal",
        "d/.h.journal",
    ];
    for target in ["**.journal", "**/*.journal"] {
        reads(target, &names, &below);
    }
    reads("d/**/*.journal", &names, &["d/b.journal", "d/e/f.journal"]);
    reads("**/f.journal", &names, &["d/e/f.journal"]);
    reads("d/**/e/*.journal", &names, &["d/e/f.journal"]);
    reads("**/*/f.journal", &names, &["d/e/f.journal"]);
}

#[test]
fn a_dot_name_is_matched_only_by_a_dot() {
    let names = ["a.journal", ".h.journal", "d/.h2.journal", ".hd/g.journal"];
    reads("*.journal", &names, &["a.journal"]);
    reads(".*.journal", &names, &[".h.journal"]);
    reads(".?.journal", &names, &[".h.journal"]);
    reads("d/.*.journal", &names, &["d/.h2.journal"]);
    reads(".hd/*.journal", &names, &[".hd/g.journal"]);
    for target in ["[!a]h.journal", "?h.journal", "*/g.journal"] {
        let (_, findings) = included("main.journal", target, &names);
        assert_eq!(
            findings,
            [format!("main.journal:1 include-not-found {target}")]
        );
    }
}

#[test]
fn a_wildcard_is_taken_from_the_including_file() {
    for root in ["", "/tmp/set/"] {
        let paths = [
            format!("{root}books/y/2.journal"),
            format!("{root}books/y/1.journal"),
            format!("{root}other.journal"),
        ];
        let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
        let main = format!("{root}books/main.journal");
        for (target, expected) in [
            ("y/*.journal", vec![paths[1], paths[0]]),
            ("../*.journal", vec![paths[2]]),
            ("**.journal", vec![paths[1], paths[0]]),
        ] {
            let (read, findings) = included(&main, target, &paths);
            assert_eq!(findings, NONE, "{root}{target}");
            assert_eq!(read, expected, "{root}{target}");
        }
    }
}

#[test]
fn a_wildcard_skips_its_own_file_and_needs_another_match() {
    let part = entry("part");
    let ledger = set(&[
        ("main.journal", "include *.journal\n"),
        ("part.journal", &part),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(descriptions(&ledger), ["part"]);
    assert_eq!(
        found(&set(&[("main.journal", "include *.journal\n")])),
        NONE
    );
    for target in [
        "*.txt",
        "none/*",
        "*/",
        "**/",
        "*/.",
        "*/..",
        "*.beancount",
        "journal: *.journal",
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("x.beancount", ""),
        ]);
        assert_eq!(
            found(&ledger),
            [format!("main.journal:1 include-not-found {target}")]
        );
    }
    for target in ["../*.journal", "/*.journal", "~/*", "a/../../*"] {
        let ledger = set(&[("main.journal", &format!("include {target}\n"))]);
        assert_eq!(
            found(&ledger),
            [format!("main.journal:1 include-outside-set {target}")]
        );
    }
}

#[test]
fn a_pattern_hledger_rejects_is_a_parse_error() {
    for target in [
        "[",
        "[]",
        "[!]",
        "[^]",
        "[ab",
        "<",
        "<1-2",
        "<>",
        "<a-b>",
        "<1>",
        "<1-2-3>",
        "<1/2>",
        "***",
        "d/***.journal",
        "[***]",
        "[a***",
        "*[/",
        "[[:bogus:]]*",
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("a.journal", ""),
        ]);
        assert_eq!(found(&ledger), ["main.journal:1 parse-error"], "{target}");
    }
}

#[test]
fn a_wildcard_form_of_unusual_behaviour_is_refused() {
    for target in [
        "<1-10>",
        "x<->",
        "x<-5>",
        "[a].journal",
        "[aa]*",
        "[[]k].journal",
        "[[:digit:]]",
        "[x[:alpha:]]",
        "[!-a]",
        "[^-a]",
        "[a/]x",
        "**",
        "d/**",
        "**a",
        "d**/x",
        "a**",
        "**.",
        "**.**",
        ".*/a.journal",
        ".?/a.journal",
        "**/.x",
        ".d/**/*.journal",
        "**/.*.journal",
        "*/../a.journal",
        "**/../a.journal",
        "**/**/*.journal",
        "**/a/**.journal",
        "**/*/x/a.journal",
        "**/d/e/a.journal",
        "d/**/?/x/*",
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("a.journal", ""),
        ]);
        assert_eq!(
            found(&ledger),
            ["main.journal:1 unsupported-syntax include"],
            "{target}"
        );
    }
}

#[test]
fn two_stars_are_refused_above_a_dot_directory() {
    for (target, dot) in [
        ("**/*.journal", ".d/x.journal"),
        ("**.journal", "a/.d/x.journal"),
        ("d/**/*.journal", "d/e/.f/x.journal"),
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("d/a.journal", ""),
            (dot, ""),
        ]);
        assert_eq!(
            found(&ledger),
            ["main.journal:1 unsupported-syntax include"],
            "{target}"
        );
    }
    // Outside the starting directory, or in the path leading to it, it changes nothing.
    let part = entry("part");
    let ledger = set(&[
        (".books/main.journal", "include d/**/*.journal\n"),
        (".books/d/part.journal", &part),
        (".books/.other/x.journal", ""),
    ]);
    assert_eq!(found(&ledger), NONE);
}

#[test]
fn matched_files_are_children_read_once_in_the_parents_scope() {
    // A child listed first is still a child, and a finished file is not read again.
    let swap = |name: &str| format!("2026-01-01 {name}\n    a  1,000 EUR\n    b\n");
    let ledger = set(&[
        ("parts/b.journal", &swap("b")),
        (
            "parts/a.journal",
            &format!("{}commodity 1,000.00 EUR\n", swap("a")),
        ),
        (
            "main.journal",
            "apply account top\ninclude parts/a.journal\ninclude parts/*.journal\n",
        ),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        ["a | top:a EUR 1.000", "b | top:a EUR 1000"]
    );
    // Each match starts with the parent's settings, not with those of the match before it.
    let ledger = set(&[
        ("main.journal", "include parts/?.journal\n"),
        (
            "parts/a.journal",
            "apply account one\nalias b = c\n2026-01-01 a\n    x  1\n    y\n",
        ),
        ("parts/b.journal", "2026-01-01 b\n    b  1\n    y\n"),
    ]);
    assert_eq!(first_postings(&ledger), ["a | one:x  1", "b | b  1"]);
}

#[test]
fn a_matched_file_already_read_applies_its_marks_again() {
    let dotted = "commodity 1.000,00 EUR\n";
    let ledger = set(&[
        (
            "main.journal",
            "include m/*.journal\ncommodity 1,000.00 EUR\ninclude m/*.journal\n\
             2026-01-01 after\n    a  1.000 EUR\n    b\n",
        ),
        ("m/dot.journal", dotted),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(first_postings(&ledger), ["after | a EUR 1000"]);
}

#[test]
fn a_matched_file_that_is_open_closes_a_cycle_before_any_match_is_read() {
    let ledger = set(&[
        ("top.journal", "include sub/inc.journal\n"),
        ("sub/inc.journal", "include ../*.journal\n"),
        ("a.journal", "nonsense\n"),
    ]);
    // hledger reports the cycle although the match before it cannot be parsed.
    assert_eq!(
        found(&ledger),
        [
            "sub/inc.journal:1 include-cycle ../*.journal",
            "a.journal:1 parse-error"
        ]
    );
    let ledger = set(&[
        ("a.journal", "include *.journal\n"),
        ("b.journal", "include *.journal\n"),
    ]);
    assert_eq!(found(&ledger), ["b.journal:1 include-cycle *.journal"]);
    // One directive is one finding, however many open files it matches.
    let ledger = set(&[
        ("a.journal", "include b.journal\n"),
        ("b.journal", "include c.journal\n"),
        ("c.journal", "include *.journal\n"),
    ]);
    assert_eq!(found(&ledger), ["c.journal:1 include-cycle *.journal"]);
}

#[test]
fn a_matched_file_of_a_format_ledgermill_does_not_read_is_refused_on_the_directive() {
    let ledger = set(&[
        ("main.journal", "include parts/*\n"),
        ("parts/a.csv", "nonsense\n"),
        ("parts/b.journal", &entry("b")),
        ("parts/c.timedot", "nonsense\n"),
    ]);
    assert_eq!(
        found(&ledger),
        [
            "main.journal:1 unsupported-syntax csv",
            "main.journal:1 unsupported-syntax timedot"
        ]
    );
    assert_eq!(descriptions(&ledger), ["b"]);
    let ledger = set(&[
        ("main.journal", "include journal:parts/*.csv\n"),
        ("parts/a.csv", &entry("a")),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(descriptions(&ledger), ["a"]);
}

#[test]
fn a_file_in_a_format_ledgermill_does_not_read_is_refused_on_the_directive() {
    for (target, construct) in [
        ("x.CSV", "csv"),
        ("x.rules", "csv"),
        ("x.timedot", "timedot"),
        ("x.timeclock", "timeclock"),
        ("timedot:part.journal", "timedot"),
        ("csv:part.journal", "csv"),
    ] {
        let ledger = set(&[
            ("main.journal", &format!("include {target}\n")),
            ("x.CSV", "nonsense\n"),
            ("x.rules", "nonsense\n"),
            ("x.timedot", "nonsense\n"),
            ("x.timeclock", "nonsense\n"),
            ("part.journal", &entry("part")),
        ]);
        let mine: Vec<String> = found(&ledger)
            .into_iter()
            .filter(|f| f.starts_with("main.journal"))
            .collect();
        assert_eq!(
            mine,
            [format!("main.journal:1 unsupported-syntax {construct}")]
        );
    }
    let ledger = set(&[
        ("main.journal", "include journal:x.csv\n"),
        ("x.csv", "include part.journal\n"),
        ("part.journal", &entry("part")),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(descriptions(&ledger), ["part"]);
}

#[test]
fn an_included_rules_file_is_read_once_only_with_the_journal_prefix() {
    let content = entry("Market stall");
    let ledger = set(&[
        (
            "main.journal",
            "; choose the input format\ninclude x.rules\n",
        ),
        ("x.rules", &content),
    ]);
    assert_eq!(found(&ledger), ["main.journal:2 unsupported-syntax csv"]);
    assert!(ledger.transactions().is_empty());

    let ledger = set(&[
        ("main.journal", "include journal:x.rules\n"),
        ("x.rules", &content),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(listed(&ledger), ["x.rules:1 Market stall"]);
}

#[test]
fn a_second_copy_of_a_path_is_a_file_of_its_own() {
    let ledger = set(&[
        ("main.journal", "include part.journal\n"),
        ("part.journal", &entry("first copy")),
        ("./part.journal", &entry("second copy")),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(descriptions(&ledger), ["first copy", "second copy"]);
}

// ───────────── cycles ─────────────

#[test]
fn the_edge_that_closes_a_cycle_is_reported() {
    let rooted = probe_set(
        "rooted-cycle",
        &["second.journal", "first.journal", "main.journal"],
    );
    assert_eq!(
        found(&rooted),
        ["second.journal:1 include-cycle first.journal"]
    );
    let rootless = probe_set("rootless-cycle", &["main.journal", "peer.journal"]);
    assert_eq!(
        found(&rootless),
        ["peer.journal:1 include-cycle main.journal"]
    );
}

#[test]
fn a_journal_override_is_kept_at_the_start_of_a_rootless_cycle() {
    let content = format!("{}include main.journal\n", entry("Market stall"));
    let rules = ("x.rules", content.as_str());
    let main = ("main.journal", "include journal:x.rules\n");
    for (files, cycle) in [
        ([main, rules], "x.rules:4 include-cycle main.journal"),
        (
            [rules, main],
            "main.journal:1 include-cycle journal:x.rules",
        ),
    ] {
        let ledger = set(&files);
        assert_eq!(found(&ledger), [cycle]);
        assert_eq!(listed(&ledger), ["x.rules:1 Market stall"]);
    }
}

#[test]
fn a_cycle_no_start_reaches_is_found_beside_valid_files() {
    // `tail` is included by the cycle and listed first: the reading begins in the cycle.
    let ledger = set(&[
        ("tail.journal", &entry("tail")),
        ("good.journal", &entry("good")),
        ("a.journal", "include b.journal\n"),
        ("b.journal", "include tail.journal\ninclude a.journal\n"),
    ]);
    assert_eq!(found(&ledger), ["b.journal:2 include-cycle a.journal"]);
    assert_eq!(descriptions(&ledger), ["good", "tail"]);
}

#[test]
fn a_file_that_includes_itself_is_a_cycle() {
    for (main, line, target) in [
        ("main.journal", 4, "main.journal"),
        ("dot.journal", 1, "./dot.journal"),
    ] {
        let ledger = probe_set("self", &[main]);
        assert_eq!(
            found(&ledger),
            [format!("{main}:{line} include-cycle {target}")]
        );
        assert!(!ledger.transactions().is_empty());
    }
}

// ───────────── findings in the tree ─────────────

#[test]
fn a_problem_in_a_child_stays_on_its_file_and_line() {
    let parse = probe_set("findings/parse", &["main.journal", "child.journal"]);
    assert_eq!(found(&parse), ["child.journal:7 parse-error"]);
    let assertion = probe_set("findings/assertion", &["main.journal", "child.journal"]);
    assert_eq!(found(&assertion), ["child.journal:4 assertion-failed"]);
    assert_eq!(assertion.check()[0].column, Some(24));
    assert_eq!(assertion.check()[0].details["actual"], "2");
}

#[test]
fn the_first_error_is_hledgers() {
    let cases: [(&[&str], &str); 13] = [
        (
            &["parse-parent-early", "parse"],
            "parse-parent-early:1 parse-error",
        ),
        (&["parse-parent-late", "parse"], "parse:1 parse-error"),
        (&["parse-then-missing"], "parse-then-missing:1 parse-error"),
        (
            &["parse-then-cycle", "parse-back"],
            "parse-back:1 parse-error",
        ),
        (
            &["missing-then-parse"],
            "missing-then-parse:1 include-not-found absent.journal",
        ),
        (
            &["cycle-then-parse", "back"],
            "back:1 include-cycle cycle-then-parse.journal",
        ),
        (
            &["unbalanced-then-missing", "unbalanced"],
            "unbalanced-then-missing:2 include-not-found absent.journal",
        ),
        (
            &["unbalanced-then-parse", "unbalanced"],
            "unbalanced-then-parse:2 parse-error",
        ),
        (
            &["unbalanced-parent-first", "unbalanced"],
            "unbalanced-parent-first:1 unbalanced-transaction",
        ),
        (
            &["unbalanced-child-first", "unbalanced-late"],
            "unbalanced-late:1 unbalanced-transaction",
        ),
        (
            &["assertion-then-unbalanced", "unbalanced"],
            "unbalanced:1 unbalanced-transaction",
        ),
        (
            &["assertion-dates", "assertion"],
            "assertion:2 assertion-failed",
        ),
        (
            &["assertion-tie-child", "assertion"],
            "assertion:2 assertion-failed",
        ),
    ];
    for (names, expected) in cases {
        let files: Vec<String> = names.iter().map(|n| format!("{n}.journal")).collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let first = found(&probe_set("errors", &files)).remove(0);
        let (file, rest) = expected.split_once(':').unwrap();
        assert_eq!(first, format!("{file}.journal:{rest}"), "{names:?}");
    }
}

// ───────────── lines around an include ─────────────

#[test]
fn an_include_ends_a_transaction_and_comments_and_aliases_can_hide_one() {
    let child = "child | assets:box EUR 1.000";
    let parent = "parent | assets:box EUR 1.000";
    for (main, others, expected) in [
        ("indented-comment", "child", vec![child, parent]),
        ("indented-blank", "child", vec![child, parent]),
        ("in-comment", "", vec![parent]),
        ("open-comment", "open-comment-child", vec![child, parent]),
        ("alias-runs-over-include", "", vec![parent]),
        ("alias-inside-child", "alias-child", vec![child, parent]),
        (
            "open-apply",
            "open-apply-child",
            vec!["child | kid:assets:box EUR 1.000", parent],
        ),
        (
            "child-ends-apply",
            "end-apply-child",
            vec![
                "child under parent block | top:assets:box EUR 1.000",
                "child after end | assets:box EUR 1.000",
                "parent | top:assets:box EUR 1.000",
            ],
        ),
        (
            "child-ends-alias",
            "end-alias-child",
            vec![
                "child under parent alias | assets:tin EUR 1.000",
                "child after end | assets:box EUR 1.000",
                "parent | assets:tin EUR 1.000",
            ],
        ),
    ] {
        let main = format!("{main}.journal");
        let others = format!("{others}.journal");
        // A hidden include names a file that is not supplied: reading it would be a finding.
        let mut files = vec![main.as_str()];
        if others != ".journal" {
            files.push(&others);
        }
        let ledger = probe_set("lines", &files);
        assert_eq!(found(&ledger), NONE, "{main}");
        assert_eq!(first_postings(&ledger), expected, "{main}");
    }
}

#[test]
fn text_below_an_include_is_refused_where_hledger_blames_it() {
    for (files, expected) in [
        (["indented-text", "child"], "indented-text:2 parse-error"),
        (
            ["indented-posting", "child"],
            "indented-posting:2 parse-error",
        ),
        (
            ["splits-transaction", "child"],
            "splits-transaction:4 parse-error",
        ),
        (
            ["ends-transaction", "child"],
            "ends-transaction:1 unbalanced-transaction",
        ),
        (
            ["indented-after-bad-child", "bad-child"],
            "bad-child:1 parse-error",
        ),
        (
            ["open-alias", "open-alias-child"],
            "open-alias-child:2 parse-error",
        ),
    ] {
        let files = files.map(|n| format!("{n}.journal"));
        let ledger = probe_set("lines", &files.each_ref().map(String::as_str));
        let (file, rest) = expected.split_once(':').unwrap();
        assert_eq!(found(&ledger)[0], format!("{file}.journal:{rest}"));
    }
}

// ───────────── scope ─────────────

#[test]
fn a_child_starts_with_its_parents_settings_which_come_back() {
    let ledger = probe_set("scope", &["main.journal", "child.journal"]);
    assert_eq!(found(&ledger), NONE);
    let rows: Vec<String> = ledger
        .transactions()
        .iter()
        .map(|t| {
            let p = &t.postings[0];
            let a = &p.amounts[0];
            format!(
                "{}:{} {} {} {} {}",
                t.source.file, t.source.line, t.date, p.account, a.commodity, a.quantity
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            "main.journal:7 2031-04-08 parent:Till EUR 1250",
            "child.journal:1 2031-04-08 parent:Till EUR 1250",
            "main.journal:13 2031-04-08 parent:Till EUR 1250",
            "child.journal:10 2032-04-08 parent:Drawer USD 1.250",
            "child.journal:16 2032-04-08 parent:child:receipt USD 1.250",
        ]
    );
}

#[test]
fn settings_a_child_changes_come_back_level_by_level() {
    let ledger = set(&[
        (
            "main.journal",
            "alias top:x = one\napply account top\ninclude a.journal\n2026-01-01 main\n    x  1\n    y\n",
        ),
        (
            "a.journal",
            "end apply account\nend aliases\nalias mid:x = two\napply account mid\ninclude b.journal\n\
             2026-01-01 a\n    x  1\n    y\n",
        ),
        (
            "b.journal",
            "end apply account\nend aliases\n2026-01-01 b\n    x  1\n    y\n",
        ),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        ["b | x  1", "a | two  1", "main | one  1"]
    );
}

// ───────────── commodity marks ─────────────

#[test]
fn a_commodity_mark_declared_in_a_child_stays_after_it() {
    let ledger = probe_set(
        "marks",
        &[
            "main.journal",
            "declares.journal",
            "sibling.journal",
            "grandchild.journal",
        ],
    );
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        [
            "parent before | assets:box EUR 1.000",
            "grandchild | assets:box EUR 1000",
            "sibling | assets:box EUR 1000",
            "parent after | assets:box EUR 1000",
            "another commodity | assets:box USD 1.000",
        ]
    );
    for (files, expected) in [
        (
            ["up.journal", "only-mark.journal"],
            vec![
                "before | assets:box EUR 1.000",
                "after | assets:box EUR 1000",
            ],
        ),
        (
            ["up-format.journal", "format-mark.journal"],
            vec!["after format line | assets:box EUR 1000"],
        ),
    ] {
        assert_eq!(first_postings(&probe_set("marks", &files)), expected);
    }
}

#[test]
fn a_commodity_directive_without_a_sample_clears_the_mark_across_files() {
    let ledger = probe_set(
        "marks",
        &["cleared.journal", "clears.journal", "only-mark.journal"],
    );
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        [
            "declared | assets:box EUR 1000",
            "cleared by a child | assets:box EUR 1.000",
            "declared again | assets:box EUR 1000",
            "cleared by the second visit | assets:box EUR 1.000",
            "declared by another child | assets:box EUR 1000",
            "cleared by the parent | assets:box EUR 1.000",
        ]
    );
}

/// `main` with `c.journal` holding `child`, and what else is given.
fn with_child(main: &str, child: &str, others: &[(&str, &str)]) -> Ledger {
    let mut files = vec![("main.journal", main), ("c.journal", child)];
    files.extend_from_slice(others);
    set(&files)
}

const TWICE: &str = "include c.journal\ncommodity 1.000,00 EUR\ninclude c.journal\n";
const REFUSED_AT_1: [&str; 1] = ["c.journal:1 parse-error"];

#[test]
fn a_sample_is_read_again_with_the_marks_in_force_when_its_file_is_included_again() {
    let inline = "commodity 1000.00 EUR\n";
    assert_eq!(found(&with_child(TWICE, inline, &[])), REFUSED_AT_1);
    let format = "commodity EUR\n  format 1000.00 EUR\n";
    assert_eq!(
        found(&with_child(TWICE, format, &[])),
        ["c.journal:2 parse-error"]
    );
    assert_eq!(
        found(&with_child(TWICE, "D 1000.00 EUR\n", &[])),
        REFUSED_AT_1
    );
    // `decimal-mark` and the parent's `D` are as much in force.
    for between in ["decimal-mark ,\n", "D 1.000,00 USD\n"] {
        let main = format!("include c.journal\n{between}include c.journal\n");
        let ledger = with_child(&main, "D 1000.00 EUR\n", &[]);
        assert_eq!(found(&ledger), REFUSED_AT_1, "{between}");
    }
    // Two separators, and a mark that agrees, are read as before.
    let grouped = "commodity 1,000.00 EUR\n";
    assert_eq!(found(&with_child(TWICE, grouped, &[])), NONE);
    let same = "include c.journal\ncommodity 1,000.00 EUR\ninclude c.journal\n";
    assert_eq!(found(&with_child(same, inline, &[])), NONE);
}

#[test]
fn the_lines_of_a_file_read_again_change_the_marks_for_its_next_sample() {
    let twice = "include c.journal\ninclude c.journal\n";
    // Its own first line clears the comma before the sample is read.
    let cleared = "commodity EUR\ncommodity 1000.00 EUR\n";
    assert_eq!(found(&with_child(TWICE, cleared, &[])), NONE);
    // Its own last line leaves the comma for the first one, the second time.
    let two = "commodity 1000.00 EUR\ncommodity 1.000,00 EUR\n";
    assert_eq!(found(&with_child(twice, two, &[])), REFUSED_AT_1);
    // `decimal-mark` of the file hides what the parent holds, and ends with it.
    let pointed = "decimal-mark .\ncommodity 1000.00 EUR\n";
    assert_eq!(found(&with_child(TWICE, pointed, &[])), NONE);
    // Its `D` does not: the commodity mark left by the first reading comes first.
    let defaulted = "D 1.000,00 USD\ncommodity 1000.00 EUR\n";
    assert_eq!(
        found(&with_child(twice, defaulted, &[])),
        ["c.journal:2 parse-error"]
    );
}

#[test]
fn a_file_included_again_through_another_file_has_its_samples_read_again() {
    let child = "commodity 1000.00 EUR\n";
    let inner = ("d.journal", "include c.journal\n");
    let nested = "include d.journal\ncommodity 1.000,00 EUR\ninclude d.journal\n";
    assert_eq!(found(&with_child(nested, child, &[inner])), REFUSED_AT_1);
    let siblings = "include d.journal\ninclude e.journal\n";
    let e = ("e.journal", "commodity 1.000,00 EUR\ninclude c.journal\n");
    assert_eq!(
        found(&with_child(siblings, child, &[inner, e])),
        REFUSED_AT_1
    );
    // The sample stands in the middle file, after the include that changes the marks.
    let middle = ("d.journal", "include c.journal\ncommodity 1000.00 EUR\n");
    let ledger = with_child(nested, "commodity EUR\n", &[middle]);
    assert_eq!(found(&ledger), NONE);
}

#[test]
fn a_start_that_names_a_file_of_an_earlier_start_reads_its_samples_with_its_own_marks() {
    let shared = ("c.journal", "commodity 1000.00 EUR\n");
    let ledger = set(&[
        ("a.journal", "include c.journal\n"),
        ("b.journal", "commodity 1.000,00 EUR\ninclude c.journal\n"),
        shared,
    ]);
    assert_eq!(found(&ledger), REFUSED_AT_1);
    // The marks of the first start do not reach the second.
    let ledger = set(&[
        ("a.journal", "commodity 1,000.00 EUR\ninclude c.journal\n"),
        ("b.journal", "include c.journal\n"),
        shared,
    ]);
    assert_eq!(found(&ledger), NONE);
}

#[test]
fn a_sample_refused_on_a_repeated_include_is_reported_once() {
    let main = format!("{TWICE}include c.journal\n");
    let ledger = with_child(&main, "commodity 1000.00 EUR\n", &[]);
    assert_eq!(found(&ledger), REFUSED_AT_1);
}

#[test]
fn files_that_include_each_other_many_times_are_judged_at_once() {
    // f0 includes f1 twice, f1 includes f2 twice, and so on: 2^40 readings.
    let levels = 40;
    for sample in ["", "commodity 1000.00 EUR\n", "D 1000.00 EUR\n"] {
        let files: Vec<(String, String)> = (0..=levels)
            .map(|i| {
                let content = if i < levels {
                    format!("include f{}.journal\n", i + 1).repeat(2)
                } else {
                    sample.to_string()
                };
                (format!("f{i}.journal"), content)
            })
            .collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(n, c)| (n.as_str(), c.as_str()))
            .collect();
        assert_eq!(found(&set(&files)), NONE, "{sample}");
    }
}

#[test]
fn default_commodity_and_decimal_mark_of_a_child_do_not_stay() {
    let ledger = probe_set(
        "marks",
        &[
            "restored.journal",
            "own-default.journal",
            "own-mark.journal",
        ],
    );
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        [
            "under child D | assets:box EUR 1000",
            "under child decimal-mark | assets:box EUR 1000",
            "after | assets:box EUR 1.000",
        ]
    );
}

#[test]
fn naming_a_read_file_again_applies_its_marks_again() {
    let ledger = probe_set("marks", &["again.journal", "only-mark.journal"]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(
        first_postings(&ledger),
        [
            "between | assets:box EUR 1.000",
            "after second read | assets:box EUR 1000",
        ]
    );
}

#[test]
fn two_starts_that_share_an_accounts_file_both_get_what_it_declares() {
    // Mark and conversion account come through a file the shared one includes.
    let start = "include shared.journal\n\
                 2026-05-02 swap\n    equity:x  -11 USD\n    equity:x  10 EUR\n    \
                 assets:dollars  11 USD @@ 10 EUR\n    assets:euros  -10 EUR\n\
                 2026-05-03 big\n    assets:box  1.250 EUR\n    income\n";
    let ledger = set(&[
        ("2025.journal", start),
        ("2026.journal", start),
        ("shared.journal", "include nested.journal\n"),
        (
            "nested.journal",
            "commodity 1.000,00 EUR\naccount equity:x  ; type: V\nP 2026-01-01 USD 2 EUR\n",
        ),
    ]);
    assert_eq!(found(&ledger), NONE);
    assert_eq!(ledger.prices().len(), 1);
    let boxes: Vec<&str> = ledger
        .postings()
        .iter()
        .filter(|p| p.account == "assets:box")
        .map(|p| p.number.as_str())
        .collect();
    assert_eq!(boxes, ["1250", "1250"]);
}

// ───────────── conversion accounts ─────────────

#[test]
fn a_conversion_declaration_covers_the_whole_tree_before_and_after() {
    // The first is a single file: the declaration below the transaction.
    for files in [
        &["later-line.journal"][..],
        &["from-child.journal", "declare.journal"],
        &["to-child.journal", "swap.journal"],
        &["siblings.journal", "swap.journal", "declare.journal"],
    ] {
        assert_eq!(found(&probe_set("account-types", files)), NONE, "{files:?}");
    }
    for files in [
        &["default-replaced.journal", "declare.journal"][..],
        // Two starts: the declaration does not cross between them.
        &["declare.journal", "swap.journal"],
    ] {
        let ledger = probe_set("account-types", files);
        assert_eq!(ledger.check().len(), 1, "{files:?}");
        assert_eq!(ledger.check()[0].code, "unbalanced-transaction");
    }
}

// ───────────── prices, balances ─────────────

#[test]
fn prices_are_those_of_the_whole_tree_in_the_order_read() {
    for (files, expected) in [
        (
            ["order.journal", "second.journal"],
            vec!["2026-05-01 ACME 1 EUR", "2026-05-01 ACME 2 EUR"],
        ),
        (
            ["order-back.journal", "second.journal"],
            vec!["2026-05-01 ACME 2 EUR", "2026-05-01 ACME 1 EUR"],
        ),
        (
            ["scope.journal", "own-scope.journal"],
            vec!["2031-04-10 ACME 3 EUR", "2032-04-08 ACME 2.00 USD"],
        ),
        (
            ["inherit.journal", "inherited.journal"],
            vec!["2031-04-09 ACME 1000.00 EUR"],
        ),
        (
            ["mark.journal", "only-mark.journal"],
            vec!["2026-05-01 ACME 1000 EUR"],
        ),
    ] {
        let ledger = probe_set("prices", &files);
        let lines: Vec<String> = ledger
            .prices()
            .iter()
            .map(|p| {
                format!(
                    "{} {} {} {}",
                    p.date, p.commodity, p.rate.quantity, p.rate.commodity
                )
            })
            .collect();
        assert_eq!(lines, expected, "{files:?}");
    }
}

#[test]
fn balances_run_over_the_whole_tree() {
    for files in [
        ["ties.journal", "ties-child.journal"],
        ["assign.journal", "set.journal"],
        ["posting-date.journal", "moved.journal"],
    ] {
        assert_eq!(found(&probe_set("balances", &files)), NONE, "{files:?}");
    }
    let assigned = probe_set("balances", &["assign.journal", "set.journal"]);
    assert_eq!(
        first_postings(&assigned)[1],
        "child sets the balance | assets:jar EUR 9"
    );
    let wrong = probe_set("balances", &["ties-wrong.journal", "ties-child.journal"]);
    assert_eq!(found(&wrong), ["ties-wrong.journal:2 assertion-failed"]);
}

#[test]
fn a_conversion_account_covers_its_subaccounts_and_nothing_beside_them() {
    // A swap balances only when `equity:x` here is a conversion account.
    let swap = |account: &str| {
        format!(
            "account equity:x  ; type: V\n2026-01-01 swap\n    {account}  -11 USD\n    \
             {account}  10 EUR\n    a  11 USD @@ 10 EUR\n    b  -10 EUR\n"
        )
    };
    for (account, balances) in [
        ("equity:x", true),
        ("equity:x:y", true),
        ("equity:x:y:z", true),
        ("equity:x::y", true),
        ("equity:x:", true),
        ("equity:xy", false),
        ("equity", false),
        ("Equity:x", false),
        ("top:equity:x", false),
    ] {
        let ledger = set(&[("main.journal", &swap(account))]);
        assert_eq!(found(&ledger).is_empty(), balances, "{account}");
    }
}
