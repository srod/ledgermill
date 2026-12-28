//! A final bare carriage return in Beancount input (spec/beancount/format.md).

mod support;

use serde_json::json;
use support::{beancount_rows, findings};

const NAME: &str = "opening.beancount";
const BOOK: &str = "2032-01-01 open Assets:Cash\n2032-01-01 open Equity:Start\n\
                    2032-01-02 * \"Opening\"\n  Assets:Cash 5 EUR\n  Equity:Start -5 EUR";

#[test]
fn a_final_bare_cr_keeps_the_last_posting() {
    for eol in ["\n", "\r\n"] {
        let content = format!("{}\r", BOOK.replace('\n', eol));
        assert_eq!(findings(NAME, &content), json!([]), "{content:?}");
        assert_eq!(
            beancount_rows(NAME, &content),
            json!([[
                "2032-01-02",
                "*",
                null,
                "Opening",
                3,
                [
                    ["Assets:Cash", "5", "EUR", 4, null, null],
                    ["Equity:Start", "-5", "EUR", 5, null, null]
                ]
            ]]),
            "{content:?}"
        );
    }
}
