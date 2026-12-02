//! The names of the account roots, which the five `name_*` options change from their line on
//! (spec/beancount/root-names.md). They are tracked here, from the text of a file, because the
//! parser we build on refuses some names the reference accepts and a name given to two roots.

use super::text::{nothing_more, string_at};
use crate::model::AccountRoots;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// The options that rename a root, in the order of the names.
const OPTIONS: [&str; 5] = [
    "name_assets",
    "name_liabilities",
    "name_equity",
    "name_income",
    "name_expenses",
];

type Five = [String; 5];

/// The names in force on one line.
pub(super) struct Names<'a>(&'a Five);

impl Names<'_> {
    /// `A, B, C, D or E`, for a message.
    pub(super) fn describe(&self) -> String {
        let [first, second, third, fourth, last] = self.0;
        format!("{first}, {second}, {third}, {fourth} or {last}")
    }
}

/// Whether `option` renames a root.
pub(super) fn is_option(option: &str) -> bool {
    OPTIONS.contains(&option)
}

/// The reference's rule for a root name: a capital letter, then letters, decimal digits and `-`.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.general_category() == GeneralCategory::UppercaseLetter)
        && chars.all(|c| {
            c == '-'
                || c.general_category_group() == GeneralCategoryGroup::Letter
                || c.general_category() == GeneralCategory::DecimalNumber
        })
}

/// What a `name_*` option line did.
pub(super) enum Outcome {
    /// The name is set (or the line is the parser's to reject, as it is not two strings).
    Fine,
    /// The value is not a root name: the reference reports an error on the line.
    NotAName,
    /// The reference accepts it and ledgermill cannot: a backslash in the value, a name that
    /// starts with a capital outside ASCII, or a name another root has now.
    Unsupported,
}

/// The names of the roots as the lines of one file set them.
pub(super) struct Roots {
    /// The names after each option that set one, with its line.
    steps: Vec<(u32, Five)>,
    start: Five,
    now: Five,
}

impl Roots {
    pub(super) fn new() -> Self {
        let defaults = ["Assets", "Liabilities", "Equity", "Income", "Expenses"].map(String::from);
        Self {
            steps: Vec::new(),
            start: defaults.clone(),
            now: defaults,
        }
    }

    /// Read the `name_*` option on `line` (`raw` is that line, which starts with `option`).
    pub(super) fn option(&mut self, line: u32, raw: &str) -> Outcome {
        let Some((option, rest)) = raw
            .strip_prefix("option")
            .and_then(|r| r.trim_start_matches([' ', '\t']).strip_prefix('"'))
            .and_then(string_at)
        else {
            return Outcome::Fine;
        };
        let Some(root) = OPTIONS.iter().position(|o| *o == option) else {
            return Outcome::Fine;
        };
        let Some((value, rest)) = rest
            .trim_start_matches([' ', '\t'])
            .strip_prefix('"')
            .and_then(string_at)
        else {
            return Outcome::Fine;
        };
        if !nothing_more(rest) {
            return Outcome::Fine;
        }
        if value.contains('\\') {
            return Outcome::Unsupported;
        }
        if !is_name(value) {
            return Outcome::NotAName;
        }
        // The reference applies the name whatever else holds it; ledgermill refuses the ledger.
        let taken = self
            .now
            .iter()
            .enumerate()
            .any(|(other, name)| other != root && name == value);
        if let Some(slot) = self.now.get_mut(root) {
            *slot = value.to_string();
        }
        self.steps.push((line, self.now.clone()));
        if taken || !value.starts_with(|c: char| c.is_ascii_uppercase()) {
            Outcome::Unsupported
        } else {
            Outcome::Fine
        }
    }

    /// The names the file ends with.
    pub(super) fn finished(&self) -> AccountRoots {
        let [assets, liabilities, equity, income, expenses] = self.now.clone();
        AccountRoots {
            assets,
            liabilities,
            equity,
            income,
            expenses,
        }
    }

    /// The names in force on `line`: those the options above it set.
    pub(super) fn on(&self, line: u32) -> Names<'_> {
        let above = self.steps.partition_point(|(at, _)| *at < line);
        let names = above
            .checked_sub(1)
            .and_then(|i| self.steps.get(i))
            .map_or(&self.start, |(_, names)| names);
        Names(names)
    }
}
