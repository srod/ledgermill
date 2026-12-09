//! Tags and links on an indented line of their own (spec/beancount/indented-tags.md). ledgermill lists
//! no tags, so what it reads shows in `plugin "beancount.plugins.noduplicates"`, which compares them,
//! and in the errors a misplaced line gives. Every journal is a probe of the spec.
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

/// `[line, code]` of every error finding, in the order reported.
fn errors(journal: &str) -> Value {
    Value::Array(
        findings("p.beancount", journal)
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["severity"] == json!("error"))
            .map(|f| json!([f["line"], f["code"]]))
            .collect(),
    )
}

/// `[line, "parse-error"]` for each line given.
fn syntax_errors(lines: &[u32]) -> Value {
    Value::Array(
        lines
            .iter()
            .map(|line| json!([line, "parse-error"]))
            .collect(),
    )
}

#[test]
fn a_tag_line_before_the_first_posting_gives_the_tags_of_the_header_in_every_layout() {
    // Ten pairs: `#a #b ^l` on the header against a line of all three, a tag or a tag and a link on
    // the line and the rest on the header, two or three lines, a comment after the tags or after the
    // first, metadata between two lines, a comment line before. Each second copy is the first.
    let pairs = [
        (16, 12),
        (26, 22),
        (36, 32),
        (46, 42),
        (57, 53),
        (68, 64),
        (80, 76),
        (90, 86),
        (101, 97),
        (113, 109),
    ];
    let expected = pairs
        .iter()
        .map(|(line, previous)| json!([line, "Transaction", previous]))
        .collect();
    assert_eq!(
        duplicates(&probe("indented-tags-layouts")),
        Value::Array(expected)
    );
}

#[test]
fn tags_of_a_line_header_and_pushtag_are_one_set_and_a_difference_is_a_difference() {
    // Plain against `#x` (9, 13), `#x` against `#y` (39, 44) and no link against a link (59, 63)
    // differ; line 98 is `#y #x #y` on three tokens.
    assert_eq!(
        duplicates(&probe("indented-tags-noduplicates")),
        json!([
            [23, "Transaction", 19],
            [33, "Transaction", 29],
            [54, "Transaction", 50],
            [75, "Transaction", 69],
            [88, "Transaction", 83],
            [98, "Transaction", 94]
        ])
    );
}

#[test]
fn a_tag_line_is_no_error_before_the_first_posting_wherever_it_stands_and_whatever_it_holds() {
    for name in ["indented-tags", "indented-tags-pushtag"] {
        let journal = probe(name);
        assert_eq!(errors(&journal), json!([]), "{name}");
    }
    // Twenty transactions, all read.
    let journal = probe("indented-tags");
    assert_eq!(
        load(&[file("p.beancount", &journal)]).transactions().len(),
        20
    );
}

#[test]
fn a_tag_line_after_the_first_posting_is_an_error_on_the_header_and_the_transaction_stays() {
    let journal = probe("indented-tags-after-posting");
    // One error per late line, on the header; two on the header of the last transaction.
    assert_eq!(
        errors(&journal),
        syntax_errors(&[8, 13, 18, 23, 29, 35, 41, 47, 52, 52])
    );
    let loaded = load(&[file("p.beancount", &journal)]);
    let kept: Vec<u32> = loaded
        .transactions()
        .iter()
        .map(|t| t.source.line)
        .collect();
    assert_eq!(kept, [8, 13, 18, 23, 29, 35, 41, 47, 52]);
    for t in loaded.transactions() {
        assert_eq!(t.postings.len(), 2, "line {}", t.source.line);
    }
}

#[test]
fn the_late_tags_are_dropped_so_the_copy_is_still_the_same_entry() {
    // The two tag errors come out first, then the two duplicates.
    assert_eq!(
        findings(
            "p.beancount",
            &probe("indented-tags-noduplicates-after-posting")
        )
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["line"], f["code"]]))
        .collect::<Vec<_>>(),
        [
            json!([13, "parse-error"]),
            json!([22, "parse-error"]),
            json!([13, "duplicate-entry"]),
            json!([22, "duplicate-entry"]),
        ]
    );
}

#[test]
fn a_tag_line_under_any_other_directive_is_a_syntax_error_on_that_line() {
    // Thirteen lines, each under a directive that takes none; the transaction at the end is read.
    assert_eq!(
        errors(&probe("indented-tags-directives")),
        syntax_errors(&[7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27, 29, 31])
    );
}

#[test]
fn a_line_with_more_than_tags_and_a_tag_line_after_a_blank_line_are_syntax_errors() {
    assert_eq!(
        errors(&probe("indented-tags-bad-line")),
        syntax_errors(&[8, 13, 18, 23, 27])
    );
    assert_eq!(
        errors(&probe("indented-tags-stray")),
        syntax_errors(&[12, 18, 24, 29])
    );
}

#[test]
fn a_syntax_error_in_the_entry_keeps_the_misplaced_tag_line_quiet() {
    // The reference drops the entry at its first syntax error and says nothing of what follows.
    assert_eq!(
        errors(&probe("indented-tags-quiet")),
        syntax_errors(&[7, 14, 19, 24])
    );
}

#[test]
fn a_compound_token_on_a_tag_line_is_cut_at_every_inner_hash_and_caret() {
    // Nine pairs read as equal, the tenth (line 84, one tag fewer) not; the names with `/` are no
    // arithmetic.
    let pairs = [
        (14, 10),
        (24, 20),
        (34, 30),
        (44, 40),
        (54, 50),
        (64, 60),
        (74, 70),
        (94, 90),
        (105, 101),
    ];
    let expected = pairs
        .iter()
        .map(|(line, previous)| json!([line, "Transaction", previous]))
        .collect();
    assert_eq!(
        duplicates(&probe("indented-tags-compound")),
        Value::Array(expected)
    );
}

#[test]
fn a_compound_or_slashed_tag_line_after_the_first_posting_is_one_error_on_the_header() {
    let journal = probe("indented-tags-compound-late");
    assert_eq!(errors(&journal), syntax_errors(&[7, 12, 17, 22]));
    let loaded = load(&[file("p.beancount", &journal)]);
    assert_eq!(loaded.transactions().len(), 4);
}

#[test]
fn a_name_outside_ascii_or_an_empty_one_in_a_compound_token_is_a_syntax_error_on_the_line() {
    assert_eq!(
        errors(&probe("indented-tags-bad-names")),
        syntax_errors(&[9, 14, 19, 24, 29, 34, 39, 44])
    );
}
