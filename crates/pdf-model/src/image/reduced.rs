//! A bilevel image past the sample budget, drawn from the mean of each square of its samples
//! (ADR 6669, the owner's `doc/questions/A2264`).
//!
//! [`super::MAX_SAMPLES`] is principle 3's bound on one image, and no clause states it. A
//! `CCITTFaxDecode` or `JBIG2Decode` image past it — a 600-samples-an-inch scan of a large sheet —
//! was refused by name and its page drawn without it. ISO 32000-2 licenses a reduced decode for
//! one filter only (§7.4.9 NOTE 3's "lower-resolution version" of a JPEG 2000 codestream, ADR
//! 0321), and §7.4.6 and §7.4.7 state no resolution progression, so the reduction here is this
//! reader's choice and not a clause's. It is said out loud beside the drawing, every time.
//!
//! **What a reduced sample is.** §8.9.5.1 puts an image's samples on the unit square whatever
//! their number, so a grid of `⌈w ÷ k⌉ × ⌈h ÷ k⌉` samples covers the same square as the one it
//! stands for. Table 87 makes each of these filters' samples one bit, and §8.9.5.2's `/Decode`
//! maps the two values a bit can take to two levels; the mean of `n` samples of which `m` are 1
//! is therefore the point `m ÷ n` of the way from the level of 0 to the level of 1, whatever the
//! two levels are. The worker counts `m ÷ n` for each `k × k` square as it decodes, a row at a
//! time, so the full grid is never held, and this module maps that share onto the line between
//! the two levels the four-byte route itself answers for 0 and 1. A grey image's levels are its
//! greys ([`layout::neutral_levels`]); an image mask's (§8.9.6.2) are "nothing" and the paint, so
//! its mean is a coverage ([`layout::coverage_levels`]). The raster is one byte a sample in either
//! case and never four.
//!
//! **Where it applies.** An image with nothing else to pair by position: no `/Mask` (§8.9.6.3's
//! stencil pairs with the full grid, and §8.9.6.4's colour key is a test on each one-bit sample,
//! which a mean no longer is) and no `/SMask` (§11.6.5.2). And a colour space whose two levels
//! are greys, or an image mask. Everything else past the budget is refused, and the refusal says
//! why it was not drawn reduced (ADR 6734). A `CCITTFaxDecode` image whose `/Columns` is its
//! `/Width` padded to a byte is reduced over its `/Width` (ADR 6733).

use std::sync::Arc;

use pdf_render::{Image, SampleAlpha, SampleLayout};
use pdf_syntax::{Object, Stream};

use crate::colour::Conversion;

use super::ccitt::{ccitt_bilevel, ccitt_shortfall};
use super::dispatch::{image_source, inconsistent_entries};
use super::jbig2::jbig2_bilevel;
use super::layout;
use super::mask::{MaskEntry, mask_entry};
use super::soft_mask::{SoftMaskEntry, soft_mask_entry};
use super::space::{ColourSpace, Decode, Dictionaries, colour_space};
use super::unpack::{Samples, unpack_into};
use super::{ImageError, MAX_SAMPLES, Parts, Picture};

/// The smallest side `k` of a square for which a `width` × `height` grid's `⌈width ÷ k⌉ ×
/// ⌈height ÷ k⌉` squares number at most `most`; `None` where `most` is zero.
///
/// The first `k` at or past the longer side makes one square of the whole grid, so the search
/// ends there at the latest.
pub(super) fn reduction_for((width, height): (u32, u32), most: u64) -> Option<u32> {
    if most == 0 {
        return None;
    }
    (2..=width.max(height).max(2)).find(|&side| {
        u64::from(width.div_ceil(side)).saturating_mul(u64::from(height.div_ceil(side))) <= most
    })
}

