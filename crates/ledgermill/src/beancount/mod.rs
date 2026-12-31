//! Beancount: reads the files of one ledger, books their transactions and reports them in our
//! model.
//!
//! The parser and the lot matching come from two forks (see `lima.rs`, the only module that
//! names their types). The figures are derived here, following the spec notes in
//! `spec/beancount/`.
//!
//! Anything that could change which transactions or postings come out and is not built yet is
//! refused with `unsupported-syntax`, and then no transaction is returned: a partial answer would
//! look complete.

mod account_plugins;
mod align;
mod auto_accounts;
mod book;
mod check;
mod check_closing;
mod check_commodity;
mod close_tree;
mod expr;
mod figure;
mod implicit_prices;
mod include_glob;
mod includes;
mod leafonly;
mod lima;
mod noduplicates;
mod plain;
mod plugins;
mod pydec;
mod roots;
mod sellgains;
mod tag_lines;
mod text;
mod unique_prices;
mod value;

pub(crate) use align::realign;
pub(crate) use check_commodity::PRICE_CONTEXT;
pub(crate) use plugins::refusal_message as plugin_refusal_message;
pub(crate) use value::{at_cost, both_ways_refusal, holdings, value};

use crate::diagnostic::{BookingReason, Diagnostic, EntryKind, Ignored, PushFault};
use crate::model::{
    AccountRoots, Amount, Cost, Finding, FlatPosting, Lot, Posting, PostingKind, PriceDirective,
    Quantity, Source, SourceFile, Status, Transaction,
};
use crate::problem::Unsupported;
use foldhash::{HashMap, HashSet};
use plain::{BookFailure, Day, IssueKind, Item, Method, ParseIssue};
use plugins::Plugin;

/// Files ending in `.beancount` or `.bean` are Beancount.
pub(crate) fn is_beancount(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".beancount") || lower.ends_with(".bean")
}

pub(crate) struct Loaded {
    /// The names of the account roots the root file ends with.
    pub roots: AccountRoots,
    /// The lines `format` may rewrite (see [`amount_lines`]); only filled when asked for.
    pub amount_lines: Option<HashSet<u32>>,
    /// By date, then the position of the file in the set, then source line.
    pub transactions: Vec<Transaction>,
    /// The rows of `transactions`, one per posting and commodity, in the same order of keys.
    pub postings: Vec<FlatPosting>,
    /// In the order the reference tool prints them (spec/beancount/check-order.md).
    pub findings: Vec<Finding>,
    /// The `price` directives, by date and then line (spec/beancount/price-table.md).
    pub prices: Vec<PriceDirective>,
    /// A holdings sum uses discovery order for date-and-line ties. Empty when manifest order suffices.
    pub holding_ranks: HashMap<String, usize>,
}

/// A parser error as a finding: syntax errors stay `parse-error`, the others have a code of
/// their own (spec/README.md).
fn parse_finding(file: &str, issue: ParseIssue, roots: &roots::Roots) -> Finding {
    let diagnostic = match issue.kind {
        IssueKind::Syntax => Diagnostic::BeancountParseError {
            reason: issue.reason,
        },
        IssueKind::InvalidAccount(account) => Diagnostic::InvalidAccountName {
            account,
            allowed: roots.on(issue.line).describe(),
        },
        IssueKind::PopWithoutPush { kind, name } => Diagnostic::UnbalancedPush {
            kind,
            name,
            fault: PushFault::PopWithoutPush,
        },
        IssueKind::PushNotPopped { kind, name } => Diagnostic::UnbalancedPush {
            kind,
            name,
            fault: PushFault::PushNotPopped,
        },
        IssueKind::DivisionByZero => Diagnostic::DivisionByZero,
        IssueKind::Booking(reason) => Diagnostic::BookingError(reason),
        IssueKind::DuplicateMetadata { key, scope } => Diagnostic::DuplicateMetadata { key, scope },
    };
    diagnostic.at(file, issue.line, None)
}

