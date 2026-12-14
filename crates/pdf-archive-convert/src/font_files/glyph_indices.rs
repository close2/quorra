//! A `CIDFontType2` whose `/CIDToGIDMap` is a stream, over a name-keyed CFF, re-keyed so that its
//! CIDs are the glyph indices they selected (ADR 2342).
//!
//! Table 124 admits a CFF-flavoured OpenType program only under `CIDFontType0`, and there §9.7.4.2
//! uses a CID of a program whose Top DICT has no `CIDFont` operators as the glyph index outright:
//!
//! > The CIDs shall be used directly as GID values, and the glyph procedure shall be retrieved
//! > using the CharStrings INDEX
//!
//! Under the `CIDFontType2` the producer wrote, Table 115's stream map sends CID *c* to the glyph
//! index stored in bytes 2*c* and 2*c* + 1. So refiling the font keeps every glyph only where the
//! CIDs themselves change to the glyph indices, and three statements are keyed by CID: the `Type0`
//! font's encoding, which §9.7.6.2 makes the map from codes to CIDs; the descendant's `/W`, which
//! §9.7.4.3 keys by CID; and `/W2`, keyed the same way. The first two are restated here and the
//! third refuses:
//!
//! - **The encoding.** Each `Type0` font naming the descendant states `Identity-H` or `Identity-V`,
//!   under which code *c* is CID *c* (Table 116); it is given an embedded `CMap` (§9.7.5.3) whose
//!   one codespace is the same two bytes and whose `cidrange` entries send code *c* to the glyph
//!   index this reader drew it with. A code that drew glyph 0 is left to the `notdefrange` that
//!   sends every code to CID 0, since §9.7.6.2 looks a code no character mapping covers up in the
//!   notdef mappings.
//! - **The widths.** `/W` states, for each glyph index a code reaches, the advance this reader
//!   gave that code; two codes reaching one glyph at two advances have no re-keying that keeps
//!   both, and refuse.
//!
//! **The glyphs and advances are this reader's**, read through `pdf_font::LoadedFont` for every
//! code of the two-byte codespace: the re-keyed font is built from what the page was drawn with,
//! not from a second reading of the map and the widths. `pdf-archive-convert`'s tests load the
//! output again and compare the two for every code.
//!
//! What refuses, each by a sentence: an encoding other than the two identities; a `/W2`; a
//! descriptor's `/CIDSet`, whose bits are CIDs; a `Type0` font written inside another object,
//! whose `/Encoding` this rewrite cannot reach; a code reaching no glyph, or a glyph past the
//! program's last; a font this reader substituted or did not load.

use std::collections::BTreeMap;

use pdf_font::LoadedFont;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::super::decision::Because;
use super::super::fonts::embedded_cmap;
use super::super::prepare::Spare;

/// Why an encoding other than the two identity `CMap`s keeps the refusal.
const NOT_AN_IDENTITY: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap \
     is a stream, is the descendant of a Type0 font whose Encoding is not Identity-H or \
     Identity-V; re-keying a CMap that maps codes to other CIDs is not built";

/// Why a `/W2` keeps the refusal.
const VERTICAL_METRICS: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap \
     is a stream, states W2, whose vertical metrics are keyed by CID (section 9.7.4.3); \
     re-keying them to glyph indices is not built";

/// Why a `/CIDSet` keeps the refusal.
const CID_SET: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap is a \
     stream, has a font descriptor stating CIDSet, whose bits are the CIDs that would change; \
     re-keying it to glyph indices is not built";

/// Why a `Type0` font written inside another object keeps the refusal.
const PARENT_NOT_AN_OBJECT: &str = "a CIDFontType2 over a CFF-flavoured program, whose \
     CIDToGIDMap is a stream, is the descendant of a Type0 font written inside another object, \
     whose Encoding this rewrite does not reach, so that font would show other glyphs";

/// Why a font this reader did not load from its own program keeps the refusal.
const NOT_LOADED: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap is a \
     stream, did not load from its own program in this reader, so there are no glyphs it drew \
     to re-key its CIDs to";

/// Why a code reaching no glyph keeps the refusal.
const NO_GLYPH: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap is a \
     stream, has a code that reaches no glyph of the program, or a glyph past its last, and no \
     CID under CIDFontType0 selects that";

