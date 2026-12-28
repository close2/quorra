//! What a font dictionary states, read against the font requirements ISO 19005 and ISO 14289
//! share (ADR 4649).
//!
//! ISO 14289-1 section 7.21 and ISO 14289-2 section 8.4.5 repeat ISO 19005-2 section 6.2.11 and
//! ISO 19005-4 section 6.2.10 almost sentence for sentence: the `CIDSystemInfo` agreement of a
//! composite font, a Type 2 `CIDFont`'s `CIDToGIDMap`, the `CMaps` a file may name without
//! embedding them and what an embedded one may build on, a `TrueType` font's encoding, and when a
//! font owes a `ToUnicode` `CMap` and what that `CMap` may map to. `pdf-archive` judges them for
//! PDF/A and `pdf_model::pdfua` for PDF/UA, and `pdf-model` sits below `pdf-archive`, so the
//! reading both ask lives here, beneath both.
//!
//! **What is shared is the reading, not the verdict.** Each function answers what one font or
//! `CMap` dictionary states — typed, so a caller can tell an absent entry from a wrong one — and
//! leaves to its caller which fonts it is asked of, which clause the answer breaches and how that
//! is reported: the population differs between the parts (PDF/A's rows are bound by a content
//! walk the archive owns), and so do the clause numbers and a few of the rules' edges.
#![expect(
    clippy::doc_markdown,
    reason = "the module quotes ISO 32000-2 and ISO 14289-1 verbatim, and a backtick inside a \
              quotation would make it something other than the standard's words"
)]

use pdf_syntax::{Dictionary, Document, Lexer, Object, ObjectId, Stream, Token};

use crate::cmap::CMap;
use crate::tounicode::{Mapping, SourceCode, ToUnicode};

/// ISO 32000-2 §9.7.5.2's Table 116, the `CMaps` a file may name instead of embedding.
///
/// Held as the standard prints it rather than as the set of `CMap` files Adobe publishes, which
/// is `CLAUDE.md` principle 5 at work: the rule says "except those listed in" the table, so the
/// table is the exemption and anything else is a `CMap` the file has to embed. ISO 19005-2 names
/// ISO 32000-1's Table 118 instead, whose every name is in this list too.
pub static PREDEFINED_CMAPS: &[&str] = &[
    "GB-EUC-H",
    "GB-EUC-V",
    "GBpc-EUC-H",
    "GBpc-EUC-V",
    "GBK-EUC-H",
    "GBK-EUC-V",
    "GBKp-EUC-H",
    "GBKp-EUC-V",
    "GBK2K-H",
    "GBK2K-V",
    "UniGB-UCS2-H",
    "UniGB-UCS2-V",
    "UniGB-UTF16-H",
    "UniGB-UTF16-V",
    "B5pc-H",
    "B5pc-V",
    "HKscs-B5-H",
    "HKscs-B5-V",
    "ETen-B5-H",
    "ETen-B5-V",
    "ETenms-B5-H",
    "ETenms-B5-V",
    "CNS-EUC-H",
    "CNS-EUC-V",
    "UniCNS-UCS2-H",
    "UniCNS-UCS2-V",
    "UniCNS-UTF16-H",
    "UniCNS-UTF16-V",
    "83pv-RKSJ-H",
    "90ms-RKSJ-H",
    "90ms-RKSJ-V",
    "90msp-RKSJ-H",
    "90msp-RKSJ-V",
    "90pv-RKSJ-H",
    "Add-RKSJ-H",
    "Add-RKSJ-V",
    "EUC-H",
    "EUC-V",
    "Ext-RKSJ-H",
    "Ext-RKSJ-V",
    "H",
    "V",
    "UniJIS-UCS2-H",
    "UniJIS-UCS2-V",
    "UniJIS-UCS2-HW-H",
    "UniJIS-UCS2-HW-V",
    "UniJIS-UTF16-H",
    "UniJIS-UTF16-V",
    "KSC-EUC-H",
    "KSC-EUC-V",
    "KSCms-UHC-H",
    "KSCms-UHC-V",
    "KSCms-UHC-HW-H",
    "KSCms-UHC-HW-V",
    "KSCpc-EUC-H",
    "UniKS-UCS2-H",
    "UniKS-UCS2-V",
    "UniKS-UTF16-H",
    "UniKS-UTF16-V",
    "Identity-H",
    "Identity-V",
];

