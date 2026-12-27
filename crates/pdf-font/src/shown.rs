//! What a font's embedded program makes of the codes a content stream showed with it, for the
//! rules ISO 19005 and ISO 14289 state alike: that a program used for rendering is embedded and
//! defines every glyph shown, that no code shown selects `.notdef`, that the widths the dictionary
//! states agree with the program's, and that a `/CharSet` or a `/CIDSet` lists what the program
//! holds; and, since ADR 4887, what a rendered `TrueType` program's `cmap` inventory admits under
//! each family's two wordings, and whether a Type 1 or Type 3 font references a glyph whose name
//! neither list of the `/ToUnicode` exemption holds.
//!
//! `pdf-archive`'s PDF/A rules and `pdf-model`'s PDF/UA check both read these, each with its own
//! population, clauses and report (ADR 4686, after ADR 4649's [`crate::stated`]): a reading of a
//! program held twice would drift, and a validator that said a font met one standard's width rule
//! and failed the same sentence in the other's would be wrong once.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::lexer::{Lexer, Token};
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Site};

use crate::encoding::{self, BaseEncoding, SymbolicEncoding};
use crate::glyph_names::PERMITTED_ENCODING_NAMES;
use crate::stated::{carries_a_program, descendant, descriptor, subtype};
use crate::{Code, LoadedFont, NOTDEF_GLYPH};

/// The one name ISO 32000-2 §9.8.1's `/CharSet` need not list: `.notdef`, which every program
/// holds and no conforming writer lists.
pub const OMITTED_FROM_CHARSET: &str = ".notdef";

/// What both families of standards mean by consistent widths: a difference of no more than a
/// thousandth of a text-space unit (ISO 19005-2 section 6.2.11.5, ISO 14289-1 section 7.21.5,
/// ISO 14289-2 section 8.4.5.6).
pub const CONSISTENT: f64 = 0.001;

/// Whether two widths, in text-space units, differ by no more than [`CONSISTENT`].
///
/// Both arrive as `f32`, which holds no thousandth exactly: a dictionary's 544 and a program's
/// 543 at the usual `0.001` matrix are stored as 0.544 and 0.543 and subtract to 0.00100005, so a
/// one-unit difference — exactly the thousandth the clauses allow — would be reported. The margin
/// is the operands' own rounding, four `f32` epsilons of each magnitude, about 2.4e-7 of a unit
/// for a width of 0.5: a thousand times below the tolerance it widens.
#[must_use]
pub fn consistent(stated: f32, program: f32) -> bool {
    let margin =
        4.0 * f64::from(f32::EPSILON) * (f64::from(stated.abs()) + f64::from(program.abs()));
    (f64::from(stated) - f64::from(program)).abs() <= CONSISTENT + margin
}

/// Whether a font's program is embedded, read from its dictionaries (ISO 32000-2 §9.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Embedding {
    /// A Type 3 font, whose glyphs are content streams in its own dictionary (§9.6.4).
    Type3,
    /// The font, or a `Type0` font's descendant, has no font descriptor — so no program; the
    /// fourteen standard fonts have no exemption from the rules that read this.
    NoDescriptor,
    /// The descriptor names none of `/FontFile`, `/FontFile2` and `/FontFile3`.
    NoProgram,
    /// A program is named.
    Embedded,
    /// The font states no `/Subtype`, or a `Type0` font names no descendant this reading can
    /// follow; nothing is said of it.
    Unread,
}

/// How a font's program is embedded, as [`Embedding`] says.
#[must_use]
pub fn embedding(document: &Document, font: &Dictionary) -> Embedding {
    let Some(kind) = subtype(document, font) else {
        return Embedding::Unread;
    };
    if kind == "Type3" {
        return Embedding::Type3;
    }
    let holder = if kind == "Type0" {
        match descendant(document, font) {
            Some((_, dict)) => dict,
            None => return Embedding::Unread,
        }
    } else {
        font.clone()
    };
    match descriptor(document, &holder) {
        None => Embedding::NoDescriptor,
        Some(descriptor) if !carries_a_program(document, &descriptor) => Embedding::NoProgram,
        Some(_) => Embedding::Embedded,
    }
}

/// One font loaded from **its own embedded program**, or nothing.
///
/// Each condition keeps a report honest rather than thorough. A font with no embedded program is
/// passed over, because `pdf-font` substitutes a system face for one and the glyphs a substitute
/// happens to have are a fact about this machine; whether it should have been embedded is
/// [`embedding`]'s question. A substituted or refused font is passed over because substitution
/// means the embedded program could not be read — a statement about this reader, not about the
/// file. A Type 3 font is passed over because it has no program for a glyph to be absent from.
#[must_use]
pub fn with_its_own_program(
    document: &Document,
    font: &Dictionary,
    name: &str,
) -> Option<LoadedFont> {
    if embedding(document, font) != Embedding::Embedded {
        return None;
    }
    // not a repair: a font this reader refuses answers None; nothing is put in its place.
    let loaded = LoadedFont::load(document, font, name).ok()?;
    (!loaded.is_substituted()).then_some(loaded)
}

/// The descriptor key and the object of a font descriptor's embedded program.
#[must_use]
pub fn embedded_under(
    document: &Document,
    descriptor: &Dictionary,
) -> Option<(&'static str, ObjectId)> {
    ["FontFile", "FontFile2", "FontFile3"]
        .into_iter()
        .find_map(|key| {
            let named = descriptor.get(key).and_then(Object::as_reference)?;
            let (at, program) = document.place_of(named);
            matches!(program, Object::Stream(_)).then_some((key, at))
        })
}