/// The two levels the four-byte route answers for the one-bit samples 0 and 1, and the layout
/// they are held in: a grey's levels, or a stencil's coverage of its paint. `None` where the
/// answers are neither, which keeps the image's refusal.
///
/// The route is asked rather than restated: one row of the two samples, unpacked as the image's
/// own would be, is the pair of answers the image's every sample takes (ADR 6605's way of asking
/// a table).
fn levels_of_the_bit(
    space: &ColourSpace,
    decode: &Decode,
    (fill, into): (pdf_render::Color, &Conversion),
) -> Option<(SampleLayout, [u8; 2])> {
    let samples = Samples {
        bits: 1,
        space,
        decode,
        colour_key: None,
        fill,
        into,
        matte: None,
    };
    // not a repair: a route that cannot answer the two levels leaves the image's refusal standing,
    //   by name, as `TooLarge`; nothing is drawn from a default.
    let answers = unpack_into(&[0b0100_0000], (2, 1), &samples, false).ok()?;
    let (zero, one) = answers.data.split_at_checked(4)?;
    // not a repair: the four-byte route writes four bytes a sample, so both halves are four long.
    let answers = [
        <[u8; 4]>::try_from(zero).ok()?,
        <[u8; 4]>::try_from(one).ok()?,
    ];
    let (layout, levels) = if matches!(space, ColourSpace::Mask) {
        layout::coverage_levels(&answers)?
    } else if layout::grey_family(space) {
        (SampleLayout::Grey, layout::neutral_levels(&answers)?)
    } else {
        return None;
    };
    Some((layout, [*levels.first()?, *levels.get(1)?]))
}

/// The level `share` ÷ 255 of the way from `zero` to `one`, rounded to nearest.
fn between([zero, one]: [u8; 2], share: u8) -> u8 {
    let (zero, one, share) = (u32::from(zero), u32::from(one), u32::from(share));
    let level = zero
        .saturating_mul(255_u32.saturating_sub(share))
        .saturating_add(one.saturating_mul(share))
        .saturating_add(127)
        / 255;
    // not a repair: a weighted mean of two bytes is a byte; the bound is never reached.
    u8::try_from(level).unwrap_or(u8::MAX)
}

/// Each share of `data`, 0 to 255, made the level that far along the line between `levels`.
fn shares_to_levels(data: &mut [u8], levels: [u8; 2]) {
    let table: Vec<u8> = (0..=u8::MAX).map(|share| between(levels, share)).collect();
    for sample in data {
        // not a repair: the table has an entry for every byte, so the lookup always answers.
        *sample = table.get(usize::from(*sample)).copied().unwrap_or(*sample);
    }
}

/// The sentence said beside a reduced drawing.
fn reduction_sentence(
    (width, height): (u32, u32),
    side: u32,
    (across, down): (u32, u32),
) -> String {
    format!(
        "drawn reduced: its {width}x{height} samples are past the {MAX_SAMPLES} one image is \
         decoded to, so each sample drawn is the mean of a {side} x {side} square of them, \
         {across}x{down} in all; finer detail than that is not drawn at any zoom (ADR 6669)"
    )
}

/// Why an image's mask keeps a reduced decode from drawing it, by the clause that pairs the two, or
/// `None` where it has none (ADR 6734).
///
/// A mean of the image's samples is drawn alone; a mask pairs with each one of them. §8.9.6.4's
/// colour key is a test on each one-bit sample, which a mean is not. §8.9.6.3's stencil and
/// §11.6.5.2's soft mask give each sample its own opacity, and the mean of a square drawn under a mask
/// is the mean of the products, Σ αᵢ cᵢ ÷ Σ αᵢ over the opacity's mean Σ αᵢ ÷ n, which two separate
/// means do not give: it needs the count of each pair of bits in each square, a decode of both
/// streams in one pass, which the worker does not make. A mask that is absent, or overridden by
/// §11.6.4.3's soft mask that is itself absent, pairs with nothing.
fn paired_with(mask: &MaskEntry, soft_mask: &SoftMaskEntry) -> Option<&'static str> {
    if !matches!(soft_mask, SoftMaskEntry::Absent) {
        return Some(
            "an /SMask (§11.6.5.2) gives each sample its own opacity, and a mean under it needs \
             each square's pairs of samples (ADR 6734)",
        );
    }
    match mask {
        MaskEntry::Absent => None,
        MaskEntry::ColourKey(_) => {
            Some("its colour-key /Mask (§8.9.6.4) tests each one-bit sample, which a mean is not")
        }
        MaskEntry::Explicit(_) => Some(
            "its /Mask (§8.9.6.3) marks each sample, and a mean under it needs each square's \
             pairs of samples (ADR 6734)",
        ),
        // §11.6.4.3: only a soft mask overrides a `/Mask`, and the test above has found none, so
        // this is `/SMaskInData`'s, which no one-bit filter carries; it is refused all the same.
        MaskEntry::Overridden => Some("a soft mask (§11.6.4.3) overrides its /Mask"),
        MaskEntry::Unusable(_) => Some("its /Mask (§8.9.6) is not one this reader applies"),
    }
}

