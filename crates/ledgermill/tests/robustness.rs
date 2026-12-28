//! `load` never panics: the core runs in browsers and apps, where a panic is a crash. Lines are
//! built from awkward pieces (multi-byte blanks, lone marks, brackets) in every position.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{HoldingsQuery, format, load};
use support::file;

fn query(commodity: &str) -> HoldingsQuery {
    HoldingsQuery {
        commodity: commodity.into(),
        end: None,
        today: "2026-10-25".into(),
    }
}

const PIECES: [&str; 24] = [
    "\u{a0}",
    "\u{a0}\u{a0}",
    "\u{2003}",
    "\t",
    "  ",
    " ",
    ";",
    "=",
    "@",
    "@@",
    "{",
    "}",
    "{{",
    "[",
    "]",
    "(",
    ")",
    "\"",
    "1,000.5",
    "-",
    "é",
    "2026-01-02",
    "type:",
    "e",
];

#[test]
fn awkward_lines_never_panic() {
    let prefixes = [
        "account a",
        "commodity ",
        "D ",
        "P 2026-01-01 X ",
        "alias ",
        "alias /a/ = ",
        "Y ",
        "apply account ",
        "decimal-mark ",
        "2026-01-01 ",
        "  a",
        "  a  1 X",
        "  a  ",
    ];
    for prefix in prefixes {
        for a in PIECES {
            for b in PIECES {
                let line = format!("{prefix}{a}{b}");
                let journal = format!("{line}\n2026-01-01 t\n  x  1\n{line}\n  y\n");
                // Only the absence of a panic is checked here.
                let _ = load(&[file("r.journal", &journal)]);
            }
        }
    }
}

#[test]
fn two_no_break_spaces_end_an_account_name_like_hledger() {
    let journal = "account a\u{a0}\u{a0}b\n";
    let ledger = load(&[file("r.journal", journal)]);
    assert_eq!(ledger.check()[0].code, "parse-error");
}

#[test]
fn awkward_beancount_lines_and_downstream_calls_never_panic() {
    let prefixes = [
        "2026-01-01 open Assets:A ",
        "2026-01-01 * ",
        "2026-01-01 balance Assets:A ",
        "2026-01-01 price EUR ",
        "option ",
        "plugin ",
        "  Assets:A  ",
        "  Assets:A  1 EUR ",
    ];
    for prefix in prefixes {
        for a in PIECES {
            let line = format!("{prefix}{a}");
            let content = format!(
                "2026-01-01 open Assets:A\n2026-01-01 open Equity:B\n{line}\n2026-01-02 * \"t\"\n  Assets:A  1 EUR\n  Equity:B\n"
            );
            let src = file("r.beancount", &content);
            let ledger = load(std::slice::from_ref(&src));
            let _ = ledger.transactions();
            let _ = ledger.postings();
            let _ = ledger.prices();
            let _ = ledger.check();
            let _ = ledger.at_cost();
            let _ = ledger.value("2026-01-02", "EUR");
            let _ = ledger.holdings(&query("EUR"));
            let _ = format(&src);
        }
    }
}

#[test]
fn chained_regex_aliases_and_large_nfas_are_refused_without_oom() {
    let mut doubling = String::new();
    for _ in 0..32 {
        doubling.push_str("alias /a/ = aa\n");
    }
    doubling.push_str("2026-01-01 t\n  a  1\n  b  -1\n");
    let ledger = load(&[file("bomb.journal", &doubling)]);
    assert_eq!(ledger.check()[0].code, "unsupported-syntax");
    assert_eq!(ledger.check()[0].details["construct"], "alias-too-large");

    let mut backrefs = String::new();
    for _ in 0..10 {
        backrefs.push_str("alias /.*/ = \\0\\0\\0\\0\\0\\0\\0\\0\\0\\0\n");
    }
    backrefs.push_str("2026-01-01 t\n  a  1\n  b  -1\n");
    let ledger = load(&[file("backref.journal", &backrefs)]);
    assert_eq!(ledger.check()[0].code, "unsupported-syntax");
    assert_eq!(ledger.check()[0].details["construct"], "alias-too-large");

    let huge_nfa = "alias /a{100000}/ = x\n2026-01-01 t\n  a  1\n  b  -1\n";
    let ledger = load(&[file("nfa.journal", huge_nfa)]);
    assert_eq!(ledger.check()[0].code, "unsupported-syntax");
    assert_eq!(ledger.check()[0].details["construct"], "alias-too-large");
}

