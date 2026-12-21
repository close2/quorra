//! `DCTDecode` (ISO 32000-2 §7.4.8): a JPEG codestream decoded by `zune-jpeg`, beside the codecs of
//! JBIG2, JPEG 2000 and CCITT.
//!
//! The frame's own markers decide what the dictionary cannot — the component count (ADR 0266),
//! the dimensions (ADR 0340), Table 13's colour transform and Adobe's marker, a `DNL` height — and
//! a frame with restart intervals, or one cut at its rows, is decoded in bands (`restart`,
//! `cut`) on the pool of the process decoding it.
//!
//! **Why here and not in `pdf-model`**: `zune-jpeg` carries `unsafe` of its own, and principle 3
//! says untrusted input never reaches it. The owner chose to confine it (`doc/questions/A1129`,
//! option 2), so the worker answers a [`crate::Request::Jpeg`] — the codestream and Table 13's
//! stated `/ColorTransform` — with the frame's samples as a [`crate::Jpeg`], and the crossing is
//! tested to answer what the same decode in place does. What stays in `pdf-model` is what a
//! dictionary decides: the colour key, the matte, the colour space.
//!
//! **`pdf-model` still decodes in place, through [`decode_in_place`]**, because the crossing measured
//! outside the page turn's bands, with a pool of workers too (ADRs 4283, 4323, 4504, 4562, 4563).
//! The worker decodes in the same bands on a pool of threads of its own, every frame cut at its
//! rows where it has no restart intervals, straight into a region it keeps across requests
//! (`Destination`; ADRs 4303, 4304, 4321, 4503, 4561).

pub(crate) mod cut;
pub(crate) mod restart;

use crate::protocol::{Jpeg, JpegOutput};

/// The most pixels a frame may state and be decoded: the bound `pdf-model` holds every image's
/// grid to, restated here because a frame's own grid is the one its samples are built on and the
/// pipe carries no invariants. At four bytes a pixel it is a gigabyte of raster.
pub(crate) const MAX_PIXELS: u64 = 1 << 28;

/// Where a frame may be decoded in bands, which is a question about the thread it is decoded on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bands {
    /// Whole, by the one decoder: what the bands are compared against.
    #[cfg(test)]
    None,
    /// At its restart intervals ([`restart`]), and nowhere else: a frame decoded among others.
    AtRestarts,
    /// At its restart intervals, or at the rows an entropy pass finds ([`cut`]) where it has none:
    /// a frame decoded alone.
    AtRestartsOrRows,
}

/// Where a decode writes a frame's raster: memory made for it, or memory its caller holds, which
/// in the worker is the region the parent reads the answer out of (`crate::region`).
///
/// **Writing into the region is what removes a copy** (ADR 4561). The worker decoded into a
/// vector of its own and then copied the eighty megabytes of `issue12841_reduced.pdf`'s frame into
/// the region, 32 ms on a kept region (ADR 4502); decoded where the parent reads it, the rows are
/// written once.
#[derive(Debug)]
pub(crate) enum Destination<'a> {
    /// A vector made to the raster's size.
    Made,
    /// The first bytes of `memory`; a raster longer than it is decoded into a vector instead.
    Given(&'a mut [u8]),
}

impl Destination<'_> {
    /// The same destination for one more attempt, where a first one declined.
    fn again(&mut self) -> Destination<'_> {
        match self {
            Self::Made => Destination::Made,
            Self::Given(memory) => Destination::Given(memory),
        }
    }
}

/// A raster where a [`Destination`] put it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Raster {
    /// In a vector made for it.
    Made(Vec<u8>),
    /// In the first this many bytes of the memory it was given.
    Given(usize),
}

impl Raster {
    /// The vector, where one was made; `None` for a raster written into given memory.
    pub(crate) fn made(self) -> Option<Vec<u8>> {
        match self {
            Self::Made(raster) => Some(raster),
            Self::Given(_) => None,
        }
    }
}

/// A decoded frame, its samples in it or written where its decode was told.
#[derive(Debug)]
#[cfg_attr(
    all(not(target_os = "linux"), not(test)),
    expect(
        dead_code,
        reason = "a region is the Linux worker's alone, so only it reads a frame written into one"
    )
)]
pub(crate) enum Delivered {
    /// The samples are the frame's own, [`Jpeg::samples`].
    Owned(Jpeg),
    /// The samples are the first `length` bytes of the memory the decode was given, and the
    /// frame's own [`Jpeg::samples`] are empty.
    Given {
        /// Everything of the answer but its samples.
        frame: Jpeg,
        /// How many bytes of the given memory the samples fill.
        length: usize,
    },
}

/// Undoes Adobe's APP14 transform 2, in place: four YCCK channels become the four CMYK ones.
///
/// §7.4.8 hands a `DCTDecode` codestream's syntax to ISO/IEC 10918, and the four-component
/// transform is Adobe's extension to it (APP14, `transform = 2`): the first three channels carry
/// a JFIF luminance-chrominance transform of the complements of the first three CMYK channels as
/// the encoder held them, and the fourth carries K unchanged. So undoing it is JFIF's own
/// YCbCr → RGB followed by that complement:
///
/// ```text
/// C = 255 − R    M = 255 − G    Y = 255 − B    K = K
/// ```
///
/// **What this delivers is the encoder's own sample convention, and nothing here decides
/// polarity.** Transform 2 and transform 0 must hand on the same four samples the encoder held,
/// which is what libjpeg's `ycck_cmyk_convert` also does. What a sample *means* is §8.9.5.2's
/// `/Decode` array, applied by `apply_decode_to_channels` one step later: under Table 87's
/// default `[0 1 0 1 0 1 0 1]` for `DeviceCMYK` a sample is read as the colourant it states, and a
/// producer whose encoder held its samples inverted says so with `/Decode [1 0 1 0 1 0 1 0]`. An
/// APP14 marker states the transform, never the polarity, so inverting here would undo such a
/// file's `/Decode` twice.
///
/// **Why not ask `zune-jpeg` for CMYK directly**: it has no `YCCK → CMYK` conversion. Its two
/// YCCK arms both go to RGB and composite the black channel in on the way, which throws away the
/// component §8.9.5.1 needs `/ColorSpace` to interpret. Asking for `YCCK` out takes the raw four.
///
/// The witness is outside this repository — a 92-page commercial catalogue whose every page is one
/// such image, and which drew nothing at all until this (`doc/todo/28`).
fn ycck_to_cmyk(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let (Some(y), Some(cb), Some(cr)) = (
            pixel.first().copied(),
            pixel.get(1).copied(),
            pixel.get(2).copied(),
        ) else {
            continue;
        };
        let [red, green, blue] = jfif_inverse(y, cb, cr);
        if let Some(three) = pixel.get_mut(..3) {
            three.copy_from_slice(&[
                255_u8.saturating_sub(red),
                255_u8.saturating_sub(green),
                255_u8.saturating_sub(blue),
            ]);
        }
    }
}

/// Undoes §7.4.8's Table 13 three-component transform, in place: `YCbCr` channels become `RGB`.
///
/// > If the image has three colour components, RGB values shall be transformed to YCbCr before
/// > encoding and from YCbCr to RGB after decoding.
///
/// `zune-jpeg` does this itself for every frame it reads *as* `YCbCr`, and it is the whole of
/// what this filter's default case asks for — so the only samples that reach here are a frame
/// the decoder read as already `RGB` (its component identifiers spell the three letters) over
/// which Table 13 says the transform applies, by the marker, the entry or the default.
/// [`decode`] has that reading.
fn ycbcr_to_rgb(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<3>().0 {
        let (Some(y), Some(cb), Some(cr)) = (
            pixel.first().copied(),
            pixel.get(1).copied(),
            pixel.get(2).copied(),
        ) else {
            continue;
        };
        pixel.copy_from_slice(&jfif_inverse(y, cb, cr));
    }
}

/// One sample through ITU-T T.871's inverse of the JFIF luminance-chrominance transform.
///
/// The one implementation of it in this crate, because both of Table 13's transforms are built
/// on it: the three-component one is this and nothing else, and the four-component one is this
/// over the first three channels with the inversion an Adobe four-component JPEG assumes left in
/// place ([`ycck_to_cmyk`] says why that inversion is not undone).
///
/// The clamp is the standard's own, since the transform's range exceeds a byte.
fn jfif_inverse(y: u8, cb: u8, cr: u8) -> [u8; 3] {
    let (y, cb, cr) = (f32::from(y), f32::from(cb) - 128.0, f32::from(cr) - 128.0);
    #[expect(
        clippy::cast_possible_truncation,
        // not a repair: a colour this reader converted, quantised to a byte, not a value the file
        // states.
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 in the same expression, which is what makes it a byte"
    )]
    let clamp = |value: f32| value.clamp(0.0, 255.0).round() as u8;
    [
        clamp(1.402_f32.mul_add(cr, y)),
        clamp((-0.714_136_f32).mul_add(cr, (-0.344_136_f32).mul_add(cb, y))),
        clamp(1.772_f32.mul_add(cb, y)),
    ]
}

