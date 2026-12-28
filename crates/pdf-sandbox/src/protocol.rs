//! The wire format between the parent and the worker.
//!
//! Deliberately small. Every byte of this protocol is an interface a subverted worker can
//! push on, so there is one request shape, one response shape, and no negotiation: a field
//! that cannot be misinterpreted is a field that costs nothing to defend.
//!
//! Lengths are big-endian and fixed-width, sizes are checked against what they describe
//! before anything is allocated from them, and the parent validates the worker's answers as
//! carefully as the document's own numbers. The worker is the untrusted side of this
//! boundary — that is the entire point of it being on the other side.

use crate::lockdown::{Confinement, LandlockLevel, SystemCalls};
use crate::{Decoded, SandboxError};

/// Greeting bytes, changed whenever this format changes incompatibly.
///
/// A parent and a worker from different builds must not talk to each other, and the
/// cheapest place to find that out is the first thing either says. The version counts the
/// changes a peer from another build would misread: the greeting's byte saying whether the
/// system-call filter is in force (ADR 0194), a raster response's codestream grid beside the
/// raster's (ADR 0321), the greeting's [`BUILD`] (ADR 0458), `DCTDecode`'s request and answer
/// (ADR 4283), and the region a raster goes back in (ADR 4304).
const MAGIC: &[u8; 8] = b"PDFSBX06";

/// This build's identity, from `build.rs`: sixteen lowercase hex digits.
///
/// **The magic above proves the two processes speak the same wire format and cannot prove
/// they are the same build**, and the second is the question that was costing pages. A worker
/// built from an older tree answers every request this one asks, correctly for *its* decoders
/// — and a decoder's refusal from an older binary is word for word a decoder's refusal from
/// this one, so it reaches the page as the file's defect (ADR 0458).
///
/// Both ends of the pipe are this crate, so this constant is the same on both by
/// construction — unless the two binaries were built from different sources or different
/// locked dependencies, which is exactly the condition worth naming. `build.rs` says what
/// goes into it and what deliberately does not.
///
/// **Not a security control.** The worker is the untrusted side; a subverted one can send any
/// sixteen bytes. What this detects is a mistake, and a mistake nobody was detecting.
const BUILD: &str = env!("PDF_SANDBOX_BUILD");

/// Length of [`MAGIC`] on the wire.
///
/// Public to the crate because the parent reads it *before* the rest of the greeting: a
/// worker of an older format sends a shorter record, and asking for the whole of this one
/// first would wait out the deadline instead of naming the mismatch.
pub(crate) const MAGIC_LEN: usize = MAGIC.len();

/// Whether these bytes are this build's greeting bytes.
pub(crate) fn is_our_magic(bytes: &[u8]) -> bool {
    bytes == MAGIC
}

/// Length of [`BUILD`] on the wire.
const BUILD_LEN: usize = 16;

/// Length of the worker's greeting: the magic, the Landlock level, the address-space limit,
/// whether system calls are filtered, and the build identity.
pub(crate) const HANDSHAKE_LEN: usize = MAGIC_LEN + 1 + 8 + 1 + BUILD_LEN;

/// Length of a response header: the status byte and the payload length.
pub(crate) const RESPONSE_HEADER_LEN: usize = 1 + 4;

/// Length of a request header: the kind, the flags, two payload lengths, and the length of the
/// region sent beside the request, zero where none is (ADR 4304).
const REQUEST_HEADER_LEN: usize = 1 + 1 + 4 + 4 + 8;

/// The bit of a response's status saying that its bulk — a raster's samples, a bilevel image's
/// rows, an encode's JPEG — is in the region the request was sent with, and that the payload ends
/// with the bulk's length in eight bytes where the bulk would have been (ADR 4304).
const IN_REGION: u8 = 0x80;

/// Request kind: the `JBIG2Decode` filter.
const KIND_JBIG2: u8 = 1;
/// Request kind: the `JPXDecode` filter.
const KIND_JPX: u8 = 2;
/// Request kind: the `CCITTFaxDecode` filter.
const KIND_CCITT: u8 = 3;
/// Request kind: the `JPXDecode` filter at full resolution only; the auxiliary field is the
/// sample count allowed, eight big-endian bytes.
const KIND_JPX_WHOLE: u8 = 4;
/// Request kind: the one encode, samples to §7.4.8's `DCTDecode` data; the auxiliary field is
/// [`DctParameters`]'s ten bytes (ADR 2138).
const KIND_DCT: u8 = 5;
/// Request kind: the `DCTDecode` filter; the auxiliary field is Table 13's `/ColorTransform` as
/// the dictionary states it, eight big-endian bytes, or empty where it states none.
const KIND_JPEG: u8 = 6;
/// Request kind: the `JPXDecode` filter one resolution level below what [`KIND_JPX`] is answered.
const KIND_JPX_COARSER: u8 = 7;

/// Request flag: return palette indices rather than colours. `JPXDecode` only.
const FLAG_INDICES: u8 = 1 << 0;
/// Request flag: the frame's one luminance channel rather than its raster. `DCTDecode` only.
const FLAG_LUMINANCE: u8 = 1 << 1;
/// Request flag: the frame is decoded alone, so a process that may decode in bands may cut it
/// at the rows an entropy pass finds. `DCTDecode` only.
const FLAG_ALONE: u8 = 1 << 2;
/// Request flag: the worker keeps its mapping of the region sent beside this request after it
/// answers, for a later request to name with [`FLAG_HELD_REGION`] (ADR 4675). Any request.
const FLAG_KEEP_REGION: u8 = 1 << 6;
/// Request flag: no descriptor travels with this request, which names the region whose mapping the
/// worker kept, of exactly the stated length (ADR 4675). Any request.
const FLAG_HELD_REGION: u8 = 1 << 7;

/// How the region a request names reaches the worker (ADRs 4304, 4675).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Passed {
    /// Its descriptor travels beside the request, and the worker unmaps it once it has answered.
    Sent,
    /// Its descriptor travels beside the request, and the worker keeps its mapping afterwards.
    SentToKeep,
    /// No descriptor travels: the worker answers into the mapping it kept from an earlier request.
    Held,
}

/// Response status: the decoder refused, and the payload says why.
const STATUS_ERROR: u8 = 0;
/// Response status: one bit per pixel.
const STATUS_BILEVEL: u8 = 1;
/// Response status: eight bits per component.
const STATUS_RASTER: u8 = 2;
/// Response status: an encode's JPEG, the payload whole.
const STATUS_DCT: u8 = 3;
/// Response status: a `DCTDecode` frame's samples.
const STATUS_JPEG: u8 = 4;

/// An image to decode.
///
/// Not `#[non_exhaustive]`, deliberately. These types cross a crate boundary but not a
/// *release* boundary — everything that matches on them is in this workspace — and a new
/// filter should break every match that has to learn about it, which is exactly what
/// `non_exhaustive` would prevent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request<'a> {
    /// The `JBIG2Decode` filter (ISO 32000-2 §7.4.7).
    Jbig2 {
        /// The image `XObject`'s own stream: the segments for this page.
        data: &'a [u8],
        /// The `/JBIG2Globals` stream, or empty. Table 12.
        globals: &'a [u8],
        /// The side of the square of samples each delivered sample stands for: 1 for the
        /// filter's own grid, packed, and more for [`Bilevel::reduction`]'s mean of each square.
        reduction: u32,
    },
    /// The `JPXDecode` filter (ISO 32000-2 §7.4.9).
    Jpx {
        /// A JP2 file or a bare JPEG 2000 codestream.
        data: &'a [u8],
        /// Whether the samples are wanted as palette *indices* rather than as colours.
        ///
        /// A JP2 file may carry its own palette, which is the format's equivalent of an
        /// `Indexed` colour space. Normally that palette is applied here and direct colour
        /// comes out. But §7.4.9 says an image dictionary's `/ColorSpace` overrides the
        /// codestream's colour specifications entirely, so a dictionary declaring `Indexed`
        /// wants the raw indices and will do its own lookup — applying the codestream's
        /// palette first would feed a colour to a table expecting an index.
        ///
        /// Indices also come back unscaled. Every other sample is stretched to eight bits;
        /// an index stretched to eight bits is a different index.
        indices: bool,
    },
    /// The `JPXDecode` filter one resolution level below the one [`Request::Jpx`] is answered at, or
    /// not at all.
    ///
    /// §7.4.9 NOTE 3's "lower-resolution version", for a page shown while the picture itself is still
    /// being decoded (ADR 10664). Refused where the codestream has no such level, and where it is a
    /// palettised JP2, whose indices no reduced decode carries: a caller then asks for the picture.
    JpxCoarser {
        /// A JP2 file or a bare JPEG 2000 codestream.
        data: &'a [u8],
    },
    /// The `JPXDecode` filter at the codestream's full resolution, or not at all.
    ///
    /// [`Request::Jpx`] steps down the resolution progression where a codestream is over the
    /// worker's budget, which §7.4.9 NOTE 3 permits a viewer. A writer that must carry the
    /// image's own grid cannot use a reduced one, so it asks for this instead and states how
    /// many samples — pixels times channels — it allows. A worker holds that number to what its
    /// own address-space ceiling was sized for ([`crate::Sandbox::whole`], ADR 1333).
    JpxWhole {
        /// A JP2 file or a bare JPEG 2000 codestream.
        data: &'a [u8],
        /// As [`Request::Jpx`]'s.
        indices: bool,
        /// The most samples the decode may produce.
        samples: u64,
    },
    /// The `CCITTFaxDecode` filter (ISO 32000-2 §7.4.6).
    Ccitt {
        /// The encoded bit stream, after any filter that precedes this one in the chain.
        data: &'a [u8],
        /// Table 11's parameters, already resolved against their defaults by the caller.
        parameters: CcittParameters,
    },
    /// The one request that encodes: samples to the data of a `DCTDecode` stream (ISO 32000-2
    /// §7.4.8), answered as [`crate::Decoded::Dct`].
    ///
    /// Beside the decoders because what it is handed was decoded from an untrusted document, and
    /// the encoder's dependencies carry `unsafe` (ADR 2138). Asked only by a caller that was asked
    /// for a JPEG; nothing a document states sends one.
    Dct {
        /// Interleaved samples, one byte each, row by row: §7.4.8's "stream of image samples,
        /// each consisting of one, three, or four colour components", of which this encoder
        /// writes the first two.
        samples: &'a [u8],
        /// The grid, the components and the quality.
        parameters: DctParameters,
    },
    /// The `DCTDecode` filter (ISO 32000-2 §7.4.8), answered as [`crate::Decoded::Jpeg`].
    Jpeg {
        /// The JPEG codestream, after any filter that precedes this one in the chain.
        data: &'a [u8],
        /// Table 13's `/ColorTransform` as the filter's parameter dictionary states it, or `None`
        /// where it states none: the second of the three cases the table ranks, which the decoder
        /// ranks against the codestream's own Adobe marker.
        colour_transform: Option<i64>,
        /// What is wanted of the frame.
        output: JpegOutput,
        /// Whether the frame is decoded alone rather than beside the page's other images, which
        /// decides whether a process that decodes in bands also cuts a frame with no restart
        /// intervals at its rows (ADR 1481). The worker decodes whole and reads no more of it.
        alone: bool,
    },
}

