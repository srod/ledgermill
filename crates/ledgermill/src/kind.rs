//! The kinds of ledger a set of files loads into: hledger, Beancount, or one of each.
//!
//! Each kind holds only what it can answer from, so an hledger ledger with account roots, or a
//! mix inside a mix, cannot be built. `at_cost`, `value` and `holdings` of each are in the module
//! of the question.

use crate::diagnostic::{
    INCLUDE_CONFLICT, INCLUDE_CYCLE, INCLUDE_NOT_FOUND, INCLUDE_OUTSIDE_SET, UNSUPPORTED_SYNTAX,
};
use crate::exact::Exact;
use crate::model::{
    AccountRoots, Finding, FlatPosting, PriceDirective, Quantity, Severity, SourceFile, Transaction,
};
use crate::{beancount, parse, prices};
use foldhash::HashMap;

#[derive(Debug)]
pub(crate) enum Kind {
    Hledger(Hledger),
    Beancount(Beancount),
    /// Boxed: it holds both of the others.
    Mixed(Box<Mixed>),
}

/// No file at all is an empty hledger ledger.
impl Default for Kind {
    fn default() -> Self {
        Kind::Hledger(Hledger::default())
    }
}

/// The public lists of a ledger, but for its postings: `Ledger` holds those once, as no answer
/// reads them.
#[derive(Debug, Default)]
pub(crate) struct Lists {
    pub transactions: Vec<Transaction>,
    /// The `P` or `price` lines as `prices()` gives them: sorted by date.
    pub price_list: Vec<PriceDirective>,
    pub findings: Vec<Finding>,
}

/// All the hledger files of a set.
#[derive(Debug, Default)]
pub(crate) struct Hledger {
    pub lists: Lists,
    /// Parallel to `lists.transactions`: the exact amounts, dates and cost tags, so that
    /// `at_cost`, `value` and `holdings` read nothing again.
    pub exact: Vec<Exact>,
    /// Every `P` line, in parse order.
    pub prices: Vec<prices::Price>,
}

/// All the Beancount files of a set. It answers from its public lists.
#[derive(Debug)]
pub(crate) struct Beancount {
    pub lists: Lists,
    pub roots: AccountRoots,
    pub holding_ranks: HashMap<String, usize>,
}

/// One ledger of each format (spec/beancount/several-files.md): the merged lists, and the two
/// ledgers, which answer `at_cost`, `value` and `holdings`.
#[derive(Debug)]
pub(crate) struct Mixed {
    pub lists: Lists,
    pub hledger: Hledger,
    pub beancount: Beancount,
    /// The format of the ledger whose first file comes first in the set: it is asked first.
    pub first: Format,
    /// Parallel to `lists.transactions`: the ledger a merged transaction comes from and its index
    /// in that ledger's transactions.
    origin: Vec<(Format, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    Hledger,
    Beancount,
}

impl Format {
    /// Both values, each given for its format, with `self`'s before the other's.
    pub fn in_order<T>(self, hledger: T, beancount: T) -> [T; 2] {
        match self {
            Format::Hledger => [hledger, beancount],
            Format::Beancount => [beancount, hledger],
        }
    }
}

/// A loaded ledger of one format with its postings, and the position in the set of its first file.
pub(crate) struct Loaded<L> {
    pub ledger: L,
    pub postings: Vec<FlatPosting>,
    pub first_file: usize,
    /// For each file read through an `include`, the name of the file its tree starts from,
    /// whose place in the set its items take. Empty for Beancount.
    pub starts: HashMap<String, String>,
}

impl Hledger {
    pub fn load(files: &[&SourceFile], first_file: usize) -> Loaded<Hledger> {
        let mut out = parse::Output::new(files.iter().map(|f| f.content.len()).sum());
        let children = parse::parse_files(files, &mut out);
        let mut loaded = Hledger::from_parsed(out, first_file);
        loaded.starts = children
            .into_iter()
            .map(|(file, start)| (files[file].name.clone(), files[start].name.clone()))
            .collect();
        loaded
    }

