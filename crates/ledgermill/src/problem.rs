//! What a parser can say about a line it did not accept: either the reference tool would reject
//! it too (`Invalid`), or it is something ledgermill does not read yet (`Unsupported`).

/// Something ledgermill does not read yet, or a question it does not answer. The reference tool
/// accepts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsupported {
    Include,
    /// An hledger wildcard of a form whose matches ledgermill does not work out; on the wire the
    /// same construct as `Include`.
    IncludePattern,
    /// Matching wildcards, or reading files again, has cost more than the budget of the load
    /// allows.
    IncludeLimit,
    /// A date without a year and no `Y` directive: the reference tool uses the current year.
    DateWithoutYear,
    /// A carriage return inside a line.
    ControlCharacter,
    NumberTooLarge,
    /// Conversion postings and prices in a shape whose rule is not pinned down.
    ConversionPostings,
    /// A period expression whose verdict the spec notes do not settle.
    PeriodExpression,
    /// A timeclock file, read by the reference tool by its extension.
    Timeclock,
    /// A timedot file, read by the reference tool by its extension.
    Timedot,
    /// A CSV file, read by the reference tool by its extension (with rules of its own).
    Csv,
    /// A `P` line whose rate is followed by a price, a lot or a label.
    PriceAnnotation,
    /// A regex alias whose NFA, count, or expanded account name is too large to handle safely.
    AliasTooLarge,
    /// An account name over 64 KiB, an `apply account` nesting that makes one, or the account
    /// names of a load adding up to more than its work budget allows.
    AccountTooLarge,
    /// A valuation asked in the empty commodity.
    ValueWithoutCommodity,
    /// Conversion postings for which the postings `--cost` drops are not known.
    CostConversionPostings,
    /// A chain of prices whose product is too large; on the wire the same as `NumberTooLarge`.
    PricePathTooLarge,
    /// A printed holding quantity that cannot be read back.
    HoldingsSum,
    /// A zero price in a Beancount pair that is priced both ways.
    PriceBothWays,
    /// Beancount arithmetic the parser cannot read.
    NumberExpression,
    /// A price to work out next to a cost, or with zero units.
    InferredPrice,
    /// A cost with one part of `#` left out.
    CostPartial,
    /// A cost that merges lots (`{*}`).
    CostMerge,
    /// A figure with more digits than are handled.
    NumberTooPrecise,
    /// Too many `check_commodity` lines, or errors from them.
    CheckCommodityLimit,
    /// Too many `implicit_prices` lines, or price entries from them.
    ImplicitPricesLimit,
    /// Too many `noduplicates` lines, or errors from them.
    NoDuplicatesLimit,
    /// Too many `sellgains` lines, or errors from them.
    SellGainsLimit,
    /// Too many `unique_prices` lines, or price entries in their errors.
    UniquePricesLimit,
}

impl Unsupported {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Unsupported::Include | Unsupported::IncludePattern => "include",
            Unsupported::IncludeLimit => "include-limit",
            Unsupported::DateWithoutYear => "date-without-year",
            Unsupported::ControlCharacter => "control-character",
            Unsupported::NumberTooLarge => "number-too-large",
            Unsupported::ConversionPostings => "conversion-postings",
            Unsupported::PeriodExpression => "period-expression",
            Unsupported::Timeclock => "timeclock",
            Unsupported::Timedot => "timedot",
            Unsupported::Csv => "csv",
            Unsupported::PriceAnnotation => "price-annotation",
            Unsupported::AliasTooLarge => "alias-too-large",
            Unsupported::AccountTooLarge => "account-too-large",
            Unsupported::ValueWithoutCommodity => "value-without-commodity",
            Unsupported::CostConversionPostings => "cost-conversion-postings",
            Unsupported::PricePathTooLarge => "number-too-large",
            Unsupported::HoldingsSum => "holdings-sum",
            Unsupported::PriceBothWays => "price-both-ways",
            Unsupported::NumberExpression => "number-expression",
            Unsupported::InferredPrice => "inferred-price",
            Unsupported::CostPartial => "cost-partial",
            Unsupported::CostMerge => "cost-merge",
            Unsupported::NumberTooPrecise => "number-too-precise",
            Unsupported::CheckCommodityLimit => "check-commodity-limit",
            Unsupported::ImplicitPricesLimit => "implicit-prices-limit",
            Unsupported::NoDuplicatesLimit => "noduplicates-limit",
            Unsupported::SellGainsLimit => "sellgains-limit",
            Unsupported::UniquePricesLimit => "unique-prices-limit",
        }
    }

    pub(crate) fn message(self) -> &'static str {
        match self {
            Unsupported::Include => "Including other files is not supported.",
            Unsupported::IncludePattern => "This form of wildcard is not supported.",
            Unsupported::IncludeLimit => "These includes are too much work to handle.",
            Unsupported::DateWithoutYear => {
                "A date without a year needs a Y directive before it to be read here."
            }
            Unsupported::ControlCharacter => "A carriage return inside a line is not supported.",
            Unsupported::NumberTooLarge => "This number is too large to handle.",
            Unsupported::ConversionPostings => {
                "Conversion postings in this arrangement are not supported yet."
            }
            Unsupported::PeriodExpression => {
                "This period expression is not one ledgermill can tell the reference tool's verdict on."
            }
            Unsupported::Timeclock => "Timeclock files are not supported.",
            Unsupported::Timedot => "Timedot files are not supported.",
            Unsupported::Csv => "CSV files are not supported.",
            Unsupported::PriceAnnotation => {
                "A price, a lot or a label after the rate of a P line is not supported."
            }
            Unsupported::AliasTooLarge => {
                "This alias or its expanded account name is too large to handle."
            }
            Unsupported::AccountTooLarge => {
                "The account names of this journal are too large to handle."
            }
            Unsupported::ValueWithoutCommodity => "Valuing in no commodity is not supported.",
            Unsupported::CostConversionPostings => {
                "Which postings --cost drops is not known for conversion postings with several priced postings or an assignment."
            }
            Unsupported::PricePathTooLarge => "A price path produces a number too large to handle.",
            Unsupported::HoldingsSum => {
                "A quantity of a holding could not be read back to be added."
            }
            Unsupported::PriceBothWays => {
                "A price of zero in a pair that is priced both ways is not supported."
            }
            Unsupported::NumberExpression => {
                "This arithmetic is not supported yet: put a sign in front of a sign, or a sum after `~`, in parentheses."
            }
            Unsupported::InferredPrice => "A price to work out next to a cost is not supported.",
            Unsupported::CostPartial => {
                "A cost with one part of `#` left out is not supported yet."
            }
            Unsupported::CostMerge => "Merging lots with {*} is not supported.",
            Unsupported::NumberTooPrecise => "This number needs more digits than are handled.",
            Unsupported::CheckCommodityLimit => {
                "Repeating check_commodity produces too many errors to handle."
            }
            Unsupported::ImplicitPricesLimit => {
                "Repeating implicit_prices produces too many price entries to handle."
            }
            Unsupported::NoDuplicatesLimit => {
                "Repeating noduplicates produces too many errors to handle."
            }
            Unsupported::SellGainsLimit => {
                "Repeating sellgains produces too many errors to handle."
            }
            Unsupported::UniquePricesLimit => {
                "Repeating unique_prices produces too many errors to handle."
            }
        }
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
