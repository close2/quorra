//! The three image filters, as the worker implements them.
//!
//! This module is the only place in the tree where a JBIG2, JPEG 2000 or CCITT codestream is
//! looked at, and it runs after [`crate::lockdown::apply`] has taken away everything the
//! process could do with what it finds there.
//!
//! Its job is the *filter*, not the codec. `hayro-jbig2`, `hayro-jpeg2000` and `pdf-ccitt`
//! implement ITU-T T.88, T.800 and T.4/T.6; ISO 32000-2 §7.4.6, §7.4.7 and §7.4.9 say what a
//! PDF filter built on them delivers, and the difference between those two statements is what
//! is written here — the embedded segment organisation, the sense of a bilevel sample, the
//! eight-bit sample format, and the bounds.
//!
//! # Where the boundary of responsibility is
//!
//! Nothing here decides what a colour *means*. A JPEG 2000 codestream's own colour space
//! comes back out unevaluated, because §7.4.9 makes choosing between it and the image
//! dictionary's `/ColorSpace` a question about the PDF, and answering it needs the image
//! dictionary — which is on the other side of this boundary, deliberately.

use crate::protocol::{Bilevel, CcittParameters, Colour, Raster, Request};
use crate::{Decoded, SandboxError};

/// Decodes in this process, with no confinement.
///
/// The path [`crate::Isolation::InProcess`] selects. It is the same two functions the worker
/// calls, so the two settings cannot diverge in what they produce — only in what happens
/// when one of them goes wrong.
pub(crate) fn here(request: &Request<'_>) -> Result<Decoded, SandboxError> {
    let decoded = match request {
        Request::Jbig2 {
            data,
            globals,
            reduction,
        } => jbig2(data, globals, *reduction).map(Decoded::Bilevel),
        Request::Jpx { data, indices } => jpx(data, *indices).map(Decoded::Raster),
        Request::JpxCoarser { data } => jpx_coarser(data).map(Decoded::Raster),
        Request::JpxWhole {
            data,
            indices,
            samples,
        } => jpx_whole(data, *indices, *samples).map(Decoded::Raster),
        Request::Ccitt { data, parameters } => ccitt(data, *parameters).map(Decoded::Bilevel),
        Request::Dct {
            samples,
            parameters,
        } => crate::encode::dct(samples, *parameters).map(Decoded::Dct),
        Request::Jpeg {
            data,
            colour_transform,
            output,
            alone,
        } => crate::jpeg::answer(
            data,
            *colour_transform,
            *output,
            // This process may start threads, so a frame is decoded in bands where its own
            // markers admit them (ADRs 1433, 1481).
            if *alone {
                crate::jpeg::Bands::AtRestartsOrRows
            } else {
                crate::jpeg::Bands::AtRestarts
            },
            crate::jpeg::MAX_PIXELS.saturating_mul(4),
        )
        .map(Decoded::Jpeg),
    };
    decoded.map_err(|detail| SandboxError::Undecodable { detail })
}

/// Largest bilevel image this will produce, in pixels.
///
/// The same bound `pdf-model` applies to every other image, restated here because this
/// process must not depend on the caller having applied it: the request arrives over a
/// pipe, and a pipe carries no invariants. Crossing it is refused cheaply, before the
/// address-space limit has to end the process the expensive way.
///
/// A bilevel decoder holds about a byte per pixel, so 2^28 pixels is comfortably inside
/// [`crate::lockdown`]'s gigabyte.
const MAX_PIXELS: u64 = 1 << 28;

/// Largest bilevel grid this will decode where each delivered sample is the mean of a square of
/// them ([`Bilevel::reduction`], ADR 6669), in the filter's own pixels.
///
/// Four times [`MAX_PIXELS`], because what a reduced decode holds of the grid is one bit a pixel
/// at most: `CCITTFaxDecode` keeps one scan line, and `hayro-jbig2` the page's bitmap packed one
/// bit a pixel (128 MiB here) and, for a generic region as large as the page, the region's beside
/// it. With [`MAX_REDUCED_SAMPLES`]' answer and its copy onto the wire, that is half of
/// [`crate::lockdown`]'s gigabyte.
pub(crate) const MAX_REDUCED_PIXELS: u64 = 1 << 30;

/// Most samples a reduced bilevel decode delivers, one byte each: half the parent's answer limit
/// (`MAX_RESPONSE`, 2^28 bytes), so the answer and its head always fit in one response.
pub(crate) const MAX_REDUCED_SAMPLES: u64 = 1 << 27;

/// Refuses a bilevel grid this decoder is given no room for, by name: past [`MAX_PIXELS`] at a
/// reduction of 1, and past [`MAX_REDUCED_PIXELS`] or with more than [`MAX_REDUCED_SAMPLES`]
/// samples delivered above it. A reduction of zero is no square and is refused too: the pipe
/// carries no invariants. The decode is charged for the filter's `line` and the answer for the
/// `samples` of each line the squares are taken over, which a `CCITTFaxDecode` image's `/Width`
/// may make fewer (ADR 6733).
fn bilevel_admitted(
    filter: &str,
    (line, height): (u32, u32),
    samples: u32,
    reduction: u32,
) -> Result<(), String> {
    let pixels = u64::from(line).saturating_mul(u64::from(height));
    match reduction {
        0 => Err(format!("{filter}: a reduction of zero")),
        1 if pixels > MAX_PIXELS => Err(format!(
            "{filter}: {line}x{height} exceeds {MAX_PIXELS} pixels"
        )),
        1 => Ok(()),
        _ if pixels > MAX_REDUCED_PIXELS => Err(format!(
            "{filter}: {line}x{height} exceeds the {MAX_REDUCED_PIXELS} pixels a reduced decode \
             is given room for"
        )),
        _ => {
            let delivered = u64::from(samples.div_ceil(reduction))
                .saturating_mul(u64::from(height.div_ceil(reduction)));
            if delivered > MAX_REDUCED_SAMPLES {
                return Err(format!(
                    "{filter}: {samples}x{height} reduced by {reduction} is {delivered} samples, past \
                     the {MAX_REDUCED_SAMPLES} a reduced decode delivers"
                ));
            }
            Ok(())
        }
    }
}

/// Largest continuous-tone image this will produce, in *samples* — pixels times channels.
///
/// Samples rather than pixels, because a JPEG 2000 decoder's working set scales with both:
/// the decoder holds every component's coefficients as `f32` through the wavelet, the
/// synthesised samples as `f32` beside them, two more buffers for the transform itself, and
/// then an eight-bit interleaved copy.
///
/// **An estimate of roughly five bytes per sample and a bound of 2^27 is wrong by a factor of two
/// in the direction that matters** (ADR 0233) — the bound exists to refuse cheaply *before* the
/// address-space limit has to end the process the expensive way, and 2^27 admits an image that
/// ends it. Measured rather than estimated,
/// on codestreams built for the purpose and decoded through the same crate this worker uses:
///
/// | codestream | samples | peak address space | inside [`crate::lockdown`]'s gigabyte |
/// |---|---|---|---|
/// | 4096×4096, four channels | 2^26 | 600 MB | yes |
/// | 6690×6690, three channels | 2^27 + 50 572 | 1253 MB | **no — the allocation fails** |
///
/// So the cost is nine to thirteen bytes a sample rather than five, and 2^26 is the bound with
/// the measurement behind it: 600 MB leaves the rest of the gigabyte for the codestream, the
/// code-block buffers and the allocator's slack. No corpus codestream is between the two — the
/// largest that decodes is 2.4 million samples — so this narrows a bound nothing reaches rather
/// than refusing anything that was drawing.
///
/// This bound is *reached* by real files, and what happens then depends on the codec.
/// `issue19517.pdf` carries a 12608×16806 scan — 212 megapixels in four channels, 847 million
/// samples, ten gigabytes to decode at full resolution — for a page that will be drawn about
/// four megapixels. JPEG 2000 answers this itself: [`jpx`] steps down the codestream's own
/// resolution progression until the sample count fits, so that file decodes at 3152×4202
/// instead of being refused. Only a codestream that cannot get under the bound at any level
/// is refused.
pub(crate) const MAX_SAMPLES: u64 = 1 << 26;

/// The address space a worker is given for each sample a full-resolution decode may produce.
///
/// Derived rather than chosen: [`crate::lockdown`]'s gigabyte is the ceiling [`MAX_SAMPLES`] was
/// measured inside, so a worker started for a larger budget keeps the same ratio — sixteen bytes
/// a sample, against the nine to thirteen the measurement above found a decode to use.
pub(crate) const ADDRESS_SPACE_PER_SAMPLE: u64 = (1 << 30) / MAX_SAMPLES;

/// The address-space ceiling of a worker allowed `samples` at full resolution: the ratio above,
/// never below the ordinary decoder's gigabyte (ADR 1333).
pub(crate) fn address_space_for(samples: u64) -> u64 {
    samples
        .saturating_mul(ADDRESS_SPACE_PER_SAMPLE)
        .max(1 << 30)
}

/// How a JPEG 2000 decode keeps within its sample budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JpxBudget {
    /// Step down the resolution progression until [`MAX_SAMPLES`] admits the grid: the viewer's
    /// answer, which §7.4.9 NOTE 3 permits.
    StepDown,
    /// One resolution level below the one [`Self::StepDown`] settles on, or nothing: a first look at
    /// a picture whose own decode follows (ADR 10664).
    Coarser,
    /// The codestream's full resolution or nothing, within the stated number of samples: the
    /// answer of a writer that must carry the image's own grid (ADR 1333).
    Whole(u64),
}

/// Decodes a JBIG2 image, in the embedded organisation PDF requires.
///
/// ISO 32000-2 §7.4.7: the stream holds the segments for one page, the file header and the
/// end-of-page and end-of-file segments are absent, and page-0 segments live in a separate
/// `/JBIG2Globals` stream which several images may share.
///
/// # Errors
///
/// Returns a description of what the decoder refused, which the page reports verbatim.
pub(crate) fn jbig2(data: &[u8], globals: &[u8], reduction: u32) -> Result<Bilevel, String> {
    // A reduced decode holds the page's bitmap packed whatever it delivers, so its segments are
    // bounded by the grid it admits (ADR 6669).
    let room = if reduction > 1 {
        MAX_REDUCED_PIXELS
    } else {
        MAX_PIXELS
    };
    jbig2_within_budget(globals, room)?;
    jbig2_within_budget(data, room)?;
    let globals = (!globals.is_empty()).then_some(globals);
    let (image, short) = match hayro_jbig2::Image::new_embedded(data, globals) {
        Ok(image) => (image, None),
        Err(refused) => {
            // The segments each stream carries whole, and the bytes after them that begin no
            // other. See [`whole_segments`]: this runs only where the codec has already
            // refused the pair, so a shorter answer than the truth costs a stream that was
            // not going to decode anyway, and the retry either parses or the first refusal
            // stands. Table 12's globals take the same route because they are the same
            // organisation, and one badly delimited stream refuses both.
            let kept = up_to_the_last_whole_segment(data);
            let kept_globals = globals.map(up_to_the_last_whole_segment);
            let trimmed = kept.len() != data.len()
                || kept_globals.map(<[u8]>::len) != globals.map(<[u8]>::len);
            let retried = trimmed
                .then(|| hayro_jbig2::Image::new_embedded(kept, kept_globals).ok())
                .flatten();
            match retried {
                Some(image) => (
                    image,
                    shortfall_past_the_last_segment(
                        data.get(kept.len()..).unwrap_or_default(),
                        globals
                            .zip(kept_globals)
                            .and_then(|(whole, kept)| whole.get(kept.len()..))
                            .unwrap_or_default(),
                    ),
                ),
                None => return Err(format!("JBIG2: {refused}")),
            }
        }
    };

    let (width, height) = (image.width(), image.height());
    bilevel_admitted("JBIG2", (width, height), width, reduction)?;

    let mut rows = PackedRows::new("JBIG2", (width, height), width, reduction);
    if let Some(where_it_ends) = short.as_deref() {
        rows.note_damage(shortfall_sentence(where_it_ends));
    }
    // A decode that fails *after* the streams were trimmed says both things. The refusal a
    // whole segment produces is the more specific of the two and would otherwise replace the
    // fact that this stream does not finish, which is the first thing wrong with it.
    image
        .decode(&mut rows)
        .map_err(|error| match short.as_deref() {
            Some(where_it_ends) => format!("JBIG2: {error} — and {where_it_ends}"),
            None => format!("JBIG2: {error}"),
        })?;
    rows.finish()
}

