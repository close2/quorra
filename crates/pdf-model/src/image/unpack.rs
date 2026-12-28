//! Samples read out of their packed rows at ISO 32000-2 §8.9.5.1 Table 87's bit depths and
//! painted into RGBA, through a one-component palette or an eight-bit device table where one
//! fits.
//!
//! §8.9.6.4's colour-key ranges are compared here, on the raw integers before `/Decode`, which
//! is what the clause means by "before decoding".

use std::sync::Arc;

use rayon::iter::IndexedParallelIterator as _;
use rayon::iter::ParallelIterator as _;
use rayon::slice::ParallelSliceMut as _;

use crate::black_generation::BlackGeneration;
use crate::colour::Conversion;

use pdf_render::SampleLayout;

use super::ImageError;
use super::convert::{SampleMemo, channel};
use super::dispatch::Premultiplied;
use super::layout;
use super::space::{ColourSpace, Decode};

/// What a route needs beyond the bytes to turn samples into a raster.
///
/// The four things every route from bytes to colour asks for and none of them decides: whether
/// §8.9.6.2's stencil rule applies and what colour it paints through, §8.9.6.4's ranges, what the
/// samples are being composited into, and §11.6.5.2's pre-blending where they carry one. Grouped
/// because the routes differ in where the bytes came from and in nothing else, which is
/// [`Samples`]'s reason one level down.
#[derive(Clone, Copy)]
pub(super) struct Painting<'a> {
    /// §8.9.5.1's `/ImageMask`: the samples are one bit of shape rather than colour.
    pub(super) is_mask: bool,
    /// The current fill colour, which a stencil paints through the bits that mark the page.
    pub(super) fill: pdf_render::Color,
    /// §8.9.6.4's colour-key ranges, one per component, in raw sample values.
    pub(super) colour_key: Option<&'a [(u32, u32)]>,
    /// How the samples are converted (`crate::colour::Conversion`).
    pub(super) into: &'a Conversion,
    /// §11.6.5.2's pre-blending, where the samples carry one. See [`Prematte`].
    pub(super) matte: Option<&'a Prematte<'a>>,
    /// Whether samples behind no codec that stop short are still built on the dictionary's whole
    /// grid, unpainted past the data, because a mask raster is paired with this one by position
    /// (`dispatch::pairs_with_a_mask`, ADR 5877).
    pub(super) whole_grid: bool,
    /// Whether the route may hold its raster one byte a sample: nothing after it writes the
    /// raster's alpha ([`super::layout::alpha_left_alone`], ADR 6605).
    pub(super) one_byte: bool,
    /// The window of a `DCTDecode` frame the page's boundary shows, which the decode keeps in
    /// place of the whole frame (ADR 6941); `None` on every other route, and wherever the image
    /// is wanted whole. `dispatch::frame_window` says when one is asked.
    pub(super) window: Option<pdf_sandbox::Window>,
    /// Whether a coarser picture is wanted where the picture itself is slow to come by.
    pub(super) detail: super::Detail,
}

/// §11.6.5.2's pre-blending, and what a reader needs to undo it.
///
/// > If the image data are pre-blended, the matte colour shall be specified by a Matte entry
/// > in the soft-mask image dictionary
///
/// The clause states the blending as `c′ = m + α × (c - m)`, "performed independently for
/// each component", and requires the inversion to run where the blending did:
///
/// > The pre-blending computation shall be done in the colour space specified by the parent
/// > image's ColorSpace entry. This is independent of the group colour space into which the
/// > image may be painted. If a colour conversion is required, inversion of the pre-blending
/// > shall precede the colour conversion.
///
/// So this travels *into* the routes that turn samples into colour and is applied to the
/// components, before the space is consulted. Doing it afterwards — on the raster this crate
/// holds — is exact only where the conversion is the identity on components, which is the two
/// device spaces and nothing else; in any other space the bytes are a function of the
/// pre-blended components rather than the components. ADR 1268.
///
/// Table 143 makes the mask's `/Width` and `/Height` "the same as the … value of the parent
/// image" wherever a `/Matte` is present, so [`Prematte::alpha`] is one byte per sample of the
/// parent's own grid and the two are paired by position.
pub(super) struct Prematte<'a> {
    /// Table 144's colour, in the parent image's own component values.
    pub(super) matte: &'a [f32],
    /// The mask's samples, one byte each, on the parent image's grid: the clause's `α`.
    pub(super) alpha: &'a [u8],
    /// Whether [`Self::alpha`] is the very plane [`apply_soft_mask`] would multiply into the
    /// raster, on the raster's own grid — so that an inversion writing every pixel may write `α`
    /// as its alpha and leave the multiplication nothing to do (ADR 1519).
    ///
    /// The byte is the same: the inversion leaves every alpha at 255, and the multiplication
    /// writes `(255 × α + 127) ÷ 255`, which is `α` for every `α` from 0 to 255 because 127 is
    /// less than 255. No rounding is taken or saved, so this is a pass over the raster removed and
    /// not an answer changed.
    ///
    /// [`apply_soft_mask`]: super::soft_mask::apply_soft_mask
    pub(super) opacity: bool,
}

impl<'a> Prematte<'a> {
    /// The pre-blending `matte_before_samples` found, borrowed.
    pub(super) fn of((matte, alpha, opacity): &'a Premultiplied) -> Self {
        Self {
            matte,
            alpha,
            opacity: *opacity,
        }
    }

    /// The same matte over `alpha`, a plane carried onto another grid, which is therefore not the
    /// plane the eager route multiplies in.
    pub(super) fn carried<'b>(&self, alpha: &'b [u8]) -> Prematte<'b>
    where
        'a: 'b,
    {
        Prematte {
            matte: self.matte,
            alpha,
            opacity: false,
        }
    }

    /// The original components of the pixel at `at`, from the pre-blended ones.
    ///
    /// `c = m + (c′ - m) ÷ α`, per component, clamped by §11.6.5.2's own closing requirement —
    /// "\[t]he resulting c value shall lie within the range of colour component values for the
    /// image colour space". Where α is 0 the clause's NOTE says the inversion divides by zero
    /// and "an arbitrary value for c can be chosen", because a fully transparent sample cannot
    /// affect the output; the matte colour is the value that costs nothing to justify.
    pub(super) fn restore(
        &self,
        values: &mut [f32],
        at: usize,
        permitted: &dyn Fn(usize) -> (f32, f32),
    ) {
        // not a repair: `matte_colour` refuses a `/Matte` whose mask grid is not the parent's
        // (Table 143), and the plane is carried onto the parent's grid, so a sample past it is
        // one the mask's decode did not reach and reports as its shortfall; α 0 is the clause
        // NOTE's arbitrary value.
        let alpha = self.alpha.get(at).copied().unwrap_or(0);
        for (component, value) in values.iter_mut().enumerate() {
            *value = self.restore_component(*value, alpha, component, permitted(component));
        }
    }

    /// [`Self::restore`] for one component of a sample whose mask value is `alpha`, which is
    /// the whole of the inversion: a function of the pre-blended value, `α`, and the
    /// component's matte and permitted range, and of nothing about where the pixel is.
    fn restore_component(
        &self,
        value: f32,
        alpha: u8,
        component: usize,
        (low, high): (f32, f32),
    ) -> f32 {
        // not a repair: `matte_colour` refuses a `/Matte` whose count is not the parent's
        // components (Table 144), so `component` is within it.
        let matte = self.matte.get(component).copied().unwrap_or(0.0);
        if alpha == 0 {
            matte
        } else {
            let opacity = f32::from(alpha) / 255.0;
            (value - matte).mul_add(1.0 / opacity, matte)
        }
        // not a repair: an index, a count or a table of this reader's own, not a value the file
        // states.
        .clamp(low.min(high), low.max(high))
    }
}

