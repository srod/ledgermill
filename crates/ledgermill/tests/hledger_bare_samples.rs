//! A number sample written with no commodity symbol, while a `D` is in force
//! (spec/hledger/directives-numbers.md, "Samples without a symbol"). Expected values are hledger
//! 1.52.4's.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{SourceFile, load};
use support::*;

/// `COMMODITY QUANTITY` of each transaction's first posting, or `FILE:LINE` of each error.
fn read(files: &[(&str, &str)]) -> Vec<String> {
    let files: Vec<SourceFile> = files.iter().map(|(n, c)| file(n, c)).collect();
    let ledger = load(&files);
    let errors: Vec<String> = ledger
        .check()
        .iter()
        .map(|f| format!("{}:{}", f.file, f.line))
        .collect();
    if !errors.is_empty() {
        return errors;
    }
    ledger
        .transactions()
        .iter()
        .map(|t| {
            let a = &t.postings[0].amounts[0];
            format!("{} {}", a.commodity, a.quantity)
        })
        .collect()
}

fn one(journal: &str) -> Vec<String> {
    read(&[("m.journal", journal)])
}

fn posting(amount: &str) -> String {
    format!("\n2026-01-01 t\n    a  {amount}\n    b\n")
}

#[test]
fn a_sample_without_a_symbol_takes_the_commodity_and_the_mark_of_d() {
    let thousand = posting("1,000");
    let written = posting("1,000 $");
    // A `D` stays what it was, whatever the sample's own notation.
    assert_eq!(
        one(&format!("D 1.000,00 $\nD 1,000.00\n{thousand}")),
        ["$ 1.000"]
    );
    assert_eq!(one(&format!("D 1.00 $\nD 1.000,00\n{written}")), ["$ 1000"]);
    // A `commodity` line declares D's mark for D's commodity.
    let reset = format!("D 1.000,00 $\ncommodity 1000\nD 1,000.00 X\n{written}");
    assert_eq!(one(&reset), ["$ 1.000"]);
    // D's commodity may be the empty one.
    assert_eq!(
        one(&format!("D 1.00\ncommodity 1000\n{thousand}")),
        [" 1000"]
    );
    assert_eq!(one("D 1.00 $\ncommodity $\n  format 1000\n"), [""; 0]);
}

#[test]
fn a_sample_without_a_symbol_still_needs_a_number_and_the_right_commodity() {
    assert_eq!(
        one("D 1.00 $\ncommodity \"\"\n  format 1000\n"),
        ["m.journal:3"]
    );
    // A written empty symbol is the empty commodity, not D's.
    assert_eq!(one("D 1.00 $\ncommodity 1000 \"\"\n"), ["m.journal:2"]);
    // The number is read with the mark in force: here `.` groups digits.
    assert_eq!(one("D 1.000,00 $\nD 1.5E+3\n"), ["m.journal:2"]);
}

#[test]
fn a_bare_price_has_the_places_of_the_longest_d_without_a_symbol() {
    for journal in ["D 1.000000 $\nD 1000.0\n", "D 1.000000 $\nD 1000\n"] {
        let journal = format!("{journal}P 2026-01-01 A 2\n");
        let ledger = load(&[file("m.journal", &journal)]);
        assert_eq!(ledger.prices()[0].rate.quantity, "2.000000", "{journal}");
    }
}

const I: &str = "include c.journal\n";

fn with_child(main: &str, child: &str) -> Vec<String> {
    read(&[("m.journal", main), ("c.journal", child)])
}

#[test]
fn a_file_read_again_gives_its_bare_samples_the_d_then_in_force() {
    let second = format!("{I}D 1.00 $\n{I}");
    assert_eq!(with_child(&second, "D 1000,00\n"), [""; 0]);
    assert_eq!(
        with_child(&second, "commodity \"\"\ncommodity 1000,00\n"),
        [""; 0]
    );
    assert_eq!(
        with_child(&second, "commodity \"\"\n  format 1000,00\n"),
        ["c.journal:2"]
    );
    // With no `D` it needs its own mark again.
    let starts = [
        ("a.journal", "D 1.00 $\ninclude c.journal\n"),
        ("b.journal", I),
        ("c.journal", "D 1000\n"),
    ];
    assert_eq!(read(&starts), ["c.journal:1"]);
    // The block's commodity must now be D's.
    let other = format!("D 1.00 $\n{I}D 1.00 E\n{I}");
    assert_eq!(
        with_child(&other, "commodity $\n  format 1000\n"),
        ["c.journal:2"]
    );
}

#[test]
fn a_file_read_again_leaves_the_marks_its_bare_samples_now_give() {
    let observe = format!("D 1,000.00 X\n{}", posting("1,000 $"));
    let twice = format!("D 1.00 $\n{I}D 1.000,00 $\n{I}{observe}");
    assert_eq!(with_child(&twice, "commodity 1000\n"), ["$ 1.000"]);
    let block = format!(
        "D 1.000,00 $\n{I}D 1,000.00 $\n{I}D 1.000,00 X\n{}",
        posting("1,000 $")
    );
    assert_eq!(
        with_child(&block, "commodity $\n  format 1000\n"),
        ["$ 1000"]
    );
    // Through another file, and through two of them.
    let nested = format!("D 1.00 $\ninclude d.journal\nD 1.000,00 $\ninclude d.journal\n{observe}");
    let files = [
        ("m.journal", nested.as_str()),
        ("d.journal", I),
        ("c.journal", "commodity 1000\n"),
    ];
    assert_eq!(read(&files), ["$ 1.000"]);
    let siblings = format!("include d.journal\ninclude e.journal\n{observe}");
    let files = [
        ("m.journal", siblings.as_str()),
        ("d.journal", "D 1.00 $\ninclude c.journal\n"),
        ("e.journal", "D 1.000,00 $\ninclude c.journal\n"),
        ("c.journal", "commodity 1000\n"),
    ];
    assert_eq!(read(&files), ["$ 1.000"]);
    // A second start.
    let shown = format!("D 1.00 $\n{I}{}", posting("1,000 $"));
    let starts = [
        ("a.journal", I),
        ("b.journal", shown.as_str()),
        ("c.journal", "commodity 1000.00\n"),
    ];
    assert_eq!(read(&starts), ["$ 1000"]);
}

#[test]
fn files_with_bare_samples_that_include_each_other_twice_are_bounded() {
    let chain = |depth: usize| {
        let mut files: Vec<(String, String)> = (0..depth)
            .map(|i| {
                let next = format!("include {}.journal\n", i + 1).repeat(2);
                let head = if i == 0 { "D 1.00 $\n" } else { "" };
                (format!("{i}.journal"), format!("{head}{next}"))
            })
            .collect();
        files.push((format!("{depth}.journal"), "commodity 1000\n".into()));
        files
    };
    let found = |depth: usize| {
        let files: Vec<SourceFile> = chain(depth).iter().map(|(n, c)| file(n, c)).collect();
        load(&files)
            .check()
            .first()
            .map(|f| f.details["construct"].as_str().unwrap_or("").to_string())
    };
    assert_eq!(found(6), None);
    assert_eq!(found(40).as_deref(), Some("include-limit"));
}