/// `data` cut back to the last segment it finishes, or whole where it finishes none.
///
/// Nothing is trimmed to empty: a stream with no whole segment at all has nothing to retry
/// with, and leaving it as it is keeps the codec's own refusal as the one the page reports.
fn up_to_the_last_whole_segment(data: &[u8]) -> &[u8] {
    match whole_segments(data) {
        0 => data,
        whole => data.get(..whole).unwrap_or(data),
    }
}

/// Where the two streams end inside a segment, in words, or nothing where neither does.
///
/// ISO 32000-2 §7.3.8.1 states what a single end-of-line marker sitting past the last whole
/// segment is, and that it is not the stream's:
///
/// > There should be an end-of-line marker after the data and before endstream ; this marker
/// > shall not be included in the stream length.
///
/// So a `/Length` that counted it has handed this filter one or two bytes that are not data,
/// and nothing is missing from the picture. **This filter is the only place with the
/// evidence.** `pdf-syntax` trims the marker where it *recovers* a length by searching for the
/// keyword — the byte belongs to the delimiter there — but it cannot do so where the file
/// states a length that reaches it, because from the syntax alone that byte is indistinguishable
/// from a stream whose last sample happens to be a LINE FEED. ISO/IEC 14492 Annex D.3's
/// segments each state their own data length, so after the last whole one there is nothing else
/// the byte could be.
///
/// Anything longer is a segment the stream does not finish, and that is a report.
fn shortfall_past_the_last_segment(data_tail: &[u8], globals_tail: &[u8]) -> Option<String> {
    let said = |what: &str, tail: &[u8]| {
        (!tail.is_empty() && !matches!(tail, b"\n" | b"\r" | b"\r\n")).then(|| {
            format!(
                "{what} ends inside a segment, {} bytes after the last whole one",
                tail.len()
            )
        })
    };
    match (
        said("the stream", data_tail),
        said("its /JBIG2Globals", globals_tail),
    ) {
        (Some(stream), Some(globals)) => Some(format!("{stream}, and {globals}")),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    }
}

/// [`shortfall_past_the_last_segment`]'s phrase, worded for the page.
///
/// The page is drawn from the segments the streams do carry, and every pixel no region reached
/// shows the page's default pixel value — which ISO/IEC 14492 7.4.8.5 makes the page
/// information segment state, so this reader chooses no colour for it. That is the difference
/// from §7.4.6's damaged fax, whose undelivered scan lines are stated nowhere (ADR 0794).
fn shortfall_sentence(where_it_ends: &str) -> String {
    format!(
        "JBIG2: {where_it_ends}, which are not decoded. The page is drawn from the segments \
         the stream does carry, and every pixel no region reached shows the default pixel \
         value its page information segment states (ISO 32000-2 §7.4.7, ISO/IEC 14492 Annex \
         D.3 and 7.4.8.5)"
    )
}

/// How many of `data`'s bytes are whole segments of ISO/IEC 14492's sequential organisation.
///
/// ISO 32000-2 §7.4.7 requires exactly that organisation of a `JBIG2Decode` stream — "JBIG2
/// bit streams shall be represented in sequential organisation as defined in ISO/IEC
/// 14492:2019, D.1" — with no file header and no end-of-file segment, so the stream is a run
/// of segments, each a header (14492 7.2) stating its own data length followed by that many
/// bytes. This walks the headers only; nothing here interprets a segment's contents.
///
/// It returns the offset just past the last segment that is whole, which is the length of the
/// prefix a decoder can be given. Two headers it will not bound stop the walk where they
/// begin: one whose data length is `0xFFFFFFFF`, which 14492 7.2.7 allows only for an
/// immediate generic region and delimits by scanning its data for a terminating pattern, and
/// one this walk cannot finish reading. Stopping early is safe **because of where this is
/// called from** — only after the codec has refused the whole stream — so the worst it can do
/// is hand back a prefix that also fails to parse, and then the codec's own first refusal is
/// what the page reports.
fn whole_segments(data: &[u8]) -> usize {
    let mut at = 0usize;
    loop {
        let Some(end) = segment_end(data, at) else {
            return at;
        };
        at = end;
        if at >= data.len() {
            return data.len();
        }
    }
}

/// The offset just past the segment beginning at `from`, or `None` where it is not whole or its
/// length is 7.2.7's unknown one.
fn segment_end(data: &[u8], from: usize) -> Option<usize> {
    let header = segment_header(data, from)?;
    let length = header.length?;
    let end = header
        .data_start
        .checked_add(usize::try_from(length).ok()?)?;
    (end <= data.len()).then_some(end)
}

/// What [`segment_header`] reads of one segment header.
struct SegmentHeader {
    /// 7.2.2's segment number.
    number: u32,
    /// 7.2.3's segment type, the header flags' low six bits.
    kind: u8,
    /// Where the segment's data begins.
    data_start: usize,
    /// The data length, or `None` for 7.2.7's unknown length.
    length: Option<u32>,
}

/// The header of the segment beginning at `from`, or `None` where `data` does not finish it.
///
/// ISO/IEC 14492 7.2: the segment number (four bytes), the header flags — bit 6 widening the
/// page association to four bytes, the low six bits being the type — the referred-to segment
/// count and retain flags, the referred-to segment numbers (one, two or four bytes each,
/// by 7.2.5's rule on this segment's own number), the page association, and the data length.
fn segment_header(data: &[u8], from: usize) -> Option<SegmentHeader> {
    let take = |at: usize, count: usize| data.get(at..at.checked_add(count)?);
    let number = u32::from_be_bytes(take(from, 4)?.try_into().ok()?);
    let mut at = from.checked_add(4)?;
    let flags = *data.get(at)?;
    at = at.checked_add(1)?;

    // "7.2.4 Referred-to segment count and retention flags": the top three bits are the count
    // where it is at most four, and are all set where a four-byte count and one retain bit per
    // referred-to segment (plus this one, rounded up to a byte) follow instead.
    let referred = u32::from(*data.get(at)? >> 5);
    let referred = if referred == 7 {
        let long = u32::from_be_bytes(take(at, 4)?.try_into().ok()?) & 0x1fff_ffff;
        at = at.checked_add(4)?;
        at = at.checked_add(usize::try_from(long.checked_add(8)? / 8).ok()?)?;
        long
    } else {
        at = at.checked_add(1)?;
        referred
    };

    // "7.2.5 Referred-to segment numbers": one byte each where this segment's number is at
    // most 256, two where it is at most 65536, four otherwise.
    let each = if number <= 256 {
        1
    } else if number <= 65536 {
        2
    } else {
        4
    };
    at = at.checked_add(usize::try_from(referred).ok()?.checked_mul(each)?)?;
    at = at.checked_add(if flags & 0x40 == 0 { 1 } else { 4 })?;

    let length = u32::from_be_bytes(take(at, 4)?.try_into().ok()?);
    at = at.checked_add(4)?;
    Some(SegmentHeader {
        number,
        kind: flags & 0x3f,
        data_start: at,
        // 7.2.7's unknown data length, delimited by a scan of the segment's own data. The
        // codec does that; this walk does not, and says so by not bounding the segment.
        length: (length != u32::MAX).then_some(length),
    })
}

/// The most cells a JBIG2 halftone region's grid may hold: as many as a continuous-tone decode's
/// samples, since the codec keeps a 32-bit value a cell (ISO/IEC 14492 6.6.5's `GSVALS`) beside a
/// bit plane of the same grid.
const MAX_HALFTONE_CELLS: u64 = MAX_SAMPLES;

/// Refuses, by name, a segment of `stream` whose header states a structure the codec would
/// allocate past this decoder's budget before it reads a byte of coded data (audit 2493 Y03, ADR
/// 4322).
///
/// ISO/IEC 14492 caps each of the fields read here only at 2^32 − 1, and the codec sizes an
/// allocation from each before it checks anything: a halftone region's grid of `HGW` × `HGH`
/// cells (7.4.5.1.2, decoded by C.5 as a value a cell), a region's bitmap from its segment
/// information (7.4.1), and a pattern dictionary's collective bitmap, `GRAYMAX` + 1 patterns of
/// `HDPW` × `HDPH` (7.4.4.1, 6.7.5). A failed allocation aborts the process that makes it, which
/// is no refusal the page can report. The walk is [`segment_header`]'s, over the headers and the
/// few bytes of each segment that state these fields; it stops where a segment's length is 7.2.7's
/// unknown one, which only an immediate generic region may state, so a segment after such a region
/// is the codec's own to bound.
///
/// **What the codec keeps is summed as well.** An immediate region's bitmap is composed onto the
/// page and dropped, but an intermediate region's (7.4.1's segment types 4, 20, 36 and 40) is
/// stored for a later segment to refer to, and so is a pattern dictionary's collective bitmap: the
/// fork keeps each for the page's life. The walk adds each such segment's pixels to what the
/// segments before it left held, and refuses the stream where that passes `room` too, so
/// a page of many intermediate regions, each inside the bound alone, is refused by name rather
/// than held (review 2493's Y03, ADR 5880).
fn jbig2_within_budget(stream: &[u8], room: u64) -> Result<(), String> {
    let mut at = 0usize;
    let mut kept = 0u64;
    let mut keep = |number: u32, pixels: u64| {
        kept = kept.saturating_add(pixels);
        if kept > room {
            return Err(format!(
                "JBIG2: segment {number} brings the bitmaps the decoder holds at once for later \
                 segments to {kept} pixels, past the {room} this decoder is given room for"
            ));
        }
        Ok(())
    };
    while let Some(header) = segment_header(stream, at) {
        let field = |offset: usize, size: usize| -> Option<u64> {
            let from = header.data_start.checked_add(offset)?;
            let bytes = stream.get(from..from.checked_add(size)?)?;
            Some(
                bytes
                    .iter()
                    .fold(0, |value, byte| (value << 8) | u64::from(*byte)),
            )
        };
        // Region segments (7.3, Table 2): text 4, 6, 7; halftone 20, 22, 23; generic 36, 38, 39;
        // refinement 40, 42, 43. Each begins with 7.4.1's region segment information.
        if matches!(
            header.kind,
            4 | 6 | 7 | 20 | 22 | 23 | 36 | 38 | 39 | 40 | 42 | 43
        ) && let (Some(width), Some(height)) = (field(0, 4), field(4, 4))
        {
            let pixels = width.saturating_mul(height);
            if pixels > room {
                return Err(format!(
                    "JBIG2: segment {} states a region of {width}x{height}, {pixels} pixels, \
                         past the {room} this decoder is given room for",
                    header.number
                ));
            }
            if matches!(header.kind, 4 | 20 | 36 | 40) {
                keep(header.number, pixels)?;
            }
        }
        // 7.4.5.1: after the 17 bytes of region information, one byte of flags, then `HGW` and
        // `HGH`.
        if matches!(header.kind, 20 | 22 | 23)
            && let (Some(columns), Some(rows)) = (field(18, 4), field(22, 4))
        {
            let cells = columns.saturating_mul(rows);
            if cells > MAX_HALFTONE_CELLS {
                return Err(format!(
                    "JBIG2: segment {} states a halftone grid of {columns}x{rows}, {cells} \
                         cells, past the {MAX_HALFTONE_CELLS} this decoder is given room for",
                    header.number
                ));
            }
        }
        // 7.4.4.1: one byte of flags, `HDPW`, `HDPH`, then four bytes of `GRAYMAX`.
        if header.kind == 16
            && let (Some(width), Some(height), Some(most)) = (field(1, 1), field(2, 1), field(3, 4))
        {
            let pixels = most
                .saturating_add(1)
                .saturating_mul(width)
                .saturating_mul(height);
            if pixels > room {
                return Err(format!(
                    "JBIG2: segment {} states a pattern dictionary of {} patterns of \
                         {width}x{height}, {pixels} pixels, past the {room} this decoder \
                         is given room for",
                    header.number,
                    most.saturating_add(1)
                ));
            }
            keep(header.number, pixels)?;
        }
        let Some(end) = header
            .length
            .and_then(|length| usize::try_from(length).ok())
            .and_then(|length| header.data_start.checked_add(length))
        else {
            break;
        };
        at = end;
    }
    Ok(())
}

