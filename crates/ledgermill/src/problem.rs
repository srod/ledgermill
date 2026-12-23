//! What a parser can say about a line it did not accept: either the reference tool would reject
//! it too (`Invalid`), or it is something ledgermill does not read yet (`Unsupported`).

/// Something ledgermill does not read yet, or a question it does not answer. The reference tool
/// accepts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsupported {
    Include,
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
}

impl Unsupported {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Unsupported::Include => "include",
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
        }
    }

    pub(crate) fn message(self) -> &'static str {
        match self {
            Unsupported::Include => "Including other files is not supported.",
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
