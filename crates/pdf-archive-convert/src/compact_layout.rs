//! An embedded CFF program restated to follow the layout Adobe Technical Note #5176 gives it,
//! where that changes nothing a reader draws, or refused by the departure that stays (ADR 7277).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile3` of `/Subtype` `Type1C` or `CIDFontType0C` to
//! Technical Note #5176, and ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the
//! file to it (`pdf_archive`'s `fonts/compact-font-programs-follow-their-format`, which
//! `pdf_font::cff::conformance::judge` decides). The answer is per program, and it is given for the
//! program **this conversion writes** at the object, not the source's bytes alone:
//!
//! - **A program the conversion files under another format** (`super::font_files`: an `OpenType`
//!   or `TrueType` program a producer filed as `Type1C`, which is what a header stating major
//!   version 0 or 79 is) is no bare CFF program in the output, and the row does not reach it;
//!   nor is **one the embedding drops for a face** (`super::fonts`: a program the file holds only
//!   the front of, or one this reader does not parse, ADR 2636), which no descriptor of the output
//!   names (ADR 7557).
//! - **A program of the source's whose stream decodes only in part** — the data stops before its
//!   filter's end-of-data, or its check value disowns the bytes — and that no face replaces is
//!   refused as that: the bytes judged are the front of a program, so the departure is where they
//!   stop rather than a value its producer stated, and what the rest held no byte of the file
//!   states (`pdf_archive::program_stream_stopping_short`). Where no page shows text with the
//!   font, the program leaves its descriptor instead, at the loss `unshown-damaged-program`
//!   (`super::unshown_programs`, ADR 9815).
//! - **A program the metrics route restates** (`Metrics::at`: its advances restated in the
//!   bytes as read) is judged as that route writes it, and so is each copy it writes at a number
//!   of its own (`Metrics::written`). Otherwise a program the embedding writes again
//!   (`Substitutes::written`: as read, or whole) is judged as written, and else the source's. The
//!   programs the notdef-glyph restatement writes at numbers of its own (`super::fonts`'
//!   `CmapRestated`, ADR 7725) are judged too: each is its source's program with glyphs added, a
//!   departure inside the source's charstrings included. A
//!   program carrying the source's bytes — the source's own, or the metrics route's restatement
//!   of them — is judged with its digitless reals restated as `super::compact_reals` restates
//!   them, since that restatement goes into the same stream.
//! - **What `pdf_font::cff::with_layout_followed` restates** — a delta array with no operand
//!   dropped, a Font DICT given the empty Private DICT section 15 allows — is written, and only
//!   where every glyph of the restated program draws the outline it drew, segment for segment.
//!   Neither invents a mark: each states, in the form the note admits, the value the note's own
//!   default already gave.
//! - **What `pdf_font::cff::with_charstrings_followed` restates in the Type 2 charstrings**
//!   (Technical Note #5177, ADR 7726) — a path operator with no argument removed, bytes after a
//!   glyph's `endchar` removed, a mask over no stem removed, and stems declared vertical first
//!   written horizontal first where no mask numbers them, and a charstring of no bytes written as
//!   a lone `endchar` (ADR 7757) — is written too, on the same proof. None invents a mark: each
//!   drops a form around a statement the program makes completely, or writes a glyph that states
//!   nothing in the one form the note gives it, and no segment, advance or stem changes, so no
//!   loss is recorded.
//! - **Every other departure is refused by name**, with the section of the note it breaks: the
//!   value such a program meant — a number that does not end, a glyph no Font DICT is selected for,
//!   an offset outside the program, a call into a subroutine the program does not hold — is not in
//!   the file, and choosing one would be this converter's decision rather than its producer's.

use std::collections::BTreeMap;

use pdf_syntax::{Document, Object, ObjectId, Stream};

use super::decision::{Because, Cause};
use super::font_files::Refiled;
use super::fonts::{CmapRestated, Metrics, Substitutes};
use super::unshown_programs::Unshown;

/// The requirement this module answers, by the identifier the validator reports it under.
pub(super) const ROW: &str = "fonts/compact-font-programs-follow-their-format";