/// The most tiles a JPEG 2000 codestream can number: ISO/IEC 15444-1 A.4.2's Table A-5 states
/// `Isot`, the tile index, in sixteen bits over "0 — 65 534".
const MAX_TILES: u64 = 65_535;

/// Refuses, by name, a codestream whose `SIZ` marker segment states more tiles than a tile index
/// can number (audit 2493 Y03, ADR 4322).
///
/// The codec collects one tile for each of the grid's tiles before it reads a tile-part, sized
/// only against overflow; a 1 × 1 tile over a grid the sample budget admits is 2^26 of them from a
/// header of 41 bytes. A.4.2 is what bounds the grid: a tile whose index the codestream cannot
/// write can carry no tile-part, so a grid past 65 535 tiles is not a codestream ISO/IEC 15444-1
/// defines. The grid is B.3's (B-5): `numXtiles` = ⌈(`Xsiz` − `XTOsiz`) / `XTsiz`⌉, and likewise
/// down. A header this cannot read is left to the codec to refuse.
fn jpx_tiles_within_the_index(data: &[u8]) -> Result<(), String> {
    let Some(codestream) = jpx_codestream(data) else {
        return Ok(());
    };
    let field = |at: usize| -> Option<u64> {
        let bytes = codestream.get(at..at.checked_add(4)?)?;
        Some(
            bytes
                .iter()
                .fold(0, |value, byte| (value << 8) | u64::from(*byte)),
        )
    };
    // A.5.1: `SOC`, then `SIZ`'s marker, `Lsiz` and `Rsiz`, then the eight 32-bit fields.
    if codestream.get(..4) != Some(&[0xFF, 0x4F, 0xFF, 0x51]) {
        return Ok(());
    }
    let (Some(width), Some(height), Some(tile_width), Some(tile_height)) =
        (field(8), field(12), field(24), field(28))
    else {
        return Ok(());
    };
    let (Some(tile_x), Some(tile_y)) = (field(32), field(36)) else {
        return Ok(());
    };
    // A tile of no samples is the codec's to refuse; it divides nothing here.
    if tile_width == 0 || tile_height == 0 {
        return Ok(());
    }
    let across = width.saturating_sub(tile_x).div_ceil(tile_width);
    let down = height.saturating_sub(tile_y).div_ceil(tile_height);
    let tiles = across.saturating_mul(down);
    if tiles > MAX_TILES {
        return Err(format!(
            "JPX: the SIZ grid of {width}x{height} in tiles of {tile_width}x{tile_height} is \
             {tiles} tiles, past the {MAX_TILES} ISO/IEC 15444-1 A.4.2's tile index can number"
        ));
    }
    Ok(())
}

/// The number of components `data`'s codestream states: ISO/IEC 15444-1 A.5.1's `Csiz`, the
/// sixteen bits after `SIZ`'s eight 32-bit fields; `None` where the header cannot be read, which
/// leaves the codec to refuse it.
fn jpx_codestream_components(data: &[u8]) -> Option<u64> {
    /// A.5.1: `SOC`, `SIZ`'s marker, `Lsiz`, `Rsiz`, eight 32-bit fields, then `Csiz`.
    const CSIZ_AT: usize = 40;
    let codestream = jpx_codestream(data)?;
    if codestream.get(..4) != Some(&[0xFF, 0x4F, 0xFF, 0x51]) {
        return None;
    }
    let csiz = codestream.get(CSIZ_AT..CSIZ_AT.checked_add(2)?)?;
    Some(u64::from(u16::from_be_bytes(csiz.try_into().ok()?)))
}

/// `data`'s codestream: the whole of it where it begins with `SOC`, and otherwise the contents of
/// the first top-level contiguous codestream box of ISO/IEC 15444-1 I.5.4 (`jp2c`), walking I.4's
/// boxes by their lengths; `None` where neither is found.
fn jpx_codestream(data: &[u8]) -> Option<&[u8]> {
    if data.get(..2) == Some(&[0xFF, 0x4F]) {
        return Some(data);
    }
    let mut at = 0usize;
    loop {
        let length = u64::from(u32::from_be_bytes(
            data.get(at..at.checked_add(4)?)?.try_into().ok()?,
        ));
        let kind = data.get(at.checked_add(4)?..at.checked_add(8)?)?;
        // I.4: `LBox` 1 is an eight-byte `XLBox` after `TBox`, and 0 runs to the end of the file.
        let (header, length) = match length {
            1 => (
                16usize,
                u64::from_be_bytes(
                    data.get(at.checked_add(8)?..at.checked_add(16)?)?
                        .try_into()
                        .ok()?,
                ),
            ),
            0 => (8usize, u64::try_from(data.len().checked_sub(at)?).ok()?),
            length => (8usize, length),
        };
        let end = at.checked_add(usize::try_from(length).ok()?)?;
        if kind == b"jp2c" {
            return data.get(at.checked_add(header)?..end.min(data.len()));
        }
        if end <= at {
            return None;
        }
        at = end;
    }
}

/// A bare codestream of five or more components inside a JP2 header that states no colour
/// specification, so that the decoder counts its channels from the codestream; `None` for
/// anything else, which is read as it came.
///
/// The decoder reads a bare codestream as though a colour specification box stated grey (under
/// three components) or sRGB (from three), and past four components no repair of that guess
/// fits, so it refuses the image as having too many channels. Nothing in a bare codestream says
/// which space its samples are in; ISO 32000-2 §7.4.9 puts that in the image dictionary:
///
/// > ColorSpace shall be optional since JPEG 2000 data contain colour space specifications. If
/// > present, it shall determine how the image samples are interpreted, and the colour space
/// > specifications in the JPEG 2000 data shall be ignored. The number of ordinary colour
/// > channels in the JPEG 2000 data shall match the number of components in the colour space;
/// > a PDF writer shall ensure that the samples are consistent with the colour space used.
///
/// and Table 87's `/ColorSpace` entry, §8.9.5.1, says the same of a `JPXDecode` image:
///
/// > If ColorSpace is present, any colour space specifications in the JPEG 2000 data shall be
/// > ignored.
///
/// So the space this process would invent is not the one that governs, and the header written
/// here invents none: ISO/IEC 15444-1 I.5.3.1's image header box with `NC` from `SIZ`'s
/// `Csiz`, `C` 7, and `UnkC` 1 ("the colourspace of the image is not known"), with I.5.3.2's
/// bits-per-component box where the components' depths differ. I.5.3 requires a JP2 file to hold
/// a colour specification box, so this is not a JP2 file a writer may produce; it is the form in
/// which the decoder is told the channel count and nothing else, and it never leaves the process.
/// What leaves is `Colour::Unknown` and the count, which the caller sets against the dictionary
/// (ADR 7069).
///
/// One to four components are left as they are: the guess fits them, and two — taken as grey
/// and a supposed opacity channel — are what `pdf-model` reads against the dictionary's
/// `/SMaskInData` and `/ColorSpace` already.
fn jpx_bare_codestream_of_many_components(data: &[u8]) -> Option<Vec<u8>> {
    /// A.5.1: `SOC`, `SIZ`'s marker, `Lsiz`, `Rsiz`, eight 32-bit fields, then `Csiz`.
    const CSIZ_AT: usize = 40;
    if data.get(..4) != Some(&[0xFF, 0x4F, 0xFF, 0x51]) {
        return None;
    }
    let field = |at: usize| -> Option<u32> {
        Some(u32::from_be_bytes(
            data.get(at..at.checked_add(4)?)?.try_into().ok()?,
        ))
    };
    let components = u16::from_be_bytes(data.get(CSIZ_AT..CSIZ_AT + 2)?.try_into().ok()?);
    if components < 5 {
        return None;
    }
    // A.5.1 Table A-9: each component's `Ssiz`, `XRsiz` and `YRsiz`, three bytes after `Csiz`.
    let signs_and_depths: Vec<u8> = (0..usize::from(components))
        .map(|component| {
            data.get(component.checked_mul(3)?.checked_add(CSIZ_AT + 2)?)
                .copied()
        })
        .collect::<Option<_>>()?;
    // B.2: the image area is (`Xsiz` − `XOsiz`) by (`Ysiz` − `YOsiz`).
    let width = field(8)?.checked_sub(field(16)?)?;
    let height = field(12)?.checked_sub(field(20)?)?;
    let boxed = |kind: &[u8; 4], content: &[u8]| -> Option<Vec<u8>> {
        let mut out = u32::try_from(content.len().checked_add(8)?)
            .ok()?
            .to_be_bytes()
            .to_vec();
        out.extend_from_slice(kind);
        out.extend_from_slice(content);
        Some(out)
    };
    // I.5.3.1: `BPC` is `Ssiz`'s own encoding where every component shares it, and 255 with a
    // bits-per-component box (I.5.3.2) of each component's where they differ.
    let shared = signs_and_depths
        .iter()
        .all(|byte| Some(byte) == signs_and_depths.first());
    let bpc = if shared {
        *signs_and_depths.first()?
    } else {
        255
    };
    let mut image_header = height.to_be_bytes().to_vec();
    image_header.extend_from_slice(&width.to_be_bytes());
    image_header.extend_from_slice(&components.to_be_bytes());
    image_header.extend_from_slice(&[bpc, 7, 1, 0]);
    let mut header = boxed(b"ihdr", &image_header)?;
    if !shared {
        header.extend(boxed(b"bpcc", &signs_and_depths)?);
    }
    // I.5.1 and I.5.2: the signature box, and a file type box of brand and compatibility `jp2 `.
    let mut file = boxed(b"jP  ", &[0x0D, 0x0A, 0x87, 0x0A])?;
    file.extend(boxed(b"ftyp", b"jp2 \0\0\0\0jp2 ")?);
    file.extend(boxed(b"jp2h", &header)?);
    file.extend(boxed(b"jp2c", data)?);
    Some(file)
}

/// Packs decoded pixels into the rows a bilevel filter delivers.
///
/// **Packing only.** One bit per pixel, most significant bit first, each row starting on a
/// byte boundary — what ISO 32000-2 Table 87 requires of a bilevel filter's output, and what
/// the image pipeline already unpacks for every other 1-bit image, so neither filter needs a
/// special case above this point.
///
/// **What a bit *means* belongs to each filter, not here**, because the two disagree and each
/// disagrees with `DeviceGray`:
///
/// - ISO/IEC 14492 gives a *set* JBIG2 pixel the value 1 and calls it black, where
///   `DeviceGray` gives black 0. So the [`hayro_jbig2::Decoder`] impl below writes the
///   complement of what it is handed.
/// - `CCITTFaxDecode` has no fixed answer: §7.4.6 Table 11's `/BlackIs1` decides it per
///   image, and defaults to the PDF convention. So [`CcittRows`] applies that entry.
///
/// Getting either backwards produces a photographic negative of a scanned page — wrong in a
/// way that is obvious on sight and invisible to every metric, which is why the two rules are
/// stated separately rather than folded into one shared inversion.
struct PackedRows {
    /// Which filter this is packing for, so a length complaint names it.
    filter: &'static str,
    /// The filter's line in pixels, which is not in general a whole number of bytes.
    line: u32,
    /// The samples of each line that are the image's, at most [`Self::line`]: what
    /// [`Self::reduced`] takes its squares over, and the width a reduced answer states.
    width: u32,
    /// Bytes in one packed row.
    row_bytes: usize,
    /// Rows expected, so a short or long decode is caught rather than reshaped.
    height: u32,
    /// The packed output, or where [`Self::reduced`] is kept, the row in progress.
    rows: Vec<u8>,
    /// The mean of each square of samples, where the request asked for one (ADR 6669): each
    /// whole row is folded into it and dropped, so the grid is never held.
    reduced: Option<Reduced>,
    /// The byte being filled.
    partial: u8,
    /// How many bits of `partial` are filled, always less than eight.
    filled: u32,
    /// The rows the decoder delivered before [`Self::pad_to_height`] filled the rest, or
    /// `None` until it has: a decode that reached the grid delivered every row.
    delivered: Option<usize>,
    /// The decoder's own sentence where it stopped on damaged data; see [`Self::stop_short`].
    stopped_by: Option<String>,
    /// How many delivered rows the filter concealed; see [`Bilevel::concealed`].
    concealed: u32,
}

