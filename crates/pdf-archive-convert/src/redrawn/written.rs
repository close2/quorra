//! One font of the source written again from what the window drew of it.
//!
//! **One construction for a simple font and a composite one** (ADR 9902): a `Type0` font over an
//! embedded `CMap` and one `CIDFontType0` descendant whose program is a CID-keyed CFF
//! ([`pdf_font::drawn_program`]). The `CMap` splits every shown string as the source's font does,
//! one byte a code for a simple font, and sends each code to a CID of its own, so one glyph the
//! producer showed at two widths is two glyphs here, each at its own. ISO 32000-2 §9.7.4.2 selects
//! a glyph of such a program by CID with no glyph name in between, which is what lets a code be
//! written that no encoding names.
//!
//! What the file says of each code is kept: its advance in `/W`, its vertical metrics in `/W2`,
//! and its characters in `/ToUnicode`, whichever of §9.10.2's methods the source answered with.
//!
//! **The proof.** [`stands`] reads the font written out of the second file by the window's own
//! loader and holds every string shown to the source's: split into the same codes, each at the
//! same advance and vertical metrics, spaced as a word where it was, drawing the same outline and
//! reading as the same text.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_archive::survey::SelectedFont;
use pdf_font::drawn_program::{DrawnGlyph, cid_keyed_program};
use pdf_font::{Code, LoadedFont};
use pdf_model::appearance::SubsetNames;
use pdf_render::{Path, PathCommand, Point, Transform};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::fonts::embedded_cmap::{RANGES_PER_BLOCK, stream_stating};
use super::super::fonts::{base_font, program_stream};
use super::super::prepare::Spare;
use super::super::shown_fonts::distinct_codes;
use super::super::to_unicode::{BFCHAR_LIMIT, UNUSABLE, stream_object, utf16be};

/// The most codes one font is written for: a CID is a 16-bit number and CID 0 is `.notdef`.
const MOST_CODES: usize = pdf_font::drawn_program::MOST_DRAWN_GLYPHS;

/// How far, in ems, a point or an advance read back may stand from the one drawn: a thousandth of
/// the thousandth of an em §9.2.4 states a width in, far below a pixel at any size drawn.
const WITHIN: f32 = 1e-6;

/// The `Symbolic` and `Nonsymbolic` bits of Table 121.
const SYMBOLIC: i64 = 1 << 2;
/// See [`SYMBOLIC`].
const NONSYMBOLIC: i64 = 1 << 5;

/// The longest font name written, in bytes: Annex C's Table C.1 puts a name at 127, and the
/// `CMap`'s name is appended to this one (Table 119).
const MOST_NAME_BYTES: usize = 96;

/// The entries of a source's descriptor carried as they stand, each a number Table 120 defines of
/// the face rather than of the program.
const CARRIED: [&str; 10] = [
    "Ascent",
    "Descent",
    "Leading",
    "CapHeight",
    "XHeight",
    "StemV",
    "StemH",
    "ItalicAngle",
    "AvgWidth",
    "FontWeight",
];

/// One font as written: the objects of the second file that hold it.
pub(super) struct Written {
    /// The font dictionary and what it names, by object.
    pub(super) objects: BTreeMap<ObjectId, Object>,
    /// The font dictionary's object.
    pub(super) font: ObjectId,
    /// The `/BaseFont` of the `CIDFont` written, which its program states too.
    pub(super) name: String,
    /// How many codes it holds a glyph for.
    pub(super) codes: usize,
    /// How many of them state a character.
    pub(super) characters: usize,
    /// How many of them this viewer could not draw, their descriptions being ones it does not run:
    /// each is empty here, or the source's `.notdef`, as the window showed it.
    pub(super) undrawn: usize,
    /// The size of its program, before compression.
    pub(super) bytes: usize,
}

/// One code shown, as the window drew it.
struct Shown {
    /// The code.
    code: Code,
    /// Its outline and horizontal advance.
    glyph: DrawnGlyph,
    /// Whether that outline is not the glyph the file describes, because this viewer refused it
    /// ([`LoadedFont::outline_refusal`]).
    refused: bool,
    /// Its vertical displacement and position vector, in ems.
    vertical: ([f32; 2], [f32; 2]),
    /// The characters it stands for, where the file or its program says.
    text: Option<String>,
}