/// Why two codes reaching one glyph at two advances keep the refusal.
const TWO_WIDTHS: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap is a \
     stream, gives two codes that reach one glyph two different widths, and under CIDFontType0 \
     one glyph index is one CID with one width (section 9.7.4.3)";

/// Why an advance the widths array cannot state exactly keeps the refusal.
const WIDTH_NOT_WRITTEN: &str = "a CIDFontType2 over a CFF-flavoured program, whose \
     CIDToGIDMap is a stream, has an advance this conversion cannot write as a number that reads \
     back to the same width";

/// Why a descendant whose character collection cannot be restated keeps the refusal.
const NO_SYSTEM_INFO: &str = "a CIDFontType2 over a CFF-flavoured program, whose CIDToGIDMap \
     is a stream, states no CIDSystemInfo whose Registry and Ordering this conversion can write \
     into the CMap that would re-key its encoding, and ISO 19005-2 section 6.2.11.3.1 holds that \
     CMap to the font's collection";

/// Why no object number was free.
const NO_NUMBER: &str = "no object number was free for the CMap a re-keyed composite font's \
     encoding names";

/// Why the `CMap` could not be compressed.
const NOT_ENCODED: &str = "the CMap a re-keyed composite font's encoding names could not be \
     compressed into a stream";

/// How deep the search for a `Type0` font written inside another object looks.
const MAX_DEPTH: usize = 32;

/// What re-keying one descendant writes.
#[derive(Debug, Default)]
pub(crate) struct Rekeyed {
    /// The descendant's `/W`, keyed by glyph index.
    pub(crate) widths: Vec<Object>,
    /// For each `Type0` font naming the descendant, the `CMap` stream its `/Encoding` names now.
    pub(crate) encodings: BTreeMap<ObjectId, ObjectId>,
    /// The `CMap` streams, one per writing mode.
    pub(crate) written: BTreeMap<ObjectId, Object>,
}

/// The re-keying of the `CIDFontType2` `descendant`, whose program holds `glyphs` glyphs, or why
/// there is none.
pub(super) fn rekey(
    document: &Document,
    descendant: ObjectId,
    glyphs: u16,
    spare: &mut Spare,
    parents: &mut Option<Parents>,
) -> Result<Rekeyed, Because> {
    let Object::Dictionary(dict) = document.get(descendant) else {
        return Err(Because::NotBuiltYet(NOT_LOADED));
    };
    if dict.get("W2").is_some() {
        return Err(Because::NotBuiltYet(VERTICAL_METRICS));
    }
    let descriptor = document.get_key(&dict, "FontDescriptor");
    if descriptor
        .as_dict()
        .is_some_and(|descriptor| descriptor.get("CIDSet").is_some())
    {
        return Err(Because::NotBuiltYet(CID_SET));
    }
    let parents = parents
        .get_or_insert_with(|| Parents::of(document))
        .of_descendant(descendant)?;
    let Some((first, _)) = parents.first() else {
        return Err(Because::NotBuiltYet(PARENT_NOT_AN_OBJECT));
    };
    let Object::Dictionary(type0) = document.get(*first) else {
        return Err(Because::NotBuiltYet(PARENT_NOT_AN_OBJECT));
    };
    // Under either identity code *c* is CID *c*, so one parent's glyphs are every parent's.
    let drawn = drawn(document, &type0, glyphs)?;
    let widths = widths(&drawn)?;
    let info =
        embedded_cmap::system_info(document, &dict).ok_or(Because::NotBuiltYet(NO_SYSTEM_INFO))?;
    let mut out = Rekeyed {
        widths,
        ..Rekeyed::default()
    };
    let mut by_mode: BTreeMap<i64, ObjectId> = BTreeMap::new();
    for (parent, mode) in parents {
        let at = if let Some(at) = by_mode.get(&mode) {
            *at
        } else {
            let at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_NUMBER))?;
            let name = format!(
                "GlyphIndices-{}-{}-{}",
                descendant.number,
                descendant.generation,
                if mode == 0 { "H" } else { "V" }
            );
            let stream = embedded_cmap::cid_cmap_stream(&name, &info, mode, &ranges(&drawn), &[])
                .ok_or(Because::NotBuiltYet(NOT_ENCODED))?;
            out.written.insert(at, stream);
            by_mode.insert(mode, at);
            at
        };
        out.encodings.insert(parent, at);
    }
    Ok(out)
}

