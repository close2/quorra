//! Decoding image `XObject`s into RGBA8 samples.
//!
//! Everything is normalised to straight-alpha RGBA8, so neither rasteriser backend needs
//! to know about PDF colour spaces or bit depths — the same reason colours are resolved
//! before they reach a backend.
//!
//! # Where the samples come from
//!
//! Two routes, and which one a stream takes is decided by the codec left on the end of
//! its filter chain:
//!
//! - No codec: the bytes *are* samples, and `unpack` reads them at the declared depth.
//! - `DCTDecode`, `JBIG2Decode`, `JPXDecode` and `CCITTFaxDecode`: [`pdf_sandbox::decode`],
//!   which by default decodes them in a confined worker process ([`pdf_sandbox::Isolation`];
//!   ADR 4910 moved the JPEG decoder there, `doc/questions/A1614`). The samples come back in the
//!   form the filter is defined to deliver — packed bits for JBIG2 and fax, a component's own
//!   precision for JPEG 2000, a JPEG frame through shared memory — and everything after that is
//!   the same code every other image goes through.
//!
//! # Two things about the JPEG 2000 route that are easy to get backwards
//!
//! ISO 32000-2 §7.4.9 inverts the usual relationship between an image dictionary and its
//! data. `/ColorSpace` is *optional*, and where it is absent the codestream's own colour
//! space governs; where it is present the codestream's is ignored. `/BitsPerComponent` is
//! ignored either way. A reader that treats the dictionary as authoritative for both, as it
//! is for every other filter, renders JPEG 2000 images in the wrong colours and cannot tell.
//!
//! **`/Decode` is the third entry and does *not* follow those two.** The clause's condition is
//! `/ColorSpace`'s **absence**, not the filter — its own sentence is quoted verbatim in
//! `decode_jpx`, where the entry is read. Where the dictionary states a colour space it
//! states the map into it as well, and dropping the array would turn a crawled catalogue cover's
//! `/Decode [1 0 1 0 1 0 1 0]` CMYK photograph into its own complement in silence (ADR 0468).
//!
//! An image this module cannot decode returns an error naming why, and the interpreter
//! reports it. Drawing a grey box in its place would be worse: the page would look
//! finished and be wrong.
//!
//! # The modules
//!
//! `dispatch` takes a stream to its route: `unpack` reads samples with no codec left, `dct` (with
//! `restart` and `cut`) decodes a `DCTDecode` frame, and `jbig2`, `ccitt` and `jpx` hand their
//! codecs to the sandbox. `space` holds the colour space and the `/Decode` map, `convert` the
//! conversion into the page's space. `mask`, `soft_mask`, `combine` and `device_scale` apply
//! §8.9.6's and §11.6.5.2's masks, and `cache` and `ahead` are what a page keeps of its images and
//! what it decodes before their `Do`. ADR 1912 is the split.

use pdf_render::{Image, SampleAlpha, SampleLayout};
use pdf_syntax::{Dictionary, Document, Stream};

use crate::colour::Conversion;

mod ahead;
mod cache;
mod ccitt;
mod combine;
mod convert;
mod dct;
mod device_scale;
mod dispatch;
mod jbig2;
mod jpx;
mod layout;
mod mask;
mod reduced;
mod soft_mask;
mod space;
#[cfg(test)]
mod tests;
mod unpack;
mod visible;

pub(crate) use ahead::{AHEAD_FLOOR, DecodesAhead};
pub use cache::{MaskCache, NamedStream, RasterCache, ShapeMasks, StreamIdentity};
pub use device_scale::SoftMaskAtDeviceScale;
use dispatch::decode_parts_in;
pub use dispatch::{FilterSamples, filter_samples};
pub use jpx::{JpxSamples, JpxSpace, ORDINARY_JPX_SAMPLES, jpx_drawn_specification, jpx_samples};
pub use mask::DRAWN_SHORT_OF_ITS_GRID;
pub use mask::{
    ccitt_bound_below_its_height, overrides_graphics_state_mask, short_of_its_grid, unapplied_mask,
};
pub(crate) use mask::{decode_reporting_frame, decode_stencil_reporting_frame};
pub use pdf_sandbox::jpeg::{BandedDecodes, banded_decodes};
pub(crate) use visible::{Seen, window as visible_window};

