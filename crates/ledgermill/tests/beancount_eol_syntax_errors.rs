//! A directive cut short before its string, account or amount is reported by `bean-check` on the
//! line after it when a newline follows (`unexpected EOL`), and on its own line at the end of a
//! file with no final newline (`unexpected end of file`); any other unexpected token stays on its
//! own line (spec/beancount/check-errors.md, "Syntax"). Every expected line below was confirmed
//! with `bean-check` on the same text.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::json;
use support::*;

/// The lines of the `parse-error` findings of a probe, in order.
fn parse_error_lines(name: &str) -> Vec<u64> {
    parse_error_lines_of(&probe(name))
}

/// The same for a text.
fn parse_error_lines_of(text: &str) -> Vec<u64> {
    findings("f.beancount", text)
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"] == "parse-error")
        .map(|f| f["line"].as_u64().unwrap())
        .collect()
}

#[test]
fn a_directive_cut_short_by_a_newline_is_reported_on_the_next_line() {
    for (name, line) in [
        ("syntax-eol-note", 5),
        ("syntax-eol-balance", 5),
        ("syntax-eol-event", 5),
        ("syntax-eol-open", 5),
        ("syntax-eol-trailing-comment", 5),
        ("syntax-eol-comment-next", 5),
        ("syntax-eol-blank-next", 5),
        ("syntax-eol-crlf", 5),
        // A bare `option` or `plugin` is a syntax error, not an unsupported option or plugin.
        ("syntax-eol-option-alone", 5),
        ("syntax-eol-plugin-alone", 5),
        // The line after the last one exists in the report even when it is empty.
        ("syntax-eol-last-line", 8),
        ("syntax-eol-last-blank-lines", 8),
    ] {
        assert_eq!(parse_error_lines(name), vec![line], "{name}");
    }
}

#[test]
fn a_directive_cut_short_by_the_end_of_the_file_is_reported_on_its_own_line() {
    for name in [
        "syntax-eof-no-newline",
        "syntax-eof-no-newline-spaces",
        "syntax-eol-comment-at-eof",
    ] {
        assert_eq!(parse_error_lines(name), vec![7], "{name}");
    }
}

#[test]
fn another_unexpected_token_is_reported_on_its_own_line() {
    assert_eq!(
        findings("f.beancount", &probe("syntax-other-token-same-line"))[0]["line"],
        json!(4)
    );
}

#[test]
fn a_directive_cut_short_is_reported_on_the_next_line_even_when_that_line_is_a_quiet_one() {
    // The next line is a lone margin character, or an indented line after an option or a pushtag:
    // the reference is quiet about those after an error, but the error it reports is the cut-short
    // directive's, and it is on that line.
    assert_eq!(
        parse_error_lines("syntax-eol-then-margin-line"),
        vec![6, 11, 16, 21]
    );
    assert_eq!(
        parse_error_lines("syntax-eol-then-indented-line"),
        vec![5, 10, 15]
    );
}

#[test]
fn a_cut_short_directive_before_a_quiet_line_is_an_error_on_a_short_file() {
    for (text, line) in [
        ("2026-01-01 open\n!\n", 2),
        ("2026-01-01 note Assets:A\n#tag\n", 2),
        ("option\n  Assets:Bank 1 EUR\n", 2),
        ("pushtag\n  Assets:Bank 1 EUR\n", 2),
    ] {
        assert_eq!(parse_error_lines_of(text), vec![line], "{text:?}");
    }
}

#[test]
fn a_third_string_after_a_string_with_a_hash_or_a_semicolon_in_it_is_not_a_syntax_error() {
    // Lines 6 and 14 are the mistake of a third string, which restarts nothing: the stray lines
    // after them (10, 18) are reported. After a tag (22) it is a syntax error, and the stray line
    // after it is quiet.
    assert_eq!(
        parse_error_lines("syntax-third-string-hash-in-string"),
        vec![6, 10, 14, 18, 22]
    );
}