/// How many glyphs the program a font renders from holds, where its format states the count.
///
/// A glyph index is a position in the program, so one at or past the count names no glyph the
/// program defines: ISO 32000-2 §9.7.4.2 lets a `/CIDToGIDMap` send a CID to any index. The count
/// is the program's own statement — `maxp`'s for an sfnt, the `CharStrings` INDEX's length for a
/// bare CFF ([`crate::embedding::glyph_count`]); a Type 1 program states none.
#[must_use]
pub fn program_glyph_count(document: &Document, font: &Dictionary) -> Option<u32> {
    let holder = if subtype(document, font).as_deref() == Some("Type0") {
        descendant(document, font)?.1
    } else {
        font.clone()
    };
    let descriptor = descriptor(document, &holder)?;
    let (_, at) = embedded_under(document, &descriptor)?;
    let Object::Stream(stream) = document.get(at) else {
        return None;
    };
    let program = document.decoded_stream_data(&stream)?;
    let format = crate::standard::program_format(&program)?;
    crate::embedding::glyph_count(&program, format).map(u32::from)
}

/// How a code shown with a font referenced `.notdef`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotdefReference {
    /// The code selects CID 0, which ISO 32000-2 §9.7.4.2 makes "analogous to the .notdef
    /// character name in simple fonts", whatever glyph a `/CIDToGIDMap` sends it to.
    Cid0,
    /// The code's glyph selection lands on glyph 0.
    Glyph0,
}

/// Whether `code` references `.notdef` in `font`, and how.
///
/// The CID read is [`LoadedFont::drawn_cid`], the one whose glyph is drawn once §9.7.6.3's
/// fallbacks are taken, so a code that ends on CID 0 by a fallback is a reference as surely as
/// one the `CMap` maps there. A code that reaches no glyph at all is not answered: that means this
/// reader's selection ended nowhere, and naming the file for it would report our gap as the
/// producer's fault.
///
/// **A code whose selected name is `.notdef` is answered too**, though the code table holds no
/// glyph for it: a slot a Type 1 program's own `/Encoding` array leaves to the Adobe Type 1 Font
/// Format's `.notdef` fill selects that name ([`LoadedFont::selected_glyph_name`]), and the
/// drawing step draws glyph 0 for it rather than the table (ADR 2956). The name is the question
/// [`unlisted_glyph_name`] asks of the same show, so the two rows read one answer (ADR 6645).
#[must_use]
pub fn notdef_reference(font: &LoadedFont, code: Code) -> Option<NotdefReference> {
    if font.drawn_cid(code) == Some(0) {
        Some(NotdefReference::Cid0)
    } else if font.glyph_index(code) == Some(NOTDEF_GLYPH)
        || (font.glyph_index(code).is_none()
            && !font.is_substituted()
            && font.selected_glyph_name(code) == Some(".notdef"))
    {
        Some(NotdefReference::Glyph0)
    } else {
        None
    }
}

/// Whether `font`'s program defines the glyph `code` selects: a glyph other than `.notdef`, and
/// inside the program's count where `glyphs` states one ([`program_glyph_count`]).
///
/// A code whose CID names an index past the program's last glyph selects none, though §9.7.6.3 has
/// a reader draw CID 0's in its place ([`LoadedFont::names_a_glyph_past_the_program`]).
#[must_use]
pub fn defines(font: &LoadedFont, glyphs: Option<u32>, code: Code) -> bool {
    !font.names_a_glyph_past_the_program(code)
        && font.glyph_index(code).is_some_and(|glyph| {
            glyph != NOTDEF_GLYPH && glyphs.is_none_or(|count| u32::from(glyph) < count)
        })
}

/// A code whose width the dictionary and the embedded program state differently.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidthDisagreement {
    /// The width the dictionary states, in text-space units.
    pub stated: f32,
    /// The width the program states, in text-space units.
    pub program: f32,
    /// Whether the program's width is an OpenType program's CFF table's charstring width rather
    /// than its `hmtx` advance.
    pub charstring: bool,
}

/// Whether the width `font`'s dictionary states for `code` disagrees with its program's, by more
/// than [`consistent`] allows — the program's advance first, then an OpenType program's CFF
/// charstring width.
///
/// None for a code whose CID names no glyph of the program: the width stated is that CID's, and the
/// program states none to compare it with.
#[must_use]
pub fn width_disagreement(font: &LoadedFont, code: Code) -> Option<WidthDisagreement> {
    if font.names_a_glyph_past_the_program(code) {
        return None;
    }
    let program = font.program_advance(code)?;
    let stated = font.advance(code);
    if !consistent(stated, program) {
        return Some(WidthDisagreement {
            stated,
            program,
            charstring: false,
        });
    }
    let charstring = font.program_charstring_advance(code)?;
    (!consistent(stated, charstring)).then_some(WidthDisagreement {
        stated,
        program: charstring,
        charstring: true,
    })
}

/// The names a `/CharSet` string lists, read as the PDF name syntax ISO 32000-2 §9.8.1 requires
/// it to be.
#[must_use]
pub fn charset_names(bytes: &[u8]) -> Option<BTreeSet<String>> {
    let mut lexer = Lexer::new(bytes);
    let mut names = BTreeSet::new();
    while let Some(token) = lexer.next_token() {
        if let Token::Name(name) = token {
            names.insert(String::from_utf8_lossy(&name).into_owned());
        }
    }
    (!names.is_empty()).then_some(names)
}

