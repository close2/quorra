//! An embedded sfnt program restated to follow the font directory the TrueType Reference Manual
//! and the OpenType specification give it, where that changes no byte a reader takes a glyph
//! from, or refused by the departure that stays (ADR 7557).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile2` program to the Manual and a `/FontFile3`
//! `OpenType` program to ISO/IEC 14496-22, for which the OpenType specification stands
//! (`doc/questions/A2310`), and ISO 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold
//! the file to both (`pdf_archive`'s `fonts/sfnt-programs-follow-their-format`, which
//! `pdf_font::sfnt_conformance::judge` decides). The answer is per program, and it is given for
//! the program **this conversion writes** at the object, not the source's bytes alone:
//!
//! - **A program the conversion files under a key no sfnt is filed under** (`super::font_files`:
//!   an sfnt filed as a bare CFF), and **one the embedding drops for a face** (`super::fonts`: a
//!   program the file holds only the front of, ADR 2636), is no sfnt program in the output, and
//!   the row does not reach it.
//! - **A program of the source's whose stream decodes only in part** — the data stops before its
//!   filter's end-of-data, or its check value disowns the bytes — and that no face replaces is
//!   refused as that: the bytes judged are the front of a program, so the departure is where they
//!   stop rather than a value its producer stated, and what the rest held no byte of the file
//!   states (`pdf_archive::program_stream_stopping_short`). Where no page shows text with the
//!   font, the program leaves its descriptor instead, at the loss `unshown-damaged-program`
//!   (`super::unshown_programs`, ADR 9815).
//! - **What is written at the object is judged**: the metrics route's program with its advances
//!   restated where it restates one, else the refiling's face, else the embedding's, else the
//!   source's. The metrics route's copies, written at numbers of their own for a font whose
//!   descriptor another font shares, are judged too: each carries its source's directory. So are
//!   the programs a TrueType font's restated `cmap` is written into (`super::fonts`'
//!   `CmapRestated`): each is its source's program with a `cmap` of this conversion's, and keeps
//!   every other table's bytes, a departure inside one included.
//! - **What `pdf_font::sfnt_conformance::with_format_followed` restates** — the search fields,
//!   records out of tag order, a table off its four-byte boundary, padding that is not zero, each
//!   table's checksum and `checkSumAdjustment`, and a `numTables` counting records past the tables
//!   whose every record past them names bytes past the program's end under no tag from inside a
//!   table, which OpenType's directory, "one for each top-level table in the font", does not
//!   count (ADR 8110) — is written: every table's bytes copied unchanged under a directory laid
//!   out again, so no glyph, no metric and no mapping changes. Neither
//!   invents a mark: each field states a value both texts derive from the tables. With them, two
//!   values inside a table no reader reads: a composite's flag bit 4, which both `glyf` pages have
//!   set to zero, cleared and every other bit of the outline kept (ADR 7621); and `cmap`'s encoding
//!   records sorted by platform and encoding, each subtable kept, where no code's glyph asked of
//!   the subtables in turn changes (ADR 7622). And six that change no glyph drawn and no
//!   advance: a format 4 subtable's search fields derived from its segment count (ADR 7678); the
//!   last format 4 subtable's `length` past the end of `cmap` cut to the table's end, where its
//!   arrays lie inside the table (ADR 7886), and one short of its own four arrays written as the
//!   table's end where they lie inside it (ADR 8111); a format 4 subtable's `reservedPad` written as the
//!   zero both `cmap` pages give it (ADR 7909); a format 4 subtable's last segment, 0xFFFF to
//!   0xFFFF with `idDelta` 1, whose `idRangeOffset` lands outside the subtable written with that
//!   offset 0, both `cmap` pages giving that segment as the one mapping 0xFFFF to glyph 0 (ADR
//!   8045); a `numberOfHMetrics` above the glyph count lowered to it, every pair kept in `hmtx`;
//!   and a zero bearing appended to `hmtx` for each glyph with no outline it omits one for, which
//!   OpenType's `hmtx` page has be zero (ADR 7677). A missing bearing of a glyph with an outline,
//!   or a missing advance, is refused: the program states no value for it. And one that gives the
//!   last glyph the range its own fields hold: `loca`'s last entry written as `glyf`'s length where
//!   it reaches past `glyf` only into the zeros padding it to its four-byte boundary, both `loca`
//!   pages having that entry end the last glyph's data, which is `glyf`'s (ADR 8078). Every glyph
//!   the source draws is drawn alike; the last, and each composite naming it, which a reader
//!   bounding a glyph by its table could not read, draws.
//!   And one that counts the glyphs the tables hold: `maxp`'s `numGlyphs` written as the count
//!   `loca` holds where `loca`'s last entry is `glyf`'s length and `hmtx` is exactly as long as that
//!   count asks, so that no table holds an outline, an advance or a bearing for a glyph past it
//!   (ADR 9222); every glyph of the program's count is drawn alike, those past the new count
//!   drawing nothing in either.
//! - **An `OpenType` program's `CFF ` table** is restated as `super::compact_layout` restates a
//!   bare CFF program (ADRs 7277, 7726 and 7757), by the same two `pdf_font::cff` restatements,
//!   and written back in place of the program's under a directory laid out again, every glyph
//!   drawn beside the source's (ADR 7758). The table is not run through `super::compact_reals`:
//!   `fonts/compact-font-reals-state-a-number` does not read a program `/OpenType` wraps, so a
//!   real in the table is written as the program states it.
//! - **A (1, 0) format 6 `cmap` subtable stating more entries than its bytes hold**, in a program
//!   embedded only by `CIDFontType2` fonts whose `/CIDToGIDMap` is a stream, is written with
//!   `entryCount` as the entries held and `length` to match
//!   (`pdf_font::sfnt_conformance::with_format_six_held`), and then restated as above. ISO 32000-2
//!   Table 115 has such a font reach every glyph through its map, so no PDF reader consults the
//!   subtable; the codes past the held entries no longer reach a glyph the bytes never held, which
//!   is the loss `unheld-cmap-entries` (ADR 8333, `doc/questions/A2501`), and a conversion that
//!   has not authorised it is refused. A program any other font embeds, or one a metrics or `cmap`
//!   route wrote at a number of its own, is refused as before.
//! - **Every other departure is refused by name**, with the page that states the rule: what such a
//!   program states — a glyph description, a `cmap` segment, a `head` field, a table the bytes do
//!   not hold (ADR 7679 names those a corpus shows), a table named twice, a `CFF ` table departing from its notes otherwise — is the producer's,
//!   and choosing another would be this converter's decision rather than its producer's.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use super::decision::{Because, Cause};
use super::font_files::Refiled;
use super::fonts::{CmapRestated, Metrics, Substitutes};
use super::unshown_programs::Unshown;