/// Whether §7.4.8's Table 13 says a codestream's samples are to be transformed, where it says.
///
/// `None` is the ranking ending without an answer, and the codestream's own declaration answers
/// there — which is what the decoder inferred. Two things produce it: a component count Table 13
/// describes nothing for, and a marker code naming a channel count the frame does not have. The
/// clause's third case is not one of them: its default is stated and obeyed whatever the frame's
/// component identifiers spell (ADR 2468).
///
/// The ranking is the clause's, in its order:
///
/// - **The marker.** "\[T]he colours shall be transformed, or not, after the DCT decoding has
///   been performed according to the value provided in the encoded data and the value of this
///   dictionary entry shall be ignored." The *value* is Adobe's rather than Table 13's, which is
///   what §7.4.8 defers to Adobe Technical Note #5116 for — 0 is no transformation, 1 names a
///   three-channel one and 2 a four-channel one — and a code naming a channel count the frame
///   does not have states nothing about this frame.
/// - **The entry**, "\[i]f the Adobe-defined marker code in the encoded data indicating the
///   ColorTransform value is not present". Its values *are* Table 13's, and Table 13 states them
///   in terms of the frame: 1 is `YCbCr → RGB` for three components and `YCbCrK → CMYK` for
///   four, 0 is "No transformation", and the option "shall be ignored if the image has one or
///   two colour components".
/// - **The default**, with neither: "1 if the image has three components and 0 otherwise".
#[expect(
    clippy::doc_markdown,
    reason = "verbatim quotations: Table 13 spells ColorTransform without backticks"
)]
fn colour_transform(data: &[u8], components: u8, stated: Option<i64>) -> Option<bool> {
    // "This option shall be ignored if the image has one or two colour components", and a count
    // outside three and four is one no part of Table 13 describes.
    if components != 3 && components != 4 {
        return None;
    }
    match adobe_transform(data) {
        Some(0) => return Some(false),
        Some(1) => return (components == 3).then_some(true),
        Some(2) => return (components == 4).then_some(true),
        // A code Adobe's marker does not define says nothing, and the entry is still ignored:
        // the marker "indicating the ColorTransform value" is present.
        Some(_) => return None,
        None => {}
    }
    // Table 13 gives the entry two values and describes no others, so an entry stating anything
    // else has specified no transformation code and falls through to the default — the same
    // reading ADR 1177 gave a producer who writes the name where §7.4.1 puts no parameter.
    //
    // With no entry either, the clause's own default governs: "1 if the image has three
    // components and 0 otherwise". It does so whatever the frame's component identifiers spell,
    // `R`, `G`, `B` included — no clause of ISO 32000-2 or of ISO/IEC 10918-1 gives an identifier
    // a meaning (ADR 2468).
    match stated {
        Some(0) => Some(false),
        Some(1) => Some(true),
        _ => Some(components == 3),
    }
}

/// The transform code of a `DCTDecode` codestream's Adobe `APP14` marker segment, if it has one.
///
/// Walks ISO/IEC 10918-1's marker segments to the first scan rather than searching for bytes,
/// for the reason [`defined_number_of_lines`] and `filter::jpeg_extent` do: an `APPn` segment
/// may carry an entire second JPEG, whose own `APP14` is not this image's. Only a segment
/// beginning with Adobe's `Adobe` identifier counts, which is the same test the decoder makes.
fn adobe_transform(data: &[u8]) -> Option<u8> {
    /// Walks the header segments, answering `None` on a codestream that runs out or is not one.
    fn walk(data: &[u8]) -> Option<u8> {
        if data.get(..2)? != [0xFF, 0xD8] {
            return None;
        }
        let mut at = 2_usize;
        loop {
            // A marker is a run of `FF` and the byte after it.
            if data.get(at)? != &0xFF {
                return None;
            }
            while data.get(at) == Some(&0xFF) {
                at = at.checked_add(1)?;
            }
            let marker = *data.get(at)?;
            at = at.checked_add(1)?;
            match marker {
                // `SOS`: everything after this is entropy-coded data, and a header segment
                // cannot follow it.
                0xDA => return None,
                // The standalone markers, which carry no length.
                0x01 | 0xD0..=0xD9 => continue,
                _ => {}
            }
            // The two-byte length counts itself.
            let length = usize::from(u16::from_be_bytes([
                *data.get(at)?,
                *data.get(at.checked_add(1)?)?,
            ]));
            let payload = data.get(at.checked_add(2)?..at.checked_add(length)?)?;
            // `Adobe`, a two-byte version, two-byte `flags0`, two-byte `flags1`, then the
            // transform byte — so a segment too short to hold one is not the marker either.
            if marker == 0xEE && payload.get(..5) == Some(b"Adobe") {
                return payload.get(11).copied();
            }
            at = at.checked_add(length)?;
        }
    }

    walk(data)
}

/// The offset of the next `FF` at or after `from`, or `None` where the data ends without one.
///
/// **This is where the walk over a codestream's entropy-coded data spends nearly all of its
/// time, and the byte it looks for is rare.** ISO/IEC 10918-1 section B.1.1.5 has an encoder
/// stuff a zero byte after every `FF` its entropy coder produces, so inside a scan the byte
/// stands only at a restart, at a stuffed pair, or at the marker that ends the scan — a few
/// thousand places in a five-megabyte photograph, against five million bytes that are none of
/// them. A byte-at-a-time loop therefore pays a bounds check and a branch per byte for an answer
/// it gets every few thousand: the walk cost 70.1 M instructions of interpreting a
/// five-megapixel photograph's page and reading eight bytes at a time costs 20.6 M
/// (ADR 1271, `examples/callgrind_interpret`).
///
/// The word test is the classic one for a zero byte: `x - 0x0101…` borrows into the high bit of
/// a lane only where that lane is zero, so `(x - 0x0101…) & !x & 0x8080…` is non-zero exactly
/// when some lane of `x` is zero. Applied to the complement of the data, a zero lane is an `FF`.
/// The lane itself is then found by looking, so that a word the test lets through costs a second
/// look rather than a wrong answer.
fn next_ff_byte(data: &[u8], from: usize) -> Option<usize> {
    /// One in every byte lane.
    const ONES: u64 = u64::from_ne_bytes([0x01; 8]);
    /// The high bit of every byte lane.
    const HIGHS: u64 = u64::from_ne_bytes([0x80; 8]);

    let tail = data.get(from..)?;
    let (words, rest) = tail.as_chunks::<8>();
    let mut at = from;
    for chunk in words {
        let bytes = u64::from_ne_bytes(*chunk);
        let holes = !bytes;
        if holes.wrapping_sub(ONES) & bytes & HIGHS != 0
            && let Some(offset) = chunk.iter().position(|&byte| byte == 0xFF)
        {
            return at.checked_add(offset);
        }
        at = at.checked_add(8)?;
    }
    let offset = rest.iter().position(|&byte| byte == 0xFF)?;
    at.checked_add(offset)
}

/// One `FF` inside a scan, or the marker that ends it: where the `FF` stands, the code after
/// any fill bytes, and the offset after that code.
#[derive(Debug, Clone, Copy)]
struct ScanMarker {
    opens: usize,
    code: u8,
    resumes: usize,
}

/// What one walk over a codestream's first scan finds, which is everything its two readers
/// need: the `DNL` that may end it ([`defined_number_of_lines`]) and its restart intervals
/// (`restart::layout`). One walk serves both, so the 9.4 M instructions a walk over a
/// five-megapixel photograph's entropy-coded data costs are paid once before any band starts
/// rather than twice (ADR 1457).
#[derive(Debug)]
pub(crate) struct FirstScan {
    /// Where the last frame header before the scan states `Y`.
    y_at: Option<usize>,
    /// Where the scan's entropy-coded data begins, after its header.
    data_starts: usize,
    /// The restart markers inside the data, in order, as far as the frame has room for them.
    ///
    /// **Restart markers only, and at most one for each of the frame's MCUs** (review 2313 S02,
    /// ADR 3952). A stuffed `FF 00` is a byte of data (T.81 F.1.2.3), which the cut removes as it
    /// copies, so recording each one cost 24 bytes for every two of input — twelve times a
    /// `DCTDecode` stream, before `MAX_PIXELS` had read the grid. A restart marker ends an
    /// interval of at least one MCU (B.2.4.4's `Ri`), so a frame of `m` MCUs states at most `m`,
    /// one after its last interval included; past that, [`Self::restarts_overflow`]
    /// says so and the walk records nothing more, which bounds the vector by the grid the decode
    /// is bounded by in its turn.
    restarts: Vec<ScanMarker>,
    /// Whether the scan held more restart markers than [`Self::restarts`] has room for.
    restarts_overflow: bool,
    /// Whether a stuffed `00` followed fill bytes (`FF FF 00`), which the cut does not take.
    filled_stuffing: bool,
    /// The marker that ends the scan, or `None` where the data ends first.
    ends: Option<ScanMarker>,
}