#[test]
fn regex_aliases_that_do_too_much_work_for_a_small_journal_are_refused() {
    // Each limit above holds here: 255 regex aliases, one account name of at most 32 KiB, and
    // every name compiled small. Yet the 243 `x` aliases each scan the 32 KiB name the twelve
    // doublings build from 8 bytes, for every posting: about 8 MB of scanning per posting, from a
    // 3.7 KB journal.
    let mut journal = String::new();
    for _ in 0..243 {
        journal.push_str("alias /x/ = x\n");
    }
    for _ in 0..12 {
        journal.push_str("alias /^(.*)$/ = \\1\\1\n");
    }
    journal.push_str("2026-01-01 t\n    xxxxxxxx  1\n    b  -1\n");
    let ledger = load(&[file("work.journal", &journal)]);
    let findings = ledger.check();
    assert!(!findings.is_empty(), "the journal was loaded in full");
    assert_eq!(findings[0].code, "unsupported-syntax");
    assert_eq!(findings[0].details["construct"], "alias-too-large");
}

/// The findings' codes or constructs.
fn refusals(ledger: &ledgermill::Ledger) -> Vec<String> {
    ledger
        .check()
        .iter()
        .map(|f| {
            let construct = f.details.get("construct").and_then(|c| c.as_str());
            construct.unwrap_or(&f.code).to_string()
        })
        .collect()
}

#[test]
fn thousands_of_wildcards_over_thousands_of_files_are_refused_at_a_bound() {
    // 3,000 directives that each match 3,000 files are 9 million matches, from 150 KB.
    let main = "include **/*.journal\n".repeat(3_000);
    let names: Vec<String> = (0..3_000).map(|i| format!("d/{i}.journal")).collect();
    let mut files: Vec<_> = names.iter().map(|n| file(n, "")).collect();
    files.push(file("main.journal", &main));
    let found = refusals(&load(&files));
    assert!(!found.is_empty() && found.iter().all(|c| c == "include-limit"));
}

#[test]
fn a_wildcard_does_not_backtrack_without_end() {
    // Many stars over long names: going back to the last star only, this takes eight steps per
    // character. Trying every split would take longer than the universe has.
    let target = format!("include {}b\n", "*a".repeat(30));
    let name = "a".repeat(5_000);
    let ledger = load(&[file("main.journal", &target), file(&name, "")]);
    assert_eq!(refusals(&ledger), ["include-not-found"]);
    // A long pattern on a long name is work of their product, and that is bounded.
    let target = format!("include *{}b\n", "a".repeat(20_000));
    let name = "a".repeat(100_000);
    let ledger = load(&[file("main.journal", &target), file(&name, "")]);
    assert_eq!(refusals(&ledger), ["include-limit"]);
    // The same for `**/`, over deep paths.
    let target = format!("include **/*{}b/c\n", "a".repeat(20_000));
    let name = format!("{}c", format!("{}/", "a".repeat(30_000)).repeat(4));
    let ledger = load(&[file("main.journal", &target), file(&name, "")]);
    assert_eq!(refusals(&ledger), ["include-limit"]);
}

#[test]
fn an_include_costs_its_target_not_the_path_of_its_own_file() {
    // 20,000 directives in a file whose path has 500,000 components: working that path out
    // again for each of them takes many minutes.
    let deep = "x/".repeat(500_000);
    let name = format!("{deep}m.journal");
    let other = format!("{deep}n.journal");
    let main = "include n.journal\ninclude gone/../../x/./n.journal\n".repeat(10_000);
    let ledger = load(&[file(&name, &main), file(&other, "")]);
    assert!(ledger.check().is_empty());
}

#[test]
fn a_large_set_that_names_its_files_with_wildcards_meets_no_limit() {
    // Ten years of monthly files and five hundred others, each month naming the accounts.
    let mut files = Vec::new();
    let mut main = String::from("include accounts/*.journal\ninclude misc/**/*.journal\n");
    for year in 2016..2026 {
        main += &format!("include {year}/*.journal\n");
        for month in 1..=12 {
            let content = format!(
                "include ../accounts/*.journal\n{year}-{month:02}-01 t\n    a  1 EUR\n    b\n"
            );
            files.push((format!("{year}/{month:02}.journal"), content));
        }
    }
    for i in 0..30 {
        let declared = format!("account a{i}\ncommodity 1.000,00 \"C{i}\"\n");
        files.push((format!("accounts/{i}.journal"), declared));
    }
    for i in 0..500 {
        files.push((format!("misc/{}/{i}.journal", i % 20), String::new()));
    }
    files.push(("main.journal".to_string(), main));
    let files: Vec<_> = files.iter().map(|(n, c)| file(n, c)).collect();
    let ledger = load(&files);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(ledger.transactions().len(), 120);
}

