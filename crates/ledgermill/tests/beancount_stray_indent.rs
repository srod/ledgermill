//! An indented line after a blank line, or after a comment or an option at the margin, belongs to
//! no entry, and `check()` says so (spec/beancount/format.md, "What ends an entry"). Every
//! expected line below was confirmed with `bean-check` on the same text.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use serde_json::{Value, json};
use support::*;

const OPEN: &str = "2026-01-01 open Assets:Bank EUR\n";

/// The lines of the `parse-error` findings, in order.
fn parse_error_lines(content: &str) -> Vec<u64> {
    findings("f.beancount", content)
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["code"] == "parse-error")
        .map(|f| f["line"].as_u64().unwrap())
        .collect()
}

fn refused_probe(name: &str) -> String {
    probe(&format!("refused/{name}"))
}

#[test]
fn metadata_after_a_blank_line_is_a_parse_error_on_its_line() {
    let journal = refused_probe("metadata-after-blank");
    assert_eq!(
        short_findings("f.beancount", &journal),
        json!([[
            4,
            "parse-error",
            "an indented line after a blank line or a comment"
        ]])
    );
}

#[test]
fn a_posting_after_a_blank_line_a_line_of_blanks_or_a_comment_is_a_parse_error_on_its_line() {
    let journal = refused_probe("format-transaction-ends");
    let found: Vec<Value> = findings("f.beancount", &journal)
        .as_array()
        .unwrap()
        .iter()
        .map(|f| json!([f["line"], f["code"]]))
        .collect();
    // 20 is an account at the margin, which the parser reads as such.
    assert_eq!(
        found,
        vec![
            json!([7, "parse-error"]),
            json!([12, "parse-error"]),
            json!([17, "parse-error"]),
            json!([20, "parse-error"]),
        ]
    );
}

#[test]
fn an_indented_line_after_a_blank_is_stray_whatever_it_holds() {
    let cases = [
        ("a comment", format!("{OPEN}\n  ; note\n"), vec![3]),
        (
            "a tab-indented posting",
            format!("{OPEN}\n\tAssets:Bank 1 EUR\n"),
            vec![3],
        ),
        ("a colon", format!("{OPEN}\n  :foo\n"), vec![3]),
        (
            "a line of blanks first",
            format!("{OPEN}   \n  ; c\n"),
            vec![3],
        ),
        (
            "a line of tabs first",
            format!("{OPEN}\n\t\n\t; c\n"),
            vec![4],
        ),
        (
            "no final newline",
            format!("{OPEN}\n  name: \"x\""),
            vec![3],
        ),
        (
            "a comment after a posting",
            format!("{OPEN}2026-01-02 * \"x\"\n  Assets:Bank 1 EUR\n\n  ; c\n"),
            vec![5],
        ),
    ];
    for (name, journal, lines) in cases {
        assert_eq!(parse_error_lines(&journal), lines, "{name}");
    }
}

#[test]
fn an_indented_line_at_the_start_of_the_file_is_stray() {
    for (name, journal, lines) in [
        ("content", format!("  name: \"x\"\n{OPEN}"), vec![1]),
        ("a comment", format!("  ; c\n{OPEN}"), vec![1]),
        (
            "a plugin",
            format!("  plugin \"beancount.plugins.auto_accounts\"\n{OPEN}"),
            vec![1],
        ),
        (
            "an option",
            format!("  option \"title\" \"x\"\n{OPEN}"),
            vec![1],
        ),
        ("after a blank", format!("\n  name: \"x\"\n{OPEN}"), vec![2]),
        (
            "a comment after blanks",
            format!("\n\n  ; c\n{OPEN}"),
            vec![3],
        ),
        (
            "after a comment",
            format!("; top\n  name: \"x\"\n{OPEN}"),
            vec![2],
        ),
    ] {
        assert_eq!(parse_error_lines(&journal), lines, "{name}");
    }
}

/// A quote in a comment at the margin opens no string, whatever the comment starts with: the
/// stray line after the next entry is still an error.
#[test]
fn a_quote_in_a_margin_comment_opens_no_string() {
    for start in [";", "*", "!", "&", "#", "?", "%", ":"] {
        let journal = format!(
            "{OPEN}{start} \"odd quote\n2026-01-02 open Assets:Cash EUR\n\n  name: \"x\"\n"
        );
        assert_eq!(parse_error_lines(&journal), vec![5], "{start}");
    }
}

