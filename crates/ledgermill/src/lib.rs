//! ledgermill core: loads ledger sources from memory and answers through typed values.
//!
//! Portable by design: no file access, no JS types. `load` never fails; problems become findings.

mod alias;
mod amount;
mod balance;
mod balances;
mod beancount;
mod chars;
mod cost;
mod cursor;
mod date;
mod decimal;
mod diagnostic;
mod exact;
mod flat;
mod format;
mod holdings;
mod model;
mod number;
mod parse;
mod period;
mod posting;
mod prices;
mod problem;
mod tags;
mod valuation;
mod walk;

use exact::Exact;
pub use format::format;
pub use model::*;

/// A loaded ledger. Freed by drop.
///
/// Besides the public lists it keeps what `at_cost`, `value` and `holdings` need (hledger): every `P`
/// line and the exact amounts and dates of each transaction, so that those questions read nothing
/// again. A Beancount ledger answers them from its public lists.
///
/// A set of files can hold two ledgers: all the Beancount files together are one, and all the
/// hledger files together are one (spec/beancount/several-files.md). Such a `Ledger` keeps the
/// ledgers it was built from as `parts`, lists the merged transactions, postings, prices and
/// findings, and answers `at_cost`, `value` and `holdings` from its parts. A set of one ledger is
/// that ledger, as it always was.
#[derive(Debug, Default)]
pub struct Ledger {
    transactions: Vec<Transaction>,
    postings: Vec<FlatPosting>,
    findings: Vec<Finding>,
    /// Parallel to `transactions` (hledger): the exact amounts, dates and cost tags, for `at_cost`,
    /// `value` and `holdings`.
    exact: Vec<Exact>,
    /// Every `P` line, in parse order (hledger).
    prices: Vec<prices::Price>,
    /// The same lines as `prices()` gives them: sorted by date.
    price_list: Vec<PriceDirective>,
    beancount: bool,
    /// The ledgers of a set of several, in the order of the manifest position of their first file;
    /// empty for a set of one ledger.
    parts: Vec<Ledger>,
    /// With `parts`, parallel to `transactions`: the part a merged transaction comes from and its
    /// index in that part's `transactions`.
    origin: Vec<(usize, usize)>,
    /// The account roots of the Beancount ledger, when there is one.
    roots: Option<AccountRoots>,
}

impl Ledger {
    /// The names of the five account roots (`Assets`, `Liabilities`, `Equity`, `Income`, `Expenses`
    /// unless the file renames them), so a caller can tell which root of an account is which.
    ///
    /// Beancount: the names the root file (the first Beancount file of `files`) ends with, as
    /// `option "name_assets" "Actifs"` and the four like it set them; the ledger's, whatever the
    /// other files say, though each file's accounts are checked against its own names
    /// (spec/beancount/root-names.md). They are read from the text, so they are there even when the
    /// ledger has findings. The only name option left out is one with a backslash in the value
    /// (ledgermill refuses it and cannot read the name); the other refused ones, a name two roots hold at
    /// once or one that starts with a capital outside ASCII, are counted as the reference sets them. hledger has no roots: `None`, and so for a set of no file. A set of both ledgers
    /// gives the Beancount ledger's.
    pub fn roots(&self) -> Option<&AccountRoots> {
        self.roots.as_ref()
    }

    /// Transactions in the order the reference tool prints them: by date, then source order.
    ///
    /// A set of several ledgers (see [`load`]): by date, then the position in `files` of the
    /// transaction's file, then the order of its own ledger.
    pub fn transactions(&self) -> &[Transaction] {
        &self.transactions
    }

    /// One row per posting and commodity, with the header fields of its transaction.
    ///
    /// Beancount: booked postings, by date, then file and line. hledger: by date, then the order
    /// the files were read; the postings of a transaction as written; the commodities of a
    /// posting in code point order (spec/hledger/postings-flat.md). A transaction with a line that
    /// was refused, or that was dropped, gives no rows, as in `transactions()`. A set of several
    /// ledgers: by date, then the position in `files` of the posting's file, then the order of its
    /// own ledger.
    pub fn postings(&self) -> &[FlatPosting] {
        &self.postings
    }

