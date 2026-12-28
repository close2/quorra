//! A font program filed under the key, and for a `/FontFile3` the `/Subtype`, of its format.
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 require a font program
//! embedded as ISO 32000 section 9.9 defines it. ISO 32000-2 §9.9's Table 124 files each format
//! under a descriptor key by the dictionaries that may carry it, and §9.9's Table 125 makes a
//! `/FontFile3` name the format:
//!
//! > A name specifying the format of the embedded font program. The name shall be Type1C for Type
//! > 1 compact fonts, CIDFontType0C for Type 0 compact CIDFonts, or OpenType for OpenType fonts.
//!
//! A producer can file a program under the wrong key or name and cannot write the wrong leading
//! bytes, so where the bytes settle a format a row admits under the font's dictionary, the program
//! is refiled there and nothing else changes: it is carried byte for byte, and this reader already
//! chose its reader by those bytes (`pdf_font::program`). A row under the same key is taken first,
//! which restates the name alone; failing that, a `/FontFile3` row, which moves the stream to that
//! key and drops the three lengths a compact program does not state. Moving a program the other
//! way would need lengths this conversion does not compute, and where no row admits the pairing no
//! filing is true of it, and making one true would change the program's format, so the document is
//! refused by that sentence (ADR 2307).
//!
//! **A Type 1 program under a `CIDFontType0` dictionary is the CID-keyed CFF that draws the same
//! glyphs** (ADR 3173, the construction of ADR 3155). Table 124 gives that dictionary a CFF under
//! `/FontFile3` `/CIDFontType0C`, and this reader selects glyph *n* of the Type 1 program for CID
//! *n* by §9.7.4.2's rule for a CFF without `CIDFont` operators; `pdf_font::type1::as_cid_keyed_cff`
//! writes each charstring as the Type 2 one drawing the same outline, gives glyph *n* the CID *n*,
//! and proves every glyph before the program is kept ([`as_cid_keyed`]). The program moves to that
//! row as a whole stream, and the dictionary loses the `/CIDToGIDMap` Table 115 states of a Type 2
//! `CIDFont` alone.
//!
//! **A CFF-flavoured OpenType program under a simple `TrueType` dictionary is the `Type1` font
//! that names each code's glyph** (ADR 3078). Table 124 admits a name-keyed one under `Type1`,
//! where §9.9.1 selects its glyphs by §9.6.5.2's names rather than §9.6.5.4's `cmap`, so the
//! dictionary is retyped with an encoding giving every code the charset name of the glyph this
//! reader drew it with, proved by loading the retyped font and comparing each code
//! ([`type1_names`]); the program moves to the `/FontFile3` `/OpenType` row.
//!
//! **A `glyf` program under a `CIDFontType0` dictionary is the `CIDFontType2` that selects the same
//! glyphs** (ADR 2716). §9.7.4.2 states how a Type 0 `CIDFont` selects a glyph of a CFF program
//! only; for a `glyf` one this reader takes the `/CIDToGIDMap` route a Type 2 `CIDFont` is given
//! (`pdf_font::composite::cid_to_glyph`), the identity where the entry is absent. §9.7.4.1's
//! Table 115 says of that entry under a Type 2 `CIDFont`:
//!
//! > If the value of CIDToGIDMap is a name, it shall be Identity , indicating that the mapping
//! > between CIDs and glyph indices is the identity mapping.
//!
//! So the dictionary becomes `CIDFontType2`, the map it states is kept, an absent one is written
//! as the `Identity` this reader already read, and the program takes the `CIDFontType2` row under
//! the key it is filed by. A map naming anything else is one this reader refuses to draw through,
//! and the document keeps its refusal.
//!
//! **One such change selects the same glyphs, and is made** (ADR 2326). A CFF-flavoured
//! OpenType program under a `CIDFontType2` dictionary is in no row, and Table 124 admits it under
//! `CIDFontType0`. §9.7.4.1's Table 115 says what an `Identity` map does under the first:
//!
//! > If the value of CIDToGIDMap is a name, it shall be Identity , indicating that the mapping
//! > between CIDs and glyph indices is the identity mapping.
//!
//! and §9.7.4.2 what the second does with a CFF whose Top DICT does not use `CIDFont` operators:
//!
//! > The CIDs shall be used directly as GID values, and the glyph procedure shall be retrieved
//! > using the CharStrings INDEX
//!
//! So where the map is `Identity` and the program is keyed by name, every CID selects the glyph
//! index it selected before, and the dictionary becomes `CIDFontType0`, its `/CIDToGIDMap` — an
//! entry Table 115 gives a Type 2 `CIDFont` alone — removed, and its program moved to the
//! `/FontFile3` `/OpenType` row. **A map stated as a stream** sends CID *c* to the glyph index in
//! its bytes 2*c* and 2*c* + 1, so the CIDs change to the glyph indices they selected: the `Type0`
//! font's encoding and the widths are re-keyed the same way ([`glyph_indices`], ADR 2342). No map,
//! or a CID-keyed program, which §9.7.4.2 sends through the charset, selects glyphs nothing says
//! the source selected, and is refused.
//!
//! **A font collection is no row's**: the TrueType Reference Manual's font file opens with its own
//! font directory, whose scaler type names the one font's outlines, and a `ttcf` header names
//! none. The face this reader draws, the one the descriptor's `/FontName` names (ADR 0141), is
//! written out of it as a program of its own and filed by its own format; a collection none of
//! whose faces carries that name is refused by a sentence of its own (ADR 2343).

mod glyph_indices;
mod type1_names;

pub(crate) use type1_names::as_type1;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::Survey;
use pdf_archive::{Outcome, Part, Table124Row, Target};
use pdf_font::embedding::Keying;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};

use super::decision::Because;
use super::prepare::Spare;
use super::shown_fonts::ShownByObject;
use super::to_unicode::DerivedMaps;
use super::to_unicode::beside_encoding::{Beside, Otherwise};
use super::to_unicode::unknown::{Counting, UnknownCharacters, font_name};

/// The requirement a refiled program answers.
pub(super) const REQUIREMENT: &str = "fonts/font-programs-filed-by-their-format";

/// Why a program no row admits keeps its refusal.
const NO_ROW: &str = "a font program is in a format ISO 32000-2's Table 124 admits under no key \
     in the dictionary that names it. No filing is true of it, and making one true would change \
     the program's format or the font dictionary's subtype and with it how a code selects a glyph \
     (sections 9.6.5 and 9.7.4.2), which is a reinterpretation this conversion does not make";

/// Why a Type 1 program under a `CIDFontType0` that is not written as a CID-keyed CFF keeps its
/// refusal (ADR 3173).
const NOT_CONVERTED: &str = "a Type 1 program is under a CIDFontType0 dictionary, where ISO \
     32000-2's Table 124 files a CID-keyed CFF, and it is not written as one: its FontMatrix is \
     not the 1000-unit one, a charstring does not run or does not read back drawing the outline \
     and width it drew, or a dictionary naming it is written inside its Type 0 font, states no \
     CIDSystemInfo, or states another than a second one naming the same program";

/// Why a `TrueType` font over a CFF-flavoured program that a TrueType row also binds keeps its
/// refusal.
const A_TRUETYPE_ROW_TOO: &str = "a simple TrueType font over a CFF-flavoured OpenType program \
     would be written as the Type1 font Table 124 admits it under, and a requirement ISO 19005 \
     states of TrueType fonts alone also failed at it at more places than the validator's report \
     lists, so the places the retyping ends cannot be told from the rest, and that requirement's \
     own rewrite would write the font as a TrueType font again";

/// Why a `glyf` program under a `CIDFontType0` whose `/CIDToGIDMap` names something other than
/// `Identity` keeps its refusal.
const NO_MAP_TO_KEEP: &str = "a glyf program is under a CIDFontType0 dictionary, which Table 124 \
     admits only under CIDFontType2, and the dictionary's CIDToGIDMap names something other than \
     Identity, the one name Table 115 allows, so there is no map this reader selects glyphs by for \
     the CIDFontType2 to state";