fn status_of(flag: char) -> Status {
    match flag {
        '*' => Status::Cleared,
        '!' => Status::Pending,
        _ => Status::Unmarked,
    }
}

fn quantity(commodity: &str, value: &pydec::Num) -> Quantity {
    Quantity {
        commodity: commodity.to_string(),
        quantity: value.to_string(),
    }
}

fn posting(p: &book::BookedPosting) -> Posting {
    Posting {
        account: p.account.clone(),
        kind: PostingKind::Regular,
        comment: String::new(),
        amounts: vec![Amount {
            commodity: p.currency.clone(),
            quantity: if p.negative_zero {
                format!("-{}", p.units)
            } else {
                p.units.to_string()
            },
            cost: p.price.as_ref().map(|(value, currency)| Cost::Unit {
                amount: quantity(currency, value),
            }),
            lot: p.lot.as_ref().map(|lot| Lot {
                cost: Some(quantity(&lot.currency, &lot.per_unit)),
                date: lot.date.map(|date| date.to_string()),
                label: lot.label.clone(),
            }),
        }],
        flag: p.flag.map(|c| c.to_string()),
        line: Some(p.line),
    }
}

/// The transaction a `pad` adds: on the pad's line, with its postings on the balance's line
/// (spec/beancount/pad.md).
fn padding_transaction(file: &str, padding: &check::Padding) -> Transaction {
    let balance_line = padding.balance_at.line;
    let currency = &padding.currency;
    let posting = |(account, units): (&str, pydec::Num)| Posting {
        account: account.to_string(),
        kind: PostingKind::Regular,
        comment: String::new(),
        amounts: vec![Amount {
            commodity: currency.clone(),
            quantity: units.to_string(),
            cost: None,
            lot: None,
        }],
        flag: None,
        line: Some(balance_line),
    };
    Transaction {
        date: padding.date.to_string(),
        status: status_of('P'),
        flag: Some("P".into()),
        payee: None,
        description: format!(
            "(Padding inserted for Balance of {} {currency} for difference {} {currency})",
            padding.expected.plain(),
            padding.difference.plain()
        ),
        comment: String::new(),
        source: Source {
            file: file.to_string(),
            line: padding.at.line,
        },
        postings: padding.legs().into_iter().map(posting).collect(),
    }
}

/// The position of each file name in the set (the first, for a name given twice).
fn ranks<'a>(files: &[&'a SourceFile]) -> HashMap<&'a str, usize> {
    let mut ranks = HashMap::default();
    for (at, file) in files.iter().enumerate() {
        ranks.entry(file.name.as_str()).or_insert(at);
    }
    ranks
}

/// The flat posting list of booked transactions, each with the file its postings stand in (a
/// padding's postings stand in the file of its `balance`): sorted by date, the position of the
/// file in the set and line, like the reference's `ORDER BY date, filename, lineno` with the files
/// in the order given. A transaction lists its postings grouped by currency, so the line sort puts
/// them back in the order written; rows tied on a line (a posting split over lots) keep booking
/// order because the sort is stable.
fn flatten<'a>(
    ranks: &HashMap<&str, usize>,
    transactions: impl Iterator<Item = (&'a Transaction, &'a str)>,
) -> Vec<FlatPosting> {
    let mut rows: Vec<FlatPosting> = transactions
        .flat_map(|(t, file)| {
            t.postings.iter().flat_map(move |p| {
                p.amounts.iter().map(move |a| FlatPosting {
                    date: t.date.clone(),
                    flag: t.flag.clone().unwrap_or_default(),
                    payee: t.payee.clone(),
                    narration: t.description.clone(),
                    account: p.account.clone(),
                    kind: PostingKind::Regular,
                    number: a.quantity.clone(),
                    currency: a.commodity.clone(),
                    file: file.to_string(),
                    line: p.line.unwrap_or(t.source.line),
                })
            })
        })
        .collect();
    // A synthetic balance source sorts after the journal files on the same day.
    let rank = |file: &str| ranks.get(file).copied().unwrap_or(usize::MAX);
    rows.sort_by(|a, b| (&a.date, rank(&a.file), a.line).cmp(&(&b.date, rank(&b.file), b.line)));
    rows
}

