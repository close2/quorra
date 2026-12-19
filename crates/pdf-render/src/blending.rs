//! Compositing a page in a subtractive blending colour space (ISO 32000-2 §11.4.7).
//!
//! §11.4.7 puts a colour space under the whole page:
//!
//! > All page-level compositing shall be done in the default blending colour space of the
//! > page, and the entire result shall then, if the colour spaces are not equivalent, be
//! > converted to the native colour space of the output device before being composited with
//! > the context-dependent backdrop.
//!
//! Where that space has four components and the device raster holds three, the two orders of
//! operation are the same picture only if the conversion out is affine, and this tree's is
//! not (ADR 0251). What makes the four components fit anyway is that §11.3.3's compositing is
//! **per component**: a rasteriser that composites three channels composites four if it is
//! run twice on the same geometry with a different three loaded, and §11.3.5.2's separable
//! blend functions are per component as well. So a page is drawn twice — once carrying cyan,
//! magenta and yellow, once carrying black — and [`resolve`] puts the two rasters back
//! together at the end, which is where §11.4.7 puts the conversion.
//!
//! Both rasters hold §11.3.4's **additive** form, so nothing here or in a backend has to
//! complement anything around a blend function:
//!
//! > When performing blending operations in subtractive colour spaces ( DeviceCMYK ,
//! > ICCBased 'CMYK', Separation , and DeviceN ), the colour component values shall be
//! > complemented (subtracted from 1.0) before the blend function is applied and the results
//! > of the function shall then be complemented back before being used.
//!
//! **§11.3.5.3's four non-separable modes are carried by the same pair, and the clause's own
//! split falls exactly where the two rasters already are.** Its auxiliary functions "operate on
//! colours that are assumed to have red, green, and blue components" — three, which is what
//! each raster holds — and the CMYK rule is two bullets:
//!
//! > The C , M and Y components shall be converted to their complementary R , G and B
//! > components by subtracting each from 1.0. The formulae in this subclause shall be applied
//! > to the RGB colour values. The results shall be complemented back to C , M and Y in the
//! > same way.
//!
//! > For the K component, the result shall be the K component of Cb for the Hue , Saturation ,
//! > and Color blend modes; it shall be the K component of Cs for the Luminosity blend mode.
//!
//! The first bullet is the chromatic raster's contents, so a backend's `Hue`, `Saturation`,
//! `Color` and `Luminosity` see the R, G and B the clause names, with nothing mapped around
//! them. **The second is not a second rule at all**: the black raster is neutral in all three
//! of its channels by construction, and on a neutral pair the clause's own four functions
//! return the backdrop for `Hue`, `Saturation` and `Color` and the source for `Luminosity` —
//! which is that bullet, term for term. `render-cpu`'s `blend` module states the derivation and
//! `the_clauses_own_functions_give_the_black_components_rule_on_a_neutral_pair` checks it over
//! 200 000 pairs. So a page in four components asks a backend for nothing it does not already
//! do for a page in three.
//!
//! The interpreter names the conversion rather than the space, for the reason
//! [`crate::Color`] gives: a backend never sees a colour space, and sixteen corners are a
//! table rather than one.

use rayon::prelude::*;

/// The conversion out of a four-component blending colour space, as a sampled grid.
///
/// A colour of four components becomes a device colour by multilinear interpolation over a
/// grid of `side` samples per axis — the construction ADRs 0009 and 0042 chose, and the one an
/// ICC lookup table uses over its own grid. The interpreter resolves the samples (which press
/// to assume, or the answers a document's own profile gives at them) and hands them over;
/// nothing below the display list needs to know which space they came from.
///
/// **`side` is 2 for the assumed process inks**, whose sixteen corners are the whole table and for
/// which the interpolation below is exactly the multilinear one. A document that names its own
/// press (§8.6.5.6's `/DefaultCMYK`, §14.11.5's output intent) or states a four-component
/// `ICCBased` blending space (§11.7.2) supplies a finer grid instead, because a real press is not
/// multilinear between its corners. ADR 0272.
#[derive(Debug, Clone, PartialEq)]
pub struct BlendingSpace {
    /// How many samples the grid holds along each of the four axes; at least two.
    side: usize,
    /// `side⁴` device colours. The index runs `c` fastest and `k` slowest, so at `side` 2 it
    /// is the bits `c m y k` from the least significant — index 0 is no ink at all and the
    /// last is every ink at once.
    grid: std::sync::Arc<[[f32; 3]]>,
}

impl BlendingSpace {
    /// A blending space from a grid, or `None` if the grid is not one.
    ///
    /// The two conditions are the ones every reader below depends on and neither is checked
    /// again: at least two samples per axis, and exactly `side⁴` of them.
    #[must_use]
    pub fn new(side: usize, grid: std::sync::Arc<[[f32; 3]]>) -> Option<Self> {
        let wanted = side.checked_pow(4)?;
        (side >= 2 && grid.len() == wanted).then_some(Self { side, grid })
    }

    /// How many samples the grid holds along each axis.
    #[must_use]
    pub fn side(&self) -> usize {
        self.side
    }

    /// The samples themselves, in the index order [`BlendingSpace::new`] documents.
    #[must_use]
    pub fn grid(&self) -> &[[f32; 3]] {
        &self.grid
    }

