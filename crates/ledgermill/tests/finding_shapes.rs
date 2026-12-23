//! The exact JSON of every kind of finding: codes, severities, locations, details (which keys,
//! null or left out) and messages, and the order of the findings (spec/README.md, "ledgermill
//! findings"). The text is compared, so that a changed key, a dropped null or another field order
//! fails.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Finding, HoldingsQuery, Ledger, load};
use support::*;

fn one(name: &str, content: &str) -> Ledger {
    load(&[file(name, content)])
}

/// `check()` of one file, one JSON text per finding.
fn reported(name: &str, content: &str) -> Vec<String> {
    one(name, content)
        .check()
        .iter()
        .map(|f| serde_json::to_string(f).unwrap())
        .collect()
}

/// Each journal, read as `name`, gives exactly this one finding.
fn each_gives(name: &str, cases: &[(&str, &str)]) {
    for (journal, expected) in cases {
        assert_eq!(reported(name, journal), [*expected], "{journal}");
    }
}

fn refusal<T: std::fmt::Debug>(answer: Result<T, Finding>) -> String {
    serde_json::to_string(&answer.unwrap_err()).unwrap()
}

fn asked(commodity: &str, end: Option<&str>, today: &str) -> HoldingsQuery {
    HoldingsQuery {
        commodity: commodity.into(),
        end: end.map(Into::into),
        today: today.into(),
    }
}

/// The opens most Beancount journals below start with, on lines 1 to 3.
const OPENS: &str =
    "2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n2026-01-01 open Assets:S\n";

/// A transaction with its header on line 4.
fn transaction(postings: &str) -> String {
    format!("{OPENS}2026-01-02 *\n{postings}")
}

/// Lots bought by a transaction on line 4, then another with its header after it.
fn after_lots(lots: &str, postings: &str) -> String {
    format!("{OPENS}2026-01-02 *\n{lots}  Assets:B\n2026-01-03 *\n{postings}")
}

// ───────────── hledger ─────────────

#[test]
fn hledger_refused_constructs() {
    each_gives(
        "x.journal",
        &[
            (
                "include y.journal\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"include"},"message":"Including other files is not supported."}"#,
            ),
            (
                "01-02 t\n  a  1\n  b\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"date-without-year"},"message":"A date without a year needs a Y directive before it to be read here."}"#,
            ),
            (
                "2026-01-02 t\n  a  1\r  b\n  c\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":2,"details":{"construct":"control-character"},"message":"A carriage return inside a line is not supported."}"#,
            ),
            (
                "P 2026-01-01 A 1 B @ 2 C\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"price-annotation"},"message":"A price, a lot or a label after the rate of a P line is not supported."}"#,
            ),
            (
                "2026-01-01 t\n  equity:conversion  -3 X\n  a  3 X @ 2 EUR\n  b  4 Y @ 1 EUR\n  equity:conversion  1 EUR\n  equity:conversion  1 EUR\n  c  -6 EUR\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"conversion-postings"},"message":"Conversion postings in this arrangement are not supported yet."}"#,
            ),
            (
                "~ jan-\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"period-expression"},"message":"This period expression is not one ledgermill can tell the reference tool's verdict on."}"#,
            ),
        ],
    );
    // A regex alias too many, and a prefix longer than an account name may be.
    let aliases: String = (0..257).map(|i| format!("alias /x{i}/=y\n")).collect();
    assert_eq!(
        reported("x.journal", &aliases),
        [
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":257,"details":{"construct":"alias-too-large"},"message":"This alias or its expanded account name is too large to handle."}"#
        ]
    );
    let prefixes = format!(
        "apply account {}\napply account {}\n",
        "a".repeat(40_000),
        "b".repeat(40_000)
    );
    assert_eq!(
        reported("x.journal", &prefixes),
        [
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":2,"details":{"construct":"account-too-large"},"message":"The account names of this journal are too large to handle."}"#
        ]
    );
    // A posting with a number of too many digits keeps its text.
    let digits = "9".repeat(4_098);
    assert_eq!(
        reported("x.journal", &format!("2026-01-01 t\n  a  {digits}\n  b\n")),
        [format!(
            r#"{{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":2,"details":{{"construct":"number-too-large","text":"a  {digits}"}},"message":"This number is too large to handle."}}"#
        )]
    );
}

#[test]
fn files_that_are_not_journals_are_refused_by_their_extension() {
    for (name, expected) in [
        (
            "x.timeclock",
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.timeclock","line":1,"details":{"construct":"timeclock"},"message":"Timeclock files are not supported."}"#,
        ),
        (
            "x.TIMEDOT",
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.TIMEDOT","line":1,"details":{"construct":"timedot"},"message":"Timedot files are not supported."}"#,
        ),
        (
            "x.ssv",
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.ssv","line":1,"details":{"construct":"csv"},"message":"CSV files are not supported."}"#,
        ),
    ] {
        assert_eq!(reported(name, "a;b\n"), [expected]);
    }
}