/// Why a program is not restated to follow the note's layout.
const NOT_FOLLOWED: &str = "an embedded CFF program departs from the layout Adobe Technical Note \
     #5176 gives it, which ISO 32000-2 section 9.9's Table 124 and ISO 19005-2 section 6.2.11.2 \
     (ISO 19005-4 section 6.2.10.2) require it to follow. This conversion restates such a program \
     only where the restatement changes nothing a reader draws: a delta array with no operand \
     dropped (the note's Table 6 and Table 23), and a Font DICT given the empty Private DICT its \
     sections 15 and 18 allow; and, in its Type 2 charstrings (Adobe Technical Note #5177), a path \
     operator with no argument, bytes after a glyph's endchar and a mask over no stem removed, and \
     stems declared out of its section 3.1's order written in it where no mask numbers them, and a \
     charstring of no bytes written as a lone endchar. This \
     program departs otherwise, at the place the cause names, and what it meant there is not \
     stated in the file, so choosing a value would be this converter's decision rather than its \
     producer's";

/// Why a program whose stream decodes only in part is not restated: what it holds is the front of
/// a program, and the departure the judge names in it is where the data stops.
const DECODED_IN_PART: &str = "an embedded CFF program departs from the layout Adobe Technical \
     Note #5176 gives it, and its stream's data decodes only in part: it stops before its \
     filter's end-of-data, or its check value disowns the bytes (ISO 32000-2 section 7.4). The \
     bytes judged are the front of a program, so the departure is where they stop rather than a \
     value its producer stated, and what the rest of the program held no byte of the file states. \
     Where a page draws the font and a face is embedded in its place \
     (fonts/font-programs-embedded), this requirement does not reach the program; here none is, \
     and writing the front alone would state a program its producer never wrote";

/// Why a program that would be restated is not: a stream not of its own, or not decoded here.
const NOT_READ: &str = "an embedded CFF program departs from the layout Adobe Technical Note \
     #5176 gives it, and this conversion restates such a program only where it is a stream of its \
     own that this reader decodes, and every glyph of the restatement draws the outline it drew; \
     this program is not that";

/// The restated programs, each keyed by the object it goes into, in the source's numbering.
#[derive(Debug, Default)]
pub(super) struct Followed {
    /// Each program stream, whole: new bytes, and the `/Filter` they are written under.
    pub(super) programs: BTreeMap<ObjectId, Object>,
    /// Whether a program the requirement failed at is a damaged one no page shows text with, which
    /// is removed rather than restated: the loss `unshown-damaged-program` (ADR 9815).
    pub(super) removes_an_unshown_program: bool,
}

/// Every program [`ROW`] failed at, as the module comment answers it.
///
/// # Errors
///
/// [`NOT_FOLLOWED`] with the departure as its cause where a program departs otherwise than the
/// two restatements repair; [`DECODED_IN_PART`] where the source's program it would judge decodes
/// only in part; [`NOT_READ`] where a program is not a stream of its own, does not decode, or does
/// not draw as it did. A requirement half answered is a requirement refused.
pub(super) fn followed(
    document: &Document,
    input: &pdf_archive::Report,
    refiled: Option<&Refiled>,
    substitutes: Option<&Substitutes>,
    metrics: Option<&Metrics>,
    cmaps: Option<&CmapRestated>,
    unshown: &Unshown,
) -> Result<Followed, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let (named, elsewhere) = super::sites::objects_named(input, &[ROW])?;
    if elsewhere {
        return Err(unread);
    }
    let mut followed = Followed::default();
    for id in named {
        // A damaged program no page shows text with leaves its descriptor, so the output has none
        // of it to follow anything (`doc/questions/A2637`, ADR 9815).
        if unshown.contains(id) {
            followed.removes_an_unshown_program = true;
            continue;
        }
        if refiled.is_some_and(|refiled| filed_otherwise(refiled, id))
            || substitutes.is_some_and(|substitutes| substitutes.dropped.contains(&id))
        {
            continue;
        }
        let restated_metrics = metrics.and_then(|metrics| metrics.at.get(&id));
        let embedded = substitutes.and_then(|substitutes| substitutes.written.get(&id));
        let from_source = restated_metrics.is_some() || embedded.is_none();
        if from_source
            && let Object::Stream(source) = document.get(id)
            && pdf_archive::program_stream_stopping_short(document, &source).is_some()
        {
            return Err(Because::NotBuiltYet(DECODED_IN_PART));
        }
        let stream = match restated_metrics.or(embedded) {
            Some(Object::Stream(stream)) => stream.clone(),
            Some(_) => return Err(unread),
            None => match document.get(id) {
                Object::Stream(stream) => stream,
                _ => return Err(unread),
            },
        };
        if let Some(written) = restated(document, &stream, from_source)? {
            followed.programs.insert(id, written);
        }
    }
    // not a repair: no metrics route ran, so it wrote no copies.
    for (id, stream) in metrics.map_or_default(|metrics| copies(metrics.written.iter())) {
        if let Some(written) = restated(document, stream, true)? {
            followed.programs.insert(id, written);
        }
    }
    // not a repair: no glyph was given, so no program was written with one (ADR 7725).
    for (id, stream) in cmaps.map_or_default(|cmaps| copies(cmaps.written())) {
        if let Some(written) = restated(document, stream, true)? {
            followed.programs.insert(id, written);
        }
    }
    Ok(followed)
}