/// How many restart markers a frame whose header at `y_at` states its grid can hold: one for each
/// of its MCUs, with an MCU never smaller than one 8 x 8 block (T.81 A.2), and a `Y` of zero —
/// T.81 B.2.5's `DNL` — read as the most lines [`MAX_PIXELS`] admits at that width.
///
/// **A grid past [`MAX_PIXELS`] has room for none** (ADR 6446). The decode refuses such a frame
/// (`within_bounds`), so a marker recorded for it is never read, and the room the header states —
/// 8192 x 8192 MCUs for a 65535 x 65535 frame, 24 bytes each — would be paid before that refusal.
/// Every frame with room is one the decode admits, whose MCUs are about `MAX_PIXELS / 64`.
fn restart_room(data: &[u8], y_at: Option<usize>) -> usize {
    let field = |at: usize| -> Option<u64> {
        Some(u64::from(u16::from_be_bytes([
            *data.get(at)?,
            *data.get(at.checked_add(1)?)?,
        ])))
    };
    let Some((lines, width)) = y_at.and_then(|at| Some((field(at)?, field(at.checked_add(2)?)?)))
    else {
        return 0;
    };
    let lines = if lines == 0 {
        // not a repair: a width of zero holds no MCU, so it has room for no marker.
        MAX_PIXELS.checked_div(width).unwrap_or(0).min(65_535)
    } else {
        lines
    };
    if width.saturating_mul(lines) > MAX_PIXELS {
        return 0;
    }
    let mcus = width.div_ceil(8).saturating_mul(lines.div_ceil(8));
    // not a repair: a count past the address space is no bound this walk can reach.
    usize::try_from(mcus).unwrap_or(usize::MAX)
}

/// Walks a codestream's marker segments to its first scan and that scan's entropy-coded data
/// to the marker that ends it, or `None` for a codestream with no scan, one whose `EOI` comes
/// first, or one whose data ends inside a run of fill bytes.
pub(crate) fn first_scan(data: &[u8]) -> Option<FirstScan> {
    if data.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let field = |at: usize| -> Option<u16> {
        Some(u16::from_be_bytes([
            *data.get(at)?,
            *data.get(at.checked_add(1)?)?,
        ]))
    };
    let mut y_at = None;
    let mut at = 2usize;
    loop {
        // A marker is a run of `FF` and the byte after it.
        while data.get(at) == Some(&0xFF) {
            at = at.checked_add(1)?;
        }
        let code = *data.get(at)?;
        at = at.checked_add(1)?;
        match code {
            // End of image, before any scan.
            0xD9 => return None,
            // Markers 10918-1 gives no length: TEM, a second SOI, the restarts.
            0x01 | 0xD8 | 0xD0..=0xD7 => {}
            _ => {
                let length = usize::from(field(at)?);
                if length < 2 {
                    return None;
                }
                // Every frame header — baseline, extended, progressive, lossless, and their
                // arithmetic-coded forms — puts `P` then `Y` after its length.
                if matches!(code, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                    y_at = Some(at.checked_add(3)?);
                }
                at = at.checked_add(length)?;
                if code != 0xDA {
                    continue;
                }
                // The first scan's entropy-coded data: inside it, `FF` is followed only by a
                // stuffed `00` or a restart marker. The next marker is what ends the scan.
                let data_starts = at;
                let room = restart_room(data, y_at);
                let mut restarts = Vec::new();
                let mut restarts_overflow = false;
                let mut filled_stuffing = false;
                loop {
                    let Some(opens) = next_ff_byte(data, at) else {
                        return Some(FirstScan {
                            y_at,
                            data_starts,
                            restarts,
                            restarts_overflow,
                            filled_stuffing,
                            ends: None,
                        });
                    };
                    at = opens.checked_add(1)?;
                    while data.get(at) == Some(&0xFF) {
                        at = at.checked_add(1)?;
                    }
                    let marker = ScanMarker {
                        opens,
                        code: *data.get(at)?,
                        resumes: at.checked_add(1)?,
                    };
                    at = marker.resumes;
                    match marker.code {
                        0x00 => filled_stuffing |= marker.resumes != opens.saturating_add(2),
                        0xD0..=0xD7 if restarts.len() < room => restarts.push(marker),
                        0xD0..=0xD7 => restarts_overflow = true,
                        _ => {
                            return Some(FirstScan {
                                y_at,
                                data_starts,
                                restarts,
                                restarts_overflow,
                                filled_stuffing,
                                ends: Some(marker),
                            });
                        }
                    }
                }
            }
        }
    }
}

/// The number of lines a codestream's first scan ends by defining, and where the frame header
/// states it.
///
/// §7.4.8 puts a JPEG's dimensions in the encoded data — "\[t]he values of these parameters,
/// which include the dimensions of the image […] shall be stored in the encoded data" — and
/// ISO/IEC 10918-1 gives the encoded data two places to state its number of lines: the frame
/// header's `Y`, and a `DNL` marker segment at the end of the first scan, which section B.2.5 of that
/// standard describes as defining *or redefining* `Y`. A frame header of `Y = 0` means the lines
/// are the `DNL`'s to define; a scanner that does not know the page length when it writes the
/// header writes `0` or `65535` there and the true count after the data. `zune-jpeg` reads the
/// header only: it refuses a `DNL` it meets before the scan and, meeting one after the scan's
/// data, pads the frame header's grid — so a 2480 × 3486 letter was drawn as the top five per
/// cent of a 2480 × 65535 image with grey below it, and both reference renderers drew the letter
/// (`poppler-61994-0.pdf`, `batch5/poppler`, ADR 0795).
///
/// Read off [`FirstScan`]'s walk — 10918-1's byte stuffing makes the end of entropy-coded data
/// findable without decoding, exactly as `pdf_syntax`'s `jpeg_extent` finds `EOI` — and `None`
/// for a codestream whose first scan is not followed by a `DNL`, which is nearly every one.
/// `Some` is the offset of the frame header's two-byte `Y`, the `DNL`'s `NL`, and the byte range
/// of the `DNL` segment itself, from the `FF` that opens it to the end of `NL`.
fn defined_number_of_lines(
    data: &[u8],
    scan: &FirstScan,
) -> Option<(usize, u16, std::ops::Range<usize>)> {
    let ends = scan.ends?;
    if ends.code != 0xDC {
        return None;
    }
    // `DNL`: the code, a length of 4, then `NL`, which 10918-1 bounds to 1..=65535.
    let code_at = ends.resumes.checked_sub(1)?;
    let lines = u16::from_be_bytes([
        *data.get(code_at.checked_add(3)?)?,
        *data.get(code_at.checked_add(4)?)?,
    ]);
    let closes = code_at.checked_add(5)?;
    (lines != 0).then_some((scan.y_at?, lines, ends.opens..closes))
}

/// The codestream as the decoder should read it: `Y` set to what the `DNL` defined, and the
/// `DNL` segment itself taken out.
///
/// `zune-jpeg` sizes the frame from the header alone, so the one way to have it decode the
/// number of lines the encoded data actually states is to write that number where it reads —
/// and it refuses a `DNL` marker it meets ("Parsing of the following header `DNL` is not
/// supported"), so once `Y` carries the count the segment that carried it is removed; a frame
/// whose header and `DNL` already agree still needs that. Borrowed and untouched for the
/// codestreams that state no `DNL`, which is nearly all of them; a copy six bytes shorter for
/// the rest. See [`defined_number_of_lines`], which reads `scan`, the walk of `data`.
pub(crate) fn frame_as_defined<'a>(
    data: &'a [u8],
    scan: Option<&FirstScan>,
) -> std::borrow::Cow<'a, [u8]> {
    let Some((y_at, lines, dnl)) = scan.and_then(|scan| defined_number_of_lines(data, scan)) else {
        return std::borrow::Cow::Borrowed(data);
    };
    let mut defined = Vec::with_capacity(data.len());
    // not a repair: a slice cut at marker offsets this reader found, not a value the file states.
    defined.extend_from_slice(data.get(..dnl.start).unwrap_or(data));
    defined.extend_from_slice(data.get(dnl.end..).unwrap_or_default());
    if let Some(field) = defined.get_mut(y_at..y_at.saturating_add(2)) {
        field.copy_from_slice(&lines.to_be_bytes());
    }
    std::borrow::Cow::Owned(defined)
}