/// How a row of raw bytes becomes colour: the layout, and what a value means.
///
/// Grouped rather than passed one at a time because all five are settled by the image
/// dictionary before a byte is read, and because the four routes that reach [`unpack`]
/// differ only in where the bytes came from.
pub(super) struct Samples<'a> {
    /// Bits per component.
    pub(super) bits: u32,
    /// What a component means.
    pub(super) space: &'a ColourSpace,
    /// What a sample means, per component (§8.9.5.2).
    pub(super) decode: &'a Decode,
    /// §8.9.6.4's colour-key ranges, one per component, in raw sample values.
    ///
    /// The clause's test is on the samples "before decoding with the Decode array", which is
    /// why this travels into the unpacker rather than filtering the RGBA it produces: after
    /// conversion the component values are gone, and for every space but the device ones
    /// they were never in the raster to begin with.
    pub(super) colour_key: Option<&'a [(u32, u32)]>,
    /// The current fill colour, which a stencil paints through the bits that mark the page.
    pub(super) fill: pdf_render::Color,
    /// How the samples are converted (`crate::colour::Conversion`).
    ///
    /// A sample is a colour like any other, and §11.6.5.1's mask group composites in a
    /// quantity that is not the device's — so a raster that ignored this would be the one
    /// thing in such a group painted in the wrong units (ADR 0220).
    pub(super) into: &'a Conversion,
    /// §11.6.5.2's pre-blending, where the samples carry one and it has to be undone before
    /// the space is consulted. See [`Prematte`].
    pub(super) matte: Option<&'a Prematte<'a>>,
}

/// The rows of a `width`-sample grid that `data` reaches into, at least one and at most `height`.
///
/// ISO 32000-2 §7.3.8.2 makes a stream of samples carry exactly the grid's bytes, and ADR 0343
/// draws a stream that stops short as the samples it carries with the rest **unpainted**. The
/// rows past the data hold no sample at all, so they are not built: the raster is the rows the
/// data begins, the last of them possibly partial, and the picture is placed in the top part of
/// the unit square, where §8.9.5.1 puts an image's first rows (`image::Parts::stated_height`).
/// Building them would cost the dictionary's grid — up to 1 GiB from a 60-byte dictionary and
/// an empty stream — for bytes that are all zero (review 2493's Y05, ADR 5877).
///
/// One row where the data is empty, because a raster has at least one; it is unpainted too.
pub(super) fn carried_rows(data: usize, width: u32, height: u32, pixel_bits: usize) -> u32 {
    let row_bytes = (width as usize).saturating_mul(pixel_bits).div_ceil(8);
    let rows = data
        .div_ceil(row_bytes.max(1))
        // not a repair: a count of this reader's raster, at least the one row a raster has and at
        // most the dictionary's height; no value of the file's is replaced.
        .clamp(1, (height as usize).max(1));
    // not a repair: `rows` is clamped to `height`, a `u32`, so the conversion cannot fail.
    u32::try_from(rows).unwrap_or(height)
}

/// A raster of `bytes` zeros, made where the display list will keep it.
///
/// The one reservation of a raster the decoders make, in the `Arc` that [`pdf_render::Image`]
/// keeps, so that a decode holds its raster once: a route writes through `Arc::make_mut`, which
/// copies nothing while nothing else holds the allocation, and hands over the `Arc` itself (ADRs
/// 6349, 6413). The zeros are §7.3.8.2's unpainted samples, which every route below leaves where
/// the data does not reach. Collecting a `repeat_n` allocates once at the exact length, because
/// the iterator states its length exactly, so no capacity past the raster is held uncharged.
pub(super) fn shared_raster(bytes: usize) -> Arc<Vec<u8>> {
    Arc::new(std::iter::repeat_n(0, bytes).collect())
}

/// Unpacks raw samples into RGBA8.
pub(super) fn unpack(
    data: &[u8],
    width: u32,
    height: u32,
    samples: &Samples,
) -> Result<Arc<Vec<u8>>, ImageError> {
    unpack_into(data, (width, height), samples, false).map(|raster| raster.data)
}

/// A raster a route wrote, and the layout it wrote it in.
pub(super) struct Raster {
    /// The samples, row by row, in [`Self::layout`].
    pub(super) data: Arc<Vec<u8>>,
    /// How [`Self::data`] holds a sample.
    pub(super) layout: SampleLayout,
}

impl Raster {
    /// A raster of four bytes a sample.
    fn four_bytes(data: Arc<Vec<u8>>) -> Self {
        Self {
            data,
            layout: SampleLayout::Rgba,
        }
    }
}

/// [`unpack`], written one byte a sample where `one_byte` allows it and the samples are a grey
/// or a stencil by [`layout`]'s predicates (ADR 6605), and in four bytes otherwise.
///
/// `one_byte` is the caller's half of the question — whether anything after this route writes the
/// raster's alpha ([`layout::alpha_left_alone`]) — and the samples are this function's half: the
/// one-byte raster is written by [`one_byte_raster`] *instead of* the four-byte one, never from it.
pub(super) fn unpack_into(
    data: &[u8],
    (width, height): (u32, u32),
    samples: &Samples,
    one_byte: bool,
) -> Result<Raster, ImageError> {
    let &Samples {
        bits,
        space,
        decode,
        colour_key: _,
        fill: _,
        into: _,
        matte,
    } = samples;
    // Table 87 names five, and a value it does not name says nothing about how the bytes are
    // packed — so it is refused rather than rounded to a depth that would shift every sample.
    if !matches!(bits, 1 | 2 | 4 | 8 | 16) {
        return Err(ImageError::UnsupportedDepth { bits });
    }

    let components = space.components();
    let width_usize = width as usize;
    let height_usize = height as usize;
    // Each row starts on a byte boundary.
    let row_bits = width_usize
        .saturating_mul(components)
        .saturating_mul(bits as usize);
    let row_bytes = row_bits.saturating_add(7) / 8;
    let palette = table_of_levels(data, (width_usize, height_usize), row_bytes, samples);
    if one_byte
        && let Some(raster) = one_byte_raster(
            data,
            (width_usize, height_usize),
            row_bytes,
            samples,
            palette.as_deref(),
        )
    {
        return Ok(raster);
    }

    if let Some(tables) = matted_eight_bit_device_tables(samples, width_usize, height_usize) {
        return Ok(Raster::four_bytes(unpack_matted_eight_bit_device(
            data,
            (width_usize, height_usize),
            (row_bytes, components),
            &tables,
            matte.map_or(&[][..], |matte| matte.alpha),
        )));
    }
    if let Some(tables) = eight_bit_device_tables(samples) {
        return Ok(Raster::four_bytes(unpack_eight_bit_device(
            data,
            width_usize,
            height_usize,
            row_bytes,
            (&tables, decode.is_identity()),
        )));
    }
    if let Some(table) = packed_pixels(samples, palette.as_deref()) {
        return Ok(Raster::four_bytes(unpack_packed(
            data,
            (width_usize, height_usize),
            row_bytes,
            &table,
        )));
    }

    Ok(Raster::four_bytes(unpack_each_sample(
        data,
        (width_usize, height_usize),
        (row_bytes, components),
        samples,
        palette.as_deref(),
    )))
}

