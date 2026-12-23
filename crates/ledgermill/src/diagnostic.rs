//! What a finding says. A [`Diagnostic`] is one kind of finding with its own payload, so a code
//! cannot be paired with the details of another: the code, the severity, the details and the
//! message all follow from the variant. Only the location is given by the caller.

use crate::balance::{Group, Unbalanced};
use crate::beancount::plugin_refusal_message;
use crate::decimal::Decimal;
use crate::model::{Finding, Severity};
use crate::problem::{Problem, Unsupported};
use crate::walk::Issue;
use serde_json::{Value, json};

/// The code of everything ledgermill refuses, which callers look for among the findings.
pub(crate) const UNSUPPORTED_SYNTAX: &str = "unsupported-syntax";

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
}

/// What is read and left out.
#[derive(Clone, Copy)]
pub(crate) enum Ignored {
    AutomatedRule,
    PeriodicRule,
}

impl Ignored {
    fn id(self) -> &'static str {
        match self {
            Ignored::AutomatedRule => "automated-rule",
            Ignored::PeriodicRule => "periodic-rule",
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
            Diagnostic::HledgerParseError { .. } => "parse-error",
            Diagnostic::UnsupportedSyntax { .. }
            | Diagnostic::UnsupportedPlugin { .. }
            | Diagnostic::UnsupportedOption { .. }
            | Diagnostic::UnsupportedAverageBooking { .. } => UNSUPPORTED_SYNTAX,
            Diagnostic::IgnoredSyntax(_) => "ignored-syntax",
            Diagnostic::InvalidArgument { .. } => "invalid-argument",
            Diagnostic::HledgerAssertionFailed { .. } => "assertion-failed",
            Diagnostic::AssignmentWithPostingDate { .. } => "assignment-with-posting-date",
            Diagnostic::ConversionPostingWithCost
            | Diagnostic::TwoElidedAmounts { .. }
            | Diagnostic::HledgerResidual { .. } => "unbalanced-transaction",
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
            | Diagnostic::InvalidArgument { .. }
            | Diagnostic::HledgerAssertionFailed { .. }
            | Diagnostic::AssignmentWithPostingDate { .. }
            | Diagnostic::ConversionPostingWithCost
            | Diagnostic::TwoElidedAmounts { .. }
            | Diagnostic::HledgerResidual { .. } => Severity::Error,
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
            Diagnostic::HledgerResidual { group, residual } => json!({
                "group": group.id(),
                "residual": residual
                    .iter()
                    .map(|(c, q)| json!({ "commodity": c, "quantity": q }))
                    .collect::<Vec<_>>(),
            }),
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
            Diagnostic::HledgerResidual { .. } => "The postings do not add up to zero.".into(),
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
                Diagnostic::unsupported(Unsupported::ConversionPostings)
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