/// Every `Type0` font of the file, by the descendant it names, with the writing mode its identity
/// encoding states.
///
/// Every object is searched, and a `Type0` font found anywhere but as an object of its own
/// refuses its descendant: leaving one font's encoding as it was would show other glyphs through
/// it. **One search for the whole conversion**, made at the first re-keying: searched once a
/// descendant, a file of `n` objects with `k` re-keyed fonts cost `n × k` (`doc/adr/5647`).
#[derive(Debug, Default)]
pub(crate) struct Parents {
    /// For each descendant a `Type0` font names, its parents in object order, or the first
    /// refusal the search met for it.
    by_descendant: BTreeMap<ObjectId, Result<Vec<(ObjectId, i64)>, Because>>,
}

impl Parents {
    /// Searches every object of `document` once.
    fn of(document: &Document) -> Self {
        let mut found = Self::default();
        for number in document.xref().object_numbers() {
            let id = document.defined_id(number);
            let object = document.get(id);
            let mut nested = Vec::new();
            if let Object::Dictionary(dict) = &object {
                let named = descendants_named(document, dict);
                if !named.is_empty() {
                    let mode = match document.get_key(dict, "Encoding").as_name() {
                        Some(name) if name.as_bytes() == b"Identity-H" => Ok(0),
                        Some(name) if name.as_bytes() == b"Identity-V" => Ok(1),
                        _ => Err(Because::NotBuiltYet(NOT_AN_IDENTITY)),
                    };
                    for descendant in named {
                        found.record(descendant, mode.clone().map(|mode| (id, mode)));
                    }
                }
                for (_, value) in dict.iter() {
                    nested_parents(document, value, 0, &mut nested);
                }
            } else {
                nested_parents(document, &object, 0, &mut nested);
            }
            for descendant in nested {
                found.record(descendant, Err(Because::NotBuiltYet(PARENT_NOT_AN_OBJECT)));
            }
        }
        found
    }

    /// Adds one parent of `descendant`, or the refusal that ends its search; the first refusal
    /// stands, as the search that stopped at it answered.
    fn record(&mut self, descendant: ObjectId, parent: Result<(ObjectId, i64), Because>) {
        let held = self
            .by_descendant
            .entry(descendant)
            .or_insert_with(|| Ok(Vec::new()));
        match (held, parent) {
            (Ok(parents), Ok(parent)) => parents.push(parent),
            (held @ Ok(_), Err(refusal)) => *held = Err(refusal),
            (Err(_), _) => {}
        }
    }

    /// The `Type0` fonts naming `descendant`, each with its writing mode.
    fn of_descendant(&self, descendant: ObjectId) -> Result<Vec<(ObjectId, i64)>, Because> {
        self.by_descendant
            .get(&descendant)
            .cloned()
            .unwrap_or_else(|| Ok(Vec::new()))
    }
}

/// The objects `dict`'s `/DescendantFonts` names.
fn descendants_named(document: &Document, dict: &Dictionary) -> Vec<ObjectId> {
    document
        .get_key(dict, "DescendantFonts")
        .as_array()
        .map_or_else(Vec::new, |fonts| {
            fonts.iter().filter_map(Object::as_reference).collect()
        })
}