/// Decodes §7.4.8's `DCTDecode` codestream.
///
/// # The dictionary's `/Width` and `/Height` do not have to agree with the codestream's
///
/// Table 87 requires both of them and a producer that writes two different numbers has written
/// a file no clause describes. What §7.4.8 does say is where a JPEG's own dimensions live, and
/// it puts them in the data:
///
/// > The values of these parameters, which include the dimensions of the image and the number
/// > of components per sample, are entirely under the control of the encoder and shall be
/// > stored in the encoded data. DCTDecode may obtain the parameter values it requires directly
/// > from the encoded data.
///
/// So the samples arrive on the codestream's grid and there is no second reading of them
/// available. The dictionary's numbers cost nothing to disagree with, because §8.9.5.1 puts
/// every image in the same place whatever its resolution — "the unit square of user space,
/// bounded by user coordinates (0, 0) and (1, 1), corresponds to the boundary of the image in
/// image space" — which is the same sentence §8.9.6.3 leans on when it lets an explicit mask
/// and its base image have different `/Width` and `/Height` outright. A grid is a sampling
/// density here and not a size on the page.
///
/// **This used to refuse the image outright**, on a comment saying the two "must agree,
/// because the display list carries the dictionary's and the samples carry the JPEG's". The
/// display list has carried the raster's own grid since a reduced JPEG 2000 decode needed it
/// to, so the premise had expired; the refusal cost a whole photograph where the disagreement
/// was one row of 1227 (`pdfCabinetOfHorrors/veraPDFHiResChangedHeight.pdf`, whose stated
/// defect is exactly that).
///
/// Compare §7.4.9, where the same disagreement is still a refusal and should be: that clause
/// states the constraint this one does not — "Width and Height shall match the corresponding
/// width and height values in the JPEG 2000 data".
///
/// The decoder options every `DCTDecode` codestream in this crate is read with.
///
/// **What this exists for is a single number, and it is a budget rather than a format limit.**
/// `zune-jpeg`'s `DecoderOptions` default a frame to 16384 samples in each axis, and §7.4.8 puts
/// no ceiling anywhere:
///
/// > The values of these parameters, which include the dimensions of the image and the number of
/// > components per sample, are entirely under the control of the encoder and shall be stored in
/// > the encoded data.
///
/// ISO/IEC 10918-1 gives each axis sixteen bits, so 65535 is the largest a codestream can *say*
/// and there is nothing below it for a reader to enforce on the clause's behalf. What bounds this
/// crate is [`MAX_PIXELS`], which is an allocation this crate makes and has its argument written
/// beside it — and a library default that fires first has answered a question this project
/// answers deliberately. The witness is a crawled full-page scan 28341 rows tall, refused as
/// `Image height 28341 greater than height limit 16384` and drawn as a blank sheet where three
/// reference renderers agree (ADR 0454); 28341 × its width is far inside [`MAX_PIXELS`].
///
/// The bomb the default was written against is refused by [`MAX_PIXELS`] for the reason it
/// always was: a frame of 65535 by 65535 is 4.29 G samples against a budget of 268 M.
pub(crate) fn jpeg_options() -> zune_jpeg::zune_core::options::DecoderOptions {
    /// The largest either axis of a JPEG frame can state, from ISO/IEC 10918-1's two-byte
    /// number of lines and samples per line.
    const AXIS: usize = 0xFFFF;

    zune_jpeg::zune_core::options::DecoderOptions::default()
        .set_max_width(AXIS)
        .set_max_height(AXIS)
}

/// # Table 13's `/ColorTransform`, and which of its three cases `stated` reaches
///
/// `stated` is the entry as the filter's parameter dictionary writes it, or `None` where it
/// writes none. §7.4.8's Table 13 ranks three cases and this function executes all three:
///
/// > If the encoding algorithm has inserted the Adobe-defined marker code in the encoded data
/// > indicating the ColorTransform value, then the colours shall be transformed, or not, after
/// > the DCT decoding has been performed according to the value provided in the encoded data and
/// > the value of this dictionary entry shall be ignored. If the Adobe-defined marker code in
/// > the encoded data indicating the ColorTransform value is not present then the value
/// > specified in this dictionary entry will be used. If the Adobe-defined marker code (APP14)
/// > in the encoded data indicating the ColorTransform value is not present and this dictionary
/// > entry is not present in the filter dictionary then the default value of ColorTransform
/// > shall be 1 if the image has three components and 0 otherwise.
///
/// An `APP14` segment therefore silences the entry, which [`adobe_transform`] is here to detect:
/// `zune-jpeg` reads the marker's value but reports it through the same `input_colorspace()` it
/// reports its own defaults through — a three-component frame is `YCbCr` whether the marker said
/// so or was absent — so the marker has to be read off the codestream separately or the clause's
/// three cases cannot be told apart. [`colour_transform`] is the ranking.
///
/// What the entry asks for is stated in terms of the frame's component count — "If the image
/// has three colour components, RGB values shall be transformed to YCbCr before encoding and
/// from YCbCr to RGB after decoding. If the image has four components, CMYK values shall be
/// transformed to YCbCrK before encoding and from YCbCrK to CMYK after decoding" — and a
/// sentence above both takes the small counts out: "This option shall be ignored if the image
/// has one or two colour components".
///
/// **The marker, the entry and the default are all honoured over the frame's component
/// identifiers.** A three-component frame whose identifiers spell `R`, `G`, `B` is read by
/// `zune-jpeg` as already transformed, and no clause of ISO 32000-2 or of ISO/IEC 10918-1 gives
/// an identifier any meaning — the convention is `libjpeg`'s, and a convention no standard
/// defines does not outrank a value this clause reads. With neither marker nor entry the
/// clause's default of 1 applies to such a frame as to any other three-component one, and the
/// samples are transformed here ([`ycbcr_to_rgb`]) because the decoder will not (ADR 2468).
///
#[expect(
    clippy::doc_markdown,
    reason = "verbatim quotations: Table 13 spells ColorTransform and YCbCrK without backticks"
)]
///
/// # Where it runs
///
/// In the worker, whole, under the worker's processor-time budget and address-space ceiling; in
/// a process that decodes in place ([`crate::Isolation::InProcess`]), in bands where `bands`
/// admits them, under [`crate::decode_here_within`]'s budget. Either way the answer is the same
/// samples, because the bands' answer is the whole decoder's (`restart`, `cut`).
///
/// # Errors
///
/// The decoder's refusal, in a sentence: the headers or the data refused, a frame stating no
/// samples, or a grid past [`MAX_PIXELS`] or past the `admitted` samples, four to a pixel, the
/// worker deciding it was sized for.
pub(crate) fn decode(
    data: &[u8],
    stated: Option<i64>,
    bands: Bands,
    admitted: u64,
) -> Result<Jpeg, String> {
    match decode_to(data, stated, bands, admitted, Destination::Made)? {
        Delivered::Owned(jpeg) => Ok(jpeg),
        // Unreachable in fact: nothing is written into given memory where none was given.
        Delivered::Given { .. } => Err("JPEG data: written where no memory was given".to_owned()),
    }
}