/// [`unpack_into`]'s route for the samples no table holds: each converted by [`sample_rgba`], through
/// a memo where a tuple fits its key.
fn unpack_each_sample(
    data: &[u8],
    (width_usize, height_usize): (usize, usize),
    (row_bytes, components): (usize, usize),
    samples: &Samples,
    palette: Option<&[pdf_render::Color]>,
) -> Arc<Vec<u8>> {
    let &Samples {
        bits,
        space,
        decode: _,
        colour_key,
        fill: _,
        into: _,
        matte,
    } = samples;
    // Only the arm that converts per sample needs one, and only where a tuple fits a key.
    // The memo's key packs each component in at least eight bits and at most 32 in all; see
    // `resolved_sample`. Where a tuple packs into 16 bits or fewer and the image has at least as
    // many pixels as a tuple can spell, every tuple gets a slot of its own: a sixteen-bit
    // one-component image then converts at most 65 536 times whatever its size, where a cache
    // that evicts converted once a pixel (review 2493's Y02, ADR 5656).
    let key_bits = components.saturating_mul((bits as usize).max(8));
    let pixels = width_usize.saturating_mul(height_usize);
    let mut cache = matches!(space, ColourSpace::Resolved(_))
        .then(|| palette.is_none() && key_bits <= 32 && matte.is_none())
        .filter(|fits| *fits)
        .map(|_| {
            if key_bits <= SampleMemo::<pdf_render::Color>::EXACT_KEY_BITS
                && pixels >= 1usize << key_bits
            {
                SampleMemo::exact(key_bits, pdf_render::Color::BLACK)
            } else {
                SampleMemo::for_pixels(pixels, pdf_render::Color::BLACK)
            }
        });

    let mut raster = shared_raster(pixels.saturating_mul(4));
    let (out, _) = Arc::make_mut(&mut raster).as_chunks_mut::<4>();

    // §7.3.8.2 puts this image's extent among the lengths "from whose attributes a length can
    // be inferred", and its EXAMPLE is this arithmetic: a 10-row, 20-column, 8-bit, one-component
    // image "requires exactly 200 bytes of image data", and "[a]n error occurs … if the decoded
    // data does not contain 200 bytes". So a stream that stops short carries samples for part of
    // the grid and none at all for the rest, and the two halves are treated differently for the
    // reason ADR 0343 gives one clause over: the samples the producer wrote are drawn where they
    // belong, and the ones the file never carried are left **unpainted** rather than read as
    // zero. Reading them as zero is what painted a solid stencil over `178360.pdf`'s page — 359
    // bytes of a 50 048-byte `/ImageMask`, the remaining 99.3% of it marking the page in the fill
    // colour, which no reference renderer draws. `short_of_its_grid` says so out loud.
    let sample_bits = components.max(1).saturating_mul(bits as usize).max(1);
    for y in 0..height_usize {
        let start = y.saturating_mul(row_bytes);
        let available = data.len().saturating_sub(start).min(row_bytes);
        let row = data
            .get(start..start.saturating_add(available))
            // not a repair: `available` is bounded by the data's length, so the range is always in
            // range; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        // Whole samples only: a sample whose last bits are past the end of the data was never
        // written, and half of one is not a colour.
        let carried = available
            .saturating_mul(8)
            .checked_div(sample_bits)
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            .unwrap_or(0);

        let row_pixels = out
            .get_mut(y.saturating_mul(width_usize)..)
            // not a repair: the raster holds `height` rows of `width` pixels, so every row starts
            // inside it; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        // A pixel past what the row carries, or one a colour key masks, stays the `[0, 0, 0, 0]`
        // the raster starts as.
        for (x, pixel) in row_pixels.iter_mut().take(width_usize).enumerate() {
            if x >= carried {
                break;
            }
            // §8.9.6.4: "An image sample shall be masked (not painted) if all of its colour
            // components before decoding … fall within the specified ranges". A masked
            // sample keeps its position and loses its opacity; nothing else about it is
            // read, which is why this stands before the conversion rather than after it.
            if colour_key.is_some_and(|ranges| colour_key_masks(row, x, bits, components, ranges)) {
                continue;
            }
            *pixel = sample_rgba(
                samples,
                palette,
                &mut cache,
                row,
                x,
                y.saturating_mul(width_usize).saturating_add(x),
            );
        }
    }

    raster
}

/// [`unpack_into`]'s one-byte raster, or `None` where the samples are not held exactly so.
///
/// Two layouts, one question each, and both asked of the four bytes the four-byte route writes for
/// each raw value of a sample ([`level_answers`], the table [`packed_pixels`] fills its runs from):
///
/// - §8.9.6.2's stencil is [`SampleLayout::Coverage`] where its two answers are its paint and
///   nothing ([`layout::coverage_levels`]). A sample the data never carried is nothing too, which
///   a coverage of zero states, so a stencil that stops short is held so as well.
/// - A space of [`layout::grey_family`] is [`SampleLayout::Grey`] where every level it answers is
///   a grey and opaque ([`layout::neutral_levels`]), and only where the data carries every sample
///   of the grid: §7.3.8.2's short stream leaves the rest unpainted, transparent black, and a grey
///   byte states an opaque sample.
///
/// A sixteen-bit `DeviceGray` image has no table — 65 536 levels — and needs none: its route
/// writes each sample's level of §8.9.5.2's map into all three channels and an opaque alpha
/// (`sample_rgba`), so its levels are grey by §8.6.4.2's construction and [`sixteen_bit_grey`]
/// writes the level alone. A sixteen-bit space of any other family stays four bytes, because
/// nothing has tabulated its levels to ask.
fn one_byte_raster(
    data: &[u8],
    (width, height): (usize, usize),
    row_bytes: usize,
    samples: &Samples,
    palette: Option<&[pdf_render::Color]>,
) -> Option<Raster> {
    let stencil = matches!(samples.space, ColourSpace::Mask);
    if !stencil && !layout::grey_family(samples.space) {
        return None;
    }
    let carried = data.len() >= row_bytes.saturating_mul(height);
    if samples.bits == 16 {
        let grey = matches!(samples.space, ColourSpace::Gray)
            && samples.colour_key.is_none()
            && samples.matte.is_none();
        return (grey && carried)
            .then(|| sixteen_bit_grey(data, (width, height), row_bytes, samples.decode));
    }
    let LevelAnswers {
        per_byte,
        shift,
        answers,
    } = level_answers(samples, palette)?;
    let (levels, layout) = if stencil {
        let (layout, coverage) = layout::coverage_levels(&answers)?;
        (coverage, layout)
    } else if carried {
        (layout::neutral_levels(&answers)?, SampleLayout::Grey)
    } else {
        return None;
    };
    // Where each level is its own byte — §8.9.5.2's default `/Decode` on an eight-bit `DeviceGray`
    // image, `PDFBOX-1350-0`'s whole 2.27 GiB — the raster is the data's own bytes, and one copy of
    // them is the whole decode rather than a table read per sample (ADR 6605).
    if per_byte == 1
        && levels
            .iter()
            .enumerate()
            .all(|(value, &level)| usize::from(level) == value)
    {
        let grid = data.get(..width.saturating_mul(height))?;
        return Some(Raster {
            data: Arc::new(grid.to_vec()),
            layout,
        });
    }
    let table = packed_runs(levels.as_chunks::<1>().0, (per_byte, shift, samples.bits))?;
    Some(Raster {
        data: unpack_packed(data, (width, height), row_bytes, &table),
        layout,
    })
}

/// A sixteen-bit `DeviceGray` image's levels, one byte a sample: the byte [`sample_rgba`] writes
/// into each of its three colour channels, §8.9.5.2's map of the sample (§8.6.4.2).
fn sixteen_bit_grey(
    data: &[u8],
    (width, height): (usize, usize),
    row_bytes: usize,
    decode: &Decode,
) -> Raster {
    let mut raster = shared_raster(width.saturating_mul(height));
    if width > 0 {
        for (y, levels) in Arc::make_mut(&mut raster)
            .chunks_exact_mut(width)
            .enumerate()
        {
            let start = y.saturating_mul(row_bytes);
            let row = data
                .get(start..start.saturating_add(row_bytes))
                // not a repair: the caller found the data carrying every row, so the range is in
                // range; the default is unreachable and no value of the file's.
                .unwrap_or_default();
            for (x, level) in levels.iter_mut().enumerate() {
                *level = decode.channel(0, index_of(row, x, 16));
            }
        }
    }
    Raster {
        data: raster,
        layout: SampleLayout::Grey,
    }
}