impl PackedRows {
    /// Packs a grid of `line` by `height`, or where `reduction` is above 1, reduces the first
    /// `width` samples of each line by it.
    fn new(filter: &'static str, (line, height): (u32, u32), width: u32, reduction: u32) -> Self {
        let row_bytes = (line as usize).saturating_add(7) / 8;
        let reduced = (reduction > 1).then(|| Reduced::new((width, height), reduction));
        let held_rows = if reduced.is_some() {
            1
        } else {
            height as usize
        };
        Self {
            filter,
            line,
            width,
            row_bytes,
            height,
            rows: Vec::with_capacity(row_bytes.saturating_mul(held_rows)),
            reduced,
            partial: 0,
            filled: 0,
            delivered: None,
            stopped_by: None,
            concealed: 0,
        }
    }

    /// Keeps the whole rows a decoder delivered before it stopped on damaged data, and
    /// records why it stopped.
    ///
    /// ISO 32000-2 §7.4.6: "The filter shall not perform any error correction or
    /// resynchronization" beyond what `/DamagedRowsBeforeError` asks for, whose Table 11 row
    /// reads "\[t]he number of damaged rows of data that shall be tolerated before an error
    /// occurs" — so at the first damaged row past that number (the first of all, at its default
    /// of zero) the filter's decode *ends*, and where it ends is a scan line the encoded data
    /// reached. What the rows it did not reach show is stated nowhere: [`Self::pad_to_height`]
    /// fills them for the wire's fixed size, and `pdf_model::image` leaves them unpainted,
    /// reading [`Bilevel::delivered`] — the worker knows the filter's white and not the
    /// page's. A row the error fell inside is discarded rather than padded, because its runs
    /// after the damage are not the file's.
    ///
    /// # Errors
    ///
    /// The sentence back, where not one whole row was delivered: there is nothing to draw, and
    /// a blank picture reported as damaged would be a picture this reader made up.
    fn stop_short(&mut self, reason: String) -> Result<(), String> {
        let held = self.rows.len().checked_div(self.row_bytes).unwrap_or(0);
        if self.whole_rows() == 0 {
            return Err(reason);
        }
        self.rows.truncate(held.saturating_mul(self.row_bytes));
        self.partial = 0;
        self.filled = 0;
        self.stopped_by = Some(reason);
        Ok(())
    }

    /// Records why a decode's data ended early on an image whose grid is nevertheless whole.
    ///
    /// The other half of [`Self::stop_short`], and the difference is the filter's unit. A
    /// `CCITTFaxDecode` decode that stops delivers the scan lines before the damage and no
    /// more, so `delivered` falls short of the height and the rest of the grid is the page's
    /// question. A `JBIG2Decode` page is composited rather than scanned: 14492's page
    /// information segment states a default pixel value for "every pixel in the page, before
    /// any region segments are decoded or drawn", so a stream that ends after fewer regions
    /// still produces every row — the shortfall is in what reached the page, not in how much
    /// of it there is, and there is nothing to leave unpainted.
    fn note_damage(&mut self, reason: String) {
        self.stopped_by = Some(reason);
    }

    /// Returns the packed image, or says why it is not one.
    ///
    /// The length check is the one thing this type can assert that the decoder above it
    /// cannot: a bilevel image that is one row short unpacks into a page that looks right
    /// and is wrong at the bottom edge, and no comparison metric would name the cause.
    fn finish(self) -> Result<Bilevel, String> {
        let (reduction, rows) = if let Some(reduced) = self.reduced {
            if reduced.rows_in != self.height as usize || !self.rows.is_empty() {
                return Err(format!(
                    "{}: the decoder produced {} rows where {} were expected",
                    self.filter, reduced.rows_in, self.height
                ));
            }
            (reduced.factor, reduced.finish())
        } else {
            let expected = self.row_bytes.saturating_mul(self.height as usize);
            if self.rows.len() != expected {
                return Err(format!(
                    "{}: the decoder produced {} packed bytes where {expected} were expected",
                    self.filter,
                    self.rows.len()
                ));
            }
            (1, self.rows)
        };
        let delivered = self.delivered.unwrap_or(self.height as usize);
        Ok(Bilevel {
            width: if reduction > 1 { self.width } else { self.line },
            height: self.height,
            delivered: u32::try_from(delivered)
                .unwrap_or(u32::MAX)
                .min(self.height),
            concealed: self
                .concealed
                .min(u32::try_from(delivered).unwrap_or(u32::MAX)),
            stopped_by: self.stopped_by,
            reduction,
            rows,
        })
    }

    /// The whole rows delivered so far: those folded into the reduction and those held.
    fn whole_rows(&self) -> usize {
        let held = self.rows.len().checked_div(self.row_bytes).unwrap_or(0);
        self.reduced
            .as_ref()
            .map_or(held, |reduced| reduced.rows_in.saturating_add(held))
    }

    /// Folds the row just finished into the reduction, where there is one, and drops it.
    fn fold_finished_row(&mut self) {
        if let Some(reduced) = self.reduced.as_mut()
            && self.rows.len() >= self.row_bytes
        {
            reduced.add_row(self.rows.get(..self.row_bytes).unwrap_or_default());
            self.rows.clear();
        }
    }

    /// Appends one sample, `one` being the bit the filter delivers rather than a colour.
    fn push_bit(&mut self, one: bool) {
        if one {
            self.partial |= 0x80u8 >> self.filled.min(7);
        }
        self.filled = self.filled.saturating_add(1);
        if self.filled == 8 {
            self.rows.push(self.partial);
            self.partial = 0;
            self.filled = 0;
        }
    }

    /// Appends `count` samples of the same value, `one` being the bit rather than a colour.
    ///
    /// A run may begin and end anywhere in a byte, so the three parts are separate: the bits
    /// that finish the byte in progress, the whole bytes, and the bits that start the next
    /// one. Only the middle part is a `memset`, and it is the part that matters — a 600 dpi
    /// scan line is mostly one long white run — but the packing has to be right at both ends
    /// or every pixel after the first run is shifted.
    fn push_run(&mut self, one: bool, count: u32) {
        // `filled` is always less than eight, so this is zero exactly on a byte boundary.
        let to_boundary = (8_u32.saturating_sub(self.filled) % 8).min(count);
        for _ in 0..to_boundary {
            self.push_bit(one);
        }
        let mut remaining = count.saturating_sub(to_boundary);
        let whole = remaining / 8;
        if whole > 0 {
            let byte = if one { 0xFF } else { 0x00 };
            self.rows.extend(std::iter::repeat_n(byte, whole as usize));
            remaining = remaining.saturating_sub(whole.saturating_mul(8));
        }
        for _ in 0..remaining {
            self.push_bit(one);
        }
    }

    /// Closes the current row, padding the last byte.
    fn end_row(&mut self) {
        if self.filled != 0 {
            // The bits past the image's width are not part of any sample: the unpacker
            // reads exactly `/Width` of them per row and stops. They are left clear.
            self.rows.push(self.partial);
            self.partial = 0;
            self.filled = 0;
        }
        self.fold_finished_row();
    }

    /// Fills any rows the decoder never produced with the sample value `one`.
    ///
    /// Only `CCITTFaxDecode` uses this, and only because a decode that ends early is a legal
    /// decode rather than a damaged one — for either of two reasons, which end here alike: the
    /// data ran out, or Table 11's `/Rows` bounded the filter below the image's height under an
    /// `/EndOfBlock` of false. ISO 32000-2 §7.4.6 Table 11 says the first twice over, and
    /// the *unconditional* half is the `/Rows` row — "the encoded data shall be terminated by
    /// an end-of-block bit pattern or by the end of the filter's data". (The `/EndOfBlock`
    /// row's "whichever occurs first" says it again and used to be quoted here instead, but
    /// that sentence opens with "If false" and is about which of `/Rows` and the end-of-block
    /// pattern *bounds* the decode. Which one that is now belongs to `pdf_model::ccitt_rows`,
    /// where the two numbers are known; here the count has already been decided and all that
    /// is left is what an undelivered line shows.) That is not stated anywhere in ISO 32000-2,
    /// so it is a choice, and it is made here: blank, which is what an unsent fax scan line is.
    fn pad_to_height(&mut self, one: bool) {
        self.end_row();
        let delivered = self.whole_rows();
        self.delivered = Some(delivered);
        let byte = if one { 0xFF } else { 0x00 };
        if let Some(reduced) = self.reduced.as_mut() {
            let row = vec![byte; self.row_bytes];
            for _ in delivered..self.height as usize {
                reduced.add_row(&row);
            }
        } else {
            let expected = self.row_bytes.saturating_mul(self.height as usize);
            while self.rows.len() < expected {
                self.rows.push(byte);
            }
        }
    }
}

/// The mean of each `factor` × `factor` square of a bilevel grid, made a packed row at a time
/// (ADR 6669).
///
/// Each delivered sample is the share of the square's samples whose bit is 1, scaled to 0–255
/// and rounded to nearest, so a square of all ones is 255 and one of all zeros is 0 exactly. The
/// squares tile the grid from its top-left corner, and those at the right and bottom edges hold
/// what is left of the grid; each one's share is of the samples it holds. What the share *means*
/// — which bit is ink, and what colour — is the image dictionary's, and the caller's to apply:
/// the mean of the two values a bit can map to is the same line between them whatever they are.
struct Reduced {
    /// The side of a square, at least 2.
    factor: u32,
    /// The grid's width in samples.
    width: u32,
    /// The grid's height in samples, past which a row is counted and not folded.
    height: u32,
    /// The ones counted so far in each square of the band in progress, in the rows counted by
    /// their ones.
    ones: Vec<u32>,
    /// The zeros counted so far in each square of the band in progress, in the rows counted by
    /// their zeros.
    zeros: Vec<u32>,
    /// How many rows of the band in progress are folded.
    band_rows: u32,
    /// How many of them were counted by their zeros.
    band_rows_of_zeros: u32,
    /// Where the side divides a byte (2 or 4), each byte value's count in each of the squares it
    /// covers, left to right: a byte inside the width is then a lookup and two or four additions.
    pieces: Option<Box<[[u8; 4]; 256]>>,
    /// Every row handed to [`Self::add_row`], past the grid included.
    rows_in: usize,
    /// The finished bands, one byte a square.
    out: Vec<u8>,
}

impl Reduced {
    fn new((width, height): (u32, u32), factor: u32) -> Self {
        let across = width.div_ceil(factor) as usize;
        let down = height.div_ceil(factor) as usize;
        Self {
            factor,
            width,
            height,
            ones: vec![0; across],
            zeros: vec![0; across],
            band_rows: 0,
            band_rows_of_zeros: 0,
            pieces: matches!(factor, 2 | 4).then(|| pieces_of_a_byte(factor)),
            rows_in: 0,
            out: Vec::with_capacity(across.saturating_mul(down)),
        }
    }