    /// The `P` directives of the files, as `hledger prices` lists them (hledger only).
    ///
    /// Sorted by date; directives with the same date stay in the order they were read, which is
    /// the files as given, each from top to bottom (spec/hledger/prices-list.md). Prices are not
    /// taken from the transactions. A directive whose rate is followed by a price, a lot or a label
    /// is refused with an `unsupported-syntax` finding (`price-annotation`) and not listed.
    ///
    /// Beancount: the `price` directives, sorted by date, the same date in the order written (a stable
    /// sort, as the `prices` table lists them: spec/beancount/price-table.md). Nothing is dropped:
    /// a directive written twice is listed twice. `rate.quantity` is the number as `number(amount)`
    /// prints it, so a rate below 0.000001 has an exponent (`1E-7`). Empty when the file has an
    /// `unsupported-syntax` finding: a Beancount file with a refused construct lists nothing.
    ///
    /// A set of several ledgers (see [`load`]): by date, then the position in `files` of the
    /// directive's file, then the order of its own ledger. The Beancount ledger's own order is the
    /// price table's: date, line, file.
    pub fn prices(&self) -> &[PriceDirective] {
        &self.price_list
    }

    /// Problems found while loading, in the order the reference tool meets them, which is not line
    /// order: the first error is therefore the reference's first error.
    ///
    /// hledger: file by file, as given (hledger stops at the first file that has an error). In a
    /// file: what the lines gave (`parse-error`, `unsupported-syntax`), in line order; then the
    /// problems of the transactions without a balance assignment (`unbalanced-transaction`), in
    /// file order; then the walk over the postings by date, ties by position in the file
    /// (spec/hledger/assertion-failures.md): the `assertion-failed` findings of plain postings
    /// and, for a transaction with an assignment, taken as a block at its date, its
    /// `assignment-with-posting-date`, its `assertion-failed` and then its own
    /// `unbalanced-transaction`. A file with a line that was not read is not walked, as its
    /// balances would be wrong. A `=` or `~` rule is read and left out, with an `ignored-syntax`
    /// warning on its header line (`automated-rule`, `periodic-rule`), in line order with the
    /// errors of that file; it never changes the verdict (spec/hledger/rules-ignored.md).
    ///
    /// Beancount: in the order `bean-check` prints them, which is not line order: by step (parsing,
    /// booking, pads, balance assertions, then the validations), and within a step by date, with a
    /// `balance` before the rest of its day (spec/beancount/check-order.md). A warning
    /// (`ignored-syntax`) comes before the errors.
    ///
    /// A set of several ledgers (see [`load`]): each ledger's findings in the order above, stable-sorted
    /// by the position in `files` of the finding's `file` (a finding whose file is not in the set
    /// takes the position of its ledger's first file), so a ledger's own order is kept within a file.
    /// The Beancount ledger's findings stay one block in its own order, placed by the file of its
    /// first finding.
    pub fn check(&self) -> &[Finding] {
        &self.findings
    }

    /// What each part answers, put back in the order of `transactions()` (a set of several ledgers).
    /// The error is the first part's.
    pub(crate) fn ask_parts(
        &self,
        ask: impl Fn(&Ledger) -> Result<Vec<Transaction>, Finding>,
    ) -> Result<Vec<Transaction>, Finding> {
        let mut answers = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            answers.push(ask(part)?.into_iter().map(Some).collect::<Vec<_>>());
        }
        Ok(self
            .origin
            .iter()
            .filter_map(|&(part, i)| answers.get_mut(part)?.get_mut(i)?.take())
            .collect())
    }
}

