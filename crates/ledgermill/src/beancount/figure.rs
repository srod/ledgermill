//! The number the booking crate computes with: the reference's 28 digits, in a value which can
//! be copied. `rust_decimal` has 28 decimal *places*, which loses digits of a small price or cost.
//! The arithmetic is `pydec`'s; this only holds its result.

use super::pydec::Num;
use limabean_booking::{Number, Sign};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// `coefficient * 10^exponent`, with the digits it was written or worked out with: `2.00` and `2`
/// are equal and keep their own places. At most 28 digits, so the coefficient always fits.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Figure {
    coefficient: i128,
    exponent: i32,
    /// A zero with a minus sign, which prints as `-0.00`.
    negative_zero: bool,
}

impl Figure {
    /// `None` for a number past what is held: more than 38 digits, which arithmetic rounds away
    /// and a journal cannot write, or an exponent no journal comes near.
    pub(super) fn of(n: &Num) -> Option<Figure> {
        let (coefficient, exponent, negative_zero) = n.parts()?;
        Some(Figure {
            coefficient,
            exponent: i32::try_from(exponent).ok()?,
            negative_zero,
        })
    }

    pub(super) fn num(self) -> Num {
        Num::from_parts(
            self.coefficient,
            i64::from(self.exponent),
            self.negative_zero,
        )
    }

    /// The same value with no trailing zeros, which equal values share.
    fn reduced(self) -> (i128, i32) {
        let (mut coefficient, mut exponent) = (self.coefficient, self.exponent);
        if coefficient == 0 {
            return (0, 0);
        }
        while coefficient % 10 == 0 {
            coefficient /= 10;
            exponent = exponent.saturating_add(1);
        }
        (coefficient, exponent)
    }
}

impl Figure {
    /// Half to even to `places`, a negative number which rounds to zero keeping its sign.
    pub(super) fn rounded_to(self, places: u32) -> Option<Figure> {
        let rounded = Figure::of(&self.num().quantized(places))?;
        Some(Figure {
            negative_zero: rounded.coefficient == 0 && (self.coefficient < 0 || self.negative_zero),
            ..rounded
        })
    }
}

impl PartialEq for Figure {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Figure {}

impl PartialOrd for Figure {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Figure {
    fn cmp(&self, other: &Self) -> Ordering {
        // lots are compared by the thousand, and mostly written alike
        if self.exponent == other.exponent {
            self.coefficient.cmp(&other.coefficient)
        } else {
            self.num().cmp_value(&other.num())
        }
    }
}

impl Hash for Figure {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.reduced().hash(state);
    }
}

impl fmt::Display for Figure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.num().fmt(f)
    }
}

impl std::ops::Neg for Figure {
    type Output = Figure;

    fn neg(self) -> Figure {
        Figure {
            // no coefficient is near `i128::MIN`
            coefficient: self.coefficient.saturating_neg(),
            exponent: self.exponent,
            negative_zero: false,
        }
    }
}

impl Number for Figure {
    fn abs(&self) -> Self {
        Figure {
            coefficient: self.coefficient.saturating_abs(),
            exponent: self.exponent,
            negative_zero: false,
        }
    }

    fn sign(&self) -> Option<Sign> {
        match self.coefficient.cmp(&0) {
            Ordering::Less => Some(Sign::Negative),
            Ordering::Equal => None,
            Ordering::Greater => Some(Sign::Positive),
        }
    }

    fn zero() -> Self {
        Figure::default()
    }

    fn new(m: i64, scale: u32) -> Self {
        Figure {
            coefficient: i128::from(m),
            exponent: i32::try_from(scale).map_or(i32::MIN, |scale| -scale),
            negative_zero: false,
        }
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        Figure::of(&self.num().add(&other.num()))
    }

    fn checked_sub(self, other: Self) -> Option<Self> {
        Figure::of(&self.num().sub(&other.num()))
    }

    fn checked_mul(self, other: Self) -> Option<Self> {
        Figure::of(&self.num().mul(&other.num()))
    }

    fn checked_div(self, other: Self) -> Option<Self> {
        Figure::of(&self.num().div(&other.num())?)
    }

    fn scale(&self) -> u32 {
        u32::try_from(self.exponent.saturating_neg()).unwrap_or(0)
    }

    fn rescaled(self, scale: u32) -> Self {
        Figure::of(&self.num().quantized(scale)).unwrap_or(self)
    }
}
