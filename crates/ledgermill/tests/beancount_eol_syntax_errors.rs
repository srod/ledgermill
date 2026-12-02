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
    findings("f.beancount", &probe(name))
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