/// Why a program whose format the bytes do not settle keeps its refusal.
const NO_FORMAT: &str = "a FontFile3 states no Subtype Table 125 names, and its program's bytes \
     are in no format this reader can name, so there is no name to give it";

/// Why a program Table 124 files only under a key this conversion does not move into keeps its
/// refusal.
const NOT_INTO_THAT_KEY: &str = "a font program is filed under a key its format is not, and the \
     key Table 124 gives it is FontFile or FontFile2, whose stream states lengths of the program's \
     own parts that this conversion does not compute";

/// Why a program no font dictionary in the file names keeps its refusal.
const NO_DICTIONARY: &str = "a font program the validator named is reached through a font \
     dictionary, or a descriptor written inside one, that this conversion's walk of the file's \
     objects does not edit, so it is not refiled";

/// Why a CFF-flavoured program under a `CIDFontType2` whose CIDs would select other glyphs under
/// `CIDFontType0` keeps its refusal.
const NOT_THE_SAME_GLYPHS: &str = "a CFF-flavoured OpenType program is under a CIDFontType2 \
     dictionary, and Table 124 admits it only under CIDFontType0. Under that subtype section \
     9.7.4.2 uses a CID directly as the glyph index of a name-keyed program and sends it through \
     the charset of a CID-keyed one; here the dictionary states no CIDToGIDMap, or the program is \
     CID-keyed, so nothing says which glyph each CID selected before";

/// Why a font collection keeps its refusal.
const A_COLLECTION: &str = "a font program is a font collection, a ttcf header over several \
     fonts' directories. Table 124 files a TrueType font program as the TrueType Reference Manual \
     describes one, a single font whose file opens with its own font directory, and an OpenType \
     program likewise as one font, so no key holds it. The face the descriptor's FontName names \
     would be written out as a program of its own (doc/adr/2343), and here no face of the \
     collection carries that name, or the dictionaries naming the program name different faces";

/// Why a program whose glyphs cannot be counted keeps its refusal.
const NOT_COUNTED: &str = "a CFF-flavoured OpenType program under a CIDFontType2 dictionary \
     states no glyph count this reader can read, so no CID can be shown to be one of its glyph \
     indices";

/// Where each misfiled program goes.
#[derive(Debug, Default)]
pub(super) struct Refiled {
    /// The row each program stream is filed under, by the stream's object.
    pub(super) at: BTreeMap<ObjectId, Table124Row>,
    /// The key each descriptor whose program moves to `/FontFile3` names it by now.
    pub(super) moved: BTreeMap<ObjectId, &'static str>,
    /// The program streams that move key, which lose the lengths a compact program does not state.
    pub(super) moved_programs: BTreeSet<ObjectId>,
    /// The `CIDFontType2` dictionaries that become `CIDFontType0`, each losing its
    /// `/CIDToGIDMap` (ADR 2326).
    pub(super) retyped: BTreeSet<ObjectId>,
    /// The `CIDFontType0` dictionaries over a `glyf` program that become `CIDFontType2`, each
    /// stating the `/CIDToGIDMap` this reader selected glyphs by (ADR 2716).
    pub(super) to_type2: BTreeSet<ObjectId>,
    /// The simple `TrueType` dictionaries over a name-keyed CFF-flavoured OpenType program that
    /// become `Type1`, each with the `/Encoding` naming the glyph every code drew (ADR 3078) and the
    /// map beside it, where one keeps its characters ([`Self::keep_the_characters`]).
    pub(super) to_type1: BTreeMap<ObjectId, type1_names::AsType1>,
    /// Those maps, by the objects they are written as.
    maps: BTreeMap<ObjectId, Object>,
    /// The report's line for each of them.
    pub(super) said: Vec<String>,
    /// The `Type0` fonts whose descendant, written directly inside their `/DescendantFonts`,
    /// becomes `CIDFontType2` in the same way.
    pub(super) to_type2_within: BTreeSet<ObjectId>,
    /// Of those, the ones whose map was a stream, with the widths and encodings that re-key their
    /// CIDs to glyph indices (ADR 2342).
    pub(super) rekeyed: BTreeMap<ObjectId, glyph_indices::Rekeyed>,
    /// For each `Type0` font whose `/Encoding` is re-keyed, the `CMap` stream it names now.
    pub(super) encodings: BTreeMap<ObjectId, ObjectId>,
    /// The fonts written as `Type1` whose encoding's names answer for a code this reader counted on to a
    /// character for, which the archive then does not give, or states as this reader's.
    pub(super) unknown: BTreeMap<ObjectId, UnknownCharacters>,
    /// The program streams that held a font collection, each now the one face its descriptor
    /// names, as a whole stream (ADR 2343).
    pub(super) faces: BTreeMap<ObjectId, Object>,
    /// Every `Type0` font of the file by the descendant it names, searched once, at the first
    /// re-keying (`doc/adr/5647`).
    parents: Option<glyph_indices::Parents>,
}

impl Refiled {
    /// Gives each font written as `Type1` the `/ToUnicode` it needs to read as it does in the source
    /// (ISO 32000-2 §9.10.2): its new encoding names glyphs by the program's charset, which states no
    /// character of the file's.
    ///
    /// `survey` is the document's where one was made; one is made here where it was not, and only for a
    /// document with such a font. `maps` is what the rows about `/ToUnicode` write, which stands in the
    /// place of any map of this route's, and `as_read` whether maps are written as this reader read them.
    ///
    /// # Errors
    ///
    /// A refusal where a font does not load again, or where no object number is left for a map.
    pub(super) fn keep_the_characters(
        &mut self,
        (document, target, counting): (&Document, Target, Counting),
        survey: Option<&Survey>,
        (maps, as_read): (Option<&DerivedMaps>, bool),
        spare: &mut Spare,
    ) -> Result<(), Because> {
        if self.to_type1.is_empty() {
            return Ok(());
        }
        let made;
        let survey = if let Some(survey) = survey {
            survey
        } else {
            made = Survey::of(document);
            &made
        };
        let shown = ShownByObject::of(survey);
        for (font, written) in &mut self.to_type1 {
            let Object::Dictionary(dict) = document.get(*font) else {
                continue;
            };
            let Some(used) = shown
                .font(*font)
                .filter(|_| maps.is_none_or(|maps| !maps.at.contains_key(font)))
            else {
                continue;
            };
            let Some(map) = type1_names::characters(
                (document, target, counting),
                &dict,
                written,
                used,
                Otherwise::TheProducers { as_read },
            )?
            else {
                continue;
            };
            let at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_MAP_NUMBER))?;
            self.said.push(line_of(document, *font, &dict, &map));
            self.unknown.extend(map.lost.map(|lost| (*font, lost)));
            written.to_unicode = Some(at);
            self.maps.insert(at, map.stream);
        }
        Ok(())
    }

    /// The `CMap` streams the re-keyed encodings and the fonts written as `Type1` name, for the
    /// conversion to add.
    pub(super) fn written(&self) -> impl Iterator<Item = (&ObjectId, &Object)> {
        self.rekeyed
            .values()
            .flat_map(|rekeyed| rekeyed.written.iter())
            .chain(&self.maps)
    }
}

/// Why a font is not written as `Type1` where the map beside its encoding has no object to go in.
const NO_MAP_NUMBER: &str = "a simple TrueType font over a CFF-flavoured OpenType program, written \
     as the Type1 font its program is admitted under, needs a ToUnicode map to keep its characters, \
     and this document leaves no object number for one";

