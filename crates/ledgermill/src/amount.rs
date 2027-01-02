//! Amounts as journals write them: a number with an optional commodity symbol on either side,
//! signs, quotes. See `spec/hledger/amount-forms.md` and `spec/hledger/numbers.md`.

use crate::chars::{is_blank, is_symbol_char, trim_blank};
use crate::cursor::Cursor;
use crate::decimal::Decimal;
use crate::number::{Mark, read_number};
use crate::problem::{Parsed, invalid};
use std::collections::HashMap;
use std::rc::Rc;

/// What has been declared about numbers so far (`decimal-mark`, `commodity`, `D`). Directives
/// only affect the lines after them; which of them outlast an included file is the parser's rule.
#[derive(Debug, Default, Clone)]
pub(crate) struct Styles {
    pub decimal_mark: Option<Mark>,
    pub commodity_marks: HashMap<String, Mark>,
    /// `D`: the commodity of amounts written without one, and the mark of its sample amount.
    pub default_commodity: Option<(Rc<str>, Option<Mark>)>,
    /// The decimal places of `D`'s sample amount: a `P` rate with no commodity is listed with at
    /// least as many.
    pub default_places: u32,
    /// Nobody reads the values read with these styles (a rule's amounts): only their shape is
    /// checked.
    pub shape_only: bool,
    /// Counts the changes of `commodity_marks`: equal counts of one reading mean equal marks.
    pub mark_changes: u64,
}

impl Styles {
    /// What the latest `commodity` directive for `commodity` says: its mark, or none.
    pub(crate) fn set_commodity_mark(&mut self, commodity: String, mark: Option<Mark>) {
        if self.commodity_marks.get(&commodity).copied() != mark {
            self.mark_changes += 1;
        }
        match mark {
            Some(mark) => {
                self.commodity_marks.insert(commodity, mark);
            }
            None => {
                self.commodity_marks.remove(&commodity);
            }
        }
    }

    /// Styles that read every amount with `mark`.
    pub(crate) fn with_decimal_mark(mark: Option<Mark>) -> Self {
        Self {
            decimal_mark: mark,
            ..Self::default()
        }
    }

    /// The mark of `D`'s sample.
    pub(crate) fn default_mark(&self) -> Option<Mark> {
        self.default_commodity.as_ref().and_then(|(_, mark)| *mark)
    }

    /// What decides a lone `.`/`,` in an amount written with `commodity` (empty when none is
    /// written, whatever `D` then gives it).
    fn mark_for(&self, commodity: &str) -> Option<Mark> {
        let declared = self.commodity_marks.get(commodity).copied();
        precedence(self.decimal_mark, declared, self.default_mark())
    }
}

/// A `decimal-mark` directive, else a `commodity` directive for the commodity, else `D`.
pub(crate) fn precedence(
    decimal: Option<Mark>,
    commodity: Option<Mark>,
    default: Option<Mark>,
) -> Option<Mark> {
    decimal.or(commodity).or(default)
}

/// What the sample amount of a `commodity`, `format` or `D` line gives.
pub(crate) struct Sample {
    pub commodity: String,
    pub mark: Option<Mark>,
    pub places: u32,
    /// No symbol is written, not even `""`: what it gives depends on the `D` in force.
    pub bare: bool,
}