/// [`decode`], with the raster written into `into` where the frame is one the decoder is asked
/// for as RGBA directly and the raster fits it (ADR 4561); every other frame is answered in a
/// vector of its own, as [`decode`] answers it.
///
/// # Errors
///
/// [`decode`]'s.
pub(crate) fn decode_to(
    data: &[u8],
    stated: Option<i64>,
    bands: Bands,
    admitted: u64,
    destination: Destination<'_>,
) -> Result<Delivered, String> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;

    // One walk over the first scan serves the `DNL`, the restart intervals and the bands' bits;
    // a `DNL` taken out moves what follows it, so its copy is walked again (ADR 1457).
    let walked = first_scan(data);
    let data = frame_as_defined(data, walked.as_ref());
    let scan = match &data {
        std::borrow::Cow::Borrowed(_) => walked,
        std::borrow::Cow::Owned(defined) => first_scan(defined),
    };
    // `ZCursor` is the reader `zune-jpeg` wants; a bare slice does not implement its
    // trait because the decoder needs to seek.
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(&*data),
        jpeg_options(),
    );
    decoder
        .decode_headers()
        .map_err(|e| format!("JPEG headers: {e}"))?;
    let info = decoder
        .info()
        .ok_or_else(|| "JPEG has no frame".to_owned())?;
    let grid = (u32::from(info.width), u32::from(info.height));
    // A frame stating no samples in either axis is not an image at all, and the loops below
    // would answer it with an empty raster rather than saying so. `zune-jpeg` refuses it at the
    // header today — "Image width or height is set to zero, cannot continue" — so this states
    // the bound where the grid is chosen rather than being the only thing enforcing it.
    if info.width == 0 || info.height == 0 {
        return Err(format!("JPEG frame is {}x{}", info.width, info.height));
    }
    // The dictionary's grid passed `pdf-model`'s bound; this one has not, and since the samples
    // are built on it rather than on the dictionary's it is the one that decides what this
    // allocates. A codestream may state up to 65535 in each axis.
    within_bounds(as_decoded(&data, grid, info.components), 4, admitted)?;
    // **Four components stay four**, whichever of the two ways a codestream spells them.
    //
    // `zune-jpeg`'s default output is RGB, and its own conversions for both four-component inputs
    // composite the black channel away — which is exactly what §8.9.5.1 must not have: the
    // dictionary's `/ColorSpace` is what interprets the components, and a decoder that had
    // already turned them into three has answered the clause's question for it.
    //
    // `CMYK` is Adobe's APP14 transform 0 and needs only asking. `YCCK` is transform 2, where the
    // first three channels are a luminance-chrominance transform of the other three and the
    // fourth is carried alongside — and asking for `YCCK` out gets the four *raw* channels, which
    // is why the conversion below is here rather than in the decoder.
    //
    // **The frame's component count decides this, and the APP14 transform code does not**
    // (ADR 0266). §7.4.8 says
    // where the number comes from:
    //
    // > The values of these parameters, which include the dimensions of the image and the number
    // > of components per sample, are entirely under the control of the encoder and shall be
    // > stored in the encoded data.
    //
    // and Table 13 states the transform in terms of that number rather than the other way round —
    // "If the image has four components, CMYK values shall be transformed to YCbCrK before
    // encoding and from YCbCrK to CMYK after decoding" — so transform 0, "No transformation",
    // says only that nothing was applied. `zune-jpeg` maps it to `CMYK` at the marker and
    // *defers* the correction to a three-component `RGB` until it reads the frame, so
    // `input_colorspace()` is provisional here and `info.components` is not. Asking a
    // three-component codestream for four components made every such image an
    // `Unimplemented colorspace mapping from RGB to CMYK` — 21 images over four documents of a
    // 4000-document web sample, whole photographs lost (ADR 0266).
    let input = decoder.input_colorspace();
    let four = info.components == 4 && matches!(input, Some(ColorSpace::CMYK | ColorSpace::YCCK));
    // Table 13's ranking, in the order the clause states it: the Adobe `APP14` segment, then the
    // filter's parameter dictionary, then the clause's own default. `None` is where the ranking
    // reaches its end without an answer, and there the codestream's own declaration is what
    // decides — which is `zune-jpeg`'s inference, already in `input`. ADR 1183.
    let transform = colour_transform(&data, info.components, stated);
    // Where this crate applies the transform rather than the decoder, the decoder is asked for the
    // frame's own components untouched — which `zune-jpeg` gives when the space asked for out is
    // the one it read in, since an input and an output that agree are a copy to it. That is every
    // four-component frame, and a three-component one whose transform this crate is about to
    // decide against the decoder's own reading.
    //
    // **A three-component frame's `input_colorspace()` is provisional and its untouched space is
    // therefore named rather than echoed**: the Adobe marker's transform 0 maps to `CMYK` at the
    // marker and is corrected to `RGB` only once the frame has been read (ADR 0266), so echoing
    // it here would ask a three-channel decode for four channels — which is not a conversion the
    // decoder has. `RGB` is the corrected answer in that case and in the identifiers' case alike,
    // and `YCbCr` in the remaining one.
    //
    // **Why the space is chosen here rather than left to the decoder.** `zune-jpeg` converts to
    // RGB by default, and for a four-component codestream that is a CMYK to RGB conversion of its
    // own — `blinn_8x8(c, k)`, `(1 − C)(1 − K)` on samples it assumes are stored inverted, the
    // convention a standalone Adobe CMYK JPEG follows. That is a second route from colour to
    // pixels, which trap 6 in `doc/HANDOVER.md` forbids outright (`ColourSpace::to_rgb` is the only
    // place a colour becomes RGB), and inside a PDF the polarity is not the marker's to state:
    // §8.9.5.2's `/Decode` says what a sample means, and §7.4.8 defers to Adobe Technical Note
    // #5116 for markers and the colour transform only. `cmykjpeg.pdf` is the corpus witness: an
    // Adobe-marked four-component JPEG with no `/Decode`, whose sky comes out black when its
    // samples are read as inverted and is the photograph all four references draw when they are
    // read as the clause states. So a CMYK codestream is asked for as CMYK and converted where
    // every other colour is.
    let untouched = if four {
        input
    } else if info.components == 3
        && (transform == Some(false) || (transform == Some(true) && input == Some(ColorSpace::RGB)))
    {
        Some(if input == Some(ColorSpace::YCbCr) {
            ColorSpace::YCbCr
        } else {
            ColorSpace::RGB
        })
    } else {
        None
    };
    if let Some(space) = untouched {
        decoder.set_options(jpeg_options().jpeg_set_out_colorspace(space));
    }

    let components = decoder
        .output_colorspace()
        .map_or(3, |space| space.num_components());
    // **Where the decoder can write this crate's raster itself, it is asked to.** The loops
    // below exist to widen the decoder's components into the four-byte pixels the display list
    // carries, and for a frame whose components the decoder is converting anyway that widening
    // is work done twice: `zune-jpeg` holds a `YCbCr → RGBA` and a `Luma → RGBA` beside the
    // three-channel forms — the same arithmetic, writing four lanes instead of three — so
    // asking for the four saves a second buffer, the pass that fills it and the pass that
    // clears it. It is 10.6% of interpreting a five-megapixel photograph's page (ADR 1271).
    //
    // Only where the decoder is converting: a frame this crate takes `untouched` is one whose
    // samples Table 13 says are *not* the decoder's to transform, and `zune-jpeg` has no
    // four-lane copy for those in any case. Four-component frames stay four for the reason
    // above — they are `/ColorSpace`'s to interpret.
    let direct = untouched.is_none()
        && matches!(components, 1 | 3)
        && matches!(input, Some(ColorSpace::Luma | ColorSpace::YCbCr));
    // **And it is asked of a decoder that has not read the headers yet**, which is not a
    // formality: `zune-jpeg` chooses its colour-conversion function while it reads them, and
    // `set_options` after that changes the shape of the output buffer without changing the
    // function that fills it. Asking the decoder above would have had a three-lane conversion
    // write into a four-lane raster — every row three quarters written and its colours walking
    // along it — and the instrument would have called it faster, because it is. The second
    // decoder re-reads the marker segments, which is a walk over a few hundred bytes; the
    // scan's data is still read once. ADR 1271.
    //
    // **And where its restart intervals allow, the frame is decoded in bands beside each other**,
    // each band a codestream of its own and the whole frame the one decoder's answer whenever the
    // codestream is not one `restart` admits (ADR 1433), or the rows an entropy pass finds where
    // nothing else of the page is decoding beside it (`cut`, ADR 1481): [`in_bands`].
    //
    // **A direct frame is written where `into` says**, in bands or whole (ADR 4561). Its raster is
    // final as the decoder writes it: neither of Table 13's conversions below applies to a frame
    // read as `Luma` or `YCbCr` and asked for as RGBA, and four lanes a pixel is the raster.
    let stated_components = usize::from(info.components);
    let mut pixels = if direct {
        match direct_raster(&data, scan.as_ref(), bands, destination)? {
            Raster::Made(raster) => raster,
            Raster::Given(length) => {
                return Ok(Delivered::Given {
                    frame: Jpeg {
                        samples: Vec::new(),
                        components,
                        stated_components,
                        grid,
                        window: None,
                    },
                    length,
                });
            }
        }
    } else {
        decoder.decode().map_err(|e| format!("JPEG data: {e}"))?
    };
    // Table 13's transform, in the two places it is this crate's to apply rather than the
    // decoder's. Four components always, because the decoder has no `YCCK → CMYK` of its own;
    // three only where the decoder read the frame as already transformed and the clause says
    // otherwise, which is [`colour_transform`]'s reading.
    //
    // Both arms are gated on the count the samples are actually on, for the reason the first was
    // when it was the only one: a *three*-component frame the decoder resolved to `YCbCr` would
    // have a `chunks_exact_mut(4)` walked across its pixel boundaries rather than refused.
    // not a repair: `None` is Table 13's ranking ending without an answer, where the
    // codestream's own declaration — the decoder's `input` — answers ([`colour_transform`]).
    if components == 4 && transform.unwrap_or(input == Some(ColorSpace::YCCK)) {
        ycck_to_cmyk(&mut pixels);
    } else if components == 3 && transform == Some(true) && input == Some(ColorSpace::RGB) {
        ycbcr_to_rgb(&mut pixels);
    }
    let count = usize::from(info.width).saturating_mul(usize::from(info.height));
    // How many channels the decoder wrote for each pixel: four wherever it was asked for the
    // raster directly, and the frame's own component count otherwise.
    let delivered = if direct { 4 } else { components };
    // A buffer that is already four channels a pixel *is* the raster, and moving it into
    // another one of the same size would be a copy for nothing. `zune-jpeg` sizes its output as
    // the frame's grid times the channels asked for, so the length is the test for that.
    if delivered == 4 && pixels.len() == count.saturating_mul(4) {
        return Ok(Delivered::Owned(Jpeg {
            samples: pixels,
            components,
            stated_components,
            grid,
            window: None,
        }));
    }

    Ok(Delivered::Owned(Jpeg {
        samples: widened(&pixels, count, delivered)?,
        components,
        stated_components,
        grid,
        window: None,
    }))
}

/// A frame the decoder is asked for as RGBA directly, in bands where `bands` and the codestream
/// admit them ([`in_bands`]) and whole by the one decoder otherwise, written into `destination`
/// where it fits there (ADR 4561). `zune-jpeg`'s `decode_into` writes what its `decode` would
/// allocate and return, so the bytes do not depend on whose memory they were written in.
fn direct_raster(
    data: &[u8],
    scan: Option<&FirstScan>,
    bands: Bands,
    mut destination: Destination<'_>,
) -> Result<Raster, String> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;

    let options = jpeg_options().jpeg_set_out_colorspace(ColorSpace::RGBA);
    if let Some(raster) =
        scan.and_then(|scan| in_bands(data, scan, options, bands, destination.again()))
    {
        return Ok(raster);
    }
    let mut whole = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(data),
        options,
    );
    let size = whole
        .decode_headers()
        .ok()
        .and_then(|()| whole.output_buffer_size());
    let memory = match (destination, size) {
        (Destination::Given(memory), Some(size)) => memory.get_mut(..size),
        _ => None,
    };
    match memory {
        Some(memory) => {
            let length = memory.len();
            whole
                .decode_into(memory)
                .map_err(|e| format!("JPEG data: {e}"))?;
            Ok(Raster::Given(length))
        }
        None => whole
            .decode()
            .map(Raster::Made)
            .map_err(|e| format!("JPEG data: {e}")),
    }
}