/// A known difference. bean-check reports an `Invalid token` on every line that holds one, however
/// quiet the parser is there: on a later line of a stray run, after a lone character at the margin
/// and after an entry's own syntax error. check() reports the first error of each of those
/// stretches only, because ledgermill's parser stops at it and has no lexer of its own to ask
/// (spec/beancount/format.md, "What a lexical error does"). The extra lines bean-check reports are
/// 9, 21, 22, 28 (twice), 33 (after the stray error on the same line), 41, 46, 59 and 65.
#[test]
fn a_lexical_error_on_a_later_line_is_not_reported() {
    assert_eq!(
        parse_error_lines(&probe("stray-indent-lexical-errors")),
        vec![8, 14, 20, 27, 33, 38, 45, 51, 58, 64, 69]
    );
}

/// bean-check's count restarts at any syntax error, a lexical one or a bad date too, not only at
/// a stray line: after one blank line or comment a stray line is quiet, after two it is an error
/// (cases 1 to 3), whatever kind of directive failed and wherever in its entry.
#[test]
fn a_syntax_error_quiets_a_stray_line_soon_after_it() {
    assert_eq!(
        parse_error_lines(&probe("stray-indent-after-error")),
        vec![8, 15, 22, 25, 30, 37, 44, 51, 57, 63, 70, 78, 85, 88, 92]
    );
}

/// bean-check reports these as errors of its own, after the parse, so they restart nothing: the
/// stray line after one blank line is an error (lines 11, 17, 23 and 31). Line 21 is a booking
/// method that does not exist, which ledgermill's parser rejects, and 28 a cost given twice.
#[test]
fn an_error_found_after_the_parse_does_not_quiet_a_stray_line() {
    assert_eq!(
        parse_error_lines(&probe("stray-indent-after-semantic-error")),
        vec![7, 11, 17, 21, 23, 28, 31]
    );
}

/// The error of a directive cut short is on the next line, but it counts from the directive's
/// own: one blank line or comment after it, and a stray line is quiet; two, and it is not.
#[test]
fn a_directive_cut_short_quiets_a_stray_line_soon_after_it() {
    assert_eq!(
        parse_error_lines(&probe("stray-indent-after-cut-short")),
        vec![8, 14, 16, 21, 26, 32, 39]
    );
}

#[test]
fn a_comment_at_the_margin_ends_an_entry() {
    for start in [";", "*", "!", "&", "#", "?", "%", ":"] {
        for line in [format!("{start} x"), format!("{start}x")] {
            let journal = format!("{OPEN}{line}\n  name: \"x\"\n");
            // `#x` is a tag: bean-check's error is on that line (`unexpected TAG`), and it
            // says nothing about the indented line after it.
            let expected = if line == "#x" { vec![2] } else { vec![3] };
            assert_eq!(parse_error_lines(&journal), expected, "{line}");
        }
    }
    // Alone on its line a `;` is a comment too.
    assert_eq!(
        parse_error_lines(&format!("{OPEN};\n  name: \"x\"\n")),
        vec![3]
    );
}

/// An indented `plugin` is no directive: bean-check rejects it right after an entry (as a key
/// it cannot read) and after a blank line (as a stray line).
#[test]
fn an_indented_plugin_line_is_a_parse_error() {
    assert_eq!(
        parse_error_lines(&refused_probe("plugin-indented")),
        vec![2, 6]
    );
}

#[test]
fn an_option_or_a_push_or_pop_at_the_margin_ends_an_entry() {
    for line in [
        "option \"title\" \"t\"",
        "pushtag #t",
        "poptag #t",
        "pushmeta key1: \"v\"",
        "popmeta key1:",
    ] {
        let journal = format!("{OPEN}{line}\n  name: \"x\"\n");
        assert_eq!(parse_error_lines(&journal), vec![3], "{line}");
    }
}

#[test]
fn an_indented_line_stays_in_the_entry_above_it() {
    for (name, journal) in [
        (
            "comments between postings",
            format!("{OPEN}2026-01-02 note Assets:Bank \"x\"\n  ; c\n  name: \"y\"\n  ; d\n"),
        ),
        (
            "blanks before the next entry",
            format!("{OPEN}\n   \n  \n2026-01-02 open Assets:Cash EUR\n"),
        ),
        (
            "metadata on a price",
            format!("{OPEN}2026-01-02 price EUR 1 USD\n  name: \"x\"\n"),
        ),
        (
            "a string that spans a blank line and an indented one",
            format!("{OPEN}2026-01-02 note Assets:Bank \"a\n\n  b\"\n  name: \"x\"\n"),
        ),
        (
            "a comment that holds a quote, and a margin comment before an entry",
            format!("{OPEN}; \"quote\n2026-01-02 note Assets:Bank \"x\"\n  name: \"x\"\n"),
        ),
    ] {
        assert_eq!(parse_error_lines(&journal), Vec::<u64>::new(), "{name}");
    }
}

#[test]
fn a_blank_inside_a_string_does_not_end_an_entry_but_one_after_it_does() {
    let journal = format!("{OPEN}2026-01-02 note Assets:Bank \"a ; \n\n  b\"\n\n  name: \"x\"\n");
    assert_eq!(parse_error_lines(&journal), vec![6]);
}