/// Reads a sample like any amount, so the marks in `styles` decide a lone `.`/`,`; it must end
/// up with a decimal mark. A bare one under a `D` is instead an amount of `D`'s commodity that
/// carries `D`'s mark, whatever its own notation. `format_of` is the symbol of the directive
/// of a `format` line, which the sample's commodity must be.
pub(crate) fn sample_mark(
    styles: &Styles,
    text: &str,
    trailing_ok: bool,
    format_of: Option<&str>,
) -> Parsed<Sample> {
    let mut cur = Cursor::new(text);
    cur.take_while(is_blank);
    let amount = read_amount(&mut cur, styles, Default::Ignore)?;
    let bare = !amount.named;
    let given = styles.default_commodity.as_ref().filter(|_| bare);
    if given.is_none() && amount.mark.is_none() {
        return invalid("A commodity directive's number needs a decimal mark.");
    }
    let after = trim_blank(cur.rest());
    if !(trailing_ok || after.is_empty() || after.starts_with(';')) {
        return invalid("Unexpected text after the amount.");
    }
    let places = amount.quantity.places();
    let sample = match given {
        Some((commodity, mark)) => Sample {
            commodity: commodity.to_string(),
            mark: *mark,
            places: places.max(styles.default_places),
            bare,
        },
        None => Sample {
            commodity: amount.commodity,
            mark: amount.mark,
            places,
            bare,
        },
    };
    if format_of.is_some_and(|symbol| symbol != sample.commodity) {
        return invalid("The format's commodity differs from the directive's.");
    }
    Ok(sample)
}

/// An amount as read: its commodity and exact quantity, and the decimal mark it used.
#[derive(Debug, Clone)]
pub(crate) struct ReadAmount {
    pub commodity: String,
    pub quantity: Decimal,
    pub mark: Option<Mark>,
    /// A commodity symbol was written, `""` included (not taken from `D`).
    pub named: bool,
}

/// Whether to give a commodity-less amount the `D` commodity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Default {
    Apply,
    Ignore,
}

fn read_sign(cur: &mut Cursor) -> bool {
    if cur.eat('-') {
        true
    } else {
        cur.eat('+');
        false
    }
}

/// A commodity symbol: `"quoted"` or a run of symbol characters. `None` if there is none here.
pub(crate) fn read_symbol(cur: &mut Cursor) -> Option<Parsed<String>> {
    if cur.eat('"') {
        let text = cur.take_while(|c| c != '"' && c != '\n');
        if !cur.eat('"') {
            return Some(invalid("A quoted commodity symbol is not closed."));
        }
        return Some(Ok(text.to_string()));
    }
    let text = cur.take_while(is_symbol_char);
    (!text.is_empty()).then(|| Ok(text.to_string()))
}

/// Read an amount at the cursor. The cursor stops right after it.
pub(crate) fn read_amount(
    cur: &mut Cursor,
    styles: &Styles,
    default: Default,
) -> Parsed<ReadAmount> {
    // One sign before everything; a second one is allowed only after a left-hand symbol, and
    // two minus signs cancel out.
    let mut negative = read_sign(cur);
    cur.skip_blanks();
    let left = read_symbol(cur).transpose()?;
    if left.is_some() {
        cur.skip_blanks();
        negative ^= read_sign(cur);
        cur.skip_blanks();
    }
    if matches!(cur.peek(), Some('-' | '+')) {
        return invalid("An amount has at most one sign before its number.");
    }
    let Some(raw) = read_number(cur).transpose()? else {
        return invalid("An amount was expected.");
    };
    let symbol = match left {
        Some(symbol) => Some(symbol),
        None => {
            let mut after = *cur;
            after.skip_blanks();
            match read_symbol(&mut after).transpose()? {
                Some(symbol) => {
                    *cur = after;
                    Some(symbol)
                }
                None => None,
            }
        }
    };
    let named = symbol.is_some();
    // Read before `D`'s commodity is given: its `commodity` mark does not read a bare number.
    let mark = styles.mark_for(symbol.as_deref().unwrap_or(""));
    let commodity = match (symbol, &styles.default_commodity, default) {
        (Some(symbol), _, _) => symbol,
        (None, Some((symbol, _)), Default::Apply) => symbol.to_string(),
        (None, _, _) => String::new(),
    };
    let number = raw.settle(mark, styles.shape_only)?;
    // Exact as written; rounding to ten places happens only when a quantity is reported.
    let value = number.value;
    let quantity = if negative { value.negated() } else { value };
    Ok(ReadAmount {
        commodity,
        quantity,
        mark: number.mark,
        named,
    })
}
