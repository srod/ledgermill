//! The number the booking crate computes with: the reference's 28 digits, in a value which can
//! be copied. `rust_decimal` has 28 decimal *places*, which loses digits of a small price or cost.
//! The arithmetic is `pydec`'s; this only holds its result.

use super::pydec::Num;
use limabean_booking::{Number, Sign};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// `coefficient * 10^exponent`, with the digits it was written or worked out with: `2.00` and `2`
/// are equal and keep their own places.
///
/// Booking copies every lot of an account for each transaction, so this is kept to 16 bytes: the
/// coefficient takes 96 bits, which hold any result of arithmetic (28 digits need 94). In words,
/// not bytes, which wasm reads one at a time.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Figure {
    /// Two's complement, little end first, within [`Figure::LIMIT`] of zero either way.
    words: [u32; 3],
    /// Twice the exponent, plus one for a zero with a minus sign, which prints as `-0.00`.
    tail: i32,
}

impl Figure {
    /// The largest coefficient held, the same either side of zero, so negating always fits.
    const LIMIT: i128 = (1 << 95) - 1;
    /// The largest exponent held, either side of zero: what `tail` has room for.
    const EXPONENTS: i32 = i32::MAX >> 1;
    /// The first coefficient too long for the reference to keep as it is.
    const DIGITS: u128 = 10u128.pow(28);

    /// `coefficient` must be within [`Figure::LIMIT`] of zero, and `exponent` within
    /// [`Figure::EXPONENTS`].
    fn packed(coefficient: i128, exponent: i32) -> Figure {
        let [a, b, c, d, e, f, g, h, i, j, k, l, ..] = coefficient.to_le_bytes();
        Figure {
            words: [
                u32::from_le_bytes([a, b, c, d]),
                u32::from_le_bytes([e, f, g, h]),
                u32::from_le_bytes([i, j, k, l]),
            ],
            tail: exponent << 1,
        }
    }

    fn negative_zero(exponent: i32) -> Figure {
        Figure {
            words: [0; 3],
            tail: (exponent << 1) | 1,
        }
    }

    fn is_negative_zero(self) -> bool {
        self.tail & 1 != 0
    }

    fn exponent(self) -> i32 {
        self.tail >> 1
    }

    fn coefficient(self) -> i128 {
        let [low, middle, high] = self.words;
        i128::from(high.cast_signed()) << 64 | i128::from(middle) << 32 | i128::from(low)
    }

    /// `None` for a number past what is held: a coefficient past 96 bits, which only a written
    /// number of 29 digits or more can have, or an exponent no journal comes near.
    pub(super) fn of(n: &Num) -> Option<Figure> {
        let (coefficient, exponent, negative_zero) = n.parts()?;
        let exponent = i32::try_from(exponent)
            .ok()
            .filter(|e| (-Figure::EXPONENTS..=Figure::EXPONENTS).contains(e))?;
        if negative_zero {
            return Some(Figure::negative_zero(exponent));
        }
        (-Figure::LIMIT..=Figure::LIMIT)
            .contains(&coefficient)
            .then(|| Figure::packed(coefficient, exponent))
    }

    pub(super) fn num(self) -> Num {
        Num::from_parts(
            self.coefficient(),
            i64::from(self.exponent()),
            self.is_negative_zero(),
        )
    }

    /// The same value with no trailing zeros, which equal values share.
    fn reduced(self) -> (i128, i32) {
        let (mut coefficient, mut exponent) = (self.coefficient(), self.exponent());
        if coefficient == 0 {
            return (0, 0);
        }
        while coefficient % 10 == 0 {
            coefficient /= 10;
            exponent = exponent.saturating_add(1);
        }
        (coefficient, exponent)
    }

    /// The sum of two figures written alike which needs no rounding, without going through
    /// [`Num`]: most of what booking adds. `None` leaves it to [`Num`], which also knows the
    /// signs of zeros.
    fn quick_add(self, other: Figure) -> Option<Figure> {
        // one test for the same exponent and neither a negative zero
        if self.tail != other.tail || self.is_negative_zero() {
            return None;
        }
        let sum = self.coefficient().checked_add(other.coefficient())?;
        (sum.unsigned_abs() < Figure::DIGITS).then(|| Figure::packed(sum, self.exponent()))
    }