#[test]
fn hledger_parse_errors_warnings_and_rule_postings() {
    each_gives(
        "x.journal",
        &[
            (
                "2026-13-01 t\n  a  1\n  b\n",
                r#"{"code":"parse-error","severity":"error","file":"x.journal","line":1,"details":{},"message":"This is not a valid date."}"#,
            ),
            (
                "~ monthly from 2026-13-01\n  a  1\n  b\n",
                r#"{"code":"parse-error","severity":"error","file":"x.journal","line":1,"details":{},"message":"A periodic rule needs a valid period expression."}"#,
            ),
            (
                "= a\n  b  1\n",
                r#"{"code":"ignored-syntax","severity":"warning","file":"x.journal","line":1,"details":{"construct":"automated-rule"},"message":"An automated rule is read and left out: it only applies with --auto."}"#,
            ),
            (
                "~ monthly\n  a  1\n  b\n",
                r#"{"code":"ignored-syntax","severity":"warning","file":"x.journal","line":1,"details":{"construct":"periodic-rule"},"message":"A periodic rule is read and left out: it only applies with --forecast."}"#,
            ),
        ],
    );
    // A posting line that is not read carries its text, in a transaction as in a rule.
    assert_eq!(
        reported("x.journal", "2026-01-01 t\n  a  1 EUR EUR\n  b\n"),
        [
            r#"{"code":"parse-error","severity":"error","file":"x.journal","line":2,"details":{"text":"a  1 EUR EUR"},"message":"Unexpected text after the amount."}"#
        ]
    );
    assert_eq!(
        reported("x.journal", "= a\n  b  1 EUR EUR\n"),
        [
            r#"{"code":"ignored-syntax","severity":"warning","file":"x.journal","line":1,"details":{"construct":"automated-rule"},"message":"An automated rule is read and left out: it only applies with --auto."}"#,
            r#"{"code":"parse-error","severity":"error","file":"x.journal","line":2,"details":{"text":"b  1 EUR EUR"},"message":"Unexpected text after the amount."}"#,
        ]
    );
}

#[test]
fn hledger_balancing_findings() {
    each_gives(
        "x.journal",
        &[
            (
                "2026-01-01 t\n  a  1.500 EUR\n  b  -1.4000 EUR\n  c  2.000000000000000000000000000001 USD\n  d  -1 USD\n",
                r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":1,"details":{"group":"real","residual":[{"commodity":"EUR","quantity":"0.1000"},{"commodity":"USD","quantity":"1.0000000000"}]},"message":"The postings do not add up to zero."}"#,
            ),
            (
                "2026-01-01 t\n  [a]  1.10 EUR\n  [b]  -1 EUR\n",
                r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":1,"details":{"group":"balanced-virtual","residual":[{"commodity":"EUR","quantity":"0.10"}]},"message":"The postings do not add up to zero."}"#,
            ),
            (
                "2026-01-01 t\n  a  1\n  b\n  c\n",
                r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":1,"details":{"group":"real","reason":"two-elided-amounts"},"message":"At most one posting per group may leave out its amount."}"#,
            ),
            (
                "2026-01-01 t\n  [a]\n  [b]\n  [c]  1\n",
                r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":1,"details":{"group":"balanced-virtual","reason":"two-elided-amounts"},"message":"At most one posting per group may leave out its amount."}"#,
            ),
            (
                "2026-01-01 t\n  equity:conversion  -1 EUR @ 2 USD\n  equity:conversion  2 USD\n  a  1 EUR\n  b  -2 USD\n",
                r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":1,"details":{"reason":"conversion-posting-with-cost"},"message":"Conversion postings must not have a price."}"#,
            ),
        ],
    );
}

#[test]
fn hledger_failed_assertions_keep_the_places_of_their_quantities() {
    assert_eq!(
        reported(
            "x.journal",
            "2026-01-01 t\n  a  1.50 EUR\n  b\n\n2026-01-02 u\n  a  0 EUR = 1.5000000000000000000001 EUR\n  b  0 EUR = -1 EUR\n"
        ),
        [
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":6,"column":12,"details":{"account":"a","actual":"1.50","commodity":"EUR","expected":"1.5000000000000000000001","inclusive":false,"total":false},"message":"The balance of a in EUR is 1.50, not 1.5000000000000000000001."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":7,"column":12,"details":{"account":"b","actual":"-1.50","commodity":"EUR","expected":"-1","inclusive":false,"total":false},"message":"The balance of b in EUR is -1.50, not -1."}"#,
        ]
    );
}