#[test]
fn crlf_line_endings_end_entries_too() {
    for (name, journal, lines) in [
        (
            "an empty line",
            "2026-01-01 open Assets:Bank EUR\r\n\r\n  name: \"C\"\r\n",
            vec![3],
        ),
        (
            "a line of blanks",
            "2026-01-01 open Assets:Bank EUR\r\n  \r\n  name: \"C\"\r\n",
            vec![3],
        ),
        (
            "a comment at the margin",
            "2026-01-01 open Assets:Bank EUR\r\n; c\r\n  name: \"C\"\r\n",
            vec![3],
        ),
    ] {
        assert_eq!(parse_error_lines(journal), lines, "{name}");
    }
}

/// bean-check says nothing more about stray lines until it has read a line of an entry after the
/// last one it reported, or two blank lines or margin comments: a run of them, with at most one
/// of those between, is one error.
#[test]
fn a_run_of_stray_lines_is_one_error_on_its_first_line() {
    for (name, journal, lines) in [
        (
            "consecutive",
            format!("{OPEN}\n  name: \"x\"\n  other: \"y\"\n"),
            vec![3],
        ),
        (
            "blanks and an indented comment between",
            format!("{OPEN}\n\n  name: \"x\"\n  ; c\n\n  other: \"y\"\n"),
            vec![4],
        ),
        (
            "a margin comment between",
            format!("{OPEN}; c\n\n  name: \"x\"\n; d\n  other: \"y\"\n"),
            vec![4],
        ),
        (
            "a stray posting run",
            format!("{OPEN}\n  Assets:Bank 1 EUR\n  Assets:Bank 2 EUR\n\n  Assets:Bank 3 EUR\n"),
            vec![3],
        ),
    ] {
        assert_eq!(parse_error_lines(&journal), lines, "{name}");
    }
}