/// [`unpack`]'s table of colours for a one-component image of at most eight bits, indexed by the
/// raw sample, or `None` for every other image.
///
/// A space taking one component has at most 2^bits colours, so every one of them can be
/// converted once instead of once per sample. This is exact rather than an approximation
/// — the samples are integers and the table holds every value one can take — and it is
/// what keeps an `Indexed` image whose base is an ICC profile, or a `Separation` whose
/// tint transform is a PostScript program, off the per-sample path.
///
/// Measured over the sixteen corpus documents that draw a space this arm reaches:
/// 1.03 s of rendering without it, 330 ms with. `issue9940.pdf` is the extreme — 620 ms
/// to 42 ms — because its images are `Indexed` over a `DeviceN` whose tint transform is a
/// PostScript calculator, which was being run once per sample rather than once per entry
/// of a 256-entry table.
///
/// Only up to eight bits: a 16-bit table is 65 536 conversions, which is more work than
/// the image itself for anything smaller than a quarter-megapixel, and [`unpack`]'s
/// per-sample arm already memoises exactly. No corpus image reaches that combination.
///
/// A matte takes both of [`unpack`]'s shortcuts away, and for the same reason: the
/// colour of a sample is no longer a function of the sample alone — §11.6.5.2 makes it a
/// function of the sample *and* the mask value at that pixel — so a table indexed by the
/// sample, and a memo keyed on it, would both answer for the wrong pixel. An eight-bit
/// device image tabulates the pair instead ([`matted_eight_bit_device_tables`]); every other
/// space pays one conversion per sample.
fn table_of_levels(
    data: &[u8],
    (width, height): (usize, usize),
    row_bytes: usize,
    samples: &Samples,
) -> Option<Vec<pdf_render::Color>> {
    let &Samples {
        bits,
        space,
        decode,
        colour_key,
        into,
        matte,
        ..
    } = samples;
    // The table converts every level, and that is exact for the pixels; it is not exact for
    // §7.10.5.3's report, which is said wherever a type 4 function is evaluated (ADR 2848). So
    // where some conversion might fault the table converts only the levels the image draws
    // ([`levels_drawn`]), and the report says what the drawing met; everywhere else the scan is
    // skipped, and the hot path is the one ADR 1557 measured (ADR 3165).
    match space {
        ColourSpace::Resolved(resolved)
            if resolved.components() == 1 && bits <= 8 && matte.is_none() =>
        {
            let drawn = (resolved.may_fault()
                || into
                    .black_generation_in_force()
                    .is_some_and(BlackGeneration::may_fault))
            .then(|| levels_drawn(data, (width, height), row_bytes, bits, colour_key));
            Some(palette(resolved, bits, decode, into, drawn.as_ref()))
        }
        _ => None,
    }
}

/// The channel table of each component of an eight-bit `DeviceGray` or `DeviceRGB` image, where
/// [`sample_rgba`]'s answer for a pixel is those tables' entries and nothing else — or `None`
/// for every other shape of image, which keeps [`unpack`]'s per-sample route.
///
/// The conditions are the ones under which [`sample_rgba`]'s `Gray` and `Rgb` arms reduce to
/// [`Decode::channel`]: no §11.6.5.2 pre-blending to undo (the matte'd arms convert through
/// floats), no §8.9.6.4 colour key (which masks by the raw sample), and eight bits, where a
/// sample is one byte and [`raw_sample`] reads it unshifted.
pub(super) fn eight_bit_device_tables<'a>(samples: &Samples<'a>) -> Option<Vec<&'a [u8; 256]>> {
    let &Samples {
        bits,
        space,
        decode,
        colour_key,
        matte,
        ..
    } = samples;
    if bits != 8 || colour_key.is_some() || matte.is_some() {
        return None;
    }
    let components = match space {
        ColourSpace::Gray => 1,
        ColourSpace::Rgb => 3,
        _ => return None,
    };
    (0..components)
        .map(|component| {
            decode
                .channels
                .get(component)
                // not a repair: an index, a count or a table of this reader's own, not a value the
                // file states.
                .and_then(|table| <&[u8; 256]>::try_from(table.as_slice()).ok())
        })
        .collect()
}

/// The fewest pixels an image carrying §11.6.5.2's pre-blending must have before its inversion
/// is tabulated: a table is 65 536 evaluations of [`Prematte::restore_component`] a component,
/// and below this many pixels the per-sample route does no more than that.
const MATTE_TABLE_FLOOR: usize = 1 << 16;

/// For an eight-bit `DeviceGray` or `DeviceRGB` image carrying §11.6.5.2's pre-blending, each
/// component's channel as a table of `(α, sample)` — `table[α × 256 + sample]` — or `None` for
/// every other shape of image, and for one smaller than [`MATTE_TABLE_FLOOR`].
///
/// **Each entry is what [`sample_rgba`]'s matte'd arm computes for that pair**, by the same
/// calls in the same order: [`Decode::value`], then [`Prematte::restore_component`] with the
/// space's permitted range, then [`channel`]. The inversion is a function of the sample, the
/// mask value and the component, and nothing else — so evaluating it once for each of the
/// 65 536 pairs a component can meet answers every pixel with the bytes the per-sample route
/// writes. On `issue13931.pdf`, a 2 996 × 4 256 `DeviceRGB` photograph under a `/Matte`'d mask,
/// the per-sample route was 38 million inversions with two allocations a pixel (ADR 1457).
pub(super) fn matted_eight_bit_device_tables(
    samples: &Samples,
    width: usize,
    height: usize,
) -> Option<Vec<MatteTable>> {
    let &Samples {
        bits,
        space,
        decode,
        colour_key,
        matte,
        ..
    } = samples;
    let matte = matte?;
    if bits != 8 || colour_key.is_some() || width.saturating_mul(height) < MATTE_TABLE_FLOOR {
        return None;
    }
    let components = match space {
        ColourSpace::Gray => 1,
        ColourSpace::Rgb => 3,
        _ => return None,
    };
    (0..components)
        .map(|component| {
            let permitted = space.permitted(component);
            let table: Box<[u8]> = (0..=u16::MAX)
                .map(|index| {
                    let [raw, alpha] = index.to_le_bytes();
                    let value = decode.value(component, usize::from(raw));
                    channel(matte.restore_component(value, alpha, component, permitted))
                })
                .collect();
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            MatteTable::try_from(table).ok()
        })
        .collect()
}

/// One component's [`matted_eight_bit_device_tables`] entry for every `(α, sample)` pair,
/// indexed `α × 256 + sample`: a fixed size, so that an index made of two bytes needs no check.
pub(super) type MatteTable = Box<[u8; 1 << 16]>;

/// [`unpack`] for the images [`matted_eight_bit_device_tables`] admits: each sample one lookup
/// by its own value and its pixel's mask value, read from rows of `row_bytes` whose pixels are
/// `stride` bytes apart.
///
/// The same pixels as the per-sample route, by the tables' construction and by the layout
/// [`unpack_eight_bit_device`] shares with it: a pixel past what its row carries stays
/// `[0, 0, 0, 0]`, and a pixel past the mask's samples reads `α` as 0, as
/// [`Prematte::restore`] does.
pub(super) fn unpack_matted_eight_bit_device(
    data: &[u8],
    (width, height): (usize, usize),
    (row_bytes, stride): (usize, usize),
    tables: &[MatteTable],
    alpha: &[u8],
) -> Arc<Vec<u8>> {
    let pixel_row = width.saturating_mul(4);
    let mut raster = shared_raster(pixel_row.saturating_mul(height));
    let out = Arc::make_mut(&mut raster);
    if pixel_row == 0 || stride == 0 {
        return raster;
    }
    let entry = |table: &MatteTable, alpha: u8, sample: u8| {
        table[usize::from(alpha) << 8 | usize::from(sample)]
    };
    // A row is a function of its own samples and mask values, so the rows divide across the pool
    // and no byte depends on how (ADR 0147's argument for `convert_three`).
    let fill = |y: usize, pixels: &mut [u8]| {
        let start = y.saturating_mul(row_bytes);
        let available = data.len().saturating_sub(start).min(row_bytes);
        let row = data
            .get(start..start.saturating_add(available))
            // not a repair: `available` is bounded by the data's length, so the range is always in
            // range; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        let first = y.saturating_mul(width);
        let alphas = alpha
            .get(first..first.saturating_add(width).min(alpha.len()))
            .unwrap_or_default();
        // A mask shorter than the image reads its missing values as 0, as `Prematte::restore`
        // does.
        let alphas = alphas.iter().copied().chain(std::iter::repeat(0));
        let pixels = pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row.chunks_exact(stride))
            .zip(alphas);
        match tables {
            [grey] => {
                for ((pixel, sample), alpha) in pixels {
                    let level = entry(grey, alpha, sample[0]);
                    pixel.copy_from_slice(&[level, level, level, u8::MAX]);
                }
            }
            [red, green, blue] => {
                for ((pixel, sample), alpha) in pixels {
                    pixel.copy_from_slice(&[
                        entry(red, alpha, sample[0]),
                        entry(green, alpha, sample[1]),
                        entry(blue, alpha, sample[2]),
                        u8::MAX,
                    ]);
                }
            }
            _ => {}
        }
    };
    // Rows divide across the pool, and no floor is wanted: an image reaches this route only at
    // [`MATTE_TABLE_FLOOR`] pixels or more, and at that floor, 256 × 256 RGB, the pool's four
    // threads took 0.54 ms against 0.92 ms on one; at 2048 × 2048, 24 ms against 63 ms (the
    // fastest of 61 runs on a loaded machine; ADR 8801). `invert_matte_in_place` shares the reason.
    out.par_chunks_exact_mut(pixel_row)
        .enumerate()
        .for_each(|(y, pixels)| fill(y, pixels));
    raster
}

