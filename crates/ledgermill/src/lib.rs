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
mod glob;
mod holdings;
mod include;
mod kind;
mod lines;
mod model;
mod number;
mod parse;
mod period;
mod posting;
mod prices;
mod problem;
mod repeat;
mod tags;
mod valuation;
mod walk;

pub use format::format;
use kind::{Beancount, Hledger, Kind, Lists, Loaded, Mixed};
pub use model::*;

/// A loaded ledger. Freed by drop.
///
/// It is one of three kinds: hledger, Beancount, or both. A set of files can hold two ledgers: all
/// the Beancount files together are one, and all the hledger files together are one
/// (spec/beancount/several-files.md). Such a `Ledger` lists the merged transactions, postings,
/// prices and findings, and answers `at_cost`, `value` and `holdings` from the two ledgers. A set of
/// one ledger is that ledger.
#[derive(Debug, Default)]
pub struct Ledger {
    postings: Vec<FlatPosting>,
    kind: Kind,
}

impl Ledger {
    /// The names of the five account roots (`Assets`, `Liabilities`, `Equity`, `Income`, `Expenses`
    /// unless the file renames them), so a caller can tell which root of an account is which.
    ///
    /// Beancount: the names the root file (the first Beancount start, see [`load`]) ends with, as
    /// `option "name_assets" "Actifs"` and the four like it set them; the ledger's, whatever the
    /// other files say, though each file's accounts are checked against its own names
    /// (spec/beancount/root-names.md). They are read from the text, so they are there even when the
    /// ledger has findings. If there is no root, the default names are used. The only name option left out is one with a backslash in the value
    /// (ledgermill refuses it and cannot read the name); the other refused ones, a name two roots hold at
    /// once or one that starts with a capital outside ASCII, are counted as the reference sets them. hledger has no roots: `None`, and so for a set of no file. A set of both ledgers
    /// gives the Beancount ledger's.
    pub fn roots(&self) -> Option<&AccountRoots> {
        match &self.kind {
            Kind::Hledger(_) => None,
            Kind::Beancount(ledger) => Some(&ledger.roots),
            Kind::Mixed(mixed) => Some(&mixed.beancount.roots),
        }
    }

    /// Transactions by date, then source order. For hledger, source order is the order read:
    /// each included file where its directive stands. For Beancount, ties are in manifest order
    /// of the source file, then by line, independent of include discovery order.
    ///
    /// A set of several ledgers (see [`load`]): by date, then the position in `files` of the
    /// transaction's file, then the order of its own ledger. An included hledger file takes
    /// the position of the starting file that read it.
    pub fn transactions(&self) -> &[Transaction] {
        &self.lists().transactions
    }

    /// One row per posting and commodity, with the header fields of its transaction.
    ///
    /// Beancount: booked postings, by date, then file and line. hledger: by date, then the order
    /// the files were read; the postings of a transaction as written; the commodities of a
    /// posting in code point order (spec/hledger/postings-flat.md). A transaction with a line that
    /// was refused, or that was dropped, gives no rows, as in `transactions()`. A set of several
    /// ledgers: by date, then the position in `files` of the posting's file (of its start, as in
    /// `transactions()`), then the order of its own ledger.
    pub fn postings(&self) -> &[FlatPosting] {
        &self.postings
    }

    /// The `P` directives of the files, as `hledger prices` lists them (hledger only).
    ///
    /// Sorted by date; directives with the same date stay in the order they were read, which is
    /// the starting files as given (see [`load`]), each from top to bottom with its included files
    /// where their directives stand (spec/hledger/prices-list.md). Prices are not
    /// taken from the transactions. A directive whose rate is followed by a price, a lot or a label
    /// is refused with an `unsupported-syntax` finding (`price-annotation`) and not listed.
    ///
    /// Beancount: the `price` directives, sorted by date, then line, then discovery order (as
    /// the `prices` table lists them: spec/beancount/price-table.md). Nothing is dropped:
    /// a directive written twice is listed twice. `rate.quantity` is the number as `number(amount)`
    /// prints it, so a rate below 0.000001 has an exponent (`1E-7`). Empty when the file has an
    /// `unsupported-syntax` finding: a Beancount file with a refused construct lists nothing.
    ///
    /// A set of several ledgers (see [`load`]): by date, then the position in `files` of the
    /// directive's file (of its start, as in `transactions()`), then the order of its own ledger.
    /// The Beancount ledger's own order is the price table's: date, line, file.
    pub fn prices(&self) -> &[PriceDirective] {
        &self.lists().price_list
    }

