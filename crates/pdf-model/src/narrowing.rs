//! A number the file states, held in the `f32` this crate's geometry is carried in.
//!
//! ISO 32000-2 Annex C has a reader's reals bounded, and a number written past `f32`'s range
//! narrows to an infinity. An infinity in a display list makes a backend refuse the whole page, so
//! a number is judged where it is read (ADR 2759): by [`finite`] where no number is what such an
//! entry then states, and by [`saturated`] where the largest one means what the file meant.

/// `value` as an `f32`, or `None` where it is past that type's range.
pub(crate) fn finite(value: f64) -> Option<f32> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a value outside f32's range narrows to an infinity, which the test below refuses"
    )]
    let narrowed = value as f32;
    narrowed.is_finite().then_some(narrowed)
}

/// `value` as an `f32`, one past that type's range as its largest value of the same sign.
pub(crate) fn saturated(value: f64) -> f32 {
    // not a repair: the nearest number this type holds to the one the file states.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "clamped to f32's own range first"
    )]
    let narrowed = value.clamp(f64::from(f32::MIN), f64::from(f32::MAX)) as f32;
    narrowed
}

#[cfg(test)]
mod tests {
    use super::{finite, saturated};

    #[test]
    fn a_number_past_the_range_is_none_or_the_largest() {
        assert_eq!(finite(0.5), Some(0.5));
        assert_eq!(finite(-1e39), None);
        assert_eq!(finite(f64::INFINITY), None);
        assert_eq!(saturated(0.5).to_bits(), 0.5_f32.to_bits());
        assert_eq!(saturated(-1e39).to_bits(), f32::MIN.to_bits());
        assert_eq!(saturated(1e39).to_bits(), f32::MAX.to_bits());
    }
}