#[test]
fn plain_aliases_that_do_too_much_work_for_a_small_journal_are_refused() {
    // Plain aliases are no cheaper: each one that does not match still has to look at a 60,000-byte
    // name, once per alias and posting. 2,000 of them and five postings are 600 million bytes of
    // looking, from a journal of 80 KB.
    let mut journal = String::new();
    for i in 0..2_000 {
        journal.push_str(&format!("alias z{i} = y\n"));
    }
    journal.push_str(&format!("alias a = {}\n", "x".repeat(60_000)));
    journal.push_str("2026-01-01 t\n");
    for _ in 0..5 {
        journal.push_str("    a  1\n");
    }
    journal.push_str("    b\n");
    let ledger = load(&[file("plain.journal", &journal)]);
    let findings = ledger.check();
    assert!(!findings.is_empty(), "the journal was loaded in full");
    assert_eq!(findings[0].code, "unsupported-syntax");
    assert_eq!(findings[0].details["construct"], "alias-too-large");
}

#[test]
fn a_deep_apply_account_nesting_is_refused_as_account_too_large() {
    // Forty levels of 2,000 characters make an 80 KB prefix, past the 64 KiB an account name may
    // have. Every level used to keep its own copy of the prefix, so a journal of short names
    // nested 100,000 deep held gigabytes.
    let mut journal = String::new();
    for _ in 0..40 {
        journal.push_str(&format!("apply account {}\n", "x".repeat(2_000)));
    }
    journal.push_str("2026-01-01 t\n    a  1\n    b  -1\n");
    let ledger = load(&[file("deep.journal", &journal)]);
    let findings = ledger.check();
    assert!(!findings.is_empty(), "the journal was loaded in full");
    assert_eq!(findings[0].code, "unsupported-syntax");
    assert_eq!(findings[0].details["construct"], "account-too-large");
}

#[test]
fn postings_under_a_long_apply_account_prefix_are_refused_as_account_too_large() {
    // The prefix is 60 KB, under the limit, and a thousand postings each get a name of that size:
    // 60 MB of names from a journal of 70 KB, with no alias in sight.
    let mut journal = String::new();
    for _ in 0..30 {
        journal.push_str(&format!("apply account {}\n", "x".repeat(2_000)));
    }
    journal.push_str("2026-01-01 t\n");
    for _ in 0..1_000 {
        journal.push_str("    a  1\n");
    }
    journal.push_str("    b\n");
    let ledger = load(&[file("names.journal", &journal)]);
    let findings = ledger.check();
    assert!(!findings.is_empty(), "the journal was loaded in full");
    assert_eq!(findings[0].code, "unsupported-syntax");
    assert_eq!(findings[0].details["construct"], "account-too-large");
}