/// [`ImageError::Malformed`]'s detail for a stream whose bytes a filter this reader runs found not
/// to be in its format: the stream's own fault, which
/// [`crate::content::Unsupported::is_a_fault_of_the_images_own_bytes`] reads (ADR 3325).
pub const NOT_WHAT_ITS_FILTER_ADMITS: &str =
    "its stream's bytes are not what its own filter admits (§7.4), so no sample of it is drawn";
pub use soft_mask::unapplied_soft_mask;

/// Largest image this will decode, in samples.
///
/// 2^28 samples is a gigabyte of RGBA. Image dimensions come from the document, so an
/// unbounded allocation here is a denial of service with a two-line file.
const MAX_SAMPLES: u64 = 1 << 28;

/// Whether an image is decoded with nothing else of its page decoding beside it: the signal that
/// lets one `DCTDecode` frame with no restart interval divide its own decode across the pool
/// (`cut`, ADR 1481).
///
/// The cut's entropy pass is serial and pays for itself only where the pool would otherwise idle;
/// on a page whose other images ADR 1321 is already decoding ahead it was measured a loss. So the
/// one caller placed to know answers — [`RasterCache::parts`], which knows whether the page offered
/// its images to be decoded ahead and runs on the interpreter's own thread — and every other caller
/// says [`InFlight::AmongOthers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InFlight {
    /// No other image of the page is being decoded ahead, and this decode runs outside rayon's
    /// pool of two threads or more, whose threads would otherwise idle.
    Alone,
    /// Other decodes may be running beside it, or the caller cannot say.
    AmongOthers,
}

/// Why an image could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ImageError {
    /// The filter is an image codec this crate does not implement.
    #[error("{filter} is not implemented")]
    UnsupportedFilter {
        /// The filter name.
        filter: String,
    },
    /// The colour space is one this crate cannot convert.
    #[error("colour space {space} is not supported")]
    UnsupportedColourSpace {
        /// A description of the space.
        space: String,
    },
    /// The bit depth is one this crate does not unpack.
    #[error("{bits} bits per component is not supported")]
    UnsupportedDepth {
        /// The declared depth.
        bits: u32,
    },
    /// The image is larger than `MAX_SAMPLES`.
    #[error(
        "image of {samples} samples exceeds the limit of {MAX_SAMPLES}{}",
        not_reduced.map_or_else(String::new, |why| format!(", and is not drawn reduced: {why}"))
    )]
    TooLarge {
        /// How many samples were requested.
        samples: u64,
        /// Why the image is not drawn from the mean of each square of its samples instead, where
        /// it is a bilevel image that reduction was asked of and refused (ADRs 6669, 6734); `None`
        /// where no reduction applies to the route at all.
        not_reduced: Option<&'static str>,
    },
    /// The dictionary is missing something required, or the data is short.
    #[error("malformed image: {detail}")]
    Malformed {
        /// What was wrong.
        detail: String,
    },
    /// The image's stream was not decoded because this reader declined to, not because its bytes
    /// are wrong: a bound this reader sets was reached ([`pdf_syntax::FilterRefusal::TooLarge`],
    /// [`pdf_syntax::Cut`]), a filter in front of the codec is one it does not run, or the data is
    /// in another file, which ISO 32000-2 §7.3.8.1's `/F` names and the renderer has no file
    /// system to open.
    ///
    /// **Its own variant, because [`Self::Malformed`] is a statement about the file** and these
    /// are statements about this reader: ISO 32000-2 §7.4.1 has a filter "convert the information
    /// back to its original form", and a decode refused at a bound had more of that form to give
    /// (ADR 8029).
    #[error("its stream was not decoded: {why}")]
    NotDecoded {
        /// Which refusal, in words naming the filter or the bound.
        why: String,
    },
    /// A codec run under `pdf_sandbox`'s bounds was reached and did not decode the image: one in
    /// the sandbox, or `DCTDecode`'s, on a kept thread of this process (ADR 3289).
    ///
    /// Carries the sandbox's own words: the decoder refused the data, the worker stopped or ran
    /// out of time on it — the bounds a decode is run under — or its answer was not one.
    #[error("{detail}")]
    Sandboxed {
        /// What the sandbox reported.
        detail: String,
    },
    /// The worker that runs the codec could not be reached, so the image was never decoded.
    ///
    /// **Its own variant, because every sentence about the image would be false.** The worker
    /// was not found, would not start, or was built from another tree — `pdf_sandbox`'s
    /// `WorkerMissing`, `Spawn` and `WorkerMismatch` — and none of those is a budget the image
    /// exceeded or a refusal of its data. It is a deployment problem, and a caller that words
    /// what it could not do says so rather than blaming the image (ADR 2609).
    #[error("{detail}")]
    DecoderUnreachable {
        /// What the sandbox reported, which names the program and how to supply it.
        detail: String,
    },
}