/// How a `CIDFontType2` dictionary maps its CIDs to glyph indices (Table 115).
#[derive(Clone, Copy)]
enum CidMap {
    /// The name `Identity`.
    Identity,
    /// A stream.
    Stream,
    /// No entry.
    Absent,
    /// An entry that is neither.
    Other,
}

/// One dictionary naming a program: its `/Subtype`, its own object and its descriptor's where
/// each is one, and the key the descriptor files the program under.
struct Holder {
    /// The font dictionary's `/Subtype`, the descendant's for a composite font.
    subtype: String,
    /// The font dictionary's own object, `None` where it is written inside another.
    font: Option<ObjectId>,
    /// The `Type0` font whose `/DescendantFonts` holds the dictionary written directly, where it is.
    within: Option<ObjectId>,
    /// How the dictionary's `/CIDToGIDMap` maps CIDs to glyph indices.
    map: CidMap,
    /// The descriptor's `/FontName`, which names the face of a collection (ADR 0141).
    font_name: Option<String>,
    /// The descriptor's own object, `None` where it is written inside the font dictionary.
    descriptor: Option<ObjectId>,
    /// The key the program is under now.
    key: &'static str,
}

/// How a dictionary becomes `CIDFontType0` to take a row, where it does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Retyping {
    /// It keeps its subtype.
    None,
    /// Its CIDs are already the glyph indices they select (ADR 2326).
    SameCids,
    /// Its CIDs change to the glyph indices they selected (ADR 2342).
    GlyphIndices,
    /// A `CIDFontType0` over a `glyf` program becomes `CIDFontType2`, its map kept (ADR 2716).
    ToType2,
    /// A simple `TrueType` over a name-keyed CFF program becomes `Type1`, each code named by the
    /// glyph it drew (ADR 3078).
    ToType1,
}

/// The rows a program takes under `holder`, and whether its dictionary becomes `CIDFontType0`
/// to take them.
///
/// Table 124's rows under the dictionary's own subtype where there are any; for a `CIDFontType2`
/// over a CFF-flavoured OpenType program, which has none, `CIDFontType0`'s rows where each CID
/// can be shown to select the glyph it selected (the module's comment), and the refusal naming
/// why not where it cannot.
fn rows_for(holder: &Holder, program: &[u8]) -> Result<(Vec<Table124Row>, Retyping), Because> {
    let rows = pdf_archive::table_124_rows(&holder.subtype, program)
        .ok_or(Because::NotBuiltYet(NO_FORMAT))?;
    let tables = pdf_font::embedding::sfnt_tables(program);
    let wrapped_cff = tables
        .as_ref()
        .is_some_and(|tables| tables.carries(b"CFF "));
    let glyf = tables
        .as_ref()
        .is_some_and(|tables| tables.carries(b"glyf"));
    if rows.is_empty() && holder.subtype == "CIDFontType0" && glyf && !wrapped_cff {
        if matches!(holder.map, CidMap::Other) {
            return Err(Because::NotBuiltYet(NO_MAP_TO_KEEP));
        }
        let rows = pdf_archive::table_124_rows("CIDFontType2", program)
            .ok_or(Because::NotBuiltYet(NO_FORMAT))?;
        return Ok((rows, Retyping::ToType2));
    }
    let by_name = tables.as_ref().and_then(|tables| tables.cff) == Some(Keying::ByName);
    if rows.is_empty() && holder.subtype == "TrueType" && wrapped_cff && by_name {
        let rows =
            pdf_archive::table_124_rows("Type1", program).ok_or(Because::NotBuiltYet(NO_FORMAT))?;
        return Ok((rows, Retyping::ToType1));
    }
    if !rows.is_empty() || holder.subtype != "CIDFontType2" || !wrapped_cff {
        return Ok((rows, Retyping::None));
    }
    let retyping = match (holder.map, by_name) {
        (CidMap::Identity, true) => Retyping::SameCids,
        (CidMap::Stream, true) => Retyping::GlyphIndices,
        _ => return Err(Because::NotBuiltYet(NOT_THE_SAME_GLYPHS)),
    };
    let rows = pdf_archive::table_124_rows("CIDFontType0", program)
        .ok_or(Because::NotBuiltYet(NO_FORMAT))?;
    Ok((rows, retyping))
}

/// The face of a collection the dictionaries naming it all name, written out as one program.
fn face_of(naming: &[Holder], collection: &[u8]) -> Result<Vec<u8>, Because> {
    let mut names = naming.iter().map(|holder| holder.font_name.as_deref());
    let first = names.next().flatten();
    let name = first
        .filter(|first| names.all(|name| name == Some(*first)))
        .ok_or(Because::NotBuiltYet(A_COLLECTION))?;
    pdf_font::embedding::collection_face(collection, name).ok_or(Because::NotBuiltYet(A_COLLECTION))
}

/// Where every program the requirement failed at is refiled, or why none is.
///
/// **Nothing is judged here**: `pdf_archive::table_124_rows` is the requirement's own reading of
/// Table 124, asked again of the same bytes, so a filing this writes is one that row admits.
pub(super) fn refiled(
    document: &Document,
    input: &pdf_archive::Report,
    spare: &mut Spare,
) -> Result<Refiled, Because> {
    let named = programs_named(input)?;
    let holders = dictionaries_naming_each_program(document);
    let mut out = Refiled::default();
    for id in named {
        let Object::Stream(stream) = document.get(id) else {
            return Err(Because::NotBuiltYet(NO_DICTIONARY));
        };
        let decoded = document
            .decoded_stream_data(&stream)
            .ok_or(Because::NotBuiltYet(NO_FORMAT))?;
        // A Type 1 program framed in PFB segment headers is read for its row unframed, as the
        // validator reads it (`pdf_archive::type1_sections`, `doc/adr/3375`).
        let unframed = pdf_archive::type1_sections(&decoded)
            .filter(|sections| sections.framed)
            .map(|sections| sections.program);
        let program: &[u8] = unframed.as_deref().unwrap_or(&decoded);
        let naming = holders
            .get(&id)
            .filter(|naming| !naming.is_empty())
            .ok_or(Because::NotBuiltYet(NO_DICTIONARY))?;
        // A collection is filed as the face written out of it, so the row is that face's; a Type
        // 1 program under a `CIDFontType0` as the CID-keyed CFF written from it (ADR 3173).
        let face = if program.starts_with(b"ttcf") {
            Some(face_of(naming, program)?)
        } else if program.starts_with(TYPE1)
            && naming.iter().any(|holder| holder.subtype == "CIDFontType0")
        {
            Some(as_cid_keyed(document, naming, program, &mut out)?)
        } else {
            None
        };
        let program = face.as_deref().unwrap_or(program);
        // One program under two dictionaries is one stream, so every dictionary naming it has to
        // be given the same filing.
        let mut chosen: Option<Table124Row> = None;
        for holder in naming {
            let (rows, retyping) = rows_for(holder, program)?;
            retype(&mut out, holder, retyping, document, input, program, spare)?;
            let row = rows
                .iter()
                .find(|row| row.key == holder.key)
                .or_else(|| rows.iter().find(|row| row.key == "FontFile3"))
                .copied();
            let row = match (row, rows.is_empty()) {
                (Some(row), _) => row,
                (None, true) => return Err(Because::NotBuiltYet(NO_ROW)),
                (None, false) => return Err(Because::NotBuiltYet(NOT_INTO_THAT_KEY)),
            };
            if chosen.is_some_and(|chosen| chosen != row) {
                return Err(Because::NotBuiltYet(NO_ROW));
            }
            chosen = Some(row);
            if row.key != holder.key {
                let descriptor = holder
                    .descriptor
                    .ok_or(Because::NotBuiltYet(NO_DICTIONARY))?;
                out.moved.insert(descriptor, holder.key);
                out.moved_programs.insert(id);
            }
        }
        if let Some(row) = chosen {
            out.at.insert(id, row);
            // The face's stream is written whole: its bytes, its name where the row states one,
            // and the `/Length1` Table 125 asks of a `/FontFile2` alone.
            if let Some(face) = &face {
                let mut dict = stream.dict.clone();
                if let Some(subtype) = row.subtype {
                    dict.insert(
                        Name::new(&b"Subtype"[..]),
                        Object::Name(Name::new(subtype.as_bytes())),
                    );
                }
                let written =
                    super::fonts::program_stream(Some(&dict), face, row.key == "FontFile2")
                        .ok_or(Because::NotBuiltYet(A_COLLECTION))?;
                out.faces.insert(id, written);
            } else if row.key == "FontFile"
                && let Some(sections) = pdf_archive::type1_sections(&decoded)
                && (sections.framed
                    || sections.hexadecimal
                    || !states_its_sections(document, &stream.dict, &sections))
            {
                out.faces.insert(id, measured(&stream, &sections)?);
            }
        }
    }
    Ok(out)
}