/// The refusal of a ledger whose repeated `plugin` lines would report too many errors: what was
/// found so far stays, with the refusal, in the order of a refused set.
fn too_many(
    manifest: &[&SourceFile],
    root_name: &str,
    mut findings: Vec<Finding>,
    construct: Unsupported,
    roots: AccountRoots,
) -> Loaded {
    findings.push(Diagnostic::unsupported(construct).at(root_name, 0, None));
    let ranks = ranks(manifest);
    findings.sort_by_key(|f| (ranks.get(f.file.as_str()).copied(), f.line));
    nothing_but(findings, roots)
}

/// A ledger that lists nothing and only says what was found.
fn nothing_but(findings: Vec<Finding>, roots: AccountRoots) -> Loaded {
    Loaded {
        roots,
        amount_lines: None,
        transactions: Vec::new(),
        postings: Vec::new(),
        findings,
        prices: Vec::new(),
        holding_ranks: HashMap::default(),
    }
}

/// Read, book and report the Beancount manifest as one ledger. The first start supplies
/// the booking method and plugins. Discovery order breaks ties in the ledger walk, not in
/// the public transaction or posting lists (spec/includes.md).
pub(crate) fn load(files: &[&SourceFile]) -> Loaded {
    load_for(files, false)
}

/// [`load`] of one file, and its `amount_lines`, which `format` reads from the same parse.
pub(crate) fn load_with_amount_lines(file: &SourceFile) -> Loaded {
    load_for(&[file], true)
}

/// What a file that reads says as it is read, in file order: the entries left out for a division
/// by zero, the prices written with a minus sign and the total prices on units left out. Also the
/// header lines of the transactions with a negative price.
fn said_as_read(file: &str, read: &plain::Read, roots: &roots::Roots) -> (Vec<Finding>, Vec<u32>) {
    let mut said: Vec<(u32, Finding)> = read
        .errors
        .iter()
        .cloned()
        .map(|issue| (issue.line, parse_finding(file, issue, roots)))
        .collect();
    let mut negative = Vec::new();
    for item in &read.items {
        if let Item::Transaction(tx) = item {
            for posting in &tx.postings {
                for reason in book::said_on_reading(posting) {
                    if reason == BookingReason::NegativePrice {
                        negative.push(tx.line);
                    }
                    let error = Diagnostic::BookingError(reason);
                    said.push((posting.line, error.at(file, posting.line, None)));
                }
            }
        }
    }
    said.sort_by_key(|(line, _)| *line);
    (said.into_iter().map(|(_, f)| f).collect(), negative)
}