/// `count` four-byte pixels built from `channels` channels each, with alpha set.
///
/// The frames that reach this are the ones [`decode`] could not have the decoder write
/// directly: its components, widened into the raster a display list carries.
///
/// Filled with 255 so that alpha is already set and the loops below touch three bytes per pixel
/// instead of four.
///
/// This is written for speed, and the benchmark that says it had to be is worth recording: on
/// `22060_A1_01_Plans.pdf`, `callgrind` put an earlier version of it at 6.89 G instructions, 38%
/// of the whole run and nearly twice what `zune-jpeg` spent actually decoding the JPEG. The cost
/// was per pixel and structural — a `match` on the component count inside the loop, three
/// bounds-checked `get`s with `unwrap_or`, saturating index arithmetic, and an
/// `extend_from_slice` that re-checks capacity every time. Pairing two `chunks_exact` iterators
/// removes all four: the component count is decided once, the chunk lengths are known to the
/// compiler, and nothing is indexed.
fn widened(pixels: &[u8], count: usize, channels: usize) -> Result<Vec<u8>, String> {
    let mut out = vec![255u8; count.saturating_mul(4)];
    match channels {
        1 => {
            for (destination, source) in out.as_chunks_mut::<4>().0.iter_mut().zip(pixels.iter()) {
                if let Some(rgb) = destination.get_mut(..3) {
                    rgb.fill(*source);
                }
            }
        }
        3 => {
            for (destination, source) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pixels.as_chunks::<3>().0)
            {
                if let Some(rgb) = destination.get_mut(..3) {
                    rgb.copy_from_slice(source);
                }
            }
        }
        // Four components stay four: they are `/ColorSpace`'s to interpret, and
        // `pdf-model`'s `convert_channels` is where they become pixels. The alpha byte carries `k` until
        // then, which is why that conversion restores it rather than leaving it alone.
        4 => {
            for (destination, source) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pixels.as_chunks::<4>().0)
            {
                destination.copy_from_slice(source);
            }
        }
        _ => {
            return Err(format!(
                "unsupported colour space: a {channels}-component JPEG"
            ));
        }
    }
    Ok(out)
}

/// Refuses a grid of no samples past [`MAX_PIXELS`], or a frame whose working set is past
/// `admitted` bytes: the raster every route builds, four bytes a pixel, and for a progressive frame
/// the coefficients the decoder keeps beside it (audit 2493 Y06, ADR 4319).
fn within_bounds(frame: FrameHeader, per_pixel: u64, admitted: u64) -> Result<(), String> {
    let pixels = u64::from(frame.width).saturating_mul(u64::from(frame.lines));
    if pixels > MAX_PIXELS {
        return Err(format!(
            "JPEG frame of {pixels} pixels is past the {MAX_PIXELS} this reader decodes"
        ));
    }
    let working = frame.working_set(per_pixel);
    if working > admitted {
        return Err(format!(
            "JPEG frame of {}x{} in {} components{} has a working set of {working} bytes, past \
             the {admitted} this decode was sized for",
            frame.width,
            frame.lines,
            frame.components,
            if frame.progressive {
                ", progressive,"
            } else {
                ""
            },
        ));
    }
    Ok(())
}

/// The frame the decoder is about to decode, on the grid it read: the header's component count
/// and progression where this reader finds the header, and otherwise the decoder's count with the
/// coefficients priced as though progressive, the larger of the two working sets.
fn as_decoded(data: &[u8], (width, lines): (u32, u32), components: u8) -> FrameHeader {
    frame(data).map_or(
        FrameHeader {
            width,
            lines,
            components,
            progressive: true,
        },
        |header| FrameHeader {
            width,
            lines,
            ..header
        },
    )
}

/// What a frame header (ISO/IEC 10918-1 B.2.2) states: the grid, the component count and whether
/// the frame is coded progressively. Read from the header alone; `lines` is 0 where the frame
/// defers its height to a `DNL` segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameHeader {
    /// `X`, the samples a line.
    pub(crate) width: u32,
    /// `Y`, the lines, or 0 where a `DNL` segment states them.
    pub(crate) lines: u32,
    /// `Nf`, the components in the frame.
    pub(crate) components: u8,
    /// Whether the start-of-frame marker is one of B.1.1.3's progressive ones (`SOF2`, `SOF6`,
    /// `SOF10`, `SOF14`).
    pub(crate) progressive: bool,
}

impl FrameHeader {
    /// The bytes a decode of this frame holds at once, `per_pixel` bytes of output a pixel.
    ///
    /// The output, and for a progressive frame one plane of 16-bit coefficients a component, which
    /// the decoder allocates before it reads a scan and keeps to the last (G.1.1 refines the same
    /// coefficients scan after scan). A plane is priced on the grid rounded up to 32 samples, the
    /// largest MCU B.2.2's sampling factors of 4 make, so a component sampled at full resolution
    /// is never priced under what it is given; a subsampled one is priced over.
    pub(crate) fn working_set(self, per_pixel: u64) -> u64 {
        let pixels = u64::from(self.width).saturating_mul(u64::from(self.lines));
        let output = pixels.saturating_mul(per_pixel);
        if !self.progressive {
            return output;
        }
        let padded = |samples: u32| u64::from(samples).div_ceil(32).saturating_mul(32);
        let coefficients = padded(self.width)
            .saturating_mul(padded(self.lines))
            .saturating_mul(u64::from(self.components))
            .saturating_mul(2);
        output.saturating_add(coefficients)
    }
}

/// The grid a codestream's frame header states, read from the header alone — `(width, lines)`,
/// where `lines` is 0 for a frame that defers its height to a `DNL` segment — or `None` where no
/// frame header comes before the first scan.
///
/// What the parent reads to size a worker for a frame and to refuse one past its 2^28 pixels
/// before any decoder is asked: a walk over a few marker segments, never the scan's data.
#[must_use]
pub fn frame_header(data: &[u8]) -> Option<(u32, u32)> {
    frame(data).map(|frame| (frame.width, frame.lines))
}

/// The [`FrameHeader`] before `data`'s first scan, or `None` where none comes before it.
pub(crate) fn frame(data: &[u8]) -> Option<FrameHeader> {
    if data.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let field = |at: usize| -> Option<u16> {
        Some(u16::from_be_bytes([
            *data.get(at)?,
            *data.get(at.checked_add(1)?)?,
        ]))
    };
    let mut at = 2usize;
    loop {
        while data.get(at) == Some(&0xFF) {
            at = at.checked_add(1)?;
        }
        let code = *data.get(at)?;
        at = at.checked_add(1)?;
        match code {
            // End of image, or a scan, before any frame header.
            0xD9 | 0xDA => return None,
            0x01 | 0xD8 | 0xD0..=0xD7 => {}
            _ => {
                let length = usize::from(field(at)?);
                if length < 2 {
                    return None;
                }
                // ISO/IEC 10918-1 B.2.2: `Lf`, `P`, `Y`, `X`, `Nf` — the lines, then the samples a
                // line, then the components.
                if matches!(code, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
                    return Some(FrameHeader {
                        width: u32::from(field(at.checked_add(5)?)?),
                        lines: u32::from(field(at.checked_add(3)?)?),
                        components: *data.get(at.checked_add(7)?)?,
                        progressive: matches!(code, 0xC2 | 0xC6 | 0xCA | 0xCE),
                    });
                }
                at = at.checked_add(length)?;
            }
        }
    }
}

/// A frame of one `Luma` component, decoded as its one channel rather than as the four-byte
/// raster [`decode`] builds: what `pdf-model`'s soft mask reads where a mask is one grey
/// component (ADR 1481).
///
/// The grid is the frame's, a `DNL` is honoured and a frame is cut at its restart intervals where
/// `bands` admits it, as [`decode`] does all three.
///
/// # Errors
///
/// A frame that is not one `Luma` component, which the caller reads as "take the general route";
/// and every refusal [`decode`] makes.
pub(crate) fn luminance(data: &[u8], bands: Bands, admitted: u64) -> Result<Jpeg, String> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;

    let walked = first_scan(data);
    let data = frame_as_defined(data, walked.as_ref());
    let scan = match &data {
        std::borrow::Cow::Borrowed(_) => walked,
        std::borrow::Cow::Owned(defined) => first_scan(defined),
    };
    let options = jpeg_options().jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(&*data),
        options,
    );
    decoder
        .decode_headers()
        .map_err(|e| format!("JPEG headers: {e}"))?;
    let info = decoder
        .info()
        .ok_or_else(|| "JPEG has no frame".to_owned())?;
    if info.components != 1 || decoder.input_colorspace() != Some(ColorSpace::Luma) {
        return Err(NOT_LUMINANCE.to_owned());
    }
    let grid = (u32::from(info.width), u32::from(info.height));
    if info.width == 0 || info.height == 0 {
        return Err(format!("JPEG frame is {}x{}", info.width, info.height));
    }
    within_bounds(as_decoded(&data, grid, 1), 1, admitted)?;
    let banded = match bands {
        #[cfg(test)]
        Bands::None => None,
        Bands::AtRestarts | Bands::AtRestartsOrRows => scan.as_ref().and_then(|scan| {
            restart::decode(&data, scan, options, 1, Destination::Made)
                .or_else(|| {
                    (bands == Bands::AtRestartsOrRows)
                        .then(|| cut::decode(&data, scan, options, 1, Destination::Made))
                        .flatten()
                })
                .and_then(Raster::made)
        }),
    };
    let luma = match banded {
        Some(luma) => luma,
        None => decoder.decode().map_err(|e| format!("JPEG data: {e}"))?,
    };
    if luma.len() != usize::from(info.width).saturating_mul(usize::from(info.height)) {
        return Err(format!(
            "JPEG data: {} luminance samples for a {}x{} frame",
            luma.len(),
            info.width,
            info.height
        ));
    }
    Ok(Jpeg {
        samples: luma,
        components: 1,
        stated_components: 1,
        grid,
        window: None,
    })
}