/// Why a Type 1 program whose portions are restated cannot be written back.
const MEASURED_WILL_NOT_ENCODE: &str = "a Type 1 font program whose PFB segment headers are \
     removed, whose hexadecimal encrypted portion is written in binary, or whose three lengths are \
     restated, cannot be written back: it will not re-encode, \
     or its /DecodeParms names another object that discarding the parameters would orphan";

/// Whether a `/FontFile` stream's `/Length1` and `/Length2` divide its program where the portions
/// meet, the validator's own reading (`pdf_archive::Type1Sections::stated_by`).
fn states_its_sections(
    document: &Document,
    dict: &Dictionary,
    sections: &pdf_archive::Type1Sections,
) -> bool {
    let stated = |name: &str| {
        document
            .get_key(dict, name)
            .as_integral()
            .and_then(|length| usize::try_from(length).ok())
    };
    sections.stated_by(stated("Length1"), stated("Length2"))
}

/// A Type 1 program written as Table 124 files it under `/FontFile`: PFB's segment headers
/// removed, a hexadecimal encrypted portion written as the binary it encodes, and `/Length1`, `/Length2` and `/Length3` stating where its portions meet
/// (`doc/adr/3375`).
///
/// Every byte of the program is the producer's and this reader already read it so, framing
/// skipped (`pdf_font::type1`), so no glyph changes; what is written new is the framing PDF does
/// not carry and the three lengths Table 125 asks for.
fn measured(stream: &Stream, sections: &pdf_archive::Type1Sections) -> Result<Object, Because> {
    let mut dict = stream.dict.clone();
    for (name, length) in [
        ("Length1", sections.clear),
        ("Length2", sections.encrypted),
        ("Length3", sections.fixed),
    ] {
        dict.insert(
            Name::new(name.as_bytes()),
            Object::Integer(i64::try_from(length).unwrap_or(i64::MAX)),
        );
    }
    let restated = Stream {
        dict,
        data: stream.data.clone(),
        decryption_failed: false,
    };
    super::hexadecimal::repaired(&restated, &sections.program)
        .ok_or(Because::NotBuiltYet(MEASURED_WILL_NOT_ENCODE))
}

/// How a Type 1 program's clear-text portion opens (Adobe Type 1 Font Format section 2.4), the
/// test `pdf_archive::table_124_rows` reads the format by.
const TYPE1: &[u8] = b"%!";

/// A Type 1 program under `CIDFontType0` dictionaries, written as the CID-keyed CFF Table 124
/// files there (ADR 3173), each dictionary added to [`Refiled::retyped`] so that it loses the
/// `/CIDToGIDMap` Table 115 states of a Type 2 `CIDFont` alone.
///
/// The program's charset gives glyph *n* the CID *n*, which is the glyph this reader selected for
/// CID *n* in the Type 1 program by §9.7.4.2's rule for a CFF without `CIDFont` operators
/// (`pdf_font::composite`); `pdf_font::type1::as_cid_keyed_cff` proves every glyph draws the
/// outline it drew before returning it. Its `ROS` is the dictionaries' own `/CIDSystemInfo`, which
/// §9.7.3 makes the character collection the CIDs are in.
fn as_cid_keyed(
    document: &Document,
    naming: &[Holder],
    program: &[u8],
    out: &mut Refiled,
) -> Result<Vec<u8>, Because> {
    let refused = Because::NotBuiltYet(NOT_CONVERTED);
    let mut system: Option<pdf_font::embed::SystemInfo> = None;
    let mut fonts = Vec::new();
    for holder in naming {
        let font = holder
            .font
            .filter(|_| holder.subtype == "CIDFontType0")
            .ok_or(refused.clone())?;
        let Object::Dictionary(dict) = document.get(font) else {
            return Err(refused);
        };
        let stated = system_info(document, &dict).ok_or(refused.clone())?;
        if system.as_ref().is_some_and(|system| *system != stated) {
            return Err(refused);
        }
        system = Some(stated);
        fonts.push(font);
    }
    let system = system.ok_or(refused.clone())?;
    let converted = pdf_font::type1::as_cid_keyed_cff(program, &system).map_err(|_| refused)?;
    out.retyped.extend(fonts);
    Ok(converted)
}

/// A `CIDFont` dictionary's `/CIDSystemInfo` (§9.7.3, Table 114), where it states all three entries.
fn system_info(document: &Document, font: &Dictionary) -> Option<pdf_font::embed::SystemInfo> {
    let info = document.get_key(font, "CIDSystemInfo");
    let info = info.as_dict()?;
    Some(pdf_font::embed::SystemInfo {
        registry: document.get_key(info, "Registry").as_string()?.to_vec(),
        ordering: document.get_key(info, "Ordering").as_string()?.to_vec(),
        supplement: document.get_key(info, "Supplement").as_integral()?,
    })
}

/// The program streams the requirement failed at, or why they cannot all be named.
fn programs_named(input: &pdf_archive::Report) -> Result<BTreeSet<ObjectId>, Because> {
    let mut named = BTreeSet::new();
    for judgement in input
        .failures()
        .filter(|judgement| judgement.id == REQUIREMENT)
    {
        let places = super::sites::places_failed(judgement)?;
        for place in places {
            named.insert(place.object.ok_or(Because::NotBuiltYet(NO_DICTIONARY))?);
        }
    }
    Ok(named)
}

/// The simple `TrueType` dictionaries [`refiled`] writes as `Type1` fonts, each with the encoding the
/// retyping proves selects the glyphs it selected (ADR 3078).
///
/// Asked before the routes ISO 19005's TrueType rows prepare, because those rows end at a font
/// that is no longer a `TrueType` one: ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section
/// 6.2.10.6 bind TrueType fonts alone, and a font written as `Type1` is outside their population
/// (ADR 3089). A font left out here keeps every finding those rows made at it.
pub(super) fn retyped_to_type1(
    document: &Document,
    input: &pdf_archive::Report,
) -> BTreeMap<ObjectId, type1_names::AsType1> {
    let mut out = BTreeMap::new();
    let Ok(named) = programs_named(input) else {
        return out;
    };
    let holders = dictionaries_naming_each_program(document);
    for id in named {
        let Object::Stream(stream) = document.get(id) else {
            continue;
        };
        let Some(program) = document.decoded_stream_data(&stream) else {
            continue;
        };
        let Some(naming) = holders.get(&id) else {
            continue;
        };
        // A collection is filed as the face written out of it, as `refiled` files it.
        let face = if program.starts_with(b"ttcf") {
            let Ok(face) = face_of(naming, &program) else {
                continue;
            };
            Some(face)
        } else {
            None
        };
        let program = face.as_deref().unwrap_or(&program);
        for holder in naming {
            let Some(font) = holder.font else {
                continue;
            };
            if matches!(rows_for(holder, program), Ok((_, Retyping::ToType1)))
                && let Ok(encoding) = type1_names::encoding(document, font, program)
            {
                out.insert(font, type1_names::AsType1::of(encoding));
            }
        }
    }
    out
}