    /// Half to even to `places`, a negative number which rounds to zero keeping its sign.
    pub(super) fn rounded_to(self, places: u32) -> Option<Figure> {
        let rounded = Figure::of(&self.num().quantized(places))?;
        let negative = self.coefficient() < 0 || self.is_negative_zero();
        // The sign of a zero is that of what was rounded, whatever `quantized` gave it.
        Some(match (rounded.coefficient(), negative) {
            (0, true) => Figure::negative_zero(rounded.exponent()),
            (0, false) => Figure::packed(0, rounded.exponent()),
            _ => rounded,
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
        if self.exponent() == other.exponent() {
            self.coefficient().cmp(&other.coefficient())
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
        // within the limit either side, so it cannot wrap
        Figure::packed(self.coefficient().wrapping_neg(), self.exponent())
    }
}

impl Number for Figure {
    fn abs(&self) -> Self {
        Figure::packed(self.coefficient().wrapping_abs(), self.exponent())
    }

    fn sign(&self) -> Option<Sign> {
        match self.coefficient().cmp(&0) {
            Ordering::Less => Some(Sign::Negative),
            Ordering::Equal => None,
            Ordering::Greater => Some(Sign::Positive),
        }
    }

    fn zero() -> Self {
        Figure::default()
    }

    fn new(m: i64, scale: u32) -> Self {
        let exponent =
            i32::try_from(scale).map_or(-Figure::EXPONENTS, |scale| -scale.min(Figure::EXPONENTS));
        Figure::packed(i128::from(m), exponent)
    }

    fn checked_add(self, other: Self) -> Option<Self> {
        self.quick_add(other)
            .or_else(|| Figure::of(&self.num().add(&other.num())))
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
        u32::try_from(self.exponent().saturating_neg()).unwrap_or(0)
    }

    fn rescaled(self, scale: u32) -> Self {
        Figure::of(&self.num().quantized(scale)).unwrap_or(self)
    }
}

// What is held is not seen from outside: the size for the speed of booking, and that the quick sum
// is the sum `Num` gives.
#[cfg(test)]
mod tests {
    use super::{Figure, Num};
    use limabean_booking::Number;
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

    #[test]
    fn a_figure_takes_16_bytes() {
        assert_eq!(size_of::<Figure>(), 16);
        assert_eq!(size_of::<Option<Figure>>(), 20);
    }

    fn figures() -> Vec<Figure> {
        const EDGE: i128 = 10i128.pow(28);
        let mut coefficients = vec![
            0,
            1,
            2,
            5,
            100,
            12_345,
            i128::from(u64::MAX),
            EDGE / 2 - 1,
            EDGE / 2,
            EDGE - 2,
            EDGE - 1,
            EDGE,
            EDGE + 1,
            3 * EDGE,
            Figure::LIMIT,
        ];
        coefficients.extend(coefficients.clone().iter().map(|c| -c));
        let exponents = [-30, -28, -2, -1, 0, 1, 27];
        let mut figures: Vec<Figure> = exponents
            .iter()
            .flat_map(|&e| coefficients.iter().map(move |&c| Figure::packed(c, e)))
            .collect();
        figures.extend(exponents.iter().map(|&e| Figure::negative_zero(e)));
        figures
    }

    // Compared as written, so that the places and the sign of a zero count too.
    #[test]
    fn the_quick_sum_is_the_sum_of_num() {
        let figures = figures();
        for &a in &figures {
            for &b in &figures {
                let slow = Figure::of(&a.num().add(&b.num()));
                assert_eq!(
                    a.checked_add(b).map(|sum| sum.to_string()),
                    slow.map(|sum| sum.to_string()),
                    "{a} + {b}"
                );
            }
        }
    }

    // Lots are grouped by cost, so a cost written otherwise must hash alike.
    #[test]
    fn equal_values_written_differently_hash_alike() {
        let hash = |figure: Figure| BuildHasherDefault::<DefaultHasher>::default().hash_one(figure);
        for (a, b) in [
            (Figure::packed(2, 0), Figure::packed(200, -2)),
            (Figure::packed(-5, 3), Figure::packed(-5000, 0)),
            (Figure::packed(0, 0), Figure::packed(0, -2)),
            (Figure::packed(0, 0), Figure::negative_zero(-2)),
        ] {
            assert_eq!(a, b);
            assert_eq!(hash(a), hash(b), "{a} and {b}");
        }
        assert_ne!(hash(Figure::packed(2, 0)), hash(Figure::packed(2, 1)));
    }

    #[test]
    fn what_is_held_reads_back() {
        for figure in figures() {
            let back = Figure::of(&figure.num()).map(|f| f.to_string());
            assert_eq!(back, Some(figure.to_string()));
            assert_eq!(-(-figure), figure);
        }
        let past = |c: i128| Figure::of(&Num::from_parts(c, 0, false));
        assert!(past(Figure::LIMIT).is_some() && past(-Figure::LIMIT).is_some());
        assert!(past(Figure::LIMIT + 1).is_none() && past(-Figure::LIMIT - 1).is_none());
    }
}
