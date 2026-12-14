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
//!   version 0 or 79 is) is no bare CFF program in the output, and the row does not reach it.
//! - **A program the metrics route restates** (`Metrics::at`: its advances restated in the
//!   bytes as read) is judged as that route writes it, and so is each copy it writes at a number
//!   of its own (`Metrics::written`). Otherwise a program the embedding writes again
//!   (`Substitutes::written`: as read, or whole) is judged as written, and else the source's. A
//!   program carrying the source's bytes — the source's own, or the metrics route's restatement
//!   of them — is judged with its digitless reals restated as `super::compact_reals` restates
//!   them, since that restatement goes into the same stream.
//! - **What `pdf_font::cff::with_layout_followed` restates** — a delta array with no operand
//!   dropped, a Font DICT given the empty Private DICT section 15 allows — is written, and only
//!   where every glyph of the restated program draws the outline it drew, segment for segment.
//!   Neither invents a mark: each states, in the form the note admits, the value the note's own
//!   default already gave.
//! - **Every other departure is refused by name**, with the section of the note it breaks: the
//!   value such a program meant — a number that does not end, a glyph no Font DICT is selected for,
//!   an offset outside the program — is not in the file, and choosing one would be this
//!   converter's decision rather than its producer's.

use std::collections::BTreeMap;

use pdf_syntax::{Document, Object, ObjectId, Stream};

use super::decision::{Because, Cause};
use super::font_files::Refiled;
use super::fonts::{Metrics, Substitutes};

/// The requirement this module answers, by the identifier the validator reports it under.
pub(super) const ROW: &str = "fonts/compact-font-programs-follow-their-format";

/// Why a program is not restated to follow the note's layout.
const NOT_FOLLOWED: &str = "an embedded CFF program departs from the layout Adobe Technical Note \
     #5176 gives it, which ISO 32000-2 section 9.9's Table 124 and ISO 19005-2 section 6.2.11.2 \
     (ISO 19005-4 section 6.2.10.2) require it to follow. This conversion restates such a program \
     only where the restatement changes nothing a reader draws: a delta array with no operand \
     dropped (the note's Table 6 and Table 23), and a Font DICT given the empty Private DICT its \
     sections 15 and 18 allow. This program departs otherwise, at the place the cause names, and \
     what it meant there is not stated in the file, so choosing a value would be this converter's \
     decision rather than its producer's";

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
}

/// Every program [`ROW`] failed at, as the module comment answers it.
///
/// # Errors
///
/// [`NOT_FOLLOWED`] with the departure as its cause where a program departs otherwise than the
/// two restatements repair; [`NOT_READ`] where a program is not a stream of its own, does not
/// decode, or does not draw as it did. A requirement half answered is a requirement refused.
pub(super) fn followed(
    document: &Document,
    input: &pdf_archive::Report,
    refiled: Option<&Refiled>,
    substitutes: Option<&Substitutes>,
    metrics: Option<&Metrics>,
) -> Result<Followed, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let (named, elsewhere) = super::sites::objects_named(input, &[ROW])?;
    if elsewhere {
        return Err(unread);
    }
    let mut followed = Followed::default();
    for id in named {
        if refiled.is_some_and(|refiled| filed_otherwise(refiled, id)) {
            continue;
        }
        let restated_metrics = metrics.and_then(|metrics| metrics.at.get(&id));
        let embedded = substitutes.and_then(|substitutes| substitutes.written.get(&id));
        let stream = match restated_metrics.or(embedded) {
            Some(Object::Stream(stream)) => stream.clone(),
            Some(_) => return Err(unread),
            None => match document.get(id) {
                Object::Stream(stream) => stream,
                _ => return Err(unread),
            },
        };
        let source_bytes = restated_metrics.is_some() || embedded.is_none();
        if let Some(written) = restated(document, &stream, source_bytes)? {
            followed.programs.insert(id, written);
        }
    }
    // not a repair: no metrics route ran, so it wrote no copies.
    for (id, stream) in metrics.map_or_default(copies) {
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
    let restated = match pdf_font::cff::with_layout_followed(&program) {
        Ok(Some(restated)) => restated,
        Ok(None) => return Ok(None),
        Err(refused) => {
            return Err(Because::NotBuiltYetFrom(
                NOT_FOLLOWED,
                Box::new(Cause::CffLayout(refused)),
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

/// The bare CFF programs the metrics route writes at numbers of their own: each stream a
/// descriptor it writes names under `/FontFile3`, of a `/Subtype` Table 124 files a bare CFF as.
fn copies(metrics: &Metrics) -> Vec<(ObjectId, &Stream)> {
    metrics
        .written
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(descriptor) => descriptor.get("FontFile3")?.as_reference(),
            _ => None,
        })
        .filter_map(|program| match metrics.written.get(&program) {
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