/// Why `used` cannot be written from outlines, before anything is built: the shapes ADR 9901 says
/// no outline answers.
pub(super) fn obstacle(
    document: &Document,
    used: &SelectedFont,
    font: &LoadedFont,
) -> Option<&'static str> {
    if document
        .get_key(&used.dict, "Subtype")
        .as_name()
        .is_some_and(|name| name.as_bytes() == b"Type3")
    {
        return Some(TYPE3);
    }
    if font.is_metrics_only() {
        return Some(NOTHING_DRAWN);
    }
    if !used.shown_complete {
        return Some(NOT_ALL_SHOWN);
    }
    // A face the machine lent the window is embedded only where its own licence says it may be;
    // the faces this program ships carry no `OS/2` where they are bare compact fonts, and ship
    // under licences that admit a copy.
    if let Some(program) = font.substitute_program()
        && !is_a_shipped_face(program)
        && !pdf_font::embed::may_be_embedded(program)
    {
        return Some(NOT_EMBEDDABLE);
    }
    None
}

/// Whether `program` is one of the faces compiled into this program.
fn is_a_shipped_face(program: &[u8]) -> bool {
    use pdf_font::substitute::{Family, Request};
    [
        Family::Serif,
        Family::SansSerif,
        Family::Monospace,
        Family::Symbol,
        Family::ZapfDingbats,
    ]
    .into_iter()
    .flat_map(|family| {
        [(false, false), (true, false), (false, true), (true, true)].map(|(bold, italic)| Request {
            family,
            bold,
            italic,
            standard: true,
        })
    })
    .any(|asked| pdf_font::standard::face(asked).0 == program)
}

/// `used` written from the outlines `font` draws, under `id` where the font is an object of its
/// own and under a new one where it is not.
pub(super) fn written(
    document: &Document,
    used: &SelectedFont,
    font: &LoadedFont,
    (spare, names): (&mut Spare, &mut SubsetNames),
) -> Result<Written, &'static str> {
    let shown = every_code(used, font)?;
    let lengths = lengths_by_first_byte(&shown)?;
    let vertical = font.is_vertical();

    let system = (b"Adobe".to_vec(), b"Identity".to_vec(), 0);
    let glyphs: Vec<DrawnGlyph> = shown.iter().map(|shown| shown.glyph.clone()).collect();
    let face = if font.is_substituted() {
        // A modified copy of a face whose licence may reserve its name carries this program's
        // (`doc/questions/A550`, ADR 5493).
        OWN_NAME.to_owned()
    } else {
        face_name(&base_font(document, &used.dict))
    };
    let program = |name: &str| {
        cid_keyed_program(
            name.as_bytes(),
            &pdf_font::embed::SystemInfo {
                registry: system.0.clone(),
                ordering: system.1.clone(),
                supplement: system.2,
            },
            &glyphs,
        )
        .map_err(|_| NOT_WRITTEN)
    };
    // §9.9.2's tag, from the program itself, moved on where the file holds another subset under
    // it: the program states the name, so it is written once more under the name it is given.
    let first = program(&face)?;
    let tagged = format!("{}+{face}", tag_of(&first));
    let name = names.name_program(document, &tagged, &first);
    let program = program(&name)?;
    let bytes = program.len();

    let mut take = || spare.take(document).ok_or(NO_NUMBER);
    let id = match used.id {
        Some(id) => id,
        None => take()?,
    };
    let [descendant, descriptor, file, cmap, to_unicode] =
        [take()?, take()?, take()?, take()?, take()?];

    let cmap_name = format!("Quorra-Redrawn-{}", if vertical { "V" } else { "H" });
    let characters = shown.iter().filter(|shown| shown.text.is_some()).count();
    let mut objects = BTreeMap::new();
    let mut stating = Dictionary::new();
    stating.insert(key("Subtype"), name_object("CIDFontType0C"));
    objects.insert(
        file,
        program_stream(Some(&stating), &program, false).ok_or(NOT_WRITTEN)?,
    );
    objects.insert(
        descriptor,
        Object::Dictionary(descriptor_of(document, used, &name, &glyphs, file)),
    );
    objects.insert(
        descendant,
        Object::Dictionary(descendant_of(&name, &shown, vertical, descriptor)),
    );
    objects.insert(
        cmap,
        stream_stating(
            &cmap_name,
            &system,
            i64::from(vertical),
            &cmap_text(&cmap_name, i64::from(vertical), &lengths, &shown),
        )
        .ok_or(NOT_WRITTEN)?,
    );
    let mut dict = Dictionary::new();
    dict.insert(key("Type"), name_object("Font"));
    dict.insert(key("Subtype"), name_object("Type0"));
    dict.insert(key("BaseFont"), name_object(&format!("{name}-{cmap_name}")));
    dict.insert(key("Encoding"), Object::Reference(cmap));
    dict.insert(
        key("DescendantFonts"),
        Object::Array(vec![Object::Reference(descendant)].into()),
    );
    if characters > 0 {
        objects.insert(
            to_unicode,
            stream_object(to_unicode_text(&lengths, &shown).into_bytes()),
        );
        dict.insert(key("ToUnicode"), Object::Reference(to_unicode));
    }
    objects.insert(id, Object::Dictionary(dict));
    Ok(Written {
        objects,
        font: id,
        name,
        codes: shown.len(),
        characters,
        undrawn: shown.iter().filter(|shown| shown.refused).count(),
        bytes,
    })
}