    /// The device colour of one set of four components, each in `0.0..=1.0`.
    ///
    /// **Inlined on request, and a measurement is why.** It is the per-pixel body of [`resolve`],
    /// and while `resolve` was its only caller the compiler folded it in; a second caller,
    /// `crate::separation::resolve`, made it an out-of-line call and a 3000-mark `DeviceCMYK` page
    /// drawn twice under callgrind went from 1 163 145 880 instructions to 1 218 395 853, +4.7%,
    /// every one of them in the call. A plain `#[inline]` left the call where it was, so the
    /// request is the strong one (ADR 1317 section 9).
    #[expect(
        clippy::inline_always,
        reason = "measured: the out-of-line call costs a four-component page 4.7% of its drawing"
    )]
    #[inline(always)]
    #[must_use]
    pub fn convert(&self, cyan: f32, magenta: f32, yellow: f32, black: f32) -> [f32; 3] {
        let last = self.side.saturating_sub(1);
        // Each axis contributes a cell index and the fraction across that cell; at `side` 2
        // the cell is the whole axis and the fraction is the component itself, which is what
        // makes this the multilinear interpolation of sixteen corners in that case.
        let axis = |value: f32| -> (usize, [f32; 2]) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a grid side and a cell index, both far below f32's exact range"
            )]
            let scaled = value.clamp(0.0, 1.0) * last as f32;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "`scaled` is in 0..=last, so its floor is a valid index"
            )]
            let cell = (scaled as usize).min(last.saturating_sub(1));
            #[expect(
                clippy::cast_precision_loss,
                reason = "a cell index below the grid side"
            )]
            let fraction = scaled - cell as f32;
            (cell, [1.0 - fraction, fraction])
        };
        let (cyan_cell, cyan_weights) = axis(cyan);
        let (magenta_cell, magenta_weights) = axis(magenta);
        let (yellow_cell, yellow_weights) = axis(yellow);
        let (black_cell, black_weights) = axis(black);

        let mut rgb = [0.0f32; 3];
        for corner in 0..16usize {
            let offsets = [
                corner & 1,
                (corner >> 1) & 1,
                (corner >> 2) & 1,
                (corner >> 3) & 1,
            ];
            let weight = cyan_weights[offsets[0]]
                * magenta_weights[offsets[1]]
                * yellow_weights[offsets[2]]
                * black_weights[offsets[3]];
            if weight == 0.0 {
                continue;
            }
            let index = black_cell
                .saturating_add(offsets[3])
                .saturating_mul(self.side)
                .saturating_add(yellow_cell)
                .saturating_add(offsets[2])
                .saturating_mul(self.side)
                .saturating_add(magenta_cell)
                .saturating_add(offsets[1])
                .saturating_mul(self.side)
                .saturating_add(cyan_cell)
                .saturating_add(offsets[0]);
            let Some(sample) = self.grid.get(index) else {
                continue;
            };
            for (channel, value) in rgb.iter_mut().zip(sample) {
                *channel += weight * value;
            }
        }
        rgb
    }
}

/// Converts a pair of premultiplied RGBA8 rasters out of the blending colour space.
///
/// `chromatic` carries the additive complements of cyan, magenta and yellow in its three
/// channels and is overwritten with the device colour; `black` carries the complement of the
/// black component in each of its three, so any one of them may be read. Both are
/// premultiplied by the same alpha, because the two passes composited the same geometry
/// under the same shapes and opacities — §11.4.7's conversion comes *before* the page is
/// composited with the medium, which is why the alpha survives it untouched.
///
/// **The components are recovered by dividing the alpha out, and that costs at most one level
/// of 255.** A premultiplied channel resolves a component to `1 ÷ (255 α)`, the conversion is
/// a convex combination of colours in `0..=1` and so cannot magnify an error, and the
/// converted colour is multiplied by `α` again — so the error in the pixel this writes is
/// bounded by `α × 1 ÷ (255 α)`, one level, whatever the alpha was. That is the same price
/// ADR 0220 paid for a mask's channel, for the same reason.
///
/// A pixel nothing painted is left alone: with no alpha there is no colour to convert, and
/// [`crate::impose_on_medium`] is what puts the medium there.
///
/// **Divided across rayon's pool above `CUBE_PARALLEL_FLOOR`, and a pixel equal to the one
/// converted before it takes that one's answer**, on [`resolve_cube`]'s argument: a pixel's
/// answer is a function of its own bytes and its black plane's, so neither changes a byte. The
/// window draws a page whose group composites in four components through here on every frame
/// that builds its scene (ADR 3701). ADR 3702 measured `personwithdog.pdf`'s turn at 105.56 ms
/// before this division and the page's own rectangle were cut, and 75 to 90 ms after, the two
/// together and under different loads; this division's share alone, and the equal-pixel copy's
/// here, are **unmeasured** (ADR 1531 measured the copy for `resolve_cube`: 72.3 to 55.2 million
/// instructions of a first frame).
pub fn resolve(chromatic: &mut [u8], black: &[u8], space: &BlendingSpace) {
    if chromatic.len() >= CUBE_PARALLEL_FLOOR {
        chromatic
            .par_chunks_mut(CUBE_BLOCK)
            .zip(black.par_chunks(CUBE_BLOCK))
            .for_each(|(block, ink)| resolve_in(block, ink, space));
    } else {
        resolve_in(chromatic, black, space);
    }
}