    /// Problems found while loading, in the order the reference tool meets them, which is not line
    /// order: the first error is therefore the reference's first error.
    ///
    /// hledger: tree by tree, a tree being a starting file and the files it includes (see
    /// [`load`]; hledger stops at the first error). In a tree: what the lines gave (`parse-error`,
    /// `unsupported-syntax`, `include-not-found`, `include-outside-set`, `include-cycle`), in the
    /// order read, each on its own file and line; then the
    /// problems of the transactions without a balance assignment (`unbalanced-transaction`), in
    /// the order read; then the walk over the postings by date, ties in the order read
    /// (spec/hledger/assertion-failures.md): the `assertion-failed` findings of plain postings
    /// and, for a transaction with an assignment, taken as a block at its date, its
    /// `assignment-with-posting-date`, its `assertion-failed` and then its own
    /// `unbalanced-transaction`. A tree with a line or a file that was not read is not walked, as
    /// its balances would be wrong. A `=` or `~` rule is read and left out, with an `ignored-syntax`
    /// warning on its header line (`automated-rule`, `periodic-rule`), in line order with the
    /// errors of that file; it never changes the verdict (spec/hledger/rules-ignored.md).
    ///
    /// Beancount: include failures are reported on the referring line, except `include-conflict`,
    /// which names the conflicting file at line 0. Otherwise findings are in the order
    /// `bean-check` prints them, which is not line order: by step (parsing,
    /// booking, pads, balance assertions, then the validations), and within a step by date, with a
    /// `balance` before the rest of its day (spec/beancount/check-order.md). A warning
    /// (`ignored-syntax`) comes before the errors.
    ///
    /// A set of several ledgers (see [`load`]): each ledger's findings in the order above, stable-sorted
    /// by the position in `files` of the finding's `file`, or of the file its hledger tree started
    /// from (a finding whose file is not in the set
    /// takes the position of its ledger's first file), so a ledger's own order is kept within a file.
    /// The Beancount ledger's findings stay one block in its own order, placed by the file of its
    /// first finding.
    pub fn check(&self) -> &[Finding] {
        &self.lists().findings
    }

    fn lists(&self) -> &Lists {
        match &self.kind {
            Kind::Hledger(ledger) => &ledger.lists,
            Kind::Beancount(ledger) => &ledger.lists,
            Kind::Mixed(mixed) => &mixed.lists,
        }
    }
}

impl From<Loaded<Hledger>> for Ledger {
    fn from(loaded: Loaded<Hledger>) -> Self {
        Ledger {
            postings: loaded.postings,
            kind: Kind::Hledger(loaded.ledger),
        }
    }
}

impl From<Loaded<Beancount>> for Ledger {
    fn from(loaded: Loaded<Beancount>) -> Self {
        Ledger {
            postings: loaded.postings,
            kind: Kind::Beancount(loaded.ledger),
        }
    }
}

/// Parse the given files, in order.
///
/// `.beancount` and `.bean` files form one Beancount ledger; the rest form one hledger ledger.
/// Both resolve relative includes from the supplied files of the same format, never from disk.
/// Reading starts from the files no other file includes, in manifest order. Each file counts once.
///
/// Beancount resolves `include` breadth-first, with wildcard matches in manifest order.
/// Only the first start supplies ledger-wide options and plugins. Each file retains its own
/// source locations and account names. In a Beancount set with includes, identical copies with
/// one normalised path keep their first supplied name and position. Different contents at that
/// path cause `include-conflict`. `!include` is ignored in Beancount.
///
/// hledger resolves `include` and `!include` where written, with wildcard matches in path order.
/// Refused as `unsupported-syntax` (construct
/// `include`): numeric ranges `<n-m>`, classes of one character, classes that name `/`, a POSIX
/// class or a negation followed by `-`, `**` other than one `**/` or last `**.EXT`, two directories after `**/`, a dot
/// wildcard naming a directory, `..` after a wildcard, and `**` next to dot names. A set that
/// makes includes exceed their work budget gets `include-limit` (spec/includes.md).
///
/// With two ledgers, `transactions()`, `postings()` and `prices()` are sorted by date,
/// ties by the position of the item's file in `files`, then in the order of its own ledger;
/// `check()` lists each ledger's findings sorted by the position of their file in `files`;
/// `at_cost`, `value` and `holdings` are answered by each ledger and combined (see their docs).
/// A failed include, a refused construct or a parse error in a Beancount file leaves the
/// Beancount ledger with findings but no entries (spec/beancount/several-files.md).
pub fn load(files: &[SourceFile]) -> Ledger {
    let mut beancount: Vec<&SourceFile> = Vec::new();
    let mut hledger: Vec<&SourceFile> = Vec::new();
    // The position of each format's first file, which orders the two ledgers of a mix.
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
    let beancount = beancount_at.map(|at| Beancount::load(&beancount, at));
    let hledger = hledger_at.map(|at| Hledger::load(&hledger, at));
    match (hledger, beancount) {
        (Some(hledger), Some(beancount)) => {
            let (mixed, postings) = Mixed::new(files, hledger, beancount);
            Ledger {
                postings,
                kind: Kind::Mixed(Box::new(mixed)),
            }
        }
        (Some(hledger), None) => hledger.into(),
        (None, Some(beancount)) => beancount.into(),
        // No file at all is an empty hledger ledger.
        (None, None) => Ledger::default(),
    }
}