/// How a Type 1 font's `/CharSet` and the program it describes disagree.
///
/// ISO 32000-1:2008 9.8.1's Table 122 defines the string as "a string listing the character
/// names defined in a font subset", so it can be wrong in two directions, and each is kept apart
/// so that a report can say which (ADR 5949).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CharSetDisagreement {
    /// Glyph names the program holds that the string does not list, `.notdef` aside.
    pub omitted: Vec<String>,
    /// Names the string lists that the program does not define.
    pub undefined: Vec<String>,
}

/// How a Type 1 font's descriptor's `/CharSet` disagrees with the glyph names its program holds;
/// `None` where the font is not Type 1, states no `/CharSet`, or its program cannot be read.
#[must_use]
pub fn charset_disagreement(document: &Document, font: &Dictionary) -> Option<CharSetDisagreement> {
    if !matches!(
        subtype(document, font).as_deref(),
        Some("Type1" | "MMType1")
    ) {
        return None;
    }
    let descriptor = descriptor(document, font)?;
    let stated = document
        .get_key(&descriptor, "CharSet")
        .as_string()
        .and_then(|bytes| {
            if bytes
                .iter()
                .all(|byte| pdf_syntax::lexer::is_whitespace(*byte))
            {
                Some(BTreeSet::new())
            } else {
                charset_names(bytes)
            }
        })?;
    // not a repair: a font this reader refuses answers None; nothing is put in its place.
    let loaded = LoadedFont::load(document, font, "CharSet").ok()?;
    let present: BTreeSet<String> = loaded.program_glyph_names()?.into_iter().collect();
    Some(CharSetDisagreement {
        omitted: present
            .iter()
            .filter(|name| *name != OMITTED_FROM_CHARSET && !stated.contains(*name))
            .cloned()
            .collect(),
        undefined: stated.difference(&present).cloned().collect(),
    })
}

/// How a `/CIDSet` and the program it describes disagree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CidSetDisagreement {
    /// CIDs the program holds that the set leaves unmarked.
    pub unmarked: Vec<u16>,
    /// CIDs the set marks that the program does not hold.
    pub absent: Vec<u16>,
}

/// How a `Type0` font's descendant's `/CIDSet` disagrees with the CIDs its program holds; `None`
/// where the font is not `Type0`, states no `/CIDSet`, or its program or map cannot be read.
#[must_use]
pub fn cidset_disagreement(document: &Document, font: &Dictionary) -> Option<CidSetDisagreement> {
    if subtype(document, font).as_deref() != Some("Type0") {
        return None;
    }
    let (_, cid_font) = descendant(document, font)?;
    let map = match document.get_key(&cid_font, "CIDToGIDMap") {
        Object::Null => None,
        Object::Name(name) if name.as_bytes() == b"Identity" => None,
        Object::Stream(map) if subtype(document, &cid_font).as_deref() == Some("CIDFontType2") => {
            Some(document.decoded_stream_data(&map)?)
        }
        _ => return None,
    };
    let descriptor = descriptor(document, &cid_font)?;
    let Object::Stream(stream) = document.get_key(&descriptor, "CIDSet") else {
        return None;
    };
    let bits = document.decoded_stream_data(&stream)?;
    // not a repair: a font this reader refuses answers None; nothing is put in its place.
    let loaded = LoadedFont::load(document, font, "CIDSet").ok()?;
    let glyphs = loaded.program_character_identifiers()?;
    let present = match map {
        None => glyphs,
        Some(map) => present_under_a_map_stream(&map, &glyphs),
    };
    let marked = |cid: u16| {
        let at = usize::from(cid) / 8;
        let bit = 7u32.saturating_sub(u32::from(cid) % 8);
        bits.get(at).is_some_and(|byte| byte & (1u8 << bit) != 0)
    };
    Some(CidSetDisagreement {
        unmarked: present
            .iter()
            .copied()
            .filter(|cid| !marked(*cid))
            .collect(),
        absent: marked_but_absent(&bits, &present),
    })
}

/// The CIDs a `/CIDSet`'s bits mark that `present` does not hold, in order.
#[must_use]
pub fn marked_but_absent(bits: &[u8], present: &[u16]) -> Vec<u16> {
    bits.iter()
        .enumerate()
        .flat_map(|(at, byte)| {
            (0..8_usize)
                .filter(move |bit| byte & (0x80_u8 >> bit) != 0)
                .map(move |bit| at.saturating_mul(8).saturating_add(bit))
        })
        // not a repair: ISO 32000-2 Annex C limits a CID to 65 535, so a bit past it names no CID
        // and the reading stops there.
        .map_while(|cid| u16::try_from(cid).ok())
        .filter(|cid| present.binary_search(cid).is_err())
        .collect()
}

/// The CIDs a `/CIDToGIDMap` stream sends to a glyph the program holds (ISO 32000-2 §9.7.4.2:
/// two bytes per CID, the glyph index high byte first).
#[must_use]
pub fn present_under_a_map_stream(map: &[u8], glyphs: &[u16]) -> Vec<u16> {
    let (pairs, _) = map.as_chunks::<2>();
    pairs
        .iter()
        .enumerate()
        .filter(|(_, pair)| glyphs.binary_search(&u16::from_be_bytes(**pair)).is_ok())
        // not a repair: ISO 32000-2 Annex C limits a CID to 65 535, so a map entry past it names
        // no CID.
        .filter_map(|(cid, _)| u16::try_from(cid).ok())
        .collect()
}