/// What a [`Request::Jpeg`] asks of its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JpegOutput {
    /// The raster a `DCTDecode` image is drawn from: straight RGBA for one and three components,
    /// and four components left four.
    Raster,
    /// The one channel of a frame of one luminance component, for a soft mask; any other frame is
    /// refused, and the caller takes [`Self::Raster`] instead.
    Luminance,
}

/// A `DCTDecode` frame's samples, as [`crate::jpeg`] decoded them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jpeg {
    /// Straight-alpha RGBA8 for one and three components; four components stay four, with `k`
    /// in the fourth byte; for [`JpegOutput::Luminance`], one byte a pixel.
    pub samples: Vec<u8>,
    /// How many components the samples carry a pixel, which is what interprets
    /// [`Self::samples`]: one for a luminance plane alone.
    pub components: usize,
    /// How many components the frame header states: [`Self::components`] except for a grey
    /// frame, which is delivered as three equal channels and states one.
    pub stated_components: usize,
    /// The grid the *codestream* states, which is not always the dictionary's.
    pub grid: (u32, u32),
    /// The part of [`Self::grid`] that [`Self::samples`] holds, row by row, where the caller asked
    /// for a window and the frame holds it ([`crate::decode_keeping`]); `None` where the samples
    /// are the whole grid.
    pub window: Option<Window>,
}

/// A rectangle of a frame's samples, in whole samples from its top-left corner: what of a decoded
/// frame the parent keeps (ADR 6941).
///
/// Never sent to the worker. The worker decodes the whole frame, as every request asks, and the
/// parent copies these rows and columns out of its answer and no others, so a frame of which a
/// page shows a corner never reaches the parent's heap whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// The first column kept.
    pub left: u32,
    /// The first row kept.
    pub top: u32,
    /// How many columns are kept.
    pub width: u32,
    /// How many rows are kept.
    pub height: u32,
}

/// Where a [`Window`]'s rows lie in a frame's samples, in bytes: what [`Window::within`] checks
/// and the copy that keeps a window reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rows {
    /// The bytes of one row of the whole frame.
    pub stride: usize,
    /// The byte in each row where the window starts.
    pub from: usize,
    /// The bytes of each row the window keeps.
    pub length: usize,
    /// The first row kept.
    pub first: usize,
    /// How many rows are kept.
    pub count: usize,
}

impl Rows {
    /// The bytes the window holds.
    #[must_use]
    pub fn bytes(self) -> usize {
        self.length.saturating_mul(self.count)
    }
}

impl Window {
    /// Where this window's rows lie in `bulk` bytes of samples on `grid`, or `None` where the
    /// window is empty, reaches past the grid, or the bytes are not a whole number a sample.
    ///
    /// Checked on the parent's side, of the grid the answer was held to, before a byte is read:
    /// a window the frame does not hold is not kept, and the answer is taken whole (principle 3).
    #[must_use]
    pub fn within(self, grid: (u32, u32), bulk: usize) -> Option<Rows> {
        let (columns, lines) = (usize::try_from(grid.0).ok()?, usize::try_from(grid.1).ok()?);
        let pixels = columns.checked_mul(lines).filter(|pixels| *pixels > 0)?;
        let per_sample = bulk
            .is_multiple_of(pixels)
            .then(|| bulk.checked_div(pixels))
            .flatten()?;
        let left = usize::try_from(self.left).ok()?;
        let top = usize::try_from(self.top).ok()?;
        let width = usize::try_from(self.width).ok()?;
        let height = usize::try_from(self.height).ok()?;
        let fits = |start: usize, length: usize, side: usize| {
            length > 0 && start.checked_add(length).is_some_and(|end| end <= side)
        };
        (fits(left, width, columns) && fits(top, height, lines)).then_some(Rows {
            stride: columns.checked_mul(per_sample)?,
            from: left.checked_mul(per_sample)?,
            length: width.checked_mul(per_sample)?,
            first: top,
            count: height,
        })
    }
}

impl Jpeg {
    /// These samples cut to `window`, copied from the whole: the answer's own route where it was
    /// decoded in this process or framed on the pipe, which hold the whole frame already. A window
    /// the frame does not hold leaves the samples whole.
    #[must_use]
    pub fn kept(self, window: Window) -> Self {
        let Some(rows) = window.within(self.grid, self.samples.len()) else {
            return self;
        };
        let mut samples = Vec::with_capacity(rows.bytes());
        for row in self
            .samples
            .chunks_exact(rows.stride)
            .skip(rows.first)
            .take(rows.count)
        {
            // `within` placed `from + length` inside one row.
            if let Some(part) = row.get(rows.from..rows.from.saturating_add(rows.length)) {
                samples.extend_from_slice(part);
            }
        }
        Self {
            samples,
            window: Some(window),
            ..self
        }
    }
}

/// The colour components of the samples a [`Request::Dct`] encodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DctComponents {
    /// One component a sample, which §7.4.8's Table 13 never transforms.
    Gray,
    /// Three components a sample, red, green and blue, written as `YCbCr` with no Adobe marker —
    /// the pairing Table 13's default `ColorTransform` of 1 decodes back to RGB.
    Rgb,
}

/// What a [`Request::Dct`] encodes besides its samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DctParameters {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The components each sample holds.
    pub components: DctComponents,
    /// The encoder's quality, 1 to 100: the caller's statement, since §7.4.8 leaves "the
    /// information loss" to "several parameters" that "are entirely under the control of the
    /// encoder".
    pub quality: u8,
}

/// How many bytes [`DctParameters`] occupies on the wire.
const DCT_PARAMETERS_LEN: usize = 4 + 4 + 1 + 1;

impl DctParameters {
    /// The fixed-width encoding that travels in a request's auxiliary payload.
    fn encode(self) -> [u8; DCT_PARAMETERS_LEN] {
        let mut out = [0u8; DCT_PARAMETERS_LEN];
        let (width, rest) = out.split_at_mut(4);
        width.copy_from_slice(&self.width.to_be_bytes());
        let (height, rest) = rest.split_at_mut(4);
        height.copy_from_slice(&self.height.to_be_bytes());
        rest[0] = match self.components {
            DctComponents::Gray => 1,
            DctComponents::Rgb => 3,
        };
        rest[1] = self.quality;
        out
    }

    /// Reads the encoding above, or `None` if it is not one — a component count other than one
    /// or three included, since the pipe carries no invariants.
    fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != DCT_PARAMETERS_LEN {
            return None;
        }
        Some(Self {
            width: u32::from_be_bytes(bytes.get(0..4)?.try_into().ok()?),
            height: u32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?),
            components: match bytes.get(8)? {
                1 => DctComponents::Gray,
                3 => DctComponents::Rgb,
                _ => return None,
            },
            quality: *bytes.get(9)?,
        })
    }
}

/// ISO 32000-2 §7.4.6 Table 11's optional parameters, resolved.
///
/// Resolved, not raw: every field here has a value, because Table 11 gives every one of them
/// a default and the place that can read a `/DecodeParms` dictionary is the place that can
/// apply those defaults. What crosses the pipe is therefore a complete description of what to
/// decode, which is what lets the worker hold no opinion about PDF at all.
///
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the fields are Table 11's entries and the count is the standard's; a state \
              machine or two-variant enums would make the correspondence unreadable"
)]
pub struct CcittParameters {
    /// `/K`. Negative selects Group 4, zero Group 3 one-dimensional, positive Group 3 mixed.
    pub k: i32,
    /// `/Columns`, the width of the image in pixels. Table 11's default is 1728.
    pub columns: u32,
    /// How many of each line's samples are the image's: §8.9.5.1's `/Width`, which Table 11
    /// lets fall short of `/Columns` by the filter's byte padding.
    ///
    /// Read by a reduced decode only, whose squares stop at it so that no mean takes in a
    /// padding sample (ADR 6733); it is then the width [`Bilevel::width`] answers, and a zero
    /// or one past `columns` is refused by name. A packed decode delivers the filter's whole
    /// line and leaves the cropping to `pdf_model`, as it always has. The caller's to state,
    /// like [`Self::height`].
    pub width: u32,
    /// How many rows to decode: the bound, not the image.
    ///
    /// `/Rows` where Table 11 lets it bind — which is only where `/EndOfBlock` is false, since
    /// that entry "\[overrides] the Rows parameter" otherwise. Where it does not bind, the
    /// caller substitutes the image's height, because Table 11 says a zero or absent `/Rows`
    /// means "the image's height is not predetermined" and §8.9.5.1's `/Height` is the only
    /// other statement of it. `pdf_model::ccitt_rows` is that derivation; this field is never
    /// zero.
    ///
    /// It is **not** [`Self::height`]: with `/EndOfBlock` false and a `/Rows` below
    /// `/Height` the clause bounds the decode short of the image on purpose, and a worker told
    /// one number cannot both stop where the filter stops and fill the grid the image states.
    pub rows: u32,
    /// The image's extent in scan lines — §8.9.5.1's `/Height`, not Table 11's `/Rows`.
    ///
    /// What the packed raster is padded to and checked against, so that a decode the clause
    /// stopped early still delivers the grid the image dictionary describes.
    pub height: u32,
    /// `/EndOfLine`: whether end-of-line bit patterns are present. Default false.
    pub end_of_line: bool,
    /// `/EncodedByteAlign`: whether each encoded line begins on a byte boundary. Default
    /// false.
    pub encoded_byte_align: bool,
    /// `/EndOfBlock`: whether an end-of-block pattern terminates the data. Default true.
    pub end_of_block: bool,
    /// `/BlackIs1`: whether a 1 bit is black, "the reverse of the normal PDF syntactic
    /// convention for image data". Default false.
    pub black_is_1: bool,
    /// `/DamagedRowsBeforeError`: how many damaged rows the filter conceals before damage ends
    /// the decode. Default zero.
    ///
    /// Carried as the dictionary states it; Table 11's precondition — the entry "shall apply only
    /// if `EndOfLine` is true and K is non-negative" — is applied by `pdf_ccitt`, beside the
    /// concealment it governs (ADR 1349).
    pub damaged_rows_before_error: u32,
    /// The side of the square of samples each delivered sample stands for: 1 for the filter's
    /// own grid, packed, and more for [`Bilevel::reduction`]'s mean of each square. Not a Table
    /// 11 entry: the reader's answer to a grid past its budget (ADR 6669).
    pub reduction: u32,
}

impl Default for CcittParameters {
    /// Table 11's defaults, except for [`Self::rows`] and [`Self::height`], which are the
    /// caller's to state — see their documentation.
    fn default() -> Self {
        Self {
            k: 0,
            columns: 1728,
            width: 0,
            rows: 0,
            height: 0,
            end_of_line: false,
            encoded_byte_align: false,
            end_of_block: true,
            black_is_1: false,
            damaged_rows_before_error: 0,
            reduction: 1,
        }
    }
}

/// How many bytes [`CcittParameters`] occupies on the wire.
const CCITT_PARAMETERS_LEN: usize = 4 + 4 + 4 + 4 + 4 + 1 + 4 + 4;