/// ...and two blank lines or margin comments (of any mix) between two runs make the second one
/// count.
#[test]
fn two_blank_or_comment_lines_between_two_runs_make_the_second_an_error_too() {
    for (name, journal, lines) in [
        (
            "two blanks",
            format!("{OPEN}\n  name: \"x\"\n\n\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "two margin comments",
            format!("{OPEN}\n  name: \"x\"\n; c\n; d\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "a blank and a comment",
            format!("{OPEN}\n  name: \"x\"\n\n; d\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "two lines of blanks",
            format!("{OPEN}\n  name: \"x\"\n   \n\t\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "at the start of the file",
            format!("  name: \"x\"\n\n\n  name: \"y\"\n{OPEN}"),
            vec![1, 4],
        ),
        (
            "each run after two",
            format!("{OPEN}\n  name: \"x\"\n\n\n\n  name: \"y\"\n\n\n  name: \"z\"\n"),
            vec![3, 7, 10],
        ),
    ] {
        assert_eq!(parse_error_lines(&journal), lines, "{name}");
    }
}

/// The parser's own error on a stray posting is the same error, not a second one.
#[test]
fn a_stray_posting_after_an_indented_comment_is_not_reported_twice() {
    assert_eq!(
        parse_error_lines(&format!("{OPEN}\n  ; c\n  Assets:Bank 1 EUR\n")),
        vec![3]
    );
    assert_eq!(
        parse_error_lines(&format!("  ; c\n  name: \"x\"\n{OPEN}")),
        vec![1]
    );
}

/// `bean-check` drops a stray line whole, so it says nothing else about it: an account with an
/// unknown root there is no `invalid-account-name`, on the first line of a run or a later one.
#[test]
fn a_stray_line_has_no_other_finding_of_its_own() {
    let head = "2026-01-01 open Assets:Bank EUR\n2026-01-01 open Expenses:Food EUR\n2026-01-02 * \"x\"\n  Assets:Bank -1 EUR\n  Expenses:Food 1 EUR\n";
    for (name, tail) in [
        ("first line of a run", "\n  Foo:Account 1 EUR\n"),
        (
            "later line of a run",
            "\n  Assets:Bank 1 EUR\n  Foo:Account 1 EUR\n",
        ),
    ] {
        let found: Vec<Value> = findings("f.beancount", &format!("{head}{tail}"))
            .as_array()
            .unwrap()
            .iter()
            .map(|f| json!([f["line"], f["code"]]))
            .collect();
        assert_eq!(found, vec![json!([7, "parse-error"])], "{name}");
    }
}

/// ...and a line of an entry, or an option, between two runs makes the second one count.
#[test]
fn a_directive_between_two_runs_makes_the_second_an_error_too() {
    for (name, journal, lines) in [
        (
            "an open",
            format!("{OPEN}\n  name: \"x\"\n2026-01-02 open Assets:Cash EUR\n\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "an open with metadata",
            format!(
                "{OPEN}\n  name: \"x\"\n2026-01-02 open Assets:Cash EUR\n  name: \"z\"\n\n  name: \"y\"\n"
            ),
            vec![3, 7],
        ),
        (
            "an option",
            format!("{OPEN}\n  name: \"x\"\noption \"title\" \"t\"\n\n  name: \"y\"\n"),
            vec![3, 6],
        ),
        (
            "a pushtag and a poptag",
            format!("{OPEN}\n  name: \"x\"\npushtag #t\npoptag #t\n\n  name: \"y\"\n"),
            vec![3, 7],
        ),
        (
            "a close",
            format!("{OPEN}\n  name: \"x\"\n2026-01-02 close Assets:Bank\n\n  name: \"y\"\n"),
            vec![3, 6],
        ),
    ] {
        assert_eq!(parse_error_lines(&journal), lines, "{name}");
    }
}

/// A byte order mark makes the first line an error for bean-check (format.md), which then keeps
/// quiet about a stray line until it has read two blank lines or comments, or an entry.
#[test]
fn after_a_byte_order_mark_stray_lines_are_reported_from_the_next_entry_on() {
    let bom = "\u{feff}";
    assert_eq!(
        parse_error_lines(&format!("{bom}{OPEN}\n  name: \"C\"\n")),
        vec![1]
    );
    assert_eq!(
        parse_error_lines(&format!(
            "{bom}{OPEN}2026-01-02 open Assets:Cash EUR\n\n  name: \"C\"\n"
        )),
        vec![1, 4]
    );
    assert_eq!(
        parse_error_lines(&format!("{bom}{OPEN}  name: \"C\"\n")),
        vec![1]
    );
    assert_eq!(
        parse_error_lines(&format!("{bom}{OPEN}\n\n\n  name: \"C\"\n")),
        vec![1, 5]
    );
}

/// A lone `!`, `&`, `?`, `%` or `:` at the margin is a syntax error, as a lone `*` or `#` is; with
/// any character after it (`&x`, `?` and a tab) it is a comment.
#[test]
fn a_lone_flag_or_colon_at_the_margin_is_a_parse_error() {
    assert_eq!(
        parse_error_lines(&probe("margin-lines-lone-flag")),
        vec![2, 4, 6, 8, 10]
    );
}

/// The lone character counts like a stray line for what comes after it: an indented line right
/// after it, or after one blank line, is not reported again, and a lone character is not reported
/// right after a stray line or an earlier error of its own (bean-check on the same probe).
#[test]
fn a_lone_margin_character_counts_like_a_stray_line_for_the_errors_after_it() {
    assert_eq!(
        parse_error_lines(&probe("margin-lines-lone-char-counts")),
        vec![2, 5, 9, 12, 14, 17, 21, 24, 27, 30, 34, 37]
    );
}

#[test]
fn a_lone_character_then_a_blank_then_an_indented_line_is_one_error() {
    for lone in ["!", "&", "?", "%", ":", "*", "#"] {
        let journal = format!("{OPEN}\n{lone}\n\n  name: \"x\"\n");
        assert_eq!(parse_error_lines(&journal), vec![3], "{lone}");
    }
}

/// A carriage return after the character is a character: bean-check reads the line as a comment.
#[test]
fn a_lone_margin_character_before_a_carriage_return_is_a_comment() {
    for lone in ["!", "&", "?", "%", ":", "*", "#"] {
        let journal = format!("2026-01-01 open Assets:Bank EUR\r\n{lone}\r\n  name: \"x\"\r\n");
        assert_eq!(parse_error_lines(&journal), vec![3], "{lone}");
    }
}

/// bean-check drops a lone character's line whole, as it does a stray line: the parser's own
/// finding there (a repeated metadata key) is not reported.
#[test]
fn a_lone_margin_character_has_no_other_finding_of_its_own() {
    for lone in ["!", "*"] {
        let journal = format!("{OPEN}\n  name: \"y\"\n{lone}\n\n\n  name: \"z\"\n");
        let codes: Vec<Value> = findings("f.beancount", &journal)
            .as_array()
            .unwrap()
            .iter()
            .map(|f| json!([f["line"], f["code"]]))
            .collect();
        assert_eq!(
            codes,
            vec![json!([3, "parse-error"]), json!([7, "parse-error"])],
            "{lone}"
        );
    }
}

#[test]
fn an_expression_that_is_not_one_on_a_quiet_stray_line_is_not_reported() {
    // Line 9 starts the stray run and is the only error; the expression on line 10 is quiet, and
    // the one on the first stray line (18) adds nothing to that line's error.
    assert_eq!(
        parse_error_lines(&probe("stray-indent-silent-expression")),
        vec![9, 18]
    );
}