#[test]
fn hledger_findings_of_one_journal_in_order() {
    let journal = "= a\n  b  1\n\n\
        2026-01-02 assertions\n  a  1.50 EUR\n  b\n\n\
        2026-01-03 unbalanced\n  c  1.00 EUR\n  d  -0.5 EUR\n\n\
        2026-01-04 assigned\n  a  = 1 EUR  ; date:2026-01-05\n  b\n\n\
        2026-01-01 earlier\n  e  0 EUR = 1.5000000000000000000001 EUR\n  e  0 EUR == 0.10 EUR\n  e  0 USD =* 3.00 USD\n  e:s  0 USD ==* 7 USD\n\n\
        ~ monthly\n  a  1\n  b\n";
    assert_eq!(
        reported("x.journal", journal),
        [
            r#"{"code":"ignored-syntax","severity":"warning","file":"x.journal","line":1,"details":{"construct":"automated-rule"},"message":"An automated rule is read and left out: it only applies with --auto."}"#,
            r#"{"code":"ignored-syntax","severity":"warning","file":"x.journal","line":22,"details":{"construct":"periodic-rule"},"message":"A periodic rule is read and left out: it only applies with --forecast."}"#,
            r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":8,"details":{"group":"real","residual":[{"commodity":"EUR","quantity":"0.50"}]},"message":"The postings do not add up to zero."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":17,"column":12,"details":{"account":"e","actual":"0","commodity":"EUR","expected":"1.5000000000000000000001","inclusive":false,"total":false},"message":"The balance of e in EUR is 0, not 1.5000000000000000000001."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":18,"column":12,"details":{"account":"e","actual":"0","commodity":"EUR","expected":"0.10","inclusive":false,"total":true},"message":"The balance of e in EUR is 0, not 0.10."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":19,"column":12,"details":{"account":"e","actual":"0","commodity":"USD","expected":"3.00","inclusive":true,"total":false},"message":"The balance of e in USD is 0, not 3.00."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.journal","line":20,"column":14,"details":{"account":"e:s","actual":"0","commodity":"USD","expected":"7","inclusive":true,"total":true},"message":"The balance of e:s in USD is 0, not 7."}"#,
            r#"{"code":"assignment-with-posting-date","severity":"error","file":"x.journal","line":13,"details":{"account":"a"},"message":"A balance assignment cannot have a posting date."}"#,
        ]
    );
    // With lines that are not read, no assertion is checked.
    let refused = "include y\n\n2026-13-01 t\n\n2026-01-02 u\n  c  1 EUR\n  d  -0.5 EUR\n\n\
        2026-01-03 v\n  a  0 EUR = 9 EUR\n  b\n";
    assert_eq!(
        reported("x.journal", refused),
        [
            r#"{"code":"unsupported-syntax","severity":"error","file":"x.journal","line":1,"details":{"construct":"include"},"message":"Including other files is not supported."}"#,
            r#"{"code":"parse-error","severity":"error","file":"x.journal","line":3,"details":{},"message":"This is not a valid date."}"#,
            r#"{"code":"unbalanced-transaction","severity":"error","file":"x.journal","line":5,"details":{"group":"real","residual":[{"commodity":"EUR","quantity":"0.5"}]},"message":"The postings do not add up to zero."}"#,
        ]
    );
}

// ───────────── Beancount ─────────────

#[test]
fn beancount_refused_constructs() {
    let plugins = "This plugin is not supported: only beancount.plugins.auto_accounts, beancount.plugins.check_commodity, beancount.plugins.implicit_prices, beancount.plugins.noduplicates, beancount.plugins.sellgains and beancount.plugins.unique_prices are, without a configuration string.";
    for (journal, name) in [
        ("plugin \"my.plugin\"\n", "my.plugin"),
        (
            "plugin \"beancount.plugins.sellgains\" \"c\"\n",
            "beancount.plugins.sellgains",
        ),
    ] {
        assert_eq!(
            reported("x.beancount", journal),
            [format!(
                r#"{{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":1,"details":{{"construct":"plugin","name":"{name}"}},"message":"{plugins}"}}"#
            )]
        );
    }
    let sum = "This arithmetic is not supported yet: put a sign in front of a sign, or a sum after `~`, in parentheses.";
    for (journal, line) in [
        (transaction("  Assets:A  - -1 EUR\n  Assets:B\n"), 5),
        (
            "2026-01-01 open Assets:A\n2026-01-02 balance Assets:A 0 ~ 1 + 2 EUR\n".to_string(),
            2,
        ),
    ] {
        assert_eq!(
            reported("x.beancount", &journal),
            [format!(
                r#"{{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":{line},"details":{{"construct":"number-expression"}},"message":"{sum}"}}"#
            )]
        );
    }
    each_gives(
        "x.beancount",
        &[
            (
                "include \"y.beancount\"\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":1,"details":{"construct":"include"},"message":"Including other files is not supported."}"#,
            ),
            (
                "option \"tolerance_multiplier\" \"1\"\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":1,"details":{"construct":"option","name":"tolerance_multiplier"},"message":"This option is not supported yet."}"#,
            ),
            // No name can be read, so there is no `name` key.
            (
                "option \"unterminated\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":1,"details":{"construct":"option"},"message":"This option is not supported yet."}"#,
            ),
            (
                &transaction("  Assets:A  12345678901234567890123 EUR\n  Assets:B\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":5,"details":{"construct":"number-too-large"},"message":"This number is too large to handle."}"#,
            ),
            (
                &transaction("  Assets:S  1 X {1 EUR} @\n  Assets:B\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":4,"details":{"construct":"inferred-price"},"message":"A price to work out next to a cost is not supported."}"#,
            ),
            (
                &transaction("  Assets:S  X {10}\n  Assets:B  -1 EUR\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":4,"details":{"construct":"inferred-cost"},"message":"A lot cost to work out is not supported in this form."}"#,
            ),
            (
                &transaction("  Assets:S  1 X {# 5 EUR}\n  Assets:B\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":5,"details":{"construct":"cost-partial"},"message":"A cost with one part of `#` left out is not supported yet."}"#,
            ),
            (
                &transaction("  Assets:S  1 X {*}\n  Assets:B\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":4,"details":{"construct":"cost-merge"},"message":"Merging lots with {*} is not supported."}"#,
            ),
            (
                &transaction("  Assets:A  0 X @@ 5 EUR\n  Assets:B\n"),
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":4,"details":{"construct":"number-too-precise"},"message":"This number needs more digits than are handled."}"#,
            ),
            (
                "2026-01-01 open Assets:S X \"AVERAGE\"\n2026-01-01 open Assets:B\n2026-01-02 *\n  Assets:S  1 X {1 EUR}\n  Assets:B\n2026-01-03 *\n  Assets:S  1 X {1 EUR}\n  Assets:B\n",
                r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":3,"details":{"account":"Assets:S","construct":"average-booking"},"message":"AVERAGE booking is not supported."}"#,
            ),
        ],
    );
}