/// [`resolve`] over one piece of a raster and the same piece of its black plane, on the calling
/// thread.
fn resolve_in(chromatic: &mut [u8], black: &[u8], space: &BlendingSpace) {
    let mut previous: Option<([u8; 5], [u8; 4])> = None;
    for (pixel, ink) in chromatic
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(black.as_chunks::<4>().0)
    {
        let alpha = f32::from(pixel[3]);
        if pixel[3] == 0 {
            continue;
        }
        let before = [pixel[0], pixel[1], pixel[2], pixel[3], ink[0]];
        if let Some((converted, answer)) = previous
            && converted == before
        {
            pixel.copy_from_slice(&answer);
            continue;
        }
        let component = |value: u8| 1.0 - (f32::from(value) / alpha).clamp(0.0, 1.0);
        let rgb = space.convert(
            component(pixel[0]),
            component(pixel[1]),
            component(pixel[2]),
            component(ink[0]),
        );
        for (channel, value) in pixel.iter_mut().zip(rgb) {
            // Back into premultiplied form, which is what the caller's raster holds and what
            // `impose_on_medium` composites in.
            let scaled = value.clamp(0.0, 1.0).mul_add(alpha, 0.5);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a value in 0..=1 scaled by an alpha in 0..=255 is in 0..=255"
            )]
            {
                *channel = scaled as u8;
            }
        }
        previous = Some((before, [pixel[0], pixel[1], pixel[2], pixel[3]]));
    }
}

/// The conversion out of a one-component blending colour space, as a sampled curve
/// (ISO 32000-2 §11.3.4, §8.6.5.2, §8.6.5.5).
///
/// §11.3.4 names three one-component spaces a processor "shall" support as blending colour
/// spaces — `DeviceGray`, `CalGray` and an `ICCBased` 'GRAY' profile — and the compositing
/// formula is per component, so each composites one number per pixel. What tells the last
/// two apart from the first is how that number reaches the device: `DeviceGray`'s is the
/// channel itself (§10.4.2.2), where a `CalGray` component "shall be first decoded by the
/// gamma function" and then scaled by the white point (§8.6.5.2), and a profile's goes through
/// its tone curve. Neither is affine, so a raster that composites the *component* and applies
/// the curve at the end is a different picture from one that composites the device grey — and
/// §11.4.7 puts the conversion at the end: "the entire result shall then, if the colour spaces
/// are not equivalent, be converted to the native colour space of the output device before
/// being composited with the context-dependent backdrop".
///
/// This is that conversion, sampled: `samples[i]` is the device colour of the component
/// `i ÷ (len − 1)`, and [`GreyCurve::convert`] interpolates between neighbours. The
/// interpreter resolves the samples — the space's own gamma and white point, or the answers
/// a profile gives — and hands them over; a backend never sees the space, which is
/// [`BlendingSpace`]'s argument one dimension down.
#[derive(Debug, Clone, PartialEq)]
pub struct GreyCurve {
    /// At least two device colours, from the component at 0 to the component at 1.
    samples: std::sync::Arc<[[f32; 3]]>,
}

impl GreyCurve {
    /// A curve from its samples, or `None` for fewer than two, which is not a curve.
    #[must_use]
    pub fn new(samples: std::sync::Arc<[[f32; 3]]>) -> Option<Self> {
        (samples.len() >= 2).then_some(Self { samples })
    }

    /// The samples themselves, evenly spaced over the component's `0.0..=1.0`.
    #[must_use]
    pub fn samples(&self) -> &[[f32; 3]] {
        &self.samples
    }

    /// The device colour of one component in `0.0..=1.0`.
    #[must_use]
    pub fn convert(&self, component: f32) -> [f32; 3] {
        let last = self.samples.len().saturating_sub(1);
        #[expect(
            clippy::cast_precision_loss,
            reason = "a sample count far below f32's exact range"
        )]
        let scaled = component.clamp(0.0, 1.0) * last as f32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "`scaled` is in 0..=last, so its floor is a valid index"
        )]
        let cell = (scaled as usize).min(last.saturating_sub(1));
        #[expect(
            clippy::cast_precision_loss,
            reason = "a cell index below the sample count"
        )]
        let fraction = scaled - cell as f32;
        let (Some(low), Some(high)) = (
            self.samples.get(cell),
            self.samples.get(cell.saturating_add(1)),
        ) else {
            // Unreachable by construction — `new` requires two samples — and the last sample
            // is the honest answer if it ever were.
            return self.samples.last().copied().unwrap_or([0.0; 3]);
        };
        let mut rgb = [0.0f32; 3];
        for ((channel, from), to) in rgb.iter_mut().zip(low).zip(high) {
            *channel = from.mul_add(1.0 - fraction, to * fraction);
        }
        rgb
    }
}

/// Converts a premultiplied RGBA8 raster out of a one-component blending colour space.
///
/// Every channel of `pixels` holds the composited component — the interpreter painted each
/// colour as its component in all three, so §11.3.4's per-component arithmetic ran on one
/// number three times over — and is overwritten with the device colour the curve gives it.
/// The first channel is the one read; the three are equal by construction and a backend's
/// rounding cannot separate them by more than it separates any grey.
///
/// The alpha is divided out and multiplied back exactly as [`resolve`] does for four
/// components, and the error bound is the same one level of 255: a premultiplied channel
/// resolves a component to `1 ÷ (255 α)`, the curve is a convex combination of colours in
/// `0..=1`, and the result is scaled by `α` again. A pixel nothing painted is left alone.
pub fn resolve_grey(pixels: &mut [u8], curve: &GreyCurve) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]);
        if pixel[3] == 0 {
            continue;
        }
        let component = (f32::from(pixel[0]) / alpha).clamp(0.0, 1.0);
        let rgb = curve.convert(component);
        for (channel, value) in pixel.iter_mut().zip(rgb) {
            let scaled = value.clamp(0.0, 1.0).mul_add(alpha, 0.5);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a value in 0..=1 scaled by an alpha in 0..=255 is in 0..=255"
            )]
            {
                *channel = scaled as u8;
            }
        }
    }
}