    /// Folds one packed row, most significant bit first, into the band in progress.
    ///
    /// **A row is counted by whichever bit it holds fewer of**, and a byte holding none of that
    /// bit is passed over: a scanned page is mostly one long white run, so most of its bytes are
    /// all one value and cost a comparison. Counting every byte instead cost 1.6 s of the witness's
    /// 2.0 s, against the decode's 0.4 s (ADR 6669). A row counted by its zeros adds its zeros, and
    /// [`Self::end_band`] turns them back into ones, a square's `columns` per such row less its
    /// zeros; that is exact, so the choice moves no sample.
    ///
    /// A byte that is counted is split where a square's edge crosses it, and each piece counted at
    /// once. Bits past the grid's width are not samples and are not counted, whatever they hold.
    fn add_row(&mut self, row: &[u8]) {
        self.rows_in = self.rows_in.saturating_add(1);
        if self.rows_in > self.height as usize {
            return;
        }
        let factor = self.factor as usize;
        let width = self.width as usize;
        // The padding bits of the last byte may tip the choice; the choice only decides speed.
        let ones_in_row = row.iter().fold(0_usize, |sum, byte| {
            sum.saturating_add(byte.count_ones() as usize)
        });
        let by_zeros = ones_in_row.saturating_mul(2) > width;
        let pieces = self.pieces.as_deref();
        let per_byte = 8_usize.checked_div(factor).unwrap_or_default();
        let (passed_over, counts) = if by_zeros {
            self.band_rows_of_zeros = self.band_rows_of_zeros.saturating_add(1);
            (u8::MAX, &mut self.zeros)
        } else {
            (0, &mut self.ones)
        };
        for (index, &byte) in row.iter().enumerate() {
            if byte == passed_over {
                continue;
            }
            let byte = if by_zeros { !byte } else { byte };
            let first = index.saturating_mul(8);
            let end = first.saturating_add(8).min(width);
            if let Some(pieces) = pieces
                && end == first.saturating_add(8)
                && let Some(each) = pieces.get(usize::from(byte))
            {
                let square = index.saturating_mul(per_byte);
                for (count, &piece) in counts
                    .iter_mut()
                    .skip(square)
                    .zip(each.iter().take(per_byte))
                {
                    *count = count.saturating_add(u32::from(piece));
                }
                continue;
            }
            let mut at = first;
            while at < end {
                let square = at.checked_div(factor).unwrap_or_default();
                let until = square.saturating_add(1).saturating_mul(factor).min(end);
                // The bits of this byte from `at` to `until`, most significant first: shifted to
                // the top of the byte, then down past the bits after them.
                let from_bit = u32::try_from(at.saturating_sub(first)).unwrap_or_default();
                let to_bit = u32::try_from(until.saturating_sub(first)).unwrap_or(8);
                let piece = byte
                    .checked_shl(from_bit)
                    .and_then(|top| {
                        top.checked_shr(8_u32.saturating_sub(to_bit.saturating_sub(from_bit)))
                    })
                    .unwrap_or_default();
                if let Some(count) = counts.get_mut(square) {
                    *count = count.saturating_add(piece.count_ones());
                }
                at = until;
            }
        }
        self.band_rows = self.band_rows.saturating_add(1);
        if self.band_rows == self.factor || self.rows_in == self.height as usize {
            self.end_band();
        }
    }

    /// Writes the band in progress as one row of squares and starts the next.
    fn end_band(&mut self) {
        let factor = u64::from(self.factor);
        let width = u64::from(self.width);
        let rows = u64::from(self.band_rows);
        let rows_of_zeros = u64::from(self.band_rows_of_zeros);
        // Every square but the last of a band holds `factor` columns, so its share is a lookup in
        // one table of the band's `held + 1` answers rather than a division a square: on the
        // witness that is 77 760 000 divisions (ADR 6669). A square past the table's reach, which
        // only a side above 256 makes, is divided as the last one is.
        let full = factor.saturating_mul(rows);
        let table: Vec<u8> = if full <= 1 << 16 {
            (0..=full).map(|ones| share(ones, full)).collect()
        } else {
            Vec::new()
        };
        for (square, (ones, zeros)) in self.ones.iter_mut().zip(&mut self.zeros).enumerate() {
            let left = u64::try_from(square)
                .unwrap_or(u64::MAX)
                .saturating_mul(factor);
            let columns = factor.min(width.saturating_sub(left));
            let held = columns.saturating_mul(rows);
            let all_ones = u64::from(*ones)
                .saturating_add(columns.saturating_mul(rows_of_zeros))
                .saturating_sub(u64::from(*zeros));
            let looked_up = (held == full)
                .then(|| usize::try_from(all_ones).ok())
                .flatten()
                .and_then(|index| table.get(index).copied());
            self.out
                .push(looked_up.unwrap_or_else(|| share(all_ones, held)));
            *ones = 0;
            *zeros = 0;
        }
        self.band_rows = 0;
        self.band_rows_of_zeros = 0;
    }

    /// The finished samples, the last band included where the grid's height is not a multiple
    /// of the factor.
    fn finish(mut self) -> Vec<u8> {
        if self.band_rows > 0 {
            self.end_band();
        }
        self.out
    }
}

/// For a side of 2 or 4, how many ones each byte value holds in each of the `8 ÷ side` squares
/// it covers, most significant bits first; the entries past `8 ÷ side` are zero.
fn pieces_of_a_byte(side: u32) -> Box<[[u8; 4]; 256]> {
    let mut table = Box::new([[0_u8; 4]; 256]);
    let mask = 0xFF_u8
        .checked_shr(8_u32.saturating_sub(side))
        .unwrap_or_default();
    for (value, each) in (0..=u8::MAX).zip(table.iter_mut()) {
        for (piece, count) in (1_u32..).zip(each.iter_mut()) {
            // The piece's bits are those `side × piece` from the top, shifted down to the bottom.
            let Some(shift) = 8_u32.checked_sub(side.saturating_mul(piece)) else {
                break;
            };
            let bits = value.checked_shr(shift).unwrap_or_default() & mask;
            *count = u8::try_from(bits.count_ones()).unwrap_or_default();
        }
    }
    table
}

/// `ones` of `held` samples as a share of 255, rounded to nearest: ⌊(510 × ones + held) ÷ (2 ×
/// held)⌋ in integers. No square holds more than 2^30 samples, so nothing here comes near `u64`'s
/// end; a square of no samples, which no grid has, is 0.
fn share(ones: u64, held: u64) -> u8 {
    let share = ones
        .saturating_mul(510)
        .saturating_add(held)
        .checked_div(held.saturating_mul(2))
        .unwrap_or_default();
    u8::try_from(share).unwrap_or(u8::MAX)
}

impl hayro_jbig2::Decoder for PackedRows {
    fn push_pixel(&mut self, black: bool) {
        self.push_bit(!black);
    }

    fn push_pixel_chunk(&mut self, black: bool, chunk_count: u32) {
        // This decoder still counts in eight-pixel chunks, so the count is converted here
        // rather than in the packer, which counts pixels for both filters.
        self.push_run(!black, chunk_count.saturating_mul(8));
    }

    fn next_line(&mut self) {
        self.end_row();
    }
}

/// Decodes a CCITT fax-encoded image.
///
/// ISO 32000-2 §7.4.6: Group 3 or Group 4 encoding as ITU-T T.4 and T.6 define it, with
/// Table 11's parameters deciding which. `pdf_ccitt` is the decoder and Table 11's concealment;
/// what is PDF's rather than the coding's is here:
///
/// - **Which scheme.** Table 11 says the filter "shall distinguish among negative, zero, and
///   positive values of K to determine how to interpret the encoded data; however, it shall
///   not distinguish between different positive K values" — so the sign selects
///   ([`pdf_ccitt::Coding::from_k`]).
/// - **The sense of a bit**, which `/BlackIs1` decides. See [`CcittRows`].
/// - **Where the decode stops and where the image ends**, which are two numbers and not one:
///   [`CcittParameters::rows`] bounds the filter and [`CcittParameters::height`] is the grid
///   §8.9.5.1 states. Table 11 lets the first fall short of the second on purpose — with
///   `/EndOfBlock` false "the filter shall stop when it has decoded the number of lines
///   indicated by Rows or when its data has been exhausted, whichever occurs first" — and what
///   the rows between them show is [`PackedRows::pad_to_height`]'s paragraph.
///
/// # Errors
///
/// Returns a description of what the decoder refused, or — where the data is damaged and not
/// one whole scan line came before the damage — the decoder's own sentence about it.
///
/// **A damaged stream is drawn as far as it decodes, and says so.** [`Bilevel::stopped_by`]
/// carries the decoder's sentence out beside the rows and `pdf_model::image` reports it beside the
/// drawing, which is the same pair §7.3.8.2's short image gets (ADR 0356). §7.4.6 forbids the
/// filter any "error correction or resynchronization" beyond `/DamagedRowsBeforeError`'s, so the
/// rows before the damage are exactly the filter's output and the rows after it are nobody's
/// (ADR 0794). [`PackedRows::stop_short`] has the clause.
pub(crate) fn ccitt(data: &[u8], parameters: CcittParameters) -> Result<Bilevel, String> {
    let (width, height, bound) = (parameters.columns, parameters.height, parameters.rows);
    // A reduced decode's squares stop at the image's `/Width`, short of Table 11's byte padding,
    // so that no mean takes in a sample that is not the image's (ADR 6733).
    let samples = if parameters.reduction > 1 {
        if parameters.width == 0 || parameters.width > width {
            return Err(format!(
                "CCITTFaxDecode: an image {} samples wide is not within lines of {width}",
                parameters.width
            ));
        }
        parameters.width
    } else {
        width
    };
    // Both numbers, because either can be the larger: the decode may legitimately stop short of
    // the image (Table 11's `/Rows` under an `/EndOfBlock` of false), and a document may equally
    // state more scan lines than its `/Height`, in which case the decoder writes them here.
    bilevel_admitted(
        "CCITTFaxDecode",
        (width, height.max(bound)),
        samples,
        parameters.reduction,
    )?;

    let settings = pdf_ccitt::Parameters {
        coding: pdf_ccitt::Coding::from_k(i64::from(parameters.k)),
        columns: width,
        rows: bound,
        end_of_line: parameters.end_of_line,
        encoded_byte_align: parameters.encoded_byte_align,
        end_of_block: parameters.end_of_block,
        damaged_rows_before_error: parameters.damaged_rows_before_error,
    };

    let mut rows = CcittRows {
        packed: PackedRows::new(
            "CCITTFaxDecode",
            (width, height),
            samples,
            parameters.reduction,
        ),
        black_is_1: parameters.black_is_1,
        columns: width,
    };
    match pdf_ccitt::decode(data, &settings, &mut rows) {
        Ok(summary) => rows.packed.concealed = summary.concealed,
        Err(pdf_ccitt::Error::Damaged {
            damage, delivered, ..
        }) => {
            rows.packed.concealed = delivered.concealed;
            rows.packed
                .stop_short(format!("CCITTFaxDecode: {damage}"))?;
        }
        Err(error) => return Err(format!("CCITTFaxDecode: {error}")),
    }

    // White, in whichever sense this image's `/BlackIs1` gives the word.
    rows.packed.pad_to_height(!parameters.black_is_1);
    rows.packed.finish()
}

/// Packs a CCITT decode, applying `/BlackIs1`.
///
/// ISO 32000-2 §7.4.6 Table 11 defines the entry as
///
/// > A flag indicating whether bits with a value of 1 shall be interpreted as black pixels
/// > and 0 bits as white pixels, the reverse of the normal PDF syntactic convention for image
/// > data. Default value: false .
///
/// So a white pixel is the bit 1 by default and the bit 0 when `/BlackIs1` is true, which is
/// the single exclusive-or below. Unlike JBIG2's inversion this is not a property of the
/// codec — the same encoded bytes mean opposite pictures in two documents that differ only in
/// this entry.
struct CcittRows {
    packed: PackedRows,
    black_is_1: bool,
    /// Pels in a scan line, so the last run of a line reaches its end.
    columns: u32,
}

impl pdf_ccitt::Rows for CcittRows {
    fn row(&mut self, changes: &[u32]) {
        // The runs between changing elements, white first: a line is white until its first
        // changing element and alternates at each one after.
        let mut at = 0_u32;
        let mut white = true;
        for &change in changes.iter().chain(std::iter::once(&self.columns)) {
            self.packed
                .push_run(white != self.black_is_1, change.saturating_sub(at));
            at = change;
            white = !white;
        }
        self.packed.end_row();
    }
}

