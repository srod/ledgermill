//! Blank lines and blank characters (spec/hledger/blank-lines.md): what a line of only blanks
//! does, and which characters count as blank. Probes are under spec/hledger/probes.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{format, load};
use serde_json::{Value, json};
use std::path::PathBuf;
use support::*;

fn probe(name: &str) -> String {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../spec/hledger/probes",
        &format!("{name}.journal"),
    ]
    .iter()
    .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `[line, column]` of each error.
fn errors(content: &str) -> Value {
    let ledger = load(&[file("m.journal", content)]);
    let rows: Vec<Value> = ledger
        .check()
        .iter()
        .filter(|f| f.code != "ignored-syntax")
        .map(|f| json!([f.line, f.column]))
        .collect();
    Value::Array(rows)
}

fn error_lines(content: &str) -> Vec<u32> {
    load(&[file("m.journal", content)])
        .check()
        .iter()
        .filter(|f| f.code != "ignored-syntax")
        .map(|f| f.line)
        .collect()
}

#[test]
fn a_line_of_blanks_does_not_end_the_block_of_a_directive() {
    let content = probe("blank-line-in-directive-block");
    assert_eq!(errors(&content), json!([]));
    assert_eq!(
        amounts("m.journal", &content),
        json!([[19, [["a", "EUR", "125"], ["b", "EUR", "-125"]]]])
    );
    // An empty line still ends the block, and a sample amount takes none.
    for (name, line) in [
        ("blank-line-empty-crlf-ends-block", 3),
        ("blank-line-after-sample", 3),
        ("blank-line-last-after-block", 3),
        ("blank-line-last-after-sample", 2),
    ] {
        assert_eq!(error_lines(&probe(name)), [line], "{name}");
    }
}

#[test]
fn a_last_line_of_blanks_needs_no_newline_in_a_directive_block() {
    for name in ["blank-line-last-in-block", "blank-line-last-in-block-cr"] {
        assert_eq!(errors(&probe(name)), json!([]), "{name}");
    }
}

#[test]
fn every_blank_character_indents_and_makes_a_line_blank() {
    let content = probe("blank-unicode-indent");
    assert_eq!(errors(&content), json!([]));
    assert_eq!(
        headers("m.journal", &content),
        json!([[9, "", "t", "c", ["p", ""]], [16, "", "u", "", ["", ""]]])
    );
    assert_eq!(
        error_lines(&probe("blank-unicode-line-ends-transaction")),
        [5]
    );
    assert_eq!(error_lines(&probe("blank-unicode-last-line")), [4]);
}

#[test]
fn an_assertion_column_counts_a_no_break_space_as_one() {
    assert_eq!(
        errors(&probe("blank-unicode-assertion-column")),
        json!([[2, 8]])
    );
}

#[test]
fn every_blank_character_separates_the_words_of_directives_and_periods() {
    assert_eq!(errors(&probe("blank-unicode-words")), json!([]));
    for name in [
        "blank-unicode-tag-two-words",
        "blank-unicode-tag-no-name",
        "blank-unicode-apply-account",
        "blank-unicode-period-single",
        "blank-unicode-end-apply-year",
    ] {
        assert_eq!(error_lines(&probe(name)), [1], "{name}");
    }
}

#[test]
fn an_account_type_is_read_only_from_the_comment_directly_under_the_directive() {
    // `zz` is a conversion account here, which the transaction needs to balance; the `type:`
    // tags nothing reads would be errors.
    assert_eq!(errors(&probe("account-comment-type")), json!([]));
    for (name, line) in [
        ("account-comment-ended-by-note", 5),
        ("account-comment-ended-by-blank-line", 6),
        ("account-comment-ended-by-hash", 5),
        ("account-comment-ended-by-star", 5),
        // `type: A` first, then `type: V`: only the first counts.
        ("account-comment-first-type", 4),
    ] {
        assert_eq!(error_lines(&probe(name)), [line], "{name}");
    }
}

#[test]
fn a_format_line_counts_wherever_it_is_in_the_block() {
    let content = probe("blank-line-format-after-other-lines");
    assert_eq!(
        amounts("m.journal", &content),
        json!([[9, [["a", "EUR", "125"], ["b", "EUR", "-125"]]]])
    );
}

#[test]
fn any_blank_may_follow_alias() {
    for blank in [" ", "\u{b}", "\u{c}", "\u{a0}", "\u{3000}"] {
        for rest in ["= b", "/a", "/", "/a/=c"] {
            // A later `=` does not make a plain alias of it.
            for later in ["", "alias foo = d\n"] {
                let content = format!("alias{blank}{rest}\n{later}");
                let expected: &[u32] = if rest == "/a/=c" { &[] } else { &[1] };
                assert_eq!(error_lines(&content), expected, "{content:?}");
            }
        }
        let content = format!("alias{blank}a = c\n2026-01-01 t\n    (a)  1\n");
        assert_eq!(amounts("m.journal", &content)[0][1][0][0], "c", "{blank:?}");
    }
}

#[test]
fn a_blank_inside_a_declared_account_name_is_a_space() {
    for blank in ["\t", "\u{b}", "\u{a0}", "\u{3000}"] {
        let content = format!("apply account x{blank}y\n2026-01-01 t\n    a  1\n    b\n");
        assert_eq!(
            amounts("m.journal", &content)[0][1][0][0],
            "x y:a",
            "{blank:?}"
        );
        // Only as a conversion account, which the directive declares, does it balance the swap.
        let content = format!(
            "account equity:x{blank}y  ; type: V\n\n2026-01-02 s\n    a  1 EUR\n    \
             equity:x y  -1 EUR\n    equity:x y  11 USD\n    b  -11 USD @@ 1 EUR\n"
        );
        assert_eq!(error_lines(&content), [0_u32; 0], "{blank:?}");
    }
}

#[test]
fn format_realigns_postings_indented_with_any_blank() {
    let content = "2026-01-01 t\n\u{a0}; c\n\u{a0}\u{a0}a  1\n\u{3000}\n\n2026-01-02 u\n\u{c}* assets:cash\u{a0}\u{a0}2\n\u{b}b\n";
    assert_eq!(
        format(&file("m.journal", content)),
        "2026-01-01 t\n\u{a0}; c\n    a  1\n\u{3000}\n\n2026-01-02 u\n    * assets:cash  2\n    b\n"
    );
}
