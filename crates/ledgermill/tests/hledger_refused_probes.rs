//! Each probe in spec/hledger/probes/refused must produce an `unsupported-syntax` error.
//! The test reads the directory at runtime, so it covers new probes automatically.
//! The comparison harness skips this directory.
// Integration tests are compiled outside `cfg(test)`; a panic here is a failed test.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use ledgermill::{Severity, load};
use serde_json::json;
use std::path::PathBuf;
use support::*;

/// The target of the refused include probe is accepted on its own.
const INCLUDE_TARGET: &str = "include-target.journal";

#[test]
fn standalone_rules_files_are_refused_even_with_journal_content() {
    let content = "2026-07-14 Market stall\n    expenses:produce  7 EUR\n    assets:purse\n";
    for name in ["x.rules", "X.RULES", "bank.csv.rules"] {
        let ledger = load(&[file(name, content)]);
        let findings = ledger.check();
        assert_eq!(
            (findings.len(), ledger.transactions().len()),
            (1, 0),
            "{name}: expected one finding and no transactions"
        );
        let finding = &findings[0];
        assert_eq!(finding.file, name);
        assert_eq!(finding.line, 1, "{name}");
        assert_eq!(finding.code, "unsupported-syntax", "{name}");
        assert_eq!(finding.severity, Severity::Error, "{name}");
        assert_eq!(finding.details["construct"], "csv", "{name}");
    }
}

#[test]
fn every_refused_probe_is_refused() {
    let dir: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "../../spec/hledger/probes/refused",
    ]
    .iter()
    .collect();
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if name == INCLUDE_TARGET {
            continue;
        }
        let content = std::fs::read_to_string(&path).unwrap();
        let refused = findings(&name, &content)
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["code"] == "unsupported-syntax" && f["severity"] == "error");
        assert!(refused, "{name}: no unsupported-syntax error");
        // A file in a format ledgermill does not read gives one finding, on line 1, and nothing else.
        let foreign = [
            ("timeclock.timeclock", "timeclock"),
            ("timedot.timedot", "timedot"),
            ("csv.csv", "csv"),
            ("csv.csv.rules", "csv"),
        ];
        if let Some((_, construct)) = foreign.iter().find(|(file, _)| *file == name) {
            assert_eq!(
                short_findings(&name, &content),
                json!([[1, "unsupported-syntax", construct]]),
                "{name}"
            );
            assert_eq!(transactions(&name, &content), json!([]), "{name}");
        }
        checked += 1;
    }
    assert!(checked > 0, "no probe found in {}", dir.display());
}

#[test]
fn the_companions_are_there() {
    for name in [INCLUDE_TARGET, "csv.csv.rules"] {
        let path: PathBuf = [
            env!("CARGO_MANIFEST_DIR"),
            "../../spec/hledger/probes/refused",
            name,
        ]
        .iter()
        .collect();
        assert!(path.is_file(), "{name} is listed but missing");
    }
}
