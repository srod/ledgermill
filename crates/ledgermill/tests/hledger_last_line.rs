//! The last line of a file that has no newline after it (spec/hledger/source-lines.md). Each
//! verdict is hledger's for the probe of the same name under spec/hledger/probes.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{format, load};
use std::path::PathBuf;
use support::*;

fn probe(name: &str) -> String {
    read(&format!("last-line-{name}.journal"))
}

fn read(name: &str) -> String {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../spec/hledger/probes",
        name,
    ]
    .iter()
    .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `(file, line)` of each error.
fn errors(files: &[(&str, &str)]) -> Vec<(String, u32)> {
    let files: Vec<_> = files.iter().map(|(name, text)| file(name, text)).collect();
    load(&files)
        .check()
        .iter()
        .filter(|f| f.code != "ignored-syntax")
        .map(|f| (f.file.clone(), f.line))
        .collect()
}

fn error_lines(content: &str) -> Vec<u32> {
    errors(&[("m.journal", content)])
        .into_iter()
        .map(|(_, line)| line)
        .collect()
}

fn assert_refused_at(cases: &[(&str, u32)]) {
    for &(name, line) in cases {
        let content = probe(name);
        assert_eq!(error_lines(&content), [line], "{name}");
        assert_eq!(
            error_lines(&format!("{content}\n")),
            [0_u32; 0],
            "{name} with a newline"
        );
    }
}

#[test]
fn a_comment_block_needs_a_newline_at_the_end_of_the_file() {
    assert_refused_at(&[
        ("comment-word", 1),
        ("comment-open", 2),
        ("comment-end", 2),
        ("comment-end-blanks", 2),
    ]);
    assert_eq!(error_lines(&probe("comment-open-newline")), [0_u32; 0]);
    // A line of blanks inside the block, and one glued to the word.
    assert_eq!(error_lines("comment\nx\n\t"), [3]);
    assert_eq!(error_lines("account a\ncomment\r"), [2]);
    // A line refused for what it says is reported once.
    assert_eq!(error_lines("comment\nend comment x"), [2]);
    assert_eq!(error_lines("end tag x"), [1]);
    assert_eq!(error_lines("apply account x  ; c"), [1]);
}

#[test]
fn some_directives_need_a_newline_after_them() {
    assert_refused_at(&[
        ("apply-account", 1),
        ("apply-account-comment", 1),
        ("end-tag", 1),
        ("end-apply-tag-tab", 1),
        ("end-apply-tag-nbsp", 1),
    ]);
    assert_eq!(error_lines(&probe("end-apply-tag")), [0_u32; 0]);
}

#[test]
fn some_directives_need_a_newline_after_trailing_blanks() {
    assert_refused_at(&[
        ("year-blanks", 1),
        ("year-cr", 1),
        ("apply-year-blank", 1),
        ("end-aliases-blank", 1),
        ("end-apply-account-blank", 2),
    ]);
    assert_eq!(error_lines(&probe("year-comment")), [0_u32; 0]);
    for accepted in [
        "Y 2026",
        "Y2026",
        "year 2026",
        "apply year 2026",
        "end aliases",
        "apply account x\nend apply account",
        "Y 2026  ; c",
        "end aliases ; c ",
        "apply account x\nend apply account ; c ",
    ] {
        assert_eq!(error_lines(accepted), [0_u32; 0], "{accepted:?}");
    }
}

#[test]
fn apply_account_takes_no_blank_after_the_name() {
    for blank in [" ", "\t", "\u{a0}", "\u{b}", "  "] {
        for name in ["x", "x y", "x ; c", "x ;"] {
            let content = format!("apply account {name}{blank}\n");
            assert_eq!(error_lines(&content), [1], "{content:?}");
        }
    }
    // A `;` after one blank is part of the name, and the end of a CRLF line is no blank.
    for accepted in [
        "apply account x\n",
        "apply account  x y ; c\n",
        "apply account x\r\n",
    ] {
        assert_eq!(error_lines(accepted), [0_u32; 0], "{accepted:?}");
    }
}