/// Whether a `CMap` name is one of [`PREDEFINED_CMAPS`]: a name a file may use without embedding
/// the `CMap`, and the only names an embedded `CMap` may build on.
#[must_use]
pub fn cmap_is_predefined(name: &str) -> bool {
    PREDEFINED_CMAPS.contains(&name)
}

/// A name object's bytes as text, where `object` is a name.
fn name_text(object: &Object) -> Option<String> {
    object
        .as_name()
        .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// Whether `dict` states `key`: an entry whose value resolves to the null object states nothing
/// (ISO 32000-2 §7.3.9).
fn states(document: &Document, dict: &Dictionary, key: &str) -> bool {
    !matches!(document.get_key(dict, key), Object::Null)
}

/// The font dictionary's `/Subtype` (ISO 32000-2 §9.6.2.1, Table 109).
#[must_use]
pub fn subtype(document: &Document, font: &Dictionary) -> Option<String> {
    name_text(&document.get_key(font, "Subtype"))
}

/// A `Type0` font's descendant `CIDFont` (ISO 32000-2 §9.7.6.1, Table 119's `/DescendantFonts`,
/// a one-element array), with its object where it is indirect.
#[must_use]
pub fn descendant(
    document: &Document,
    font: &Dictionary,
) -> Option<(Option<ObjectId>, Dictionary)> {
    let Object::Array(fonts) = document.get_key(font, "DescendantFonts") else {
        return None;
    };
    let first = fonts.first()?;
    let id = first.as_reference().map(|named| document.place_of(named).0);
    match document.resolve(first) {
        Object::Dictionary(dict) => Some((id, dict)),
        _ => None,
    }
}

/// The font's `/FontDescriptor` (ISO 32000-2 §9.8.1).
#[must_use]
pub fn descriptor(document: &Document, font: &Dictionary) -> Option<Dictionary> {
    match document.get_key(font, "FontDescriptor") {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// Whether a font descriptor carries an embedded program: `/FontFile`, `/FontFile2` or
/// `/FontFile3` (ISO 32000-2 §9.9, Table 124), each of which the table makes a stream. A
/// dictionary or a number under one of those names holds no program, and the reader draws such a
/// font through a substitute (ADR 9590).
#[must_use]
pub fn carries_a_program(document: &Document, descriptor: &Dictionary) -> bool {
    ["FontFile", "FontFile2", "FontFile3"]
        .iter()
        .any(|key| matches!(document.get_key(descriptor, key), Object::Stream(_)))
}

/// Whether the font's descriptor flags it symbolic (ISO 32000-2 §9.8.2, Table 121's bit 3);
/// `None` where it states no descriptor or no integer `/Flags`, which leaves the question open.
#[must_use]
pub fn is_symbolic(document: &Document, font: &Dictionary) -> Option<bool> {
    const SYMBOLIC: u32 = 1 << 2;

    let descriptor = descriptor(document, font)?;
    document.get_key(&descriptor, "Flags").as_integer()?;
    Some(crate::descriptor_flags(document, &descriptor) & SYMBOLIC != 0)
}

/// The predefined encoding a simple font names: `/Encoding` where it is a name, else the
/// `/BaseEncoding` of its encoding dictionary (ISO 32000-2 §9.6.5.1, Table 112).
#[must_use]
pub fn base_encoding_name(document: &Document, font: &Dictionary) -> Option<String> {
    match document.get_key(font, "Encoding") {
        Object::Name(name) => name_text(&Object::Name(name)),
        Object::Dictionary(dict) => name_text(&document.get_key(&dict, "BaseEncoding")),
        _ => None,
    }
}

/// A `CIDSystemInfo`'s `Registry`, `Ordering` and `Supplement`, each where it is stated
/// (ISO 32000-2 §9.7.3, Table 114).
pub type StatedCollection = (Option<Vec<u8>>, Option<Vec<u8>>, Option<i64>);

/// The collection a `CIDSystemInfo` dictionary states.
fn collection_of(document: &Document, info: &Dictionary) -> StatedCollection {
    let text = |key: &str| document.get_key(info, key).as_string().map(<[u8]>::to_vec);
    (
        text("Registry"),
        text("Ordering"),
        document.get_key(info, "Supplement").as_integer(),
    )
}

/// The collection a `Type0` font's `CMap` states: an embedded one's in its stream's
/// `/CIDSystemInfo`, a predefined one's in its own program ([`crate::predefined::collection`]);
/// `None` for an identity `CMap`, which both families' rule exempts, and for a `CMap` stating no
/// `CIDSystemInfo` this can read.
#[must_use]
pub fn cmap_collection(document: &Document, font: &Dictionary) -> Option<StatedCollection> {
    match document.get_key(font, "Encoding") {
        Object::Stream(cmap) => {
            let Object::Dictionary(stated) = document.get_key(&cmap.dict, "CIDSystemInfo") else {
                return None;
            };
            Some(collection_of(document, &stated))
        }
        Object::Name(name) => {
            let name = name.as_str()?;
            if matches!(name, "Identity-H" | "Identity-V") {
                return None;
            }
            let (registry, ordering, supplement) = crate::predefined::collection(name)?;
            Some((Some(registry), Some(ordering), Some(supplement)))
        }
        _ => None,
    }
}

/// The collection a `Type0` font's descendant `CIDFont` states in its `/CIDSystemInfo`.
#[must_use]
pub fn cid_font_collection(document: &Document, font: &Dictionary) -> Option<StatedCollection> {
    let (_, cid_font) = descendant(document, font)?;
    let Object::Dictionary(info) = document.get_key(&cid_font, "CIDSystemInfo") else {
        return None;
    };
    Some(collection_of(document, &info))
}

/// Which of `Registry` and `Ordering` a `Type0` font's `CMap` and `CIDFont` state differently,
/// where both state it: ISO 32000-2 §9.7.3's compatibility condition,
///
/// > In order for a CIDFont and a CMap to be compatible, their Registry and Ordering values
/// > shall be the same.
///
/// which ISO 19005-2 section 6.2.11.3.1 and ISO 14289-1 section 7.21.3.1 make a requirement of
/// every composite font whose `CMap` is not an identity one. The supplements are left to the
/// caller: the direction of their comparison is where the families' texts and errata part.
#[must_use]
pub fn collection_disagreements(document: &Document, font: &Dictionary) -> Vec<&'static str> {
    let (Some(stated), Some(used)) = (
        cmap_collection(document, font),
        cid_font_collection(document, font),
    ) else {
        return Vec::new();
    };
    let mut keys = Vec::new();
    if let (Some(one), Some(other)) = (&stated.0, &used.0)
        && one != other
    {
        keys.push("Registry");
    }
    if let (Some(one), Some(other)) = (&stated.1, &used.1)
        && one != other
    {
        keys.push("Ordering");
    }
    keys
}

/// Which of the two dictionaries a composite font's collections are compared from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionSide {
    /// The embedded `CMap`'s stream dictionary.
    CMap,
    /// The descendant `CIDFont`.
    CidFont,
}

/// What a `Type0` font's `CMap` and `CIDFont` leave unstated of the collections
/// [`collection_disagreements`] compares: `CIDSystemInfo` where a side has no such dictionary, and
/// otherwise each of its three entries it lacks.
///
/// ISO 32000-2 Tables 115 and 118 require the entry of a `CIDFont` and of an embedded `CMap`, and
/// Table 114 requires the three strings and the integer in it, so an absent one is a side that
/// cannot be the same as the other (ADR 9590). Empty for an identity `CMap`, which the clauses
/// exempt, and for a named one no program is held for: [`undefined_cmap`] is that font's fault.
#[must_use]
pub fn collection_omissions(
    document: &Document,
    font: &Dictionary,
) -> Vec<(CollectionSide, &'static str)> {
    let lacking = |stated: Option<StatedCollection>| match stated {
        None => vec!["CIDSystemInfo"],
        Some((registry, ordering, supplement)) => [
            registry.is_none().then_some("Registry"),
            ordering.is_none().then_some("Ordering"),
            supplement.is_none().then_some("Supplement"),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    let stated = cmap_collection(document, font);
    let embedded = matches!(document.get_key(font, "Encoding"), Object::Stream(_));
    if (!embedded && stated.is_none()) || descendant(document, font).is_none() {
        return Vec::new();
    }
    let cmap = lacking(stated)
        .into_iter()
        .map(|key| (CollectionSide::CMap, key));
    let cid_font = lacking(cid_font_collection(document, font))
        .into_iter()
        .map(|key| (CollectionSide::CidFont, key));
    cmap.chain(cid_font).collect()
}

/// Whether a font is one that owes a `/CIDToGIDMap`: a Type 2 `CIDFont` whose descriptor carries
/// a program (ISO 19005-2 section 6.2.11.3.2, ISO 14289-1 section 7.21.3.2).
#[must_use]
pub fn owes_a_cid_to_gid_map(document: &Document, font: &Dictionary) -> bool {
    subtype(document, font).as_deref() == Some("CIDFontType2")
        && descriptor(document, font)
            .is_some_and(|descriptor| carries_a_program(document, &descriptor))
}

/// What a `CIDFont` states as its `/CIDToGIDMap` (ISO 32000-2 §9.7.4.2, Table 115).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CidToGidMap {
    /// A stream, or the name `Identity`: what the clauses ask.
    Stated,
    /// No entry.
    Absent,
    /// Something else, named by its type.
    Other(&'static str),
}

/// The `/CIDToGIDMap` a `CIDFont` states.
#[must_use]
pub fn cid_to_gid_map(document: &Document, cid_font: &Dictionary) -> CidToGidMap {
    match document.get_key(cid_font, "CIDToGIDMap") {
        Object::Stream(_) => CidToGidMap::Stated,
        Object::Name(name) if name.as_bytes() == b"Identity" => CidToGidMap::Stated,
        Object::Null => CidToGidMap::Absent,
        other => CidToGidMap::Other(other.type_name()),
    }
}

/// The `CMap` a `Type0` font names by a name that is not in [`PREDEFINED_CMAPS`], which is a
/// `CMap` the file neither embeds nor may name (ISO 19005-2 section 6.2.11.3.3, ISO 14289-1
/// section 7.21.3.3). A stream is an embedded `CMap` and answers `None`.
#[must_use]
pub fn undefined_cmap(document: &Document, font: &Dictionary) -> Option<String> {
    if subtype(document, font).as_deref() != Some("Type0") {
        return None;
    }
    let name = name_text(&document.get_key(font, "Encoding"))?;
    (!cmap_is_predefined(&name)).then_some(name)
}

/// What an embedded `CMap`'s `/UseCMap` builds on (ISO 32000-2 §9.7.5.3, Table 118).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseCMap {
    /// No `/UseCMap`, one naming a predefined `CMap`, or a stream carrying a predefined `CMap`
    /// under its name: what the clauses permit.
    Permitted,
    /// A name outside [`PREDEFINED_CMAPS`].
    Unpredefined(String),
    /// A stream whose `/CMapName` names no predefined `CMap`, which is another embedded `CMap`,
    /// or anything else that is neither a name nor a stream.
    Embedded,
}

/// What the embedded `CMap` whose dictionary is `cmap` builds on, as ISO 19005-2 section 6.2.11.3.3
/// and ISO 14289-1 section 7.21.3.3 read it: "A CMap shall not reference any other CMap except
/// those listed in" the base standard's table of predefined ones.
///
/// **A stream is the `CMap` its name identifies.** Table 118 lets the entry be "a stream containing
/// a CMap", and ISO 32000-2 §9.7.5.4 a) makes the entry identify the `CMap` the program builds on —
///
/// > If the embedded CMap file contains a usecmap reference, the CMap indicated there shall
/// > also be identified by the UseCMap entry in the CMap stream dictionary.
///
/// — while the same table gives a stream's `/CMapName` as "The name of the CMap". A stream whose
/// name is in [`PREDEFINED_CMAPS`] therefore carries that predefined `CMap`, and building on it
/// references only a `CMap` the clauses list; TechNote 0010's resolution of A025 limits the
/// `usecmap` operator to the predefined `CMaps`, which is the same reading. A stream naming any
/// other `CMap`, or none, is an embedded `CMap` built on another.
///
/// **The program's own `usecmap` is read where the dictionary's entry breaks nothing**: the
/// operator is what makes a `CMap` build on another, and a program naming an unlisted one builds
/// on it whether or not the dictionary says so (ADR 9590).
#[must_use]
pub fn use_cmap(document: &Document, cmap: &Stream) -> UseCMap {
    let in_the_program = || {
        document
            .decoded_stream_data(cmap)
            .and_then(|program| unlisted_name_in_program(&program))
            .map_or(UseCMap::Permitted, UseCMap::Unpredefined)
    };
    match document.get_key(&cmap.dict, "UseCMap") {
        Object::Null => in_the_program(),
        Object::Name(name) => match name_text(&Object::Name(name)) {
            Some(name) if !cmap_is_predefined(&name) => UseCMap::Unpredefined(name),
            _ => in_the_program(),
        },
        Object::Stream(stream) => match name_text(&document.get_key(&stream.dict, "CMapName")) {
            Some(name) if cmap_is_predefined(&name) => in_the_program(),
            _ => UseCMap::Embedded,
        },
        _ => UseCMap::Embedded,
    }
}

/// The first name a `CMap` program hands `usecmap` that is not in [`PREDEFINED_CMAPS`].
fn unlisted_name_in_program(program: &[u8]) -> Option<String> {
    let mut lexer = Lexer::new(program);
    let mut before: Option<String> = None;
    while let Some(token) = lexer.next_token() {
        let named = match token {
            Token::Name(name) => Some(String::from_utf8_lossy(&name).into_owned()),
            Token::Keyword(b"usecmap") => {
                if let Some(name) = before.take().filter(|name| !cmap_is_predefined(name)) {
                    return Some(name);
                }
                None
            }
            _ => None,
        };
        before = named;
    }
    None
}

/// The write mode an embedded `CMap`'s dictionary states (`/WMode`, 0 where absent, ISO 32000-2
/// Table 118) and the one its program states, where the stream decodes; ISO 19005-2 section
/// 6.2.11.3.3 and ISO 14289-1 section 7.21.3.3 ask the two to be identical.
#[must_use]
pub fn write_modes(document: &Document, cmap: &Stream) -> Option<(i64, i64)> {
    let bytes = document.decoded_stream_data(cmap)?;
    // not a repair: ISO 32000-2 Table 118 gives an absent `/WMode` the default 0.
    let stated = document
        .get_key(&cmap.dict, "WMode")
        .as_integer()
        .unwrap_or(0);
    Some((stated, i64::from(CMap::parse(&bytes, None).wmode())))
}

/// What a non-symbolic `TrueType` font states as its encoding, against ISO 19005-2 section
/// 6.2.11.6's and ISO 14289-1 section 7.21.6's "either MacRomanEncoding or WinAnsiEncoding".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrueTypeEncoding {
    /// `MacRomanEncoding` or `WinAnsiEncoding`, as `/Encoding` or as its `/BaseEncoding`.
    Standard,
    /// Another predefined name.
    Other(String),
    /// Neither `/Encoding` nor `/BaseEncoding` names one.
    Unstated,
}

/// The encoding of `font` where it is a non-symbolic `TrueType` font, and `None` where it is not
/// one — another subtype, a symbolic one, or one whose descriptor never says which.
#[must_use]
pub fn non_symbolic_truetype_encoding(
    document: &Document,
    font: &Dictionary,
) -> Option<TrueTypeEncoding> {
    if subtype(document, font).as_deref() != Some("TrueType")
        || is_symbolic(document, font) != Some(false)
    {
        return None;
    }
    Some(match base_encoding_name(document, font) {
        Some(name) if matches!(name.as_str(), "MacRomanEncoding" | "WinAnsiEncoding") => {
            TrueTypeEncoding::Standard
        }
        Some(other) => TrueTypeEncoding::Other(other),
        None => TrueTypeEncoding::Unstated,
    })
}

/// Whether `font` is a symbolic `TrueType` font that states an `/Encoding`, which ISO 19005-2
/// section 6.2.11.6 and ISO 14289-1 section 7.21.6 forbid.
#[must_use]
pub fn symbolic_truetype_states_encoding(document: &Document, font: &Dictionary) -> bool {
    subtype(document, font).as_deref() == Some("TrueType")
        && is_symbolic(document, font) == Some(true)
        && states(document, font, "Encoding")
}

/// The names a non-symbolic `TrueType` font's `/Differences` array states that the Adobe Glyph
/// List does not list ([`crate::encoding::is_listed`], ADR 2540): the first of the two conditions
/// ISO 19005-2 section 6.2.11.6 and ISO 14289-1 section 7.21.6 put on such an array. Empty for any
/// other font.
#[must_use]
pub fn unlisted_differences(document: &Document, font: &Dictionary) -> Vec<String> {
    if non_symbolic_truetype_encoding(document, font).is_none() {
        return Vec::new();
    }
    let encoding = document.get_key(font, "Encoding");
    let Some(encoding) = encoding.as_dict() else {
        return Vec::new();
    };
    let differences = document.get_key(encoding, "Differences");
    let Some(items) = differences.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| name_text(&document.resolve(item)))
        .filter(|name| !crate::encoding::is_listed(name))
        .collect()
}

