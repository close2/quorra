//! ISO 19005-2 section 6.1.10 and ISO 19005-4 section 6.1.9, the `LZWDecode` half: an inline
//! image's data decoded through its LZW stage and written as one `FlateDecode` inside its own
//! `BI` … `EI`, every decoded byte the same (`doc/adr/8453`).
//!
//! # Why this is `FlateInsteadOfLzw`, written where the image is
//!
//! ISO 32000-2 §8.9.7 says what the bytes after `ID` are:
//!
//! > The bytes between the ID operator and a white-space token, but before the EI operator shall be treated the same as a stream object's data ( see 7.3.8, "Stream objects"), even though they do not follow the standard stream syntax.
//!
//! so §7.4's filters are their encoding and the samples are what the chain decodes to, which is
//! what `super::rewrite`'s `FlateInsteadOfLzw` rests on for a stream object. §8.9.7 lets an inline
//! image name `FlateDecode` (Table 92 abbreviates it `Fl`), so the same re-encoding is made in the
//! one place this data can be: between the image's `ID` and `EI`, inside the producer's content
//! stream. No mark moves, so ADR 0816's fence admits it beside `doc/questions/A50`'s operator
//! spellings and `doc/questions/A978`'s `/I`, and ADR 8453 closes what may change: the values of
//! `/F`, `/DP` and a stated `/L`, and the data. Not another key, not the `BI`, `ID` or `EI`, not
//! one byte outside the image. Each written stream is read back and every inline image's decoded
//! bytes compared with the source's before it is kept.
//!
//! `Crypt` and a name no table lists stay fenced: decoding the one needs a key and §8.9.7 forbids
//! it outright, and the other states no decoding at all.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_archive::survey::Survey;
use pdf_archive::{Report, Where};
use pdf_model::Pages;
use pdf_syntax::object::{Object, ObjectId, Stream};
use pdf_syntax::{Dictionary, Document, Lexer, Parser, Token};

use super::content_edits::{ContentEdits, Edit, applied};
use super::decision::Because;
use super::hexadecimal;
use super::rewrite::{Cut, reencoded_through_flate};

/// The requirement this answers half of.
pub(super) const SITE: &str = super::fenced::INLINE_IMAGE_FILTERS;

/// The one filter name of the row's places this rewrite answers, as the survey spells it.
const LZW: &str = "LZWDecode";

/// Why a place the row failed at that names another filter is not written.
const NOT_LZW: &str = "an inline image names Crypt, or a filter no table of the base standard \
     lists, inside the producer's content stream: decoding the one needs a key ISO 32000-2 §8.9.7 \
     forbids an inline image to use, and the other states no decoding at all, so no Flate data \
     can be written that is known to hold the same samples. ADR 0816's fence stands there, and \
     only the LZW half of the row is written (ADR 8453)";

/// Why an LZW image this reader had to repair to read is not written.
const READ_WITH_A_REPAIR: &str = "an inline image under LZWDecode was read only by repairing its \
     dictionary or reading past the extent its data states, so the samples a re-encoding would \
     keep are this reader's reading rather than the producer's statement, and ADR 8453's \
     exception does not reach it";

/// Why an LZW image whose chain cannot be decoded through is not written.
const WILL_NOT_RE_ENCODE: &str = "an inline image's LZWDecode stage stands behind an image codec, \
     or a stage in front of it does not decode whole, so its data cannot be written as one \
     FlateDecode holding the same bytes";

/// Why data that would hold the end keyword is not written.
const WOULD_HOLD_EI: &str = "an inline image's data re-encoded as FlateDecode would hold the \
     bytes EI between white-space, where a reader that finds the image's end by searching would \
     end it early; ISO 32000-1 states no length an inline image could carry instead";

/// Why a stream whose written form did not read back is not kept.
const DID_NOT_READ_BACK: &str = "a content stream with its inline images' LZW data written as \
     FlateDecode did not read back to the same decoded image bytes, so it is not written";

/// Why a stream whose bytes cannot be written back is not edited.
const STREAM_WILL_NOT_RE_ENCODE: &str = "a content stream holding an inline image under \
     LZWDecode cannot be written back: it will not re-encode, or its /DecodeParms names another \
     object that discarding the parameters would orphan";

/// Why an image in a page's contents that are an XMP packet too is not written.
const A_PACKET_TOO: &str = "a page names an XMP metadata stream as its contents, so an image read \
     in it stands in the packet, and writing there would write into the packet";

