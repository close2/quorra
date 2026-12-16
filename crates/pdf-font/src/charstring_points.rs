//! A Type 1 or CFF charstring's points carried through the program's matrix as the program states
//! them, fractions kept (ADR 7837).
//!
//! # The reading
//!
//! ISO 32000-2 §9.2.4 hands a glyph's description over in glyph space: "All path coordinates and
//! metrics shall be interpreted in glyph space." The formats name what a coordinate there can be.
//! The Adobe Type 1 Font Format, section 3.4: "The charstring encoding allows only integers as
//! numeric constants; however, non-integer values can be created as a result of arithmetic
//! operations and passed to the commands", and section 3.3 gives the means: "If additional
//! precision is necessary, expressions such as 145 10 div may be used to provide a number (in this
//! case, 14.5) that cannot be expressed directly in the charstring format." A Type 2 charstring
//! states a fraction directly: Adobe Technical Note #5177, section 3.2, operand byte 255, "This
//! number is interpreted as a Fixed; that is, a signed number with 16 bits of fraction." Neither
//! format, nor §9.2.4, rounds a point to a whole unit anywhere between the charstring and the text
//! matrix.
//!
//! `read-fonts`' `TransformSink` does: to match `FreeType`'s unhinted output, it keeps a point only
//! in whole units, rounded toward negative infinity, before it applies the matrix and any scale,
//! and after the evaluator has already composed `flex` and `seac`. A point the program states at
//! 14.5 is drawn at 14. So the tree evaluates the charstring through the dependency, as before,
//! and carries each point through the same matrix and scale the dependency would — read from the
//! dependency's own `Transform` — with the floor left out: the dependency's arithmetic, step for
//! step, on the stated value. Every other command passes through unchanged.

use skrifa::raw::ps::cs::CommandSink;
use skrifa::raw::ps::transform::Transform;
use skrifa::raw::types::Fixed;

/// A [`CommandSink`] that carries every point through a dependency [`Transform`] without rounding
/// it to a whole unit first, and hands the rest of the commands on as they came.
pub(crate) struct StatedPoints<'a, S> {
    inner: &'a mut S,
    /// `[xx, yx, xy, yy, dx, dy]`: `x' = xx x + xy y + dx`, `y' = yx x + yy y + dy`. The
    /// translation is in the program's units, as the dependency adds it; `None` for the identity,
    /// which the dependency skips too.
    matrix: Option<[f64; 6]>,
    /// The dependency's scale, which takes a unit to 26.6 fixed point: a point is multiplied by
    /// it and divided by 64. `None` where the dependency applies none.
    scale: Option<f64>,
}

impl<'a, S> StatedPoints<'a, S> {
    /// A sink carrying points through `transform` into `inner`.
    pub(crate) fn new(inner: &'a mut S, transform: Transform) -> Self {
        let matrix = transform.matrix;
        let identity = matrix == skrifa::raw::ps::transform::FontMatrix::IDENTITY;
        Self {
            inner,
            // The dependency multiplies a point held as whole units by the four linear elements
            // and adds the translation's raw bits, so the translation counts units, not 16.16.
            matrix: (!identity).then(|| {
                [
                    matrix.xx.to_f64(),
                    matrix.yx.to_f64(),
                    matrix.xy.to_f64(),
                    matrix.yy.to_f64(),
                    f64::from(matrix.dx.to_bits()),
                    f64::from(matrix.dy.to_bits()),
                ]
            }),
            scale: transform.scale.map(|scale| scale.to_f64() / 64.0),
        }
    }

    fn point(&self, x: Fixed, y: Fixed) -> (Fixed, Fixed) {
        let (x, y) = (x.to_f64(), y.to_f64());
        let (x, y) = match self.matrix {
            Some([xx, yx, xy, yy, dx, dy]) => (xx * x + xy * y + dx, yx * x + yy * y + dy),
            None => (x, y),
        };
        let (x, y) = match self.scale {
            Some(scale) => (x * scale, y * scale),
            None => (x, y),
        };
        (Fixed::from_f64(x), Fixed::from_f64(y))
    }
}

impl<S: CommandSink> CommandSink for StatedPoints<'_, S> {
    fn hstem(&mut self, y: Fixed, dy: Fixed) {
        self.inner.hstem(y, dy);
    }

    fn vstem(&mut self, x: Fixed, dx: Fixed) {
        self.inner.vstem(x, dx);
    }

    fn hint_mask(&mut self, mask: &[u8]) {
        self.inner.hint_mask(mask);
    }

    fn counter_mask(&mut self, mask: &[u8]) {
        self.inner.counter_mask(mask);
    }

    fn clear_hints(&mut self) {
        self.inner.clear_hints();
    }

    fn move_to(&mut self, x: Fixed, y: Fixed) {
        let (x, y) = self.point(x, y);
        self.inner.move_to(x, y);
    }

    fn line_to(&mut self, x: Fixed, y: Fixed) {
        let (x, y) = self.point(x, y);
        self.inner.line_to(x, y);
    }

    fn curve_to(&mut self, cx0: Fixed, cy0: Fixed, cx1: Fixed, cy1: Fixed, x: Fixed, y: Fixed) {
        let (cx0, cy0) = self.point(cx0, cy0);
        let (cx1, cy1) = self.point(cx1, cy1);
        let (x, y) = self.point(x, y);
        self.inner.curve_to(cx0, cy0, cx1, cy1, x, y);
    }

    fn close(&mut self) {
        self.inner.close();
    }

    fn finish(&mut self) {
        self.inner.finish();
    }
}