/// Whether a font owes a `/ToUnicode` `CMap`, as far as its dictionary decides it, under the
/// exemptions ISO 19005-2 section 6.2.11.7.2 and ISO 14289-1 section 7.21.7 share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToUnicodeOwed {
    /// It states one, or its dictionary meets an exemption, or it is no font the rule describes.
    No,
    /// It states none and its dictionary meets no exemption.
    Owed,
    /// A Type 1, multiple-master or Type 3 font stating none: the exemption turns on the names of
    /// the glyphs a content stream references, which a dictionary cannot say.
    ByReferencedGlyphNames,
}

/// Whether `font` uses `MacRomanEncoding`, `MacExpertEncoding` or `WinAnsiEncoding`: the first
/// exemption of ISO 19005-2 section 6.2.11.7.2.
///
/// **An encoding dictionary over one of the three is that encoding only while its `/Differences`
/// names no glyph.** ISO 32000-1 section 9.10.2 states the predefined-encoding route apart from a font
/// "that has an encoding whose Differences array includes only character names taken from the
/// Adobe standard Latin character set and the set of named characters in the Symbol font", which
/// it would not need to if a base encoding carried its differences with it; and a Type 3 font's
/// `/Encoding` is, by Table 112, a dictionary whose `/Differences` "shall specify the complete
/// character encoding for this font". So a `/BaseEncoding` beside differences that name glyphs is
/// not what selects the names, and such a Type 1 or Type 3 font is settled by the names it
/// references, the second exemption (ADR 5885).
fn uses_a_predefined_encoding(document: &Document, font: &Dictionary) -> bool {
    if !matches!(
        base_encoding_name(document, font).as_deref(),
        Some("MacRomanEncoding" | "MacExpertEncoding" | "WinAnsiEncoding")
    ) {
        return false;
    }
    let encoding = document.get_key(font, "Encoding");
    let Some(dictionary) = encoding.as_dict() else {
        return true;
    };
    let differences = document.get_key(dictionary, "Differences");
    differences.as_array().is_none_or(|items| {
        !items
            .iter()
            .any(|item| name_text(&document.resolve(item)).is_some())
    })
}