/// Why no stream was written although the requirement failed.
const NO_STREAM_HOLDS_ONE: &str = "no content stream this conversion reads states an inline \
     image under LZWDecode, so the image that fails ISO 19005's inline filter rule is in bytes \
     reached some other way";

/// The content streams written with each inline image's LZW data as Flate.
#[derive(Debug, Default)]
pub(super) struct Reencoded {
    /// The stream each object is to carry.
    pub(super) at: BTreeMap<ObjectId, Object>,
    /// How many images each stream of `at` had written.
    written_at: BTreeMap<ObjectId, usize>,
    /// The streams holding an LZW image that could not be written, each with why.
    pub(super) left: BTreeMap<ObjectId, Because>,
    /// The fence's refusal where some place names a filter other than `LZWDecode`.
    pub(super) fenced: Option<Because>,
    /// Whether a photograph took off its page any stream written ([`Self::leaving_out`]).
    left_out: bool,
}

impl Reencoded {
    /// How many inline images were written, over every stream.
    pub(super) fn images(&self) -> usize {
        self.written_at.values().sum()
    }

    /// Leaves out every stream of `taken_off`, the streams `super::hexadecimal::taken_off_by` a
    /// photograph.
    pub(super) fn leaving_out(mut self, taken_off: &BTreeSet<ObjectId>) -> Self {
        let before = self.at.len();
        self.at.retain(|id, _| !taken_off.contains(id));
        self.written_at.retain(|id, _| !taken_off.contains(id));
        self.left.retain(|id, _| !taken_off.contains(id));
        self.left_out |= self.at.len() < before;
        self
    }

    /// Whether every stream written was on a page a photograph took off, so that the photograph
    /// rather than the write answers the row.
    pub(super) fn only_on_photographed_pages(&self) -> bool {
        self.at.is_empty() && self.left_out
    }

    /// Why an image the row failed at is still in the output, where no photograph took its page.
    pub(super) fn obstacle(&self) -> Option<Because> {
        self.fenced
            .clone()
            .or_else(|| self.left.values().next().cloned())
    }
}

/// Writes every inline image under `LZWDecode`, in every stream the page tree and the survey
/// reach, each read as `edits` leaves it, as one `FlateDecode` of the same decoded bytes.
pub(super) fn write(
    document: &Document,
    input: &Report,
    survey: Option<&Survey>,
    edits: &ContentEdits,
) -> Result<Reencoded, Because> {
    let pages = Pages::new(document);
    let mut out = Reencoded {
        fenced: another_filter(input),
        ..Reencoded::default()
    };
    for (id, resources) in hexadecimal::streams(document, &pages, survey) {
        let object = edits.stream(document, id);
        let Some(stream) = object.as_stream() else {
            continue;
        };
        let Some(data) = document.decoded_stream_data(stream) else {
            continue;
        };
        match written_stream(document, (id, stream), &data, &resources) {
            Ok(Some((replacement, images))) => {
                out.written_at.insert(id, images);
                out.at.insert(id, replacement);
            }
            Ok(None) => {}
            Err(because) => {
                out.left.insert(id, because);
            }
        }
    }
    if out.at.is_empty() {
        return Err(out
            .obstacle()
            .unwrap_or(Because::NotBuiltYet(NO_STREAM_HOLDS_ONE)));
    }
    Ok(out)
}

/// One content stream with its LZW images written, and how many they are; `None` where it holds
/// none.
fn written_stream(
    document: &Document,
    (id, stream): (ObjectId, &Stream),
    data: &[u8],
    resources: &Dictionary,
) -> Result<Option<(Object, usize)>, Because> {
    let (places, images) = lzw_images(document, data, resources)?;
    if places.is_empty() {
        return Ok(None);
    }
    if ContentEdits::is_a_packet_too(document, id, stream) {
        return Err(Because::TheFence(A_PACKET_TOO));
    }
    let written = applied(data, &places);
    if decoded_images(document, data, resources) != decoded_images(document, &written, resources) {
        return Err(Because::NotBuiltYet(DID_NOT_READ_BACK));
    }
    hexadecimal::repaired(stream, &written)
        .map(|replacement| Some((replacement, images)))
        .ok_or(Because::NotBuiltYet(STREAM_WILL_NOT_RE_ENCODE))
}

/// The fence's refusal where a place the row failed at names a filter other than `LZWDecode`: the
/// row's answer where no photograph took the page.
fn another_filter(input: &Report) -> Option<Because> {
    input
        .failures()
        .find(|judgement| judgement.id == SITE)
        .filter(|judgement| {
            judgement
                .named
                .places()
                .iter()
                .any(|place| !names_lzw(place))
        })
        .map(|_| Because::TheFence(NOT_LZW))
}