/// Bit positions of the four booleans, in Table 11's order.
const CCITT_END_OF_LINE: u8 = 1 << 0;
const CCITT_ENCODED_BYTE_ALIGN: u8 = 1 << 1;
const CCITT_END_OF_BLOCK: u8 = 1 << 2;
const CCITT_BLACK_IS_1: u8 = 1 << 3;

impl CcittParameters {
    /// The fixed-width encoding that travels in a request's auxiliary payload.
    fn encode(self) -> [u8; CCITT_PARAMETERS_LEN] {
        let mut out = [0u8; CCITT_PARAMETERS_LEN];
        let (k, rest) = out.split_at_mut(4);
        k.copy_from_slice(&self.k.to_be_bytes());
        let (columns, rest) = rest.split_at_mut(4);
        columns.copy_from_slice(&self.columns.to_be_bytes());
        let (rows, rest) = rest.split_at_mut(4);
        rows.copy_from_slice(&self.rows.to_be_bytes());
        let (height, rest) = rest.split_at_mut(4);
        height.copy_from_slice(&self.height.to_be_bytes());
        let (damaged, rest) = rest.split_at_mut(4);
        damaged.copy_from_slice(&self.damaged_rows_before_error.to_be_bytes());
        let (flags, rest) = rest.split_at_mut(1);
        let (reduction, width) = rest.split_at_mut(4);
        reduction.copy_from_slice(&self.reduction.to_be_bytes());
        width.copy_from_slice(&self.width.to_be_bytes());
        for (set, bit) in [
            (self.end_of_line, CCITT_END_OF_LINE),
            (self.encoded_byte_align, CCITT_ENCODED_BYTE_ALIGN),
            (self.end_of_block, CCITT_END_OF_BLOCK),
            (self.black_is_1, CCITT_BLACK_IS_1),
        ] {
            if set {
                flags[0] |= bit;
            }
        }
        out
    }

    /// Reads the encoding above, or `None` if it is not one.
    ///
    /// Length-checked like every other field the worker receives: the pipe carries no
    /// invariants, and a short parameter block must be a refusal rather than a default.
    fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != CCITT_PARAMETERS_LEN {
            return None;
        }
        let k = i32::from_be_bytes(bytes.get(0..4)?.try_into().ok()?);
        let columns = u32::from_be_bytes(bytes.get(4..8)?.try_into().ok()?);
        let rows = u32::from_be_bytes(bytes.get(8..12)?.try_into().ok()?);
        let height = u32::from_be_bytes(bytes.get(12..16)?.try_into().ok()?);
        let damaged_rows_before_error = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
        let flags = *bytes.get(20)?;
        let reduction = u32::from_be_bytes(bytes.get(21..25)?.try_into().ok()?);
        let width = u32::from_be_bytes(bytes.get(25..29)?.try_into().ok()?);
        Some(Self {
            k,
            columns,
            width,
            rows,
            height,
            end_of_line: flags & CCITT_END_OF_LINE != 0,
            encoded_byte_align: flags & CCITT_ENCODED_BYTE_ALIGN != 0,
            end_of_block: flags & CCITT_END_OF_BLOCK != 0,
            black_is_1: flags & CCITT_BLACK_IS_1 != 0,
            damaged_rows_before_error,
            reduction,
        })
    }
}

/// A decoded bilevel image.
///
/// `rows` is packed one bit per pixel, most significant bit first, each row starting on a
/// byte boundary — the sample format ISO 32000-2 Table 87 says the `JBIG2Decode` filter
/// delivers, so it feeds the ordinary image path with no special case.
///
/// **The sense is PDF's, not JBIG2's.** ISO/IEC 14492 gives a set pixel the value 1 and
/// calls it black; `DeviceGray` gives 0 to black. The bits are therefore complemented while
/// they are packed, in the one place that knows it is implementing a PDF filter rather than
/// a JBIG2 decoder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilevel {
    /// Width in pixels: the filter's line, or where [`Self::reduction`] is above 1, the samples
    /// of each line the squares were taken over.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// How many of the rows, from the top, the filter delivered.
    ///
    /// `height` where it reached the whole grid, and fewer where it stopped before it — on
    /// Table 11's `/Rows`, on the end of its data, or on damage — with the rows past it padded
    /// to the grid by the worker. Never above `height`.
    pub delivered: u32,
    /// How many of the delivered rows are damaged rows the filter concealed, as §7.4.6 Table
    /// 11's `/DamagedRowsBeforeError` asks: each is the row above it or white rather than what
    /// the file coded. Zero for every filter but `CCITTFaxDecode`. Never above `delivered`.
    pub concealed: u32,
    /// The decoder's own sentence where it stopped on damaged data before `height`.
    ///
    /// `None` where it stopped for a reason ISO 32000-2 §7.4.6 Table 11 allows — an
    /// end-of-block pattern, `/Rows`, or the end of the data at a scan line's end — and where it
    /// reached the grid. Carried so that the rows it did deliver can be drawn and the shortfall
    /// said out loud in the same breath, which is what `pdf_model::image` does with it.
    pub stopped_by: Option<String>,
    /// The side of the square of the filter's samples each sample of [`Self::rows`] stands for.
    ///
    /// 1 where `rows` is the filter's own grid, packed. Above 1 where the request asked for a
    /// reduction (ADR 6669): `rows` then holds `ceil(width / reduction)` by
    /// `ceil(height / reduction)` samples of one byte each, row by row, each the share of the
    /// filter's samples in its square whose value is 1, scaled to 0–255 and rounded to nearest. A
    /// square at the right or bottom edge holds fewer samples, and its share is of those it holds.
    /// [`Self::height`], [`Self::delivered`] and [`Self::concealed`] count the filter's own grid
    /// whatever this is; [`Self::width`] counts its line packed, and the image's samples a line
    /// reduced, which a `CCITTFaxDecode` request states apart from its `/Columns`
    /// ([`CcittParameters::width`]).
    pub reduction: u32,
    /// Packed rows, `ceil(width / 8)` bytes each, or the reduced samples [`Self::reduction`]
    /// describes.
    pub rows: Vec<u8>,
}

impl Bilevel {
    /// The grid [`Self::rows`] holds: the filter's own where nothing was reduced, and
    /// `ceil(width / reduction)` by `ceil(height / reduction)` where it was.
    #[must_use]
    pub fn grid(&self) -> (u32, u32) {
        let reduction = self.reduction.max(1);
        (
            self.width.div_ceil(reduction),
            self.height.div_ceil(reduction),
        )
    }

    /// How many bytes [`Self::rows`] holds for its grid: packed rows at a reduction of 1, one
    /// byte a sample above it. `None` where the count passes `usize`.
    #[must_use]
    pub fn rows_bytes(&self) -> Option<usize> {
        let (width, height) = self.grid();
        let width = usize::try_from(width).ok()?;
        let row = if self.reduction > 1 {
            width
        } else {
            width.checked_add(7)? / 8
        };
        row.checked_mul(usize::try_from(height).ok()?)
    }
}

/// What a JPEG 2000 codestream says its samples mean.
///
/// This is the codestream's own answer, carried out of the sandbox unevaluated. Choosing
/// between it and an overriding `/ColorSpace` entry is §7.4.9's rule and belongs to the
/// crate that can read the image dictionary, not to the one that decoded the samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Colour {
    /// One component.
    Gray,
    /// Three components, sRGB.
    Rgb,
    /// Four components, subtractive.
    Cmyk,
    /// An embedded ICC profile.
    Icc(Vec<u8>),
    /// The codestream named a space this decoder does not recognise.
    ///
    /// §7.4.9 says to fall back on the channel count, which the caller has.
    Unknown,
}

/// A decoded continuous-tone image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    /// Width in pixels of the raster [`Self::data`] holds.
    pub width: u32,
    /// Height in pixels of the raster [`Self::data`] holds.
    pub height: u32,
    /// Width the codestream itself states, which a reduced decode does not change.
    ///
    /// A JPEG 2000 codestream over the decoder's budget is decoded at a reduced
    /// resolution level (§7.4.9 NOTE 3), so [`Self::width`] is then the level's grid
    /// rather than the image's. §7.4.9's conformance rule — "Width and Height shall match
    /// the corresponding width and height values in the JPEG 2000 data" — is about what
    /// the *data* says, so that statement travels beside the raster instead of being
    /// erased by the reduction. Equal to [`Self::width`] wherever nothing was reduced.
    pub stated_width: u32,
    /// Height the codestream itself states; see [`Self::stated_width`].
    pub stated_height: u32,
    /// Colour components per pixel, excluding opacity.
    pub components: u8,
    /// Whether an opacity channel follows the colour components in each pixel.
    pub has_opacity: bool,
    /// What the codestream says the colour components mean.
    pub colour: Colour,
    /// Bits per sample in [`Self::data`], from 1 to [`MAX_PRECISION`].
    ///
    /// Eight for every decoder here but one. ISO 32000-2 §7.4.9 leaves a JPEG 2000 image's
    /// depth to the processor — Table 87 says `/BitsPerComponent` "shall be ignored if
    /// present" and that "\[t]he bit depth is determined by the PDF processor in the process of
    /// decoding the JPEG 2000 image" — and what this processor determines is the codestream's
    /// own, because §8.9.6.4's ranges are integers in *that* domain and a narrowing here
    /// cannot be undone above. So a codestream of more than eight bits a component arrives at
    /// its own depth, and the eight-bit raster the page is drawn on is reached afterwards, by
    /// the `/Decode` map §8.9.5.2 puts between the two. ADR 1242. Only a writer's request
    /// ([`crate::Request::JpxWhole`]) is answered above sixteen bits (ADR 2470).
    pub precision: u8,
    /// Each channel's own depth, opacity last, where the channels' integers are not all at
    /// [`Self::precision`]; empty where they are.
    ///
    /// §7.4.9: "\[t]he colour components in an image may have different numbers of bits per
    /// sample". A writer that must carry every integer as the codestream states it
    /// ([`crate::Request::JpxWhole`]) is answered with each channel's own integers, and then
    /// channel `i` holds values of `depths[i]` bits in the field [`Self::precision`] sizes, which
    /// is the widest of them. A reader that draws is answered with one depth for every channel
    /// and leaves this empty (ADR 1371).
    pub depths: Vec<u8>,
    /// Interleaved samples at [`Self::precision`] bits each, opacity last where present.
    ///
    /// One byte per sample at eight bits or fewer, two big-endian bytes to sixteen, which is
    /// how a PDF image stream writes a sample of more than eight bits itself (§8.9.5.1), then three
    /// to twenty-four, four to thirty-two and five above that ([`Raster::field_bytes`]).
    pub data: Vec<u8>,
}

/// The deepest sample a [`Raster`] carries: ISO/IEC 15444-1 Table A.11's 38 bits, which ISO
/// 32000-2 §7.4.9 repeats — "bits per sample shall be between 1 to 38 inclusive".
///
/// Only a writer's request ([`crate::Request::JpxWhole`]) is answered past sixteen bits (ADR
/// 2470), and past twenty-four through the decoder's integer path: its drawing path carries a
/// sample in an `f32`, whose integers are exact to 2^24, and the integer path carries a reversible
/// component's integers in `i64` to the full 38 (ADR 6165) and reconstructs an irreversible one in
/// `f64` (ADR 7357).
pub const MAX_PRECISION: u8 = 38;