#[test]
fn many_aliases_load_on_a_journal_that_names_few_accounts_often() {
    // What a real journal looks like: 150 aliases (100 regex, 50 plain) and 8,000 postings (300 KB)
    // that name only 500 accounts and the bank. The aliases need to run once per account, not once
    // per posting, so nothing here may be refused.
    let mut journal = String::new();
    for i in 0..99 {
        journal.push_str(&format!("alias /^wallet{i}:/ = assets:wallet{i}:\n"));
    }
    for i in 0..49 {
        journal.push_str(&format!("alias old{i} = archive:old{i}\n"));
    }
    journal.push_str("alias assets:bank = assets:checking\n");
    journal.push_str("alias /^expenses:/ = exp:\n");
    for n in 0..4_000 {
        let k = n % 500;
        journal.push_str(&format!(
            "2026-01-01 t\n    expenses:cat{}:item{k}  1\n    assets:bank\n",
            k % 20
        ));
    }
    let ledger = load(&[file("big.journal", &journal)]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let accounts: Vec<&str> = ledger
        .postings()
        .iter()
        .map(|p| p.account.as_str())
        .collect();
    assert!(accounts.contains(&"exp:cat3:item3"));
    assert!(accounts.contains(&"assets:checking"));
}

#[test]
fn format_alignment_bombs_return_unchanged_without_oom() {
    // 100k-char account + 500 short postings would expand to ~50 MB of spaces (over the 16 MB budget).
    let long = "a".repeat(100_000);
    let mut hledger_bomb = format!("2026-01-01 bomb\n  {long}  1\n");
    for _ in 0..500 {
        hledger_bomb.push_str("  b  1\n");
    }
    hledger_bomb.push_str("  c\n");
    assert_eq!(format(&file("bomb.journal", &hledger_bomb)), hledger_bomb);

    let long_bc = format!("Assets:{}", "A".repeat(100_000));
    let mut bc_bomb = format!(
        "2026-01-01 open {long_bc}\n2026-01-01 open Assets:B\n2026-01-02 * \"bomb\"\n  {long_bc}  1 EUR\n"
    );
    for _ in 0..500 {
        bc_bomb.push_str("  Assets:B  1 EUR\n");
    }
    bc_bomb.push_str("  Assets:B\n");
    assert_eq!(format(&file("bomb.beancount", &bc_bomb)), bc_bomb);
}

/// A Beancount file with one wide account and `short` postings on a two-byte-letter account,
/// each padded out to the wide one's width. `format` keeps its output within 16 MiB (the floor of
/// its budget); the padding of a short account is counted in bytes, not characters.
fn multibyte_padding_journal(short: usize, wide: usize) -> String {
    let mut journal = format!("2026-01-02 * \"x\"\n  Assets:{}  1 EUR\n", "A".repeat(wide));
    for _ in 0..short {
        journal.push_str("  Assets:É  1 EUR\n");
    }
    journal.push_str("  Assets:B\n");
    journal
}

#[test]
fn beancount_format_budget_counts_the_bytes_of_multibyte_padding() {
    const BUDGET: usize = 16 * 1024 * 1024;
    // 999 short postings pad out to 16,761,027 bytes: formatted.
    let within = multibyte_padding_journal(999, 16_743);
    let formatted = format(&file("within.beancount", &within));
    assert!(
        formatted != within,
        "the journal within budget was not formatted"
    );
    assert!(formatted.len() <= BUDGET, "{}", formatted.len());
    // One more makes 16,777,788 bytes, 572 over: returned as written.
    let over = multibyte_padding_journal(1_000, 16_743);
    let kept = format(&file("over.beancount", &over));
    assert!(
        kept == over,
        "formatted to {} bytes, over the budget",
        kept.len()
    );
}

#[test]
fn extreme_price_chains_and_huge_integer_literals_are_refused() {
    // 20 chained `1e4096` prices would exceed the 65,536-bit cap (~19,700 decimal digits).
    let names: Vec<String> = (0u8..=20)
        .map(|i| format!("C{}", char::from(b'A' + i)))
        .collect();
    let mut chain = String::new();
    for i in 0..20 {
        chain.push_str(&format!(
            "P 2026-01-01 {} 1e4096 {}\n",
            names[i],
            names[i + 1]
        ));
    }
    chain.push_str(&format!("2026-01-01 t\n  a  1 {}\n  b\n", names[0]));
    let ledger = load(&[file("chain.journal", &chain)]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    let err = ledger.value("2026-01-01", &names[20]).unwrap_err();
    assert_eq!(err.code, "unsupported-syntax");
    assert_eq!(err.details["construct"], "number-too-large");
    let err = ledger.holdings(&query(&names[20])).unwrap_err();
    assert_eq!(err.code, "unsupported-syntax");
    assert_eq!(err.details["construct"], "number-too-large");

    let digits = "9".repeat(5_000);
    let huge_int = format!("2026-01-01 t\n  a  {digits}\n  b\n");
    let ledger = load(&[file("big.journal", &huge_int)]);
    assert_eq!(ledger.check()[0].code, "unsupported-syntax");
    assert_eq!(ledger.check()[0].details["construct"], "number-too-large");
}

#[test]
fn a_number_of_4097_written_digits_is_read_and_one_of_4098_is_refused() {
    let load_with = |digits: usize| {
        let journal = format!("2026-01-01 t\n  a  {}\n  b\n", "9".repeat(digits));
        load(&[file("digits.journal", &journal)])
    };
    assert!(load_with(4_097).check().is_empty());
    let refused = load_with(4_098);
    assert_eq!(refused.check()[0].code, "unsupported-syntax");
    assert_eq!(refused.check()[0].details["construct"], "number-too-large");
    // The digits count as written, so an exponent adds nothing to them.
    let exponent = load(&[file("e.journal", "2026-01-01 t\n  a  1e4096\n  b\n")]);
    assert!(exponent.check().is_empty());
}

#[test]
fn an_entry_with_thousands_of_errors_is_reported_at_its_header() {
    // Each error used to be placed by reading back to the entry's header: 5,000 of them in one
    // entry took seconds, and 40,000 took many times that.
    let mut duplicates =
        String::from("2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n2026-01-02 * \"t\"\n");
    for i in 0..5_000 {
        duplicates.push_str(&format!("  k{i}: \"1\"\n  k{i}: \"2\"\n"));
    }
    duplicates.push_str("  Assets:A  1 EUR\n    pk: \"1\"\n    pk: \"2\"\n  Assets:B\n");
    let found = load(&[file("dup.beancount", &duplicates)]);
    let lines: Vec<u32> = found.check().iter().map(|f| f.line).collect();
    assert_eq!(lines, vec![3; 5_001]);
    assert_eq!(found.check()[0].details["scope"], "entry");
    assert_eq!(found.check()[5_000].details["scope"], "posting");

    let mut divisions = String::from("2026-01-01 open Assets:A\n2026-01-02 * \"t\"\n");
    for _ in 0..5_000 {
        divisions.push_str("  Assets:A  (1 / 0) EUR\n");
    }
    let found = load(&[file("div.beancount", &divisions)]);
    assert_eq!(found.check().len(), 5_000);
    assert!(found.check().iter().all(|f| f.code == "division-by-zero"));
}

#[test]
fn beancount_extreme_exponents_do_not_oom() {
    // 2,000 chained tiny factors produce exponent -40,000; adding 1 and quantizing stays O(1).
    let mut expr = String::from("(1 + (0.00000000000000000001");
    for _ in 0..2_000 {
        expr.push_str(" * 0.00000000000000000001");
    }
    expr.push_str("))");
    let journal = format!(
        "2026-01-01 open Assets:A\n2026-01-01 open Equity:B\n2026-01-02 * \"tiny\"\n  Assets:A  {expr} EUR\n  Equity:B\n"
    );
    let ledger = load(&[file("tiny.beancount", &journal)]);
    assert!(ledger.check().is_empty(), "{:?}", ledger.check());
    assert_eq!(
        ledger.transactions()[0].postings[0].amounts[0].quantity,
        "1.000000000000000000000000000"
    );
}

#[test]
fn beancount_repeated_implicit_prices_do_not_oom() {
    // The most `plugin` lines a file may have for it is 256 (one more is refused before anything
    // is read), each making the same entries again. 3,907 distinct prices make 1,000,192 entries,
    // past the million the load may hold.
    let mut repeated = String::new();
    for _ in 0..256 {
        repeated.push_str("plugin \"beancount.plugins.implicit_prices\"\n");
    }
    repeated.push_str("2026-01-01 open Assets:A\n2026-01-01 open Assets:B\n");
    for i in 0..3_907 {
        repeated.push_str(&format!(
            "2026-01-02 * \"t{i}\"\n  Assets:A  1 AAA @ {} EUR\n  Assets:B\n",
            i + 2
        ));
    }
    // What the load found before it reached the limit is kept next to the refusal.
    repeated.push_str("2026-01-03 * \"bad\"\n  Assets:A  1 EUR\n  Assets:B  -2 EUR\n");
    let ledger = load(&[file("rep.beancount", &repeated)]);
    let findings = ledger.check();
    assert_eq!(findings[0].code, "unsupported-syntax");
    assert_eq!(findings[0].details["construct"], "implicit-prices-limit");
    let codes: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
    assert_eq!(codes, ["unsupported-syntax", "unbalanced-transaction"]);
    assert!(ledger.transactions().is_empty());
}

#[test]
fn implicit_prices_deduplicates_zero_rates_with_positive_exponent() {
    let journal = concat!(
        "plugin \"beancount.plugins.implicit_prices\"\n",
        "2026-01-01 open Assets:A\n",
        "2026-01-01 open Assets:B\n",
        "2026-01-02 * \"t1\"\n",
        "  Assets:A  0.1 BTC @@ 0 EUR\n",
        "  Assets:B  0 EUR\n",
        "2026-01-02 * \"t2\"\n",
        "  Assets:A  1 BTC @ 0 EUR\n",
        "  Assets:B  0 EUR\n",
    );
    let ledger = load(&[file("zero.beancount", journal)]);
    assert!(ledger.check().is_empty());
    assert_eq!(ledger.prices().len(), 1);
}