/// Whether a place the row failed at names the one filter this rewrite answers.
pub(super) fn names_lzw(place: &Where) -> bool {
    place.name.as_deref() == Some(LZW)
}

/// Every inline image's decoded bytes in one content stream, in the order the stream states
/// them; `None` for an image that does not read or decode.
fn decoded_images(
    document: &Document,
    data: &[u8],
    resources: &Dictionary,
) -> Vec<Option<Arc<[u8]>>> {
    let mut out = Vec::new();
    each_image(data, |after_bi| {
        let scan = pdf_model::inline_image::scan(document, data, after_bi, resources, true);
        out.push(
            scan.image
                .ok()
                .and_then(|image| document.decoded_stream_data(&image)),
        );
        scan.resume
    });
    out
}

/// Calls `each` with the offset just past every `BI` of `data`, resuming where it says: the lexer
/// finds each `BI`, and `pdf_model::inline_image::scan` says where the image ends, so no sample is
/// read as syntax.
fn each_image(data: &[u8], mut each: impl FnMut(usize) -> usize) {
    let mut lexer = Lexer::new(data);
    loop {
        lexer.skip_whitespace();
        let Some(token) = lexer.next_token() else {
            break;
        };
        if matches!(token, Token::Keyword(b"BI")) {
            let resume = each(lexer.position());
            lexer.seek(resume);
        }
    }
}

/// The edits every inline image under `LZWDecode` in one decoded content stream asks for, and how
/// many images they write.
fn lzw_images(
    document: &Document,
    data: &[u8],
    resources: &Dictionary,
) -> Result<(Vec<Edit>, usize), Because> {
    let mut out = Vec::new();
    let mut images = 0_usize;
    let mut refused = None;
    each_image(data, |after_bi| {
        let scan = pdf_model::inline_image::scan(document, data, after_bi, resources, true);
        if refused.is_none() {
            match image_edits(document, data, after_bi, &scan) {
                Ok(edits) if edits.is_empty() => {}
                Ok(edits) => {
                    images = images.saturating_add(1);
                    out.extend(edits);
                }
                Err(because) => refused = Some(because),
            }
        }
        scan.resume
    });
    refused.map_or(Ok((out, images)), Err)
}

/// One entry of a `BI` dictionary, as the bytes state it.
#[derive(Debug)]
struct Entry {
    /// The full name Table 91 abbreviates, or the key as spelled.
    key: Vec<u8>,
    /// Where the key's `/` stands.
    key_start: usize,
    /// The value's span.
    value: (usize, usize),
}

/// The edits one image asks for, read from just after its `BI`: none where it names no
/// `LZWDecode`.
fn image_edits(
    document: &Document,
    data: &[u8],
    after_bi: usize,
    scan: &pdf_model::inline_image::Scan,
) -> Result<Vec<Edit>, Because> {
    let Ok(image) = &scan.image else {
        return Ok(Vec::new());
    };
    let chain = super::rewrite::chain_of(document, &image.dict);
    let is_lzw =
        |filter: &Vec<u8>| filter.as_slice() == b"LZWDecode" || filter.as_slice() == b"LZW";
    if !chain.iter().any(is_lzw) {
        return Ok(Vec::new());
    }
    if !scan.repairs.is_empty() || !scan.set_aside.is_empty() || scan.unread_data.is_some() {
        return Err(Because::TheFence(READ_WITH_A_REPAIR));
    }
    let codec = chain
        .iter()
        .position(|filter| pdf_syntax::filter::is_image_codec(filter))
        .unwrap_or(chain.len());
    if !chain.get(..codec).unwrap_or_default().iter().any(is_lzw) {
        return Err(Because::NotBuiltYet(WILL_NOT_RE_ENCODE));
    }
    let Some(Object::Stream(reencoded)) =
        reencoded_through_flate(document, image, &image.dict, Cut::Refused)
    else {
        return Err(Because::NotBuiltYet(WILL_NOT_RE_ENCODE));
    };
    let flate = reencoded.data.to_arc();
    if holds_the_end_keyword(&flate) {
        return Err(Because::NotBuiltYet(WOULD_HOLD_EI));
    }
    let Some((entries, id_end)) = dictionary(document, data, after_bi) else {
        return Err(Because::TheFence(READ_WITH_A_REPAIR));
    };
    // `scan` resumes just past `EI`; the bytes before it are the data and the white-space that
    // delimits it.
    let ei = scan.resume.saturating_sub(2);
    if data.get(ei..scan.resume) != Some(&b"EI"[..]) || ei < id_end {
        return Err(Because::TheFence(READ_WITH_A_REPAIR));
    }
    let mut edits = Vec::new();
    for entry in &entries {
        let with = match entry.key.as_slice() {
            b"Filter" => reencoded.dict.get("Filter").map(written).transpose()?,
            b"DecodeParms" => {
                let Some(value) = reencoded.dict.get("DecodeParms") else {
                    // The whole entry goes: no stage keeps parameters.
                    edits.push(Edit {
                        start: entry.key_start,
                        end: entry.value.1,
                        with: Vec::new(),
                    });
                    continue;
                };
                Some(written(value)?)
            }
            b"Length" => Some(flate.len().to_string().into_bytes()),
            _ => None,
        };
        if let Some(with) = with {
            edits.push(Edit {
                start: entry.value.0,
                end: entry.value.1,
                with,
            });
        }
    }
    let mut samples = Vec::with_capacity(flate.len().saturating_add(2));
    samples.push(b' ');
    samples.extend_from_slice(&flate);
    samples.push(b'\n');
    edits.push(Edit {
        start: id_end,
        end: ei,
        with: samples,
    });
    Ok(edits)
}