impl From<pdf_sandbox::SandboxError> for ImageError {
    /// Keeps the one distinction `pdf_sandbox` makes that a caller acts on: a worker that was
    /// never reached, against everything a reached worker can answer.
    fn from(error: pdf_sandbox::SandboxError) -> Self {
        let detail = error.to_string();
        match error {
            pdf_sandbox::SandboxError::WorkerMissing { .. }
            | pdf_sandbox::SandboxError::Spawn(_)
            | pdf_sandbox::SandboxError::WorkerMismatch { .. } => {
                Self::DecoderUnreachable { detail }
            }
            _ => Self::Sandboxed { detail },
        }
    }
}

/// An image `XObject` decoded as far as a grid the *file* states can take it.
///
/// Two of the standard's rasters share a unit square without sharing a grid — §8.9.6.3's
/// explicit mask and §11.6.5.2's soft-mask image — and where their refinement is small enough
/// to build, `combine_on_the_finer_grid` builds it and the answer is one raster. Where it is
/// not, §10.7.4's answer is the device's own grid, and this carries the two parts to whoever
/// knows it.
/// Cloning one shares its samples rather than copying them — an [`Image`]'s data and a
/// [`SoftMaskAtDeviceScale`]'s are both behind an [`Arc`] — which is what makes [`RasterCache`]
/// able to answer a second `Do` with the first one's raster.
///
/// [`Arc`]: std::sync::Arc
#[derive(Debug, Clone)]
pub enum Picture {
    /// One raster, with every mask the dictionary states already in it.
    Complete(Image),
    /// The base raster, and the soft mask that belongs with it at device resolution.
    Masked {
        /// The image's own samples, on the grid the file states.
        base: Image,
        /// §11.6.5.2's mask, still packed.
        opacity: SoftMaskAtDeviceScale,
    },
}

/// Which of ISO 32000-2 §11.3.7.2's two quantities a decoded raster's alpha channel carries.
///
/// The vocabulary is [`pdf_render::SampleAlpha`], which the raster carries as a field; what
/// lives here is the *decision*, because this is where the masks are applied. Only two facts
/// fix it: whether the image is §8.9.6.2's stencil, and whether a soft mask was multiplied in.
///
/// An explicit or colour-key mask leaves the alpha shape, and §11.6.4.3 makes a soft mask
/// override either — "shall override any explicit or colour key mask" — so no shape mask is
/// ever multiplied in beside a soft one; and an unmasked image's alpha is 1.0 everywhere, so
/// under a soft mask the product is the mask alone. What is left carrying shape beside a soft
/// mask is a stencil, whose painted areas *are* its alpha, and that is the product.
fn sample_alpha(stencil: bool, soft_masked: bool) -> SampleAlpha {
    match (stencil, soft_masked) {
        (_, false) => SampleAlpha::Shape,
        (false, true) => SampleAlpha::Opacity,
        (true, true) => SampleAlpha::Both,
    }
}