/// The conversion out of a three-component CIE-based blending colour space, as curves on
/// either side of a sampled grid (ISO 32000-2 §11.3.4, §8.6.5.3, §8.6.5.5).
///
/// §11.3.4 lists `CalRGB` and a bi-directional `ICCBased` 'RGB ' profile among the spaces
/// that "shall be supported as blending colour spaces", and its compositing formula is per
/// component, so a page or group in either composites the space's own three components —
/// `CalRGB`'s `A`, `B` and `C`, or the profile's device values — and converts the result
/// out where §11.4.7 puts the conversion, "before being composited with the context-dependent
/// backdrop". This is that conversion, sampled the way the space itself is built:
///
/// - **`input`** is one curve per component, applied first. §8.6.5.3 has the components
///   "first be decoded individually by the gamma functions", and a matrix profile's tone
///   curves are the same stage.
/// - **`grid`** is `side³` device colours *in linear light*, interpolated trilinearly over
///   the curved components. The stage between the curves in §8.6.5.3 and in a matrix profile
///   is linear — a 3×3 matrix to XYZ, an adaptation, and a matrix to the device's primaries —
///   and a linear map is reproduced exactly by trilinear interpolation of its corners, so
///   `side` is two for those two spaces and the construction is exact. A profile whose
///   conversion is a lookup table has no linear stage to separate, and takes a finer grid
///   with identity curves.
/// - **`output`** is the device's own transfer function, applied last to each linear channel.
///
/// Curves on both sides rather than one grid sampled over the whole conversion, and the
/// reason is the device's transfer function: it is steep at black, so a grid of any
/// practical side sampled in the encoded domain is fifteen levels of 255 out just above
/// black on a linear space — which is the space §11.7.2's NOTE 3 recommends a producer
/// choose. [`BlendingSpace`] samples the whole conversion at once, and ADR 0272 measured
/// what that costs; this is the shape that note said would close it, one component down.
///
/// The interpreter resolves every sample and hands them over; a backend never sees the
/// space, which is [`BlendingSpace`]'s argument again.
#[derive(Debug, Clone, PartialEq)]
pub struct ColourCube {
    /// At least two samples per axis: `input[i][axis]` is the curved value of the component
    /// `i ÷ (len − 1)` on that axis.
    input: std::sync::Arc<[[f32; 3]]>,
    /// How many samples the grid holds along each of the three axes; at least two.
    side: usize,
    /// `side³` linear-light device colours. The first component runs fastest and the third
    /// slowest, so index 0 is every component at 0 and the last is every component at 1.
    grid: std::sync::Arc<[[f32; 3]]>,
    /// At least two samples of the device's transfer function: `output[i]` is the encoded
    /// value of the linear light `i ÷ (len − 1)`, applied to every channel alike.
    output: std::sync::Arc<[f32]>,
}

impl ColourCube {
    /// A cube from its stages, or `None` if they are not one.
    ///
    /// The conditions every reader below depends on and none checks again: two samples at
    /// least on each curve and along each axis, and exactly `side³` grid samples.
    #[must_use]
    pub fn new(
        input: std::sync::Arc<[[f32; 3]]>,
        side: usize,
        grid: std::sync::Arc<[[f32; 3]]>,
        output: std::sync::Arc<[f32]>,
    ) -> Option<Self> {
        let wanted = side.checked_pow(3)?;
        (input.len() >= 2 && output.len() >= 2 && side >= 2 && grid.len() == wanted).then_some(
            Self {
                input,
                side,
                grid,
                output,
            },
        )
    }

    /// The input curves, one sample per row and one axis per column.
    #[must_use]
    pub fn input(&self) -> &[[f32; 3]] {
        &self.input
    }

    /// How many samples the grid holds along each axis.
    #[must_use]
    pub fn side(&self) -> usize {
        self.side
    }

    /// The grid's samples, in the index order [`ColourCube::new`] documents.
    #[must_use]
    pub fn grid(&self) -> &[[f32; 3]] {
        &self.grid
    }

    /// The output curve's samples, evenly spaced over linear light's `0.0..=1.0`.
    #[must_use]
    pub fn output(&self) -> &[f32] {
        &self.output
    }

    /// The device colour of three components, each in `0.0..=1.0`.
    #[must_use]
    pub fn convert(&self, components: [f32; 3]) -> [f32; 3] {
        let mut curved = [0.0f32; 3];
        for (axis, (value, component)) in curved.iter_mut().zip(components).enumerate() {
            *value = sample_curve(&self.input, component, |sample| {
                sample.get(axis).copied().unwrap_or(0.0)
            });
        }
        let last = self.side.saturating_sub(1);
        let axis = |value: f32| -> (usize, [f32; 2]) {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a grid side and a cell index, both far below f32's exact range"
            )]
            let scaled = value.clamp(0.0, 1.0) * last as f32;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "`scaled` is in 0..=last, so its floor is a valid index"
            )]
            let cell = (scaled as usize).min(last.saturating_sub(1));
            #[expect(
                clippy::cast_precision_loss,
                reason = "a cell index below the grid side"
            )]
            let fraction = scaled - cell as f32;
            (cell, [1.0 - fraction, fraction])
        };
        let cells = [axis(curved[0]), axis(curved[1]), axis(curved[2])];
        let mut linear = [0.0f32; 3];
        for corner in 0..8usize {
            let offsets = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
            let weight = cells[0].1[offsets[0]] * cells[1].1[offsets[1]] * cells[2].1[offsets[2]];
            if weight == 0.0 {
                continue;
            }
            let index = cells[2]
                .0
                .saturating_add(offsets[2])
                .saturating_mul(self.side)
                .saturating_add(cells[1].0)
                .saturating_add(offsets[1])
                .saturating_mul(self.side)
                .saturating_add(cells[0].0)
                .saturating_add(offsets[0]);
            let Some(sample) = self.grid.get(index) else {
                continue;
            };
            for (channel, value) in linear.iter_mut().zip(sample) {
                *channel += weight * value;
            }
        }
        // The grid holds the linear map unclamped, so that interpolation runs on the map
        // itself; a colour the device cannot show is clamped here, after it, which is where
        // the space's own conversion clamps.
        let mut encoded = [0.0f32; 3];
        for (channel, value) in encoded.iter_mut().zip(linear) {
            *channel = sample_curve(&self.output, value, |sample| *sample);
        }
        encoded
    }
}