#[test]
fn too_many_lines_of_one_plugin_are_refused_on_the_257th() {
    for (plugin, construct, message) in [
        (
            "implicit_prices",
            "implicit-prices-limit",
            "Repeating implicit_prices produces too many price entries to handle.",
        ),
        (
            "check_commodity",
            "check-commodity-limit",
            "Repeating check_commodity produces too many errors to handle.",
        ),
        (
            "noduplicates",
            "noduplicates-limit",
            "Repeating noduplicates produces too many errors to handle.",
        ),
        (
            "sellgains",
            "sellgains-limit",
            "Repeating sellgains produces too many errors to handle.",
        ),
        (
            "unique_prices",
            "unique-prices-limit",
            "Repeating unique_prices produces too many errors to handle.",
        ),
    ] {
        let journal = format!("plugin \"beancount.plugins.{plugin}\"\n").repeat(257);
        assert_eq!(
            reported("x.beancount", &journal),
            [format!(
                r#"{{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":257,"details":{{"construct":"{construct}"}},"message":"{message}"}}"#
            )]
        );
    }
}

#[test]
fn every_booking_reason_that_a_journal_reaches() {
    let two_costs = "  Assets:S  1 X {10 EUR}\n  Assets:S  1 X {10 USD}\n  Assets:B  -10 EUR\n";
    let one_lot = "  Assets:S  1 X {10 EUR}\n";
    let cases: &[(String, u32, &str)] = &[
        (
            after_lots(
                "  Assets:S  1 X {10 EUR}\n  Assets:S  1 X {11 EUR}\n",
                "  Assets:S  -1 X {}\n  Assets:B\n",
            ),
            8,
            "ambiguous-lot-match",
        ),
        (
            after_lots(two_costs, "  Assets:S  -2 X {}\n  Assets:B\n"),
            9,
            "several-cost-currencies-match",
        ),
        (
            after_lots(one_lot, "  Assets:S  -2 X {10 EUR}\n  Assets:B\n"),
            7,
            "not-enough-lots",
        ),
        (
            after_lots(one_lot, "  Assets:S  -1 X {12 EUR}\n  Assets:B\n"),
            7,
            "no-matching-lot",
        ),
        (
            transaction("  Assets:A  1 EUR\n  Assets:B\n  Assets:S\n"),
            7,
            "ambiguous-auto-posting",
        ),
        (
            transaction("  Assets:A  EUR\n  Assets:B  EUR\n"),
            4,
            "too-many-missing-numbers",
        ),
        (
            transaction("  Assets:A  1\n  Assets:B  -1\n"),
            4,
            "cannot-infer-anything",
        ),
        (
            transaction("  Assets:S  1 X {}\n  Assets:B\n"),
            5,
            "cannot-infer-currency",
        ),
        (
            include_str!(
                "../../../spec/beancount/probes/lots-inferred-cost-negative-result.beancount"
            )
            .to_string(),
            7,
            "negative-cost",
        ),
        (
            transaction("  Assets:A  1 X @ -2 EUR\n  Assets:B  2 EUR\n"),
            5,
            "negative-price",
        ),
        // Weights of about 1e28 next to four places leave a residual after booking.
        (
            include_str!(
                "../../../spec/beancount/probes/refused/balance-fails-residual-1e28.beancount"
            )
            .to_string(),
            4,
            "unbalanced",
        ),
    ];
    for (journal, line, reason) in cases {
        assert_eq!(
            reported("x.beancount", journal),
            [format!(
                r#"{{"code":"booking-error","severity":"error","file":"x.beancount","line":{line},"details":{{"reason":"{reason}"}},"message":"This transaction cannot be booked."}}"#
            )],
            "{journal}"
        );
    }
    assert_eq!(
        reported(
            "x.beancount",
            &transaction("  Assets:S  0 X {10 EUR}\n  Assets:B  0 EUR\n")
        ),
        [
            r#"{"code":"booking-error","severity":"error","file":"x.beancount","line":5,"details":{"reason":"zero-amount-at-cost"},"message":"A posting of zero units cannot have a cost."}"#
        ]
    );
}