    /// The ledger of parsed hledger files.
    pub fn from_parsed(mut out: parse::Output, first_file: usize) -> Loaded<Hledger> {
        // The sort is stable: same date keeps the order read. Findings stay in the order they
        // were made in, which is hledger's: tree by tree; in each what the lines gave, the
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
        Loaded {
            ledger: Hledger {
                lists: Lists {
                    transactions,
                    price_list,
                    findings: out.findings.into_iter().map(|(_, f)| f).collect(),
                },
                exact,
                prices: out.prices,
            },
            postings,
            first_file,
            starts: HashMap::default(),
        }
    }
}

impl Beancount {
    pub fn load(files: &[&SourceFile], first_file: usize) -> Loaded<Beancount> {
        Beancount::from_loaded(beancount::load(files), first_file)
    }

    /// The ledger of loaded Beancount files.
    pub fn from_loaded(loaded: beancount::Loaded, first_file: usize) -> Loaded<Beancount> {
        Loaded {
            ledger: Beancount {
                lists: Lists {
                    transactions: loaded.transactions,
                    price_list: loaded.prices,
                    findings: loaded.findings,
                },
                roots: loaded.roots,
                holding_ranks: loaded.holding_ranks,
            },
            postings: loaded.postings,
            first_file,
            starts: HashMap::default(),
        }
    }

    /// A refusal or a failed include leaves no Beancount ledger to value.
    pub fn refusal(&self) -> Option<Finding> {
        self.lists
            .findings
            .iter()
            .find(|f| {
                f.severity == Severity::Error
                    && matches!(
                        f.code.as_str(),
                        UNSUPPORTED_SYNTAX
                            | INCLUDE_NOT_FOUND
                            | INCLUDE_OUTSIDE_SET
                            | INCLUDE_CYCLE
                            | INCLUDE_CONFLICT
                    )
            })
            .cloned()
    }
}

impl Mixed {
    /// The mix of two ledgers and its postings. `files` is the whole set, whose order breaks the
    /// ties between the ledgers.
    pub fn new(
        files: &[SourceFile],
        hledger: Loaded<Hledger>,
        beancount: Loaded<Beancount>,
    ) -> (Mixed, Vec<FlatPosting>) {
        let positions = file_positions(files, &hledger.starts);
        let first = if beancount.first_file < hledger.first_file {
            Format::Beancount
        } else {
            Format::Hledger
        };
        let (h, b) = (&hledger.ledger.lists, &beancount.ledger.lists);
        let (h_at, b_at) = (hledger.first_file, beancount.first_file);
        let origin = merged_order(
            &positions,
            first,
            (h_at, &h.transactions),
            (b_at, &b.transactions),
            |t| (&t.date, &t.source.file),
        );
        let transactions = cloned_in(&origin, &h.transactions, &b.transactions);
        let posting_order = merged_order(
            &positions,
            first,
            (h_at, &hledger.postings),
            (b_at, &beancount.postings),
            |p| (&p.date, &p.file),
        );
        let price_order = merged_order(
            &positions,
            first,
            (h_at, &h.price_list),
            (b_at, &b.price_list),
            |p| (&p.date, &p.file),
        );
        let price_list = cloned_in(&price_order, &h.price_list, &b.price_list);
        let findings = merged_findings(&positions, first, (h_at, &h.findings), (b_at, &b.findings));
        let postings = interleave(&posting_order, hledger.postings, beancount.postings);
        let mixed = Mixed {
            lists: Lists {
                transactions,
                price_list,
                findings,
            },
            hledger: hledger.ledger,
            beancount: beancount.ledger,
            first,
            origin,
        };
        (mixed, postings)
    }

    /// What each ledger answers, as `(hledger, beancount)`. The error is the first ledger's, and
    /// the second is not asked once the first failed.
    pub fn ask<T>(
        &self,
        hledger: impl FnOnce(&Hledger) -> Result<T, Finding>,
        beancount: impl FnOnce(&Beancount) -> Result<T, Finding>,
    ) -> Result<(T, T), Finding> {
        Ok(match self.first {
            Format::Hledger => {
                let first = hledger(&self.hledger)?;
                (first, beancount(&self.beancount)?)
            }
            Format::Beancount => {
                let first = beancount(&self.beancount)?;
                (hledger(&self.hledger)?, first)
            }
        })
    }