impl Raster {
    /// Bytes a sample of `precision` bits takes: one to eight bits, two to sixteen, three to
    /// twenty-four, four to thirty-two and five to [`MAX_PRECISION`].
    #[must_use]
    pub fn field_bytes(precision: u8) -> usize {
        match precision {
            0..=8 => 1,
            9..=16 => 2,
            17..=24 => 3,
            25..=32 => 4,
            _ => 5,
        }
    }

    /// Channels per pixel, opacity included.
    #[must_use]
    pub fn channels(&self) -> usize {
        usize::from(self.components).saturating_add(usize::from(self.has_opacity))
    }

    /// Bytes each sample of [`Self::data`] takes.
    #[must_use]
    pub fn bytes_per_sample(&self) -> usize {
        Self::field_bytes(self.precision)
    }

    /// The depth channel `channel`'s integers are at: its own where [`Self::depths`] states
    /// one, [`Self::precision`] otherwise.
    #[must_use]
    pub fn depth_of(&self, channel: usize) -> u8 {
        self.depths.get(channel).copied().unwrap_or(self.precision)
    }

    /// The largest value a sample can take at this precision.
    #[must_use]
    pub fn max_sample(&self) -> u64 {
        1u64.checked_shl(u32::from(self.precision))
            .unwrap_or(u64::MAX)
            .saturating_sub(1)
    }

    /// Sample `index` of [`Self::data`], counting channels across the whole raster.
    #[must_use]
    pub fn sample(&self, index: usize) -> Option<u64> {
        let width = self.bytes_per_sample();
        let at = index.checked_mul(width)?;
        let field = self.data.get(at..at.checked_add(width)?)?;
        Some(
            field
                .iter()
                .fold(0u64, |value, byte| (value << 8) | u64::from(*byte)),
        )
    }
}

/// Encodes the worker's greeting.
pub(crate) fn encode_handshake(confinement: Confinement) -> [u8; HANDSHAKE_LEN] {
    let mut greeting = [0u8; HANDSHAKE_LEN];
    let (magic, rest) = greeting.split_at_mut(8);
    magic.copy_from_slice(MAGIC);
    let (level, rest) = rest.split_at_mut(1);
    level[0] = match confinement.landlock {
        LandlockLevel::Enforced => 2,
        LandlockLevel::Partial => 1,
        LandlockLevel::Unavailable => 0,
    };
    let (limit, rest) = rest.split_at_mut(8);
    limit.copy_from_slice(&confinement.address_space_limit.to_be_bytes());
    let (filtered, build) = rest.split_at_mut(1);
    filtered[0] = confinement.system_calls.wire_byte();
    build.copy_from_slice(BUILD.as_bytes());
    greeting
}

/// Why a greeting was not one this parent can talk to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stranger {
    /// The bytes are not this protocol's greeting at all.
    ///
    /// Either the program on the other end is not the worker, or it is a worker whose wire
    /// format differs from this one's.
    Protocol,
    /// The protocol matches and the build does not.
    Build {
        /// What the worker called itself, as it sent it.
        theirs: String,
    },
}

/// This build's identity, for an error message that has to name both sides.
pub(crate) fn build_identity() -> &'static str {
    BUILD
}

/// Reads the worker's greeting.
///
/// # Errors
///
/// [`Stranger`], which separates "not this protocol" from "this protocol, another build" —
/// they need different sentences, because only one of the two is fixed by rebuilding.
pub(crate) fn parse_handshake(greeting: &[u8; HANDSHAKE_LEN]) -> Result<Confinement, Stranger> {
    let (magic, rest) = greeting.split_at(8);
    if magic != MAGIC {
        return Err(Stranger::Protocol);
    }
    let (level, rest) = rest.split_at(1);
    let landlock = match level.first() {
        Some(2) => LandlockLevel::Enforced,
        Some(1) => LandlockLevel::Partial,
        Some(0) => LandlockLevel::Unavailable,
        _ => return Err(Stranger::Protocol),
    };
    let (limit, rest) = rest.split_at(8);
    let Ok(bytes) = <[u8; 8]>::try_from(limit) else {
        return Err(Stranger::Protocol);
    };
    let (filtered, build) = rest.split_at(1);
    let Some(system_calls) = filtered
        .first()
        .copied()
        .and_then(SystemCalls::from_wire_byte)
    else {
        return Err(Stranger::Protocol);
    };
    // Checked after the fields above rather than beside the magic, so that a greeting which
    // is structurally wrong is reported as that rather than as a build disagreement.
    if build != BUILD.as_bytes() {
        return Err(Stranger::Build {
            theirs: String::from_utf8_lossy(build).into_owned(),
        });
    }
    Ok(Confinement {
        landlock,
        address_space_limit: u64::from_be_bytes(bytes),
        system_calls,
    })
}

/// Encodes a request.
pub(crate) fn encode_request(request: &Request<'_>) -> Vec<u8> {
    encode_request_beside(request, 0, Passed::Sent)
}

/// [`encode_request`] for a request naming a region of `region` bytes, `passed` as the flags say
/// (ADRs 4304, 4675).
pub(crate) fn encode_request_beside(request: &Request<'_>, region: u64, passed: Passed) -> Vec<u8> {
    // Outlive the borrow the match arm takes of them, which is why they are declared here.
    let encoded_parameters;
    let encoded_samples;
    let encoded_dct;
    let encoded_globals: Vec<u8>;
    let (kind, flags, primary, auxiliary) = match request {
        // The reduction first, as four bytes, and the globals after it, whatever their length.
        Request::Jbig2 {
            data,
            globals,
            reduction,
        } => {
            encoded_globals = [reduction.to_be_bytes().as_slice(), globals].concat();
            (KIND_JBIG2, 0, *data, encoded_globals.as_slice())
        }
        Request::Jpx { data, indices } => (
            KIND_JPX,
            if *indices { FLAG_INDICES } else { 0 },
            *data,
            [].as_slice(),
        ),
        Request::JpxCoarser { data } => (KIND_JPX_COARSER, 0, *data, [].as_slice()),
        Request::JpxWhole {
            data,
            indices,
            samples,
        } => {
            encoded_samples = samples.to_be_bytes();
            (
                KIND_JPX_WHOLE,
                if *indices { FLAG_INDICES } else { 0 },
                *data,
                encoded_samples.as_slice(),
            )
        }
        Request::Ccitt { data, parameters } => {
            encoded_parameters = parameters.encode();
            (KIND_CCITT, 0, *data, encoded_parameters.as_slice())
        }
        Request::Dct {
            samples,
            parameters,
        } => {
            encoded_dct = parameters.encode();
            (KIND_DCT, 0, *samples, encoded_dct.as_slice())
        }
        Request::Jpeg {
            data,
            colour_transform,
            output,
            alone,
        } => {
            encoded_samples = colour_transform.unwrap_or_default().to_be_bytes();
            let mut flags = 0;
            if *output == JpegOutput::Luminance {
                flags |= FLAG_LUMINANCE;
            }
            if *alone {
                flags |= FLAG_ALONE;
            }
            let stated = if colour_transform.is_some() {
                encoded_samples.as_slice()
            } else {
                [].as_slice()
            };
            (KIND_JPEG, flags, *data, stated)
        }
    };

    let mut out = Vec::with_capacity(
        REQUEST_HEADER_LEN
            .saturating_add(primary.len())
            .saturating_add(auxiliary.len()),
    );
    let passed = match passed {
        Passed::Sent => 0,
        Passed::SentToKeep => FLAG_KEEP_REGION,
        Passed::Held => FLAG_HELD_REGION,
    };
    out.push(kind);
    out.push(flags | passed);
    out.extend_from_slice(&length(primary));
    out.extend_from_slice(&length(auxiliary));
    out.extend_from_slice(&region.to_be_bytes());
    out.extend_from_slice(primary);
    out.extend_from_slice(auxiliary);
    out
}

/// A length as four big-endian bytes, saturating rather than wrapping.
fn length(bytes: &[u8]) -> [u8; 4] {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX).to_be_bytes()
}

/// Reads a request, on the worker's side.
///
/// Returns `None` at end of input, which is how the worker learns the parent is gone.
///
/// # Errors
///
/// Returns the read error, or a malformed-input error if the framing is wrong.
pub(crate) fn read_request(input: &mut impl std::io::Read) -> std::io::Result<Option<Wire>> {
    let mut header = [0u8; REQUEST_HEADER_LEN];
    match input.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }

    let kind = *header.first().unwrap_or(&0);
    let flags = header.get(1).copied().unwrap_or(0);
    let primary_len = read_u32(&header, 2)?;
    let auxiliary_len = read_u32(&header, 6)?;
    let region = header
        .get(10..18)
        .and_then(|slice| <[u8; 8]>::try_from(slice).ok())
        .map_or(0, u64::from_be_bytes);

    let mut primary = vec![0u8; primary_len];
    input.read_exact(&mut primary)?;
    let mut auxiliary = vec![0u8; auxiliary_len];
    input.read_exact(&mut auxiliary)?;
    Ok(Some(Wire {
        kind,
        flags,
        primary,
        auxiliary,
        region,
    }))
}

/// A request as it arrived, before it is known to name a filter this worker implements.
#[derive(Debug)]
pub(crate) struct Wire {
    /// Which filter, as [`KIND_JBIG2`], [`KIND_JPX`], [`KIND_JPX_WHOLE`] or [`KIND_CCITT`], or
    /// the one encode, [`KIND_DCT`].
    pub(crate) kind: u8,
    /// Per-filter flags, currently only [`FLAG_INDICES`].
    pub(crate) flags: u8,
    /// The image's own stream.
    pub(crate) primary: Vec<u8>,
    /// Whatever the filter needs beside its data: JBIG2's globals stream,
    /// `CCITTFaxDecode`'s parameter block, or an encode's [`DctParameters`].
    pub(crate) auxiliary: Vec<u8>,
    /// The length of the region the parent sent beside the request, or zero (ADR 4304).
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(
            dead_code,
            reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
        )
    )]
    pub(crate) region: u64,
}

impl Wire {
    /// How the request says its region reached the worker (ADR 4675).
    #[cfg_attr(
        all(not(target_os = "linux"), not(test)),
        expect(
            dead_code,
            reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
        )
    )]
    pub(crate) fn passed(&self) -> Passed {
        if self.flags & FLAG_HELD_REGION != 0 {
            Passed::Held
        } else if self.flags & FLAG_KEEP_REGION != 0 {
            Passed::SentToKeep
        } else {
            Passed::Sent
        }
    }
}

/// Reads a big-endian length from `at`.
fn read_u32(bytes: &[u8], at: usize) -> std::io::Result<usize> {
    let field = bytes
        .get(at..at.saturating_add(4))
        .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
        .ok_or_else(|| std::io::Error::other("truncated length"))?;
    usize::try_from(u32::from_be_bytes(field)).map_err(std::io::Error::other)
}