/// `value` as §7.3 spells it.
fn written(value: &Object) -> Result<Vec<u8>, Because> {
    let mut out = Vec::new();
    pdf_syntax::write::object(value, &mut out)
        .map_err(|_| Because::NotBuiltYet(WILL_NOT_RE_ENCODE))?;
    Ok(out)
}

/// The entries of the `BI` dictionary read from `at`, and where its `ID` keyword ends; `None`
/// where it does not read to its `ID`. Read as `pdf_model::inline_image` reads it — a name, then
/// one object — so that a name in a value's place is never taken for a key.
fn dictionary(document: &Document, data: &[u8], at: usize) -> Option<(Vec<Entry>, usize)> {
    let mut lexer = Lexer::at(data, at);
    let mut out = Vec::new();
    loop {
        lexer.skip_whitespace();
        let key_start = lexer.position();
        let key = match lexer.next_token()? {
            Token::Keyword(b"ID") => return Some((out, lexer.position())),
            Token::Name(key) => key,
            _ => return None,
        };
        lexer.skip_whitespace();
        let start = lexer.position();
        let mut parser = Parser::at(data, start, document.limits());
        parser.parse_object().ok()?;
        let end = parser.position();
        lexer.seek(end);
        let full: &[u8] = match key.as_slice() {
            b"F" => b"Filter",
            b"DP" => b"DecodeParms",
            b"L" => b"Length",
            other => other,
        };
        out.push(Entry {
            key: full.to_vec(),
            key_start,
            value: (start, end),
        });
    }
}

