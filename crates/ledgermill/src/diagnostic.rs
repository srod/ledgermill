//! What a finding says. A [`Diagnostic`] is one kind of finding with its own payload, so a code
//! cannot be paired with the details of another: the code, the severity, the details and the
//! message all follow from the variant. Only the location is given by the caller.

use crate::balance::{Group, Unbalanced};
use crate::beancount::{PRICE_CONTEXT, plugin_refusal_message};
use crate::decimal::Decimal;
use crate::model::{Finding, Severity};
use crate::problem::{Problem, Unsupported};
use crate::walk::Issue;
use serde_json::{Value, json};

/// The code of everything ledgermill refuses, which callers look for among the findings.
pub(crate) const UNSUPPORTED_SYNTAX: &str = "unsupported-syntax";

pub(crate) const INCLUDE_NOT_FOUND: &str = "include-not-found";
pub(crate) const INCLUDE_OUTSIDE_SET: &str = "include-outside-set";
pub(crate) const INCLUDE_CYCLE: &str = "include-cycle";
pub(crate) const INCLUDE_CONFLICT: &str = "include-conflict";

/// One kind of finding, without its location.
pub(crate) enum Diagnostic {
    /// A line hledger rejects.
    HledgerParseError {
        reason: &'static str,
        /// The posting line that was not read.
        text: Option<String>,
    },
    /// Something ledgermill does not read, or a question it does not answer.
    UnsupportedSyntax {
        construct: Unsupported,
        /// The posting line that was not read.
        text: Option<String>,
    },
    /// A Beancount `plugin` line that is not run.
    UnsupportedPlugin {
        module: String,
    },
    /// A Beancount `option` line that is not read.
    UnsupportedOption {
        /// `None` when the line names no option that can be read.
        name: Option<String>,
    },
    /// An include target with no eligible file in the set.
    IncludeNotFound {
        /// The target as written.
        path: String,
    },
    /// An include target that is absolute, starts with `~`, or climbs out of the set.
    IncludeOutsideSet {
        path: String,
    },
    /// An include that closes a cycle.
    IncludeCycle {
        path: String,
    },
    /// Two Beancount inputs with one normalised path and different contents.
    IncludeConflict {
        /// The first supplied spelling of the path.
        path: String,
    },
    /// A Beancount account booked with AVERAGE.
    UnsupportedAverageBooking {
        account: String,
    },
    /// Something that is read and left out.
    IgnoredSyntax(Ignored),
    /// An argument of a question that cannot be read.
    InvalidArgument {
        argument: Argument,
        value: String,
    },
    /// An hledger balance assertion that does not hold.
    HledgerAssertionFailed {
        account: String,
        commodity: String,
        expected: Decimal,
        actual: Decimal,
        total: bool,
        inclusive: bool,
    },
    AssignmentWithPostingDate {
        account: String,
    },
    /// An hledger transaction with a price on a conversion posting.
    ConversionPostingWithCost,
    /// An hledger transaction with two amounts left out in one group.
    TwoElidedAmounts {
        group: Group,
    },
    /// An hledger transaction whose amounts do not add up to zero.
    HledgerResidual {
        group: Group,
        /// `(commodity, quantity)`, the quantity as reported.
        residual: Vec<(String, String)>,
    },
    /// What the Beancount parser rejects.
    BeancountParseError {
        /// The parser's own words.
        reason: String,
    },
    /// A plugin tried to make an entry beyond the date range.
    PluginDateOverflow {
        name: &'static str,
    },
    InvalidAccountName {
        account: String,
        /// The root names that would have been accepted, as a sentence lists them.
        allowed: String,
    },
    /// A tag or metadata key popped without a push, or pushed and never popped.
    UnbalancedPush {
        kind: Pushed,
        name: String,
        fault: PushFault,
    },
    DivisionByZero,
    DuplicateMetadata {
        key: String,
        scope: MetadataScope,
    },
    /// A Beancount transaction that cannot be booked.
    BookingError(BookingReason),
    ZeroUnitsAtCost,
    /// A Beancount transaction whose amounts do not add up to zero.
    BeancountResidual {
        /// `(commodity, quantity)`, the quantity as reported.
        residual: Vec<(String, String)>,
    },
    AccountNotOpen {
        account: String,
        reason: Inactive,
    },
    CurrencyNotAllowed {
        account: String,
        currency: String,
        directive: CurrencyUse,
    },
    PadWithCost {
        account: String,
        currency: String,
    },
    UnusedPad {
        account: String,
        source: String,
    },
    /// A Beancount `balance` that does not hold; the figures as reported.
    BeancountAssertionFailed {
        account: String,
        currency: String,
        expected: String,
        accumulated: String,
        difference: String,
    },
    DuplicateOpen {
        account: String,
    },
    CloseWithoutOpen {
        account: String,
    },
    DuplicateClose {
        account: String,
    },
    /// Two `balance` of one day that expect different amounts.
    DuplicateAssertion {
        account: String,
        currency: String,
        expected: String,
        first: String,
    },
    DuplicateCommodity {
        currency: String,
    },
    /// What `leafonly` reports.
    NonLeafAccount {
        account: String,
    },
    /// What `noduplicates` reports.
    DuplicateEntry {
        kind: EntryKind,
        /// The line and file of the copy just before.
        previous: u32,
        previous_file: String,
    },
    /// What `sellgains` reports: `(commodity, quantity)` lists.
    ProceedsMismatch {
        expected: Vec<(String, String)>,
        proceeds: Vec<(String, String)>,
        difference: Vec<(String, String)>,
    },
    /// What `check_commodity` reports.
    MissingCommodity {
        currency: String,
        /// `None` for a currency only `price` directives use.
        account: Option<String>,
    },
    /// What `unique_prices` reports.
    DisagreeingPrices {
        commodity: String,
        /// The quote currency.
        currency: String,
        date: String,
        entries: Vec<PriceEntry>,
    },
}