/// The most lines a frame that defers its height to a `DNL` segment can be answered with: B.2.5's
/// `NL` is 16 bits, and no frame past [`MAX_PIXELS`] is decoded at all.
fn deferred_lines(width: u32) -> u32 {
    let most = MAX_PIXELS
        .checked_div(u64::from(width))
        .unwrap_or(MAX_PIXELS)
        .min(u64::from(u16::MAX));
    // not a repair: the minimum above is at most 65535, which a `u32` holds.
    u32::try_from(most).unwrap_or(u32::from(u16::MAX))
}

/// `data`'s frame as the parent sizes it, from its header alone: the lines a `DNL` segment would
/// state are taken at the most it could state ([`deferred_lines`]), and the worker that decodes
/// the frame reads the segment and answers on the grid it defines (audit 2466 B06, ADR 4320). The
/// walk over the first scan that finds the segment is the decoder's work, done where the decoder
/// is confined, never in the parent.
fn sized_frame(data: &[u8]) -> Option<FrameHeader> {
    let header = frame(data)?;
    Some(if header.lines == 0 {
        FrameHeader {
            lines: deferred_lines(header.width),
            ..header
        }
    } else {
        header
    })
}

/// The most bytes an answer for `data`'s frame can hold: four a pixel for a raster, one for a
/// luminance plane, on [`sized_frame`]'s grid; `None` where no frame header can be read. It sizes
/// the region the answer goes back in (ADR 4304).
#[must_use]
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        dead_code,
        reason = "the region is a Linux shared mapping (ADRs 4304, 4503); elsewhere every answer travels inline"
    )
)]
pub(crate) fn answer_bytes(data: &[u8], output: JpegOutput) -> Option<u64> {
    let frame = sized_frame(data)?;
    let per_pixel = match output {
        JpegOutput::Raster => 4,
        JpegOutput::Luminance => 1,
    };
    Some(
        u64::from(frame.width)
            .saturating_mul(u64::from(frame.lines))
            .min(MAX_PIXELS)
            .saturating_mul(per_pixel),
    )
}

/// The samples of a worker sized for `data`'s frame, or `None` where the ordinary worker's ceiling
/// holds it — and where no frame header can be read, which the ordinary worker refuses in a
/// sentence.
///
/// A frame's samples are its working set ([`FrameHeader::working_set`]): the raster at four bytes a
/// pixel, and a progressive frame's coefficients beside it, so that the worker's ceiling is sized
/// by what the decode holds and not by what it answers (audit 2493 Y06). Rounded up to a power of
/// two, so that a document's photographs share a few workers rather than starting one for each
/// size ([`crate::Sandbox::whole`] keeps one a budget), and never past [`MAX_PIXELS`] at four bytes:
/// a frame whose working set is past that is refused by whichever worker reads it. A frame that
/// defers its height to a `DNL` segment is sized by the most lines it could state, read from its
/// header alone ([`sized_frame`]).
#[must_use]
pub(crate) fn worker_samples(data: &[u8]) -> Option<u64> {
    let samples = sized_frame(data)?
        .working_set(4)
        .min(MAX_PIXELS.saturating_mul(4));
    (samples > crate::decode::MAX_SAMPLES).then(|| samples.next_power_of_two())
}

/// Decodes `data` in this process under [`crate::REQUEST_TIMEOUT`] of a kept thread's processor
/// time ([`crate::run_here_within`]), in bands where its markers admit them. `pdf-model` took this route
/// until the worker's measured inside the page turn's bands through a pool of workers
/// (`doc/questions/A1727`; ADRs 4283, 4323, 4504, 4910); it stays for a caller that measures a
/// reason to decode in place, and for the tests that compare the two routes.
///
/// The same decode the worker runs, with no copy of the codestream: the thread shares `data`. A
/// caller that is one of `rayon`'s threads runs the pool's other work while it waits, because the
/// bands are handed to the same pool and would otherwise have no thread to run on (ADR 3289).
///
/// # Errors
///
/// [`crate::SandboxError::Undecodable`] with the decoder's sentence, and the budget's refusals as
/// [`crate::run_here_within`] states them.
pub fn decode_in_place(
    data: &std::sync::Arc<[u8]>,
    colour_transform: Option<i64>,
    output: JpegOutput,
    alone: bool,
) -> Result<Jpeg, crate::SandboxError> {
    let data = std::sync::Arc::clone(data);
    let bands = if alone {
        Bands::AtRestartsOrRows
    } else {
        Bands::AtRestarts
    };
    let mut help_the_pool = || rayon::yield_now() == Some(rayon::Yield::Executed);
    let meanwhile: Option<&mut dyn FnMut() -> bool> =
        rayon::current_thread_index().map(|_| &mut help_the_pool as &mut dyn FnMut() -> bool);
    crate::run_here_within(crate::REQUEST_TIMEOUT, meanwhile, move || {
        answer(
            &data,
            colour_transform,
            output,
            bands,
            MAX_PIXELS.saturating_mul(4),
        )
    })?
    .map_err(|detail| crate::SandboxError::Undecodable { detail })
}

/// [`luminance`]'s refusal of a frame that is not one `Luma` component, which is not the image's
/// fault: the caller takes the general route.
const NOT_LUMINANCE: &str = "the JPEG frame is not one luminance component";

/// What [`decode`] or [`luminance`] answers for `output`.
pub(crate) fn answer(
    data: &[u8],
    stated: Option<i64>,
    output: JpegOutput,
    bands: Bands,
    admitted: u64,
) -> Result<Jpeg, String> {
    match output {
        JpegOutput::Raster => decode(data, stated, bands, admitted),
        JpegOutput::Luminance => luminance(data, bands, admitted),
    }
}

/// [`answer`], with a raster written into `into` where [`decode_to`] can write it there: the
/// worker's route, `into` its region (ADR 4561). A luminance plane is a quarter of a raster's
/// size and is answered in a vector of its own.
#[cfg(target_os = "linux")]
pub(crate) fn answer_to(
    data: &[u8],
    stated: Option<i64>,
    output: JpegOutput,
    (bands, admitted): (Bands, u64),
    into: Destination<'_>,
) -> Result<Delivered, String> {
    match output {
        JpegOutput::Raster => decode_to(data, stated, bands, admitted, into),
        JpegOutput::Luminance => luminance(data, bands, admitted).map(Delivered::Owned),
    }
}

/// A `DCTDecode` frame decoded in bands beside each other, or `None` where it is to be decoded
/// whole: at its restart intervals where they begin on MCU rows ([`restart`], ADR 1433), and
/// otherwise at the rows an entropy pass finds, where nothing else of the page is decoding beside
/// it ([`cut`], ADR 1481). The caller's RGBA output is what both were measured for.
fn in_bands(
    data: &[u8],
    scan: &FirstScan,
    options: zune_jpeg::zune_core::options::DecoderOptions,
    bands: Bands,
    mut into: Destination<'_>,
) -> Option<Raster> {
    match bands {
        #[cfg(test)]
        Bands::None => None,
        Bands::AtRestarts => restart::decode(data, scan, options, 4, into),
        Bands::AtRestartsOrRows => restart::decode(data, scan, options, 4, into.again())
            .or_else(|| cut::decode(data, scan, options, 4, into)),
    }
}

/// One baseline `DCTDecode` codestream decoded three ways into RGBA: whole by the one decoder,
/// in bands at its restart intervals (the `restart` module), and in bands at the rows an entropy
/// pass finds (the `cut` module) — each band plan `None` where it declines the frame.
///
/// Both band plans claim the same thing, that a frame they admit decodes to the whole decoder's
/// bytes, and each module's tests hold it on a handful of encoder outputs. This is the seam that
/// lets the `jpeg_bands` fuzz target hold it on codestreams nobody chose: [`banded_decodes`]
/// answers it below the production floor and at a band height the caller states, so that a frame
/// of a few hundred bytes is cut into several bands at all (ADR 1495).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandedDecodes {
    /// The whole frame through the one decoder, or `None` where it refuses the codestream.
    pub whole: Option<Vec<u8>>,
    /// The frame in bands at its restart intervals, or `None` where `restart` declines it.
    pub at_restarts: Option<Vec<u8>>,
    /// The frame in bands at the rows the entropy pass finds, or `None` where `cut` declines.
    pub at_rows: Option<Vec<u8>>,
}