/// Turns a wire request into a typed one, on the worker's side.
pub(crate) fn typed_request(wire: &Wire) -> Option<Request<'_>> {
    match wire.kind {
        KIND_JBIG2 => Some(Request::Jbig2 {
            data: &wire.primary,
            globals: wire.auxiliary.get(4..)?,
            reduction: u32::from_be_bytes(wire.auxiliary.get(..4)?.try_into().ok()?),
        }),
        KIND_JPX => Some(Request::Jpx {
            data: &wire.primary,
            indices: wire.flags & FLAG_INDICES != 0,
        }),
        KIND_JPX_COARSER => Some(Request::JpxCoarser {
            data: &wire.primary,
        }),
        KIND_JPX_WHOLE => Some(Request::JpxWhole {
            data: &wire.primary,
            indices: wire.flags & FLAG_INDICES != 0,
            samples: u64::from_be_bytes(wire.auxiliary.as_slice().try_into().ok()?),
        }),
        KIND_CCITT => Some(Request::Ccitt {
            data: &wire.primary,
            parameters: CcittParameters::decode(&wire.auxiliary)?,
        }),
        KIND_DCT => Some(Request::Dct {
            samples: &wire.primary,
            parameters: DctParameters::decode(&wire.auxiliary)?,
        }),
        KIND_JPEG => Some(Request::Jpeg {
            data: &wire.primary,
            colour_transform: match wire.auxiliary.as_slice() {
                [] => None,
                stated => Some(i64::from_be_bytes(stated.try_into().ok()?)),
            },
            output: if wire.flags & FLAG_LUMINANCE == 0 {
                JpegOutput::Raster
            } else {
                JpegOutput::Luminance
            },
            alone: wire.flags & FLAG_ALONE != 0,
        }),
        _ => None,
    }
}

/// Encodes a successful decode, its bulk in the frame. A Linux worker writes through
/// [`encode_response_into`], which falls back to this framing where no region came.
#[cfg(any(test, not(target_os = "linux")))]
pub(crate) fn encode_response(decoded: &Decoded) -> Vec<u8> {
    let (status, mut head, bulk) = response_parts(decoded);
    head.extend_from_slice(bulk);
    frame(status, &head)
}

/// A successful decode framed, with the bulk written into `region` where it fits, and the frame then saying
/// so ([`IN_REGION`]); where it does not fit, or there is no region, the frame carries it.
///
/// The copy into the region is shared among the worker's threads in slices of a mebibyte: an
/// 80-megabyte raster is otherwise one core's memory bandwidth on the turn (ADR 4304).
#[cfg(target_os = "linux")]
pub(crate) fn encode_response_into(
    decoded: &Decoded,
    region: Option<&mut inherited_descriptors::shared_mapping::Writer>,
) -> Vec<u8> {
    use rayon::iter::{
        IndexedParallelIterator as _, IntoParallelIterator as _, ParallelIterator as _,
    };
    use rayon::slice::{ParallelSlice as _, ParallelSliceMut as _};

    const SLICE: usize = 1 << 20;
    let (status, mut head, bulk) = response_parts(decoded);
    let target = region.and_then(|region| region.region_mut(0, bulk.len()));
    let Some(target) = target else {
        head.extend_from_slice(bulk);
        return frame(status, &head);
    };
    target
        .par_chunks_mut(SLICE)
        .zip(bulk.par_chunks(SLICE).into_par_iter())
        .for_each(|(into, from)| into.copy_from_slice(from));
    head.extend_from_slice(&u64::try_from(bulk.len()).unwrap_or(u64::MAX).to_be_bytes());
    frame(status | IN_REGION, &head)
}

/// A successful decode framed whose bulk the decoder already wrote into the region, its first
/// `length` bytes, so that nothing is copied there (ADR 4561); `decoded`'s own bulk is empty and
/// only its head is read.
#[cfg(target_os = "linux")]
pub(crate) fn encode_written(decoded: &Decoded, length: usize) -> Vec<u8> {
    let (status, mut head, _) = response_parts(decoded);
    head.extend_from_slice(&u64::try_from(length).unwrap_or(u64::MAX).to_be_bytes());
    frame(status | IN_REGION, &head)
}

/// A response's status, the head of its payload, and its bulk: the one part of every answer that
/// grows with the image, which [`encode_response_into`] may send through a region.
fn response_parts(decoded: &Decoded) -> (u8, Vec<u8>, &[u8]) {
    match decoded {
        Decoded::Bilevel(bilevel) => {
            let stopped_by = bilevel.stopped_by.as_deref().unwrap_or("").as_bytes();
            let mut payload = Vec::with_capacity(stopped_by.len().saturating_add(32));
            payload.extend_from_slice(&bilevel.width.to_be_bytes());
            payload.extend_from_slice(&bilevel.height.to_be_bytes());
            payload.extend_from_slice(&bilevel.delivered.to_be_bytes());
            payload.extend_from_slice(&bilevel.concealed.to_be_bytes());
            payload.extend_from_slice(&bilevel.reduction.to_be_bytes());
            payload.extend_from_slice(&length(stopped_by));
            payload.extend_from_slice(stopped_by);
            (STATUS_BILEVEL, payload, bilevel.rows.as_slice())
        }
        Decoded::Raster(raster) => {
            let (tag, profile) = match &raster.colour {
                Colour::Gray => (0u8, [].as_slice()),
                Colour::Rgb => (1, [].as_slice()),
                Colour::Cmyk => (2, [].as_slice()),
                Colour::Icc(profile) => (3, profile.as_slice()),
                Colour::Unknown => (4, [].as_slice()),
            };
            let mut payload = Vec::with_capacity(
                profile
                    .len()
                    .saturating_add(raster.depths.len())
                    .saturating_add(32),
            );
            payload.extend_from_slice(&raster.width.to_be_bytes());
            payload.extend_from_slice(&raster.height.to_be_bytes());
            payload.extend_from_slice(&raster.stated_width.to_be_bytes());
            payload.extend_from_slice(&raster.stated_height.to_be_bytes());
            payload.push(raster.components);
            payload.push(u8::from(raster.has_opacity));
            payload.push(raster.precision);
            payload.push(tag);
            payload.extend_from_slice(&length(profile));
            payload.extend_from_slice(profile);
            // The per-channel depths, counted by one byte: zero, or one a channel.
            payload.push(u8::try_from(raster.depths.len()).unwrap_or(u8::MAX));
            payload.extend_from_slice(&raster.depths);
            (STATUS_RASTER, payload, raster.data.as_slice())
        }
        Decoded::Dct(jpeg) => (STATUS_DCT, Vec::with_capacity(8), jpeg.as_slice()),
        Decoded::Jpeg(jpeg) => {
            let mut payload = Vec::with_capacity(18);
            payload.extend_from_slice(&jpeg.grid.0.to_be_bytes());
            payload.extend_from_slice(&jpeg.grid.1.to_be_bytes());
            payload.push(u8::try_from(jpeg.components).unwrap_or(u8::MAX));
            payload.push(u8::try_from(jpeg.stated_components).unwrap_or(u8::MAX));
            (STATUS_JPEG, payload, jpeg.samples.as_slice())
        }
    }
}

/// Encodes a refusal.
pub(crate) fn encode_error(detail: &str) -> Vec<u8> {
    frame(STATUS_ERROR, detail.as_bytes())
}

/// Prefixes a payload with its status and length.
fn frame(status: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len().saturating_add(RESPONSE_HEADER_LEN));
    out.push(status);
    out.extend_from_slice(&length(payload));
    out.extend_from_slice(payload);
    out
}

/// What a response header announced.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResponseShape {
    status: u8,
    pub(crate) payload_len: usize,
    /// Whether the bulk is in the region sent with the request ([`IN_REGION`]).
    pub(crate) in_region: bool,
}

impl ResponseShape {
    /// Whether this is a `DCTDecode` answer's shape, read before its payload is.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(
            dead_code,
            reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
        )
    )]
    pub(crate) fn is_jpeg(self) -> bool {
        self.status == STATUS_JPEG
    }
}

/// Reads a response header, on the parent's side.
pub(crate) fn parse_response_header(header: [u8; RESPONSE_HEADER_LEN]) -> Option<ResponseShape> {
    let byte = *header.first()?;
    let in_region = byte & IN_REGION != 0;
    let status = byte & !IN_REGION;
    let known = if in_region {
        matches!(
            status,
            STATUS_BILEVEL | STATUS_RASTER | STATUS_DCT | STATUS_JPEG
        )
    } else {
        matches!(
            status,
            STATUS_ERROR | STATUS_BILEVEL | STATUS_RASTER | STATUS_DCT | STATUS_JPEG
        )
    };
    if !known {
        return None;
    }
    let bytes: [u8; 4] = header.get(1..5)?.try_into().ok()?;
    Some(ResponseShape {
        status,
        payload_len: usize::try_from(u32::from_be_bytes(bytes)).ok()?,
        in_region,
    })
}

/// A raster's colour, from the tag and the profile [`response_parts`] writes: a profile under
/// tag 3 alone, and no tag past 4, since anything else is a reply this build did not send (review
/// 2385's W08).
fn colour_of(tag: u8, profile: &[u8]) -> Result<Colour, SandboxError> {
    Ok(match (tag, profile.is_empty()) {
        (0, true) => Colour::Gray,
        (1, true) => Colour::Rgb,
        (2, true) => Colour::Cmyk,
        (3, _) => Colour::Icc(profile.to_vec()),
        (4, true) => Colour::Unknown,
        (tag, _) => {
            return Err(SandboxError::Malformed {
                detail: format!(
                    "a colour tag of {tag} with a profile of {} bytes",
                    profile.len()
                ),
            });
        }
    })
}

/// Reads a response payload, on the parent's side.
///
/// Every derived length is checked against the payload it describes. A worker claiming a
/// 4000×4000 image in eight bytes of samples gets a malformed-response error rather than a
/// buffer this process then reads past the end of — which is why the sizes are recomputed
/// here instead of being trusted.
pub(crate) fn parse_response(
    shape: ResponseShape,
    payload: &[u8],
) -> Result<Decoded, SandboxError> {
    parse_response_with(shape, payload, None)
}

/// Splits a payload whose bulk is in the region ([`IN_REGION`]) into its head and the bulk's
/// length, the eight bytes it ends with.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        dead_code,
        reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
    )
)]
pub(crate) fn region_length(payload: &[u8]) -> Result<(&[u8], u64), SandboxError> {
    let Some((head, length)) = payload.split_last_chunk::<8>() else {
        return Err(SandboxError::Malformed {
            detail: "an answer in the region ends before the length of its samples".to_owned(),
        });
    };
    Ok((head, u64::from_be_bytes(*length)))
}

/// The bulk of an answer: the bytes after its head, or the bytes the parent copied out of the
/// region where the answer was sent through one (ADR 4304). Both are checked by the same
/// arithmetic, so an answer through the region is held to exactly what the frame's would be.
enum Tail<'a> {
    Inline(&'a [u8]),
    Region(Vec<u8>),
}

impl<'a> Tail<'a> {
    /// `inline`, or `region` where one was given, in which case the frame must carry nothing after
    /// its head.
    fn of(inline: &'a [u8], region: Option<Vec<u8>>) -> Result<Self, SandboxError> {
        match region {
            None => Ok(Self::Inline(inline)),
            Some(bulk) if inline.is_empty() => Ok(Self::Region(bulk)),
            Some(_) => Err(SandboxError::Malformed {
                detail: format!(
                    "an answer in the region carries {} bytes after its head",
                    inline.len()
                ),
            }),
        }
    }