/// One of the `price` entries that disagree.
pub(crate) struct PriceEntry {
    pub file: String,
    pub line: u32,
    pub rate: String,
}

/// What `pushtag` or `pushmeta` pushes; tags come first where both are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Pushed {
    Tag,
    Metadata,
}

impl Pushed {
    fn id(self) -> &'static str {
        match self {
            Pushed::Tag => "tag",
            Pushed::Metadata => "metadata",
        }
    }
}

/// How a push and its pop do not match.
#[derive(Clone, Copy)]
pub(crate) enum PushFault {
    PopWithoutPush,
    PushNotPopped,
}

impl PushFault {
    fn id(self) -> &'static str {
        match self {
            PushFault::PopWithoutPush => "pop-without-push",
            PushFault::PushNotPopped => "push-not-popped",
        }
    }

    fn message(self) -> &'static str {
        match self {
            PushFault::PopWithoutPush => "This pops a tag or metadata key that was not pushed.",
            PushFault::PushNotPopped => "This tag or metadata key is pushed and never popped.",
        }
    }
}

/// Where a metadata key is given twice.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MetadataScope {
    Entry,
    Posting,
}

impl MetadataScope {
    fn id(self) -> &'static str {
        match self {
            MetadataScope::Entry => "entry",
            MetadataScope::Posting => "posting",
        }
    }
}

/// Why a Beancount transaction cannot be booked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BookingReason {
    AmbiguousAutoPosting,
    AmbiguousLotMatch,
    AutoPostingWithSeveralCurrencies,
    CannotDetermineCurrency,
    CannotInferCurrency,
    CannotInferPrice,
    CannotInferPriceCurrency,
    CannotInferUnits,
    CostAndPriceCurrenciesDiffer,
    NegativeCost,
    NegativePrice,
    NoMatchingLot,
    NotEnoughLots,
    SeveralCostCurrenciesMatch,
    TooManyMissingNumbers,
    Unbalanced,
    UnsupportedBookingMethod,
}

impl BookingReason {
    fn id(self) -> &'static str {
        match self {
            BookingReason::AmbiguousAutoPosting => "ambiguous-auto-posting",
            BookingReason::AmbiguousLotMatch => "ambiguous-lot-match",
            BookingReason::AutoPostingWithSeveralCurrencies => {
                "auto-posting-with-several-currencies"
            }
            BookingReason::CannotDetermineCurrency => "cannot-determine-currency",
            BookingReason::CannotInferCurrency => "cannot-infer-currency",
            BookingReason::CannotInferPrice => "cannot-infer-price",
            BookingReason::CannotInferPriceCurrency => "cannot-infer-price-currency",
            BookingReason::CannotInferUnits => "cannot-infer-units",
            BookingReason::CostAndPriceCurrenciesDiffer => "cost-and-price-currencies-differ",
            BookingReason::NegativeCost => "negative-cost",
            BookingReason::NegativePrice => "negative-price",
            BookingReason::NoMatchingLot => "no-matching-lot",
            BookingReason::NotEnoughLots => "not-enough-lots",
            BookingReason::SeveralCostCurrenciesMatch => "several-cost-currencies-match",
            BookingReason::TooManyMissingNumbers => "too-many-missing-numbers",
            BookingReason::Unbalanced => "unbalanced",
            BookingReason::UnsupportedBookingMethod => "unsupported-booking-method",
        }
    }
}