/// Every code `used` shows, in the order of its length and value, as `font` drew it.
fn every_code(used: &SelectedFont, font: &LoadedFont) -> Result<Vec<Shown>, &'static str> {
    let codes = distinct_codes(font, used);
    if codes.is_empty() {
        return Err(NOTHING_SHOWN);
    }
    if codes.len() > MOST_CODES {
        return Err(TOO_MANY_CODES);
    }
    let mut met: BTreeMap<(u8, u32), Code> = BTreeMap::new();
    for code in codes {
        // One code read as inside a codespace range here and outside every one there is two
        // things to draw under one spelling, which one `CMap` cannot state.
        if met.insert((code.length(), code.value()), code).is_some() {
            return Err(NOT_ONE_READING);
        }
    }
    met.into_values()
        .map(|code| {
            let vertical = if font.is_vertical() {
                font.vertical_metrics(code)
            } else {
                ([0.0; 2], [0.0; 2])
            };
            // §9.7.4.3's `/W2` states a vertical displacement and no horizontal one.
            if vertical.0.first().is_some_and(|sideways| *sideways != 0.0) {
                return Err(NOT_WRITTEN);
            }
            Ok(Shown {
                code,
                glyph: DrawnGlyph {
                    outline: font.outline(code),
                    width: font.advance(code),
                },
                refused: font.outline_refusal(code).is_some(),
                vertical,
                text: characters_of(font, code),
            })
        })
        .collect()
}

/// The characters the source states `code` stands for, in its dictionary or its program, both of
/// which go with the font unless what they say is written here.
///
/// A character this reader chose where the source states none is nobody's statement and is not
/// written as one ([`LoadedFont::stated_text`], ADR 10001): a reader that wants it can choose it
/// again from the code. Nor is one of the placeholders ISO 19005 refuses as a value, which says that
/// the producer knew no character (ADR 10026).
fn characters_of(font: &LoadedFont, code: Code) -> Option<String> {
    let mut text = String::new();
    (font.stated_text(code, &mut text) && !text.is_empty() && !text.contains(UNUSABLE))
        .then_some(text)
}

/// How many bytes the codes beginning with each byte take: what makes a codespace of ranges that
/// splits every shown string as the source's did.
///
/// §9.7.6.2 matches a string's next bytes against the codespace ranges, first byte first; with one
/// length for each first byte the match is decided by it.
fn lengths_by_first_byte(shown: &[Shown]) -> Result<BTreeMap<u8, u8>, &'static str> {
    let mut lengths = BTreeMap::new();
    for Shown { code, .. } in shown {
        let length = code.length();
        if !(1..=4).contains(&length) {
            return Err(NOT_ONE_READING);
        }
        let first = first_byte(*code);
        if *lengths.entry(first).or_insert(length) != length {
            return Err(NOT_ONE_READING);
        }
    }
    Ok(lengths)
}