/// An image whose `width` × `height` grid is past [`MAX_SAMPLES`]: drawn from the mean of each
/// square of its samples where it is a bilevel image this module applies to, and refused as
/// [`ImageError::TooLarge`] otherwise.
///
/// # Errors
///
/// [`ImageError::TooLarge`] where the reduction does not apply; otherwise what the filter's own
/// decode refuses, as [`super::decode_parts`] reports it for any image.
#[expect(
    clippy::too_many_lines,
    reason = "the reduction in the order it is read — grid, squares, levels, sentence — and the \
              picture's every field stated where it is made"
)]
pub(super) fn reduced_bilevel(
    at: Dictionaries,
    stream: &Stream,
    (fill, into): (pdf_render::Color, &Conversion),
    (width, height): (u32, u32),
) -> Result<Parts, ImageError> {
    let Dictionaries {
        document,
        dict,
        resources,
    } = at;
    let samples = u64::from(width).saturating_mul(u64::from(height));
    let too_large = |why: &'static str| ImageError::TooLarge {
        samples,
        not_reduced: Some(why),
    };
    if samples > pdf_sandbox::REDUCED_BILEVEL_PIXELS {
        return Err(too_large(
            "it is past the 1073741824 samples a reduced decode is given room for",
        ));
    }
    let is_mask = matches!(document.get_key(dict, "ImageMask"), Object::Boolean(true));
    if let Some(detail) = inconsistent_entries(document, dict, resources, is_mask) {
        return Err(ImageError::Malformed { detail });
    }
    if let Some(why) = paired_with(
        &mask_entry(document, stream, resources),
        &soft_mask_entry(document, dict, resources, (width, height)),
    ) {
        return Err(too_large(why));
    }
    let source = image_source(document, stream, None)?;
    let ccitt = match source.codec.as_deref() {
        Some(b"CCITTFaxDecode" | b"CCF") => true,
        Some(b"JBIG2Decode") => false,
        _ => {
            return Err(too_large(
                "its filter is neither CCITTFaxDecode nor JBIG2Decode, whose samples are one bit",
            ));
        }
    };
    let space = if is_mask {
        ColourSpace::Mask
    } else {
        colour_space(document, dict, resources, into)?
    };
    let decode = Decode::read(document, dict, &space, 1);
    let Some((layout, levels)) = levels_of_the_bit(&space, &decode, (fill, into)) else {
        return Err(too_large(
            "the two levels of its samples are neither greys nor a stencil's paint",
        ));
    };
    let side = reduction_for((width, height), pdf_sandbox::REDUCED_BILEVEL_SAMPLES)
        .ok_or_else(|| too_large("no square brings its grid within the reduced budget"))?;

    let (bilevel, shortfall) = if ccitt {
        // Table 11's `/Columns` may be `/Width` rounded up to a byte; the worker is told both, and
        // its squares stop at `/Width`, so no mean takes in a padding sample (ADR 6733).
        let (bilevel, damaged_rows) = ccitt_bilevel(document, &source, (width, height), side)?;
        let shortfall = ccitt_shortfall(&bilevel, height, damaged_rows);
        (bilevel, shortfall)
    } else {
        let mut bilevel = jbig2_bilevel(document, &source, (width, height), side)?;
        let shortfall = bilevel.stopped_by.take();
        (bilevel, shortfall)
    };
    let (across, down) = bilevel.grid();
    if bilevel.reduction != side || Some(bilevel.rows.len()) != bilevel.rows_bytes() {
        return Err(ImageError::Malformed {
            detail: format!(
                "the decoder answered a reduction of {side} with one of {} over {} bytes",
                bilevel.reduction,
                bilevel.rows.len()
            ),
        });
    }

    // A decode that stopped before the grid's last row delivered its rows and the worker padded
    // the rest; a square of the band the stop fell in mixes the two, so the picture keeps the
    // bands wholly delivered and leaves the rest unpainted, placed in the top of the unit square
    // as §7.3.8.2's short image is (`Parts::stated_height`, ADR 5877).
    let kept = if bilevel.delivered < height {
        // not a repair: `side` is at least 2 (`reduction_for`), so the division is defined.
        bilevel.delivered.checked_div(side).unwrap_or_default()
    } else {
        down
    };
    if kept == 0 {
        return Err(ImageError::Malformed {
            // not a repair: the refusal's own words where the filter gave none.
            detail: shortfall.unwrap_or_else(|| {
                "the filter delivered no whole square of the reduced grid".to_owned()
            }),
        });
    }
    let mut data = bilevel.rows;
    data.truncate((across as usize).saturating_mul(kept as usize));
    shares_to_levels(&mut data, levels);

    let reduced = reduction_sentence((width, height), side, (across, down));
    let image = Image {
        width: across,
        height: kept,
        data: Arc::new(data),
        // §8.9.5.3's hint travels with the samples, as it does for any image.
        interpolate: matches!(document.get_key(dict, "Interpolate"), Object::Boolean(true)),
        sample_alpha: SampleAlpha::Shape,
        layout,
    };
    Ok(Parts {
        picture: Picture::Complete(image),
        shortfall: Some(match shortfall {
            Some(shortfall) => format!("{reduced}; {shortfall}"),
            None => reduced,
        }),
        contradiction: None,
        stated_height: (kept < down).then_some(down),
        within: None,
        told: Vec::new(),
        coarse: false,
    })
}