/// The entry is left out for its division, so the parser reports the price above it.
#[test]
fn a_negative_price_of_a_left_out_entry_is_still_a_booking_error() {
    assert_eq!(
        reported(
            "x.beancount",
            &transaction("  Assets:A  1 X @ -2 EUR\n  Assets:B  (1 / 0) EUR\n")
        ),
        [
            r#"{"code":"booking-error","severity":"error","file":"x.beancount","line":5,"details":{"reason":"negative-price"},"message":"This transaction cannot be booked."}"#,
            r#"{"code":"division-by-zero","severity":"error","file":"x.beancount","line":6,"details":{},"message":"A number is divided by zero. The entry is left out."}"#,
        ]
    );
}

#[test]
fn beancount_parse_level_findings() {
    each_gives(
        "x.beancount",
        &[
            (
                "2026-13-01 open Assets:A\n",
                r#"{"code":"parse-error","severity":"error","file":"x.beancount","line":1,"details":{"reason":"found 'ERROR month out of range' expected transaction, directive, or end of input"},"message":"Beancount does not accept this."}"#,
            ),
            // ledgermill's own scan: its wording in `reason`.
            (
                "2026-01-01 open Assets:A\n\n  kk: 1\n",
                r#"{"code":"parse-error","severity":"error","file":"x.beancount","line":3,"details":{"reason":"an indented line after a blank line or a comment"},"message":"Beancount does not accept this."}"#,
            ),
            (
                "2026-01-01 open Assets:A\n2026-01-02 *\n  Assets:A  (1 / 0) EUR\n  Assets:A\n",
                r#"{"code":"division-by-zero","severity":"error","file":"x.beancount","line":3,"details":{},"message":"A number is divided by zero. The entry is left out."}"#,
            ),
            (
                "2026-01-01 open Asset:Typo\n",
                r#"{"code":"invalid-account-name","severity":"error","file":"x.beancount","line":1,"details":{"account":"Asset:Typo"},"message":"The first part of an account name must be Assets, Liabilities, Equity, Income or Expenses."}"#,
            ),
        ],
    );
    // Pops without a push on their lines, pushes never popped on line 0.
    assert_eq!(
        reported(
            "x.beancount",
            "2026-01-01 open Assets:A\npoptag #nope\npopmeta kk:\npushtag #left\npushmeta mm: 1\n"
        ),
        [
            r#"{"code":"unbalanced-push","severity":"error","file":"x.beancount","line":2,"details":{"kind":"tag","name":"nope","reason":"pop-without-push"},"message":"This pops a tag or metadata key that was not pushed."}"#,
            r#"{"code":"unbalanced-push","severity":"error","file":"x.beancount","line":3,"details":{"kind":"metadata","name":"kk","reason":"pop-without-push"},"message":"This pops a tag or metadata key that was not pushed."}"#,
            r#"{"code":"unbalanced-push","severity":"error","file":"x.beancount","line":0,"details":{"kind":"tag","name":"left","reason":"push-not-popped"},"message":"This tag or metadata key is pushed and never popped."}"#,
            r#"{"code":"unbalanced-push","severity":"error","file":"x.beancount","line":0,"details":{"kind":"metadata","name":"mm","reason":"push-not-popped"},"message":"This tag or metadata key is pushed and never popped."}"#,
        ]
    );
    // A repeated metadata key is reported on the transaction's header.
    assert_eq!(
        reported(
            "x.beancount",
            "2026-01-01 open Assets:A\n2026-01-02 *\n  kk: 1\n  kk: 2\n  Assets:A  0 EUR\n    jj: 1\n    jj: 2\n"
        ),
        [
            r#"{"code":"duplicate-metadata","severity":"error","file":"x.beancount","line":2,"details":{"key":"kk","scope":"entry"},"message":"The same metadata key is given twice."}"#,
            r#"{"code":"duplicate-metadata","severity":"error","file":"x.beancount","line":2,"details":{"key":"jj","scope":"posting"},"message":"The same metadata key is given twice."}"#,
        ]
    );
}