/// The first byte of a code's spelling.
fn first_byte(code: Code) -> u8 {
    let [a, b, c, d] = code.value().to_be_bytes();
    match code.length() {
        4 => a,
        3 => b,
        2 => c,
        _ => d,
    }
}

/// A code's spelling in a `CMap` file: its bytes in hexadecimal.
fn spelling(code: Code) -> String {
    let digits = usize::from(code.length()).saturating_mul(2);
    format!("<{:0digits$X}>", code.value())
}

/// The codespace ranges `lengths` asks for, each a run of first bytes whose codes are one length.
fn codespace(lengths: &BTreeMap<u8, u8>) -> Vec<(String, String)> {
    let mut runs: Vec<(u8, u8, u8)> = Vec::new();
    for (&byte, &length) in lengths {
        match runs.last_mut() {
            Some((_, high, of)) if *of == length && high.checked_add(1) == Some(byte) => {
                *high = byte;
            }
            _ => runs.push((byte, byte, length)),
        }
    }
    runs.into_iter()
        .map(|(low, high, length)| {
            let rest = usize::from(length.saturating_sub(1));
            (
                format!("<{low:02X}{}>", "00".repeat(rest)),
                format!("<{high:02X}{}>", "FF".repeat(rest)),
            )
        })
        .collect()
}

/// The `begincodespacerange` blocks both `CMap`s state.
fn codespace_text(out: &mut String, lengths: &BTreeMap<u8, u8>) {
    // Writing into a `String` cannot fail, so each `write!` result here is discarded deliberately.
    for block in codespace(lengths).chunks(RANGES_PER_BLOCK) {
        let _ = writeln!(out, "{} begincodespacerange", block.len());
        for (low, high) in block {
            let _ = writeln!(out, "{low} {high}");
        }
        out.push_str("endcodespacerange\n");
    }
}

/// The `CMap` that sends the *n*th code shown to CID *n* (§9.7.5.3, Adobe Technical Note #5014).
fn cmap_text(name: &str, mode: i64, lengths: &BTreeMap<u8, u8>, shown: &[Shown]) -> String {
    let mut out = format!(
        "%!PS-Adobe-3.0 Resource-CMap\n%%DocumentNeededResources: ProcSet (CIDInit)\n\
         %%IncludeResource: ProcSet (CIDInit)\n%%BeginResource: CMap ({name})\n%%EndComments\n\
         /CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo 3 dict dup begin\n/Registry (Adobe) def\n/Ordering (Identity) def\n\
         /Supplement 0 def\nend def\n/CMapName /{name} def\n/CMapVersion 1.000 def\n\
         /CMapType 1 def\n/WMode {mode} def\n"
    );
    codespace_text(&mut out, lengths);
    let numbered: Vec<(usize, &Shown)> = (1..).zip(shown).collect();
    for block in numbered.chunks(RANGES_PER_BLOCK) {
        let _ = writeln!(out, "{} begincidchar", block.len());
        for (cid, shown) in block {
            let _ = writeln!(out, "{} {cid}", spelling(shown.code));
        }
        out.push_str("endcidchar\n");
    }
    out.push_str(
        "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n%%EndResource\n%%EOF\n",
    );
    out
}