/// Parses a JPEG 2000 codestream at the finest resolution level [`MAX_SAMPLES`] admits — or,
/// under [`JpxBudget::Whole`], at its full resolution within the stated samples or not at all.
///
/// Returns the parse — no sample is decoded here, each step is a header read — together with
/// the grid the codestream *states*, taken from the first, unreduced parse: a reduced parse
/// answers `width()` with the level it will synthesise rather than with what the data says,
/// and §7.4.9's conformance check on the caller's side needs the statement.
///
/// The loop asks for half of what the last reading offered. `target_resolution` selects the
/// finest level *at least* that large, so the request is relative to the current size rather
/// than an absolute: each accepted step is one more decomposition level skipped, and a
/// request the codestream cannot better is how the loop learns the levels have run out —
/// either because the codestream has no more of them, or because it is a palettised JP2,
/// whose indices a reduced decode would corrupt and whose decoder therefore declines the
/// request. Both end in the same refusal, naming the stated grid.
///
/// # Errors
///
/// Returns a description of what the decoder refused, or the refusal above.
fn jpx_within_budget(
    data: &[u8],
    settings: hayro_jpeg2000::DecodeSettings,
    budget: JpxBudget,
) -> Result<(hayro_jpeg2000::Image<'_>, (u32, u32)), String> {
    use hayro_jpeg2000::{DecodeSettings, Image};

    jpx_tiles_within_the_index(data)?;
    let mut image = Image::new(data, &settings).map_err(|error| format!("JPX: {error}"))?;
    let stated = (image.width(), image.height());
    // Checked before decoding rather than after: the whole point is to answer without
    // having allocated what the answer is about. The codec decodes every component `SIZ` states
    // before a palette is resolved, and checks that count against the colour space only where no
    // palette is stated, so a palette over more components than its columns is priced by the
    // components (review 2313's S08, ADR 9031).
    let declared_channels = u64::from(image.color_space().num_channels())
        .saturating_add(u64::from(image.has_alpha()))
        .max(jpx_codestream_components(data).unwrap_or(0))
        .max(1);
    let count = |width: u32, height: u32| {
        u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(declared_channels)
    };
    let mut samples = count(image.width(), image.height());
    if let JpxBudget::Whole(allowed) = budget {
        if samples > allowed {
            return Err(format!(
                "JPX: {}x{} in {declared_channels} channels is {samples} samples, beyond the \
                 {allowed} this decode was allowed at full resolution",
                stated.0, stated.1
            ));
        }
        return Ok((image, stated));
    }
    // One step more than the budget asks for, taken once the budget is met.
    let mut coarser = budget == JpxBudget::Coarser;
    while samples > MAX_SAMPLES || std::mem::take(&mut coarser) {
        let target = ((image.width() / 2).max(1), (image.height() / 2).max(1));
        let reduced_settings = DecodeSettings {
            target_resolution: Some(target),
            ..settings
        };
        let reduced =
            Image::new(data, &reduced_settings).map_err(|error| format!("JPX: {error}"))?;
        let reduced_samples = count(reduced.width(), reduced.height());
        if reduced_samples >= samples && samples <= MAX_SAMPLES {
            return Err("JPX: the codestream has no coarser resolution level".to_owned());
        }
        if reduced_samples >= samples {
            return Err(format!(
                "JPX: {}x{} in {declared_channels} channels is {} samples, beyond the \
                 {MAX_SAMPLES} this decoder is given room for, and no resolution level of \
                 the codestream fits it",
                stated.0,
                stated.1,
                count(stated.0, stated.1)
            ));
        }
        image = reduced;
        samples = reduced_samples;
    }
    Ok((image, stated))
}

/// Decodes a JPEG 2000 image, stepping down resolution levels until it fits the budget.
///
/// ISO 32000-2 §7.4.9: the filter reads a whole JP2 file structure, or — as the corpus
/// shows real producers writing — a bare codestream. Samples come back at the codestream's
/// own precision wherever its components agree on one that fits sixteen bits, and at eight
/// otherwise: §7.4.9 and Table 87's note on `BitsPerComponent` make the depth this processor's
/// to determine, and what it determines is the file's, so that §8.9.6.4's ranges are compared
/// in the domain their integers were written in ([`jpx_samples`], ADR 1242).
///
/// # A codestream over the budget is decoded at a reduced resolution level
///
/// §7.4.9 NOTE 3 addresses the answer to an over-budget image to this program by name:
///
/// > Viewing and printing applications can gain performance benefits by using the resolution
/// > progression. If the full-resolution image is densely sampled, an application can select
/// > and decode only the data making up a lower-resolution version, thereby spending less
/// > time decoding.
///
/// So where the full image exceeds [`MAX_SAMPLES`], the codestream is re-read asking for half
/// of what the last reading offered, until the sample count fits or the size stops shrinking —
/// which it does when the codestream has no further decomposition levels, and for a palettised
/// JP2, whose indices a reduced decode would corrupt and whose decoder therefore declines the
/// request. Each step is a *header* parse, cheap by construction; no sample is decoded until
/// the loop has settled on a grid the budget admits. The raster that leaves carries the grid it
/// is actually on beside the grid the codestream states, because §7.4.9's "Width and Height
/// shall match" check is against the data's statement, not against what this budget chose to
/// synthesise — see [`Raster::stated_width`].
///
/// The reduction is *usable* because `hayro-jpeg2000` 0.4.1 sizes its coefficient buffer by the
/// resolution asked for (upstream #1352, ADR 1714): before that, asking for a reduced level skipped
/// the bit-planes and the wavelet but still reserved a coefficient for every sample of the
/// full-resolution image — one 3.4 GB allocation for `issue19517.pdf` however small a raster
/// was asked for, which [`crate::lockdown`]'s gigabyte turns into a dead worker rather than a
/// picture. ADR 0233 has the measurements; with the fix, that file's two-levels-down decode
/// peaks at 743 MB of address space.
///
/// # Errors
///
/// Returns a description of what the decoder refused.
pub(crate) fn jpx(data: &[u8], indices: bool) -> Result<Raster, String> {
    jpx_under(data, indices, JpxBudget::StepDown)
}

/// Decodes a JPEG 2000 image one resolution level below the one [`jpx`] settles on, or refuses
/// where the codestream has none (ADR 10664).
///
/// # Errors
///
/// Returns a description of what the decoder refused.
pub(crate) fn jpx_coarser(data: &[u8]) -> Result<Raster, String> {
    jpx_under(data, false, JpxBudget::Coarser)
}

/// Decodes a JPEG 2000 image at its full resolution, within `samples`, or refuses.
///
/// [`jpx`]'s reduction is the viewer's to take — §7.4.9 NOTE 3 lets an application "select and
/// decode only the data making up a lower-resolution version" — and a writer carrying the image
/// cannot take it, because a raster on a reduced grid is not the image's own. So this never
/// steps down: the codestream's grid fits `samples` or the answer is a refusal naming both
/// numbers. The worker holds `samples` to what its own address-space ceiling was sized for
/// before calling this (ADR 1333). For the same reason each channel comes back as its own
/// integers at its own depth ([`jpx_own_integers`], ADR 1371).
///
/// # Errors
///
/// Returns a description of what the decoder refused.
pub(crate) fn jpx_whole(data: &[u8], indices: bool, samples: u64) -> Result<Raster, String> {
    jpx_under(data, indices, JpxBudget::Whole(samples))
}

/// [`jpx`], [`jpx_coarser`] and [`jpx_whole`], which differ only in how the budget is kept.
fn jpx_under(data: &[u8], indices: bool, budget: JpxBudget) -> Result<Raster, String> {
    use hayro_jpeg2000::{ColorSpace, DecodeSettings, DecoderContext};

    let settings = DecodeSettings {
        // A palette in the codestream is the JPEG 2000 equivalent of an `Indexed` colour
        // space (§7.4.9), and resolving it here means one kind of image leaves this
        // process: direct colour. The alternative — passing indices out and rebuilding the
        // palette in `pdf-model` — would put a second indexed-colour path in a crate that
        // already has one.
        //
        // The exception is a caller that *wants* the indices, because the image dictionary
        // declared its own `Indexed` space and §7.4.9 gives it precedence over anything the
        // codestream says. `issue12213.pdf` is that file.
        resolve_palette_indices: !indices,
        // Not strict. A PDF viewer that refuses a codestream every other viewer reads has
        // chosen the wrong failure: the file is what it is, and the alternative to
        // repairing a producer's mistake is a blank space where the page has a photograph.
        // Nothing repaired here is a *colour* decision — those all leave as `Unknown` and
        // are decided against §7.4.9 by the caller.
        strict: false,
        // Full resolution first; `jpx_within_budget` only asks for less where the full
        // image does not fit `MAX_SAMPLES`.
        target_resolution: None,
    };

    let wrapped = jpx_bare_codestream_of_many_components(data);
    let data = wrapped.as_deref().unwrap_or(data);
    let (image, (stated_width, stated_height)) = jpx_within_budget(data, settings, budget)?;
    let (width, height) = (image.width(), image.height());

    let mut context = DecoderContext::default();
    let decoded = image
        .decode(&mut context)
        .map_err(|error| format!("JPX: {error}"))?;
    let channels = decoded.components().len();

    if indices {
        // Raw sample values, not the eight-bit stretch `data_u8` produces. An index is a
        // position in a table, so scaling it is not a loss of precision — it is a different
        // entry. A palette large enough to need more than eight bits cannot be addressed by
        // a PDF `Indexed` space either, whose `hival` is at most 255.
        let component = decoded
            .components()
            .first()
            .ok_or_else(|| "JPX: no component to read indices from".to_owned())?;
        let data = component
            .samples()
            .iter()
            .map(|sample| {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to 0..=255 before the cast, which then cannot round \
                              anywhere but to an index in range"
                )]
                let index = sample.round().clamp(0.0, 255.0) as u8;
                index
            })
            .collect();
        return Ok(Raster {
            width,
            height,
            stated_width,
            stated_height,
            components: 1,
            has_opacity: false,
            colour: Colour::Unknown,
            // An index is a position in a table rather than a quantity, so it is neither
            // stretched nor widened: §8.6.6.3 caps `hival` at 255 and the clamp above holds
            // every value to a byte.
            precision: 8,
            depths: Vec::new(),
            data,
        });
    }

    let declared = image.color_space();
    let has_opacity = image.has_alpha();
    let colour_channels = usize::from(declared.num_channels());

    // If the codestream's declared space does not account for the channels that came out,
    // the space is not usable and §7.4.9's own fallback applies: the number of ordinary
    // channels decides, 1, 3 or 4 meaning `DeviceGray`, `DeviceRGB` or `DeviceCMYK`. That
    // decision belongs to the caller, so what leaves here is `Unknown` plus a count.
    let (colour, components) =
        if colour_channels.saturating_add(usize::from(has_opacity)) == channels {
            let colour = match declared {
                ColorSpace::Gray => Colour::Gray,
                ColorSpace::RGB => Colour::Rgb,
                ColorSpace::CMYK => Colour::Cmyk,
                ColorSpace::Icc { profile, .. } => Colour::Icc(profile.clone()),
                ColorSpace::Unknown { .. } => Colour::Unknown,
            };
            (colour, colour_channels)
        } else {
            (
                Colour::Unknown,
                channels.saturating_sub(usize::from(has_opacity)),
            )
        };

    let components = u8::try_from(components)
        .map_err(|_| format!("JPX: {components} colour components is more than any PDF space"))?;
    if components == 0 {
        return Err("JPX: the codestream has no colour components".to_owned());
    }

    let Integers {
        precision,
        depths,
        data,
    } = match budget {
        JpxBudget::StepDown | JpxBudget::Coarser => jpx_samples(&decoded),
        JpxBudget::Whole(_) => jpx_own_integers(&image, &decoded)?,
    };
    Ok(Raster {
        width,
        height,
        stated_width,
        stated_height,
        components,
        has_opacity,
        colour,
        precision,
        depths,
        data,
    })
}

/// The decoded components interleaved, at the precision the codestream states.
///
/// ISO 32000-2 Table 87 leaves a JPEG 2000 image's bit depth to the processor — "\[t]he bit
/// depth is determined by the PDF processor in the process of decoding the JPEG 2000 image" —
/// and this one determines the codestream's own wherever the components agree on it and it
/// fits sixteen bits. §8.9.6.4's colour-key ranges are integers in that domain and §8.9.5.2's
/// `/Decode` map is what reaches the page's eight bits afterwards, so narrowing here would
/// throw away a comparison the clause requires (ADR 1242).
///
/// Where the components disagree on a depth, or state more than sixteen bits, the decoder's
/// own eight-bit stretch is taken and the raster says eight: a drawing needs one domain and
/// that is the one every channel reaches. A writer that carries the integers is answered by
/// [`jpx_own_integers`] instead.
fn jpx_samples(decoded: &hayro_jpeg2000::DecodedImage<'_>) -> Integers {
    let components = decoded.components();
    let uniform = components
        .first()
        .map(hayro_jpeg2000::ComponentData::bit_depth)
        .filter(|depth| {
            (1..=16).contains(depth)
                && components
                    .iter()
                    .all(|component| component.bit_depth() == *depth)
        });
    let Some(depth) = uniform.filter(|depth| *depth > 8) else {
        return Integers {
            precision: 8,
            depths: Vec::new(),
            data: decoded.data_u8(),
        };
    };
    Integers {
        precision: depth,
        depths: Vec::new(),
        data: interleaved(components, 2),
    }
}

