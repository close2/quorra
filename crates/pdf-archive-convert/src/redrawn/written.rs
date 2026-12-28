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

use pdf_archive::Target;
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
use super::super::to_unicode::by_code::{
    Gathered, codespace_text, gathered, key as code_key, lengths_by_first_byte, spelling,
};
use super::super::to_unicode::chain::Stated;
use super::super::to_unicode::said::{Said, Source};
use super::super::to_unicode::stream_object;
use super::super::to_unicode::unknown::{Counting, UNKNOWN};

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
    /// How many more this viewer counts on to a character for that may be written as its own.
    pub(super) counts: usize,
    /// The codes, by length and value, whose character this viewer counted on to in the source and
    /// cannot in the font written: no map of its codes keeps that count (ADR 10302).
    pub(super) lost: BTreeSet<(u8, u32)>,
    /// The codes whose counted character its map states, because it cannot keep the count (ADR 10626).
    pub(super) counted: BTreeSet<(u8, u32)>,
    /// How many of them this viewer could not draw, their descriptions being ones it does not run:
    /// each is empty here, or the source's `.notdef`, as the window showed it.
    pub(super) undrawn: usize,
    /// How many of them the source's program states no outline for, their descriptions containing
    /// themselves: each is empty here, and no reader could draw it from the source.
    pub(super) unshaped: usize,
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
    /// Whether the program states no outline for it at all
    /// ([`pdf_font::OutlineRefused::states_no_outline`]), so that nothing is lost with the program.
    unshaped: bool,
    /// Its vertical displacement and position vector, in ems.
    vertical: ([f32; 2], [f32; 2]),
    /// What the archive may say it means.
    said: Said,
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
    // under licences that admit a copy. The table its outlines are in is no obstacle: the font is
    // written from the outlines as they were drawn, and not from its program.
    if let Some(program) = font.substitute_program()
        && !is_a_shipped_face(program)
        && !pdf_font::embed::outlines_permitted(program)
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

/// The map of the characters `shown` has: what the file states, and the counts of the `producer`'s map
/// that a reader goes on with, because the program that map stood beside goes (ADR 10278).
fn characters_of(
    producer: Option<&Stated>,
    shown: &[Shown],
    counting: Counting,
) -> Option<Gathered> {
    let said: Vec<(Code, Said)> = shown
        .iter()
        .map(|shown| (shown.code, shown.said.clone()))
        .collect();
    gathered(
        producer.map(Stated::read),
        &said,
        (|_| false, false),
        |_, text| counting.writes(text, true),
    )
}

/// `used` written from the outlines `font` draws, under `id` where the font is an object of its
/// own and under a new one where it is not.
pub(super) fn written(
    (document, target, counting): (&Document, Target, Counting),
    used: &SelectedFont,
    font: &LoadedFont,
    (spare, names): (&mut Spare, &mut SubsetNames),
) -> Result<Written, &'static str> {
    let producer = Stated::of(document, &used.dict);
    let source = Source::of((document, target), &used.dict, font, producer.as_ref());
    let shown = every_code(used, font, &source)?;
    let lengths =
        lengths_by_first_byte(shown.iter().map(|shown| shown.code)).ok_or(NOT_ONE_READING)?;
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
    let Gathered {
        program: map,
        lost,
        counted,
        ..
    } = characters_of(producer.as_ref(), &shown, counting).ok_or(NOT_ONE_READING)?;
    if let Some(map) = map {
        objects.insert(to_unicode, stream_object(map));
        dict.insert(key("ToUnicode"), Object::Reference(to_unicode));
    }
    objects.insert(id, Object::Dictionary(dict));
    let count = |of: &dyn Fn(&Said) -> bool| shown.iter().filter(|shown| of(&shown.said)).count();
    Ok(Written {
        objects,
        font: id,
        name,
        codes: shown.len(),
        characters: count(&|said| said.stated().is_some()),
        counts: count(&|said| matches!(said, Said::Counted(text) if counting.writes(text, true))),
        lost,
        counted,
        undrawn: shown.iter().filter(|shown| shown.refused).count(),
        unshaped: shown.iter().filter(|shown| shown.unshaped).count(),
        bytes,
    })
}