fn load_for(manifest: &[&SourceFile], with_amount_lines: bool) -> Loaded {
    let includes::Scanned {
        files: supplied,
        mut scans,
    } = match includes::scan_manifest(manifest) {
        Ok(scanned) => scanned,
        Err(conflict) => return nothing_but(vec![conflict], AccountRoots::default()),
    };
    let manifest = supplied.as_ref();
    let has_includes = scans.iter().any(|scan| !scan.includes.is_empty());
    let (discovery, root_at, mut findings, over_limit) = if has_includes {
        match includes::discovery_order(manifest, &scans) {
            Ok(order) => {
                let root = order.first().copied();
                (Some(order), root, Vec::new(), false)
            }
            Err(invalid) => (None, invalid.root, invalid.findings, invalid.over_limit),
        }
    } else {
        (None, Some(0), Vec::new(), false)
    };
    let walk_files = discovery.as_ref().map(|order| {
        order
            .iter()
            .map(|&index| manifest[index])
            .collect::<Vec<_>>()
    });
    let files = walk_files.as_deref().unwrap_or(manifest);
    let scan_at = |index| discovery.as_ref().map_or(index, |order| order[index]);
    let include_failure = !findings.is_empty();
    // A refusal in any file refuses the ledger: what the other files would give next to it is
    // not the answer. Refused lines are kept from the parser, and past the include limit no more
    // work is done. An include that does not resolve leaves the files to be read for their own
    // errors.
    let mut readable = !over_limit;
    for (file, scan) in manifest.iter().zip(&mut scans) {
        readable &= scan.refusals.is_empty();
        findings.extend(
            scan.refusals
                .drain(..)
                .map(|r| r.diagnostic.at(&file.name, r.line, None)),
        );
    }
    let root = root_at.and_then(|index| scans.get(index));
    let root_name = files.first().map_or("", |file| file.name.as_str());
    let root_names = root.map_or_else(AccountRoots::default, |scan| scan.roots.finished());
    let root_plugins = root.map_or(&[][..], |scan| scan.plugins.as_slice());
    let implicit_runs = plugins::lines_of(root_plugins, Plugin::ImplicitPrices);
    let leafonly_runs = plugins::lines_of(root_plugins, Plugin::LeafOnly);
    let duplicate_runs = plugins::lines_of(root_plugins, Plugin::NoDuplicates);
    let sale_runs = plugins::lines_of(root_plugins, Plugin::SellGains);
    let commodity_runs = plugins::lines_of(root_plugins, Plugin::CheckCommodity);

    let mut reads = Vec::with_capacity(files.len());
    if readable {
        for (index, file) in files.iter().enumerate() {
            let scan = &scans[scan_at(index)];
            match lima::read(&file.content, scan, duplicate_runs > 0, leafonly_runs > 0) {
                // The ledger is incomplete and will not be booked: say this now.
                Ok(read) if include_failure => {
                    findings.extend(said_as_read(&file.name, &read, &scan.roots).0);
                }
                Ok(read) => reads.push(read),
                Err(issues) => findings.extend(
                    issues
                        .into_iter()
                        .map(|i| parse_finding(&file.name, i, &scan.roots)),
                ),
            }
        }
    }
    if !findings.is_empty() {
        if include_failure {
            let ranks = ranks(manifest);
            findings.sort_by_key(|f| (ranks.get(f.file.as_str()).copied(), f.line));
        }
        return nothing_but(findings, root_names);
    }

    // Reported first, as the reference reports what it cannot read and what it meets as it reads,
    // before it checks anything.
    let mut negative: HashSet<(usize, u32)> = HashSet::default();
    for (index, (file, read)) in files.iter().zip(&reads).enumerate() {
        let (said, headers) = said_as_read(&file.name, read, &scans[scan_at(index)].roots);
        negative.extend(headers.into_iter().map(|line| (index, line)));
        findings.extend(said);
    }

    let mut methods: HashMap<String, Method> = HashMap::default();
    for item in reads.iter().flat_map(|read| &read.items) {
        if let Item::Open {
            account,
            method: Some(method),
            ..
        } = item
        {
            methods.insert(account.clone(), *method);
        }
    }
    let default_method = reads.first().map_or(Method::Strict, |r| r.default_method);
    let mut books = lima::Books::new(methods, default_method);
    let mut transactions = Vec::new();
    // What the checks need of each transaction that booking keeps, and the one error that is
    // printed last, after every other check.
    let mut kept: Vec<check::Kept> = Vec::new();
    let mut unbalanced: Vec<Finding> = Vec::new();
    let mut average_accounts: HashSet<String> = HashSet::default();
    let mut refused = false;
    // The entries the `implicit_prices` plugin adds, when a `plugin` line asks for it.
    let mut implicit = (implicit_runs > 0).then(implicit_prices::Run::default);
    // What the `noduplicates` plugin compares: the booked transactions here, the other entries as
    // read.
    let mut compared: Vec<noduplicates::Seen> = Vec::new();
    // The transactions the `sellgains` plugin reports, with the file and line of each, in the order
    // booking keeps them, which is the order of the walk.
    let mut mismatches: Vec<(usize, u32, sellgains::Mismatch)> = Vec::new();
    // The currencies the `check_commodity` plugin sees used and declared: the transactions booking
    // keeps here, the other directives below.
    let mut currencies = (commodity_runs > 0).then(check_commodity::Uses::default);

    // Booking sees the entries of all the files as one list, by date and then line (a line shared
    // by two files in file order, as the sort is stable), which is the order of one file as read.
    let mut ordered: Vec<(usize, &SourceFile, &Item)> = files
        .iter()
        .zip(&reads)
        .enumerate()
        .flat_map(|(index, (file, read))| read.items.iter().map(move |item| (index, *file, item)))
        .filter(|(.., item)| matches!(item, Item::Transaction(_) | Item::Refused { .. }))
        .collect();
    ordered.sort_by_key(|(.., item)| match item {
        Item::Transaction(tx) => Some((tx.date, tx.line)),
        _ => None,
    });
    for (index, file, item) in ordered {
        match item {
            Item::Open { .. }
            | Item::Close { .. }
            | Item::Commodity { .. }
            | Item::Price { .. }
            | Item::Pad { .. }
            | Item::Balance { .. }
            | Item::Note { .. }
            | Item::Document { .. } => {}
            Item::Refused { line, construct } => {
                refused = true;
                findings.push(Diagnostic::unsupported(*construct).at(&file.name, *line, None));
            }
            Item::Transaction(tx) => {
                if tx
                    .postings
                    .iter()
                    .any(|p| p.cost.as_ref().is_some_and(|c| c.merge))
                {
                    refused = true;
                    let refusal = Diagnostic::unsupported(Unsupported::COST_MERGE);
                    findings.push(refusal.at(&file.name, tx.line, None));
                    continue;
                }
                match book::book(&mut books, tx.date, tx) {
                    Err(failure) => {
                        let (reason, line) = match failure {
                            BookFailure::Booking(reason) => (reason, tx.line),
                            BookFailure::OnPosting(reason, at) => {
                                (reason, tx.postings.get(at).map_or(tx.line, |p| p.line))
                            }
                            BookFailure::SeveralCurrencies(_) => {
                                (BookingReason::AutoPostingWithSeveralCurrencies, tx.line)
                            }
                            BookFailure::Average(account) => {
                                refused = true;
                                if average_accounts.insert(account.clone()) {
                                    let refusal = Diagnostic::UnsupportedAverageBooking { account };
                                    findings.push(refusal.at(&file.name, tx.line, None));
                                }
                                continue;
                            }
                            BookFailure::Unsupported(construct) => {
                                refused = true;
                                let refusal = Diagnostic::unsupported(construct);
                                findings.push(refusal.at(&file.name, tx.line, None));
                                continue;
                            }
                            BookFailure::TooPrecise => {
                                refused = true;
                                let construct = Unsupported::NUMBER_TOO_PRECISE;
                                let refusal = Diagnostic::unsupported(construct);
                                findings.push(refusal.at(&file.name, tx.line, None));
                                continue;
                            }
                        };
                        // Said already, with the errors of the parser.
                        if reason == BookingReason::NegativePrice
                            && negative.contains(&(index, tx.line))
                        {
                            continue;
                        }
                        let error = Diagnostic::BookingError(reason);
                        findings.push(error.at(&file.name, line, None));
                    }
                    Ok(booked) => {
                        for line in book::zero_units_at_cost(tx, &booked) {
                            // The transaction stays: bean-query lists it, unlike other booking errors.
                            findings.push(Diagnostic::ZeroUnitsAtCost.at(&file.name, line, None));
                        }
                        if !booked.residuals.is_empty() {
                            let residual = booked
                                .residuals
                                .iter()
                                .map(|(c, q)| (c.clone(), q.to_string()))
                                .collect();
                            let error = Diagnostic::BeancountResidual { residual };
                            unbalanced.push(error.at(&file.name, tx.line, None));
                        }
                        if let Some(run) = implicit.as_mut() {
                            run.transaction(index, tx.date, tx.line, &booked.postings);
                        }
                        if duplicate_runs > 0 {
                            compared.push(noduplicates::Seen {
                                file: index,
                                print: plain::Fingerprint {
                                    date: tx.date,
                                    line: tx.line,
                                    kind: EntryKind::Transaction,
                                    key: noduplicates::transaction_key(tx, &booked.postings),
                                },
                            });
                        }
                        if sale_runs > 0
                            && let Some(mismatch) = sellgains::check(&booked.postings, &root_names)
                        {
                            mismatches.push((index, tx.line, mismatch));
                        }
                        if let Some(uses) = currencies.as_mut() {
                            uses.transaction(&booked.postings);
                        }
                        let postings = booked.postings.iter().map(posting).collect();
                        // The checks take what the postings hold; nothing is copied for them.
                        kept.push(check::Kept {
                            date: tx.date,
                            at: check::At {
                                file: index,
                                line: tx.line,
                            },
                            postings: booked
                                .postings
                                .into_iter()
                                .map(|p| check::Posted {
                                    account: p.account,
                                    currency: p.currency,
                                    units: p.units,
                                    lot: p.lot,
                                    closing: p.closing,
                                })
                                .collect(),
                        });
                        transactions.push(Transaction {
                            date: tx.date.to_string(),
                            status: status_of(tx.flag),
                            flag: Some(tx.flag.to_string()),
                            payee: tx.payee.clone(),
                            description: tx.narration.clone().unwrap_or_default(),
                            comment: String::new(),
                            source: Source {
                                file: file.name.clone(),
                                line: tx.line,
                            },
                            postings,
                        });
                    }
                }
            }
        }
    }
    if refused {
        // A partial answer would look complete, and the later checks would run on it.
        // This finding order is ledgermill's own: the reference is not compared on refused sets.
        let ranks = ranks(manifest);
        findings.sort_by_key(|f| (ranks.get(f.file.as_str()).copied(), f.line));
        return nothing_but(findings, root_names);
    }
    let items: Vec<&[Item]> = reads.iter().map(|read| read.items.as_slice()).collect();
    let mut accounts = account_plugins::AccountPlugins::new(root_plugins, &items, &reads, &kept);
    let mut closing = match check_closing::Run::plan(root_plugins, &kept) {
        Ok(run) => run,
        Err(construct) => return too_many(manifest, root_name, findings, construct, root_names),
    };
    let checked = check::run(
        &items,
        &accounts.added,
        accounts.closes_at(root_plugins.len()),
        closing.balances(),
        &kept,
    );
    let name_of = |at: check::At| match at.file {
        check::At::CLOSE_TREE_FILE => close_tree::SOURCE,
        check::At::CHECK_CLOSING_FILE => check_closing::SOURCE,
        file => files.get(file).map_or("", |file| file.name.as_str()),
    };
    findings.extend(
        checked
            .documents
            .iter()
            .map(|&at| Diagnostic::IgnoredSyntax(Ignored::Document).at(name_of(at), at.line, None)),
    );
    let Some(leafonly_offenses) = accounts.leaf_reports(root_plugins, &reads, &kept) else {
        return too_many(
            manifest,
            root_name,
            findings,
            Unsupported::LEAF_ONLY_LIMIT,
            root_names,
        );
    };
    let closing_at = closing.generated_at();
    let duplicate_stage = |index| noduplicates::Stage {
        expanded_closes: accounts.closes_at(index).is_some(),
        closing_balances: closing_at.is_some_and(|start| start < index),
    };
    let duplicate_findings = if duplicate_runs > 0 {
        compared.extend(reads.iter().enumerate().flat_map(|(file, read)| {
            read.fingerprints
                .iter()
                .map(move |print| noduplicates::Seen {
                    file,
                    print: print.clone(),
                })
        }));
        let stages = root_plugins
            .iter()
            .enumerate()
            .filter(|&(_, &plugin)| plugin == Plugin::NoDuplicates)
            .map(|(index, _)| duplicate_stage(index));
        let Some(reports) = noduplicates::reports(
            compared,
            stages,
            accounts.closes_at(root_plugins.len()),
            closing.balances(),
            name_of,
        ) else {
            let construct = Unsupported::NO_DUPLICATES_LIMIT;
            return too_many(manifest, root_name, findings, construct, root_names);
        };
        reports
    } else {
        Default::default()
    };
    if mismatches.len().saturating_mul(sale_runs) > plugins::MAX_FINDINGS {
        return too_many(
            manifest,
            root_name,
            findings,
            Unsupported::SELL_GAINS_LIMIT,
            root_names,
        );
    }
    let sale_findings: Vec<Finding> = mismatches
        .iter()
        .map(|(file, line, mismatch)| {
            let file = name_of(check::At {
                file: *file,
                line: *line,
            });
            mismatch.diagnostic().at(file, *line, None)
        })
        .collect();
    let mut commodity_findings: Vec<Finding> = Vec::new();
    if let Some(mut uses) = currencies {
        for item in items.iter().copied().flatten() {
            uses.item(item);
        }
        let missing = uses.missing();
        if missing.len().saturating_mul(commodity_runs) > plugins::MAX_FINDINGS {
            let construct = Unsupported::CHECK_COMMODITY_LIMIT;
            return too_many(manifest, root_name, findings, construct, root_names);
        }
        // No file of the journal holds these, as in the reference.
        commodity_findings = missing
            .into_iter()
            .map(|m| {
                Diagnostic::MissingCommodity {
                    currency: m.currency,
                    account: m.account,
                }
                .at(check_commodity::PLACE, 0, None)
            })
            .collect();
    }
    let price_findings =
        match unique_prices::findings_by_line(root_plugins, &items, implicit.as_ref(), files) {
            Ok(found) => found,
            Err(construct) => {
                return too_many(manifest, root_name, findings, construct, root_names);
            }
        };
    let mut price_lines = price_findings.into_iter();
    let mut auto_accounts_ran = false;
    for (index, plugin) in root_plugins.iter().enumerate() {
        match plugin {
            Plugin::CheckClosing(runs) => findings.extend(closing.take_findings(*runs)),
            Plugin::CheckCommodity => findings.extend(commodity_findings.iter().cloned()),
            Plugin::LeafOnly => findings.extend(
                leafonly_offenses
                    .get(&accounts.stage(index))
                    .into_iter()
                    .flatten()
                    .map(|offense| offense.finding(name_of, auto_accounts_ran)),
            ),
            Plugin::NoDuplicates => {
                findings.extend(
                    duplicate_findings
                        .get(&duplicate_stage(index))
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
            Plugin::SellGains => findings.extend(sale_findings.iter().cloned()),
            Plugin::UniquePrices => findings.extend(price_lines.next().into_iter().flatten()),
            Plugin::AutoAccounts => auto_accounts_ran = true,
            Plugin::CloseTree | Plugin::ImplicitPrices => {}
        }
    }
    drop((leafonly_offenses, accounts));
    findings.extend(
        checked
            .problems
            .into_iter()
            .map(|p| p.diagnostic.at(name_of(p.at), p.at.line, None)),
    );
    findings.extend(unbalanced);
    let paddings: Vec<Transaction> = checked
        .paddings
        .iter()
        .map(|p| padding_transaction(name_of(p.at), p))
        .collect();
    let ranks = ranks(manifest);
    let implied = match implicit {
        None => Vec::new(),
        Some(run) => match run.repeated(implicit_runs) {
            Some(implied) => implied,
            None => {
                let construct = Unsupported::IMPLICIT_PRICES_LIMIT;
                return too_many(manifest, root_name, findings, construct, root_names);
            }
        },
    };
    // A refused file never gets here, so this is the same answer as "no `unsupported-syntax`
    // finding" without looking through them.
    let amount_lines = reads
        .first()
        .filter(|_| with_amount_lines && !has_includes)
        .map(amount_lines);
    let prices = listed_prices(files, &reads, &implied);
    // What reading and booking held is not needed any more. The flat rows built next stay in the
    // ledger; built while those are alive, they raise the peak and wasm memory never shrinks
    // (3.2 MB more for 10,000 transactions).
    drop(items);
    drop((reads, kept, books, implied));
    // The rows of a padding stand in the file of its `balance`, not of its `pad`.
    let postings = flatten(
        &ranks,
        transactions
            .iter()
            .map(|t| (t, t.source.file.as_str()))
            .chain(
                paddings
                    .iter()
                    .zip(&checked.paddings)
                    .map(|(t, p)| (t, name_of(p.balance_at))),
            ),
    );
    transactions.extend(paddings);
    // The sort pins the order the reference tool uses, the files in the order given.
    transactions.sort_by(|a, b| {
        let (a_rank, b_rank) = (ranks.get(&*a.source.file), ranks.get(&*b.source.file));
        (&a.date, a_rank, a.source.line).cmp(&(&b.date, b_rank, b.source.line))
    });
    let holding_ranks = if discovery
        .as_ref()
        .is_some_and(|order| order.iter().copied().ne(0..manifest.len()))
    {
        self::ranks(files)
            .into_iter()
            .map(|(name, rank)| (name.to_string(), rank))
            .collect()
    } else {
        HashMap::default()
    };
    Loaded {
        roots: root_names,
        amount_lines,
        transactions,
        postings,
        findings,
        prices,
        holding_ranks,
    }
}

/// The lines (1-based) that ledgermill reads as a posting of a transaction, a `balance` or a
/// `price`: the only ones `format` may rewrite, so a line inside a multi-line string or a
/// metadata line never is. A file that is refused or does not parse has none (`Loaded` holds
/// `None`): then ledgermill reads nothing of it and a rewrite could not be checked.
fn amount_lines(read: &plain::Read) -> HashSet<u32> {
    let mut lines: HashSet<u32> = read.left_out.iter().copied().collect();
    for item in &read.items {
        match item {
            Item::Transaction(tx) => lines.extend(tx.postings.iter().map(|p| p.line)),
            Item::Balance { line, .. } | Item::Price { line, .. } => {
                lines.insert(*line);
            }
            _ => {}
        }
    }
    lines
}

/// The `price` directives as the `prices` table lists them: by date, the same date in the order
/// written (spec/beancount/price-table.md), a line shared by two files in file order. The entries
/// `implicit_prices` added stand on the line and in the file of their transaction
/// (spec/beancount/implicit-prices.md).
fn listed_prices(
    files: &[&SourceFile],
    reads: &[plain::Read],
    implied: &[(usize, Item)],
) -> Vec<PriceDirective> {
    let written = reads
        .iter()
        .enumerate()
        .flat_map(|(file, read)| read.items.iter().map(move |item| (file, item)));
    let mut prices: Vec<(Day, usize, u32, PriceDirective)> = written
        .chain(implied.iter().map(|(file, item)| (*file, item)))
        .filter_map(|(file, item)| match item {
            Item::Price {
                date,
                line,
                currency,
                number,
                quote,
            } => Some((
                *date,
                file,
                *line,
                PriceDirective {
                    date: date.to_string(),
                    commodity: currency.clone(),
                    rate: quantity(quote, number),
                    file: files.get(file).map_or(String::new(), |f| f.name.clone()),
                    line: *line,
                },
            )),
            _ => None,
        })
        .collect();
    // By line before file, as the table does: with two prices of a pair on one day the later one
    // in this order is the one a valuation takes.
    prices.sort_by_key(|(date, file, line, _)| (*date, *line, *file));
    prices.into_iter().map(|(.., price)| price).collect()
}
