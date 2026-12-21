//! The file's own numbers, held exactly, for the two decisions that ask whether two positions
//! along a dash pattern "coincide exactly": ISO 32000-2 §8.4.3.6, through [`crate::closing`] and
//! [`crate::dash_end`].
//!
//! # Why not the `f32` the display list carries
//!
//! Because the coincidence is the file's and the `f32` is not. §7.3.3:
//!
//! > A real value shall be written as one or more decimal digits with an optional sign and a
//! > leading, trailing, or embedded PERIOD (2Eh) (decimal point).
//!
//! so every length a content stream states is a decimal, and `[0 1.2] 0 d` on a rule `3.6` long
//! puts a dot exactly at its end. Their binary images do not agree: `3.6_f32.rem_euclid(1.2)` is
//! `1.1999998`, so the same question asked of the `f32`s is answered by rounding, and answered
//! differently for `[0 0.6]` on `2.4`, whose ratio happens to be exact in binary. A margin on the
//! comparison would be a tolerance nobody derived, and it would take the neighbouring case with
//! it — a close that lands a hair inside its last on-dash is the case §8.4.3.4 joins.
//!
//! # What is recovered, and how far it can be trusted
//!
//! Each `f32` is read back as the shortest decimal that rounds to it, which is what Rust's `{:e}`
//! prints. A decimal of at most six significant digits — single precision's guaranteed round trip
//! — is recovered exactly, since no shorter decimal rounds to the same `f32` without contradicting
//! that guarantee. A file that states more digits than that has already lost them when its number
//! became an `f32`; §7.3.3 allows exactly that ("\[t]he range and precision of numbers may be limited
//! by the internal representations used in the computer on which the PDF processor is running"),
//! and Annex C names single precision as one such representation.
//!
//! The arithmetic on the recovered decimals is exact: sums, differences and the reduction by the
//! period are integer operations at a common power of ten, and a straight segment's length is an
//! exact square root or provably not a decimal at all — see [`segment_length`]. Arithmetic that
//! would pass `i128` gives `None`, and the callers read that as no coincidence established, which
//! is the module's answer for a cubic's arc length too.

use crate::geom::Point;

/// A decimal number held exactly: `digits × 10^−scale`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decimal {
    /// The number's digits, signed.
    digits: i128,
    /// How many of them follow the decimal point.
    scale: u32,
}

impl Decimal {
    /// Nothing.
    pub(crate) const ZERO: Self = Self {
        digits: 0,
        scale: 0,
    };

    /// The shortest decimal that rounds to `value`, or `None` for a value that is not finite or
    /// whose digits pass `i128` once its exponent is applied.
    pub(crate) fn of(value: f32) -> Option<Self> {
        use std::io::Write as _;
        if !value.is_finite() {
            return None;
        }
        // `{:e}` prints the shortest digits that read back as the same `f32`, in at most a
        // sign, nine digits, a point, an `e` and a three-character exponent.
        let mut buffer = [0_u8; 32];
        let written = {
            let mut cursor: &mut [u8] = &mut buffer;
            write!(cursor, "{value:e}").ok()?;
            32_usize.checked_sub(cursor.len())?
        };
        let text = std::str::from_utf8(buffer.get(..written)?).ok()?;
        let (mantissa, exponent) = text.split_once('e')?;
        let exponent: i64 = exponent.parse().ok()?;
        let (negative, unsigned) = match mantissa.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, mantissa),
        };
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        let mut digits = 0_i128;
        for digit in whole.bytes().chain(fraction.bytes()) {
            let value = i128::from(digit.checked_sub(b'0').filter(|d| *d <= 9)?);
            digits = digits.checked_mul(10)?.checked_add(value)?;
        }
        if negative {
            digits = digits.checked_neg()?;
        }
        // value = digits × 10^shift
        let shift = exponent.checked_sub(i64::try_from(fraction.len()).ok()?)?;
        if shift >= 0 {
            let up = 10_i128.checked_pow(u32::try_from(shift).ok()?)?;
            Some(Self {
                digits: digits.checked_mul(up)?,
                scale: 0,
            })
        } else {
            Some(Self {
                digits,
                scale: u32::try_from(shift.checked_neg()?).ok()?,
            })
        }
    }

    /// The two numbers' digits at their common scale, and that scale.
    fn aligned(self, other: Self) -> Option<(i128, i128, u32)> {
        let scale = self.scale.max(other.scale);
        let lift = |number: Self| {
            number
                .digits
                .checked_mul(10_i128.checked_pow(scale.checked_sub(number.scale)?)?)
        };
        Some((lift(self)?, lift(other)?, scale))
    }

    /// `self + other`.
    pub(crate) fn plus(self, other: Self) -> Option<Self> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Self {
            digits: a.checked_add(b)?,
            scale,
        })
    }

    /// `self − other`.
    pub(crate) fn minus(self, other: Self) -> Option<Self> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Self {
            digits: a.checked_sub(b)?,
            scale,
        })
    }

    /// `self × 2`.
    pub(crate) fn doubled(self) -> Option<Self> {
        Some(Self {
            digits: self.digits.checked_mul(2)?,
            scale: self.scale,
        })
    }

    /// Whether the number is greater than zero.
    pub(crate) fn is_positive(self) -> bool {
        self.digits > 0
    }

    /// `self` reduced into `[0, period)`, for a positive `period` — §8.4.3.6's phase reduction,
    /// which adds or takes away whole periods.
    pub(crate) fn rem_euclid(self, period: Self) -> Option<Self> {
        let (a, p, scale) = self.aligned(period)?;
        if p <= 0 {
            return None;
        }
        Some(Self {
            digits: a.rem_euclid(p),
            scale,
        })
    }

    /// Whether the two are the same number, or `None` where comparing them would pass `i128`.
    pub(crate) fn same_as(self, other: Self) -> Option<bool> {
        let (a, b, _) = self.aligned(other)?;
        Some(a == b)
    }
}