/// The checks and the plugins together, in the order of check-order.md: what is met while reading,
/// documents, the plugins in the order of their lines, the other checks, unbalanced transactions.
#[test]
fn beancount_findings_of_one_journal_in_order() {
    let journal = "plugin \"beancount.plugins.unique_prices\"\n\
        plugin \"beancount.plugins.sellgains\"\n\
        plugin \"beancount.plugins.check_commodity\"\n\
        plugin \"beancount.plugins.noduplicates\"\n\
        2026-01-01 open Assets:A\n\
        2026-01-01 open Assets:A\n\
        2026-01-01 open Assets:B\n\
        2026-01-01 open Assets:S\n\
        2026-01-01 open Assets:C CHF\n\
        2026-01-01 open Income:G\n\
        2026-01-01 commodity CHF\n\
        2026-01-01 commodity CHF\n\
        2026-01-01 commodity EUR\n\
        2026-01-01 commodity X\n\
        2026-01-01 price XAU 1.50 EUR\n\
        2026-01-01 price XAU 1.50000000000000000001 EUR\n\
        2026-01-01 price XAU 1.500 EUR\n\
        2026-01-02 *\n  Assets:S  2 X {10.00 EUR}\n  Assets:B\n\
        2026-01-03 *\n  Assets:S  -2 X {10.00 EUR} @ 30.500 EUR\n  Assets:B  59.000000001 EUR\n  Income:G\n\
        2026-01-04 *\n  Assets:A  1.500 EUR\n  Assets:B  -1.4000 EUR\n  Assets:A  2.00000000000000000001 USD\n  Assets:B  -2 USD\n\
        2026-01-04 note Assets:A \"n\"\n\
        2026-01-04 note Assets:A \"n\"\n\
        2026-01-04 document Assets:A \"f.pdf\"\n\
        2026-01-05 *\n  Assets:Never  1 EUR\n  Assets:C  -1 EUR\n\
        2026-01-05 close Assets:Gone\n\
        2026-01-05 close Assets:S\n\
        2026-01-06 close Assets:S\n\
        2026-01-06 pad Assets:B Income:G\n\
        2026-01-07 balance Assets:A 2.00000000000000000001 EUR\n\
        2026-01-07 balance Assets:A 2 EUR\n\
        2026-01-08 *\n  Assets:A  (1 / 0) EUR\n  Assets:B\n";
    assert_eq!(
        reported("x.beancount", journal),
        [
            r#"{"code":"division-by-zero","severity":"error","file":"x.beancount","line":43,"details":{},"message":"A number is divided by zero. The entry is left out."}"#,
            r#"{"code":"ignored-syntax","severity":"warning","file":"x.beancount","line":32,"details":{"construct":"document"},"message":"The file of a document is not looked for; a missing one is not reported."}"#,
            r#"{"code":"disagreeing-prices","severity":"error","file":"x.beancount","line":17,"details":{"commodity":"XAU","currency":"EUR","date":"2026-01-01","entries":[{"file":"x.beancount","line":15,"rate":"1.50"},{"file":"x.beancount","line":16,"rate":"1.50000000000000000001"},{"file":"x.beancount","line":17,"rate":"1.500"}]},"message":"The price entries of XAU in EUR on 2026-01-01 disagree."}"#,
            r#"{"code":"proceeds-mismatch","severity":"error","file":"x.beancount","line":21,"details":{"difference":[{"commodity":"EUR","quantity":"1.999999999"}],"expected":[{"commodity":"EUR","quantity":"61.000"}],"proceeds":[{"commodity":"EUR","quantity":"59.000000001"}]},"message":"The cash and gains of this transaction are not the units times the price of its sales."}"#,
            r#"{"code":"missing-commodity","severity":"error","file":"<check_commodity>","line":0,"details":{"account":"Assets:A","commodity":"USD"},"message":"The currency USD is used and no commodity directive declares it (in Assets:A)."}"#,
            r#"{"code":"missing-commodity","severity":"error","file":"<check_commodity>","line":0,"details":{"account":null,"commodity":"XAU"},"message":"The currency XAU is used and no commodity directive declares it (in Price Directive Context)."}"#,
            r#"{"code":"duplicate-entry","severity":"error","file":"x.beancount","line":6,"details":{"previous":5,"previous_file":"x.beancount","type":"Open"},"message":"This entry is the same as an earlier one."}"#,
            r#"{"code":"duplicate-entry","severity":"error","file":"x.beancount","line":12,"details":{"previous":11,"previous_file":"x.beancount","type":"Commodity"},"message":"This entry is the same as an earlier one."}"#,
            r#"{"code":"duplicate-entry","severity":"error","file":"x.beancount","line":31,"details":{"previous":30,"previous_file":"x.beancount","type":"Note"},"message":"This entry is the same as an earlier one."}"#,
            r#"{"code":"unused-pad","severity":"error","file":"x.beancount","line":39,"details":{"account":"Assets:B","source":"Income:G"},"message":"This pad never added a transaction."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.beancount","line":40,"details":{"account":"Assets:A","accumulated":"1.500","currency":"EUR","difference":"-0.50000000000000000001","expected":"2.00000000000000000001"},"message":"The account does not hold what the assertion says."}"#,
            r#"{"code":"assertion-failed","severity":"error","file":"x.beancount","line":41,"details":{"account":"Assets:A","accumulated":"1.500","currency":"EUR","difference":"-0.500","expected":"2"},"message":"The account does not hold what the assertion says."}"#,
            r#"{"code":"duplicate-open","severity":"error","file":"x.beancount","line":6,"details":{"account":"Assets:A"},"message":"This account was opened before."}"#,
            r#"{"code":"close-without-open","severity":"error","file":"x.beancount","line":36,"details":{"account":"Assets:Gone"},"message":"This account is closed without having been opened."}"#,
            r#"{"code":"duplicate-close","severity":"error","file":"x.beancount","line":38,"details":{"account":"Assets:S"},"message":"This account was closed before."}"#,
            r#"{"code":"account-not-open","severity":"error","file":"x.beancount","line":33,"details":{"account":"Assets:Never","reason":"never-opened"},"message":"This account is not open on this date."}"#,
            r#"{"code":"currency-not-allowed","severity":"error","file":"x.beancount","line":33,"details":{"account":"Assets:C","currency":"EUR","directive":"transaction"},"message":"The account does not allow this currency."}"#,
            r#"{"code":"duplicate-assertion","severity":"error","file":"x.beancount","line":41,"details":{"account":"Assets:A","currency":"EUR","expected":"2","first":"2.00000000000000000001"},"message":"Another assertion of the same day expects a different amount."}"#,
            r#"{"code":"duplicate-commodity","severity":"error","file":"x.beancount","line":12,"details":{"currency":"CHF"},"message":"This commodity was declared before."}"#,
            r#"{"code":"unbalanced-transaction","severity":"error","file":"x.beancount","line":25,"details":{"residual":[{"commodity":"EUR","quantity":"0.1000"},{"commodity":"USD","quantity":"1E-20"}]},"message":"The postings do not add up to zero."}"#,
        ]
    );
}