/// Every code `used` shows, in the order of its length and value, as `font` drew it.
fn every_code(
    used: &SelectedFont,
    font: &LoadedFont,
    source: &Source<'_>,
) -> Result<Vec<Shown>, &'static str> {
    let read_back = read_back(used, font);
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
            let glyph = DrawnGlyph {
                outline: font.outline(code),
                width: font.advance(code),
            };
            let refusal = font.outline_refusal(code);
            let unshaped = refusal.as_ref().is_some_and(|why| why.states_no_outline);
            Ok(Shown {
                code,
                glyph,
                refused: refusal.is_some() && !unshaped,
                unshaped,
                vertical,
                said: source.says(code, read_back.contains(&code_key(code))),
            })
        })
        .collect()
}

/// The codes some showing of which is read back through the font's map, and not through an
/// `/ActualText` around it (§14.9.4).
fn read_back(used: &SelectedFont, font: &LoadedFont) -> BTreeSet<(u8, u32)> {
    used.shown
        .iter()
        .filter(|(_, around)| around.unreplaced)
        .flat_map(|(text, _)| font.decode(text))
        .map(code_key)
        .collect()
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

/// Whether the font `written` in `after` splits, spaces, measures, draws and reads every string `used`
/// shows as `source` does in the file. The codes it lost the character of read as none, and so does a
/// code the file says nothing of: left out of the map, or U+FFFD where a count would reach it.
pub(super) fn stands(
    (document, target): (&Document, Target),
    source: &LoadedFont,
    used: &SelectedFont,
    after: &Document,
    written: &Written,
) -> bool {
    let dict = after.get(written.font);
    let Some((dict, font)) = dict.as_dict().and_then(|dict| {
        let font = LoadedFont::load(after, dict, &used.name).ok()?;
        Some((dict, font))
    }) else {
        return false;
    };
    if font.is_substituted() || font.is_metrics_only() || font.is_vertical() != source.is_vertical()
    {
        return false;
    }
    let (producer, map) = (Stated::of(document, &used.dict), Stated::of(after, dict));
    let before = Source::of((document, target), &used.dict, source, producer.as_ref());
    let now = Source::of((after, target), dict, &font, map.as_ref());
    let read_back = read_back(used, source);
    let reads_alike = |was: Code, is: Code| {
        let read_back = read_back.contains(&code_key(was));
        let is = now.says(is, read_back);
        let was_said = before.says(was, read_back);
        if written.lost.contains(&code_key(was)) || was_said == Said::Unknown {
            matches!(&is, Said::Unknown) || is.stated() == Some(UNKNOWN)
        } else if written.counted.contains(&code_key(was)) {
            // Its map states what the source's was counted on to.
            matches!(&was_said, Said::Counted(text) if is.stated() == Some(text))
        } else {
            // Both ways: a character the source does not state is not in the archive either.
            was_said == is
        }
    };
    let mut held: BTreeSet<(u8, u32)> = BTreeSet::new();
    used.shown.keys().all(|text| {
        let (before, now) = (source.decode(text), font.decode(text));
        before.len() == now.len()
            && before.into_iter().zip(now).all(|(was, is)| {
                code_key(was) == code_key(is)
                    && was.takes_word_spacing() == is.takes_word_spacing()
                    && (!held.insert(code_key(was))
                        || (same_glyph((source, was), (&font, is)) && reads_alike(was, is)))
            })
    })
}

/// Whether one code is measured and drawn alike by two fonts.
fn same_glyph((source, was): (&LoadedFont, Code), (font, is): (&LoadedFont, Code)) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= WITHIN;
    let metrics = near(source.advance(was), font.advance(is))
        && (!source.is_vertical() || {
            let ([wx, wy], [vx, vy]) = source.vertical_metrics(was);
            let ([nx, ny], [ux, uy]) = font.vertical_metrics(is);
            near(wx, nx) && near(wy, ny) && near(vx, ux) && near(vy, uy)
        });
    metrics && same_outline(source.outline(was).as_ref(), font.outline(is).as_ref())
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