/// The requirement this module answers, by the identifier the validator reports it under.
pub(super) const ROW: &str = "fonts/sfnt-programs-follow-their-format";

/// Why a program is not restated to follow the font directory the texts give it.
const NOT_FOLLOWED: &str = "an embedded TrueType or OpenType program departs from the sfnt \
     format the TrueType Reference Manual and the OpenType specification give it, which ISO \
     32000-2 section 9.9's Table 124 and ISO 19005-2 section 6.2.11.2 (ISO 19005-4 section \
     6.2.10.2) require it to follow. This conversion restates such a program only where every \
     table keeps its bytes but for values no reader draws by: the font directory laid out again, \
     its search fields derived, its records in tag order, each table on a four-byte boundary \
     padded with zeros, every checksum and checkSumAdjustment summed, a numTables counting \
     records past the tables lowered to the records the tables have where each record past them \
     names bytes past the program's end under no tag from inside a table, a composite glyph's \
     reserved flag bit 4 cleared, the cmap table's encoding records sorted where no glyph a \
     code reaches changes, a format 4 cmap subtable's search fields derived from its segment \
     count, the last format 4 cmap subtable's length past the end of the table, or short of its \
     own arrays, written as the table's end where its arrays lie inside it, a format 4 cmap subtable's reservedPad written \
     as zero, a format 4 cmap subtable's last segment from 0xFFFF to 0xFFFF with an idDelta of 1 \
     written with an idRangeOffset of 0 where its own lands outside the subtable, which maps \
     0xFFFF to glyph 0 as both texts give that segment, the loca table's last entry written as \
     the glyf table's length where it reaches past it only into the zeros that pad it, a \
     numberOfHMetrics above the glyph count lowered to it where hmtx holds every pair, \
     maxp's numGlyphs written as the count the loca table holds where its last entry is the glyf \
     table's length and hmtx is exactly as long as that count asks, \
     and a zero side bearing written for each glyph with no outline whose bearing hmtx omits; and \
     an OpenType program's CFF table restated as a bare CFF program is; and, at the loss \
     unheld-cmap-entries, a Macintosh Roman format 6 cmap subtable stating more entries than its \
     bytes hold written with the entries held, where only CIDFontType2 fonts with a CIDToGIDMap \
     stream embed the program. \
     This program departs otherwise, at the place the cause names, and the value it states there is the producer's, so choosing another would be \
     this converter's decision rather than its producer's";