/// Why an account cannot be used on a date.
#[derive(Clone, Copy)]
pub(crate) enum Inactive {
    NeverOpened,
    NotYetOpen,
    Closed,
}

impl Inactive {
    fn id(self) -> &'static str {
        match self {
            Inactive::NeverOpened => "never-opened",
            Inactive::NotYetOpen => "not-yet-open",
            Inactive::Closed => "closed",
        }
    }
}

/// The directive that uses a currency its account does not allow.
#[derive(Clone, Copy)]
pub(crate) enum CurrencyUse {
    Balance,
    Transaction,
}

impl CurrencyUse {
    fn id(self) -> &'static str {
        match self {
            CurrencyUse::Balance => "balance",
            CurrencyUse::Transaction => "transaction",
        }
    }
}

/// The kinds of entry `noduplicates` compares, named as the reference names them.
#[derive(Debug, Clone, Copy)]
pub(crate) enum EntryKind {
    Balance,
    Close,
    Commodity,
    Custom,
    Document,
    Event,
    Note,
    Open,
    Pad,
    Query,
    Transaction,
}

impl EntryKind {
    pub(crate) fn id(self) -> &'static str {
        match self {
            EntryKind::Balance => "Balance",
            EntryKind::Close => "Close",
            EntryKind::Commodity => "Commodity",
            EntryKind::Custom => "Custom",
            EntryKind::Document => "Document",
            EntryKind::Event => "Event",
            EntryKind::Note => "Note",
            EntryKind::Open => "Open",
            EntryKind::Pad => "Pad",
            EntryKind::Query => "Query",
            EntryKind::Transaction => "Transaction",
        }
    }
}

/// What is read and left out.
#[derive(Clone, Copy)]
pub(crate) enum Ignored {
    AutomatedRule,
    PeriodicRule,
    /// A Beancount `document`: its file is not looked for.
    Document,
}

impl Ignored {
    fn id(self) -> &'static str {
        match self {
            Ignored::AutomatedRule => "automated-rule",
            Ignored::PeriodicRule => "periodic-rule",
            Ignored::Document => "document",
        }
    }

    fn message(self) -> &'static str {
        match self {
            Ignored::AutomatedRule => {
                "An automated rule is read and left out: it only applies with --auto."
            }
            Ignored::PeriodicRule => {
                "A periodic rule is read and left out: it only applies with --forecast."
            }
            Ignored::Document => {
                "The file of a document is not looked for; a missing one is not reported."
            }
        }
    }
}

/// The argument of a question that was not accepted.
pub(crate) enum Argument {
    Date,
    End,
    Today,
    /// The whole holdings query, given as JSON.
    Query {
        /// What the reader of the JSON said.
        error: String,
    },
}

impl Argument {
    fn id(&self) -> &'static str {
        match self {
            Argument::Date => "date",
            Argument::End => "end",
            Argument::Today => "today",
            Argument::Query { .. } => "query",
        }
    }
}

impl Diagnostic {
    /// A refused construct that no posting line goes with.
    pub(crate) fn unsupported(construct: Unsupported) -> Self {
        Diagnostic::UnsupportedSyntax {
            construct,
            text: None,
        }
    }

    /// What a line that was not accepted gives; `text` is the line, where it is reported.
    pub(crate) fn from_problem(problem: Problem, text: Option<&str>) -> Self {
        let text = text.map(str::to_string);
        match problem {
            Problem::Invalid(reason) => Diagnostic::HledgerParseError { reason, text },
            Problem::Unsupported(construct) => Diagnostic::UnsupportedSyntax { construct, text },
        }
    }