/// The `/ToUnicode` `CMap` stating each code's characters (§9.10.3).
fn to_unicode_text(lengths: &BTreeMap<u8, u8>, shown: &[Shown]) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n",
    );
    codespace_text(&mut out, lengths);
    let named: Vec<(Code, &String)> = shown
        .iter()
        .filter_map(|shown| Some((shown.code, shown.text.as_ref()?)))
        .collect();
    for block in named.chunks(BFCHAR_LIMIT) {
        let _ = writeln!(out, "{} beginbfchar", block.len());
        for (code, text) in block {
            let _ = writeln!(out, "{} <{}>", spelling(*code), utf16be(text));
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

/// The `CIDFont`: Table 115's entries, `/W` stating every CID and `/W2` too in writing mode 1.
fn descendant_of(name: &str, shown: &[Shown], vertical: bool, descriptor: ObjectId) -> Dictionary {
    let mut info = Dictionary::new();
    info.insert(key("Registry"), Object::String(b"Adobe".to_vec().into()));
    info.insert(key("Ordering"), Object::String(b"Identity".to_vec().into()));
    info.insert(key("Supplement"), Object::Integer(0));
    let mut dict = Dictionary::new();
    dict.insert(key("Type"), name_object("Font"));
    dict.insert(key("Subtype"), name_object("CIDFontType0"));
    dict.insert(key("BaseFont"), name_object(name));
    dict.insert(key("CIDSystemInfo"), Object::Dictionary(info));
    dict.insert(key("FontDescriptor"), Object::Reference(descriptor));
    // CID 0 is the empty `.notdef` at no width, as its glyph states.
    dict.insert(key("DW"), Object::Integer(0));
    let from_one = |values: Vec<Object>| {
        Object::Array(vec![Object::Integer(1), Object::Array(values.into())].into())
    };
    dict.insert(
        key("W"),
        from_one(
            shown
                .iter()
                .map(|shown| thousandths(shown.glyph.width))
                .collect(),
        ),
    );
    if vertical {
        dict.insert(
            key("W2"),
            from_one(
                shown
                    .iter()
                    .flat_map(|Shown { vertical, .. }| {
                        let ([_, down], [across, up]) = *vertical;
                        [down, across, up].map(thousandths)
                    })
                    .collect(),
            ),
        );
    }
    dict
}

/// The descriptor: what the source's states of the face, and Table 120's required entries read
/// off the outlines where it states none.
///
/// Except the ascent and the descent, which are the pair this viewer lays a field's value out by
/// where a font states none: the conversion constructs such a value in the font written here, and
/// it stands where the source's font would have put it (ADR 10004).
///
/// A `/StemV` nobody stated is 0, which Table 120 gives as the value for an unknown stem. The font
/// is marked symbolic because its codes are its own and no standard encoding's (Table 121).
fn descriptor_of(
    document: &Document,
    used: &SelectedFont,
    name: &str,
    glyphs: &[DrawnGlyph],
    file: ObjectId,
) -> Dictionary {
    let source = source_descriptor(document, &used.dict);
    let number = |key: &str| {
        source
            .as_ref()
            .map(|source| document.get_key(source, key))
            .filter(|value| value.as_number().is_some())
    };
    let ink = ink_of(glyphs);
    let mut dict = Dictionary::new();
    dict.insert(key("Type"), name_object("FontDescriptor"));
    dict.insert(key("FontName"), name_object(name));
    for entry in CARRIED {
        if let Some(value) = number(entry) {
            dict.insert(key(entry), value);
        }
    }
    let [left, bottom, right, top] = ink;
    for (entry, value) in [
        ("Ascent", thousandths(pdf_model::DEFAULT_ASCENT)),
        ("Descent", thousandths(pdf_model::DEFAULT_DESCENT)),
        ("CapHeight", Object::Integer(top)),
        ("ItalicAngle", Object::Integer(0)),
        ("StemV", Object::Integer(0)),
    ] {
        if dict.get(entry).is_none() {
            dict.insert(key(entry), value);
        }
    }
    let flags = number("Flags")
        .and_then(|flags| flags.as_integral())
        .map_or(SYMBOLIC, |flags| (flags & !NONSYMBOLIC) | SYMBOLIC);
    dict.insert(key("Flags"), Object::Integer(flags));
    dict.insert(
        key("FontBBox"),
        Object::Array(
            [left, bottom, right, top]
                .map(Object::Integer)
                .to_vec()
                .into(),
        ),
    );
    dict.insert(key("FontFile3"), Object::Reference(file));
    dict
}

/// The source's descriptor: a simple font's own, a composite font's descendant's.
fn source_descriptor(document: &Document, font: &Dictionary) -> Option<Dictionary> {
    let stated = |font: &Dictionary| document.get_key(font, "FontDescriptor").as_dict().cloned();
    stated(font).or_else(|| {
        let descendants = document.get_key(font, "DescendantFonts");
        let descendant = document.resolve(descendants.as_array()?.first()?);
        stated(descendant.as_dict()?)
    })
}

/// The box every outline lies in, in whole thousandths of the em, rounded outwards.
fn ink_of(glyphs: &[DrawnGlyph]) -> [i64; 4] {
    let boxes = glyphs
        .iter()
        .filter_map(|glyph| glyph.outline.as_ref()?.bounds(Transform::IDENTITY));
    let ink = boxes.reduce(|a, b| pdf_render::Rect {
        min: Point::new(a.min.x.min(b.min.x), a.min.y.min(b.min.y)),
        max: Point::new(a.max.x.max(b.max.x), a.max.y.max(b.max.y)),
    });
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a point past the 16.16 thousandths a charstring states has refused the program"
    )]
    let whole = |value: f32, outward: fn(f64) -> f64| outward(f64::from(value) * 1000.0) as i64;
    ink.map_or([0; 4], |ink| {
        [
            whole(ink.min.x, f64::floor),
            whole(ink.min.y, f64::floor),
            whole(ink.max.x, f64::ceil),
            whole(ink.max.y, f64::ceil),
        ]
    })
}