/// Why a program whose stream decodes only in part is not restated: what it holds is the front of
/// a program, and the departure the judge names in it is where the data stops.
const DECODED_IN_PART: &str = "an embedded TrueType or OpenType program departs from the sfnt \
     format the TrueType Reference Manual and the OpenType specification give it, and its \
     stream's data decodes only in part: it stops before its filter's end-of-data, or its check \
     value disowns the bytes (ISO 32000-2 section 7.4). The bytes judged are the front of a \
     program, so the departure is where they stop rather than a value its producer stated, and \
     what the rest of the program held no byte of the file states. Where a page draws the font \
     and a face is embedded in its place (fonts/font-programs-embedded), this requirement does \
     not reach the program; here none is, and writing the front alone would state a program its \
     producer never wrote";

/// Why a program that would be restated is not: a stream not of its own, or not decoded here.
const NOT_READ: &str = "an embedded TrueType or OpenType program departs from the font \
     directory the TrueType Reference Manual and the OpenType specification give it, and this \
     conversion restates such a program only where it is a stream of its own that this reader \
     decodes and writes again; this program is not that";

/// The restated programs, each keyed by the object it goes into, in the source's numbering.
#[derive(Debug, Default)]
pub(super) struct Followed {
    /// Each program stream, whole: new bytes, the `/Filter` they are written under, and the
    /// `/Length1` Table 125 states where the dictionary states one.
    pub(super) programs: BTreeMap<ObjectId, Object>,
    /// The programs among them whose (1, 0) format 6 `cmap` subtable was written with the entries
    /// it holds, the loss `unheld-cmap-entries` (ADR 8333).
    entries_unheld: BTreeSet<ObjectId>,
    /// Whether a program the requirement failed at is a damaged one no page shows text with, which
    /// is removed rather than restated: the loss `unshown-damaged-program` (ADR 9815).
    pub(super) removes_an_unshown_program: bool,
}

impl Followed {
    /// Whether a program was written with a format 6 subtable's unheld entries no longer stated,
    /// the loss `unheld-cmap-entries` (ADR 8333).
    pub(super) fn leaves_cmap_entries_unheld(&self) -> bool {
        !self.entries_unheld.is_empty()
    }
}

/// Every program [`ROW`] failed at, as the module comment answers it.
///
/// # Errors
///
/// [`NOT_FOLLOWED`] with the departure as its cause where a program departs otherwise than the
/// directory's restatement repairs; [`DECODED_IN_PART`] where the source's program it would judge
/// decodes only in part; [`NOT_READ`] where a program is not a stream of its own or does not
/// decode. A requirement half answered is a requirement refused.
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
    let unconsulted = mapped_by_stream_only(document);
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
        let written = metrics
            .and_then(|metrics| metrics.at.get(&id))
            .or_else(|| refiled.and_then(|refiled| refiled.faces.get(&id)))
            .or_else(|| substitutes.and_then(|substitutes| substitutes.written.get(&id)));
        let stream = match written {
            Some(Object::Stream(stream)) => stream.clone(),
            Some(_) => return Err(unread),
            None => match document.get(id) {
                Object::Stream(stream) => stream,
                _ => return Err(unread),
            },
        };
        let from_source =
            written.is_none() || metrics.is_some_and(|metrics| metrics.at.contains_key(&id));
        if from_source
            && let Object::Stream(source) = document.get(id)
            && pdf_archive::program_stream_stopping_short(document, &source).is_some()
        {
            return Err(Because::NotBuiltYet(DECODED_IN_PART));
        }
        if let Some((restated, unheld)) = restated(document, &stream, unconsulted.contains(&id))? {
            followed.programs.insert(id, restated);
            if unheld {
                followed.entries_unheld.insert(id);
            }
        }
    }
    // not a repair: no metrics route ran, so it wrote no copies.
    let mut added: BTreeMap<ObjectId, &Object> = metrics.map_or_default(|metrics| {
        metrics
            .written
            .iter()
            .map(|(id, object)| (*id, object))
            .collect()
    });
    // not a repair: no `cmap` was restated, so no program was written with one.
    added.extend(cmaps.map_or_default(|cmaps| {
        cmaps
            .written()
            .map(|(id, object)| (*id, object))
            .collect::<Vec<_>>()
    }));
    for (id, stream) in copies(&added) {
        if let Some((restated, _)) = restated(document, stream, false)? {
            followed.programs.insert(id, restated);
        }
    }
    Ok(followed)
}

