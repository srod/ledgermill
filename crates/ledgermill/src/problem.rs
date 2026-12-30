//! What a parser can say about a line it did not accept: either the reference tool would reject
//! it too (`Invalid`), or it is something ledgermill does not read yet (`Unsupported`).

/// Something ledgermill does not read yet, or a question it does not answer. The reference tool
/// accepts it. Each refusal is one of the constants below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unsupported {
    id: &'static str,
    message: &'static str,
}

impl Unsupported {
    /// An hledger wildcard of a form whose matches ledgermill does not work out.
    pub(crate) const INCLUDE_PATTERN: Self =
        Self::new("include", "This form of wildcard is not supported.");
    /// Matching wildcards, or reading files again, has cost more than the budget of the load
    /// allows.
    pub(crate) const INCLUDE_LIMIT: Self = Self::new(
        "include-limit",
        "These includes are too much work to handle.",
    );
    /// A date without a year and no `Y` directive: the reference tool uses the current year.
    pub(crate) const DATE_WITHOUT_YEAR: Self = Self::new(
        "date-without-year",
        "A date without a year needs a Y directive before it to be read here.",
    );
    /// A carriage return inside a line.
    pub(crate) const CONTROL_CHARACTER: Self = Self::new(
        "control-character",
        "A carriage return inside a line is not supported.",
    );
    /// A written number, or one worked out from written numbers, that is too large.
    pub(crate) const NUMBER_TOO_LARGE: Self =
        Self::new("number-too-large", "This number is too large to handle.");
    /// Conversion postings and prices in a shape whose rule is not pinned down.
    pub(crate) const CONVERSION_POSTINGS: Self = Self::new(
        "conversion-postings",
        "Conversion postings in this arrangement are not supported yet.",
    );
    /// A period expression whose verdict the spec notes do not settle.
    pub(crate) const PERIOD_EXPRESSION: Self = Self::new(
        "period-expression",
        "This period expression is not one ledgermill can tell the reference tool's verdict on.",
    );
    /// A timeclock file, read by the reference tool by its extension.
    pub(crate) const TIMECLOCK: Self = Self::new("timeclock", "Timeclock files are not supported.");
    /// A timedot file, read by the reference tool by its extension.
    pub(crate) const TIMEDOT: Self = Self::new("timedot", "Timedot files are not supported.");
    /// A CSV file, read by the reference tool by its extension (with rules of its own).
    pub(crate) const CSV: Self = Self::new("csv", "CSV files are not supported.");
    /// A `P` line whose rate is followed by a price, a lot or a label.
    pub(crate) const PRICE_ANNOTATION: Self = Self::new(
        "price-annotation",
        "A price, a lot or a label after the rate of a P line is not supported.",
    );
    /// A regex alias whose NFA, count, or expanded account name is too large to handle safely.
    pub(crate) const ALIAS_TOO_LARGE: Self = Self::new(
        "alias-too-large",
        "This alias or its expanded account name is too large to handle.",
    );
    /// An account name over 64 KiB, an `apply account` nesting that makes one, or the account
    /// names of a load adding up to more than its work budget allows.
    pub(crate) const ACCOUNT_TOO_LARGE: Self = Self::new(
        "account-too-large",
        "The account names of this journal are too large to handle.",
    );
    /// A valuation asked in the empty commodity.
    pub(crate) const VALUE_WITHOUT_COMMODITY: Self = Self::new(
        "value-without-commodity",
        "Valuing in no commodity is not supported.",
    );
    /// Conversion postings for which the postings `--cost` drops are not known.
    pub(crate) const COST_CONVERSION_POSTINGS: Self = Self::new(
        "cost-conversion-postings",
        "Which postings --cost drops is not known for conversion postings with several priced postings or an assignment.",
    );
    /// A chain of prices whose product is too large; on the wire the same as
    /// [`Self::NUMBER_TOO_LARGE`].
    pub(crate) const PRICE_PATH_TOO_LARGE: Self = Self::new(
        Self::NUMBER_TOO_LARGE.id,
        "A price path produces a number too large to handle.",
    );
    /// A printed holding quantity that cannot be read back.
    pub(crate) const HOLDINGS_SUM: Self = Self::new(
        "holdings-sum",
        "A quantity of a holding could not be read back to be added.",
    );
    /// A zero price in a Beancount pair that is priced both ways.
    pub(crate) const PRICE_BOTH_WAYS: Self = Self::new(
        "price-both-ways",
        "A price of zero in a pair that is priced both ways is not supported.",
    );
    /// Beancount arithmetic the parser cannot read.
    pub(crate) const NUMBER_EXPRESSION: Self = Self::new(
        "number-expression",
        "This arithmetic is not supported yet: put a sign in front of a sign, or a sum after `~`, in parentheses.",
    );
    /// A price to work out next to a cost, or with zero units.
    pub(crate) const INFERRED_PRICE: Self = Self::new(
        "inferred-price",
        "A price to work out next to a cost is not supported.",
    );
    /// A cost with one part of `#` left out.
    pub(crate) const COST_PARTIAL: Self = Self::new(
        "cost-partial",
        "A cost with one part of `#` left out is not supported yet.",
    );
    /// A cost that merges lots (`{*}`).
    pub(crate) const COST_MERGE: Self =
        Self::new("cost-merge", "Merging lots with {*} is not supported.");
    /// A figure with more digits than are handled.
    pub(crate) const NUMBER_TOO_PRECISE: Self = Self::new(
        "number-too-precise",
        "This number needs more digits than are handled.",
    );
    /// Too many errors from repeated `check_closing` lines.
    pub(crate) const CHECK_CLOSING_LIMIT: Self = Self::new(
        "check-closing-limit",
        "Repeating check_closing produces too many errors to handle.",
    );
    /// Too many `check_commodity` lines, or errors from them.
    pub(crate) const CHECK_COMMODITY_LIMIT: Self = Self::new(
        "check-commodity-limit",
        "Repeating check_commodity produces too many errors to handle.",
    );
    /// Too many `implicit_prices` lines, or price entries from them.
    pub(crate) const IMPLICIT_PRICES_LIMIT: Self = Self::new(
        "implicit-prices-limit",
        "Repeating implicit_prices produces too many price entries to handle.",
    );
    /// Too many `leafonly` lines, or errors from them.
    pub(crate) const LEAF_ONLY_LIMIT: Self = Self::new(
        "leafonly-limit",
        "Repeating leafonly produces too many errors to handle.",
    );
    /// Too many `noduplicates` lines, or errors from them.
    pub(crate) const NO_DUPLICATES_LIMIT: Self = Self::new(
        "noduplicates-limit",
        "Repeating noduplicates produces too many errors to handle.",
    );
    /// Too many `sellgains` lines, or errors from them.
    pub(crate) const SELL_GAINS_LIMIT: Self = Self::new(
        "sellgains-limit",
        "Repeating sellgains produces too many errors to handle.",
    );
    /// Too many `unique_prices` lines, or price entries in their errors.
    pub(crate) const UNIQUE_PRICES_LIMIT: Self = Self::new(
        "unique-prices-limit",
        "Repeating unique_prices produces too many errors to handle.",
    );

    const fn new(id: &'static str, message: &'static str) -> Self {
        Unsupported { id, message }
    }

    /// The construct's name in a finding. Two refusals may share it.
    pub(crate) fn id(self) -> &'static str {
        self.id
    }

    /// The finding's sentence for the person reading it.
    pub(crate) fn message(self) -> &'static str {
        self.message
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    /// The reference tool rejects this; the text is a short English reason.
    Invalid(&'static str),
    Unsupported(Unsupported),
}

pub(crate) type Parsed<T> = Result<T, Problem>;

pub(crate) fn invalid<T>(reason: &'static str) -> Parsed<T> {
    Err(Problem::Invalid(reason))
}