/// `ems` as a number of thousandths: the shortest that reads back as the same advance, which for
/// a width the file states in whole units is that whole number.
fn thousandths(ems: f32) -> Object {
    let exact = f64::from(ems) * 1000.0;
    for places in [1.0, 10.0, 100.0, 1000.0, 10_000.0] {
        let rounded = (exact * places).round() / places;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the comparison is of the value a reader holds, which is an f32"
        )]
        let read = (rounded as f32) / 1000.0;
        if read.to_bits() == ems.to_bits() {
            return Object::Real(rounded);
        }
    }
    Object::Real(exact)
}

/// §9.9.2's six letters for `program`: a digest of its bytes, so that the same font converted
/// twice is named alike.
fn tag_of(program: &[u8]) -> String {
    // FNV-1a, which spreads one byte's change over the word and needs no dependency.
    let mut digest = program
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |digest, byte| {
            (digest ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let mut tag = String::new();
    for _ in 0..6 {
        // A remainder of 26 is a letter's place, which a byte holds.
        let letter = u8::try_from(digest % 26).unwrap_or_default();
        tag.push(char::from(b'A'.saturating_add(letter)));
        digest /= 26;
    }
    tag
}

/// The producer's face name with no subset tag, as a CFF Name INDEX states one: printable ASCII
/// with none of PostScript's delimiters (Adobe Technical Note #5176, section 7).
fn face_name(stated: &str) -> String {
    let untagged = match stated.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase()) => rest,
        _ => stated,
    };
    let kept: String = untagged
        .chars()
        .filter(|c| c.is_ascii_graphic() && !"()<>[]{}/%".contains(*c))
        .take(MOST_NAME_BYTES)
        .collect();
    if kept.is_empty() {
        OWN_NAME.to_owned()
    } else {
        kept
    }
}

/// A dictionary key.
fn key(name: &str) -> Name {
    Name::new(name.as_bytes())
}

/// A name object.
fn name_object(name: &str) -> Object {
    Object::Name(key(name))
}

/// Whether the font at `written` in `after` splits, spaces, measures, draws and reads every string
/// `used` shows as `source` does in the file.
pub(super) fn stands(
    source: &LoadedFont,
    used: &SelectedFont,
    after: &Document,
    written: ObjectId,
) -> bool {
    let dict = after.get(written);
    let Some(font) = dict
        .as_dict()
        .and_then(|dict| LoadedFont::load(after, dict, &used.name).ok())
    else {
        return false;
    };
    if font.is_substituted() || font.is_metrics_only() || font.is_vertical() != source.is_vertical()
    {
        return false;
    }
    let mut held: BTreeSet<(u8, u32)> = BTreeSet::new();
    used.shown.keys().all(|text| {
        let (before, now) = (source.decode(text), font.decode(text));
        before.len() == now.len()
            && before.into_iter().zip(now).all(|(was, is)| {
                (was.length(), was.value()) == (is.length(), is.value())
                    && was.takes_word_spacing() == is.takes_word_spacing()
                    && (!held.insert((was.length(), was.value()))
                        || same_code((source, was), (&font, is)))
            })
    })
}