/// [`BandedDecodes`] for `data`, with bands of at least `band_lines` lines and no sample floor.
///
/// The codestream is read as `decode` reads it — a `DNL` segment's count moved into the
/// frame header first, and a grid past `MAX_PIXELS` answered with nothing — and every decode is
/// asked for RGBA under the options that function uses, which is the output both band plans were
/// argued and measured for.
#[must_use]
pub fn banded_decodes(data: &[u8], band_lines: u32) -> BandedDecodes {
    use zune_jpeg::zune_core::colorspace::ColorSpace;

    let walked = first_scan(data);
    let data = frame_as_defined(data, walked.as_ref());
    let scan = match &data {
        std::borrow::Cow::Borrowed(_) => walked,
        std::borrow::Cow::Owned(defined) => first_scan(defined),
    };
    let options = jpeg_options().jpeg_set_out_colorspace(ColorSpace::RGBA);
    // The grid `decode` bounds by `MAX_PIXELS` before it decodes is bounded here too, so
    // the seam allocates no more than the path it stands for.
    let mut headers = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(&*data),
        options,
    );
    let within = headers.decode_headers().is_ok()
        && headers.info().is_some_and(|info| {
            u64::from(info.width).saturating_mul(u64::from(info.height)) <= MAX_PIXELS
        });
    if !within {
        return BandedDecodes {
            whole: None,
            at_restarts: None,
            at_rows: None,
        };
    }
    let whole = zune_jpeg::JpegDecoder::new_with_options(
        zune_jpeg::zune_core::bytestream::ZCursor::new(&*data),
        options,
    )
    .decode()
    // not a repair: a measuring helper; a frame the decoder refuses whole is `None`, as the
    // bands' declines are, and `pdf-model`'s `decode_jpeg` is where a refusal becomes the
    // image's error.
    .ok();
    let (at_restarts, at_rows) = scan.as_ref().map_or((None, None), |scan| {
        (
            restart::decode_at(
                &data,
                scan,
                (options, 4),
                (0, band_lines),
                Destination::Made,
            )
            .and_then(Raster::made),
            cut::decode_at(
                &data,
                scan,
                (options, 4),
                (0, band_lines),
                Destination::Made,
            )
            .and_then(Raster::made),
        )
    });
    BandedDecodes {
        whole,
        at_restarts,
        at_rows,
    }
}

#[cfg(test)]
mod hostile;

#[cfg(test)]
mod tests {
    use super::{Bands, MAX_PIXELS};
    use crate::{Decoded, JpegOutput, Request};

    /// A frame on which `restart` cuts bands, from `pdf-model`'s fixtures.
    const HV_ROW: &[u8] = include_bytes!("../../pdf-model/tests/restart/hv_row.jpg");

    /// **A decode started from a pool thread does not hold the thread its bands need.**
    ///
    /// The pool has one thread and the caller is on it, so a band the decode hands the pool can
    /// run nowhere but on the caller while it waits for the kept thread: that it answered, and
    /// with the whole decoder's samples, is the waiting caller running the pool's work (ADR
    /// 3289). Without it the decode would wait for its bands until the wall-clock ceiling.
    #[test]
    fn a_decode_in_place_from_a_pool_thread_lets_the_pool_run_its_bands() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .expect("a pool of one thread");
        let request = Request::Jpeg {
            data: HV_ROW,
            colour_transform: None,
            output: JpegOutput::Raster,
            alone: true,
        };
        let answer = pool.install(|| {
            assert!(rayon::current_thread_index().is_some(), "on the pool");
            crate::decode_here_within(&request, crate::REQUEST_TIMEOUT)
        });
        let Ok(Decoded::Jpeg(banded)) = answer else {
            panic!("decoded in place: {answer:?}");
        };
        let whole = super::decode(HV_ROW, None, Bands::None, MAX_PIXELS * 4).expect("whole");
        assert_eq!(banded.grid, whole.grid);
        assert!(banded.samples == whole.samples, "the same samples");
    }

    /// The frame in bands is the frame whole, which is what lets the worker, which has no
    /// threads, answer as a process decoding in place does.
    #[test]
    fn a_jpeg_in_bands_is_the_jpeg_whole() {
        let banded =
            super::decode(HV_ROW, None, Bands::AtRestartsOrRows, MAX_PIXELS * 4).expect("banded");
        let whole = super::decode(HV_ROW, None, Bands::None, MAX_PIXELS * 4).expect("whole");
        assert_eq!(banded.grid, whole.grid);
        assert!(banded.samples == whole.samples, "the same samples");
    }

    /// A frame decoded into memory its caller holds, as the worker decodes into its region, is
    /// the frame decoded into its own vector, in bands and whole; memory too short for it gets a
    /// vector instead (ADR 4561).
    #[test]
    fn a_frame_decoded_into_given_memory_is_the_frame_decoded_into_its_own() {
        use super::{Delivered, Destination};

        let whole = super::decode(HV_ROW, None, Bands::None, MAX_PIXELS * 4).expect("whole");
        for bands in [Bands::None, Bands::AtRestartsOrRows] {
            let mut given = vec![0xA5; whole.samples.len() + 64];
            let delivered = super::decode_to(
                HV_ROW,
                None,
                bands,
                MAX_PIXELS * 4,
                Destination::Given(&mut given),
            )
            .expect("decoded");
            let Delivered::Given { frame, length } = delivered else {
                panic!("{bands:?} was not written into the memory it was given");
            };
            assert_eq!((frame.grid, length), (whole.grid, whole.samples.len()));
            assert_eq!(frame.samples, [] as [u8; 0]);
            assert!(
                given[..length] == whole.samples,
                "{bands:?}: the same samples"
            );
            assert!(given[length..].iter().all(|byte| *byte == 0xA5));
        }
        let mut short = vec![0; whole.samples.len() - 1];
        let delivered = super::decode_to(
            HV_ROW,
            None,
            Bands::None,
            MAX_PIXELS * 4,
            Destination::Given(&mut short),
        )
        .expect("decoded");
        let Delivered::Owned(owned) = delivered else {
            panic!("a raster longer than its memory was written into it");
        };
        assert!(owned.samples == whole.samples);
    }

    /// The header read the parent sizes a worker by states the grid the decoder answers on.
    #[test]
    fn the_frame_header_states_the_grid_the_decode_answers_on() {
        let whole = super::decode(HV_ROW, None, Bands::None, MAX_PIXELS * 4).expect("whole");
        assert_eq!(super::frame_header(HV_ROW), Some(whole.grid));
        assert_eq!(super::frame_header(b"\xFF\xD8\xFF\xD9"), None);
    }

    /// A worker sized for fewer samples than the frame needs refuses it in a sentence, before
    /// the decoder allocates for it.
    #[test]
    fn a_frame_past_the_workers_samples_is_refused() {
        let refusal = super::decode(HV_ROW, None, Bands::None, 16).map(|jpeg| jpeg.grid);
        assert!(
            refusal
                .as_ref()
                .is_err_and(|sentence| sentence.contains("this decode was sized for")),
            "{refusal:?}"
        );
    }

    /// Adobe's APP14 transform 2, arithmetic first — §7.4.8's codestream through ISO/IEC 10918.
    ///
    /// Three values whose answers are exact and need no reference: white, black, and a colour
    /// whose YCbCr is a whole number in every channel. What is being checked is that the four
    /// channels stay four and that the transform is JFIF's inverse followed by the inversion an
    /// Adobe four-component JPEG already assumes — the same convention transform 0 delivers, so
    /// that a file's own `/Decode [1 0 1 0 1 0 1 0]` undoes exactly one of them.
    ///
    /// **No corpus document carries a YCCK JPEG**, which is why this is arithmetic rather than a
    /// picture. The witness is a 92-page commercial catalogue outside this repository whose every
    /// page is one such image and which drew nothing at all until this (`doc/todo/28`); on its
    /// first page ours is 0.0113 from `poppler` where `mupdf` is 0.0384, so the picture is
    /// checked — it is simply not checkable *here*.
    #[test]
    fn a_ycck_codestreams_four_channels_stay_four() {
        // Y = 255, Cb = Cr = 128 is white: R = G = B = 255, so C = M = Y = 0.
        let mut white = [255, 128, 128, 17];
        super::ycck_to_cmyk(&mut white);
        assert_eq!(white, [0, 0, 0, 17], "K passes through untouched");

        // Y = 0 is black: R = G = B = 0, so C = M = Y = 255.
        let mut black = [0, 128, 128, 200];
        super::ycck_to_cmyk(&mut black);
        assert_eq!(black, [255, 255, 255, 200]);

        // And a chrominance that separates the channels, so that a transform which dropped Cb or
        // Cr would fail rather than pass by symmetry. Y = 128, Cb = 128, Cr = 255: red is
        // 128 + 1.402 × 127 = 306, clamped to 255, so C is 0; blue is 128 + 1.772 × 0 = 128.
        let mut red = [128, 128, 255, 0];
        super::ycck_to_cmyk(&mut red);
        assert_eq!(red[0], 0, "cyan: the red channel saturated");
        assert!(
            red[1] > 200,
            "magenta: green fell a long way, got {}",
            red[1]
        );
        assert_eq!(red[2], 127, "yellow: blue is unmoved at 128");
        assert_eq!(red[3], 0);
    }
}