/// What a decode delivers: the picture, and beside it what the filter said where it stopped
/// short of the grid.
///
/// The two travel together because they are answered together and remembered together:
/// [`RasterCache`] holds both, so a second `Do` of a damaged image says what the first said
/// (trap 5, `tests/image_reuse.rs`). The report is *in the value* rather than noted at decode
/// time for exactly that reason — a note made on the miss would be lost on the hit.
#[derive(Debug, Clone)]
pub struct Parts {
    /// The picture, in one raster or two.
    pub picture: Picture,
    /// The filter's own sentence where it stopped on damaged data before the grid was full,
    /// worded for the report, or `None` where it reached the grid or stopped where the clause
    /// lets it. The rows it did deliver are in [`Self::picture`]; the rest are blank.
    ///
    /// Only `CCITTFaxDecode` produces one today — §7.4.6 forbids the filter any "error
    /// correction or resynchronization", so the rows before the damage are exactly the
    /// filter's output (ADR 0794). It is a report beside the drawing and not a refusal, which
    /// is the pair `doc/HANDOVER.md` sets: suppressing the drawing throws away the scan lines
    /// the file carries, and suppressing the report makes a page whose lower half this program
    /// left blank indistinguishable from one the producer left blank.
    ///
    /// A bilevel image past the sample budget, drawn from the mean of each square of its samples
    /// rather than from its own grid, says so here too, ahead of any sentence of its filter's: the
    /// picture is then coarser than the one the file describes, which is this program's choice
    /// and is never made silently (ADR 6669).
    pub shortfall: Option<String>,
    /// The sentence for a `DCTDecode` frame whose dimensions the dictionary contradicts, or
    /// `None` where they agree or the codec is another one; `image::mask::contradicted_frame` has
    /// the reading. Carried with the raster for [`Self::shortfall`]'s reason: the decode is the
    /// walk that reads the frame header, and a `Do` answered from the cache says it too.
    pub contradiction: Option<String>,
    /// The rows of the grid the dictionary states, where [`Self::picture`] holds fewer: samples
    /// behind no codec whose stream stopped short are built over the rows the data reaches into
    /// and no further (ISO 32000-2 §7.3.8.2, ADR 5877), and the rest of the grid is unpainted.
    /// `None` where the picture covers the grid it states, which is every picture paired with a
    /// mask: such a raster is completed to its rows before the pairing.
    ///
    /// The picture then covers the top `rows ÷ stated_height` of the unit square, where §8.9.5.1
    /// puts an image's first rows; [`Self::placement`] is the transform that puts it there.
    pub stated_height: Option<u32>,
    /// Where on the unit square [`Self::picture`] lies, where it is the window of a `DCTDecode`
    /// frame the page's boundary shows rather than the whole frame: the decode kept those samples
    /// alone (ADR 6941), and [`Self::placement`] puts them where they lay. `None` for a picture of
    /// the whole image.
    pub within: Option<pdf_render::Transform>,
    /// What the codec's own colour had to say: a JPEG 2000 image's ICC profile that was not used
    /// (§7.4.9), which only the decode reads. Carried with the raster for [`Self::shortfall`]'s
    /// reason.
    pub told: Vec<crate::refusal::Told>,
    /// Whether the picture is a level of its codestream's resolution progression below the one it
    /// is drawn at, which only a first look at a page asks for (`crate::content::first_look`, ADR
    /// 10664).
    pub coarse: bool,
}

/// Which picture a decode is asked for (ADR 10664).
///
/// Every route but a first look's asks for [`Self::Whole`], and [`decode_parts`], which is what a
/// caller outside this crate has, asks for nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Detail {
    /// The picture as the page draws it.
    #[default]
    Whole,
    /// A coarser level of a JPEG 2000 picture whose own decode is slow, and the picture itself
    /// everywhere else.
    FirstLook,
}