/// The checks that journal cannot hold at once: a closed account, one opened later, a `balance` in
/// a currency the account does not allow.
#[test]
fn the_other_reasons_of_the_account_checks() {
    assert_eq!(
        reported(
            "x.beancount",
            "2026-02-01 open Assets:Late\n2026-01-01 open Assets:A EUR\n2026-01-01 open Assets:Gone\n2026-01-03 close Assets:Gone\n\
             2026-01-11 *\n  Assets:Late  1 EUR\n  Assets:Gone  -1 EUR\n2026-01-12 balance Assets:A 0 GBP\n"
        ),
        [
            r#"{"code":"currency-not-allowed","severity":"error","file":"x.beancount","line":8,"details":{"account":"Assets:A","currency":"GBP","directive":"balance"},"message":"The account does not allow this currency."}"#,
            r#"{"code":"account-not-open","severity":"error","file":"x.beancount","line":5,"details":{"account":"Assets:Late","reason":"not-yet-open"},"message":"This account is not open on this date."}"#,
            r#"{"code":"account-not-open","severity":"error","file":"x.beancount","line":5,"details":{"account":"Assets:Gone","reason":"closed"},"message":"This account is not open on this date."}"#,
        ]
    );
}

#[test]
fn a_pad_over_lots_names_the_padded_account_and_currency() {
    let journal = "2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n\
        2026-01-02 *\n  Assets:A  1 X {2 EUR}\n  Assets:B\n\
        2026-01-03 pad Assets:A Assets:B\n2026-01-04 balance Assets:A 5 X\n";
    assert_eq!(
        reported("x.beancount", journal),
        [
            r#"{"code":"pad-with-cost","severity":"error","file":"x.beancount","line":7,"details":{"account":"Assets:A","currency":"X"},"message":"The account holds lots with a cost, which a pad does not respect."}"#
        ]
    );
}

/// `missing-commodity` sits on no file; a currency of `price` directives alone has a null account.
#[test]
fn a_missing_commodity_keeps_a_null_account() {
    let journal = "plugin \"beancount.plugins.check_commodity\"\n2026-01-01 open Assets:A USD\n2026-01-01 price XAU 2 USD\n";
    assert_eq!(
        reported("x.beancount", journal),
        [
            r#"{"code":"missing-commodity","severity":"error","file":"<check_commodity>","line":0,"details":{"account":"Assets:A","commodity":"USD"},"message":"The currency USD is used and no commodity directive declares it (in Assets:A)."}"#,
            r#"{"code":"missing-commodity","severity":"error","file":"<check_commodity>","line":0,"details":{"account":null,"commodity":"XAU"},"message":"The currency XAU is used and no commodity directive declares it (in Price Directive Context)."}"#,
        ]
    );
}

// ───────────── what the reads refuse ─────────────

#[test]
fn an_argument_that_is_not_a_date_has_no_location() {
    let ledger = one("x.journal", "");
    assert_eq!(
        refusal(ledger.value("2026-02-30", "EUR")),
        r#"{"code":"invalid-argument","severity":"error","file":"","line":0,"details":{"argument":"date","value":"2026-02-30"},"message":"The date is not a YYYY-MM-DD date."}"#
    );
    assert_eq!(
        refusal(ledger.holdings(&asked("EUR", Some("soon"), "2026-01-01"))),
        r#"{"code":"invalid-argument","severity":"error","file":"","line":0,"details":{"argument":"end","value":"soon"},"message":"The end is not a YYYY-MM-DD date."}"#
    );
    assert_eq!(
        refusal(ledger.holdings(&asked("EUR", None, "later"))),
        r#"{"code":"invalid-argument","severity":"error","file":"","line":0,"details":{"argument":"today","value":"later"},"message":"The today is not a YYYY-MM-DD date."}"#
    );
}