/// Linear interpolation over evenly spaced samples of a curve on `0.0..=1.0`.
///
/// `read` picks the number out of a sample, so one function serves a curve of triples and a
/// curve of scalars. The input is clamped to the unit interval, which for the output curve is
/// the clamp the space's conversion applies to a colour outside the device's gamut.
fn sample_curve<T>(samples: &[T], at: f32, read: impl Fn(&T) -> f32) -> f32 {
    let last = samples.len().saturating_sub(1);
    #[expect(
        clippy::cast_precision_loss,
        reason = "a sample count far below f32's exact range"
    )]
    let scaled = at.clamp(0.0, 1.0) * last as f32;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "`scaled` is in 0..=last, so its floor is a valid index"
    )]
    let cell = (scaled as usize).min(last.saturating_sub(1));
    #[expect(
        clippy::cast_precision_loss,
        reason = "a cell index below the sample count"
    )]
    let fraction = scaled - cell as f32;
    match (samples.get(cell), samples.get(cell.saturating_add(1))) {
        (Some(low), Some(high)) => read(low).mul_add(1.0 - fraction, read(high) * fraction),
        // Unreachable by construction — every curve here has two samples — and the last
        // sample is the honest answer if it ever were.
        _ => samples.last().map_or(0.0, read),
    }
}

/// Converts a premultiplied RGBA8 raster out of a three-component blending colour space.
///
/// Each channel of `pixels` holds one composited component of the space — the interpreter
/// painted every colour as its components — and the three are overwritten with the device
/// colour the cube gives them. The alpha is divided out and multiplied back exactly as
/// [`resolve`] does for four components, and the error bound is the same one level of 255.
/// A pixel nothing painted is left alone.
///
/// **Divided across rayon's pool above `CUBE_PARALLEL_FLOOR`, and a pixel equal to the one
/// converted before it takes that one's answer** — two changes with one argument: a pixel's
/// answer is a function of its own four bytes and nothing else, so which thread converts it,
/// and whether its neighbour's answer is copied rather than computed again, cannot change a
/// byte (the property ADR 0147 divided `pdf-model`'s colour conversion on). An `ICCBased` page
/// group brings every frame of its page here: on `Well-Tagged-PDF-WTPDF-1.0.pdf`'s first page
/// the conversion was 72.3 million of the frame's 226.7 million instructions and about 5 ms of
/// a 12 ms first frame, the copy took it to 55.2 million, and the division takes what is left
/// off the thread that is drawing (ADR 1531). The cost is a block size, a floor and a loop
/// that says less plainly than one conversion per pixel what it does.
pub fn resolve_cube(pixels: &mut [u8], cube: &ColourCube) {
    if pixels.len() >= CUBE_PARALLEL_FLOOR {
        pixels
            .par_chunks_mut(CUBE_BLOCK)
            .for_each(|block| resolve_cube_in(block, cube));
    } else {
        resolve_cube_in(pixels, cube);
    }
}

/// The bytes of raster below which [`resolve_cube`] stays on the calling thread: four blocks of
/// [`CUBE_BLOCK`], so that a divided conversion has at least four pieces to hand out and a
/// small raster — a group's, a thumbnail's — does not pay for the pool.
const CUBE_PARALLEL_FLOOR: usize = 4 * CUBE_BLOCK;

/// The bytes of raster one piece of a divided [`resolve_cube`] converts: sixteen thousand
/// pixels, a whole number of them, so that no pixel is split between two pieces.
const CUBE_BLOCK: usize = 4 * 16_384;

