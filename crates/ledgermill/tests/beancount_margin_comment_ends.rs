//! A margin line starting with `!`, `&`, `?`, `%` or `:` and another character is a comment on
//! the first line and on a last line without a newline too, as anywhere else
//! (spec/beancount/format.md, "What ends an entry"). Every expected result below was confirmed
//! with `bean-check` on the same text, the formatter's with `bean-format`.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Ledger, format, load};
use serde_json::{Value, json};
use support::*;

const MARKS: [char; 5] = ['!', '&', '?', '%', ':'];
const PRICE: &str = "2032-01-03 price AAA 4 EUR";
const BOOK: &str = "2032-01-01 open Assets:Cash\n2032-01-01 open Equity:Float\n\
                    2032-01-02 * \"Coins\"\n  Assets:Cash  1 EUR\n  Equity:Float  -1 EUR\n\
                    2032-01-03 price AAA 4 EUR\n";

/// Comments of each shape for each mark; the odd quote must open no string.
fn comments() -> impl Iterator<Item = String> {
    MARKS.into_iter().flat_map(|c| {
        [
            format!("{c} a note"),
            format!("{c}note"),
            format!("{c} say \"hi"),
            format!("{c} include \"x.bean\""),
            format!("{c}include \"x.bean\""),
        ]
    })
}

/// The findings, the source line of each transaction, and how many prices the ledger holds.
fn findings_transaction_lines_and_price_count(content: &str) -> (Value, Vec<u32>, usize) {
    let ledger: Ledger = load(&[file("f.beancount", content)]);
    (
        serde_json::to_value(ledger.check()).unwrap(),
        ledger
            .transactions()
            .iter()
            .map(|t| t.source.line)
            .collect(),
        ledger.prices().len(),
    )
}

#[test]
fn a_comment_on_the_first_line_is_skipped() {
    for comment in comments() {
        for eol in ["\n", "\r\n"] {
            let content = format!("{comment}{eol}{}", BOOK.replace('\n', eol));
            assert_eq!(
                findings_transaction_lines_and_price_count(&content),
                (json!([]), vec![4], 1),
                "{content:?}"
            );
        }
    }
}

#[test]
fn a_comment_on_a_last_line_without_a_newline_is_skipped() {
    for comment in comments() {
        // A file that ends in `\r` alone has no newline either.
        for (eol, end) in [("\n", ""), ("\r\n", ""), ("\r\n", "\r")] {
            let content = format!("{}{comment}{end}", BOOK.replace('\n', eol));
            assert_eq!(
                findings_transaction_lines_and_price_count(&content),
                (json!([]), vec![3], 1),
                "{content:?}"
            );
        }
    }
}

#[test]
fn a_file_holding_only_a_comment_is_an_empty_ledger() {
    for comment in comments() {
        for end in ["", "\n", "\r\n", "\r"] {
            let content = format!("{comment}{end}");
            assert_eq!(
                findings_transaction_lines_and_price_count(&content),
                (json!([]), vec![], 0),
                "{content:?}"
            );
        }
    }
}

#[test]
fn a_comment_right_after_a_posting_ends_the_file_without_touching_the_transaction() {
    for comment in comments() {
        let content = format!(
            "2032-01-01 open Assets:Cash\n2032-01-04 * \"x\"\n  Assets:Cash  0 EUR\n{comment}"
        );
        assert_eq!(
            headers("f.beancount", &content),
            json!([[2, "*", "x", "", [""]]]),
            "{content:?}"
        );
        assert_eq!(findings("f.beancount", &content), json!([]), "{content:?}");
    }
}

#[test]
fn what_is_wrong_after_a_comment_on_the_first_line_is_reported_on_its_own_line() {
    for c in MARKS {
        let content = format!("{c} say \"hi\n{PRICE}\nnonsense\n");
        assert_eq!(
            short_findings("f.beancount", &content)[0][0],
            json!(3),
            "{content:?}"
        );
        let content = format!("{c} say \"hi\n2032-01-04 * \"x\"\n  Assets:Cash  0 EUR\n");
        let found = findings("f.beancount", &content);
        assert_eq!(
            (&found[0]["code"], &found[0]["line"]),
            (&json!("account-not-open"), &json!(2)),
            "{content:?}"
        );
    }
}

#[test]
fn a_lone_mark_at_either_end_and_a_byte_order_mark_are_still_parse_errors() {
    for c in MARKS {
        for (content, line) in [
            (format!("{c}\n{PRICE}\n"), 1),
            (format!("{PRICE}\n{c}"), 2),
            (format!("\u{feff}{c} a note\n{PRICE}\n"), 1),
            (format!("\u{feff}{c} a note"), 1),
        ] {
            let found = findings("f.beancount", &content);
            assert_eq!(found.as_array().unwrap().len(), 1, "{content:?}: {found}");
            assert_eq!(
                (&found[0]["code"], &found[0]["line"]),
                (&json!("parse-error"), &json!(line)),
                "{content:?}"
            );
        }
    }
}

#[test]
fn a_mark_followed_by_a_carriage_return_is_a_comment_at_either_end() {
    for c in MARKS {
        for content in [format!("{c}\r\n{PRICE}\r\n"), format!("{PRICE}\n{c}\r")] {
            assert_eq!(
                findings_transaction_lines_and_price_count(&content),
                (json!([]), vec![], 1),
                "{content:?}"
            );
        }
    }
}

#[test]
fn a_carriage_return_inside_a_margin_comment_does_not_end_it() {
    for mark in [';', '*', '#'].into_iter().chain(MARKS) {
        for rest in ["! b", "include \"x.bean\"", "2032-01-01 open Assets:Cash"] {
            let comment = format!("{mark} a\r{rest}");
            // First line, in the middle, last line without a newline.
            let content =
                format!("{comment}\n2032-01-01 open Assets:Cash\n{comment}\n{PRICE}\n{comment}");
            assert_eq!(
                findings_transaction_lines_and_price_count(&content),
                (json!([]), vec![], 1),
                "{content:?}"
            );
        }
    }
}

// The `:` case used to load as an empty ledger with no finding at all.
#[test]
fn an_odd_quote_in_a_comment_on_the_first_line_hides_no_later_error() {
    for mark in MARKS.into_iter().rev() {
        let content = format!(
            "{mark} say \"hi\n2032-01-01 open Assets:Cash\n2032-01-02 open Assets:Cash\n{PRICE}\n"
        );
        let found = findings("f.beancount", &content);
        assert_eq!(
            (&found[0]["code"], &found[0]["line"]),
            (&json!("duplicate-open"), &json!(3)),
            "{content:?}"
        );
    }
}

#[test]
fn format_aligns_the_file_and_returns_the_comments_unchanged() {
    let body = "2032-01-02 * \"x\"\n Assets:Cash  1 EUR\n Equity:Float  -1 EUR\n";
    let aligned = "2032-01-02 * \"x\"\n Assets:Cash    1 EUR\n Equity:Float  -1 EUR\n";
    for comment in comments() {
        let other = comment.replace(' ', "   ");
        let input = format!("{comment}\n{body}{other}");
        assert_eq!(
            format(&file("f.beancount", &input)),
            format!("{comment}\n{aligned}{other}"),
            "{input:?}"
        );
    }
}