/// Whether one code is measured, drawn and read alike by two fonts.
fn same_code((source, was): (&LoadedFont, Code), (font, is): (&LoadedFont, Code)) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= WITHIN;
    let metrics = near(source.advance(was), font.advance(is))
        && (!source.is_vertical() || {
            let ([wx, wy], [vx, vy]) = source.vertical_metrics(was);
            let ([nx, ny], [ux, uy]) = font.vertical_metrics(is);
            near(wx, nx) && near(wy, ny) && near(vx, ux) && near(vy, uy)
        });
    // Both ways: a character the source does not state is not in the archive either.
    let text = characters_of(source, was) == characters_of(font, is);
    metrics && text && same_outline(source.outline(was).as_ref(), font.outline(is).as_ref())
}

/// Whether two outlines enclose the same subpaths, point for point within [`WITHIN`].
fn same_outline(was: Option<&Arc<Path>>, is: Option<&Arc<Path>>) -> bool {
    let (was, is) = (subpaths(was), subpaths(is));
    let near = |a: Point, b: Point| {
        // A coordinate's own precision grows with it, and a glyph may be many ems wide.
        let room = WITHIN * (1.0 + a.x.abs().max(a.y.abs()));
        (a.x - b.x).abs() <= room && (a.y - b.y).abs() <= room
    };
    was.len() == is.len()
        && was.into_iter().zip(is).all(|pair| match pair {
            (PathCommand::MoveTo(one), PathCommand::MoveTo(other))
            | (PathCommand::LineTo(one), PathCommand::LineTo(other)) => near(one, other),
            (PathCommand::CurveTo(c1, c2, end), PathCommand::CurveTo(d1, d2, stop)) => {
                near(c1, d1) && near(c2, d2) && near(end, stop)
            }
            _ => false,
        })
}

/// An outline's segments with each subpath's start stated and its close left out: a font's
/// subpath is closed whether or not it says so (Adobe Technical Note #5177, section 4.1), and a
/// start nothing follows draws nothing.
fn subpaths(outline: Option<&Arc<Path>>) -> Vec<PathCommand> {
    let mut out: Vec<PathCommand> = Vec::new();
    let mut start = Point::new(0.0, 0.0);
    let mut open = false;
    for command in outline.iter().flat_map(|outline| outline.commands()) {
        match *command {
            PathCommand::MoveTo(to) => {
                start = to;
                open = false;
            }
            PathCommand::Close => open = false,
            segment => {
                if !open {
                    out.push(PathCommand::MoveTo(start));
                    open = true;
                }
                out.push(segment);
            }
        }
    }
    out
}

/// The name a program built from a face that is not the producer's goes under.
const OWN_NAME: &str = "QuorraText";

/// Why a Type 3 font is not redrawn.
const TYPE3: &str = "it is a Type 3 font, whose glyphs are content streams that may paint colour \
     and images, and an outline font states neither";
/// Why a font nothing was drawn from is not redrawn.
pub(super) const NOTHING_DRAWN: &str = "this viewer drew no outline from it: its program could \
     not be read and no other face stood for it";
/// Why a font shown past one of the survey's bounds is not redrawn.
const NOT_ALL_SHOWN: &str = "the document holds more content, or shows more text in it, than this \
     converter reads, so the glyphs it needs are not all known";
/// Why a font no code of which is shown is not redrawn.
const NOTHING_SHOWN: &str = "no page shows a character in it";
/// Why a font past [`MOST_CODES`] is not redrawn.
const TOO_MANY_CODES: &str = "the document shows more characters in it than one font program \
     numbers glyphs for";
/// Why a font whose strings one `CMap` cannot split is not redrawn.
const NOT_ONE_READING: &str = "one byte begins characters of two lengths in the text shown, as it \
     does where a string ends inside a character, and no CMap splits both as this viewer did";
/// Why a font drawn from a face that may not be embedded is not redrawn.
const NOT_EMBEDDABLE: &str = "this viewer drew it from a face of this machine whose licence does \
     not permit it to be embedded";
/// Why a program could not be written.
const NOT_WRITTEN: &str = "its outlines or its metrics pass what a compact font program states";
/// Why no object numbers were left.
const NO_NUMBER: &str = "the document leaves no object number free for the font written";

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
