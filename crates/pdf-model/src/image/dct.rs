//! `DCTDecode` (ISO 32000-2 §7.4.8): a JPEG codestream decoded by [`pdf_sandbox::jpeg`], in this
//! process for now, and made the image's samples here.
//!
//! The frame's own markers decide what the dictionary cannot — the component count (ADR 0266),
//! the dimensions (ADR 0340), Table 13's colour transform and Adobe's marker, a `DNL` height — and
//! all of that is [`pdf_sandbox::jpeg`]'s, where the codec is. What stays here is what the
//! dictionary decides: the colour key, the matte and the colour space (ADR 4283).

use std::sync::Arc;

use pdf_render::SampleLayout;
use pdf_sandbox::{JpegOutput, SandboxError};
use pdf_syntax::ImageStream;

use super::convert::convert_channels;
use super::dispatch::{SamplesOnGrid, matte_through_unpack};
use super::layout;
use super::space::{Dictionaries, colour_space};
use super::unpack::Painting;
use super::{ImageError, InFlight, MAX_SAMPLES};

/// What a `DCTDecode` codestream answered with: the frame's samples, its component counts and the
/// grid the codestream states.
pub(super) type DecodedJpeg = pdf_sandbox::Jpeg;

/// Decodes a `DCTDecode` image: §7.4.8's frame, converted from the space its dictionary names.
///
/// One of `samples_of`'s five routes, split out for the same reason the other four are: what a
/// route does with the bytes is its own, and everything around it is about masks.
pub(super) fn decode_dct(
    at: Dictionaries,
    source: &ImageStream,
    grid: (u32, u32),
    painting: Painting,
    in_flight: InFlight,
) -> Result<SamplesOnGrid, ImageError> {
    if let Some(samples) = grey_frame(at, source, painting, in_flight) {
        return Ok(samples);
    }
    let frame = dct_frame(at, source, (in_flight, painting.window))?;
    samples_of_frame(at, frame, grid, painting)
}

/// A `DCTDecode` frame of one component written as [`SampleLayout::Grey`], the codec asked for its
/// one channel rather than for the four-byte raster [`samples_of_frame`] converts — or `None` where
/// the image is not held so, and [`decode_dct`] takes the four-byte route as before.
///
/// **The same pixels as that route, by construction.** It asks the decoder for the frame's
/// luminance written to the three colour channels of each pixel and opaque (`JpegOutput::Raster`
/// for a frame of one component), and [`convert_channels`] maps each pixel by itself. So that
/// function is run here over one pixel of each of the 256 levels, and the image is held one byte a
/// sample only where every answer is a grey and opaque ([`layout::neutral_levels`]); each sample is
/// then the level its luminance answers, which [`SampleLayout::grey_sample`] expands to exactly the
/// pixel the four-byte route writes. The luminance is the bytes that route reads
/// (`JpegOutput::Luminance`, which `soft_mask::grey_plane_of_frame` already asks for a mask and
/// holds to the four-byte route's first channel).
///
/// The family is [`layout::grey_family`]'s, and nothing after the route may write the alpha
/// (`Painting::one_byte`); §8.9.6.4's colour key is compared on the frame's channels and §11.6.5.2's
/// `/Matte` inverted in them, so either keeps the four-byte route, as a stencil does.
///
/// A frame the decoder will not give as one channel — a frame of three components under a grey
/// space, which §7.4.8 does not let the dictionary state, or one it refuses outright — is decoded
/// again by the four-byte route, whose refusal is the image's as it always was: the cost of a
/// file that is malformed, paid once (ADR 6605).
fn grey_frame(
    at: Dictionaries,
    source: &ImageStream,
    painting: Painting,
    in_flight: InFlight,
) -> Option<SamplesOnGrid> {
    if !painting.one_byte
        || painting.is_mask
        || painting.colour_key.is_some()
        || painting.matte.is_some()
    {
        return None;
    }
    // not a repair: a space that does not read is the four-byte route's to word, as it was.
    let space = colour_space(at.document, at.dict, at.resources, painting.into).ok()?;
    if !layout::grey_family(&space) {
        return None;
    }
    let mut levels: Vec<u8> = (0..=u8::MAX)
        .flat_map(|level| [level, level, level, u8::MAX])
        .collect();
    // not a repair: a conversion that refuses is the four-byte route's to report, in its order.
    convert_channels(at, false, 3, &mut levels, painting.into).ok()?;
    let levels = layout::neutral_levels(levels.as_chunks::<4>().0)?;
    let decoded = jpeg_of(
        &source.data,
        colour_transform(at, source),
        JpegOutput::Luminance,
        (in_flight, painting.window),
    );
    // not a repair: a frame the decoder will not give as one channel takes the four-byte route,
    // which decodes and words it; no value is substituted.
    let mut frame = decoded.ok()?;
    if levels
        .iter()
        .enumerate()
        .any(|(value, &level)| usize::from(level) != value)
    {
        for sample in &mut frame.samples {
            // not a repair: `levels` holds one entry for each of a byte's 256 values.
            *sample = levels.get(usize::from(*sample)).copied().unwrap_or(*sample);
        }
    }
    let grid = frame
        .window
        .map_or(frame.grid, |window| (window.width, window.height));
    Some(SamplesOnGrid {
        samples: Arc::new(frame.samples),
        layout: SampleLayout::Grey,
        grid,
        opacity_included: false,
        stencil_opacity: None,
        shortfall: None,
        mask_in_alpha: false,
        window: frame.window,
        told: Vec::new(),
        coarse: false,
    })
}