/// Whether `font` owes a `/ToUnicode` by its dictionary: a predefined `MacRomanEncoding`,
/// `MacExpertEncoding` or `WinAnsiEncoding`, and only while no `/Differences` beside it names a
/// glyph (ADR 5885); a non-symbolic `TrueType` font (and one whose descriptor never says which);
/// a `Type0` font whose `CIDFont`'s ordering is among
/// `exempt_orderings` (each family names its own Adobe collections) or is not legible. The
/// collections are Adobe's by name, so an ordering of theirs under another registry, or under
/// none, exempts nothing.
#[must_use]
pub fn to_unicode_owed(
    document: &Document,
    font: &Dictionary,
    exempt_orderings: &[&str],
) -> ToUnicodeOwed {
    let Some(subtype) = subtype(document, font) else {
        return ToUnicodeOwed::No;
    };
    if states(document, font, "ToUnicode") || uses_a_predefined_encoding(document, font) {
        return ToUnicodeOwed::No;
    }
    match subtype.as_str() {
        "TrueType" if is_symbolic(document, font) == Some(true) => ToUnicodeOwed::Owed,
        "Type0" => {
            let Some((registry, Some(ordering), _)) = cid_font_collection(document, font) else {
                return ToUnicodeOwed::No;
            };
            if registry.as_deref() == Some(b"Adobe")
                && exempt_orderings
                    .iter()
                    .any(|exempt| exempt.as_bytes() == ordering)
            {
                ToUnicodeOwed::No
            } else {
                ToUnicodeOwed::Owed
            }
        }
        "Type1" | "MMType1" | "Type3" => ToUnicodeOwed::ByReferencedGlyphNames,
        _ => ToUnicodeOwed::No,
    }
}