#[cfg(test)]
mod tests {
    use super::{between, reduction_for};

    /// The smallest side that brings the grid within the number, and no smaller.
    #[test]
    fn the_smallest_square_that_fits_is_chosen() {
        // `pdf.js-9632-0`'s grid, 311 040 000 samples, within 2^27 at a side of 2.
        assert_eq!(reduction_for((21_600, 14_400), 1 << 27), Some(2));
        // 2^30 exactly needs 2^28 squares at a side of 2, past 2^27, so 3.
        assert_eq!(reduction_for((32_768, 32_768), 1 << 27), Some(3));
        // An odd grid's edge squares count: ⌈5 ÷ 2⌉ × ⌈5 ÷ 2⌉ = 9.
        assert_eq!(reduction_for((5, 5), 9), Some(2));
        assert_eq!(reduction_for((5, 5), 8), Some(3));
        assert_eq!(reduction_for((5, 5), 1), Some(5));
        assert_eq!(reduction_for((5, 5), 0), None);
    }

    /// The share's two ends are the two levels exactly, and the line between them is rounded.
    #[test]
    fn a_share_is_a_point_on_the_line_between_the_two_levels() {
        assert_eq!(between([0, 255], 0), 0);
        assert_eq!(between([0, 255], 255), 255);
        assert_eq!(between([255, 0], 0), 255);
        assert_eq!(between([255, 0], 255), 0);
        assert_eq!(between([0, 255], 128), 128);
        assert_eq!(between([255, 0], 64), 191);
        assert_eq!(between([40, 200], 255), 200);
    }
}