/// Every descendant a dictionary written inside `object` names, into `named`.
fn nested_parents(document: &Document, object: &Object, depth: usize, named: &mut Vec<ObjectId>) {
    if depth > MAX_DEPTH {
        return;
    }
    let deeper = depth.saturating_add(1);
    match object {
        Object::Dictionary(dict) => {
            named.extend(descendants_named(document, dict));
            for (_, value) in dict.iter() {
                nested_parents(document, value, deeper, named);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter() {
                nested_parents(document, value, deeper, named);
            }
        }
        Object::Array(items) => {
            for item in items.iter() {
                nested_parents(document, item, deeper, named);
            }
        }
        _ => {}
    }
}

/// For every two-byte code, the glyph index and the advance this reader drew it with.
fn drawn(document: &Document, type0: &Dictionary, glyphs: u16) -> Result<Vec<(u16, f32)>, Because> {
    let font = LoadedFont::load(document, type0, "re-keyed")
        .map_err(|_| Because::NotBuiltYet(NOT_LOADED))?;
    if font.is_substituted() || font.is_metrics_only() {
        return Err(Because::NotBuiltYet(NOT_LOADED));
    }
    let mut out = Vec::with_capacity(0x1_0000);
    for value in 0..=u16::MAX {
        let codes = font.decode(&value.to_be_bytes());
        let [code] = codes.as_slice() else {
            return Err(Because::NotBuiltYet(NO_GLYPH));
        };
        let glyph = font
            .glyph_index(*code)
            .filter(|glyph| *glyph < glyphs)
            .ok_or(Because::NotBuiltYet(NO_GLYPH))?;
        out.push((glyph, font.advance(*code)));
    }
    Ok(out)
}

/// The `/W` array keyed by glyph index: one width per glyph a code reaches, in runs of
/// consecutive glyphs.
fn widths(drawn: &[(u16, f32)]) -> Result<Vec<Object>, Because> {
    let mut by_glyph: BTreeMap<u16, f32> = BTreeMap::new();
    for &(glyph, advance) in drawn {
        match by_glyph.get(&glyph) {
            Some(held) if held.to_bits() != advance.to_bits() => {
                return Err(Because::NotBuiltYet(TWO_WIDTHS));
            }
            Some(_) => {}
            None => {
                by_glyph.insert(glyph, advance);
            }
        }
    }
    let mut out = Vec::new();
    let mut run: Option<(u16, Vec<Object>)> = None;
    let mut previous: Option<u16> = None;
    for (&glyph, &advance) in &by_glyph {
        let width = width(advance).ok_or(Because::NotBuiltYet(WIDTH_NOT_WRITTEN))?;
        let follows = previous.and_then(|previous| previous.checked_add(1)) == Some(glyph);
        match run.as_mut() {
            Some((_, list)) if follows => list.push(width),
            _ => {
                if let Some((first, list)) = run.take() {
                    out.push(Object::Integer(i64::from(first)));
                    out.push(Object::Array(list.into()));
                }
                run = Some((glyph, vec![width]));
            }
        }
        previous = Some(glyph);
    }
    if let Some((first, list)) = run {
        out.push(Object::Integer(i64::from(first)));
        out.push(Object::Array(list.into()));
    }
    Ok(out)
}

/// An advance in text space as the glyph-space number `/W` states, where one reads back to it.
///
/// The reader takes a width as an `f32` and divides it by a thousand (§9.7.4.3's glyph space), so
/// the number written is the one that gives the same `f32` back: an integer where one does, and
/// otherwise the shortest decimal of up to six places that does.
fn width(advance: f32) -> Option<Object> {
    let reads_back = |number: f64| {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the reader narrows a width to f32 the same way, which is what is compared"
        )]
        let narrowed = number as f32;
        (narrowed / 1000.0).to_bits() == advance.to_bits()
    };
    let exact = f64::from(advance) * 1000.0;
    let whole = exact.round();
    if reads_back(whole) {
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole number that reads back as an f32 width is far inside i64"
        )]
        return Some(Object::Integer(whole as i64));
    }
    (1..=6).find_map(|places| {
        let scale = 10_f64.powi(places);
        let number = (exact * scale).round() / scale;
        reads_back(number).then_some(Object::Real(number))
    })
}

/// The codes that drew a glyph other than 0, as `cidrange` entries: runs of consecutive codes
/// drawing consecutive glyphs.
fn ranges(drawn: &[(u16, f32)]) -> Vec<(u16, u16, u16)> {
    let mut out: Vec<(u16, u16, u16)> = Vec::new();
    for (code, &(glyph, _)) in (0..=u16::MAX).zip(drawn) {
        if glyph == 0 {
            continue;
        }
        if let Some((low, high, first)) = out.last_mut()
            && high.checked_add(1) == Some(code)
            && code
                .checked_sub(*low)
                .and_then(|step| first.checked_add(step))
                == Some(glyph)
        {
            *high = code;
            continue;
        }
        out.push((code, code, glyph));
    }
    out
}