impl Parts {
    /// The transform from the picture's own unit square to the image's, which a caller applies
    /// before the current transform; `None` where the picture fills the unit square.
    ///
    /// §8.9.5.1 maps an image's row `y` of `h` to the band from `1 − y÷h` down in image space, so a
    /// picture of the first `r` of `h` rows is the band from `1 − r÷h` to 1: scaled by `r÷h` in
    /// `y` and raised by `1 − r÷h`.
    #[must_use]
    pub fn placement(&self) -> Option<pdf_render::Transform> {
        if self.within.is_some() {
            return self.within;
        }
        let stated = self.stated_height?;
        let rows = match &self.picture {
            Picture::Complete(image) | Picture::Masked { base: image, .. } => image.height,
        };
        // A ratio of two grid sides, each at most `MAX_SAMPLES`, which an `f64` holds exactly;
        // the transform is `f32` like every other in a display list.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a ratio in (0, 1], which an f32 holds to its precision"
        )]
        let fraction = (f64::from(rows) / f64::from(stated.max(1))) as f32;
        Some(pdf_render::Transform::new(
            1.0,
            0.0,
            0.0,
            fraction,
            0.0,
            1.0 - fraction,
        ))
    }

    /// The picture completed to the grid it states, for a caller that maps one raster onto the
    /// whole unit square: the rows the stream never carried put back as unpainted rows.
    ///
    /// An unpainted sample is transparent black in four bytes, and a coverage of zero stands for
    /// those bytes, so a coverage raster is completed in its own layout. A grey one states every
    /// sample opaque and so cannot hold an unpainted one: it is completed as the four bytes a
    /// sample it stands for, the copy a layout without alpha costs a picture that needs one (ADR
    /// 6453).
    pub(crate) fn completed(self) -> Self {
        let Some(stated) = self.stated_height else {
            return self;
        };
        let complete = |image: Image| {
            let mut image = match image.layout {
                SampleLayout::Grey => Image {
                    data: std::sync::Arc::new(image.rgba_samples().into_owned()),
                    layout: SampleLayout::Rgba,
                    ..image
                },
                SampleLayout::Rgba | SampleLayout::Coverage { .. } => image,
            };
            std::sync::Arc::make_mut(&mut image.data).resize(
                (image.width as usize)
                    .saturating_mul(stated as usize)
                    .saturating_mul(image.layout.bytes_per_sample()),
                0,
            );
            image.height = stated;
            image
        };
        let picture = match self.picture {
            Picture::Complete(image) => Picture::Complete(complete(image)),
            Picture::Masked { base, opacity } => Picture::Masked {
                base: complete(base),
                opacity,
            },
        };
        Self {
            picture,
            stated_height: None,
            ..self
        }
    }
}

impl Picture {
    /// What a display list carries, with `over_base` given the graphics state's say first.
    ///
    /// The interpreter has one thing to add to an image's samples that the image dictionary
    /// knows nothing about: §10.5's transfer function, which belongs to the graphics state the
    /// image is drawn under rather than to the image. It is applied to the base raster here,
    /// **before** the mask is attached, which is the same order the eager route uses and is
    /// available to it for the same reason — a transfer maps colour components and a mask
    /// scales alpha, so neither can see the other's work.
    #[must_use]
    pub fn source(self, over_base: impl FnOnce(Image) -> Image) -> pdf_render::ImageSource {
        match self {
            Self::Complete(image) => pdf_render::ImageSource::Decoded(over_base(image)),
            Self::Masked { base, opacity } => {
                pdf_render::ImageSource::AtDeviceScale(opacity.over(over_base(base)))
            }
        }
    }
}