/// [`resolve_cube`] over one piece of a raster, on the calling thread.
fn resolve_cube_in(pixels: &mut [u8], cube: &ColourCube) {
    let mut previous: Option<([u8; 4], [u8; 4])> = None;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]);
        if pixel[3] == 0 {
            continue;
        }
        let before = [pixel[0], pixel[1], pixel[2], pixel[3]];
        if let Some((converted, answer)) = previous
            && converted == before
        {
            pixel.copy_from_slice(&answer);
            continue;
        }
        let component = |value: u8| (f32::from(value) / alpha).clamp(0.0, 1.0);
        let rgb = cube.convert([
            component(pixel[0]),
            component(pixel[1]),
            component(pixel[2]),
        ]);
        for (channel, value) in pixel.iter_mut().zip(rgb) {
            let scaled = value.clamp(0.0, 1.0).mul_add(alpha, 0.5);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a value in 0..=1 scaled by an alpha in 0..=255 is in 0..=255"
            )]
            {
                *channel = scaled as u8;
            }
        }
        previous = Some((before, [pixel[0], pixel[1], pixel[2], pixel[3]]));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    /// ISO 32000-2 §10.4.2.5's conversion of one `DeviceCMYK` colour to `DeviceRGB`, which these
    /// tests' expected colours are derived from:
    ///
    /// > The black component shall be added to each of the other components, which shall then
    /// > be converted to their complementary colours by subtracting them each from 1.0.
    ///
    /// §10.4.2.1 ranks it below §10.3's ICC route, which is the interpreter's to choose and hand
    /// over as samples; what these tests ask of this module — composite in the group's space,
    /// then convert (§11.4.7) — holds for any samples, so the tests take the clause's own
    /// conversion, which needs no profile, rather than a table nobody can derive.
    fn device_cmyk_to_rgb(cyan: f32, magenta: f32, yellow: f32, black: f32) -> [f32; 3] {
        [cyan, magenta, yellow].map(|ink| 1.0 - (ink + black).min(1.0))
    }

    /// `device_cmyk_to_rgb` sampled on a grid of `side` per axis, in [`BlendingSpace::new`]'s
    /// order: cyan fastest, black slowest.
    fn sampled(side: usize) -> BlendingSpace {
        let mut grid = Vec::with_capacity(side.pow(4));
        #[expect(clippy::cast_precision_loss, reason = "a grid index below `side`")]
        let at = |index: usize| index as f32 / side.saturating_sub(1) as f32;
        for black in 0..side {
            for yellow in 0..side {
                for magenta in 0..side {
                    for cyan in 0..side {
                        grid.push(device_cmyk_to_rgb(
                            at(cyan),
                            at(magenta),
                            at(yellow),
                            at(black),
                        ));
                    }
                }
            }
        }
        BlendingSpace::new(side, grid.into()).expect("side⁴ samples is a grid of that side")
    }

    /// The blending space these tests composite through: §10.4.2.5's conversion sampled at 0,
    /// ½ and 1 on each axis. The conversion is linear in every cell of that grid where no
    /// `ink + black` crosses 1.0, and in particular in the whole cell `[0, ½]⁴`, so the grid's
    /// multilinear interpolation is the clause itself there, and at every grid point.
    fn process_inks() -> BlendingSpace {
        sampled(3)
    }

    /// `level` of 255 as the ink fraction a complement raster's byte stands for.
    fn ink(level: u8) -> f32 {
        1.0 - f32::from(level) / 255.0
    }

    /// A grid of side three, sampled from the sixteen corners, interpolates back to them.
    ///
    /// The check that generalising the sixteen corners to a grid did not change what the grid
    /// *means*: sampling the multilinear cube of §10.4.2.5's corners at the middle and the two
    /// ends of each axis and
    /// then interpolating that finer grid reproduces the cube, because a multilinear function
    /// is reproduced exactly by multilinear interpolation of its own samples. A press whose
    /// profile is not multilinear is why the finer grid exists at all (ADR 0272).
    #[test]
    fn a_finer_grid_sampled_from_the_cube_is_the_cube() {
        let cube = sampled(2);
        let side = 3usize;
        let mut grid = Vec::with_capacity(side.pow(4));
        for black in 0..side {
            for yellow in 0..side {
                for magenta in 0..side {
                    for cyan in 0..side {
                        #[expect(clippy::cast_precision_loss, reason = "a grid index below three")]
                        let at = |index: usize| index as f32 / 2.0;
                        grid.push(cube.convert(at(cyan), at(magenta), at(yellow), at(black)));
                    }
                }
            }
        }
        let finer = BlendingSpace::new(side, grid.into()).expect("81 samples is a side of three");
        for step in 0..=10 {
            #[expect(clippy::cast_precision_loss, reason = "a step below eleven")]
            let value = step as f32 / 10.0;
            let coarse = cube.convert(value, 1.0 - value, value * 0.5, 0.25);
            let fine = finer.convert(value, 1.0 - value, value * 0.5, 0.25);
            for (left, right) in coarse.iter().zip(fine) {
                assert!(
                    (left - right).abs() < 1e-5,
                    "a multilinear cube resampled onto a finer grid is the same function: \
                     {coarse:?} against {fine:?}"
                );
            }
        }
    }

    /// Half of registration black over paper, which is ADR 0251's own fixture.
    ///
    /// §11.4.7 composites in the page's space and converts the result, so half the ink of
    /// registration black is `[0.498, 0.498, 0.498, 0.498]` in `DeviceCMYK` (the byte 128 of a
    /// complement raster), and §10.4.2.5 makes its red `1.0 - min(1.0, 0.498 + 0.498)`, 1 of
    /// 255. Compositing on the device instead averages registration black with paper, which is
    /// 128. The gap is what this module exists to remove; it depends on the conversion, and
    /// ADR 8838 says why the 76.0 ADR 0251 printed was a table's and not the clause's.
    #[test]
    fn half_of_registration_black_over_paper_is_converted_after_compositing() {
        let space = process_inks();
        // Premultiplied: the ink is at full coverage over paper already composited in, so
        // every component is half way between paper's and registration black's.
        let mut chromatic = vec![128, 128, 128, 255];
        let black = vec![128, 128, 128, 255];
        resolve(&mut chromatic, &black, &space);
        let expected = device_cmyk_to_rgb(ink(128), ink(128), ink(128), ink(128));
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a converted component in 0..=1 scaled by 255"
        )]
        let level = (expected[0] * 255.0 + 0.5) as u8;
        assert_eq!(level, 1, "§10.4.2.5 at 0.498 of every ink");
        assert_eq!(
            chromatic[3], 255,
            "the alpha is not the conversion's to move"
        );
        assert_eq!(
            chromatic[0], level,
            "the red at half of registration black is §10.4.2.5's of the composite, not 128"
        );
    }

    /// An unpainted pixel keeps no colour, because there is none to convert.
    #[test]
    fn a_pixel_with_no_alpha_is_left_for_the_medium() {
        let space = process_inks();
        let mut chromatic = vec![0, 0, 0, 0];
        resolve(&mut chromatic, &[0, 0, 0, 0], &space);
        assert_eq!(chromatic, vec![0, 0, 0, 0]);
    }

    /// Paper converts to white and registration black to black, which is §10.4.2.5 at the two
    /// ends of the grid, and cyan alone to `(0, 1, 1)`, the check that the index order is
    /// `c m y k` rather than the reverse.
    #[test]
    fn the_two_ends_of_the_cube_survive_the_round_trip() {
        let space = process_inks();
        // No ink at all: both rasters hold the complement, which is 1.0.
        let mut paper = vec![255, 255, 255, 255];
        resolve(&mut paper, &[255, 255, 255, 255], &space);
        assert_eq!(paper, vec![255, 255, 255, 255]);

        // Every ink at once: both complements are zero.
        let mut registration = vec![0, 0, 0, 255];
        resolve(&mut registration, &[0, 0, 0, 255], &space);
        assert_eq!(registration, vec![0, 0, 0, 255]);

        // Cyan alone, which §10.4.2.5 makes `1.0 - min(1.0, 1.0 + 0.0)` in red and
        // `1.0 - min(1.0, 0.0 + 0.0)` in green and blue; with the indices reversed it would be
        // black alone, which is `(0, 0, 0)`.
        let mut cyan = vec![0, 255, 255, 255];
        resolve(&mut cyan, &[255, 255, 255, 255], &space);
        assert_eq!(cyan, vec![0, 255, 255, 255]);
    }

    /// A cube whose curves square their input, whose grid is the identity map, and whose
    /// output curve is the square root: the identity on every component, which is what a
    /// cube built from a space's own stages has to be when the stages cancel.
    fn identity_cube() -> ColourCube {
        let input: Vec<[f32; 3]> = (0..=16u8)
            .map(|index| {
                let component = f32::from(index) / 16.0;
                [component * component; 3]
            })
            .collect();
        let grid: Vec<[f32; 3]> = (0..8usize)
            .map(|corner| {
                #[expect(clippy::cast_precision_loss, reason = "a bit")]
                let at = |bit: usize| ((corner >> bit) & 1) as f32;
                [at(0), at(1), at(2)]
            })
            .collect();
        let output: Vec<f32> = (0..=64u8)
            .map(|index| (f32::from(index) / 64.0).sqrt())
            .collect();
        ColourCube::new(Arc::from(input), 2, Arc::from(grid), Arc::from(output))
            .expect("two corners a side is a cube")
    }

    /// A linear map between the curves is reproduced exactly by two corners a side, which is
    /// the property the whole construction rests on: `CalRGB` and a matrix profile are curves,
    /// a matrix and curves, and the matrix costs no sample beyond the corners.
    #[test]
    fn a_linear_map_is_exact_from_its_corners() {
        // A matrix that mixes the axes, sampled at its eight corners.
        let map = |c: [f32; 3]| {
            [
                0.6f32.mul_add(c[0], 0.3f32.mul_add(c[1], 0.1 * c[2])),
                0.2f32.mul_add(c[0], 0.7f32.mul_add(c[1], 0.1 * c[2])),
                0.1f32.mul_add(c[0], 0.1f32.mul_add(c[1], 0.8 * c[2])),
            ]
        };
        let grid: Vec<[f32; 3]> = (0..8usize)
            .map(|corner| {
                #[expect(clippy::cast_precision_loss, reason = "a bit")]
                let at = |bit: usize| ((corner >> bit) & 1) as f32;
                map([at(0), at(1), at(2)])
            })
            .collect();
        let straight: Vec<[f32; 3]> = vec![[0.0; 3], [1.0; 3]];
        let cube = ColourCube::new(
            Arc::from(straight),
            2,
            Arc::from(grid),
            Arc::from(vec![0.0f32, 1.0]),
        )
        .expect("a cube");
        for step in 0..=10u8 {
            let value = f32::from(step) / 10.0;
            let components = [value, 1.0 - value, value * 0.5];
            let want = map(components);
            let got = cube.convert(components);
            for (left, right) in got.iter().zip(want) {
                assert!(
                    (left - right).abs() < 1e-5,
                    "a linear map through two corners a side: {got:?} against {want:?}"
                );
            }
        }
    }

    /// The curves are applied in their order — input, grid, output — and each on its own axis.
    #[test]
    fn the_stages_run_in_order_and_cancel_when_they_are_inverses() {
        let cube = identity_cube();
        for step in 0..=8u8 {
            let value = f32::from(step) / 8.0;
            let got = cube.convert([value, 0.25, 1.0 - value]);
            let want = [value, 0.25, 1.0 - value];
            for (left, right) in got.iter().zip(want) {
                assert!(
                    (left - right).abs() < 0.02,
                    "square, identity, root is the identity to the curves' sampling: \
                     {got:?} against {want:?}"
                );
            }
        }
        assert!(
            ColourCube::new(
                Arc::from(vec![[0.0; 3]]),
                2,
                Arc::from(vec![[0.0; 3]; 8]),
                Arc::from(vec![0.0, 1.0])
            )
            .is_none(),
            "one input sample is not a curve"
        );
        assert!(
            ColourCube::new(
                Arc::from(vec![[0.0; 3], [1.0; 3]]),
                2,
                Arc::from(vec![[0.0; 3]; 7]),
                Arc::from(vec![0.0, 1.0])
            )
            .is_none(),
            "seven samples is not a grid of side two"
        );
    }

    /// `resolve_cube` reads the components through the alpha, converts, and writes the
    /// device colour back premultiplied; an unpainted pixel is left alone.
    #[test]
    fn a_three_component_raster_resolves_through_the_cube_under_its_own_alpha() {
        // Identity curves and a grid that swaps the first two axes, so the arithmetic is
        // visibly not the identity.
        let grid: Vec<[f32; 3]> = (0..8usize)
            .map(|corner| {
                #[expect(clippy::cast_precision_loss, reason = "a bit")]
                let at = |bit: usize| ((corner >> bit) & 1) as f32;
                [at(1), at(0), at(2)]
            })
            .collect();
        let cube = ColourCube::new(
            Arc::from(vec![[0.0; 3], [1.0; 3]]),
            2,
            Arc::from(grid),
            Arc::from(vec![0.0f32, 1.0]),
        )
        .expect("a cube");
        let mut pixels = [255, 0, 128, 255, 128, 0, 64, 128, 7, 7, 7, 0];
        resolve_cube(&mut pixels, &cube);
        assert_eq!(&pixels[..4], &[0, 255, 128, 255]);
        assert_eq!(&pixels[4..8], &[0, 128, 64, 128]);
        assert_eq!(
            &pixels[8..],
            &[7, 7, 7, 0],
            "an unpainted pixel is left alone"
        );
    }

    /// A raster of runs resolves to the bytes each of its pixels resolves to alone: the answer
    /// a repeated pixel copies from the one before it is the answer converting it would give,
    /// including after an unpainted pixel interrupts the run (ADR 1532).
    #[test]
    fn a_run_of_one_colour_resolves_to_what_each_pixel_resolves_to_alone() {
        let cube = identity_cube();
        let colours: [[u8; 4]; 4] = [
            [200, 10, 90, 255],
            [3, 250, 77, 128],
            [7, 7, 7, 0],
            [1, 2, 3, 4],
        ];
        let order = [0, 0, 0, 1, 1, 2, 1, 0, 3, 3, 2, 2, 0];
        let mut raster: Vec<u8> = order.iter().flat_map(|&at| colours[at]).collect();
        resolve_cube(&mut raster, &cube);
        for (pixel, &at) in raster.as_chunks::<4>().0.iter().zip(&order) {
            let mut alone = colours[at];
            resolve_cube(&mut alone, &cube);
            assert_eq!(
                *pixel, alone,
                "colour {at} in a run against the same colour alone"
            );
        }
    }

    /// Above the floor the raster is divided across rayon's pool, and the bytes are the bytes
    /// each pixel converts to alone — whichever piece a pixel falls in and whatever the piece
    /// before it ended on (ADR 1531).
    #[cfg_attr(
        miri,
        ignore = "crossbeam-epoch's retag under rayon, not this tree's — see `paint.rs`'s test of \
                  the divided reduction"
    )]
    #[test]
    fn a_divided_raster_resolves_to_what_each_pixel_resolves_to_alone() {
        let cube = identity_cube();
        let pixels = CUBE_PARALLEL_FLOOR / 4 + 4097;
        let colour = |index: usize| -> [u8; 4] {
            let run = index / 3;
            #[expect(clippy::cast_possible_truncation, reason = "reduced modulo 256 first")]
            let byte = |shift: usize| ((run.wrapping_mul(2_654_435_761) >> shift) % 256) as u8;
            [byte(0), byte(8), byte(16), byte(24) | 1]
        };
        let mut raster: Vec<u8> = (0..pixels).flat_map(colour).collect();
        resolve_cube(&mut raster, &cube);
        for (index, pixel) in raster.as_chunks::<4>().0.iter().enumerate() {
            let mut alone = colour(index);
            resolve_cube(&mut alone, &cube);
            assert_eq!(
                *pixel, alone,
                "pixel {index} of a divided raster against itself alone"
            );
        }
    }

    /// A curve of two samples is the straight line between them, and a component lands on
    /// the sample whose index it is.
    #[test]
    fn a_curve_interpolates_between_its_samples() {
        let curve = GreyCurve::new(Arc::from(vec![
            [0.0, 0.0, 0.0],
            [0.5, 0.5, 0.5],
            [1.0, 1.0, 1.0],
        ]))
        .expect("three samples is a curve");
        let close = |component: f32, want: f32, what: &str| {
            let got = curve.convert(component);
            assert!(
                got.iter().all(|channel| (channel - want).abs() < 1e-6),
                "{what}: {got:?} against {want}"
            );
        };
        close(0.0, 0.0, "the first sample");
        close(0.5, 0.5, "the middle sample");
        close(1.0, 1.0, "the last sample");
        close(0.25, 0.25, "half way to the middle sample");
        close(-1.0, 0.0, "clamped below");
        close(2.0, 1.0, "clamped above");
        assert!(
            GreyCurve::new(Arc::from(vec![[0.0; 3]])).is_none(),
            "one sample is not a curve"
        );
    }

    /// `resolve_grey` reads the component through the alpha and writes the curve's colour
    /// back premultiplied, and leaves a pixel nothing painted alone.
    #[test]
    fn a_grey_raster_resolves_through_the_curve_under_its_own_alpha() {
        // A curve that squares its component, so the arithmetic is visibly not the identity.
        let samples: Vec<[f32; 3]> = (0..=16u8)
            .map(|index| {
                let component = f32::from(index) / 16.0;
                [component * component; 3]
            })
            .collect();
        let curve = GreyCurve::new(Arc::from(samples)).expect("seventeen samples is a curve");
        // Component ½ at full alpha, component ½ at half alpha, and an unpainted pixel.
        let mut pixels = [128, 128, 128, 255, 64, 64, 64, 128, 7, 7, 7, 0];
        resolve_grey(&mut pixels, &curve);
        // ½² is ¼: 64 of 255 at full alpha, and 32 under an alpha of 128.
        assert_eq!(&pixels[..4], &[64, 64, 64, 255]);
        assert_eq!(&pixels[4..8], &[32, 32, 32, 128]);
        assert_eq!(
            &pixels[8..],
            &[7, 7, 7, 0],
            "an unpainted pixel is left alone"
        );
    }
}