/// The codes a Type 3 font's encoding sends to `.notdef` (ISO 32000-2 §9.6.4: a Type 3 font has
/// no program and no glyph 0, and is asked by name). Only `/Differences` can name one: a base
/// encoding leaves a code it does not name unencoded ([`BaseEncoding::glyph_name`]).
#[must_use]
pub fn type3_notdef_codes(document: &Document, font: &Dictionary) -> BTreeSet<i64> {
    type3_encoding(document, font)
        .into_iter()
        .filter(|(_, name)| name == ".notdef")
        .map(|(code, _)| code)
        .collect()
}

/// The glyph name each code of a Type 3 font's encoding selects, in code order.
///
/// ISO 32000-2 §9.6.4's step a) is the lookup a processor runs:
///
/// > a) Look up the character code in the font's Encoding entry, as described in 9.6.5,
/// > "Character encoding" to obtain a glyph name.
///
/// §9.6.5.1 lets the entry be a predefined encoding's name or a dictionary, and Table 112 makes a
/// dictionary's `/BaseEncoding` the encoding its `/Differences` amend: the array's codes replace
/// the base's, and the base names every other code. Table 110's sentence that the array "shall
/// specify the complete character encoding for this font" binds the file, not the lookup, and a
/// Type 3 font has no default base to fall back on (§9.6.5.3), so a code neither names selects
/// nothing. `pdf-model`'s `type3.rs` draws a Type 3 glyph by the same lookup, and ADR 6560 is the
/// reading. A base named outside Table 112's three selects nothing, as it draws nothing there.
///
/// **One reading for every crate that asks.** `pdf_archive` judges a Type 3 font's glyph and
/// width rows by these names, `pdf-archive-convert` derives a `/ToUnicode` `CMap` and Type 3
/// widths from them, and [`unlisted_glyph_name`] and [`type3_notdef_codes`] answer ISO 19005-2
/// section 6.2.11.7.2's second exemption and ISO 14289-1's `.notdef` and `/ToUnicode` checks from
/// them; a second reading of the array could exempt a font in one place and derive nothing in
/// another. There is no [`LoadedFont`] to ask instead: §9.6.4 makes a Type 3 glyph a `/CharProcs`
/// content stream rather than a font program, so this crate refuses to load one.
#[must_use]
pub fn type3_encoding(document: &Document, font: &Dictionary) -> Vec<(i64, String)> {
    let mut table = BTreeMap::new();
    let encoding = document.get_key(font, "Encoding");
    let base = match encoding.as_dict() {
        Some(dictionary) => document.get_key(dictionary, "BaseEncoding"),
        None => encoding.clone(),
    };
    if let Some(base) = base
        .as_name()
        .map(Name::as_bytes)
        .filter(|name| PERMITTED_ENCODING_NAMES.contains(name))
        .and_then(BaseEncoding::by_name)
    {
        for code in 0..=u8::MAX {
            let name = base.glyph_name(code);
            if !name.is_empty() {
                table.insert(i64::from(code), name.to_owned());
            }
        }
    }
    let Some(encoding) = encoding.as_dict() else {
        return table.into_iter().collect();
    };
    let differences = document.get_key(encoding, "Differences");
    let Some(items) = differences.as_array() else {
        return table.into_iter().collect();
    };
    // §9.6.5.1: "The first character name after the code becomes the name corresponding to that
    // code." A name before any code therefore corresponds to none.
    let mut code: Option<i64> = None;
    for item in items {
        match document.read_as_integer(document.resolve(item), Site::WholeFile) {
            Object::Integer(next) => code = Some(next),
            Object::Name(name) => {
                if let Some(at) = code {
                    table.insert(at, String::from_utf8_lossy(name.as_bytes()).into_owned());
                    code = Some(at.saturating_add(1));
                }
            }
            _ => {}
        }
    }
    table.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thousandth_of_a_unit_is_consistent_and_two_are_not() {
        assert!(consistent(0.544, 0.543));
        assert!(!consistent(0.545, 0.543));
    }

    #[test]
    fn a_cid_set_is_read_most_significant_bit_first() {
        // CIDs 0 and 9 marked: 0x80 then 0x40.
        assert_eq!(marked_but_absent(&[0x80, 0x40], &[0]), [9]);
        assert_eq!(marked_but_absent(&[0x80, 0x40], &[0, 9]), Vec::<u16>::new());
    }

    #[test]
    fn a_map_stream_keeps_the_cids_whose_glyph_the_program_holds() {
        // CID 0 -> glyph 0, CID 1 -> glyph 5, CID 2 -> glyph 7.
        let map = [0, 0, 0, 5, 0, 7];
        assert_eq!(present_under_a_map_stream(&map, &[0, 7]), [0, 2]);
    }

    /// ISO 32000-2 §9.6.5.1: "The first character name after the code becomes the name
    /// corresponding to that code." The first name here follows no code, and is given to none.
    #[test]
    fn a_name_before_the_first_code_of_a_differences_array_has_no_code() {
        let (document, font) =
            crate::fixture::font_dictionary("/Encoding << /Differences [/a 65 /b /c] >>");
        assert_eq!(
            type3_encoding(&document, &font),
            [(65, "b".to_owned()), (66, "c".to_owned())]
        );
    }

    #[test]
    fn a_char_set_lists_names_as_name_syntax() {
        let names = charset_names(b"/A/B /space").expect("three names");
        assert_eq!(names.len(), 3);
        assert!(names.contains("space"));
        assert!(charset_names(b"  ").is_none());
    }
}