/// Whether `super::font_files` files the program at `id` under a key no sfnt is filed under,
/// which makes it no sfnt program in the output.
fn filed_otherwise(refiled: &Refiled, id: ObjectId) -> bool {
    refiled.at.get(&id).is_some_and(|row| {
        !matches!(
            (row.key, row.subtype),
            ("FontFile2", _) | ("FontFile3", Some("OpenType"))
        )
    })
}

/// The sfnt programs the metrics route and the `cmap` restatement write at numbers of their own:
/// each stream a descriptor among `added` names under `/FontFile2`, or under `/FontFile3` with the
/// `/Subtype` `OpenType`.
fn copies<'a>(added: &BTreeMap<ObjectId, &'a Object>) -> Vec<(ObjectId, &'a Stream)> {
    let mut copies = Vec::new();
    for object in added.values() {
        let Object::Dictionary(descriptor) = object else {
            continue;
        };
        for key in ["FontFile2", "FontFile3"] {
            let Some(program) = descriptor.get(key).and_then(Object::as_reference) else {
                continue;
            };
            if let Some(Object::Stream(stream)) = added.get(&program).copied()
                && (key == "FontFile2" || states_open_type(stream))
            {
                copies.push((program, stream.as_ref()));
            }
        }
    }
    copies
}

/// Whether a `/FontFile3` stream states the `/Subtype` Table 124 files an sfnt under.
fn states_open_type(stream: &Stream) -> bool {
    stream
        .dict
        .get("Subtype")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"OpenType")
}

/// The program objects that only `CIDFontType2` fonts with a `/CIDToGIDMap` stream embed, each
/// under its descriptor's `/FontFile2`: ISO 32000-2 Table 115 has such a font reach every glyph
/// through the map, so no reader of the file looks a glyph up through the program's `cmap`. A
/// program another font embeds too is left out, because that font may read it (ADR 8333).
fn mapped_by_stream_only(document: &Document) -> BTreeSet<ObjectId> {
    let (mut mapped, mut read) = (BTreeSet::new(), BTreeSet::new());
    for number in document.xref().object_numbers() {
        let Object::Dictionary(font) = document.get(document.defined_id(number)) else {
            continue;
        };
        let Some(program) = document
            .get_key(&font, "FontDescriptor")
            .as_dict()
            .and_then(|descriptor| descriptor.get("FontFile2"))
            .and_then(Object::as_reference)
        else {
            continue;
        };
        let by_stream = document
            .get_key(&font, "Subtype")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"CIDFontType2")
            && matches!(document.get_key(&font, "CIDToGIDMap"), Object::Stream(_));
        if by_stream {
            mapped.insert(program);
        } else {
            read.insert(program);
        }
    }
    mapped.difference(&read).copied().collect()
}

/// The program `stream` holds restated, as a whole stream, and whether its format 6 subtable was
/// written with the entries it holds; `None` where it follows the texts already. Only where
/// `unconsulted` — no reader looks a glyph up through its `cmap` — is that subtable restated.
fn restated(
    document: &Document,
    stream: &Stream,
    unconsulted: bool,
) -> Result<Option<(Object, bool)>, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let decoded = document.decoded_stream_data(stream).ok_or(unread.clone())?;
    let (restated, unheld) = match pdf_font::sfnt_conformance::with_format_followed(&decoded) {
        Ok(Some(restated)) => (restated, false),
        Ok(None) => return Ok(None),
        Err(refused) => {
            let held = unconsulted
                .then(|| pdf_font::sfnt_conformance::with_format_six_held(&decoded))
                .flatten()
                .and_then(
                    |held| match pdf_font::sfnt_conformance::with_format_followed(&held) {
                        Ok(Some(restated)) => Some(restated),
                        // not a repair: the held count was the program's only departure, so the
                        // program with it is the one written.
                        Ok(None) => Some(held),
                        // not a repair: the held count does not answer the program, which the first
                        // refusal names.
                        Err(_) => None,
                    },
                );
            match held {
                Some(restated) => (restated, true),
                None => {
                    return Err(Because::NotBuiltYetFrom(
                        NOT_FOLLOWED,
                        Box::new(Cause::SfntFormat(refused)),
                    ));
                }
            }
        }
    };
    let mut dict: Dictionary = stream.dict.clone();
    // §9.9's Table 125: `/Length1` is the program's length, which a directory laid out again
    // changes by the padding it adds or drops.
    if document
        .get_key(&stream.dict, "Length1")
        .as_integral()
        .is_some()
    {
        let length = i64::try_from(restated.len()).map_err(|_| unread.clone())?;
        dict.insert(Name::new(&b"Length1"[..]), Object::Integer(length));
    }
    super::remedies::restated_stream(&dict, &restated)
        .map(|written| Some((written, unheld)))
        .ok_or(unread)
}