#[test]
fn a_year_or_an_end_directive_takes_any_comment() {
    let after_year = "\n10-01 t\n    (a)  1\n";
    for head in [
        "Y 2026",
        "Y2026",
        "year 2026",
        "year2026",
        "apply year 2026",
        "end aliases",
        "apply account x\nend apply account",
    ] {
        for comment in [" # c", " * c", "#", "* c", "\u{a0}# c"] {
            for end in ["", "\n", " ", "\r"] {
                let content = format!("{head}{comment}{end}");
                assert_eq!(error_lines(&content), [0_u32; 0], "{content:?}");
            }
            if head.contains("ear") || head.starts_with('Y') {
                let content = format!("{head}{comment}\n{after_year}");
                let dated = load(&[file("m.journal", &content)]);
                assert_eq!(
                    dated.transactions()[0].date.to_string(),
                    "2026-10-01",
                    "{content:?}"
                );
            }
        }
    }
    // The comment does not stand in for the year, nor excuse other text.
    for refused in ["Y # c", "Y 2026 x # c", "end aliases x # c"] {
        assert_eq!(error_lines(&format!("{refused}\n")), [1], "{refused:?}");
    }
}

#[test]
fn an_included_file_follows_the_rule_for_its_own_last_line() {
    for (kind, line) in [("comment", 2), ("year", 1)] {
        let main = read(&format!("last-line-includes/{kind}-main.journal"));
        let child_name = format!("{kind}-child.journal");
        let child = read(&format!("last-line-includes/{child_name}"));
        assert_eq!(
            errors(&[("m.journal", &main), (&child_name, &child)]),
            [(child_name.clone(), line)]
        );
    }
}

#[test]
fn only_plain_end_apply_tag_takes_text_after_it() {
    assert_eq!(error_lines(&probe("end-apply-tag-tab-text")), [1]);
    assert_eq!(error_lines("end apply tag x\n"), [0_u32; 0]);
    assert_eq!(error_lines("end apply\ttag \n"), [0_u32; 0]);
}

#[test]
fn a_carriage_return_with_no_newline_is_part_of_a_commodity_symbol() {
    assert_eq!(error_lines(&probe("format-cr")), [2]);
    for (name, commodity) in [("symbol-cr", "EUR\r"), ("left-symbol-cr", "EUR")] {
        let amounts = amounts("m.journal", &probe(name));
        assert_eq!(amounts[0][1][0][1], commodity, "{name}");
    }
    for accepted in [
        probe("account-cr").as_str(),
        "2026-01-01 t\r",
        "2026-01-01 t\n    (a)\r",
        "2026-01-01 t\n    (a)  1\r",
        "commodity 1.00 EUR\r",
        "D 1.00 EUR\r",
        "P 2026-01-01 A 1 EUR\r",
        "alias a=b\r",
        "comment\nend comment\n; c\r",
    ] {
        assert_eq!(error_lines(accepted), [0_u32; 0], "{accepted:?}");
    }
    // Before a newline it belongs to the line end, and twice it is still refused.
    assert_eq!(error_lines("account a\r\r\n"), [1]);
}

#[test]
fn a_commodity_directive_keeps_the_blanks_of_its_symbol() {
    // Only a space or a tab ends a symbol, so neither of these is about `EUR`.
    let read = |mark: &str, child: &str| {
        let main = format!(
            "commodity {mark} EUR\ninclude c.journal\n\n\
             2026-01-01 t\n    a  1,000 EUR\n    b\n"
        );
        let files = [file("m.journal", &main), file("c.journal", child)];
        load(&files).transactions()[0].postings[0].amounts[0]
            .quantity
            .to_string()
    };
    for end in ["\r", "\u{a0}\n", "\u{b}", "\u{3000}\n"] {
        let cleared = format!("commodity EUR{end}");
        assert_eq!(read("1,000.00", &cleared), "1000", "{end:?}");
        let sample = format!("commodity 1,000.00 EUR{end}");
        assert_eq!(read("1.000,00", &sample), "1.000", "{end:?}");
    }
    // After a space they are only blanks.
    assert_eq!(read("1,000.00", "commodity EUR \u{a0}\n"), "1.000");
    assert_eq!(
        error_lines("commodity EUR\u{b}\n  format 1.000,00 EUR\n"),
        [2]
    );
}

#[test]
fn format_keeps_an_accepted_last_line_accepted() {
    for content in [
        "comment\nend comment\n",
        "2026-01-01 t\n  (a)  1 EUR\r",
        "2026-01-01 t\n  a  1 EUR\n  b\r",
        "apply account x\n2026-01-01 t\n  (a)  1\nend apply account",
    ] {
        let formatted = format(&file("m.journal", content));
        assert_eq!(error_lines(&formatted), error_lines(content), "{content:?}");
    }
}