    fn code(&self) -> &'static str {
        match self {
            Diagnostic::HledgerParseError { .. } | Diagnostic::BeancountParseError { .. } => {
                "parse-error"
            }
            Diagnostic::IncludeNotFound { .. } => INCLUDE_NOT_FOUND,
            Diagnostic::IncludeOutsideSet { .. } => INCLUDE_OUTSIDE_SET,
            Diagnostic::IncludeCycle { .. } => INCLUDE_CYCLE,
            Diagnostic::IncludeConflict { .. } => INCLUDE_CONFLICT,
            Diagnostic::UnsupportedSyntax { .. }
            | Diagnostic::UnsupportedPlugin { .. }
            | Diagnostic::UnsupportedOption { .. }
            | Diagnostic::UnsupportedAverageBooking { .. } => UNSUPPORTED_SYNTAX,
            Diagnostic::IgnoredSyntax(_) => "ignored-syntax",
            Diagnostic::InvalidArgument { .. } => "invalid-argument",
            Diagnostic::HledgerAssertionFailed { .. }
            | Diagnostic::BeancountAssertionFailed { .. } => "assertion-failed",
            Diagnostic::AssignmentWithPostingDate { .. } => "assignment-with-posting-date",
            Diagnostic::ConversionPostingWithCost
            | Diagnostic::TwoElidedAmounts { .. }
            | Diagnostic::HledgerResidual { .. }
            | Diagnostic::BeancountResidual { .. } => "unbalanced-transaction",
            Diagnostic::PluginDateOverflow { .. } => "plugin-error",
            Diagnostic::InvalidAccountName { .. } => "invalid-account-name",
            Diagnostic::UnbalancedPush { .. } => "unbalanced-push",
            Diagnostic::DivisionByZero => "division-by-zero",
            Diagnostic::DuplicateMetadata { .. } => "duplicate-metadata",
            Diagnostic::BookingError(_) | Diagnostic::ZeroUnitsAtCost => "booking-error",
            Diagnostic::AccountNotOpen { .. } => "account-not-open",
            Diagnostic::CurrencyNotAllowed { .. } => "currency-not-allowed",
            Diagnostic::PadWithCost { .. } => "pad-with-cost",
            Diagnostic::UnusedPad { .. } => "unused-pad",
            Diagnostic::DuplicateOpen { .. } => "duplicate-open",
            Diagnostic::CloseWithoutOpen { .. } => "close-without-open",
            Diagnostic::DuplicateClose { .. } => "duplicate-close",
            Diagnostic::DuplicateAssertion { .. } => "duplicate-assertion",
            Diagnostic::DuplicateCommodity { .. } => "duplicate-commodity",
            Diagnostic::NonLeafAccount { .. } => "non-leaf-account",
            Diagnostic::DuplicateEntry { .. } => "duplicate-entry",
            Diagnostic::ProceedsMismatch { .. } => "proceeds-mismatch",
            Diagnostic::MissingCommodity { .. } => "missing-commodity",
            Diagnostic::DisagreeingPrices { .. } => "disagreeing-prices",
        }
    }

    fn severity(&self) -> Severity {
        match self {
            Diagnostic::IgnoredSyntax(_) => Severity::Warning,
            Diagnostic::HledgerParseError { .. }
            | Diagnostic::UnsupportedSyntax { .. }
            | Diagnostic::UnsupportedPlugin { .. }
            | Diagnostic::UnsupportedOption { .. }
            | Diagnostic::UnsupportedAverageBooking { .. }
            | Diagnostic::IncludeNotFound { .. }
            | Diagnostic::IncludeOutsideSet { .. }
            | Diagnostic::IncludeCycle { .. }
            | Diagnostic::IncludeConflict { .. }
            | Diagnostic::InvalidArgument { .. }
            | Diagnostic::HledgerAssertionFailed { .. }
            | Diagnostic::AssignmentWithPostingDate { .. }
            | Diagnostic::ConversionPostingWithCost
            | Diagnostic::TwoElidedAmounts { .. }
            | Diagnostic::HledgerResidual { .. }
            | Diagnostic::BeancountParseError { .. }
            | Diagnostic::PluginDateOverflow { .. }
            | Diagnostic::InvalidAccountName { .. }
            | Diagnostic::UnbalancedPush { .. }
            | Diagnostic::DivisionByZero
            | Diagnostic::DuplicateMetadata { .. }
            | Diagnostic::BookingError(_)
            | Diagnostic::ZeroUnitsAtCost
            | Diagnostic::BeancountResidual { .. }
            | Diagnostic::AccountNotOpen { .. }
            | Diagnostic::CurrencyNotAllowed { .. }
            | Diagnostic::PadWithCost { .. }
            | Diagnostic::UnusedPad { .. }
            | Diagnostic::BeancountAssertionFailed { .. }
            | Diagnostic::DuplicateOpen { .. }
            | Diagnostic::CloseWithoutOpen { .. }
            | Diagnostic::DuplicateClose { .. }
            | Diagnostic::DuplicateAssertion { .. }
            | Diagnostic::DuplicateCommodity { .. }
            | Diagnostic::NonLeafAccount { .. }
            | Diagnostic::DuplicateEntry { .. }
            | Diagnostic::ProceedsMismatch { .. }
            | Diagnostic::MissingCommodity { .. }
            | Diagnostic::DisagreeingPrices { .. } => Severity::Error,
        }
    }

    fn details(&self) -> Value {
        match self {
            Diagnostic::HledgerParseError { text, .. } => with_text(json!({}), text.as_deref()),
            Diagnostic::UnsupportedSyntax { construct, text } => {
                with_text(json!({ "construct": construct.id() }), text.as_deref())
            }
            Diagnostic::UnsupportedPlugin { module } => {
                json!({ "construct": "plugin", "name": module })
            }
            Diagnostic::UnsupportedOption { name: Some(name) } => {
                json!({ "construct": "option", "name": name })
            }
            Diagnostic::UnsupportedOption { name: None } => json!({ "construct": "option" }),
            Diagnostic::UnsupportedAverageBooking { account } => {
                json!({ "construct": "average-booking", "account": account })
            }
            Diagnostic::IncludeNotFound { path }
            | Diagnostic::IncludeOutsideSet { path }
            | Diagnostic::IncludeCycle { path }
            | Diagnostic::IncludeConflict { path } => json!({ "path": path }),
            Diagnostic::IgnoredSyntax(ignored) => json!({ "construct": ignored.id() }),
            Diagnostic::InvalidArgument { argument, value } => {
                json!({ "argument": argument.id(), "value": value })
            }
            Diagnostic::HledgerAssertionFailed {
                account,
                commodity,
                expected,
                actual,
                total,
                inclusive,
            } => json!({
                "account": account,
                "commodity": commodity,
                "expected": expected.to_string(),
                "actual": actual.to_string(),
                "total": total,
                "inclusive": inclusive,
            }),
            Diagnostic::AssignmentWithPostingDate { account } => json!({ "account": account }),
            Diagnostic::ConversionPostingWithCost => {
                json!({ "reason": "conversion-posting-with-cost" })
            }
            Diagnostic::TwoElidedAmounts { group } => {
                json!({ "reason": "two-elided-amounts", "group": group.id() })
            }
            Diagnostic::HledgerResidual { group, residual } => {
                json!({ "group": group.id(), "residual": quantities(residual) })
            }
            Diagnostic::BeancountParseError { reason } => json!({ "reason": reason }),
            Diagnostic::PluginDateOverflow { name } => {
                json!({ "name": name, "reason": "date-overflow" })
            }
            Diagnostic::InvalidAccountName { account, .. }
            | Diagnostic::DuplicateOpen { account }
            | Diagnostic::CloseWithoutOpen { account }
            | Diagnostic::DuplicateClose { account }
            | Diagnostic::NonLeafAccount { account } => json!({ "account": account }),
            Diagnostic::UnbalancedPush { kind, name, fault } => {
                json!({ "kind": kind.id(), "name": name, "reason": fault.id() })
            }
            Diagnostic::DivisionByZero => json!({}),
            Diagnostic::DuplicateMetadata { key, scope } => {
                json!({ "key": key, "scope": scope.id() })
            }
            Diagnostic::BookingError(reason) => json!({ "reason": reason.id() }),
            Diagnostic::ZeroUnitsAtCost => json!({ "reason": "zero-amount-at-cost" }),
            Diagnostic::BeancountResidual { residual } => {
                json!({ "residual": quantities(residual) })
            }
            Diagnostic::AccountNotOpen { account, reason } => {
                json!({ "account": account, "reason": reason.id() })
            }
            Diagnostic::CurrencyNotAllowed {
                account,
                currency,
                directive,
            } => json!({
                "account": account,
                "currency": currency,
                "directive": directive.id(),
            }),
            Diagnostic::PadWithCost { account, currency } => {
                json!({ "account": account, "currency": currency })
            }
            Diagnostic::UnusedPad { account, source } => {
                json!({ "account": account, "source": source })
            }
            Diagnostic::BeancountAssertionFailed {
                account,
                currency,
                expected,
                accumulated,
                difference,
            } => json!({
                "account": account,
                "currency": currency,
                "expected": expected,
                "accumulated": accumulated,
                "difference": difference,
            }),
            Diagnostic::DuplicateAssertion {
                account,
                currency,
                expected,
                first,
            } => json!({
                "account": account,
                "currency": currency,
                "expected": expected,
                "first": first,
            }),
            Diagnostic::DuplicateCommodity { currency } => json!({ "currency": currency }),
            Diagnostic::DuplicateEntry {
                kind,
                previous,
                previous_file,
            } => json!({
                "type": kind.id(),
                "previous": previous,
                "previous_file": previous_file,
            }),
            Diagnostic::ProceedsMismatch {
                expected,
                proceeds,
                difference,
            } => json!({
                "expected": quantities(expected),
                "proceeds": quantities(proceeds),
                "difference": quantities(difference),
            }),
            Diagnostic::MissingCommodity { currency, account } => {
                json!({ "commodity": currency, "account": account })
            }
            Diagnostic::DisagreeingPrices {
                commodity,
                currency,
                date,
                entries,
            } => {
                let mut details =
                    json!({ "commodity": commodity, "currency": currency, "date": date });
                // Not through `json!`, which would copy the list: it can hold a million entries.
                details["entries"] = entries
                    .iter()
                    .map(|e| json!({ "file": e.file, "line": e.line, "rate": e.rate }))
                    .collect();
                details
            }
        }
    }

    fn message(&self) -> String {
        match self {
            Diagnostic::HledgerParseError { reason, .. } => (*reason).into(),
            Diagnostic::UnsupportedSyntax { construct, .. } => construct.message().into(),
            Diagnostic::UnsupportedPlugin { .. } => plugin_refusal_message(),
            Diagnostic::UnsupportedOption { .. } => "This option is not supported yet.".into(),
            Diagnostic::UnsupportedAverageBooking { .. } => {
                "AVERAGE booking is not supported.".into()
            }
            Diagnostic::IncludeNotFound { path } => {
                format!("The included file {path} is not among the files given.")
            }
            Diagnostic::IncludeOutsideSet { path } => {
                format!("The included path {path} points outside the files given.")
            }
            Diagnostic::IncludeCycle { path } => {
                format!("Including {path} leads back to a file that is still being read.")
            }
            Diagnostic::IncludeConflict { path } => {
                format!("This file and {path:?} have the same normalised path but different contents.")
            }
            Diagnostic::IgnoredSyntax(ignored) => ignored.message().into(),
            Diagnostic::InvalidArgument { argument, .. } => match argument {
                Argument::Date | Argument::End | Argument::Today => {
                    format!("The {} is not a YYYY-MM-DD date.", argument.id())
                }
                Argument::Query { error } => format!("The holdings query is not valid: {error}"),
            },
            Diagnostic::HledgerAssertionFailed {
                account,
                commodity,
                expected,
                actual,
                ..
            } => format!("The balance of {account} in {commodity} is {actual}, not {expected}."),
            Diagnostic::AssignmentWithPostingDate { .. } => {
                "A balance assignment cannot have a posting date.".into()
            }
            Diagnostic::ConversionPostingWithCost => {
                "Conversion postings must not have a price.".into()
            }
            Diagnostic::TwoElidedAmounts { .. } => {
                "At most one posting per group may leave out its amount.".into()
            }
            Diagnostic::HledgerResidual { .. } | Diagnostic::BeancountResidual { .. } => {
                "The postings do not add up to zero.".into()
            }
            Diagnostic::BeancountParseError { .. } => "Beancount does not accept this.".into(),
            Diagnostic::PluginDateOverflow { name } => {
                format!("The {name} plugin cannot create a balance after 9999-12-31.")
            }
            Diagnostic::InvalidAccountName { allowed, .. } => {
                format!("The first part of an account name must be {allowed}.")
            }
            Diagnostic::UnbalancedPush { fault, .. } => fault.message().into(),
            Diagnostic::DivisionByZero => {
                "A number is divided by zero. The entry is left out.".into()
            }
            Diagnostic::DuplicateMetadata { .. } => "The same metadata key is given twice.".into(),
            // The transaction may well be booked, so the general message would be wrong.
            Diagnostic::BookingError(BookingReason::CostAndPriceCurrenciesDiffer) => {
                "The cost and the price of this posting are in different currencies.".into()
            }
            Diagnostic::BookingError(_) => "This transaction cannot be booked.".into(),
            Diagnostic::ZeroUnitsAtCost => "A posting of zero units cannot have a cost.".into(),
            Diagnostic::AccountNotOpen { .. } => "This account is not open on this date.".into(),
            Diagnostic::CurrencyNotAllowed { .. } => {
                "The account does not allow this currency.".into()
            }
            Diagnostic::PadWithCost { .. } => {
                "The account holds lots with a cost, which a pad does not respect.".into()
            }
            Diagnostic::UnusedPad { .. } => "This pad never added a transaction.".into(),
            Diagnostic::BeancountAssertionFailed { .. } => {
                "The account does not hold what the assertion says.".into()
            }
            Diagnostic::DuplicateOpen { .. } => "This account was opened before.".into(),
            Diagnostic::CloseWithoutOpen { .. } => {
                "This account is closed without having been opened.".into()
            }
            Diagnostic::DuplicateClose { .. } => "This account was closed before.".into(),
            Diagnostic::DuplicateAssertion { .. } => {
                "Another assertion of the same day expects a different amount.".into()
            }
            Diagnostic::DuplicateCommodity { .. } => "This commodity was declared before.".into(),
            Diagnostic::NonLeafAccount { account } => {
                format!("The non-leaf account {account} is used directly.")
            }
            Diagnostic::DuplicateEntry { .. } => "This entry is the same as an earlier one.".into(),
            Diagnostic::ProceedsMismatch { .. } => {
                "The cash and gains of this transaction are not the units times the price of its sales.".into()
            }
            Diagnostic::MissingCommodity { currency, account } => {
                let account = account.as_deref().unwrap_or(PRICE_CONTEXT);
                format!(
                    "The currency {currency} is used and no commodity directive declares it (in {account})."
                )
            }
            Diagnostic::DisagreeingPrices {
                commodity,
                currency,
                date,
                ..
            } => format!("The price entries of {commodity} in {currency} on {date} disagree."),
        }
    }

    /// The finding for a question, which sits on no file.
    pub(crate) fn unlocated(self) -> Finding {
        self.at("", 0, None)
    }

    /// The finding for this diagnostic at a place in a file.
    pub(crate) fn at(self, file: &str, line: u32, column: Option<u32>) -> Finding {
        Finding {
            code: self.code().into(),
            severity: self.severity(),
            file: file.into(),
            line,
            column,
            details: self.details(),
            message: self.message(),
        }
    }
}