#[test]
fn a_holdings_query_is_read_from_json() {
    assert_eq!(
        HoldingsQuery::from_json(r#"{"commodity":"EUR","today":"2026-01-01"}"#).unwrap(),
        asked("EUR", None, "2026-01-01")
    );
    assert_eq!(
        HoldingsQuery::from_json(r#"{"commodity":"EUR","end":"soon","today":"later"}"#).unwrap(),
        asked("EUR", Some("soon"), "later")
    );
    assert_eq!(
        HoldingsQuery::from_json(r#"{"commodity":"EUR","end":null,"today":"2026-01-01"}"#).unwrap(),
        asked("EUR", None, "2026-01-01")
    );
    for (query, value, reason) in [
        ("{", "{", "EOF while parsing an object at line 1 column 1"),
        ("{}", "{}", "missing field `commodity` at line 1 column 2"),
        (
            r#"{"commodity":"EUR"}"#,
            r#"{\"commodity\":\"EUR\"}"#,
            "missing field `today` at line 1 column 19",
        ),
    ] {
        assert_eq!(
            refusal(HoldingsQuery::from_json(query)),
            format!(
                r#"{{"code":"invalid-argument","severity":"error","file":"","line":0,"details":{{"argument":"query","value":"{value}"}},"message":"The holdings query is not valid: {reason}"}}"#
            )
        );
    }
}

#[test]
fn valuing_in_no_commodity_is_refused() {
    let expected = r#"{"code":"unsupported-syntax","severity":"error","file":"","line":0,"details":{"construct":"value-without-commodity"},"message":"Valuing in no commodity is not supported."}"#;
    for name in ["x.journal", "x.beancount"] {
        let ledger = one(name, "");
        assert_eq!(refusal(ledger.value("2026-01-01", "")), expected);
        assert_eq!(
            refusal(ledger.holdings(&asked("", None, "2026-01-01"))),
            expected
        );
    }
}

#[test]
fn a_cost_view_that_is_not_known_is_refused_on_the_transaction() {
    let ledger = one(
        "c.journal",
        include_str!("../../../spec/hledger/probes/conversion-several.journal"),
    );
    let expected = r#"{"code":"unsupported-syntax","severity":"error","file":"c.journal","line":1,"details":{"construct":"cost-conversion-postings"},"message":"Which postings --cost drops is not known for conversion postings with several priced postings or an assignment."}"#;
    assert_eq!(refusal(ledger.at_cost()), expected);
    assert_eq!(
        refusal(ledger.holdings(&asked("EUR", None, "2026-01-01"))),
        expected
    );
}

#[test]
fn a_chain_of_prices_too_large_to_multiply_is_refused() {
    let chain: String = (0..20)
        .map(|i| format!("P 2026-01-01 \"C{i}\" 1e4096 \"C{}\"\n", i + 1))
        .collect();
    let ledger = one(
        "x.journal",
        &format!("{chain}2026-01-01 t\n  a  1 \"C0\"\n  b\n"),
    );
    let expected = r#"{"code":"unsupported-syntax","severity":"error","file":"","line":0,"details":{"construct":"number-too-large"},"message":"A price path produces a number too large to handle."}"#;
    assert_eq!(refusal(ledger.value("2026-01-01", "C20")), expected);
    assert_eq!(
        refusal(ledger.holdings(&asked("C20", None, "2026-01-01"))),
        expected
    );
}

#[test]
fn a_zero_price_both_ways_is_refused_on_its_line() {
    let ledger = one(
        "z.beancount",
        include_str!("../../../spec/beancount/probes/refused/price-both-ways-zero.beancount"),
    );
    let expected = r#"{"code":"unsupported-syntax","severity":"error","file":"z.beancount","line":7,"details":{"construct":"price-both-ways"},"message":"A price of zero in a pair that is priced both ways is not supported."}"#;
    assert_eq!(refusal(ledger.value("2026-01-03", "CCC")), expected);
    assert_eq!(
        refusal(ledger.holdings(&asked("CCC", None, "2026-01-03"))),
        expected
    );
}

#[test]
fn a_refused_beancount_ledger_answers_with_its_refusal() {
    let ledger = one("x.beancount", "include \"y.beancount\"\n");
    let expected = r#"{"code":"unsupported-syntax","severity":"error","file":"x.beancount","line":1,"details":{"construct":"include"},"message":"Including other files is not supported."}"#;
    assert_eq!(refusal(ledger.value("2026-01-01", "EUR")), expected);
    assert_eq!(refusal(ledger.at_cost()), expected);
    assert_eq!(
        refusal(ledger.holdings(&asked("EUR", None, "2026-01-01"))),
        expected
    );
}