/// Parse the given files, in order.
///
/// `.beancount` and `.bean` files are Beancount, everything else is hledger. All the Beancount
/// files together are one ledger, read in the order given (an `include` is still refused): `open` and
/// `close`, pads, balance assertions and prices apply across them; the first is the root, and only
/// its options and `plugin` lines count, for all the files. All the hledger files together are
/// one ledger. With two ledgers, `transactions()`, `postings()` and `prices()` are sorted by date,
/// ties by the position of the item's file in `files`, then in the order of its own ledger;
/// `check()` lists each ledger's findings sorted by the position of their file in `files`;
/// `at_cost`, `value` and `holdings` are answered by each ledger and combined (see their docs).
/// A refused construct or a parse error in a Beancount file refuses the Beancount ledger, which
/// lists nothing (spec/beancount/several-files.md).
pub fn load(files: &[SourceFile]) -> Ledger {
    // Each ledger with the position of its first file, which orders the ledgers.
    let mut ledgers: Vec<(usize, Ledger)> = Vec::new();
    let mut beancount: Vec<&SourceFile> = Vec::new();
    let mut hledger: Vec<&SourceFile> = Vec::new();
    let (mut beancount_at, mut hledger_at) = (None, None);
    for (position, file) in files.iter().enumerate() {
        if beancount::is_beancount(&file.name) {
            beancount_at.get_or_insert(position);
            beancount.push(file);
        } else {
            hledger_at.get_or_insert(position);
            hledger.push(file);
        }
    }
    if let Some(position) = beancount_at {
        ledgers.push((position, beancount_ledger(beancount::load(&beancount))));
    }
    if let Some(position) = hledger_at {
        ledgers.push((position, load_hledger(&hledger)));
    }
    ledgers.sort_by_key(|(position, _)| *position);
    if ledgers.len() > 1 {
        return merge_ledgers(files, ledgers);
    }
    // One ledger, or no file at all: an empty hledger ledger.
    ledgers
        .pop()
        .map_or_else(|| load_hledger(&[]), |(_, ledger)| ledger)
}

/// The ledger of loaded Beancount files.
fn beancount_ledger(loaded: beancount::Loaded) -> Ledger {
    Ledger {
        postings: loaded.postings,
        transactions: loaded.transactions,
        findings: loaded.findings,
        price_list: loaded.prices,
        roots: Some(loaded.roots),
        beancount: true,
        ..Ledger::default()
    }
}

/// Position in `files` of the first file with each name.
fn file_positions(files: &[SourceFile]) -> foldhash::HashMap<&str, usize> {
    let mut positions = foldhash::HashMap::default();
    for (at, file) in files.iter().enumerate() {
        positions.entry(file.name.as_str()).or_insert(at);
    }
    positions
}

/// `(part, index)` of the items of every part, sorted by `(date, position of their file)`. `keys`
/// gives the `(date, file)` of each item of a part; the sort is stable, so the rest of the order is
/// each ledger's own.
fn merged_order(
    positions: &foldhash::HashMap<&str, usize>,
    parts: &[(usize, Ledger)],
    keys: impl for<'a> Fn(&'a Ledger) -> Vec<(&'a str, &'a str)>,
) -> Vec<(usize, usize)> {
    let mut keyed: Vec<(&str, usize, (usize, usize))> = Vec::new();
    for (part, (first, ledger)) in parts.iter().enumerate() {
        for (i, (date, file)) in keys(ledger).into_iter().enumerate() {
            let at = positions.get(file).copied().unwrap_or(*first);
            keyed.push((date, at, (part, i)));
        }
    }
    keyed.sort_by(|x, y| (x.0, x.1).cmp(&(y.0, y.1)));
    keyed.into_iter().map(|(_, _, at)| at).collect()
}