/// Puts beside each encoding of `retyped` a map that answers for every code shown the encoding names,
/// where `maps` holds one for the font that leaves codes out.
///
/// Only a map of part 4 does (ISO 19005-4 section 6.2.10.7 states its mapping as a `should`). The map it
/// takes the place of was written for the font as the source has it, in which nothing named those codes;
/// the names of the program's charset would, and ISO 32000-2 §9.10.2 has them answer where a map does
/// not. `survey` is the document's where one was made; one is made here where it was not.
///
/// # Errors
///
/// A refusal where a font does not load again.
pub(super) fn beside_the_names(
    (document, target, counting): (&Document, Target, Counting),
    retyped: &BTreeMap<ObjectId, type1_names::AsType1>,
    survey: Option<&Survey>,
    (maps, as_read): (&mut DerivedMaps, bool),
) -> Result<(), Because> {
    if target.part() != Part::Four || !retyped.keys().any(|font| maps.at.contains_key(font)) {
        return Ok(());
    }
    let made;
    let survey = if let Some(survey) = survey {
        survey
    } else {
        made = Survey::of(document);
        &made
    };
    let shown = ShownByObject::of(survey);
    for (font, written) in retyped {
        if !maps.at.contains_key(font) {
            continue;
        }
        let (Object::Dictionary(dict), Some(used)) = (document.get(*font), shown.font(*font))
        else {
            continue;
        };
        let otherwise = if maps.the_producers.contains(font) {
            Otherwise::TheProducers { as_read }
        } else {
            Otherwise::WhatWasRead
        };
        let Some(map) = type1_names::characters(
            (document, target, counting),
            &dict,
            written,
            used,
            otherwise,
        )?
        else {
            continue;
        };
        maps.said.push(line_of(document, *font, &dict, &map));
        maps.replaced_by(*font, map.stream, map.lost);
    }
    Ok(())
}

/// The report's line for the map `map`, written beside the encoding of the font `font` as a `Type1` one.
fn line_of(document: &Document, font: ObjectId, dict: &Dictionary, map: &Beside) -> String {
    format!(
        "font object {} {} ({}): a ToUnicode map beside the encoding of the Type1 font written, \
         whose names are the program's and not the file's word for a character; of the {} codes \
         shown, {} read as unknown (U+FFFD){} and the others as they do in the source{}",
        font.number,
        font.generation,
        font_name(document, dict, "no BaseFont"),
        map.shown,
        map.unknown,
        map.counted_on_to(),
        map.unread,
    )
}

/// `input` with every finding ISO 19005's TrueType rows made at a font of `retyped` taken out,
/// and the rows that leaves with none, which the retyping ends.
///
/// The objects a row named are read whole ([`pdf_archive::Named`]), not the prefix of places a
/// report keeps, so a row that failed many times at one retyped font is ended all the same. A row
/// whose named objects or places were cut short keeps its findings whole: what lies past the cut
/// cannot be told apart, and the font it reaches then keeps [`A_TRUETYPE_ROW_TOO`]'s refusal
/// rather than being written twice (ADR 3089).
pub(super) fn without_retyped<'a>(
    input: &'a pdf_archive::Report,
    retyped: &BTreeSet<ObjectId>,
) -> (Cow<'a, pdf_archive::Report>, BTreeSet<&'static str>) {
    let mut ended = BTreeSet::new();
    if retyped.is_empty() {
        return (Cow::Borrowed(input), ended);
    }
    let rows: BTreeSet<&str> = truetype_rows().collect();
    let at_a_retyped_font =
        |object: Option<ObjectId>| object.is_some_and(|id| retyped.contains(&id));
    let mut report = input.clone();
    for judgement in &mut report.judgements {
        let named = &judgement.named;
        if !rows.contains(judgement.id)
            || named.cut_short()
            || named.places_cut_short()
            || named.objects().is_disjoint(retyped)
        {
            continue;
        }
        let Outcome::Failed { places, total } = &judgement.outcome else {
            continue;
        };
        if !named.elsewhere() && named.objects().is_subset(retyped) {
            judgement.outcome = Outcome::Met;
            judgement.named = pdf_archive::Named::default();
            ended.insert(judgement.id);
            continue;
        }
        // Every distinct place outside the retyped fonts, recorded again for the objects and
        // places the preparations read; the kept findings lose the ones at those fonts, and the
        // count loses as many, so a list that was a prefix still reads as one.
        let mut left = pdf_archive::Findings::default();
        for place in named
            .places()
            .iter()
            .filter(|place| !at_a_retyped_font(place.object))
        {
            left.record(place.clone(), String::new());
        }
        let kept: Vec<pdf_archive::Finding> = places
            .iter()
            .filter(|finding| !at_a_retyped_font(finding.place.object))
            .cloned()
            .collect();
        // Every kept finding is one of `places`, and `total` counts each of them.
        let total = total.saturating_sub(places.len().saturating_sub(kept.len()));
        judgement.named = left.named().clone();
        judgement.outcome = Outcome::Failed {
            places: kept,
            total,
        };
    }
    (Cow::Owned(report), ended)
}

/// The rows ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 state of TrueType fonts
/// alone, whose rewrites write a font as a `TrueType` one.
fn truetype_rows() -> impl Iterator<Item = &'static str> {
    super::fonts::TRUETYPE_CMAP_ROWS
        .iter()
        .chain(super::fonts::TRUETYPE_ENCODING_ROWS.iter())
        .copied()
}

/// Whether a requirement ISO 19005 states of TrueType fonts alone failed at `font`, or past the
/// objects its findings could name.
///
/// Those rows' own rewrites write the font's encoding and its program's `cmap` as a `TrueType`
/// font's, which the retyping to `Type1` replaces. `input` is the report [`without_retyped`]
/// leaves, so a finding here is one the retyping could not be shown to end, and a font both
/// would write keeps the refusal (ADRs 3078 and 3089).
fn bound_by_a_truetype_row(input: &pdf_archive::Report, font: ObjectId) -> bool {
    let rows: BTreeSet<&str> = truetype_rows().collect();
    input
        .failures()
        .filter(|judgement| rows.contains(judgement.id))
        .any(|judgement| {
            judgement.named.objects().contains(&font)
                || judgement.named.cut_short()
                || judgement.named.elsewhere()
        })
}