/// The three Unicode values ISO 19005-2 section 6.2.11.7.2 and ISO 14289-1 section 7.21.7 forbid
/// in a `ToUnicode` `CMap`: zero, and the byte-order mark and its byte-swapped twin.
pub static UNUSABLE_VALUES: [char; 3] = ['\u{0}', '\u{FEFF}', '\u{FFFE}'];

/// Each forbidden value a font's `/ToUnicode` `CMap` maps a code to, once per value, with the
/// first code mapped to it; empty where the font states no `CMap` stream this tree can decode.
///
/// Read with the map it is based on ([`crate::to_unicode`]), because ISO 32000-2 §9.10.3 and Table
/// 118 make the two one statement in two files ([`unusable_values`]).
#[must_use]
pub fn unusable_to_unicode_values(document: &Document, font: &Dictionary) -> Vec<(u32, char)> {
    if document.get_key(font, "ToUnicode").as_stream().is_none() {
        return Vec::new();
    }
    unusable_values(&crate::to_unicode(document, font))
}

/// Each of [`UNUSABLE_VALUES`] `map` holds, once per value, with the first code mapped to it.
///
/// The map's own statements all count, since the clause is about the values a `CMap` specifies. One
/// the base makes counts only where the code reads as it: Table 118 has the referencing `CMap`
/// state what differs, so a value it replaces is specified by neither.
///
/// A base that is one of Adobe's published `CMap`s is not asked: the file names it and holds none of
/// its values, and `Adobe-KR-UCS2` states U+0000 for some of its CIDs. What a *shown* code reads as
/// through such a base is [`unusable_value_of`]'s question.
#[must_use]
pub fn unusable_values(map: &ToUnicode) -> Vec<(u32, char)> {
    let mut found: Vec<(u32, char)> = Vec::new();
    let mut part = Some(map);
    while let Some(stating) = part {
        let of_the_base = !std::ptr::eq(stating, map);
        let mut note = |code: u32, length: u8, character: char| {
            let stands = || {
                let mut text = String::new();
                let code = SourceCode {
                    value: code,
                    length: Some(length),
                };
                !of_the_base || (map.append(code, &mut text) && text.contains(character))
            };
            if UNUSABLE_VALUES.contains(&character)
                && !found.iter().any(|(_, seen)| *seen == character)
                && stands()
            {
                found.push((code, character));
            }
        };
        for mapping in stating.own_mappings() {
            match mapping {
                Mapping::Single { code, text, length } => {
                    for character in text.chars() {
                        note(code, length, character);
                    }
                }
                Mapping::Span {
                    low,
                    high,
                    first,
                    length,
                } => {
                    // The span runs `first` upwards, one scalar per code, so a forbidden value is
                    // stated exactly when it lies within that many steps of the first.
                    let last = first.saturating_add(high.saturating_sub(low));
                    for &character in &UNUSABLE_VALUES {
                        let value = u32::from(character);
                        if value >= first && value <= last {
                            let code = low.saturating_add(value.saturating_sub(first));
                            note(code, length, character);
                        }
                    }
                }
            }
        }
        part = stating.base().filter(|base| !base.is_published());
    }
    found
}

/// The one of [`UNUSABLE_VALUES`] that `code` reads as through `map` and every map it is based on, a
/// published one included; `None` where it reads as something usable or as nothing.
///
/// The question ISO 19005-2 section 6.2.11.7.2 asks of a glyph the file references, whichever
/// file holds the answer: a code mapped to a placeholder has no useful value (ADR 10099).
#[must_use]
pub fn unusable_value_of(map: &ToUnicode, code: SourceCode) -> Option<char> {
    let mut text = String::new();
    map.append(code, &mut text);
    text.chars().find(|value| UNUSABLE_VALUES.contains(value))
}

#[cfg(test)]
mod tests;