/// A list of `{commodity, quantity}`.
fn quantities(amounts: &[(String, String)]) -> Vec<Value> {
    amounts
        .iter()
        .map(|(c, q)| json!({ "commodity": c, "quantity": q }))
        .collect()
}

/// `details` with the line that was not read, when it is reported.
fn with_text(mut details: Value, text: Option<&str>) -> Value {
    if let Some(text) = text {
        details["text"] = json!(text);
    }
    details
}

impl From<Unbalanced> for Diagnostic {
    fn from(unbalanced: Unbalanced) -> Self {
        match unbalanced {
            Unbalanced::Residual { group, residual } => {
                Diagnostic::HledgerResidual { group, residual }
            }
            Unbalanced::TwoElided { group } => Diagnostic::TwoElidedAmounts { group },
            Unbalanced::ConversionWithCost => Diagnostic::ConversionPostingWithCost,
            Unbalanced::UnsupportedConversion => {
                Diagnostic::unsupported(Unsupported::CONVERSION_POSTINGS)
            }
        }
    }
}

/// The finding for what the walk over the transactions of `file` met.
pub(crate) fn issue_finding(file: &str, issue: Issue) -> Finding {
    match issue {
        Issue::Unbalanced { line, problem } => Diagnostic::from(problem).at(file, line, None),
        Issue::AssertionFailed {
            line,
            column,
            account,
            commodity,
            expected,
            actual,
            total,
            inclusive,
        } => Diagnostic::HledgerAssertionFailed {
            account,
            commodity,
            expected,
            actual,
            total,
            inclusive,
        }
        .at(file, line, Some(column)),
        Issue::AssignmentPostingDate { line, account } => {
            Diagnostic::AssignmentWithPostingDate { account }.at(file, line, None)
        }
    }
}