/// §7.4.8 Table 13's `/ColorTransform`, as the image's `/DecodeParms` states it.
fn colour_transform(at: Dictionaries, source: &ImageStream) -> Option<i64> {
    source
        .parms
        .as_ref()
        .and_then(|parms| at.document.integer_key(parms, "ColorTransform"))
}

/// A `DCTDecode` image's frame, decoded by the codec and nothing more: what [`samples_of_frame`]
/// makes the image's samples of.
///
/// Apart from it because nothing in it reads the image's mask, so a `/Matte`'s mask can be decoded
/// beside it ([`decode_parts`], ADR 1481); the inversion that does read the mask is the next step's.
///
/// `window` is the part of the frame kept, where the page shows a part ([`Painting::window`]).
///
/// [`decode_parts`]: super::decode_parts
pub(super) fn dct_frame(
    at: Dictionaries,
    source: &ImageStream,
    (in_flight, window): (InFlight, Option<pdf_sandbox::Window>),
) -> Result<DecodedJpeg, ImageError> {
    // The codestream's grid rather than the dictionary's, on §7.4.8's own statement of
    // where a JPEG's dimensions live; [`decode_jpeg`] has the reading and says why the
    // two disagreeing costs no mark.
    //
    // Table 13's `/ColorTransform` is read out of the filter's own parameter dictionary
    // and nowhere else, because that is the one place both clauses mentioning it put a
    // filter's parameters — §7.4.1's "These optional parameters shall be specified by
    // the DecodeParms entry in the stream's dictionary", and this clause's own "the
    // parameter need not be present in the encoded data but shall be specified in the
    // filter parameter dictionary". ADR 1183.
    jpeg_of(
        &source.data,
        colour_transform(at, source),
        JpegOutput::Raster,
        (in_flight, window),
    )
}

/// [`decode_dct`]'s second step: the frame [`dct_frame`] decoded, made the image's samples under
/// what the dictionary says — §8.9.6.4's colour key, §11.6.5.2's inversion, the colour space.
pub(super) fn samples_of_frame(
    at: Dictionaries,
    frame: DecodedJpeg,
    (width, height): (u32, u32),
    painting: Painting,
) -> Result<SamplesOnGrid, ImageError> {
    let DecodedJpeg {
        samples,
        components,
        grid,
        window,
        ..
    } = frame;
    // A frame's samples arrive in the `Vec` `pdf_sandbox` decoded them into, and that buffer
    // becomes the image's samples as it is: every step below writes in place (ADR 6413).
    let mut rgba = Arc::new(samples);
    // §8.9.6.4's ranges cover "colour components before decoding", which for this
    // filter are the bytes just answered with; the conversion below replaces them, so
    // the test is taken here and its answer applied afterwards. It cannot be applied
    // here as well: [`convert_channels`] writes the alpha byte of a four-component
    // frame, where it carries `k` until then, and would paint the sample back in.
    let masked = painting
        .colour_key
        .map(|ranges| jpeg_colour_key(&rgba, ranges));
    // §11.6.5.2's inversion, before the colour conversion as the clause orders it, and
    // computed where every other route computes it (`matte_through_unpack`).
    let mut shortfall = None;
    let (matted, mask_in_alpha) = match painting.matte {
        Some(_) if !painting.is_mask => {
            match matte_through_unpack(
                at,
                &painting,
                (&mut rgba, components),
                grid,
                (width, height),
            )? {
                Ok(mask_in_alpha) => (true, mask_in_alpha),
                Err(sentence) => {
                    shortfall = Some(sentence);
                    (false, false)
                }
            }
        }
        _ => (false, false),
    };
    if !matted {
        convert_channels(
            at,
            painting.is_mask,
            components,
            Arc::make_mut(&mut rgba).as_mut_slice(),
            painting.into,
        )?;
    }
    if let Some(masked) = masked {
        // The same answer [`unpack`] gives a masked sample: its position, and no
        // opacity at all.
        for (pixel, covered) in Arc::make_mut(&mut rgba)
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(masked)
        {
            if covered {
                pixel.fill(0);
            }
        }
    }
    Ok(SamplesOnGrid {
        samples: rgba,
        grid: window.map_or(grid, |window| (window.width, window.height)),
        opacity_included: false,
        stencil_opacity: None,
        shortfall,
        mask_in_alpha,
        layout: SampleLayout::Rgba,
        window,
        told: Vec::new(),
        coarse: false,
    })
}