/// [`unpack`] for the images [`eight_bit_device_tables`] admits: each sample one table lookup,
/// each row one pass pairing its bytes with its pixels.
///
/// **The same pixels as the per-sample route, by construction.** A carried pixel is
/// `[t₀[r], t₁[g], t₂[b], 255]` (or `[t[v], t[v], t[v], 255]` for grey), which is what
/// [`sample_rgba`] builds from [`Decode::channel`]; a pixel past what the row carries stays the
/// `[0, 0, 0, 0]` the buffer starts as, which is what [`unpack`] writes there for §7.3.8.2's
/// reason. What goes is the per-sample work around the lookups — a `match` on the space, a
/// `match` on the depth and three bounds-checked reads a pixel — which callgrind put at 48% of
/// interpreting `images.pdf`'s page (ADR 1433).
fn unpack_eight_bit_device(
    data: &[u8],
    width: usize,
    height: usize,
    row_bytes: usize,
    (tables, identity): (&[&[u8; 256]], bool),
) -> Arc<Vec<u8>> {
    let components = tables.len().max(1);
    let pixel_row = width.saturating_mul(4);
    let mut raster = shared_raster(pixel_row.saturating_mul(height));
    let out = Arc::make_mut(&mut raster);
    if pixel_row == 0 {
        return raster;
    }
    // Where every channel's table maps each byte to itself — §8.9.5.2's default `/Decode` on a
    // device space — a pixel is its sample's own bytes and an opaque alpha, which is what the
    // lookups would write, so they are left out and the copy is one the compiler widens. On
    // `images.pdf`, four `DeviceRGB` images of 12.3 million pixels under the default `/Decode`,
    // this walk was 213 M instructions of the page's 612 M (ADR 2348).
    for (y, pixels) in out.chunks_exact_mut(pixel_row).enumerate() {
        let start = y.saturating_mul(row_bytes);
        let available = data.len().saturating_sub(start).min(row_bytes);
        let row = data
            .get(start..start.saturating_add(available))
            // not a repair: `available` is bounded by the data's length, so the range is always in
            // range; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        match tables {
            [_] if identity => {
                for (pixel, &value) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(row) {
                    *pixel = [value, value, value, u8::MAX];
                }
            }
            [_, _, _] if identity => {
                // Four pixels a step, twelve bytes into sixteen, which the compiler makes one
                // shuffle; the pixels past the last whole four, and a short row's, one at a time.
                let (quads, _) = pixels.as_chunks_mut::<16>();
                let (twelves, _) = row.as_chunks::<12>();
                let whole = quads.len().min(twelves.len());
                for (quad, s) in quads.iter_mut().zip(twelves) {
                    *quad = [
                        s[0],
                        s[1],
                        s[2],
                        u8::MAX,
                        s[3],
                        s[4],
                        s[5],
                        u8::MAX,
                        s[6],
                        s[7],
                        s[8],
                        u8::MAX,
                        s[9],
                        s[10],
                        s[11],
                        u8::MAX,
                    ];
                }
                let (pixels, _) = pixels.as_chunks_mut::<4>();
                let (samples, _) = row.as_chunks::<3>();
                let tail = whole.saturating_mul(4);
                for (pixel, &[red, green, blue]) in
                    pixels.iter_mut().skip(tail).zip(samples.iter().skip(tail))
                {
                    *pixel = [red, green, blue, u8::MAX];
                }
            }
            [grey] => {
                for (pixel, &value) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(row) {
                    let level = grey[usize::from(value)];
                    pixel.copy_from_slice(&[level, level, level, u8::MAX]);
                }
            }
            [red, green, blue] => {
                for (pixel, sample) in pixels
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(row.chunks_exact(components))
                {
                    pixel.copy_from_slice(&[
                        red[usize::from(sample[0])],
                        green[usize::from(sample[1])],
                        blue[usize::from(sample[2])],
                        u8::MAX,
                    ]);
                }
            }
            _ => {}
        }
    }
    raster
}

/// The pixels each value of a byte of a one-component image unpacks to, as 256 runs of
/// `8 ÷ bits` pixels — or `None` for every image whose pixel is not a function of its own sample
/// alone, which keeps [`unpack`]'s per-sample route.
///
/// A one-component sample of at most eight bits takes at most 256 values, and **each pixel in
/// the table is [`sample_rgba`]'s own answer** for a row holding that one sample: the table is
/// built by calling it, which is what makes this route exact rather than a second reading of the
/// colour. A pixel is a function of its sample alone wherever there is no §11.6.5.2 pre-blending
/// (whose inversion reads the pixel's mask value) and no §8.9.6.4 colour key (which masks by the
/// raw sample, and is answered per sample by the route that reads one). That covers a §8.9.6.2
/// stencil, whose "Decode entry determines how the source samples shall be interpreted" through
/// [`Decode::value`] and whose mark is the current colour; a `DeviceGray` image under §8.9.5.2's
/// `/Decode` at one, two or four bits; and every one-component space [`palette`] tabulates —
/// `Indexed`, `Separation`, `CalGray`, a one-component `ICCBased` — at any depth to eight.
///
/// §8.9.3's layout is what lets a byte stand for its pixels:
///
/// > Byte boundaries shall be ignored, except that each row of sample data shall begin on a byte
/// > boundary. If the number of data bits per row is not a multiple of 8, the end of the row is
/// > padded with extra bits to fill out the last byte. A PDF processor shall ignore these padding
/// > bits.
///
/// So no byte holds samples of two rows, and Table 87's depths divide a byte exactly, so no sample
/// straddles two; a row's last byte contributes only the pixels its row has, which
/// [`unpack_packed`] copies, and the padding's pixels it never reads. ADR 1557.
pub(super) fn packed_pixels(
    samples: &Samples,
    palette: Option<&[pdf_render::Color]>,
) -> Option<PackedPixels> {
    let LevelAnswers {
        per_byte,
        shift,
        answers,
    } = level_answers(samples, palette)?;
    packed_runs(&answers, (per_byte, shift, samples.bits))
}

/// What the route writes for each raw value of a one-component sample of at most eight bits, the
/// table both [`packed_pixels`] and [`one_byte_raster`] are built from, or `None` where a sample's
/// colour is not a function of its value alone (§8.9.6.4's colour key, §11.6.5.2's matte) or the
/// samples are not one component of Table 87's depths to eight.
fn level_answers(samples: &Samples, palette: Option<&[pdf_render::Color]>) -> Option<LevelAnswers> {
    // Table 87's depths to eight, as how many samples a byte holds and how far right a byte's
    // first sample is shifted to read it.
    let (per_byte, shift) = match samples.bits {
        1 => (8_usize, 7_u32),
        2 => (4, 6),
        4 => (2, 4),
        8 => (1, 0),
        _ => return None,
    };
    if samples.space.components() != 1 || samples.colour_key.is_some() || samples.matte.is_some() {
        return None;
    }

    // A row whose first sample is `value` is that value in the byte's high-order bits, which is
    // where §8.9.3 puts a row's first unit; `at` is read only by a matte, which is excluded above.
    // not a repair: a shift of this reader's own sample packing, not a value the file states.
    let answers: Vec<[u8; 4]> = (0..=u8::MAX.checked_shr(shift).unwrap_or(0))
        .map(|value| {
            let row = [value.checked_shl(shift).unwrap_or(0)];
            sample_rgba(samples, palette, &mut None, &row, 0, 0)
        })
        .collect();
    Some(LevelAnswers {
        per_byte,
        shift,
        answers,
    })
}