/// The program `stream` holds restated in the note's layout, as a whole stream; `None` where the
/// program as written conforms already, and the preparation that writes it answers.
fn restated(
    document: &Document,
    stream: &Stream,
    source_bytes: bool,
) -> Result<Option<Object>, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let program = program_written(document, stream, source_bytes).ok_or(unread.clone())?;
    let laid_out = pdf_font::cff::with_layout_followed(&program).map_err(|refused| {
        Because::NotBuiltYetFrom(NOT_FOLLOWED, Box::new(Cause::CffLayout(refused)))
    })?;
    // The charstrings are judged in the program as laid out, which is the one written.
    let restated =
        match pdf_font::cff::with_charstrings_followed(laid_out.as_deref().unwrap_or(&program)) {
            Ok(Some(restated)) => restated,
            Ok(None) => match laid_out {
                Some(laid_out) => laid_out,
                None => return Ok(None),
            },
            Err(refused) => {
                return Err(Because::NotBuiltYetFrom(
                    NOT_FOLLOWED,
                    Box::new(Cause::CffCharstrings(refused)),
                ));
            }
        };
    if !super::compact_reals::draws_as_it_did(&program, &restated) {
        return Err(unread);
    }
    super::remedies::restated_stream(&stream.dict, &restated)
        .map(Some)
        .ok_or(unread)
}

/// The bare CFF programs a route writes at numbers of their own among `written`: each stream a
/// descriptor among them names under `/FontFile3`, of a `/Subtype` Table 124 files a bare CFF as.
fn copies<'a>(
    written: impl Iterator<Item = (&'a ObjectId, &'a Object)>,
) -> Vec<(ObjectId, &'a Stream)> {
    let written: BTreeMap<ObjectId, &Object> = written.map(|(id, object)| (*id, object)).collect();
    written
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(descriptor) => descriptor.get("FontFile3")?.as_reference(),
            _ => None,
        })
        .filter_map(|program| match written.get(&program).copied() {
            Some(Object::Stream(stream))
                if matches!(
                    stream
                        .dict
                        .get("Subtype")
                        .and_then(Object::as_name)
                        .map(pdf_syntax::Name::as_bytes),
                    Some(b"Type1C" | b"CIDFontType0C")
                ) =>
            {
                Some((program, stream.as_ref()))
            }
            _ => None,
        })
        .collect()
}

/// Whether `super::font_files` files the program at `id` as something other than a bare CFF
/// program, or writes another face in its place.
fn filed_otherwise(refiled: &Refiled, id: ObjectId) -> bool {
    refiled.faces.contains_key(&id)
        || refiled
            .at
            .get(&id)
            .is_some_and(|row| !matches!(row.subtype, Some("Type1C" | "CIDFontType0C")))
}

/// The program as this conversion writes it: decoded, and where it is the source's own, with
/// its digitless DICT reals restated as `super::compact_reals` restates them.
fn program_written(document: &Document, stream: &Stream, source: bool) -> Option<Vec<u8>> {
    let decoded = document.decoded_stream_data(stream)?;
    if !source {
        return Some(decoded.to_vec());
    }
    match pdf_font::cff::with_digitless_reals_restated(&decoded) {
        Ok(Some(restated)) => Some(restated),
        _ => Some(decoded.to_vec()),
    }
}