    /// The transactions each ledger answers, put back in the order of the merged ones.
    pub fn transactions_of_both(
        &self,
        hledger: impl FnOnce(&Hledger) -> Result<Vec<Transaction>, Finding>,
        beancount: impl FnOnce(&Beancount) -> Result<Vec<Transaction>, Finding>,
    ) -> Result<Vec<Transaction>, Finding> {
        let (hledger, beancount) = self.ask(hledger, beancount)?;
        Ok(interleave(&self.origin, hledger, beancount))
    }
}

/// Where each name stands in the mix: the position in `files` of the first file with that name,
/// or, for a file read through an `include`, that of the start of its tree.
fn file_positions<'a>(
    files: &'a [SourceFile],
    starts: &'a HashMap<String, String>,
) -> HashMap<&'a str, usize> {
    let mut positions = HashMap::default();
    for (at, file) in files.iter().enumerate() {
        positions.entry(file.name.as_str()).or_insert(at);
    }
    let children: Vec<(&str, usize)> = starts
        .iter()
        .filter_map(|(file, start)| Some((file.as_str(), *positions.get(start.as_str())?)))
        .collect();
    positions.extend(children);
    positions
}

/// `(format, index)` of the items of both ledgers, sorted by `(date, position of their file)`.
/// Each side is `(position of the ledger's first file, its items)`, and `key` gives the
/// `(date, file)` of an item. The sort is stable, so the rest of the order is each ledger's own.
fn merged_order<T>(
    positions: &HashMap<&str, usize>,
    first: Format,
    hledger: (usize, &[T]),
    beancount: (usize, &[T]),
    key: fn(&T) -> (&str, &str),
) -> Vec<(Format, usize)> {
    let mut keyed: Vec<(&str, usize, (Format, usize))> = Vec::new();
    for (format, (first_file, items)) in
        first.in_order((Format::Hledger, hledger), (Format::Beancount, beancount))
    {
        for (i, item) in items.iter().enumerate() {
            let (date, file) = key(item);
            let at = positions.get(file).copied().unwrap_or(first_file);
            keyed.push((date, at, (format, i)));
        }
    }
    keyed.sort_by(|x, y| (x.0, x.1).cmp(&(y.0, y.1)));
    keyed.into_iter().map(|(_, _, at)| at).collect()
}

fn cloned_in<T: Clone>(order: &[(Format, usize)], hledger: &[T], beancount: &[T]) -> Vec<T> {
    order
        .iter()
        .filter_map(|&(format, i)| match format {
            Format::Hledger => hledger.get(i).cloned(),
            Format::Beancount => beancount.get(i).cloned(),
        })
        .collect()
}

/// [`cloned_in`] for items that can be moved.
fn interleave<T>(order: &[(Format, usize)], hledger: Vec<T>, beancount: Vec<T>) -> Vec<T> {
    let mut hledger: Vec<Option<T>> = hledger.into_iter().map(Some).collect();
    let mut beancount: Vec<Option<T>> = beancount.into_iter().map(Some).collect();
    order
        .iter()
        .filter_map(|&(format, i)| match format {
            Format::Hledger => hledger.get_mut(i)?.take(),
            Format::Beancount => beancount.get_mut(i)?.take(),
        })
        .collect()
}

/// The findings of both ledgers, each given as `(position of its first file, its findings)`,
/// sorted by the position of their file.
fn merged_findings(
    positions: &HashMap<&str, usize>,
    first: Format,
    hledger: (usize, &[Finding]),
    beancount: (usize, &[Finding]),
) -> Vec<Finding> {
    let mut findings: Vec<(usize, Finding)> = Vec::new();
    for (format, (first_file, list)) in
        first.in_order((Format::Hledger, hledger), (Format::Beancount, beancount))
    {
        let position = |f: &Finding| {
            positions
                .get(f.file.as_str())
                .copied()
                .unwrap_or(first_file)
        };
        // The checks of the Beancount ledger run over all its files at once, so its findings keep
        // their order as one block, where its first finding's file stands.
        let block = (format == Format::Beancount)
            .then(|| list.first())
            .flatten()
            .map(position);
        for f in list {
            findings.push((block.unwrap_or_else(|| position(f)), f.clone()));
        }
    }
    findings.sort_by_key(|(position, _)| *position);
    findings.into_iter().map(|(_, f)| f).collect()
}