/// [`level_answers`]'s table: the four bytes the route writes for each raw value of a sample, and
/// how a byte packs the samples it holds.
struct LevelAnswers {
    /// How many samples one byte of a row holds.
    per_byte: usize,
    /// How far right a byte's first sample is shifted to read it.
    shift: u32,
    /// The four bytes written for each raw value, indexed by it.
    answers: Vec<[u8; 4]>,
}

/// The runs [`unpack_packed`] copies, one per byte value: the answers of the `per_byte` samples
/// that byte packs, `BYTES` bytes each, first sample first.
fn packed_runs<const BYTES: usize>(
    answers: &[[u8; BYTES]],
    (per_byte, shift, bits): (usize, u32, u32),
) -> Option<PackedPixels> {
    let mut runs = Vec::with_capacity(per_byte.saturating_mul(256).saturating_mul(BYTES));
    for byte in 0..=u8::MAX {
        // Each sample in turn moved to the high-order end and read from there.
        let mut rest = byte;
        for _ in 0..per_byte {
            // not a repair: a shift of this reader's own sample packing, not a value the file
            // states.
            let value = rest.checked_shr(shift).unwrap_or(0);
            runs.extend_from_slice(answers.get(usize::from(value))?);
            rest = rest.checked_shl(bits).unwrap_or(0);
        }
    }
    Some(PackedPixels {
        runs,
        run: per_byte.saturating_mul(BYTES),
        sample_bytes: BYTES,
    })
}

/// [`packed_pixels`]'s table: for each value of a byte, the pixels its samples stand for, `run`
/// bytes apiece and laid end to end — RGBA, or one byte a sample for [`one_byte_raster`].
pub(super) struct PackedPixels {
    /// 256 runs, the one for byte `b` at `b × run`.
    runs: Vec<u8>,
    /// The bytes of one run: [`Self::sample_bytes`] for each sample a byte holds.
    run: usize,
    /// The bytes one sample takes in the raster the runs are copied into: four, or one.
    sample_bytes: usize,
}

/// [`unpack`] for the images [`packed_pixels`] admits: each byte of a row one copy of the
/// pixels it stands for, read from rows of `row_bytes`.
///
/// **The same pixels as the per-sample route.** A carried byte's run is the answers
/// [`sample_rgba`] gives for its samples, most significant first as §8.9.3 orders them; the row's
/// last byte is cut to the pixels the row has; and a pixel past what the row carries stays the
/// `[0, 0, 0, 0]` the buffer starts as, which is what [`unpack`] writes there for §7.3.8.2's
/// reason. What goes is a call, a `match` on the space and a bit extraction a pixel: decoding
/// `bug1815476.pdf`'s three one-bit stencils cost 244 M instructions by the per-sample route and
/// 5.4 M by this one, and `issue9940.pdf`'s two eight-bit `Indexed` images 496 M and 34 M
/// (ADR 1557).
fn unpack_packed(
    data: &[u8],
    (width, height): (usize, usize),
    row_bytes: usize,
    table: &PackedPixels,
) -> Arc<Vec<u8>> {
    let pixel_row = width.saturating_mul(table.sample_bytes);
    let mut raster = shared_raster(pixel_row.saturating_mul(height));
    let out = Arc::make_mut(&mut raster);
    if pixel_row == 0 {
        return raster;
    }
    // One copy per run of a size the compiler knows, rather than a `memcpy` call for each:
    // on `issue9940.pdf`'s two eight-bit `Indexed` images the call was 72 M of the 162 M this
    // route cost with a run whose length was read at run time (ADR 1557).
    let fill = match table.run {
        32 => fill_packed_rows::<32>,
        16 => fill_packed_rows::<16>,
        8 => fill_packed_rows::<8>,
        4 => fill_packed_rows::<4>,
        2 => fill_packed_rows::<2>,
        1 => fill_packed_rows::<1>,
        _ => return raster,
    };
    for (y, row_pixels) in out.chunks_exact_mut(pixel_row).enumerate() {
        let start = y.saturating_mul(row_bytes);
        let available = data.len().saturating_sub(start).min(row_bytes);
        let row = data
            .get(start..start.saturating_add(available))
            // not a repair: `available` is bounded by the data's length, so the range is always in
            // range; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        fill(row, row_pixels, &table.runs);
    }
    raster
}

/// One row of [`unpack_packed`]: each carried byte's `RUN` bytes of pixels copied from `runs`,
/// the row's last byte cut to the pixels the row still has, and every pixel past the carried
/// bytes left as it was.
fn fill_packed_rows<const RUN: usize>(row: &[u8], pixels: &mut [u8], runs: &[u8]) {
    let (runs, _) = runs.as_chunks::<RUN>();
    let (whole, tail) = pixels.as_chunks_mut::<RUN>();
    let carried = whole.len().min(row.len());
    for (run, &byte) in whole.iter_mut().zip(row) {
        if let Some(source) = runs.get(usize::from(byte)) {
            *run = *source;
        }
    }
    // A row whose width the byte's samples do not divide ends inside a byte; its padding is
    // §8.9.3's, and only the pixels before it are copied.
    if carried == whole.len()
        && !tail.is_empty()
        && let Some(source) = row
            .get(carried)
            .and_then(|&byte| runs.get(usize::from(byte)))
        && let Some(prefix) = source.get(..tail.len())
    {
        tail.copy_from_slice(prefix);
    }
}

/// Whether §8.9.6.4's ranges cover every component of one sample.
///
/// The values compared are the raw integers the filter delivered, which is what the clause
/// means by "before decoding": `min i ≤ c i ≤ max i for all 1 ≤ i ≤ n`. `ranges` has one
/// entry per component, which [`mask_entry`] checked against the colour space before the
/// samples were read.
///
/// [`mask_entry`]: super::mask::mask_entry
fn colour_key_masks(
    row: &[u8],
    x: usize,
    bits: u32,
    components: usize,
    ranges: &[(u32, u32)],
) -> bool {
    let at = x.saturating_mul(components);
    ranges.iter().enumerate().all(|(offset, (low, high))| {
        let index = at.saturating_add(offset);
        let raw = raw_sample(row, index, bits);
        raw >= *low && raw <= *high
    })
}