/// Records the dictionary a retyping rewrites, and for a stream map the widths and encodings that
/// re-key its CIDs.
fn retype(
    out: &mut Refiled,
    holder: &Holder,
    retyping: Retyping,
    document: &Document,
    input: &pdf_archive::Report,
    program: &[u8],
    spare: &mut Spare,
) -> Result<(), Because> {
    match retyping {
        Retyping::None => {}
        Retyping::ToType2 => {
            match (holder.font, holder.within) {
                (Some(font), _) => out.to_type2.insert(font),
                (None, Some(type0)) => out.to_type2_within.insert(type0),
                (None, None) => return Err(Because::NotBuiltYet(NO_DICTIONARY)),
            };
        }
        Retyping::ToType1 => {
            let font = holder.font.ok_or(Because::NotBuiltYet(NO_DICTIONARY))?;
            if bound_by_a_truetype_row(input, font) {
                return Err(Because::NotBuiltYet(A_TRUETYPE_ROW_TOO));
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = out.to_type1.entry(font) {
                entry.insert(type1_names::AsType1::of(type1_names::encoding(
                    document, font, program,
                )?));
            }
        }
        Retyping::SameCids | Retyping::GlyphIndices => {
            let font = holder.font.ok_or(Because::NotBuiltYet(NO_DICTIONARY))?;
            out.retyped.insert(font);
            if retyping == Retyping::GlyphIndices && !out.rekeyed.contains_key(&font) {
                let glyphs =
                    pdf_font::embedding::glyph_count(program, pdf_font::substitute::Format::Sfnt)
                        .ok_or(Because::NotBuiltYet(NOT_COUNTED))?;
                let rekeyed =
                    glyph_indices::rekey(document, font, glyphs, spare, &mut out.parents)?;
                out.encodings.extend(rekeyed.encodings.iter());
                out.rekeyed.insert(font, rekeyed);
            }
        }
    }
    Ok(())
}

/// For every program stream the file's font descriptors name, each dictionary naming it — a
/// composite font's descendant rather than the `Type0` dictionary, which §9.7.6.2 gives no
/// descriptor.
fn dictionaries_naming_each_program(document: &Document) -> BTreeMap<ObjectId, Vec<Holder>> {
    let mut out: BTreeMap<ObjectId, Vec<Holder>> = BTreeMap::new();
    let mut note = |font: &Dictionary, at: Option<ObjectId>, within: Option<ObjectId>| {
        let Some(subtype) = name(document, font, "Subtype") else {
            return;
        };
        let map = match document.get_key(font, "CIDToGIDMap") {
            Object::Name(name) if name.as_bytes() == b"Identity" => CidMap::Identity,
            Object::Stream(_) => CidMap::Stream,
            Object::Null => CidMap::Absent,
            _ => CidMap::Other,
        };
        let stated = font.get("FontDescriptor");
        let descriptor_at = stated.and_then(Object::as_reference);
        let descriptor = document.get_key(font, "FontDescriptor");
        let Some(descriptor) = descriptor.as_dict() else {
            return;
        };
        let font_name = name(document, descriptor, "FontName");
        for key in ["FontFile", "FontFile2", "FontFile3"] {
            if let Some(program) = descriptor.get(key).and_then(Object::as_reference) {
                out.entry(program).or_default().push(Holder {
                    subtype: subtype.clone(),
                    font: at,
                    within,
                    map,
                    font_name: font_name.clone(),
                    descriptor: descriptor_at,
                    key,
                });
            }
        }
    };
    for number in document.xref().object_numbers() {
        let id = document.defined_id(number);
        let object = document.get(id);
        let Some(font) = object.as_dict() else {
            continue;
        };
        if name(document, font, "Subtype").as_deref() == Some("Type0") {
            let descendants = document.get_key(font, "DescendantFonts");
            for descendant in descendants.as_array().into_iter().flatten() {
                let at = descendant.as_reference();
                let within = at.is_none().then_some(id);
                let descendant = document.resolve(descendant);
                if let Some(descendant) = descendant.as_dict() {
                    note(descendant, at, within);
                }
            }
        } else if font.get("FontDescriptor").is_some() {
            note(font, Some(id), None);
        }
    }
    out
}

/// A name-valued entry, as text.
fn name(document: &Document, dict: &Dictionary, key: &str) -> Option<String> {
    document
        .get_key(dict, key)
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_archive::{Flavour, Target};
    use pdf_syntax::Document;
    use pdf_syntax::object::Object;

    use std::collections::BTreeSet;

    use pdf_archive::Outcome;
    use pdf_syntax::object::ObjectId as Id;

    use super::{
        A_COLLECTION, Because, NO_MAP_TO_KEEP, NOT_CONVERTED, NOT_THE_SAME_GLYPHS, REQUIREMENT,
        Spare, refiled, without_retyped,
    };

    /// Object numbers past every fixture's own.
    fn spare() -> Spare {
        Spare { next: 100 }
    }

    /// A one-page document showing one font of `dictionary` whose `/FontFile3` states `/Type1C`
    /// over an sfnt naming `glyf` and the five tables Table 124's `OpenType` row asks beside it.
    fn a_misnamed_glyf_program_under(dictionary: &str) -> Document {
        let tags: [&[u8; 4]; 7] = [
            b"cmap", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp",
        ];
        let end = 12_u32 + 16 * 7;
        let mut program = vec![0, 1, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0];
        for tag in tags {
            program.extend_from_slice(tag);
            program.extend_from_slice(&[0; 4]);
            program.extend_from_slice(&end.to_be_bytes());
            program.extend_from_slice(&[0; 4]);
        }
        a_program_under(dictionary, "FontFile3", "/Subtype /Type1C", &program)
    }

    /// An sfnt holding a name-keyed `CFF ` table — the serif face this program ships, a bare CFF
    /// whose Top DICT uses no `CIDFont` operators — an empty `cmap`, and the version 0.5 `maxp`
    /// a CFF-flavoured program states its glyph count in.
    fn a_name_keyed_open_type_program() -> Vec<u8> {
        let (cff, format) = pdf_font::standard::face(pdf_font::substitute::Request {
            family: pdf_font::substitute::Family::Serif,
            bold: false,
            italic: false,
            standard: true,
        });
        let glyphs = pdf_font::embedding::glyph_count(cff, format).expect("the face counts");
        let mut maxp = vec![0, 0, 0x50, 0];
        maxp.extend_from_slice(&glyphs.to_be_bytes());
        let start = 12_u32 + 16 * 3;
        let length = u32::try_from(cff.len()).expect("the shipped face is under 4 GiB");
        let padded = length.next_multiple_of(4);
        let mut program = b"OTTO".to_vec();
        program.extend_from_slice(&[0, 3, 0, 0, 0, 0, 0, 0]);
        for (tag, at, length) in [
            (b"CFF ", start, length),
            (b"cmap", start.saturating_add(padded), 0),
            (b"maxp", start.saturating_add(padded), 6),
        ] {
            program.extend_from_slice(tag);
            program.extend_from_slice(&[0; 4]);
            program.extend_from_slice(&at.to_be_bytes());
            program.extend_from_slice(&length.to_be_bytes());
        }
        program.extend_from_slice(cff);
        program.resize(program.len().next_multiple_of(4), 0);
        program.extend_from_slice(&maxp);
        program
    }

    /// A one-page document showing one font of `dictionary` whose descriptor files `program` under
    /// `key`, its stream dictionary stating `stated` besides.
    fn a_program_under(dictionary: &str, key: &str, stated: &str, program: &[u8]) -> Document {
        a_program_beside(dictionary, key, stated, program, "/F", None)
    }

    /// The same, with the descriptor's `/FontName` given and, where `extra` is one, an object 9
    /// written beside the rest.
    fn a_program_beside(
        dictionary: &str,
        key: &str,
        stated: &str,
        program: &[u8],
        font_name: &str,
        extra: Option<String>,
    ) -> Document {
        let hex = program.iter().fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02X}");
            hex
        });
        let data = format!("{hex}>");
        // A composite font's descendant is an object of its own, object 8, as a producer writes
        // one; `dictionary` names its subtype and any entries beside it.
        let descendant = dictionary.starts_with("CIDFontType").then(|| {
            format!(
                "<< /Type /Font /Subtype /{dictionary} /BaseFont /F /CIDSystemInfo << /Registry \
                 (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 6 0 R >>"
            )
        });
        let font = if descendant.is_some() {
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H /DescendantFonts \
             [8 0 R] >>"
                .to_owned()
        } else {
            format!(
                "<< /Type /Font /Subtype /{dictionary} /BaseFont /F /FirstChar 104 /LastChar 105 \
                 /Widths [500 500] /FontDescriptor 6 0 R >>"
            )
        };
        let content = "BT /F1 12 Tf (hi) Tj ET";
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 5 \
             0 R >> >> /Contents 4 0 R >>"
                .to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            font,
            "<< /Type /FontDescriptor /FontName {name} /Flags 32 /FontBBox [0 0 1 1] \
             /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /{key} 7 0 R >>"
                .replace("{key}", key)
                .replace("{name}", font_name),
            format!(
                "<< {stated} /Length1 9 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{data}\n\
                 endstream",
                data.len()
            ),
        ];
        objects.extend(descendant);
        objects.extend(extra);
        let size = objects.len().saturating_add(1);
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open(out.into_bytes()).expect("the fixture opens")
    }

    #[test]
    fn a_misnamed_program_is_given_the_name_of_its_format() {
        // Table 124's `OpenType` row admits a `glyf` program under a TrueType dictionary, so the
        // stream's `Type1C` becomes `OpenType` under the key it is already filed by (ADR 2307).
        let document = a_misnamed_glyf_program_under("TrueType");
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled = refiled(&document, &input, &mut spare()).expect("a row admits it");
        assert_eq!(
            refiled
                .at
                .values()
                .map(|row| (row.key, row.subtype))
                .collect::<Vec<_>>(),
            vec![("FontFile3", Some("OpenType"))]
        );
    }

    #[test]
    fn a_compact_program_under_the_type_1_key_moves_to_font_file3() {
        // A bare CFF's header under a `CIDFontType0` dictionary is Table 124's `CIDFontType0C` row,
        // which only `/FontFile3` carries: the descriptor's key moves, and the stream loses the
        // lengths §9.9 says a compact program shall not state.
        let document = a_program_under("CIDFontType0", "FontFile", "", &[1, 0, 4, 1, 0, 0, 0, 0]);
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled = refiled(&document, &input, &mut spare()).expect("a row admits it");
        assert_eq!(
            refiled.moved.values().copied().collect::<Vec<_>>(),
            vec!["FontFile"]
        );
        assert_eq!(refiled.moved_programs.len(), 1);
        assert_eq!(
            refiled
                .at
                .values()
                .map(|row| (row.key, row.subtype))
                .collect::<Vec<_>>(),
            vec![("FontFile3", Some("CIDFontType0C"))]
        );
    }

    #[test]
    fn a_type1_program_under_cid_font_type0_that_does_not_convert_keeps_a_refusal() {
        // No row admits a Type 1 program under a `CIDFontType0` dictionary: Table 124 gives that
        // dictionary a compact or an OpenType program alone. It is written as the CID-keyed CFF
        // drawing the same glyphs (ADR 3173), and a program with no charstrings to write is not.
        let document = a_program_under(
            "CIDFontType0",
            "FontFile",
            "",
            b"%!PS-AdobeFont-1.0: F 001.000\n",
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(
            matches!(refiled(&document, &input, &mut spare()), Err(Because::NotBuiltYet(why)) if why == NOT_CONVERTED)
        );
    }

    #[test]
    fn a_glyf_program_under_cid_font_type0_is_the_cid_font_type2_selecting_the_same_glyphs() {
        // Table 124's `OpenType` row admits a `glyf` program under `CIDFontType2` alone, and this
        // reader selected its glyphs through the `/CIDToGIDMap` route Table 115 gives that subtype,
        // so the descendant is retyped and the program named under the key it is filed by
        // (ADR 2716).
        let document = a_misnamed_glyf_program_under("CIDFontType0");
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled =
            refiled(&document, &input, &mut spare()).expect("CIDFontType2's row admits it");
        assert_eq!(
            refiled
                .to_type2
                .iter()
                .map(|id| id.number)
                .collect::<Vec<_>>(),
            vec![8]
        );
        assert!(refiled.retyped.is_empty() && refiled.moved.is_empty());
        assert_eq!(
            refiled
                .at
                .values()
                .map(|row| (row.key, row.subtype))
                .collect::<Vec<_>>(),
            vec![("FontFile3", Some("OpenType"))]
        );
    }

    #[test]
    fn a_glyf_program_under_cid_font_type0_mapped_by_another_name_keeps_its_refusal() {
        // Table 115 allows `Identity` alone as a name, and this reader draws through no other, so
        // there is no map for the `CIDFontType2` to state.
        let document = a_misnamed_glyf_program_under("CIDFontType0 /CIDToGIDMap /Other");
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(matches!(
            refiled(&document, &input, &mut spare()),
            Err(Because::NotBuiltYet(why)) if why == NO_MAP_TO_KEEP
        ));
    }

    #[test]
    fn an_identity_mapped_cid_font_type2_over_a_name_keyed_cff_becomes_cid_font_type0() {
        // Table 115's Identity map gives each CID its own number as the glyph index, and §9.7.4.2
        // uses a CID "directly" as the glyph index of a name-keyed CFF under CIDFontType0, so the
        // dictionary is retyped, its program moved to Table 124's `OpenType` row (ADR 2326).
        let document = a_program_under(
            "CIDFontType2 /CIDToGIDMap /Identity",
            "FontFile2",
            "",
            &a_name_keyed_open_type_program(),
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled =
            refiled(&document, &input, &mut spare()).expect("the same glyphs under CIDFontType0");
        assert_eq!(
            refiled
                .retyped
                .iter()
                .map(|id| id.number)
                .collect::<Vec<_>>(),
            vec![8]
        );
        assert_eq!(
            refiled.moved.values().copied().collect::<Vec<_>>(),
            vec!["FontFile2"]
        );
        assert_eq!(
            refiled
                .at
                .values()
                .map(|row| (row.key, row.subtype))
                .collect::<Vec<_>>(),
            vec![("FontFile3", Some("OpenType"))]
        );
    }

    #[test]
    fn a_cid_font_type2_whose_cids_are_not_its_glyph_indices_keeps_its_refusal() {
        // No Identity map: under CIDFontType0 each CID would select the glyph of its own number,
        // which nothing says it selected before.
        let document = a_program_under(
            "CIDFontType2",
            "FontFile2",
            "",
            &a_name_keyed_open_type_program(),
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(matches!(
            refiled(&document, &input, &mut spare()),
            Err(Because::NotBuiltYet(why)) if why == NOT_THE_SAME_GLYPHS
        ));
    }

    /// A `/CIDToGIDMap` stream sending CID 0x6869, the fixture's one code `hi` under
    /// `Identity-H`, to glyph 3 and every other CID to glyph 0, written as object 9.
    fn a_map_sending_hi_to_glyph_three() -> String {
        let mut hex = "0000".repeat(0x6869);
        hex.push_str("0003>");
        format!(
            "<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream",
            hex.len()
        )
    }

    #[test]
    fn a_stream_mapped_cid_font_type2_over_a_name_keyed_cff_is_re_keyed_to_its_glyph_indices() {
        // Table 115's stream sends CID 0x6869 to glyph 3, and §9.7.4.2 makes a name-keyed CFF's
        // CID its glyph index under CIDFontType0, so the encoding sends code 0x6869 to CID 3 and
        // `/W` states glyph 3's width where it stated CID 0x6869's (ADR 2342).
        let document = a_program_beside(
            "CIDFontType2 /CIDToGIDMap 9 0 R /W [26729 [321]]",
            "FontFile2",
            "",
            &a_name_keyed_open_type_program(),
            "/F",
            Some(a_map_sending_hi_to_glyph_three()),
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled = refiled(&document, &input, &mut spare()).expect("re-keyed");
        let descendant = pdf_syntax::object::ObjectId::new(8, 0);
        assert!(refiled.retyped.contains(&descendant));
        let rekeyed = refiled
            .rekeyed
            .get(&descendant)
            .expect("its CIDs are re-keyed");
        // Every other code drew glyph 0 at `/DW`'s default of 1000 (Table 115).
        assert_eq!(
            format!("{:?}", rekeyed.widths),
            "[Integer(0), Array([Integer(1000)]), Integer(3), Array([Integer(321)])]"
        );
        let cmap = refiled
            .encodings
            .get(&pdf_syntax::object::ObjectId::new(5, 0))
            .expect("the Type0 font names a CMap");
        let Some(Object::Stream(stream)) = rekeyed.written.get(cmap) else {
            panic!("the CMap is written");
        };
        let program = document.decoded_stream_data(stream).expect("it decodes");
        let program = String::from_utf8_lossy(&program);
        assert!(program.contains("1 begincidrange\n<6869> <6869> 3\nendcidrange"));
        assert!(program.contains("<0000> <FFFF> 0\nendnotdefrange"));
    }

    #[test]
    fn a_re_keyed_font_whose_descriptor_states_cid_set_keeps_its_refusal() {
        // `/CIDSet`'s bits are CIDs, which the re-keying changes, and it is not re-keyed.
        let document = a_program_beside(
            "CIDFontType2 /CIDToGIDMap 9 0 R",
            "FontFile2",
            "",
            &a_name_keyed_open_type_program(),
            // Any stream stands for the set: its presence is what refuses.
            "/F /CIDSet 9 0 R",
            Some(a_map_sending_hi_to_glyph_three()),
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(matches!(
            refiled(&document, &input, &mut spare()),
            Err(Because::NotBuiltYet(why)) if why.contains("CIDSet")
        ));
    }

    /// A `ttcf` collection of the given faces, each with its own copy of its tables.
    fn a_collection_of(faces: &[&[u8]]) -> Vec<u8> {
        let count = u32::try_from(faces.len()).expect("a few faces");
        let mut out = b"ttcf".to_vec();
        out.extend_from_slice(&[0, 1, 0, 0]);
        out.extend_from_slice(&count.to_be_bytes());
        let mut at = faces.len().saturating_mul(4).saturating_add(12);
        for face in faces {
            out.extend_from_slice(&u32::try_from(at).expect("small").to_be_bytes());
            at = at.saturating_add(face.len().next_multiple_of(4));
        }
        for face in faces {
            let shift = u32::try_from(out.len()).expect("small");
            let mut face = face.to_vec();
            let tables = usize::from(u16::from_be_bytes([face[4], face[5]]));
            for index in 0..tables {
                let field = index.saturating_mul(16).saturating_add(20);
                let offset = face
                    .get_mut(field..field.saturating_add(4))
                    .expect("a record");
                let moved = u32::from_be_bytes((&*offset).try_into().expect("four bytes"))
                    .saturating_add(shift);
                offset.copy_from_slice(&moved.to_be_bytes());
            }
            out.extend_from_slice(&face);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        out
    }

    /// Two of the shipped Liberation faces: regular, then bold.
    fn two_sans_faces() -> [&'static [u8]; 2] {
        let face = |bold| {
            pdf_font::standard::face(pdf_font::substitute::Request {
                family: pdf_font::substitute::Family::SansSerif,
                bold,
                italic: false,
                standard: true,
            })
            .0
        };
        [face(false), face(true)]
    }

    #[test]
    fn a_font_collection_is_written_out_as_the_face_its_descriptor_names() {
        // Table 124's `FontFile2` row asks one TrueType font, and the descriptor names the second
        // face of two by its PostScript name behind a subset tag (ADR 0141), so that face is
        // written out, its tables the face's own and no other's (ADR 2343).
        let [regular, bold] = two_sans_faces();
        let document = a_program_beside(
            "TrueType",
            "FontFile2",
            "",
            &a_collection_of(&[regular, bold]),
            "/ABCDEF+LiberationSans-Bold",
            None,
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        let refiled = refiled(&document, &input, &mut spare()).expect("the face is written out");
        let Some(Object::Stream(stream)) = refiled.faces.values().next() else {
            panic!("the program is a face now");
        };
        let face = document.decoded_stream_data(stream).expect("it decodes");
        assert_eq!(
            stream.dict.get("Length1").and_then(Object::as_integer),
            i64::try_from(face.len()).ok()
        );
        assert_eq!(
            pdf_font::embedding::with_tables(&face, &[]),
            pdf_font::embedding::with_tables(bold, &[]),
            "the face is the bold one, table for table"
        );
    }

    #[test]
    fn a_font_collection_none_of_whose_faces_the_descriptor_names_keeps_its_refusal() {
        // Face zero is what this reader draws when no name matches, and it is a choice the
        // document did not make, so it is not written into the archive (ADR 2343).
        let [regular, bold] = two_sans_faces();
        let document = a_program_beside(
            "TrueType",
            "FontFile2",
            "",
            &a_collection_of(&[regular, bold]),
            "/Helvetica",
            None,
        );
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(matches!(
            refiled(&document, &input, &mut spare()),
            Err(Because::NotBuiltYet(why)) if why == A_COLLECTION
        ));
    }

    #[test]
    fn a_font_collection_is_in_no_row_and_is_refused_by_name() {
        // A `ttcf` header opens no font directory the TrueType Reference Manual describes, so the
        // validator files it under no key and the conversion names the collection (ADR 2327).
        let mut program = b"ttcf".to_vec();
        program.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 16]);
        let document = a_program_under("TrueType", "FontFile2", "", &program);
        let input = pdf_archive::check(&document, Target::Four(Flavour::Plain));
        assert!(
            input
                .failures()
                .any(|judgement| judgement.id == "fonts/font-programs-filed-by-their-format")
        );
        assert!(matches!(
            refiled(&document, &input, &mut spare()),
            Err(Because::NotBuiltYet(why)) if why == A_COLLECTION
        ));
    }

    /// A report whose one judgement is `row`, failed at each of `fonts` once.
    fn failed_at(row: &'static str, fonts: &[Id]) -> pdf_archive::Report {
        let mut findings = pdf_archive::Findings::default();
        for font in fonts {
            findings.record(pdf_archive::Where::object(*font), "a finding");
        }
        pdf_archive::Report {
            target: Target::Two(pdf_archive::Level::B),
            judgements: vec![pdf_archive::Judgement {
                id: row,
                citation: String::new(),
                asks: "",
                amended_by: None,
                clarified_by: None,
                outcome: Outcome::Failed {
                    places: findings.kept().to_vec(),
                    total: findings.seen(),
                },
                named: findings.named().clone(),
                withdrawn: 0,
                noted: Vec::new(),
            }],
            cuts: Vec::new(),
        }
    }

    #[test]
    fn a_truetype_row_keeps_only_the_findings_at_fonts_left_truetype() {
        // ISO 19005-2 section 6.2.11.6 binds TrueType fonts alone: a font written as `Type1`
        // leaves the row's population, and every other font it failed at stays (ADR 3089).
        let row = super::super::fonts::TRUETYPE_CMAP_ROWS[0];
        let (retyped, kept) = (Id::new(6, 0), Id::new(9, 0));
        let input = failed_at(row, &[retyped, kept]);
        let (left, ended) = without_retyped(&input, &BTreeSet::from([retyped]));
        assert!(ended.is_empty(), "the row still fails at the other font");
        let judgement = left.failures().next().expect("still failed");
        assert_eq!(
            judgement
                .named
                .objects()
                .iter()
                .copied()
                .collect::<Vec<_>>(),
            vec![kept]
        );
        assert!(matches!(
            judgement.outcome,
            Outcome::Failed { total: 1, .. }
        ));

        // Failed past the places a report keeps, and all of them at the retyped font: the named
        // objects are read whole, so the row is ended all the same.
        let input = failed_at(row, &[retyped; 300]);
        assert!(matches!(
            input.failures().next().map(|judgement| &judgement.outcome),
            Some(Outcome::Failed { places, total: 300 }) if places.len() < 300
        ));
        let (left, ended) = without_retyped(&input, &BTreeSet::from([retyped]));
        assert_eq!(ended, BTreeSet::from([row]), "the retyping ends it");
        assert!(left.failures().next().is_none());
    }

    #[test]
    fn a_row_no_truetype_clause_states_keeps_its_findings_at_a_retyped_font() {
        let font = Id::new(6, 0);
        let input = failed_at(REQUIREMENT, &[font]);
        let (left, ended) = without_retyped(&input, &BTreeSet::from([font]));
        assert!(ended.is_empty());
        assert_eq!(left.as_ref(), &input, "the refiling's own row is untouched");
    }
}