    fn len(&self) -> usize {
        match self {
            Self::Inline(bytes) => bytes.len(),
            Self::Region(bytes) => bytes.len(),
        }
    }

    fn into_vec(self) -> Vec<u8> {
        match self {
            Self::Inline(bytes) => bytes.to_vec(),
            Self::Region(bytes) => bytes,
        }
    }
}

/// [`parse_response`] for an answer whose bulk the parent has already copied out of the region,
/// `bulk`, or `None` where the frame carries it.
pub(crate) fn parse_response_with(
    shape: ResponseShape,
    payload: &[u8],
    bulk: Option<Vec<u8>>,
) -> Result<Decoded, SandboxError> {
    let malformed = |detail: String| SandboxError::Malformed { detail };

    match shape.status {
        // The worker's sentence, escaped and bounded: it reaches a person (review 2385's W02).
        STATUS_ERROR => Err(SandboxError::Undecodable {
            detail: crate::untrusted::sentence(payload, crate::untrusted::SENTENCE_BYTES),
        }),
        STATUS_BILEVEL => parse_bilevel(payload, bulk),
        STATUS_RASTER => {
            let (width, height, rest) = dimensions(payload)?;
            let (stated_width, stated_height, rest) = dimensions(rest)?;
            // The decode can only ever *reduce* a grid, so a statement smaller than the
            // raster is not one the worker's own code can produce — refused for the same
            // reason every other derived field is recomputed here.
            if stated_width < width || stated_height < height {
                return Err(malformed(format!(
                    "a {width}x{height} raster claims the codestream states \
                     {stated_width}x{stated_height}"
                )));
            }
            let components = *rest
                .first()
                .ok_or_else(|| malformed("no component count".to_owned()))?;
            // Read as only what `encode_response` writes there (review 2385's W08).
            let has_opacity = match rest.get(1) {
                Some(0) => false,
                Some(1) => true,
                other => return Err(malformed(format!("an opacity flag of {other:?}"))),
            };
            let precision = *rest
                .get(2)
                .ok_or_else(|| malformed("no precision".to_owned()))?;
            if !(1..=MAX_PRECISION).contains(&precision) {
                return Err(malformed(format!(
                    "a raster of {precision} bits a sample, which no decoder here produces"
                )));
            }
            let tag = *rest
                .get(3)
                .ok_or_else(|| malformed("no colour".to_owned()))?;
            let profile_len = rest
                .get(4..8)
                .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
                .map(u32::from_be_bytes)
                .and_then(|len| usize::try_from(len).ok())
                .ok_or_else(|| malformed("no profile length".to_owned()))?;
            let after_profile = 8usize
                .checked_add(profile_len)
                .ok_or_else(|| malformed("implausible profile".to_owned()))?;
            let profile = rest
                .get(8..after_profile)
                .ok_or_else(|| malformed("truncated profile".to_owned()))?;
            let colour = colour_of(tag, profile)?;
            let channels = usize::from(components).saturating_add(usize::from(has_opacity));
            let (depths, after_depths) = channel_depths(rest, after_profile, channels, precision)?;
            let samples = Tail::of(
                rest.get(after_depths..)
                    .ok_or_else(|| malformed("truncated samples".to_owned()))?,
                bulk,
            )?;

            let per_sample = Raster::field_bytes(precision);
            let expected = usize::try_from(width)
                .ok()
                .zip(usize::try_from(height).ok())
                .and_then(|(width, height)| width.checked_mul(height))
                .and_then(|pixels| pixels.checked_mul(channels))
                .and_then(|samples| samples.checked_mul(per_sample))
                .ok_or_else(|| malformed("implausible size".to_owned()))?;
            if samples.len() != expected {
                return Err(malformed(format!(
                    "{width}x{height} in {channels} channels at {precision} bits needs \
                     {expected} bytes, got {}",
                    samples.len()
                )));
            }
            if components == 0 {
                return Err(malformed("no colour components".to_owned()));
            }
            Ok(Decoded::Raster(Raster {
                width,
                height,
                stated_width,
                stated_height,
                components,
                has_opacity,
                colour,
                precision,
                depths: depths.to_vec(),
                data: samples.into_vec(),
            }))
        }
        STATUS_DCT => parse_dct(payload, bulk),
        STATUS_JPEG => parse_jpeg(payload, bulk, None),
        _ => Err(malformed("unrecognised status".to_owned())),
    }
}

/// Reads an encode's answer: a JPEG from SOI to EOI.
fn parse_dct(payload: &[u8], bulk: Option<Vec<u8>>) -> Result<Decoded, SandboxError> {
    // ISO/IEC 10918-1 B.2.1: an image opens with SOI and closes with EOI. Anything else is
    // not an answer this worker's encoder writes, and it would be written into a file.
    let jpeg = Tail::of(payload, bulk)?.into_vec();
    if jpeg.len() < 4
        || jpeg.get(..2) != Some(&[0xFF, 0xD8][..])
        || jpeg.get(jpeg.len().saturating_sub(2)..) != Some(&[0xFF, 0xD9][..])
    {
        return Err(SandboxError::Malformed {
            detail: format!(
                "a {}-byte answer to an encode is not a JPEG from SOI to EOI",
                jpeg.len()
            ),
        });
    }
    Ok(Decoded::Dct(jpeg))
}

/// The grid and the component count a `DCTDecode` answer's head states, read before the parent
/// copies its bulk out of a region (audit 2466 B05); `None` where the head is too short for them.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        dead_code,
        reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
    )
)]
pub(crate) fn jpeg_head(head: &[u8]) -> Option<((u32, u32), usize)> {
    let width = u32::from_be_bytes(head.get(0..4)?.try_into().ok()?);
    let height = u32::from_be_bytes(head.get(4..8)?.try_into().ok()?);
    Some(((width, height), usize::from(*head.get(8)?)))
}

/// Reads a `DCTDecode` answer whose bulk the parent copied out of its region as `window` of the
/// frame alone ([`Window::within`] placed it there): [`parse_jpeg`], the samples held to the
/// window's grid rather than the frame's. A region's answer, which only Linux has.
#[cfg(target_os = "linux")]
pub(crate) fn parse_kept_jpeg(
    payload: &[u8],
    kept: Vec<u8>,
    window: Window,
) -> Result<Decoded, SandboxError> {
    parse_jpeg(payload, Some(kept), Some(window))
}

/// Reads a `DCTDecode` answer: the grid, the two component counts, and samples whose length is
/// the grid's at four bytes a pixel, or one for a luminance plane — anything else is not an
/// answer [`crate::jpeg`] gives. Where the samples are `window` of the grid, its grid is the one
/// they are held to.
fn parse_jpeg(
    payload: &[u8],
    bulk: Option<Vec<u8>>,
    window: Option<Window>,
) -> Result<Decoded, SandboxError> {
    let (width, height, rest) = dimensions(payload)?;
    let Some((&[components, stated_components], samples)) = rest.split_first_chunk::<2>() else {
        return Err(SandboxError::Malformed {
            detail: "a JPEG answer ends before its component counts".to_owned(),
        });
    };
    let samples = Tail::of(samples, bulk)?;
    let (columns, rows) = window.map_or((width, height), |kept| (kept.width, kept.height));
    let pixels = u64::from(columns).saturating_mul(u64::from(rows));
    let length = u64::try_from(samples.len()).ok();
    let sized =
        length == Some(pixels.saturating_mul(4)) || (components == 1 && length == Some(pixels));
    if !matches!(components, 1 | 3 | 4) || !matches!(stated_components, 1..=4) || !sized {
        return Err(SandboxError::Malformed {
            detail: format!(
                "a JPEG answer of {} bytes for a {width}x{height} frame of {components} components",
                samples.len()
            ),
        });
    }
    Ok(Decoded::Jpeg(Jpeg {
        samples: samples.into_vec(),
        components: usize::from(components),
        stated_components: usize::from(stated_components),
        grid: (width, height),
        window,
    }))
}

/// Reads a raster response's per-channel depths at `at`: a count of zero or `channels`, then
/// the depths, each within the field `precision` sizes and the widest of them `precision`
/// itself — anything else is not a raster the worker's own code produces. Answers the depths
/// and where the samples begin.
fn channel_depths(
    rest: &[u8],
    at: usize,
    channels: usize,
    precision: u8,
) -> Result<(&[u8], usize), SandboxError> {
    let malformed = |detail: String| SandboxError::Malformed { detail };
    let count = usize::from(
        *rest
            .get(at)
            .ok_or_else(|| malformed("no depth count".to_owned()))?,
    );
    let first = at.saturating_add(1);
    let end = first
        .checked_add(count)
        .ok_or_else(|| malformed("implausible depths".to_owned()))?;
    let depths = rest
        .get(first..end)
        .ok_or_else(|| malformed("truncated depths".to_owned()))?;
    if !depths.is_empty()
        && (depths.len() != channels
            || depths.iter().any(|depth| !(1..=precision).contains(depth))
            || depths.iter().max() != Some(&precision))
    {
        return Err(malformed(format!(
            "per-channel depths {depths:?} for {channels} channels at {precision} bits"
        )));
    }
    Ok((depths, end))
}

/// Reads a bilevel response's payload: the grid, the rows delivered and concealed, the sentence about the
/// rest, and the packed samples, each length checked against the one before it.
fn parse_bilevel(payload: &[u8], bulk: Option<Vec<u8>>) -> Result<Decoded, SandboxError> {
    let malformed = |detail: String| SandboxError::Malformed { detail };
    let (width, height, rest) = dimensions(payload)?;
    // The rows delivered and the sentence about the rest, ahead of the samples. Both
    // are recomputed against the grid rather than trusted, like every other derived
    // field here: a count above the height is a worker that cannot be this build's.
    let (delivered, rest) = dimensions_one(rest)?;
    if delivered > height {
        return Err(malformed(format!(
            "{delivered} rows delivered of a {height}-row image"
        )));
    }
    let (concealed, rest) = dimensions_one(rest)?;
    if concealed > delivered {
        return Err(malformed(format!(
            "{concealed} rows concealed of {delivered} delivered"
        )));
    }
    let (reduction, rest) = dimensions_one(rest)?;
    if reduction == 0 {
        return Err(malformed("a reduction of zero".to_owned()));
    }
    let stopped_by_len = rest
        .get(..4)
        .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
        .map(u32::from_be_bytes)
        .and_then(|len| usize::try_from(len).ok())
        .ok_or_else(|| malformed("no shortfall length".to_owned()))?;
    let after_stopped_by = 4usize
        .checked_add(stopped_by_len)
        .ok_or_else(|| malformed("implausible shortfall".to_owned()))?;
    let stopped_by = rest
        .get(4..after_stopped_by)
        .ok_or_else(|| malformed("truncated shortfall".to_owned()))?;
    let stopped_by = (!stopped_by.is_empty())
        .then(|| crate::untrusted::sentence(stopped_by, crate::untrusted::SENTENCE_BYTES));
    let rest = Tail::of(
        rest.get(after_stopped_by..)
            .ok_or_else(|| malformed("truncated samples".to_owned()))?,
        bulk,
    )?;
    let mut bilevel = Bilevel {
        width,
        height,
        delivered,
        concealed,
        stopped_by,
        reduction,
        rows: Vec::new(),
    };
    let expected = bilevel
        .rows_bytes()
        .ok_or_else(|| malformed("implausible size".to_owned()))?;
    if rest.len() != expected {
        return Err(malformed(format!(
            "{width}x{height} reduced by {reduction} needs {expected} bytes, got {}",
            rest.len()
        )));
    }
    bilevel.rows = rest.into_vec();
    Ok(Decoded::Bilevel(bilevel))
}