/// A decode's samples as a [`crate::Raster`] carries them: the field's depth, each channel's
/// own where they differ, and the interleaved integers.
struct Integers {
    precision: u8,
    depths: Vec<u8>,
    data: Vec<u8>,
}

/// The decoded channels interleaved as each one's **own** integers, for a writer that carries
/// them ([`crate::Request::JpxWhole`], ADR 1371).
///
/// §7.4.9: "\[t]he colour components in an image may have different numbers of bits per sample,
/// however bits per sample shall be between 1 to 38 inclusive". [`jpx_samples`]'s eight-bit
/// stretch is a drawing's answer to the first half — each channel scaled to one domain — and a
/// writer cannot take it, because a stretched integer is not the one the codestream states.
/// So every channel keeps its own integers, in the field [`crate::Raster::field_bytes`] sizes for
/// the widest — one byte to eight bits, then two, three, four, and five to
/// [`crate::MAX_PRECISION`] — and the depths travel beside them where they differ. A field past
/// sixteen bits is a `JPXDecode` writer's alone (ADR 2470): Table 87 gives every other filter's
/// samples at most sixteen.
///
/// Where every channel is [`FLOAT_EXACT_BITS`] or fewer, the drawing decode's samples rounded are
/// the codestream's integers, and they are taken. A deeper channel is decoded again by
/// [`exact_interleaved`], in integers to ISO/IEC 15444-1 Table A.11's 38 bits.
///
/// # Errors
///
/// A channel past [`FLOAT_EXACT_BITS`] that the decoder's integer path does not read, or a channel
/// outside 1 to [`crate::MAX_PRECISION`].
fn jpx_own_integers(
    image: &hayro_jpeg2000::Image<'_>,
    decoded: &hayro_jpeg2000::DecodedImage<'_>,
) -> Result<Integers, String> {
    let components = decoded.components();
    let depths: Vec<u8> = components
        .iter()
        .map(hayro_jpeg2000::ComponentData::bit_depth)
        .collect();
    if let Some(wide) = depths
        .iter()
        .find(|depth| !(1..=crate::MAX_PRECISION).contains(*depth))
    {
        return Err(format!(
            "JPX: a channel of {wide} bits, outside ISO/IEC 15444-1 Table A.11's 1 to 38"
        ));
    }
    let precision = depths.iter().copied().max().unwrap_or(8);
    let uniform = depths.iter().all(|depth| *depth == precision);
    let width = Raster::field_bytes(precision);
    let data = if precision <= FLOAT_EXACT_BITS {
        interleaved(components, width)
    } else {
        exact_interleaved(image, &depths, width)?
    };
    Ok(Integers {
        precision,
        depths: if uniform { Vec::new() } else { depths },
        data,
    })
}

/// The deepest channel whose integers the decoder's drawing path carries exactly: it computes in
/// `f32`, whose integers are exact to 2^24 and no further (ADR 2470).
const FLOAT_EXACT_BITS: u8 = 24;

/// An image's channels read in integers by the decoder and interleaved, `width` bytes a sample,
/// big-endian, for a channel deeper than [`FLOAT_EXACT_BITS`].
///
/// `Image::decode_reconstructed` carries a reversible component in `i64` through E-6 to E-8, F.3's
/// 5-3 filter, G.2's reversible transform and G.1.2's shift, which are the codestream's own
/// integers (ADR 6165), and an irreversible one through Formula E-6 with `r` one half, F.3.8.2's
/// 9-7 lifting and G.3's transform in `f64`, rounded to the nearest integer in the channel's range
/// (ADR 7357, the owner's `doc/questions/A2395`). ISO/IEC 15444-1 E.1.1.2 states no integers for
/// the second kind — `r` "can be arbitrarily chosen by the decoder" — so the test such a
/// reconstruction meets is that its own arithmetic adds less than a sample's unit to what Formula
/// E-6 admits, as the drawing decode's `f32` does to 2^24 and no further. A 9-7 channel at or below
/// [`FLOAT_EXACT_BITS`] is taken from the drawing decode under the same test.
///
/// `depths` are the drawing decode's, which the integer decode answers in the same order (both
/// order by the channel definition box), and they are held to it.
fn exact_interleaved(
    image: &hayro_jpeg2000::Image<'_>,
    depths: &[u8],
    width: usize,
) -> Result<Vec<u8>, String> {
    let mut context = hayro_jpeg2000::DecoderContext::default();
    let components = image.decode_reconstructed(&mut context).map_err(|error| {
        format!(
            "JPX: a channel past {FLOAT_EXACT_BITS} bits, whose integers only the decoder's \
             integer path carries, and it answered: {error}"
        )
    })?;
    let exact: Vec<u8> = components
        .iter()
        .map(hayro_jpeg2000::ExactComponent::bit_depth)
        .collect();
    if exact != depths {
        return Err(format!(
            "JPX: the integer decode answered channels of {exact:?} bits where the image's are \
             {depths:?}"
        ));
    }
    let samples = components.first().map_or(0, |first| first.samples().len());
    let mut data = Vec::with_capacity(
        samples
            .saturating_mul(components.len())
            .saturating_mul(width),
    );
    for sample in 0..samples {
        for component in &components {
            // `2^depth − 1` in `u64`: the depth is at most 38, so the shift is in range.
            let highest = (1u64 << u32::from(component.bit_depth())).saturating_sub(1);
            let raw = component.samples().get(sample).copied().unwrap_or(0);
            // Held into the channel's own domain as the drawing path holds its samples
            // (`interleaved`): G.1.2's shift puts a codestream's integers there, and a sample
            // outside it was reconstructed past what the codestream states.
            let value = u64::try_from(raw).unwrap_or(0).min(highest);
            let bytes = value.to_be_bytes();
            data.extend_from_slice(&bytes[bytes.len().saturating_sub(width)..]);
        }
    }
    Ok(data)
}