/// The Microsoft Symbol `cmap` subtable, ISO 32000-2 §9.6.5.4's (3, 0).
pub const MICROSOFT_SYMBOL: (u16, u16) = (3, 0);

/// The Microsoft Unicode `cmap` subtable, §9.6.5.4's (3, 1).
pub const MICROSOFT_UNICODE: (u16, u16) = (3, 1);

/// The Macintosh Roman `cmap` subtable, §9.6.5.4's (1, 0).
pub const MACINTOSH_ROMAN: (u16, u16) = (1, 0);

/// Which of the two wordings of the `TrueType` `cmap` paragraphs a caller judges by.
///
/// The two families print the same two texts in pairs: ISO 19005-2 section 6.2.11.6 and ISO
/// 14289-1 section 7.21.6 word for word, ISO 19005-4 section 6.2.10.6 and ISO 14289-2 section
/// 8.4.5.7 likewise (ADR 4887). Which text binds is the caller's; what each text admits is here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmapWording {
    /// ISO 19005-2 and ISO 14289-1: a non-symbolic font's program carries "one or several
    /// non-symbolic cmap entries", a symbolic one's "exactly one encoding" or at least Microsoft
    /// Symbol.
    NonSymbolicEntries,
    /// ISO 19005-4 and ISO 14289-2: a non-symbolic font's program carries Microsoft Unicode or
    /// Macintosh Roman, a symbolic one's Microsoft Symbol or Macintosh Roman.
    NamedSubtables,
}

/// Whether a rendered `TrueType` program's `cmap` inventory meets the first (non-symbolic) or
/// fourth (symbolic) paragraph of the wording's clause.
///
/// Under [`CmapWording::NonSymbolicEntries`] a non-symbolic entry is any but (3, 0): §9.6.5.4
/// makes Microsoft Symbol the one subtable it reads as symbolic. ISO 14289-2 section 8.4.5.7 names
/// its symbolic alternative "the Mac Roman (1, 0 - Platform ID = 1, Encoding ID = 1)", a pair and a
/// parenthesis that disagree; the pair and the name both say (1, 0), §9.6.5.4's Macintosh Roman,
/// and that is what is read.
#[must_use]
pub fn cmap_admits(subtables: &[(u16, u16)], symbolic: bool, wording: CmapWording) -> bool {
    match (wording, symbolic) {
        (CmapWording::NonSymbolicEntries, false) => {
            subtables.iter().any(|entry| *entry != MICROSOFT_SYMBOL)
        }
        (CmapWording::NonSymbolicEntries, true) => {
            subtables.len() == 1 || subtables.contains(&MICROSOFT_SYMBOL)
        }
        (CmapWording::NamedSubtables, false) => {
            subtables.contains(&MICROSOFT_UNICODE) || subtables.contains(&MACINTOSH_ROMAN)
        }
        (CmapWording::NamedSubtables, true) => {
            subtables.contains(&MICROSOFT_SYMBOL) || subtables.contains(&MACINTOSH_ROMAN)
        }
    }
}

/// Whether a non-symbolic `TrueType` font states a `/Differences` array while its program's
/// `cmap` lacks the Microsoft Unicode subtable: the second condition of the third paragraph both
/// wordings print alike ("the embedded font program contains at least the Microsoft Unicode (3, 1
/// - Platform ID = 3, Encoding ID = 1) encoding").
#[must_use]
pub fn differences_without_unicode_cmap(
    document: &Document,
    font: &Dictionary,
    subtables: &[(u16, u16)],
) -> bool {
    let encoding = document.get_key(font, "Encoding");
    encoding.as_dict().is_some_and(|encoding| {
        document
            .get_key(encoding, "Differences")
            .as_array()
            .is_some()
    }) && !subtables.contains(&MICROSOFT_UNICODE)
}

/// A `cmap` inventory as words: the pairs as §9.6.5.4 writes them, and an empty `cmap` said as
/// such, since "no subtable at all" is then the finding.
#[must_use]
pub fn subtables_as_words(subtables: &[(u16, u16)]) -> String {
    if subtables.is_empty() {
        return "no subtable at all".to_owned();
    }
    let named: Vec<String> = subtables
        .iter()
        .map(|(platform, encoding)| format!("({platform}, {encoding})"))
        .collect();
    named.join(", ")
}

/// Whether a glyph name is in either list the `/ToUnicode` exemption for Type 1 and Type 3 fonts
/// names: the Adobe Glyph List, by [`encoding::is_listed`]'s rows, or the set of named characters
/// in the Symbol font, which ISO 32000-2 Annex D prints (ISO 19005-2 section 6.2.11.7.2, ISO
/// 14289-1 section 7.21.7, ISO 14289-2 section 8.4.5.8).
#[must_use]
pub fn name_in_either_list(name: &str) -> bool {
    encoding::is_listed(name) || SymbolicEncoding::Symbol.character_for(name).is_some()
}