/// One pixel, as straight-alpha RGBA8.
///
/// Split out of [`unpack`] so that the loop above is the *layout* — rows, byte boundaries,
/// bit packing — and this is the colour, which is the only part that depends on the space.
pub(super) fn sample_rgba(
    samples: &Samples,
    palette: Option<&[pdf_render::Color]>,
    cache: &mut Option<SampleMemo>,
    row: &[u8],
    x: usize,
    at: usize,
) -> [u8; 4] {
    let &Samples {
        bits,
        space,
        decode,
        colour_key: _,
        fill,
        matte,
        ..
    } = samples;
    let opaque =
        |colour: pdf_render::Color| [channel(colour.r), channel(colour.g), channel(colour.b), 255];
    // §11.6.5.2's inversion, "independently for each component" and before the space is
    // consulted, which is the clause's own ordering: "inversion of the pre-blending shall
    // precede the colour conversion". `at` is the pixel's position on the parent's grid,
    // which Table 143 makes the mask's grid too wherever a `/Matte` is present.
    let restored = |mut values: Vec<f32>| -> Vec<f32> {
        if let Some(matte) = matte {
            matte.restore(&mut values, at, &|component| space.permitted(component));
        }
        values
    };
    match (space, bits) {
        (ColourSpace::Mask, _) => {
            // §8.9.6.2: a sample decoding to 0 marks the page, so the default `[0 1]` paints
            // through the *clear* bits and `[1 0]` reverses that. Both are the same lookup.
            let bit = usize::from(sample_bit(row, x));
            let paint = decode.value(0, bit) < 0.5;
            if paint {
                [
                    channel(fill.r),
                    channel(fill.g),
                    channel(fill.b),
                    channel(fill.a),
                ]
            } else {
                [0, 0, 0, 0]
            }
        }
        // `Decode::channel` is `channel` applied to `Decode::value` and tabulated, so the two
        // arms of each pair are one answer; the matte'd one recomputes what the table holds,
        // because §11.6.5.2's inversion stands between the two steps.
        (ColourSpace::Gray, _) if matte.is_none() => {
            let value = decode.channel(0, index_of(row, x, bits));
            [value, value, value, 255]
        }
        (ColourSpace::Gray, _) => {
            let value = channels(&restored(vec![decode.value(0, index_of(row, x, bits))]))[0];
            [value, value, value, 255]
        }
        (ColourSpace::Rgb, _) if matte.is_none() => {
            let read =
                |component: usize| decode.channel(component, rgb_index(row, x, bits, component));
            [read(0), read(1), read(2), 255]
        }
        (ColourSpace::Rgb, _) => {
            let read =
                |component: usize| decode.value(component, rgb_index(row, x, bits, component));
            let rgb = channels(&restored(vec![read(0), read(1), read(2)]));
            [rgb[0], rgb[1], rgb[2], 255]
        }
        (ColourSpace::Cmyk, _) => {
            let first = x.saturating_mul(4);
            let read = |offset: usize| {
                decode.value(offset, index_of(row, first.saturating_add(offset), bits))
            };
            // The *same* conversion a `k` operator or an `scn` in DeviceCMYK gets. Having a
            // second one here is how the same colour came to render differently depending on
            // whether it was drawn as a fill or as an image, which is exactly the bug this
            // crate should not have.
            opaque(crate::colour::ColourSpace::Cmyk.to_rgb(&restored(vec![
                read(0),
                read(1),
                read(2),
                read(3),
            ])))
        }
        (ColourSpace::Resolved(_), _) if palette.is_some() => {
            let sample = index_of(row, x, bits);
            // The table already carries `/Decode`'s map, so the sample is the index and
            // nothing else happens to it here. It holds an entry for every level the depth
            // can write, each painted through `entry_of`, so a sample past `hival` is already
            // §8.6.6.3's "adjusted to the nearest value within that range" in it (ADR 3613).
            // not a repair: the table has `1 << bits` entries and `sample` is below that, so
            // the default is unreachable and no value of the file's.
            opaque(
                palette
                    .and_then(|table| table.get(sample))
                    .copied()
                    .unwrap_or(pdf_render::Color::BLACK),
            )
        }
        (ColourSpace::Resolved(resolved), _)
            if matte.is_some() && resolved.indexed_base().is_some() =>
        {
            opaque(indexed_entry_sample(
                resolved,
                samples,
                decode.value(0, index_of(row, x, bits)),
                at,
            ))
        }
        (ColourSpace::Resolved(resolved), _) => opaque(resolved_sample(
            resolved,
            samples,
            (row, x),
            cache,
            &restored,
        )),
    }
}

/// Three component values as the channels a raster holds, in [`Decode::channel`]'s own terms.
fn channels(values: &[f32]) -> [u8; 3] {
    // not a repair: an index, a count or a table of this reader's own, not a value the file states.
    std::array::from_fn(|index| channel(values.get(index).copied().unwrap_or(0.0)))
}

/// Where component `component` of pixel `x` sits among a three-component row's samples.
fn rgb_index(row: &[u8], x: usize, bits: u32, component: usize) -> usize {
    index_of(row, x.saturating_mul(3).saturating_add(component), bits)
}

/// One pixel of an `Indexed` image whose table entries carry Table 144's matte.
///
/// §11.6.5.2's inversion runs on "the colour values in the colour table (not the index values
/// themselves)", so the entry an index selects is what is restored, in the base space's
/// components — after which it is painted as a colour of that space rather than as an index of
/// this one. `at` is the pixel's position on the parent's grid, which Table 143 makes the mask's
/// grid too wherever a `/Matte` is present. ADR 1268.
fn indexed_entry_sample(
    space: &crate::colour::ColourSpace,
    samples: &Samples,
    index: f32,
    at: usize,
) -> pdf_render::Color {
    // not a repair: an index, a count or a table of this reader's own, not a value the file states.
    let base = space.indexed_base().unwrap_or(space);
    let mut values = space.entry_of(&[index]);
    if let Some(matte) = samples.matte {
        matte.restore(&mut values, at, &|component| {
            base.component_range(component)
        });
    }
    samples.into.paint(base, &values)
}

/// One pixel of a space the colour module resolves, converted through it.
///
/// Reached only for a space taking more than one component; the one-component spaces are a
/// table lookup, built by [`palette`].
fn resolved_sample(
    space: &crate::colour::ColourSpace,
    samples: &Samples,
    (row, x): (&[u8], usize),
    cache: &mut Option<SampleMemo>,
    restored: &dyn Fn(Vec<f32>) -> Vec<f32>,
) -> pdf_render::Color {
    let &Samples {
        bits, decode, into, ..
    } = samples;
    let count = space.components();
    let at = x.saturating_mul(count);
    // The raw samples, before `/Decode`, which is what makes them a key: the map from a
    // tuple of samples to a colour is fixed for the whole image. Each component packs into
    // eight bits, or sixteen at that depth, and the caller supplies a memo only where the whole
    // tuple is at most 32 bits, which the tag then sits above; past that the key cannot hold the
    // samples and there is no cache at all rather than a lossy one.
    //
    // **The tag is not decoration** (ADR 0220). A key seeded with the tag and then shifted
    // left eight bits per component would push it out of the word at four components, and an
    // all-zero sample tuple would key on 0 — which is what [`SampleMemo`]'s slots hold before
    // anything is put in one, so `get` would answer a *hit* out of an empty table and every
    // such pixel would come back `Color::BLACK`: a `DeviceN` of four colourants at no tint, or
    // a `DeviceCMYK` image inside a `/Luminosity` mask group, where zero ink is white. So the
    // bytes are packed into the low half and the tag stays in the high one.
    let width = bits.max(8);
    let mut packed = 0u32;
    let values: Vec<f32> = (0..count)
        .map(|component| {
            // One sample per *component*, so at depths below eight the components of a
            // pixel are adjacent groups of bits rather than adjacent bytes.
            let raw = index_of(row, at.saturating_add(component), bits);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "masked to at most sixteen bits before the cast"
            )]
            {
                packed = (packed << width) | ((raw & 0xFFFF) as u32);
            }
            decode.value(component, raw)
        })
        .collect();
    let key = (1u64 << 32) | u64::from(packed);
    if let Some(cache) = cache.as_ref()
        && let Some(colour) = cache.get(key)
    {
        return colour;
    }
    let colour = into.paint(space, &restored(values));
    if let Some(cache) = cache.as_mut() {
        cache.put(key, colour);
    }
    colour
}

/// Every colour a one-component space can produce at this bit depth, in sample order.
///
/// The `/Decode` map is baked in, so the table is indexed by the raw sample and the
/// per-pixel path does nothing but index it.
///
/// `drawn`, where given, names the levels the image draws ([`levels_drawn`]): only those are
/// converted, and every other entry is black, which no pixel reads.
pub(super) fn palette(
    space: &crate::colour::ColourSpace,
    bits: u32,
    decode: &Decode,
    into: &Conversion,
    drawn: Option<&[bool; 256]>,
) -> Vec<pdf_render::Color> {
    let max = (1u32 << bits.min(8)).saturating_sub(1);
    debug_assert!(bits <= 8, "the caller keeps a 16-bit image off this path");
    (0..=max)
        .map(|raw| {
            let level = raw as usize;
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            if drawn.is_some_and(|drawn| !drawn.get(level).copied().unwrap_or(false)) {
                pdf_render::Color::BLACK
            } else {
                into.paint(space, &[decode.value(0, level)])
            }
        })
        .collect()
}