/// Each channel's samples rounded to its own integers and interleaved, `width` bytes a sample,
/// big-endian where more than one.
fn interleaved(components: &[hayro_jpeg2000::ComponentData], width: usize) -> Vec<u8> {
    let samples = components.first().map_or(0, |first| first.samples().len());
    let mut data = Vec::with_capacity(
        samples
            .saturating_mul(components.len())
            .saturating_mul(width),
    );
    for sample in 0..samples {
        for component in components {
            // `2^depth − 1` computed in `u32`, because `1u16 << 16` is not a `u16` and the
            // sixteen-bit case is exactly the one a narrower shift would answer one short of.
            #[expect(
                clippy::cast_precision_loss,
                reason = "the depth is at most MAX_PRECISION, 24, and every integer below 2^24 \
                          is an f32 exactly"
            )]
            let highest =
                (1u32 << u32::from(component.bit_depth()).min(24)).saturating_sub(1) as f32;
            let raw = component.samples().get(sample).copied().unwrap_or(0.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped finite into 0..=highest, which is below 2^24, before the cast; \
                          a float-to-integer cast saturates rather than wrapping"
            )]
            let value = raw.round().clamp(0.0, highest) as u32;
            let bytes = value.to_be_bytes();
            data.extend_from_slice(&bytes[bytes.len().saturating_sub(width)..]);
        }
    }
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `batch5/PDFIUM/PDFIUM-1236-1.pdf`'s image stream, verbatim: 94 bytes of ISO/IEC 14492
    /// Annex D.3 embedded organisation — a 30-byte page information segment stating a
    /// 3562 x 851 page whose default pixel value is 0, and a 64-byte immediate generic region
    /// covering all of it. The file's `/Length` says 95, counting the end-of-line marker
    /// before `endstream` that §7.3.8.1 says shall not be counted.
    const ONE_PAGE_AND_ONE_REGION: &[u8] = &[
        0x00, 0x00, 0x00, 0x00, 0x30, 0x00, 0x01, 0x00, 0x00, 0x00, 0x13, 0x00, 0x00, 0x0D, 0xEA,
        0x00, 0x00, 0x03, 0x53, 0x00, 0x00, 0x17, 0x11, 0x00, 0x00, 0x17, 0x11, 0x51, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x01, 0x26, 0x00, 0x01, 0x00, 0x00, 0x00, 0x35, 0x00, 0x00, 0x0D, 0xEA,
        0x00, 0x00, 0x03, 0x53, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x00, 0x03,
        0xFF, 0xFD, 0xFF, 0x02, 0xFE, 0xFE, 0xFE, 0xFF, 0x7F, 0x86, 0x53, 0x0F, 0xB6, 0xC9, 0x22,
        0xCF, 0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x7F, 0xFF, 0x7F,
        0xFF, 0x7F, 0xFF, 0xAC,
    ];

    /// The offset just past the page information segment: eleven bytes of header and the
    /// nineteen 14492 7.4.8 gives its data.
    const PAGE_INFORMATION: usize = 30;

    #[test]
    fn a_stream_of_whole_segments_is_all_whole_segments() {
        assert_eq!(
            whole_segments(ONE_PAGE_AND_ONE_REGION),
            ONE_PAGE_AND_ONE_REGION.len()
        );
        assert_eq!(
            whole_segments(&ONE_PAGE_AND_ONE_REGION[..PAGE_INFORMATION]),
            PAGE_INFORMATION
        );
    }

    /// Every truncation of the file's stream is bounded by the last segment it finishes.
    ///
    /// Trap 13: the walk is run against the defect and not against the good case alone. A
    /// byte taken off the region segment leaves the page information segment whole and
    /// nothing else; a byte taken off the page information segment leaves nothing.
    #[test]
    fn a_truncated_stream_is_bounded_by_the_segment_before_the_damage() {
        for cut in PAGE_INFORMATION..ONE_PAGE_AND_ONE_REGION.len() {
            assert_eq!(
                whole_segments(&ONE_PAGE_AND_ONE_REGION[..cut]),
                PAGE_INFORMATION,
                "{cut} bytes"
            );
        }
        for cut in 0..PAGE_INFORMATION {
            assert_eq!(
                whole_segments(&ONE_PAGE_AND_ONE_REGION[..cut]),
                0,
                "{cut} bytes"
            );
        }
    }

    /// ISO 32000-2 §7.3.8.1's marker is not a shortfall, and anything longer is.
    #[test]
    fn only_an_end_of_line_marker_past_the_last_segment_is_silent() {
        for marker in [&b"\n"[..], &b"\r"[..], &b"\r\n"[..]] {
            let mut data = ONE_PAGE_AND_ONE_REGION.to_vec();
            data.extend_from_slice(marker);
            assert_eq!(whole_segments(&data), ONE_PAGE_AND_ONE_REGION.len());
            assert_eq!(shortfall_past_the_last_segment(marker, b""), None);
        }
        assert_eq!(shortfall_past_the_last_segment(b"", b""), None);
        let said =
            shortfall_past_the_last_segment(b"abc", b"").expect("three bytes are not a marker");
        assert_eq!(
            said,
            "the stream ends inside a segment, 3 bytes after the last whole one"
        );
        let both = shortfall_past_the_last_segment(b"abc", b"de").expect("both are short");
        assert!(both.contains("the stream ends"), "{both}");
        assert!(both.contains("its /JBIG2Globals ends"), "{both}");
    }

    /// A `/JBIG2Globals` stream carrying §7.3.8.1's marker takes the same route as the image's.
    ///
    /// Table 12's globals are the same organisation, parsed in the same call, so one badly
    /// delimited stream of the two refuses both — which is what `GHOSTSCRIPT-693285-1.pdf`
    /// showed by not moving when only the image's stream was trimmed.
    #[test]
    fn a_globals_stream_that_counted_the_marker_is_trimmed_too() {
        let mut globals = ONE_PAGE_AND_ONE_REGION[..PAGE_INFORMATION].to_vec();
        globals.push(b'\n');
        let region = &ONE_PAGE_AND_ONE_REGION[PAGE_INFORMATION..];
        assert!(
            hayro_jbig2::Image::new_embedded(region, Some(&globals)).is_err(),
            "the stray byte is what this test is about"
        );
        let bilevel = jbig2(region, &globals, 1).expect("the segments are whole on both sides");
        assert_eq!((bilevel.width, bilevel.height), (3562, 851));
        assert_eq!(bilevel.stopped_by, None);
    }

    /// The file's own stream, with the byte its `/Length` counted, decodes the page.
    ///
    /// §7.3.8.1: "There should be an end-of-line marker after the data and before endstream ;
    /// this marker shall not be included in the stream length." Every sample comes back, and
    /// silently: nothing is missing from the picture. Without the trim the codec answers
    /// `unexpected end of input` and the page is drawn blank.
    #[test]
    fn a_length_that_counted_the_end_of_line_marker_still_decodes() {
        let mut data = ONE_PAGE_AND_ONE_REGION.to_vec();
        data.push(b'\n');
        let bilevel = jbig2(&data, b"", 1).expect("the segments are whole");
        assert_eq!((bilevel.width, bilevel.height), (3562, 851));
        assert_eq!(bilevel.delivered, 851);
        assert_eq!(bilevel.stopped_by, None);
    }

    /// A stream that ends inside a segment draws the segments before it and says so.
    ///
    /// The page information segment alone is whole, so 14492 7.4.8.5's default pixel value is
    /// what every pixel of the page shows — the grid is complete and what is short is the
    /// regions that reached it, which is what makes this filter's answer different from
    /// §7.4.6's damaged fax (ADR 0794).
    #[test]
    fn a_stream_ending_inside_a_segment_draws_the_segments_before_it() {
        let cut = PAGE_INFORMATION + 20;
        let bilevel = jbig2(&ONE_PAGE_AND_ONE_REGION[..cut], b"", 1).expect("one whole segment");
        assert_eq!((bilevel.width, bilevel.height), (3562, 851));
        assert_eq!(
            bilevel.delivered, 851,
            "the grid is whole; the regions are not"
        );
        let said = bilevel.stopped_by.expect("the shortfall is reported");
        assert!(said.contains("ends inside a segment"), "{said}");
        assert!(said.contains("20 bytes"), "{said}");
        assert!(said.contains("default pixel value"), "{said}");
        // This page's default pixel value is 0, which 14492 calls white and which this filter
        // delivers as the PDF convention's 1. A row is 446 bytes for 3562 samples, so the
        // whole bytes are every sample but the last two and the six bits past them are
        // padding rather than samples, left clear.
        let row_bytes = 446;
        assert_eq!(bilevel.rows.len(), row_bytes * 851);
        for row in bilevel.rows.chunks_exact(row_bytes) {
            assert!(
                row[..445].iter().all(|byte| *byte == 0xFF) && row[445] == 0xC0,
                "a row is not the page's default pixel value"
            );
        }
    }

    /// Where the generic region's flags byte sits in [`ONE_PAGE_AND_ONE_REGION`]: past the page
    /// information segment, the region's eleven-byte header and its seventeen-byte region segment
    /// information field (14492 7.4.1).
    const GENERIC_REGION_FLAGS: usize = PAGE_INFORMATION + 11 + 17;

    /// [`ONE_PAGE_AND_ONE_REGION`]'s generic region recoded on the extended template, its twelve
    /// adaptive pixels at `at`: the flags byte with EXTTEMPLATE set (14492 7.4.6.2, bit 4), the AT
    /// field of twelve pairs in the ordinary template's eight bytes' place (7.4.6.3, Figure 50),
    /// and the segment's data length (7.2.7) grown by the sixteen bytes that adds. The coded data
    /// is the file's own.
    fn on_the_extended_template(at: [(i8, i8); 12]) -> Vec<u8> {
        /// The ordinary template's AT field: four pairs (7.4.6.3, Figure 49).
        const ORDINARY_FIELD: usize = 8;
        /// Where the region segment's data length sits in its header (7.2.1): after the four
        /// bytes of its number, its flags, its referred-to segment count and its page.
        const LENGTH_AT: usize = PAGE_INFORMATION + 7;
        let mut stream = ONE_PAGE_AND_ONE_REGION[..GENERIC_REGION_FLAGS].to_vec();
        stream.push(0b1_0000);
        for (x, y) in at {
            stream.extend(x.to_be_bytes());
            stream.extend(y.to_be_bytes());
        }
        stream.extend_from_slice(
            &ONE_PAGE_AND_ONE_REGION[GENERIC_REGION_FLAGS + 1 + ORDINARY_FIELD..],
        );
        let length: [u8; 4] = stream[LENGTH_AT..LENGTH_AT + 4]
            .try_into()
            .expect("four bytes");
        let grown = u32::from_be_bytes(length)
            .checked_add(16)
            .expect("a 53-byte segment");
        stream[LENGTH_AT..LENGTH_AT + 4].copy_from_slice(&grown.to_be_bytes());
        stream
    }

    /// A generic region on the extended template decodes, its twelve adaptive pixels read.
    ///
    /// The expected bitmap is the clause's, not a reference decoder's. At 14492 Table 5's nominal
    /// locations, Figure 3(b)'s sixteen pixels are Figure 3(a)'s sixteen — its four fixed pixels and
    /// twelve AT pixels cover the cells the ordinary template's twelve and four do — and 6.2.5.7
    /// step 3 d) leaves the order of gathering them into CONTEXT to the decoder, provided it is
    /// consistent and does not depend on where the AT pixels are, while its step 4 makes the bitmap
    /// the one every decoder obtains. So the file's own region, which is template 0 with its AT pixels at
    /// their nominal locations and TPGDON 0, recoded with the extended template's flag and field,
    /// is the same bitmap bit for bit. A decoder that read 7.4.6.3's ordinary field of four pairs
    /// would take the first four of these as the ordinary template's AT pixels and start the
    /// arithmetic decoder sixteen bytes early: the decoder this test replaced the refusal of did
    /// both (ADR 1459 section 3).
    #[test]
    fn a_generic_region_on_the_extended_template_decodes() {
        assert_eq!(ONE_PAGE_AND_ONE_REGION[GENERIC_REGION_FLAGS], 0x00);
        let ordinary =
            jbig2(ONE_PAGE_AND_ONE_REGION, b"", 1).expect("the file's own stream decodes");
        assert!(
            ordinary.rows.iter().any(|byte| *byte != 0xFF),
            "a page with no black pixel would not tell one template from the other"
        );

        // Table 5, GBTEMPLATE 0 and EXTTEMPLATE 1: A1 to A12.
        let nominal = [
            (-2, 0),
            (0, -2),
            (-2, -1),
            (-1, -2),
            (1, -2),
            (2, -1),
            (-3, 0),
            (-4, 0),
            (2, -2),
            (3, -1),
            (-2, -2),
            (-3, -1),
        ];
        let extended = jbig2(&on_the_extended_template(nominal), b"", 1)
            .expect("the extended template decodes");
        assert_eq!(
            (extended.width, extended.height),
            (ordinary.width, ordinary.height)
        );
        assert_eq!(extended.stopped_by, None);
        assert!(extended.rows == ordinary.rows, "a different bitmap");
    }

    /// A stream with no whole segment at all stays a refusal carrying the codec's sentence.
    #[test]
    fn a_stream_with_no_whole_segment_is_refused() {
        let refused = jbig2(&ONE_PAGE_AND_ONE_REGION[..10], b"", 1).expect_err("nothing to draw");
        assert!(refused.starts_with("JBIG2: "), "{refused}");
    }

    /// ADR 6669's reference: the mean of each `side` × `side` square of a packed grid, counted a
    /// sample at a time — the definition [`Reduced`] computes a byte at a time.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "test code: the reference is written as the definition reads, on grids of a few \
                  thousand samples"
    )]
    fn box_filter(packed: &[u8], (width, height): (u32, u32), side: u32) -> Vec<u8> {
        let row_bytes = width.div_ceil(8) as usize;
        let bit = |x: u32, y: u32| {
            let byte = packed[y as usize * row_bytes + x as usize / 8];
            (byte >> (7 - x % 8)) & 1
        };
        let mut out = Vec::new();
        for top in (0..height).step_by(side as usize) {
            for left in (0..width).step_by(side as usize) {
                let (mut ones, mut held) = (0_u64, 0_u64);
                for y in top..(top + side).min(height) {
                    for x in left..(left + side).min(width) {
                        ones += u64::from(bit(x, y));
                        held += 1;
                    }
                }
                out.push(u8::try_from((ones * 255 * 2 + held) / (2 * held)).unwrap());
            }
        }
        out
    }

    /// A reduced JBIG2 decode is the box filter of the full decode, square for square, at every
    /// side and over the edge squares a side that does not divide the grid leaves.
    #[test]
    fn a_reduced_decode_is_the_mean_of_each_square_of_the_full_one() {
        let full = jbig2(ONE_PAGE_AND_ONE_REGION, b"", 1).expect("the file's own stream decodes");
        for side in [2, 3, 7, 64] {
            let reduced = jbig2(ONE_PAGE_AND_ONE_REGION, b"", side).expect("a reduced decode");
            assert_eq!(reduced.reduction, side);
            assert_eq!((reduced.width, reduced.height), (full.width, full.height));
            assert_eq!(
                reduced.grid(),
                (full.width.div_ceil(side), full.height.div_ceil(side))
            );
            assert_eq!(Some(reduced.rows.len()), reduced.rows_bytes());
            assert!(
                reduced.rows == box_filter(&full.rows, (full.width, full.height), side),
                "side {side}: not the mean of each square"
            );
        }
    }

    /// The reducer against the reference on rows that are not whole bytes, with the bits past the
    /// width set, as a filter's padding of an undelivered row sets them: they are not samples.
    #[test]
    fn the_bits_past_the_width_are_not_counted() {
        let (width, height) = (21_u32, 11_u32);
        let row_bytes = width.div_ceil(8) as usize;
        // A fixed pseudo-random grid, so every phase of a square against a byte occurs.
        let mut state = 0x2545_F491_u32;
        let mut packed = Vec::new();
        for _ in 0..height {
            for _ in 0..row_bytes {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                packed.push(state.to_be_bytes()[0]);
            }
        }
        let mut cleared = packed.clone();
        for row in cleared.chunks_mut(row_bytes) {
            *row.last_mut().unwrap() &= 0xF8;
        }
        for side in 2..=9 {
            let mut reduced = Reduced::new((width, height), side);
            for row in packed.chunks(row_bytes) {
                reduced.add_row(row);
            }
            assert_eq!(
                reduced.finish(),
                box_filter(&cleared, (width, height), side),
                "side {side}"
            );
        }
    }

    /// The bound a reduced decode is given, refused by name past it and at a reduction of zero.
    #[test]
    fn a_reduced_decode_is_bounded_by_its_own_numbers() {
        assert!(bilevel_admitted("CCITTFaxDecode", (21_600, 14_400), 21_600, 1).is_err());
        assert!(bilevel_admitted("CCITTFaxDecode", (21_600, 14_400), 21_600, 2).is_ok());
        assert!(bilevel_admitted("CCITTFaxDecode", (32_768, 32_768), 32_768, 2).is_err());
        assert!(bilevel_admitted("CCITTFaxDecode", (32_768, 32_768), 32_768, 3).is_ok());
        assert!(bilevel_admitted("CCITTFaxDecode", (32_768, 32_769), 32_768, 3).is_err());
        assert!(bilevel_admitted("JBIG2", (16, 16), 16, 0).is_err());
        // The answer is counted over the image's samples, not the filter's padded line: 32 776
        // columns of which 32 768 are the image's halve to 2^27 samples exactly, where the whole
        // line would be 8 192 × 4 past it.
        assert!(bilevel_admitted("CCITTFaxDecode", (32_776, 16_384), 32_768, 2).is_ok());
        assert!(bilevel_admitted("CCITTFaxDecode", (32_776, 16_384), 32_776, 2).is_err());
    }
}