/// Splits one leading big-endian `u32` off a payload.
fn dimensions_one(payload: &[u8]) -> Result<(u32, &[u8]), SandboxError> {
    let (Some(value), Some(rest)) = (
        payload
            .get(..4)
            .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
            .map(u32::from_be_bytes),
        payload.get(4..),
    ) else {
        return Err(SandboxError::Malformed {
            detail: "truncated count".to_owned(),
        });
    };
    Ok((value, rest))
}

/// Splits the leading width and height off a payload.
fn dimensions(payload: &[u8]) -> Result<(u32, u32, &[u8]), SandboxError> {
    let read = |at: usize| {
        payload
            .get(at..at.saturating_add(4))
            .and_then(|slice| <[u8; 4]>::try_from(slice).ok())
            .map(u32::from_be_bytes)
    };
    let (Some(width), Some(height), Some(rest)) = (read(0), read(4), payload.get(8..)) else {
        return Err(SandboxError::Malformed {
            detail: "truncated dimensions".to_owned(),
        });
    };
    if width == 0 || height == 0 {
        return Err(SandboxError::Malformed {
            detail: format!("empty {width}x{height} image"),
        });
    }
    Ok((width, height, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 2385's W02: a worker's error sentence reaches the host escaped and bounded.
    #[test]
    fn a_worker_s_error_sentence_is_escaped_and_bounded() {
        let payload = b"bad\x1b]52;c;aGk=\x07 \xe2\x80\xae".to_vec();
        let shape = ResponseShape {
            status: STATUS_ERROR,
            payload_len: payload.len(),
            in_region: false,
        };
        match parse_response(shape, &payload) {
            Err(SandboxError::Undecodable { detail }) => {
                assert!(!detail.chars().any(crate::untrusted::escaped), "{detail:?}");
                assert_eq!(detail, "bad\\u{1b}]52;c;aGk=\\u{7} \\u{202e}");
            }
            other => panic!("an undecodable answer, not {other:?}"),
        }
        let long = vec![b'x'; 1 << 20];
        let shape = ResponseShape {
            status: STATUS_ERROR,
            payload_len: long.len(),
            in_region: false,
        };
        match parse_response(shape, &long) {
            Err(SandboxError::Undecodable { detail }) => {
                assert!(detail.len() <= crate::untrusted::SENTENCE_BYTES);
            }
            other => panic!("an undecodable answer, not {other:?}"),
        }
    }

    #[test]
    fn a_greeting_round_trips() {
        let windows = [false, true].into_iter().flat_map(|app_container| {
            [false, true].into_iter().flat_map(move |win32k_refused| {
                [false, true].into_iter().flat_map(move |restricted_token| {
                    [false, true].into_iter().map(move |sole_process| {
                        SystemCalls::Windows(crate::lockdown::WindowsLayers {
                            app_container,
                            win32k_refused,
                            restricted_token,
                            sole_process,
                        })
                    })
                })
            })
        });
        for system_calls in [
            SystemCalls::Filtered,
            SystemCalls::Seatbelt,
            SystemCalls::Unfiltered,
        ]
        .into_iter()
        .chain(windows)
        {
            let confinement = Confinement {
                landlock: LandlockLevel::Partial,
                address_space_limit: 1 << 30,
                system_calls,
            };
            let encoded = encode_handshake(confinement);
            assert_eq!(parse_handshake(&encoded), Ok(confinement));
        }
    }

    /// The byte a platform without seccomp sets, read back as the thing it means.
    ///
    /// Not decoration: a parent that could not tell an unconfined worker from a confined one
    /// would be exactly the failure the `compile_error!` this replaced was written against.
    #[test]
    fn an_unconfined_worker_is_legible_as_one() {
        let encoded = encode_handshake(Confinement::NONE);
        let parsed = parse_handshake(&encoded).expect("this protocol's own greeting");
        assert!(!parsed.is_enforced());
        assert!(parsed.shortfall().is_some());
    }

    #[test]
    fn a_greeting_from_another_program_is_rejected() {
        // What a program that ignored its arguments and printed something would send.
        let mut noise = [0u8; HANDSHAKE_LEN];
        noise[..8].copy_from_slice(b"usage: p");
        assert_eq!(parse_handshake(&noise), Err(Stranger::Protocol));
    }

    /// A worker of this protocol built from another tree, which is the case that was costing
    /// pages: it speaks perfectly and answers out of older decoders.
    ///
    /// The greeting is this build's with one hex digit of the identity changed, so nothing
    /// *but* the identity distinguishes it — which is what makes the assertion about the
    /// identity rather than about a malformed record.
    #[test]
    fn a_worker_from_another_build_is_named_as_one() {
        let mut greeting = encode_handshake(Confinement::NONE);
        let last = greeting.len().saturating_sub(1);
        greeting[last] = if greeting[last] == b'0' { b'1' } else { b'0' };
        let Err(Stranger::Build { theirs }) = parse_handshake(&greeting) else {
            panic!("a build identity that is not ours has to be reported as that");
        };
        assert_ne!(theirs, build_identity());
        assert_eq!(theirs.len(), BUILD_LEN);
    }

    /// The identity is a fixed-width field the greeting copies without parsing, so its width
    /// is a promise `build.rs` makes and this is where the promise is checked.
    #[test]
    fn the_build_identity_is_sixteen_hex_digits() {
        assert_eq!(build_identity().len(), BUILD_LEN);
        assert!(
            build_identity()
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
    }

    #[test]
    fn a_request_round_trips() {
        let request = Request::Jbig2 {
            data: b"segments",
            globals: b"globals",
            reduction: 3,
        };
        let encoded = encode_request(&request);
        let mut cursor = std::io::Cursor::new(encoded);
        let wire = read_request(&mut cursor).unwrap().unwrap();
        assert_eq!(
            typed_request(&wire),
            Some(Request::Jbig2 {
                data: b"segments",
                globals: b"globals",
                reduction: 3,
            })
        );
    }

    /// A full-resolution request carries its sample budget whole, and a budget field of the
    /// wrong length is no request at all rather than a budget of whatever fits.
    #[test]
    fn a_whole_resolution_request_round_trips_with_its_budget() {
        let request = Request::JpxWhole {
            data: b"codestream",
            indices: true,
            samples: (1 << 40) + 7,
        };
        let encoded = encode_request(&request);
        let mut cursor = std::io::Cursor::new(encoded);
        let wire = read_request(&mut cursor).unwrap().unwrap();
        assert_eq!(typed_request(&wire), Some(request));
        let short = Wire {
            kind: KIND_JPX_WHOLE,
            flags: 0,
            primary: b"codestream".to_vec(),
            auxiliary: vec![0; 7],
            region: 0,
        };
        assert_eq!(typed_request(&short), None);
    }

    #[test]
    fn end_of_input_is_not_an_error() {
        let mut empty = std::io::Cursor::new(Vec::new());
        assert!(read_request(&mut empty).unwrap().is_none());
    }

    #[test]
    fn a_bilevel_response_round_trips() {
        // Nine pixels wide, so a row is two bytes and the second holds one used bit.
        let decoded = Decoded::Bilevel(Bilevel {
            width: 9,
            height: 2,
            delivered: 2,
            concealed: 1,
            stopped_by: None,
            reduction: 1,
            rows: vec![0b1010_1010, 0b1000_0000, 0x00, 0x00],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert_eq!(parse_response(shape, payload).unwrap(), decoded);
    }

    #[test]
    fn a_bilevel_response_that_stopped_short_carries_its_sentence() {
        let decoded = Decoded::Bilevel(Bilevel {
            width: 9,
            height: 2,
            delivered: 1,
            concealed: 0,
            stopped_by: Some("CCITTFaxDecode: invalid CCITT code sequence".to_owned()),
            reduction: 1,
            rows: vec![0b1010_1010, 0b1000_0000, 0x00, 0x00],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert_eq!(parse_response(shape, payload).unwrap(), decoded);
    }

    #[test]
    fn a_bilevel_response_delivering_more_rows_than_its_height_is_malformed() {
        let decoded = Decoded::Bilevel(Bilevel {
            width: 9,
            height: 2,
            delivered: 3,
            concealed: 0,
            stopped_by: None,
            reduction: 1,
            rows: vec![0; 4],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(matches!(
            parse_response(shape, payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    #[test]
    fn a_raster_response_round_trips() {
        let decoded = Decoded::Raster(Raster {
            width: 2,
            height: 1,
            // Larger than the raster, as a reduced JPEG 2000 decode leaves it.
            stated_width: 8,
            stated_height: 4,
            components: 3,
            has_opacity: true,
            colour: Colour::Icc(vec![1, 2, 3]),
            precision: 8,
            depths: Vec::new(),
            data: vec![10, 20, 30, 40, 50, 60, 70, 80],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert_eq!(parse_response(shape, payload).unwrap(), decoded);
    }

    #[test]
    fn a_worker_cannot_claim_more_samples_than_it_sent() {
        // The check that matters: this is the shape of a response from a worker that has
        // been subverted, and the parent must refuse it rather than size a buffer from it.
        let mut payload = Vec::new();
        payload.extend_from_slice(&4000u32.to_be_bytes());
        payload.extend_from_slice(&4000u32.to_be_bytes());
        payload.extend_from_slice(&4000u32.to_be_bytes());
        payload.extend_from_slice(&4000u32.to_be_bytes());
        payload.extend_from_slice(&[3, 0, 8, 1]);
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&[0; 8]);
        let shape = ResponseShape {
            status: STATUS_RASTER,
            payload_len: payload.len(),
            in_region: false,
        };
        assert!(matches!(
            parse_response(shape, &payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    /// Review 2385's W08: a raster's colour tag and opacity flag are refused unless they are what
    /// [`encode_response`] writes: a tag from 0 to 4, a profile under tag 3 alone, a flag of 0 or 1.
    #[test]
    fn a_raster_reply_holds_only_what_its_encoder_writes() {
        // Offsets in the payload: four dimensions of four bytes, then the component count, the
        // opacity flag, the precision and the colour tag.
        const OPACITY: usize = 17;
        const TAG: usize = 19;

        let raster = |colour| {
            Decoded::Raster(Raster {
                width: 1,
                height: 1,
                stated_width: 1,
                stated_height: 1,
                components: 3,
                has_opacity: false,
                colour,
                precision: 8,
                depths: Vec::new(),
                data: vec![10, 20, 30],
            })
        };
        let altered = |colour, at: usize, value: u8| {
            let encoded = encode_response(&raster(colour));
            let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
            let shape = parse_response_header(header.try_into().unwrap()).unwrap();
            assert!(parse_response(shape, payload).is_ok(), "as written");
            let mut payload = payload.to_vec();
            payload[at] = value;
            parse_response(shape, &payload)
        };
        for (colour, at, value) in [
            (Colour::Rgb, TAG, 9),
            (Colour::Rgb, TAG, 5),
            (Colour::Rgb, OPACITY, 2),
            (Colour::Icc(vec![1, 2, 3]), TAG, 1),
            (Colour::Icc(vec![1, 2, 3]), TAG, 4),
        ] {
            let answer = altered(colour.clone(), at, value);
            assert!(
                matches!(answer, Err(SandboxError::Malformed { .. })),
                "{colour:?} with byte {at} set to {value}: {answer:?}"
            );
        }
    }

    /// A decode only ever reduces a grid, so a statement smaller than the raster is a lie.
    #[test]
    fn a_worker_cannot_state_a_grid_smaller_than_its_raster() {
        let decoded = Decoded::Raster(Raster {
            width: 2,
            height: 1,
            stated_width: 1,
            stated_height: 1,
            components: 3,
            has_opacity: true,
            colour: Colour::Rgb,
            precision: 8,
            depths: Vec::new(),
            data: vec![10, 20, 30, 40, 50, 60, 70, 80],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(matches!(
            parse_response(shape, payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    /// A raster of more than eight bits a sample carries two bytes each, and comes back whole.
    ///
    /// ISO 32000-2 Table 87 leaves a JPEG 2000 image's depth to the processor and this one
    /// takes the codestream's, so the wire carries the precision beside the samples and the
    /// parent sizes the payload from it. ADR 1242.
    #[test]
    fn a_raster_of_more_than_eight_bits_round_trips_at_its_own_precision() {
        let decoded = Decoded::Raster(Raster {
            width: 2,
            height: 1,
            stated_width: 2,
            stated_height: 1,
            components: 1,
            has_opacity: false,
            colour: Colour::Gray,
            precision: 12,
            depths: Vec::new(),
            data: vec![0x08, 0x00, 0x08, 0x01],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        let Ok(Decoded::Raster(raster)) = parse_response(shape, payload) else {
            panic!("a raster of twelve bits is still a raster");
        };
        assert_eq!(raster.precision, 12);
        assert_eq!(raster.bytes_per_sample(), 2);
        assert_eq!(raster.max_sample(), 4095);
        assert_eq!(raster.sample(0), Some(2048));
        assert_eq!(raster.sample(1), Some(2049));
        assert_eq!(raster.sample(2), None);
    }

    /// Channels at depths of their own come back with each depth beside the samples.
    ///
    /// §7.4.9: "[t]he colour components in an image may have different numbers of bits per
    /// sample", and a writer carrying them needs to know which integer is at which depth
    /// (ADR 1371).
    #[test]
    fn channels_at_depths_of_their_own_round_trip_with_their_depths() {
        let decoded = Decoded::Raster(Raster {
            width: 1,
            height: 1,
            stated_width: 1,
            stated_height: 1,
            components: 3,
            has_opacity: false,
            colour: Colour::Rgb,
            precision: 16,
            depths: vec![12, 16, 12],
            data: vec![0x0F, 0xFF, 0xFF, 0xFF, 0x00, 0x01],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        let Ok(Decoded::Raster(raster)) = parse_response(shape, payload) else {
            panic!("a raster of mixed depths is still a raster");
        };
        assert_eq!(raster, decoded_raster(decoded));
        assert_eq!(
            (raster.depth_of(0), raster.depth_of(1), raster.depth_of(2)),
            (12, 16, 12)
        );
    }

    /// The raster a [`Decoded`] holds.
    fn decoded_raster(decoded: Decoded) -> Raster {
        let Decoded::Raster(raster) = decoded else {
            panic!("a raster");
        };
        raster
    }

    /// A channel's depth wider than the field it is sent in is not one the worker produces.
    #[test]
    fn a_depth_wider_than_the_precision_is_refused() {
        let decoded = Decoded::Raster(Raster {
            width: 1,
            height: 1,
            stated_width: 1,
            stated_height: 1,
            components: 1,
            has_opacity: false,
            colour: Colour::Gray,
            precision: 8,
            depths: vec![12],
            data: vec![0x0F],
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(matches!(
            parse_response(shape, payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    /// The payload is sized from the precision, so an eight-byte one cannot be twelve bits.
    #[test]
    fn a_worker_cannot_send_eight_bit_samples_at_a_wider_precision() {
        let mut payload = Vec::new();
        for _ in 0..4 {
            payload.extend_from_slice(&2u32.to_be_bytes());
        }
        payload.extend_from_slice(&[1, 0, 12, 0]);
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&[0; 4]);
        let shape = ResponseShape {
            status: STATUS_RASTER,
            payload_len: payload.len(),
            in_region: false,
        };
        assert!(matches!(
            parse_response(shape, &payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    /// A precision no decoder here produces is refused rather than sized from.
    #[test]
    fn a_precision_outside_one_to_sixteen_is_refused() {
        let mut payload = Vec::new();
        for _ in 0..4 {
            payload.extend_from_slice(&1u32.to_be_bytes());
        }
        payload.extend_from_slice(&[1, 0, 32, 0]);
        payload.extend_from_slice(&0u32.to_be_bytes());
        payload.extend_from_slice(&[0; 4]);
        let shape = ResponseShape {
            status: STATUS_RASTER,
            payload_len: payload.len(),
            in_region: false,
        };
        assert!(matches!(
            parse_response(shape, &payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    #[test]
    fn a_refusal_arrives_as_its_own_error() {
        let encoded = encode_error("JBIG2: unknown segment type 42");
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        let Err(SandboxError::Undecodable { detail }) = parse_response(shape, payload) else {
            panic!("a refusal must not look like a decode");
        };
        assert_eq!(detail, "JBIG2: unknown segment type 42");
    }

    /// The encode's parameters cross whole, and a component count the encoder does not write is
    /// no request at all rather than a grey one.
    #[test]
    fn an_encode_request_round_trips_with_its_parameters() {
        let parameters = DctParameters {
            width: 640,
            height: 480,
            components: DctComponents::Rgb,
            quality: 80,
        };
        let request = Request::Dct {
            samples: b"rgbrgb",
            parameters,
        };
        let mut cursor = std::io::Cursor::new(encode_request(&request));
        let wire = read_request(&mut cursor).unwrap().unwrap();
        assert_eq!(typed_request(&wire), Some(request));

        let mut four = encode_request(&request);
        let components = REQUEST_HEADER_LEN + b"rgbrgb".len() + 8;
        four[components] = 4;
        let wire = read_request(&mut std::io::Cursor::new(four))
            .unwrap()
            .unwrap();
        assert_eq!(typed_request(&wire), None);
    }

    /// An encode's answer is written into a file, so one that is not a JPEG from SOI to EOI is a
    /// malformed response rather than bytes to carry.
    #[test]
    fn an_encode_answer_must_be_a_jpeg_from_soi_to_eoi() {
        let jpeg = vec![0xFF, 0xD8, 0x00, 0xFF, 0xD9];
        let encoded = encode_response(&Decoded::Dct(jpeg.clone()));
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert_eq!(parse_response(shape, payload).unwrap(), Decoded::Dct(jpeg));

        let encoded = encode_response(&Decoded::Dct(b"not a jpeg".to_vec()));
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(matches!(
            parse_response(shape, payload),
            Err(SandboxError::Malformed { .. })
        ));
    }

    /// An answer through the region parses to exactly what the same answer through the frame does,
    /// its head followed by the bulk's length (ADR 4304).
    #[test]
    #[cfg(target_os = "linux")]
    fn an_answer_through_the_region_is_the_answer_through_the_frame() {
        let decoded = Decoded::Jpeg(Jpeg {
            samples: (0..48u8).collect(),
            components: 3,
            stated_components: 3,
            grid: (4, 3),
            window: None,
        });
        let object =
            rustix::fs::memfd_create("test-region", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        rustix::fs::ftruncate(&object, 64).unwrap();
        let mut writer = inherited_descriptors::shared_mapping::Writer::map(
            std::os::fd::AsRawFd::as_raw_fd(&object),
            64,
        )
        .unwrap();
        let encoded = encode_response_into(&decoded, Some(&mut writer));
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(shape.in_region);
        let (head, bulk) = region_length(payload).unwrap();
        assert_eq!(bulk, 48);
        let samples = writer.region_mut(0, 48).unwrap().to_vec();
        assert_eq!(
            parse_response_with(shape, head, Some(samples)).unwrap(),
            decoded
        );
    }

    /// A bulk that does not fit the region goes in the frame, and the frame says so.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_bulk_past_its_region_goes_in_the_frame() {
        let decoded = Decoded::Jpeg(Jpeg {
            samples: vec![7; 48],
            components: 3,
            stated_components: 3,
            grid: (4, 3),
            window: None,
        });
        let object =
            rustix::fs::memfd_create("test-region", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
        rustix::fs::ftruncate(&object, 16).unwrap();
        let mut writer = inherited_descriptors::shared_mapping::Writer::map(
            std::os::fd::AsRawFd::as_raw_fd(&object),
            16,
        )
        .unwrap();
        let encoded = encode_response_into(&decoded, Some(&mut writer));
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(!shape.in_region);
        assert_eq!(parse_response(shape, payload).unwrap(), decoded);
    }

    /// An answer that carries its bulk in the frame and claims the region too is refused, and so is
    /// a refusal that claims the region: neither is an answer this worker writes.
    #[test]
    fn an_answer_in_both_places_is_refused() {
        let decoded = Decoded::Jpeg(Jpeg {
            samples: vec![7; 48],
            components: 3,
            stated_components: 3,
            grid: (4, 3),
            window: None,
        });
        let encoded = encode_response(&decoded);
        let (header, payload) = encoded.split_at(RESPONSE_HEADER_LEN);
        let shape = parse_response_header(header.try_into().unwrap()).unwrap();
        assert!(matches!(
            parse_response_with(shape, payload, Some(vec![7; 48])),
            Err(SandboxError::Malformed { .. })
        ));
        let mut refusal = encode_error("no");
        refusal[0] |= IN_REGION;
        assert!(
            parse_response_header(refusal[..RESPONSE_HEADER_LEN].try_into().unwrap()).is_none()
        );
    }

    /// A request states the length of its region and how the region was passed, and a worker reads
    /// both back with the request itself unchanged (ADR 4675).
    #[test]
    fn a_request_states_its_region() {
        let request = Request::Jpeg {
            data: b"codestream",
            colour_transform: None,
            output: JpegOutput::Raster,
            alone: true,
        };
        for passed in [Passed::Sent, Passed::SentToKeep, Passed::Held] {
            let encoded = encode_request_beside(&request, 4096, passed);
            let wire = read_request(&mut encoded.as_slice()).unwrap().unwrap();
            assert_eq!(wire.region, 4096);
            assert_eq!(wire.passed(), passed);
            assert_eq!(typed_request(&wire), Some(request));
        }
    }
}