/// A ledger made of several, which are given in the order of their first file's position.
fn merge_ledgers(files: &[SourceFile], mut parts: Vec<(usize, Ledger)>) -> Ledger {
    let positions = file_positions(files);
    let origin = merged_order(&positions, &parts, |l| {
        l.transactions
            .iter()
            .map(|t| (t.date.as_str(), t.source.file.as_str()))
            .collect()
    });
    let part = |at: usize| parts.get(at).map(|(_, ledger)| ledger);
    let transactions = origin
        .iter()
        .filter_map(|&(at, i)| part(at)?.transactions.get(i).cloned())
        .collect();
    let posting_order = merged_order(&positions, &parts, |l| {
        l.postings
            .iter()
            .map(|p| (p.date.as_str(), p.file.as_str()))
            .collect()
    });
    let price_list = merged_order(&positions, &parts, |l| {
        l.price_list
            .iter()
            .map(|p| (p.date.as_str(), p.file.as_str()))
            .collect()
    })
    .into_iter()
    .filter_map(|(at, i)| part(at)?.price_list.get(i).cloned())
    .collect();
    let mut findings: Vec<(usize, Finding)> = Vec::new();
    for (first, ledger) in &parts {
        // The checks of the Beancount ledger run over all its files at once, so its findings keep
        // their order as one block, where its first finding's file stands.
        let block = ledger
            .beancount
            .then(|| ledger.findings.first())
            .flatten()
            .map(|f| positions.get(f.file.as_str()).copied().unwrap_or(*first));
        for f in &ledger.findings {
            let at =
                block.unwrap_or_else(|| positions.get(f.file.as_str()).copied().unwrap_or(*first));
            findings.push((at, f.clone()));
        }
    }
    findings.sort_by_key(|(position, _)| *position);
    // Move postings out of the parts (the parts answer `postings()` no more) without cloning.
    let mut taken_postings: Vec<Vec<Option<FlatPosting>>> = parts
        .iter_mut()
        .map(|(_, ledger)| {
            std::mem::take(&mut ledger.postings)
                .into_iter()
                .map(Some)
                .collect()
        })
        .collect();
    let postings = posting_order
        .into_iter()
        .filter_map(|(at, i)| taken_postings.get_mut(at)?.get_mut(i)?.take())
        .collect();
    Ledger {
        transactions,
        postings,
        findings: findings.into_iter().map(|(_, f)| f).collect(),
        price_list,
        roots: parts.iter().find_map(|(_, ledger)| ledger.roots.clone()),
        parts: parts.into_iter().map(|(_, ledger)| ledger).collect(),
        origin,
        ..Ledger::default()
    }
}

fn load_hledger(files: &[&SourceFile]) -> Ledger {
    let mut out = parse::Output::new(files.iter().map(|f| f.content.len()).sum());
    for (index, file) in files.iter().enumerate() {
        parse::parse_file(index, file, &mut out);
    }
    hledger_ledger(out)
}

/// The ledger of parsed hledger files.
fn hledger_ledger(mut out: parse::Output) -> Ledger {
    // The sort is stable: same date keeps file order, then line order. Findings stay in the order
    // they were made in, which is hledger's: file by file; in each file what the lines gave, the
    // problems of plain transactions, then the walk's.
    out.transactions.sort_by_key(|(_, _, _, date)| *date);
    let count = out.transactions.len();
    let row_count = out
        .transactions
        .iter()
        .map(|(_, _, rows, _)| rows.len())
        .sum();
    let mut transactions = Vec::with_capacity(count);
    let mut exact = Vec::with_capacity(count);
    let mut postings = Vec::with_capacity(row_count);
    for (transaction, kept, rows, _) in out.transactions {
        transactions.push(transaction);
        exact.push(kept);
        postings.extend(rows);
    }
    let mut listed: Vec<&prices::Price> = out.prices.iter().collect();
    listed.sort_by_key(|p| p.date);
    let price_list = listed
        .into_iter()
        .map(|p| PriceDirective {
            date: p.date.to_string(),
            commodity: p.from.clone(),
            rate: Quantity {
                commodity: p.to.clone(),
                quantity: p.listed.to_string(),
            },
            file: p.file.clone(),
            line: p.line,
        })
        .collect();
    Ledger {
        transactions,
        postings,
        exact,
        prices: out.prices,
        price_list,
        findings: out.findings.into_iter().map(|(_, f)| f).collect(),
        ..Ledger::default()
    }
}