/// The first glyph name a Type 1, multiple-master or Type 3 font references from `shown` that
/// neither list of [`name_in_either_list`] holds, which rules out ISO 19005-2 section 6.2.11.7.2's
/// second exemption: a Type 1 or Type 3 font is excused its `ToUnicode` map only where the name
/// of every glyph it references is in the Adobe Glyph List or among the Symbol font's named
/// characters. `None` where the exemption stands or cannot be settled.
///
/// A Type 3 font's names are the ones its encoding selects, `/Differences` over the base
/// ([`type3_encoding`], by ISO 32000-2 §9.6.4's first step); a Type 1 font's are the program's
/// selected glyph names ([`LoadedFont::selected_glyph_name`]). The name is asked for rather than
/// what §9.10.2 made of the code: that clause ends by permitting a processor to choose a character
/// where its methods fail, and this crate takes the permission, so a code named `integraldisplay`
/// reads as a character while its name is in neither list — and the exemption is about the name.
///
/// **`.notdef` is one of the names asked, in every font type** (ADR 6621). ISO 19005-2 section
/// 6.2.11.8 calls a text-showing operator's use of it a reference to the `.notdef` glyph, which
/// is the word the exemption asks about, and the name is in neither list, so a font that
/// references it is not exempt; section 6.2.11.8's own rule reports the same code, each section
/// for its own requirement. A Type 3 font leaves no other reading open (§9.6.5.3):
///
/// > A Type 3 font's mapping from character codes to glyph names shall be entirely defined by its
/// > Encoding entry, which is required for Type 3 fonts.
///
/// and the clause's note denies Type 3 fonts a default glyph name, so a `/CharProcs` glyph named
/// `.notdef` is one the producer drew under that name rather than a stand-in for a glyph the font
/// lacks. A font this tree substitutes answers for the substitute's names, so it settles nothing.
#[must_use]
pub fn unlisted_glyph_name<'a>(
    document: &Document,
    font: &Dictionary,
    name: &str,
    shown: impl IntoIterator<Item = &'a [u8]>,
) -> Option<String> {
    if subtype(document, font).as_deref() == Some("Type3") {
        let names: BTreeMap<i64, String> = type3_encoding(document, font).into_iter().collect();
        return shown.into_iter().flatten().find_map(|byte| {
            names
                .get(&i64::from(*byte))
                .filter(|name| !name_in_either_list(name))
                .cloned()
        });
    }
    // not a repair: a font this reader refuses answers None here; nothing is put in its place.
    let loaded = LoadedFont::load(document, font, name).ok()?;
    if loaded.is_substituted() {
        return None;
    }
    shown.into_iter().find_map(|text| {
        loaded.decode(text).into_iter().find_map(|code| {
            loaded
                .selected_glyph_name(code)
                .filter(|glyph| !name_in_either_list(glyph))
                .map(str::to_owned)
        })
    })
}

#[cfg(test)]
mod cmap_tests {
    use super::{CmapWording, MACINTOSH_ROMAN, MICROSOFT_SYMBOL, MICROSOFT_UNICODE, cmap_admits};

    /// ADR 4887: each wording's first and fourth paragraphs over the inventories that separate
    /// them — ISO 19005-2 section 6.2.11.6 / ISO 14289-1 section 7.21.6, and ISO 19005-4 section
    /// 6.2.10.6 / ISO 14289-2 section 8.4.5.7.
    #[test]
    fn each_wording_admits_its_own_inventories() {
        use CmapWording::{NamedSubtables as Named, NonSymbolicEntries as Entries};
        const WINDOWS_UNICODE_BMP: (u16, u16) = (0, 3);
        type Case = (&'static [(u16, u16)], bool, CmapWording, bool);
        let cases: [Case; 10] = [
            (&[MICROSOFT_SYMBOL], false, Entries, false),
            (&[WINDOWS_UNICODE_BMP], false, Entries, true),
            (&[WINDOWS_UNICODE_BMP], false, Named, false),
            (&[MACINTOSH_ROMAN], false, Named, true),
            (&[MICROSOFT_UNICODE], false, Named, true),
            (&[MICROSOFT_UNICODE], true, Entries, true),
            (&[MICROSOFT_UNICODE, MACINTOSH_ROMAN], true, Entries, false),
            (&[MICROSOFT_UNICODE, MICROSOFT_SYMBOL], true, Entries, true),
            (&[MICROSOFT_UNICODE, MACINTOSH_ROMAN], true, Named, true),
            (&[MICROSOFT_UNICODE], true, Named, false),
        ];
        for (subtables, symbolic, wording, admitted) in cases {
            assert_eq!(
                cmap_admits(subtables, symbolic, wording),
                admitted,
                "{subtables:?} symbolic {symbolic} under {wording:?}"
            );
        }
    }
}

#[cfg(test)]
mod type3_tests {
    use std::collections::BTreeMap;

    use pdf_syntax::{Dictionary, Document};

    use super::{
        WidthDisagreement, name_in_either_list, type3_encoding, unlisted_glyph_name,
        width_disagreement,
    };
    use crate::encoding::BaseEncoding;
    use crate::fixture::document_of;
    use crate::glyph_names::PERMITTED_ENCODING_NAMES;
    use crate::type1::tests::{plain_glyph, program};

    /// A Type 3 font whose `/Encoding` is `encoding`.
    fn type3_font(encoding: &str) -> (Document, Dictionary) {
        let font = format!(
            "1 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
             /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << >> /Encoding {encoding} >>\nendobj"
        );
        document_of(&[font.as_bytes()])
    }

    /// An embedded Type 1 font over the fixture program, which holds `.notdef` and `A`, with the
    /// font dictionary `entries` given.
    fn type1_font(entries: &str) -> (Document, Dictionary) {
        type1_font_with_widths("600 500", entries)
    }