/// Confirms this *build* can reach the program that decodes §7.4.6, §7.4.7 and §7.4.9's images.
///
/// `CCITTFaxDecode`, `JBIG2Decode` and `JPXDecode` are decoded by [`pdf_sandbox`]'s separate
/// worker program, and a build without it decodes none of the three. Every other route through
/// this module is unaffected, which is what makes the shortfall hard to see: the page still
/// draws, the document still opens, and only the images those three filters carry are missing.
///
/// **This exists because a measurement cannot tell that shortfall from a result.** The
/// accessibility census reads nine of `issue5481.pdf`'s structure elements as having no place at
/// all when the worker is absent — §14.8.3.3 derives an element's rectangle from what its marked
/// content *drew*, and a `JPXDecode` image that was refused drew nothing — so the census's own
/// ratchet moved with the build rather than with the tree, and passed or failed accordingly
/// (ADR 0557, `doc/traps/instruments-and-reports.md` traps 10 and 16). A gate whose numbers
/// depend on a decoded image calls this before it measures; a host may call it to say at startup
/// what it would otherwise say one image at a time.
///
/// Nothing here is about *this* process's confinement, which is [`pdf_sandbox`]'s to report and
/// is not a reason to refuse: an unconfined worker decodes the same images.
///
/// # Errors
///
/// [`ImageError::DecoderUnreachable`], carrying the sandbox's own sentence — which names whether
/// the worker was missing, was built from another tree, or would not start — and
/// [`ImageError::Sandboxed`] for a worker that started and did not answer.
pub fn sandboxed_decoder() -> Result<(), ImageError> {
    pdf_sandbox::Sandbox::shared()
        .confinement()
        .map(|_confinement| ())
        .map_err(ImageError::from)
}

/// How many image decodes in this process the wall clock refused rather than their processor
/// budget: [`pdf_sandbox::wall_clock_refusals`], read where a gate already asks
/// [`sandboxed_decoder`].
///
/// **What a gate whose verdict depends on a decoded image reads before it judges.** Each such
/// refusal left an image undrawn because the machine's load decided it, so a run that counts one
/// measured the machine as well as the documents; the golden, the oracle and the corpus walks
/// refuse to judge such a run (ADR 3133, ADR 3149).
#[must_use]
pub fn wall_clock_refusals() -> u64 {
    pdf_sandbox::wall_clock_refusals()
}

/// Decodes an image `XObject` to one raster on the grid the file states.
///
/// `fill` is the current fill colour, used for a stencil mask, which paints the *current*
/// colour through its set bits rather than carrying colour of its own.
///
/// A mask [`decode_parts`] would have deferred is resolved here at the base image's **own**
/// grid, which is the finest one a caller that wants a single raster can be given without
/// knowing a device. Every caller of this wants exactly that: a thumbnail is a small picture by
/// construction (§12.3.4), and a stencil painted through a pattern becomes a soft mask whose
/// grid is the stencil's.
///
/// # Errors
///
/// See [`ImageError`].
pub fn decode(
    document: &Document,
    stream: &Stream,
    resources: &Dictionary,
    fill: pdf_render::Color,
    into: &Conversion,
) -> Result<Flattened, ImageError> {
    decode_reporting_frame(document, stream, resources, fill, into).map(|(flattened, _)| flattened)
}

/// [`decode`]'s answer: one raster, and what the filter said beside it.
///
/// The same pair as [`Parts`], with the mask put back into the raster. A caller that wants the
/// picture alone still has to take the sentence and say what it did with it, which is the point
/// of the pair not being two return values.
#[derive(Debug, Clone)]
pub struct Flattened {
    /// The raster, every mask the dictionary states already in it.
    pub image: Image,
    /// See [`Parts::shortfall`].
    pub shortfall: Option<String>,
}

/// Decodes an image `XObject`, leaving a mask the device must place where it is.
///
/// The route the content interpreter takes, because a display list is rasterised at a scale the
/// interpreter does not know. [`decode`] is the same work with the parts put back together.
///
/// `masks` is the caller's memo of masks already read; see [`MaskCache`] for what it is worth
/// and why the key is sound.
///
/// # Errors
///
/// See [`ImageError`].
pub fn decode_parts(
    document: &Document,
    stream: &Stream,
    resources: &Dictionary,
    fill: pdf_render::Color,
    into: &Conversion,
    masks: &mut MaskCache,
) -> Result<Parts, ImageError> {
    decode_parts_in(
        document,
        stream,
        (resources, fill, into),
        masks,
        (InFlight::AmongOthers, None, Detail::Whole),
    )
}