/// Which of a `DCTDecode` frame's pixels §8.9.6.4's ranges cover, one flag per pixel.
///
/// The clause's test is on "all of its colour components before decoding", and §8.9.5.1's
/// Table 87 says what this filter delivers those as:
///
/// > a CCITTFaxDecode or JBIG2Decode filter shall always deliver 1-bit samples, a
/// > RunLengthDecode or DCTDecode filter shall always deliver 8-bit samples
///
/// So the bytes [`decode_jpeg`] answers with are the values the ranges are stated in, and
/// nothing has to be un-decoded to compare them.
///
/// **A flag per pixel rather than an opacity cleared in place**, which is the one thing about
/// this that is not obvious: the answer is wanted before [`convert_channels`] replaces the
/// components and applied after it, because that conversion writes the fourth byte of a
/// four-component frame — where `k` lives until then — and would paint a masked sample back
/// in. The flags cost a quarter of what the raster beside them does.
///
/// `ranges` has one entry per component of the image's *colour space*, which
/// `colour_key_entry` checked against the array's length; the first that many bytes of a
/// pixel are the components [`convert_channels`] goes on to read, in each of the three
/// pairings of space and frame it converts. A longer `ranges` than a pixel has bytes belongs
/// to a space that conversion refuses outright, so the flags it produces are never applied.
fn jpeg_colour_key(rgba: &[u8], ranges: &[(u32, u32)]) -> Vec<bool> {
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| {
            ranges.iter().enumerate().all(|(component, (low, high))| {
                pixel.get(component).is_some_and(|sample| {
                    let raw = u32::from(*sample);
                    raw >= *low && raw <= *high
                })
            })
        })
        .collect()
}

/// Decodes a `DCTDecode` codestream in the confined worker ([`pdf_sandbox::decode`]), in bands
/// where the frame admits them, straight into a region the worker keeps (ADRs 4303, 4304, 4321,
/// 4503, 4561, 4673 to 4675).
///
/// **In the worker, as the owner chose** (`doc/questions/A1129`, option 2; principle 3: `zune-jpeg`
/// carries `unsafe`, and a document's bytes reach it only in the confined process). The route
/// switched once both rows of the page turn that `doc/questions/A1727` names measured inside their
/// bands through a pool of workers, so that a page's frames decode beside each other there as they
/// did in place (ADR 4910). The process-wide [`pdf_sandbox::Isolation`] decides as it does for every
/// other codec.
///
/// `stated` is Table 13's `/ColorTransform` as the filter's parameter dictionary writes it, and
/// the decoder ranks it against the codestream's own Adobe marker ([`pdf_sandbox::jpeg`] quotes
/// the table). `in_flight` says whether a process that decodes in bands may also cut the frame at
/// its rows.
///
/// # Errors
///
/// [`ImageError::TooLarge`] for a frame header stating more than [`MAX_SAMPLES`] pixels, before
/// any decoder is asked; [`ImageError::Malformed`] with the decoder's own sentence where it
/// refuses the codestream; and the sandbox's other refusals as [`ImageError::from`] words them.
pub(super) fn decode_jpeg(
    data: &Arc<[u8]>,
    stated: Option<i64>,
    in_flight: InFlight,
) -> Result<DecodedJpeg, ImageError> {
    jpeg_of(data, stated, JpegOutput::Raster, (in_flight, None))
}

/// [`decode_jpeg`] for either [`JpegOutput`].
///
/// `window` is the part of the frame to keep, where only a part is wanted
/// ([`pdf_sandbox::decode_keeping`], ADR 6941); the answer's own `window` says whether it was.
pub(super) fn jpeg_of(
    data: &Arc<[u8]>,
    stated: Option<i64>,
    output: JpegOutput,
    (in_flight, window): (InFlight, Option<pdf_sandbox::Window>),
) -> Result<DecodedJpeg, ImageError> {
    // The dictionary's grid passed [`MAX_SAMPLES`] in `decode_parts`; the codestream's has not,
    // and the samples are built on it. A frame deferring its height to a `DNL` states 0 here and
    // is held to the same bound by the decoder, which reads the segment.
    if let Some((width, lines)) = pdf_sandbox::jpeg::frame_header(data) {
        let samples = u64::from(width).saturating_mul(u64::from(lines));
        if samples > MAX_SAMPLES {
            return Err(ImageError::TooLarge {
                samples,
                not_reduced: None,
            });
        }
    }
    let request = pdf_sandbox::Request::Jpeg {
        data,
        colour_transform: stated,
        output,
        alone: in_flight == InFlight::Alone,
    };
    match pdf_sandbox::decode_keeping(&request, window) {
        Ok(pdf_sandbox::Decoded::Jpeg(jpeg)) => Ok(jpeg),
        Ok(
            pdf_sandbox::Decoded::Bilevel(_)
            | pdf_sandbox::Decoded::Raster(_)
            | pdf_sandbox::Decoded::Dct(_),
        ) => Err(ImageError::Malformed {
            detail: "a DCTDecode request was answered with another kind of image".to_owned(),
        }),
        // The decoder's refusal of the codestream is the image's defect; every other refusal is
        // the sandbox's to word.
        Err(SandboxError::Undecodable { detail }) => Err(ImageError::Malformed { detail }),
        Err(error) => Err(ImageError::from(error)),
    }
}