/// Whether `data` holds `EI` with white-space before it and white-space, a delimiter or the end
/// after it — the shape a reader searching for the image's end would stop at.
fn holds_the_end_keyword(data: &[u8]) -> bool {
    data.windows(2).enumerate().any(|(at, pair)| {
        pair == b"EI"
            && at
                .checked_sub(1)
                .and_then(|before| data.get(before))
                .is_some_and(|byte| pdf_syntax::lexer::is_whitespace(*byte))
            && data.get(at.saturating_add(2)).is_none_or(|byte| {
                pdf_syntax::lexer::is_whitespace(*byte) || pdf_syntax::lexer::is_delimiter(*byte)
            })
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    fn document() -> Document {
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
        ];
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(out, "xref\n0 3\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    /// §7.4.4.2's codes for `data`, each a literal: a clear-table marker, one 9-bit code a byte,
    /// and the EOD marker. Short enough that the code width never grows.
    fn lzw_literals(data: &[u8]) -> Vec<u8> {
        assert!(data.len() < 200, "nine bits wide throughout");
        let mut bits = Vec::new();
        let mut push = |code: u16| {
            for shift in (0..9).rev() {
                bits.push(code >> shift & 1 == 1);
            }
        };
        push(256);
        for byte in data {
            push(u16::from(*byte));
        }
        push(257);
        bits.chunks(8)
            .map(|chunk| {
                chunk
                    .iter()
                    .chain(std::iter::repeat(&false))
                    .take(8)
                    .fold(0_u8, |value, bit| (value << 1) | u8::from(*bit))
            })
            .collect()
    }

    /// A content stream around one inline image whose dictionary is `dictionary` and whose data
    /// is `data`.
    fn stream(dictionary: &str, data: &[u8]) -> Vec<u8> {
        let mut out = format!("q 10 0 0 10 0 0 cm BI {dictionary} ID ").into_bytes();
        out.extend_from_slice(data);
        out.extend_from_slice(b" EI Q (BI) Tj");
        out
    }

    /// The stream written, after checking that every image decodes to what it did.
    fn rewritten(data: &[u8]) -> Vec<u8> {
        let document = document();
        let resources = Dictionary::new();
        let (edits, images) = lzw_images(&document, data, &resources).expect("writable");
        assert_eq!(images, 1, "one image");
        let written = applied(data, &edits);
        let before = decoded_images(&document, data, &resources);
        assert!(before.iter().all(Option::is_some), "the source decodes");
        assert_eq!(before, decoded_images(&document, &written, &resources));
        written
    }

    #[test]
    fn the_samples_are_the_same_and_only_the_image_moves() {
        let data = stream("/W 2 /H 1 /CS /G /BPC 8 /F /LZW", &lzw_literals(&[10, 20]));
        let written = rewritten(&data);
        let prefix = b"q 10 0 0 10 0 0 cm BI /W 2 /H 1 /CS /G /BPC 8 /F /FlateDecode ID ";
        assert_eq!(written.get(..prefix.len()), Some(&prefix[..]));
        assert!(
            written.ends_with(b"\nEI Q (BI) Tj"),
            "after EI, byte for byte"
        );
    }

    #[test]
    fn early_change_and_a_predictor_are_spent_by_the_decode() {
        // Table 8's PNG `Sub` predictor: the row `1 10 10` decodes to the samples `10 20`.
        let data = stream(
            "/W 2 /H 1 /CS /G /BPC 8 /F [/LZWDecode] \
             /DP << /Predictor 12 /Columns 2 /EarlyChange 0 >> /I false",
            &lzw_literals(&[1, 10, 10]),
        );
        let written = rewritten(&data);
        let prefix = b"q 10 0 0 10 0 0 cm BI /W 2 /H 1 /CS /G /BPC 8 /F /FlateDecode  /I false ID ";
        assert_eq!(written.get(..prefix.len()), Some(&prefix[..]));
        let document = document();
        let images = decoded_images(&document, &written, &Dictionary::new());
        assert_eq!(images, vec![Some(Arc::from(&[10_u8, 20][..]))]);
    }

    #[test]
    fn a_stated_length_is_restated() {
        let lzw = lzw_literals(&[7]);
        let data = stream(
            &format!("/W 1 /H 1 /CS /G /BPC 8 /F /LZW /L {}", lzw.len()),
            &lzw,
        );
        let written = rewritten(&data);
        let document = document();
        let after_bi = written
            .windows(3)
            .position(|window| window == b"BI ")
            .expect("a BI")
            .saturating_add(2);
        let (entries, _) = dictionary(&document, &written, after_bi).expect("reads");
        let length = entries
            .iter()
            .find(|entry| entry.key == b"Length")
            .expect("kept");
        let stated: usize =
            std::str::from_utf8(written.get(length.value.0..length.value.1).expect("in"))
                .expect("digits")
                .parse()
                .expect("a number");
        let scan =
            pdf_model::inline_image::scan(&document, &written, after_bi, &Dictionary::new(), true);
        assert!(scan.repairs.is_empty(), "the length is the data's");
        assert_eq!(scan.image.expect("reads").data.len(), stated);
    }

    #[test]
    fn an_image_under_another_filter_is_not_touched() {
        let document = document();
        let data = stream("/W 1 /H 1 /CS /G /BPC 8 /F /AHx", b"80>");
        let (edits, images) = lzw_images(&document, &data, &Dictionary::new()).expect("nothing");
        assert_eq!((edits, images), (Vec::new(), 0));
    }

    #[test]
    fn lzw_behind_an_image_codec_is_refused() {
        let document = document();
        let data = stream("/W 1 /H 1 /CS /G /BPC 8 /F [/DCT /LZW]", b"\x00");
        assert!(lzw_images(&document, &data, &Dictionary::new()).is_err());
    }

    #[test]
    fn the_end_keyword_is_found_only_between_white_space() {
        assert!(holds_the_end_keyword(b"x EI y"));
        assert!(holds_the_end_keyword(b"x\nEI"));
        assert!(holds_the_end_keyword(b" EI/"));
        assert!(!holds_the_end_keyword(b"xEI y"));
        assert!(!holds_the_end_keyword(b"x EIy"));
    }
}