/// Which raw levels of a one-component image of at most eight bits paint a pixel: the levels of
/// the whole samples each row carries, less those §8.9.6.4's colour key masks.
///
/// What [`unpack`]'s routes draw and nothing more: §8.9.3's padding at a row's end is "ignore\[d]",
/// a sample past what a row carries is left unpainted (§7.3.8.2, see [`unpack`]), and a masked
/// sample is "not painted". So a level this leaves out is one no pixel's colour is read from.
///
/// One pass over the data, a byte at a time where a byte holds only samples the row has (the set
/// of bytes seen, expanded into levels once at the end), and a sample at a time for a row's last,
/// part-filled byte.
pub(super) fn levels_drawn(
    data: &[u8],
    (width, height): (usize, usize),
    row_bytes: usize,
    bits: u32,
    colour_key: Option<&[(u32, u32)]>,
) -> [bool; 256] {
    let mut levels = [false; 256];
    let mut bytes = [false; 256];
    // not a repair: the caller passes a one-component depth of at most eight bits, so the clamp only
    // bounds this reader's own shift widths.
    let bits = bits.clamp(1, 8);
    // not a repair: an index, a count or a table of this reader's own, not a value the file states.
    let width_bits = usize::try_from(bits).unwrap_or(8);
    let per_byte = 8_usize.checked_div(width_bits).unwrap_or(1).max(1);
    let mark = |levels: &mut [bool; 256], level: u32| {
        if let Some(slot) = usize::try_from(level)
            .ok()
            .and_then(|level| levels.get_mut(level))
        {
            *slot = true;
        }
    };
    for y in 0..height {
        let start = y.saturating_mul(row_bytes);
        let available = data.len().saturating_sub(start).min(row_bytes);
        let row = data
            .get(start..start.saturating_add(available))
            // not a repair: `available` is bounded by the data's length, so the range is always in
            // range; the default is unreachable and no value of the file's.
            .unwrap_or_default();
        let carried = available
            .saturating_mul(8)
            .checked_div(width_bits)
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            .unwrap_or(0)
            .min(width);
        let whole = carried.checked_div(per_byte).unwrap_or(0);
        for &byte in row.get(..whole).unwrap_or_default() {
            if let Some(seen) = bytes.get_mut(usize::from(byte)) {
                *seen = true;
            }
        }
        for x in whole.saturating_mul(per_byte)..carried {
            mark(&mut levels, raw_sample(row, x, bits));
        }
    }
    for (byte, _) in (0..=u8::MAX).zip(bytes).filter(|(_, seen)| *seen) {
        for x in 0..per_byte {
            mark(&mut levels, raw_sample(&[byte], x, bits));
        }
    }
    // One component, so one range: a level inside it is masked wherever it occurs.
    if let Some(&[(low, high)]) = colour_key {
        for level in low..=high.min(255) {
            if let Some(slot) = usize::try_from(level)
                // not a repair: an index, a count or a table of this reader's own, not a value the
                // file states.
                .ok()
                .and_then(|level| levels.get_mut(level))
            {
                *slot = false;
            }
        }
    }
    levels
}

/// Reads bit `index` of a packed row, most significant bit first.
fn sample_bit(row: &[u8], index: usize) -> bool {
    // not a repair: every route reads only the whole samples a row holds, so the byte is within
    // the row; what the data never carried is `short_of_its_grid`'s report (§7.3.8.2).
    let byte = row.get(index / 8).copied().unwrap_or(0);
    // not a repair: `index % 8` is below eight, so the conversion cannot fail.
    let shift = 7u32.saturating_sub(u32::try_from(index % 8).unwrap_or(0));
    (byte >> shift) & 1 == 1
}

/// [`raw_sample`] as a `usize`, which is what `Decode`'s tables are indexed by.
pub(super) fn index_of(row: &[u8], index: usize, bits: u32) -> usize {
    raw_sample(row, index, bits) as usize
}

/// The `index`-th component of a row, at any of §8.9.5.1 Table 87's five bit depths.
///
/// > The value shall be 1 , 2 , 4 , 8 , or (from PDF 1.5) 16 .
///
/// Samples are packed continuously across a row with no padding between them, and a row
/// starts on a byte boundary — which is why the caller computes `row_bytes` and this reads
/// only within one row. The three sub-byte depths divide a byte exactly, so a sample never
/// straddles one; 16 bits is two bytes, most significant first, as every multi-byte integer
/// in a PDF is.
fn raw_sample(row: &[u8], index: usize, bits: u32) -> u32 {
    // not a repair: as `sample_bit`'s, a byte within the row.
    let byte = |at: usize| u32::from(row.get(at).copied().unwrap_or(0));
    match bits {
        1 => u32::from(sample_bit(row, index)),
        16 => {
            let at = index.saturating_mul(2);
            (byte(at) << 8) | byte(at.saturating_add(1))
        }
        8 => byte(index),
        // 2 and 4: `per` samples to a byte, most significant first.
        _ => {
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            let per = usize::try_from(8u32.checked_div(bits).unwrap_or(8))
                .unwrap_or(8)
                .max(1);
            let at = index.checked_div(per).unwrap_or(0);
            let within = u32::try_from(index.checked_rem(per).unwrap_or(0)).unwrap_or(0);
            let shift = 8u32
                .saturating_sub(bits)
                .saturating_sub(within.saturating_mul(bits));
            (byte(at) >> shift) & (1u32 << bits).saturating_sub(1)
        }
    }
}

/// Packs one-bit samples into rows, most significant bit first.
///
/// The inverse of what [`unpack`] reads, so that a codec delivering a byte per pixel can
/// still take the ordinary 1-bit path rather than growing a parallel one.
pub(super) fn pack_bits(samples: &[u8], width: u32, height: u32) -> Vec<u8> {
    let row_bytes = (width as usize).saturating_add(7) / 8;
    let mut packed = vec![0u8; row_bytes.saturating_mul(height as usize)];
    for y in 0..(height as usize) {
        for x in 0..(width as usize) {
            let index = y.saturating_mul(width as usize).saturating_add(x);
            // not a repair: an index, a count or a table of this reader's own, not a value the file
            // states.
            if samples.get(index).copied().unwrap_or(0) != 0 {
                let at = y.saturating_mul(row_bytes).saturating_add(x / 8);
                if let Some(byte) = packed.get_mut(at) {
                    *byte |= 0x80u8 >> (x % 8);
                }
            }
        }
    }
    packed
}

#[cfg(test)]
mod tests {
    use super::levels_drawn;

    /// The levels a mark is set for, in order.
    fn listed(levels: &[bool; 256]) -> Vec<usize> {
        (0..256)
            .filter(|&level| levels.get(level).copied().unwrap_or(false))
            .collect()
    }

    /// §8.9.3: each row "shall begin on a byte boundary" and its padding bits a processor "shall
    /// ignore". Two rows of three two-bit samples, one byte each: levels 1, 2, 3 and 0, 3, 0, the
    /// rows padded with 0 and 2; then rows of level 1 alone, padded with 3 and 2, which no sample
    /// draws.
    #[test]
    fn a_rows_padding_is_no_level_drawn() {
        let data = [0b0110_1100, 0b0011_0010];
        assert_eq!(
            listed(&levels_drawn(&data, (3, 2), 1, 2, None)),
            [0, 1, 2, 3]
        );
        let data = [0b0101_0111, 0b0101_0110];
        assert_eq!(listed(&levels_drawn(&data, (3, 2), 1, 2, None)), [1]);
    }

    /// §7.3.8.2: a stream that stops short leaves the samples it never carried unpainted, so their
    /// level is no level drawn; and half a sample is not one.
    #[test]
    fn a_sample_the_data_never_carried_is_no_level_drawn() {
        // Four-bit samples, three to a row of two bytes; the data stops after the first byte of
        // the second row.
        let data = [0x12, 0x30, 0x45];
        assert_eq!(
            listed(&levels_drawn(&data, (3, 2), 2, 4, None)),
            [1, 2, 3, 4, 5]
        );
        assert_eq!(
            listed(&levels_drawn(&data[..2], (3, 2), 2, 4, None)),
            [1, 2, 3]
        );
    }

    /// §8.9.6.4: "An image sample shall be masked (not painted)" where it falls in the colour key's
    /// range, so a masked level is no level drawn.
    #[test]
    fn a_level_the_colour_key_masks_is_no_level_drawn() {
        let data = [10, 20, 30, 200];
        assert_eq!(
            listed(&levels_drawn(&data, (4, 1), 4, 8, Some(&[(15, 100)]))),
            [10, 200]
        );
        let ones = [0b1010_0000];
        assert_eq!(listed(&levels_drawn(&ones, (3, 1), 1, 1, None)), [0, 1]);
        assert_eq!(listed(&levels_drawn(&ones, (1, 1), 1, 1, None)), [1]);
    }
}
