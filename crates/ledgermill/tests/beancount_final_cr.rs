//! A final bare carriage return in Beancount input (spec/beancount/format.md).

#[expect(clippy::unwrap_used, reason = "A panic in test support fails the test")]
mod support;

use ledgermill::{Ledger, format, load};
use serde_json::json;
use support::{beancount_rows, file, findings};

const NAME: &str = "opening.beancount";
const BOOK: &str = "2032-01-01 open Assets:Cash\n2032-01-01 open Equity:Start\n\
                    2032-01-02 * \"Opening\"\n  Assets:Cash 5 EUR\n  Equity:Start -5 EUR";
const PRICE: &str = "2032-02-01 price ABC 7 EUR";

fn ending_in_cr(body: &str, eol: &str) -> String {
    format!("{}\r", body.replace('\n', eol))
}

fn finding_lines(ledger: &Ledger) -> Vec<(u32, &str)> {
    ledger
        .check()
        .iter()
        .map(|finding| (finding.line, finding.code.as_str()))
        .collect()
}

#[test]
fn a_final_bare_cr_keeps_the_last_posting() {
    for eol in ["\n", "\r\n"] {
        let content = ending_in_cr(BOOK, eol);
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

#[test]
fn a_final_bare_cr_keeps_the_ledger_when_the_last_line_is_not_a_posting() {
    let without_cr = load(&[file(NAME, BOOK)]);
    for input in ["\r", "2032-01-01 open Assets:Cash\r"] {
        assert_eq!(findings(NAME, input), json!([]), "{input:?}");
    }
    let last_open = concat!(
        "2032-01-01 open Equity:Start\n",
        "2032-01-02 * \"Opening\"\n  Assets:Cash 5 EUR\n  Equity:Start -5 EUR\n",
        "2032-01-01 open Assets:Cash",
    );
    for eol in ["\n", "\r\n"] {
        let content = ending_in_cr(last_open, eol);
        assert_eq!(findings(NAME, &content), json!([]), "{content:?}");
        for last in [
            "",
            "option \"title\" \"Opening book\"",
            "  ; audit",
            ": audit",
            "!",
            "&",
            "?",
            "%",
            ":",
            "*",
            "#",
        ] {
            let content = ending_in_cr(&format!("{BOOK}\n{last}"), eol);
            let ledger = load(&[file(NAME, &content)]);
            assert_eq!(finding_lines(&ledger), [], "{content:?}");
            assert_eq!(
                ledger.transactions(),
                without_cr.transactions(),
                "{content:?}"
            );
        }
        for (last, amount, unit) in [(PRICE, "7", "EUR"), ("2032-02-01 price ABC 1 X ", "1", "X")] {
            let content = ending_in_cr(&format!("{BOOK}\n{last}"), eol);
            let ledger = load(&[file(NAME, &content)]);
            assert_eq!(finding_lines(&ledger), [], "{content:?}");
            let prices: Vec<_> = ledger
                .prices()
                .iter()
                .map(|p| {
                    (
                        p.line,
                        p.commodity.as_str(),
                        p.rate.quantity.as_str(),
                        p.rate.commodity.as_str(),
                    )
                })
                .collect();
            assert_eq!(prices, [(6, "ABC", amount, unit)], "{content:?}");
        }
    }
}

#[test]
fn a_final_bare_cr_keeps_findings_on_their_original_lines() {
    for eol in ["\n", "\r\n"] {
        let duplicate = BOOK.replace("open Equity:Start", "open Assets:Cash");
        for (body, expected) in [
            (
                format!("{duplicate}\n{PRICE}"),
                &[(2, "duplicate-open"), (3, "account-not-open")][..],
            ),
            (
                format!("2032-01-01 note Assets:Cash 5\n{BOOK}\n{PRICE}"),
                &[(1, "parse-error")],
            ),
            (
                format!("{BOOK}\n2032-02-01 price ABC 1 X"),
                &[(6, "parse-error")],
            ),
            (
                format!("{BOOK}\noption \"title\" \"half a title"),
                &[(6, "parse-error")],
            ),
            (
                format!("{BOOK}\n2032-01-03 note Assets:Cash"),
                &[(6, "parse-error")],
            ),
        ] {
            let content = ending_in_cr(&body, eol);
            let ledger = load(&[file(NAME, &content)]);
            assert_eq!(finding_lines(&ledger), expected, "{content:?}");
        }
    }
}

#[test]
fn an_include_ending_in_a_bare_cr_loads_the_supplied_child() {
    for eol in ["\n", "\r\n"] {
        let input = ending_in_cr(&format!("{BOOK}\ninclude \"child.beancount\""), eol);
        let ledger = load(&[
            file(NAME, &input),
            file("child.beancount", "2032-02-01 price ABC 9 EUR\n"),
        ]);
        assert_eq!(finding_lines(&ledger), []);
        let prices: Vec<_> = ledger
            .prices()
            .iter()
            .map(|p| (p.file.as_str(), p.line, p.rate.quantity.as_str()))
            .collect();
        assert_eq!(prices, [("child.beancount", 1, "9")]);
        assert_eq!(format(&file(NAME, &input)), input);
    }
}

#[test]
fn a_final_bare_cr_does_not_change_an_interior_cr() {
    let input = ending_in_cr(&BOOK.replace("Opening", "Open\ring"), "\n");
    let ledger = load(&[file(NAME, &input)]);
    assert_eq!(finding_lines(&ledger), []);
    let descriptions: Vec<_> = ledger
        .transactions()
        .iter()
        .map(|t| t.description.as_str())
        .collect();
    assert_eq!(descriptions, ["Open\ring"]);
}

#[test]
fn format_aligns_the_last_posting_and_preserves_a_final_bare_cr() {
    let aligned = "2032-01-01 open Assets:Cash\n2032-01-01 open Equity:Start\n\
                   2032-01-02 * \"Opening\"\n  Assets:Cash    5 EUR\n  Equity:Start  -5 EUR";
    for eol in ["\n", "\r\n"] {
        let input = ending_in_cr(BOOK, eol);
        let expected = ending_in_cr(aligned, eol);
        let output = format(&file(NAME, &input));
        assert_eq!(output, expected);
        assert_eq!(format(&file(NAME, &output)), expected);
    }
    assert_eq!(format(&file(NAME, "\r")), "\r");
}