    /// [`type1_font`] with the dictionary's `/Widths` for codes 65 and 66 given.
    fn type1_font_with_widths(widths: &str, entries: &str) -> (Document, Dictionary) {
        let data = program(&plain_glyph(500), &plain_glyph(600), &[]);
        let font = format!(
            "1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 65 \
             /LastChar 66 /Widths [{widths}] {entries} /FontDescriptor << /Type /FontDescriptor \
             /FontName /Fixture /Flags 32 /FontFile 2 0 R >> >>\nendobj\n"
        );
        let mut stream = format!("2 0 obj\n<< /Length {} >>\nstream\n", data.len()).into_bytes();
        stream.extend_from_slice(&data);
        stream.extend_from_slice(b"\nendstream\nendobj\n");
        document_of(&[font.as_bytes(), &stream])
    }

    /// ADR 6621: ISO 19005-2 section 6.2.11.8 calls showing a code that selects `.notdef` a
    /// reference to that glyph, and the name is in neither list, so the code rules section
    /// 6.2.11.7.2's second exemption out in a Type 1 font as in a Type 3 one. Codes that select
    /// only listed names leave the exemption standing.
    #[test]
    fn a_shown_code_that_selects_notdef_rules_the_exemption_out() {
        let notdef = Some(".notdef".to_owned());
        let (document, font) = type1_font("/Encoding << /Differences [66 /.notdef] >>");
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"AB".as_slice()]),
            notdef
        );
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"A".as_slice()]),
            None
        );
        let (document, font) = type3_font("<< /Differences [65 /A /.notdef] >>");
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"AB".as_slice()]),
            notdef
        );
        let (document, font) = type3_font("<< /Differences [65 /A /B] >>");
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"AB".as_slice()]),
            None
        );
    }

    /// ADR 6645: a font dictionary with no `/Encoding` leaves every code to the program's own
    /// (ISO 32000-2 §9.6.5.2, Table 112), and the fixture program's array assigns code 65 alone,
    /// over the Adobe Type 1 Font Format's `.notdef` fill. Code 66 therefore selects `.notdef` by
    /// name, which section 6.2.11.8's rule reports as a reference and which rules section
    /// 6.2.11.7.2's second exemption out — one reading for both rows.
    #[test]
    fn a_code_the_program_encoding_leaves_unset_selects_notdef_by_name() {
        let (document, font) = type1_font("");
        let loaded = crate::LoadedFont::load(&document, &font, "F1").expect("the fixture loads");
        let (a, b) = (crate::Code::single_byte(65), crate::Code::single_byte(66));
        assert_eq!(loaded.selected_glyph_name(a), Some("A"));
        assert_eq!(loaded.selected_glyph_name(b), Some(".notdef"));
        assert_eq!(
            super::notdef_reference(&loaded, b),
            Some(super::NotdefReference::Glyph0),
            "section 6.2.11.8's row reads the same show as a reference"
        );
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"AB".as_slice()]),
            Some(".notdef".to_owned())
        );
        assert_eq!(
            unlisted_glyph_name(&document, &font, "F1", [b"A".as_slice()]),
            None
        );
    }

    /// ADR 6678: a code the encoding in force selects `.notdef` for *by name* draws the program's
    /// own `.notdef`, and the program states that glyph's width in its `hsbw`, so ISO 19005-2
    /// section 6.2.11.5's comparison has two statements to hold together. The fixture's `.notdef`
    /// is 500 units wide: code 66 under the program's own fill agrees with a `/Widths` of 500 and
    /// is named against one of 700, and a `/Differences` entry naming `.notdef` outright reads the
    /// same. A name the program lacks, which §9.6.5.2 substitutes `.notdef` for, stays unanswered.
    #[test]
    fn a_code_that_selects_notdef_by_name_is_held_to_its_width() {
        let width = |widths: &str, entries: &str| {
            let (document, font) = type1_font_with_widths(widths, entries);
            let loaded =
                crate::LoadedFont::load(&document, &font, "F1").expect("the fixture loads");
            let code = crate::Code::single_byte(66);
            (
                loaded.program_advance(code),
                width_disagreement(&loaded, code),
            )
        };
        let (program, agreed) = width("600 500", "");
        assert_eq!(program, Some(0.5), "the fill's .notdef states 500 units");
        assert_eq!(agreed, None);
        let (_, disagreed) = width("600 700", "");
        assert_eq!(
            disagreed,
            Some(WidthDisagreement {
                stated: 0.7,
                program: 0.5,
                charstring: false,
            }),
            "the dictionary's 700 against the program's 500"
        );
        let (program, disagreed) = width("600 700", "/Encoding << /Differences [66 /.notdef] >>");
        assert_eq!(
            program,
            Some(0.5),
            "naming .notdef outright reads the same glyph"
        );
        assert!(disagreed.is_some());
        let (program, disagreed) = width(
            "600 700",
            "/Encoding << /Differences [66 /notInTheProgram] >>",
        );
        assert_eq!(
            program, None,
            "a substituted .notdef states nothing about this code"
        );
        assert_eq!(disagreed, None);
    }

    /// The compiled-in serif face, a bare CFF, filed as `/FontFile3 /Subtype /Type1C` under a
    /// `Type1` dictionary whose `/Widths` give code 1 the width `width`, with the further
    /// dictionary entries `entries`; and glyph 0's charstring width in text space.
    fn bare_cff_font(width: &str, entries: &str) -> (crate::LoadedFont, f32) {
        let program = crate::standard::face(crate::substitute::Request {
            family: crate::substitute::Family::Serif,
            bold: false,
            italic: false,
            standard: true,
        })
        .0;
        let font = format!(
            "1 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 1 \
             /LastChar 1 /Widths [{width}] {entries} /FontDescriptor << /Type /FontDescriptor \
             /FontName /Fixture /Flags 32 /FontFile3 2 0 R >> >>\nendobj\n"
        );
        let mut stream = format!(
            "2 0 obj\n<< /Subtype /Type1C /Length {} >>\nstream\n",
            program.len()
        )
        .into_bytes();
        stream.extend_from_slice(program);
        stream.extend_from_slice(b"\nendstream\nendobj\n");
        let (document, dict) = document_of(&[font.as_bytes(), &stream]);
        let loaded = crate::LoadedFont::load(&document, &dict, "F1").expect("the serif face reads");
        let notdef = crate::cff::advances(program, &[0])
            .ok()
            .and_then(|widths| widths.first().copied().flatten())
            .expect("glyph 0's charstring states a width");
        let per_em = crate::cff::units_per_em(program).expect("the face states its matrix");
        (loaded, notdef / per_em)
    }

    /// ADR 7109: a `/Differences` entry naming `.notdef` in a bare CFF selects glyph 0 by name —
    /// ISO 32000-2 §9.6.5.2 maps codes "to the names of glyph descriptions that exist in the font
    /// program", and Technical Note #5176's section 11 makes glyph 0 `.notdef` in every CFF — so
    /// the program's width for code 1 is glyph 0's charstring width, and section 6.2.11.5 of ISO
    /// 19005-2 compares the dictionary's width with it. The control is the same code left to the
    /// program's own encoding, whose `StandardEncoding` assigns code 1 nothing: the note never
    /// encodes glyph 0, so that code names no glyph and states no width (ADR 7038).
    #[test]
    fn a_bare_cffs_differences_notdef_is_held_to_glyph_zeros_width() {
        let code = crate::Code::single_byte(1);
        let named = "/Encoding << /Differences [1 /.notdef] >>";
        let (font, notdef) = bare_cff_font("0", named);
        assert_eq!(font.selected_glyph_name(code), Some(".notdef"));
        assert_eq!(
            font.program_advance(code),
            Some(notdef),
            "glyph 0's own width"
        );
        let stated = |width: f32| bare_cff_font(&format!("{}", width * 1000.0), named).0;
        assert_eq!(width_disagreement(&stated(notdef), code), None);
        assert!(
            width_disagreement(&stated(notdef + 0.2), code).is_some(),
            "a /Widths 200 units off glyph 0's is named"
        );
        let (own, _) = bare_cff_font("0", "");
        assert_eq!(
            own.selected_glyph_name(code),
            Some(".notdef"),
            "Appendix B's spelling of an unassigned code, from the program"
        );
        assert_eq!(
            own.program_advance(code),
            None,
            "the program's own encoding names no glyph"
        );
        assert_eq!(width_disagreement(&own, code), None);
    }

    /// ISO 32000-2 §9.6.4's step a) looks a code up in the font's `/Encoding` as §9.6.5 describes
    /// it, and Table 112 makes `/Differences` amend `/BaseEncoding`: over `WinAnsiEncoding`,
    /// Annex D's table names codes 65 and 68 `A` and `D`, and the array replaces 66 and 67. With
    /// no base, a code the array leaves alone selects nothing (§9.6.5.3).
    #[test]
    fn a_type3_code_its_base_encoding_names_is_read_through_the_base() {
        let (document, font) =
            type3_font("<< /BaseEncoding /WinAnsiEncoding /Differences [66 /beta /gamma] >>");
        let names: BTreeMap<i64, String> = type3_encoding(&document, &font).into_iter().collect();
        assert_eq!(names.get(&65).map(String::as_str), Some("A"));
        assert_eq!(names.get(&66).map(String::as_str), Some("beta"));
        assert_eq!(names.get(&67).map(String::as_str), Some("gamma"));
        assert_eq!(names.get(&68).map(String::as_str), Some("D"));
        let (document, font) = type3_font("<< /Differences [66 /beta] >>");
        assert_eq!(type3_encoding(&document, &font), [(66, "beta".to_owned())]);
    }

    /// Why reading a code through its base moves no verdict of [`super::unlisted_glyph_name`]:
    /// every name the three bases Table 112 permits give a code (Annex D's tables) is a row of
    /// the Adobe Glyph List or a named character of the Symbol font, so only a `/Differences`
    /// name can rule ISO 19005-2 section 6.2.11.7.2's second exemption out. A planted name
    /// outside both lists is named, so the sweep is not clean by construction.
    #[test]
    fn every_name_a_permitted_base_gives_a_code_is_in_either_list() {
        assert!(!name_in_either_list("B.swash"));
        for name in PERMITTED_ENCODING_NAMES {
            let base = BaseEncoding::by_name(name).expect("each permitted name has a table");
            let named: Vec<&str> = (0..=u8::MAX)
                .map(|code| base.glyph_name(code))
                .filter(|glyph| !glyph.is_empty())
                .collect();
            assert!(!named.is_empty(), "{base:?} names no code");
            for glyph in named {
                assert!(name_in_either_list(glyph), "{base:?} names {glyph}");
            }
        }
    }
}
