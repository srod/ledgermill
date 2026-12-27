//! `include` in hledger journals: the supplied files are one ledger (spec/includes.md). The trees
//! are the probes of spec/hledger/includes.md, supplied with their paths inside the probe folder.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Ledger, SourceFile, load};
use support::*;

/// The files `names` of `spec/hledger/probes/includes/DIR`, in the order given.
fn probe_set(dir: &str, names: &[&str]) -> Vec<SourceFile> {
    names
        .iter()
        .map(|name| {
            let path = format!(
                "{}/../../spec/hledger/probes/includes/{dir}/{name}",
                env!("CARGO_MANIFEST_DIR")
            );
            file(name, &std::fs::read_to_string(path).unwrap())
        })
        .collect()
}

fn set(files: &[(&str, &str)]) -> Ledger {
    let files: Vec<SourceFile> = files.iter().map(|(n, c)| file(n, c)).collect();
    load(&files)
}

/// `FILE:LINE DESCRIPTION` of each transaction.
fn listed(ledger: &Ledger) -> Vec<String> {
    ledger
        .transactions()
        .iter()
        .map(|t| format!("{}:{} {}", t.source.file, t.source.line, t.description))
        .collect()
}

/// `FILE:LINE CODE` of each finding, then its construct or the path it names.
fn found(ledger: &Ledger) -> Vec<String> {
    ledger
        .check()
        .iter()
        .map(|f| {
            let what = f
                .details
                .get("path")
                .or_else(|| f.details.get("construct"))
                .and_then(|v| v.as_str())
                .map(|w| format!(" {w}"))
                .unwrap_or_default();
            format!("{}:{} {}{what}", f.file, f.line, f.code)
        })
        .collect()
}

#[test]
fn an_included_file_is_read_where_the_directive_stands_wherever_it_is_listed() {
    let files = probe_set(
        "order",
        &["branch/deep/part.journal", "branch/entry.journal", "main.journal"],
    );
    let ledger = load(&files);
    assert_eq!(found(&ledger), Vec::<String>::new());
    assert_eq!(
        listed(&ledger),
        [
            "branch/deep/part.journal:3 Nested earlier date",
            "main.journal:1 Before include",
            "branch/entry.journal:3 Before nested include",
            "branch/deep/part.journal:7 Nested same date",
            "branch/entry.journal:9 After nested include",
            "main.journal:7 After include",
        ]
    );
}