/// The exact length of the straight segment from `from` to `to`, or `None` where it is not a
/// decimal or the arithmetic would pass `i128`.
///
/// An axis-aligned segment's length is its extent. Any other is `sqrt(dx² + dy²)`, and with `dx`
/// and `dy` decimals of scale `s` the sum of squares is an integer `S` over `10^2s`, whose square
/// root is a decimal exactly when `S` is a perfect square and irrational otherwise. An irrational
/// segment makes its subpath's length irrational — square roots of distinct square-free integers
/// are linearly independent over the rationals, so positive multiples of them never sum to a
/// rational — and an irrational length never coincides with a pattern position, every one of which
/// is a sum of decimals. So `None` there is the clause's own answer, not a decline.
pub(crate) fn segment_length(from: Point, to: Point) -> Option<Decimal> {
    let dx = Decimal::of(to.x)?.minus(Decimal::of(from.x)?)?;
    let dy = Decimal::of(to.y)?.minus(Decimal::of(from.y)?)?;
    let (x, y, scale) = dx.aligned(dy)?;
    if x == 0 || y == 0 {
        return Some(Decimal {
            digits: x.checked_abs()?.max(y.checked_abs()?),
            scale,
        });
    }
    let square = x.checked_mul(x)?.checked_add(y.checked_mul(y)?)?;
    let root = square.isqrt();
    (root.checked_mul(root)? == square).then_some(Decimal {
        digits: root,
        scale,
    })
}

/// The distance along `dash_array` after which it repeats, exactly, or `None` where there is no
/// pattern: an empty array, or one whose entries do not sum to a positive decimal.
///
/// An odd-length array alternates on and off across its own end, so its period is twice its sum,
/// as [`crate::closing`]'s module says.
pub(crate) fn period(dash_array: &[f32]) -> Option<Decimal> {
    let mut total = Decimal::ZERO;
    for entry in dash_array {
        total = total.plus(Decimal::of(*entry)?)?;
    }
    if dash_array.is_empty() || !total.is_positive() {
        return None;
    }
    if dash_array.len().is_multiple_of(2) {
        Some(total)
    } else {
        total.doubled()
    }
}

#[cfg(test)]
mod tests {
    use super::{Decimal, period, segment_length};
    use crate::geom::Point;

    /// The decimal a file wrote comes back as written, and arithmetic on it is exact where the
    /// same arithmetic on its `f32` image is not.
    #[test]
    fn three_point_six_is_three_whole_periods_of_one_point_two() {
        let length = Decimal::of(3.6).expect("finite");
        let entry = Decimal::of(1.2).expect("finite");
        let at = length.rem_euclid(entry).expect("in range");
        assert_eq!(at.same_as(Decimal::ZERO), Some(true));
        assert!(
            3.6_f32.rem_euclid(1.2) > 1.0,
            "the binary images do not agree, which is why this module exists"
        );
    }

    #[test]
    fn negative_and_large_numbers_are_read_whole() {
        let minus = Decimal::of(-0.0015).expect("finite");
        assert_eq!(
            minus
                .plus(Decimal::of(0.0015).expect("finite"))
                .and_then(|sum| sum.same_as(Decimal::ZERO)),
            Some(true)
        );
        let large = Decimal::of(1.5e20).expect("finite");
        assert_eq!(
            large.same_as(Decimal::of(150_000_000_000_000_000_000.0).expect("finite")),
            Some(true)
        );
        assert!(Decimal::of(f32::NAN).is_none());
    }

    /// A 3-4-5 triangle's hypotenuse is a decimal; the unit square's diagonal is not.
    #[test]
    fn a_segment_is_measured_exactly_or_not_at_all() {
        let five = segment_length(Point::new(0.0, 0.0), Point::new(0.3, 0.4)).expect("decimal");
        assert_eq!(five.same_as(Decimal::of(0.5).expect("finite")), Some(true));
        assert!(segment_length(Point::new(0.0, 0.0), Point::new(1.0, 1.0)).is_none());
        let along = segment_length(Point::new(2.5, 7.0), Point::new(-1.1, 7.0)).expect("decimal");
        assert_eq!(along.same_as(Decimal::of(3.6).expect("finite")), Some(true));
    }

    #[test]
    fn an_odd_array_repeats_after_twice_its_sum() {
        let odd = period(&[0.1, 0.2, 0.3]).expect("a pattern");
        assert_eq!(odd.same_as(Decimal::of(1.2).expect("finite")), Some(true));
        assert!(period(&[]).is_none());
        assert!(period(&[0.0, 0.0]).is_none());
    }
}
