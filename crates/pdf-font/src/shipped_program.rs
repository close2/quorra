//! The face this program ships, written as the program of a simple font the document did not
//! embed: the descriptor's numbers read off the face, the widths the page is laid out by, and the
//! encoding restated where the dictionary's kind changes.
//!
//! ISO 32000-2 §9.6.2.1's Table 109 lets one of §9.6.2.2's fourteen leave out `/FirstChar`,
//! `/LastChar`, `/Widths` and `/FontDescriptor`, and a reader then draws it from a face of its own
//! choosing — this one from [`crate::standard::shipped_face`]. A file that has to embed every font
//! it shows owes such a font a program, and the program is embedded *into a descriptor*, which the
//! file never wrote. Two writers owe it: the PDF/A conversion (`doc/questions/A47`, ADR 2146), and
//! a save that fills a field of a document claiming PDF/UA, whose `/DA` font from `/DR` is drawn
//! by the value it writes (ISO 14289-1 section 7.21.4.1, `doc/questions/A2096`). Both embed **the
//! face the viewer already draws** and state **the advances it is already laid out at** as
//! `/Widths`, so a reader draws the same outlines at the same positions.
//!
//! The save's construction, [`for_an_unembedded_font`], takes the same face to two more shapes
//! the viewer draws from it: a simple font outside the fourteen that the file states with no
//! descriptor, and one whose descriptor names no program, which keeps its own descriptor and
//! widths (ADR 5149). Where the file's widths are not the face's — the viewer draws the face fitted
//! to them, or at its own shapes at the file's advances — the program embedded is a copy of the
//! face with the window's fitting written into its outlines and its advances restated to the
//! widths the text is laid out at, renamed as this program's own font where the face's licence
//! reserves its name ([`crate::fitted::face`], `doc/questions/A2116`, ADRs 5341, 5469).
//!
//! Where the window draws such a font from **a face of this machine's** rather than the shipped one
//! (ADR 0270), that face is the program, by the same construction (ADR 5493): its own bytes, taken
//! from the font as the window loaded it, embedded where its `OS/2` `fsType` permits embedding
//! (ADR 2773's reading) — unmodified at its own widths, and otherwise fitted, with every identity
//! record the copy's licence might reserve stated as this program's own
//! ([`crate::fitted::machine_face`]). A face whose `fsType` forbids it is refused by that name,
//! [`NotEmbedded::EmbeddingForbidden`].
//!
//! This is `pdf-font`'s because every input is: the face, the code table it is reached by, the
//! advances and the glyph names are what this crate reads a font dictionary into, and the writers
//! above it number the objects and judge what a conversion may lose (ADR 5117).
//!
//! # The two shapes the fourteen take
//!
//! Ten of the shipped faces are bare Compact Font Format programs, which §9.9's Table 124 admits
//! under the `Type1` dictionary the file wrote, as `/FontFile3` with `/Subtype /Type1C`. The four
//! Helvetica faces are Liberation Sans, a `glyf` sfnt, and Table 124 opens no key to one under a
//! `Type1` dictionary, so the dictionary is restated as the `TrueType` font §9.6.3 describes, with
//! `/FontFile2` — whose encoding [`truetype_encoding`] restates where it is not of the kind ISO
//! 19005-2 section 6.2.11.6 and ISO 14289-1 section 7.21.6 admit for a non-symbolic TrueType font.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{Assembly, Form, Options, serialize};
use pdf_syntax::{Document, Limits, Version};
use skrifa::MetadataProvider as _;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::FontRead as _;
use skrifa::raw::ps::cff::CffFontRef;
use skrifa::raw::ps::cff::dict::{Entry, entries};

use crate::encoding::BaseEncoding;
use crate::standard::ShippedFace;
use crate::substitute::{Family, Format, Request};
use crate::{Code, LoadedFont};

/// What an unembedded simple font's dictionary is given so that the shipped face is its program.
///
/// The writer numbers three objects from it: the program stream (under [`Self::key`], with
/// [`Self::stream_subtype`] and Table 125's `/Length1` where [`Self::length1`] asks), the
/// descriptor naming it, and the font dictionary — the file's own entries with [`Self::entries`]
/// written over them and `/FontDescriptor` naming the descriptor.
#[derive(Debug, Clone)]
pub struct ShippedProgram {
    /// The program's bytes: the face compiled into this binary, borrowed where it is embedded
    /// unmodified, or owned where it is a copy fitted to this font's widths and renamed
    /// ([`crate::fitted::face`]), which is this font's alone.
    pub program: Cow<'static, [u8]>,
    /// The face, described for a person; one document shares one program stream per face it
    /// embeds unmodified.
    pub face: &'static str,
    /// Table 124's key the program goes under: `FontFile2` or `FontFile3`.
    pub key: &'static str,
    /// Table 125's `/Subtype` of a `/FontFile3` stream, `None` under `/FontFile2`.
    pub stream_subtype: Option<&'static str>,
    /// Whether the stream owes Table 125's `/Length1`, which a `/FontFile2` does.
    pub length1: bool,
    /// The descriptor, naming no program yet: the writer adds [`Self::key`]. Measured off the face
    /// where the file wrote none; the file's own, restated, where it wrote one.
    pub descriptor: Dictionary,
    /// What the font dictionary gains or restates besides `/FontDescriptor`: `/Subtype` where the
    /// kind changes, `/Encoding` where it is restated, and `/FirstChar`, `/LastChar`, `/Widths`
    /// where the file stated none.
    pub entries: Dictionary,
}

/// Why a font is not given the shipped face as its program.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotEmbedded {
    /// The font is not a `Type1`, `MMType1` or `TrueType` dictionary — the simple fonts §9.6
    /// describes a program for — with a `/BaseFont` name and no program: a composite font, a
    /// Type 3 font, or one already embedded.
    #[error("the font is not an unembedded simple font with a BaseFont name")]
    NotAnUnembeddedSimpleFont,
    /// No shipped face covers the font, or the font could not be read; the loader's refusal.
    #[error("no face this program ships draws the font: {0}")]
    NoShippedFace(crate::FontError),
    /// The viewer draws the font from a face of this machine's (ADR 0270) whose `OS/2` `fsType`
    /// forbids embedding it — restricted-licence embedding, or its bitmaps alone
    /// ([`crate::embed::Permission`], ADR 2773). The face's vendor's licence and not the document's
    /// restriction, so no reader's level turns it off, and embedding the shipped face instead would
    /// change the shapes the window drew.
    #[error(
        "the viewer draws the font from a face of this machine's whose licence (its OS/2 fsType) forbids embedding it"
    )]
    EmbeddingForbidden,
    /// A code the content shows reaches no glyph of the shipped face.
    #[error("a shown code reaches no glyph of the shipped face")]
    ShownCodeNotDrawn,
    /// The width a shown code is laid out by is not the face's advance for it, or the viewer
    /// fits the face to the file's widths, and no copy of the face fitted to them can be written:
    /// a face of a format [`crate::fitted::outlines`] does not rewrite, or two shown codes
    /// reaching one glyph at two widths (ADRs 5341, 5469).
    #[error(
        "the shipped face's advance for a shown code is not the width it is laid out by, and no copy fitted to the widths can be written"
    )]
    WidthsNotTheFaces,
    /// As [`Self::WidthsNotTheFaces`], where the fitting, the restatement or the rename refused
    /// the program, and why.
    #[error(
        "the shipped face's advance for a shown code is not the width it is laid out by, and the copy fitted to the widths was refused: {0}"
    )]
    NotFitted(crate::fitted::NotFitted),
    /// The face's program could not be measured for the descriptor, or is of a format no row of
    /// Table 124 opens under the dictionary this would write.
    #[error("the shipped face could not be described for embedding")]
    NotDescribed,
    /// The font as it would be written, read back by this crate's own reader, does not draw a
    /// shown code with the glyph and advance the viewer drew it with.
    #[error("the embedded font would not draw what the viewer drew")]
    DrawnDifferently,
}

/// The shipped face as the program of the unembedded simple font `dict`, for content showing the
/// single-byte codes `shown`.
///
/// Three shapes of font take it, each drawn today from the face this program ships:
///
/// - **one of §9.6.2.2's fourteen stated by name alone**, which Table 109 lets leave out
///   `/FirstChar`, `/LastChar`, `/Widths` and `/FontDescriptor`;
/// - **any other simple font the file states without a descriptor**, which Table 109 required to
///   have one — given a descriptor measured off the face, and the widths the text is laid out at
///   where the file stated none;
/// - **a font the file describes without a program** (§9.8.1's descriptor naming none of Table
///   124's keys) — given the face under its own descriptor, its `/Widths` kept, as the archive's
///   ADR 2147 does.
///
/// In every shape the face is the one the viewer draws the font from
/// ([`LoadedFont::substitute_program`]): the shipped one, or a face of this machine's where the
/// window drew that (ADR 0270), refused where its `OS/2` `fsType` forbids embedding it
/// ([`NotEmbedded::EmbeddingForbidden`]). Every shown code must reach a glyph of it.
/// ISO 14289-1 section 7.21.5 requires the glyph widths of every embedded font used for
/// rendering to be consistent between the font dictionary and the font program, within 1/1000
/// unit (ADR 5341 quotes it).
///
/// Where every shown code's width is the face's own advance and the viewer draws the face at no
/// horizontal scale, the face goes in unmodified. Otherwise — the viewer fits the face to the
/// file's widths ([`LoadedFont::stretch`]), or lays it out at advances that are not its own — the
/// program is the face with that fitting written into its outlines and every shown glyph's
/// advance restated to the width it is laid out at, renamed because the face's licence reserves
/// its name for the unmodified program ([`crate::fitted::face`], `doc/questions/A2116`), or — a
/// machine's face, whose licence states no names — with every identity record this program's own
/// ([`crate::fitted::machine_face`], ADR 5493). The
/// font as it would be written is then read back by [`LoadedFont`] and held to the viewer's
/// drawing, code by code: the same glyph index at the same advance, bit for bit, no substitute
/// and no scale, and a fitted program's outline within the rounding its writer states of the
/// one the window drew ([`crate::fitted::draws_as_written`]).
///
/// # Errors
///
/// [`NotEmbedded`], naming which of the conditions above failed.
pub fn for_an_unembedded_font(
    document: &Document,
    dict: &Dictionary,
    name: &str,
    shown: &BTreeSet<u8>,
) -> Result<ShippedProgram, NotEmbedded> {
    let stated_kind = document
        .get_key(dict, "Subtype")
        .as_name()
        .map(|kind| kind.as_bytes().to_vec())
        .filter(|kind| matches!(kind.as_slice(), b"Type1" | b"MMType1" | b"TrueType"))
        .ok_or(NotEmbedded::NotAnUnembeddedSimpleFont)?;
    let base_font = document
        .get_key(dict, "BaseFont")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
        .ok_or(NotEmbedded::NotAnUnembeddedSimpleFont)?;
    let described = match crate::shown::embedding(document, dict) {
        crate::shown::Embedding::NoDescriptor => false,
        crate::shown::Embedding::NoProgram => true,
        _ => return Err(NotEmbedded::NotAnUnembeddedSimpleFont),
    };
    let face =
        crate::standard::shipped_face(document, dict, name).map_err(NotEmbedded::NoShippedFace)?;
    let source = LoadedFont::load(document, dict, name).map_err(NotEmbedded::NoShippedFace)?;
    let (program, format, machine) = drawn(&source, &face)?;
    // A face fitted to the file's widths is drawn narrower than its program, and a face laid out
    // at advances not its own disagrees with the widths; either way the unmodified program would
    // not be what the window drew (the archive names that loss, ADR 2262), and a fitted copy is.
    let (faces_own, laid_out) = laid_out(&source, program, format, shown)?;
    let (bytes, within) = if faces_own && !machine {
        (Cow::Borrowed(face.program), None)
    } else if faces_own {
        (Cow::Owned(program.to_vec()), None)
    } else {
        let fitted = fitted_copy(program, format, machine, source.stretch(), &laid_out)?;
        (Cow::Owned(fitted.program), Some(fitted.within))
    };
    let symbolic = matches!(face.request.family, Family::Symbol | Family::ZapfDingbats);
    // A dictionary that is not `Type1`, given a Compact Font Format face with no encoding of its
    // own, would take the program's built-in table once embedded (§9.6.5.1) and lose the names
    // the viewer drew by, so they are stated (ADR 2147).
    let loses_names = stated_kind != b"Type1" && document.get_key(dict, "Encoding").is_null();
    // Table 124's rows for the formats the faces come in: a bare Compact Font Format program is
    // "/FontFile3 ... Type1C" under a `Type1` dictionary, a `glyf` sfnt is `/FontFile2` under a
    // `TrueType` one, and an OpenType program whose "CFF " table has no CIDFont operators — a
    // machine's face, the shipped ones being neither — is `/FontFile3` `/OpenType` under a
    // `Type1` one, with its `cmap`.
    let names =
        (symbolic || loses_names).then(|| restated_encoding(&source, None, &BTreeMap::new()));
    let (kind, key, stream_subtype, encoding) = match format {
        Format::BareCff => ("Type1", "FontFile3", Some("Type1C"), names),
        Format::Sfnt
            if crate::embedding::sfnt_tables(program)
                .is_some_and(|tables| tables.carries(b"glyf")) =>
        {
            (
                "TrueType",
                "FontFile2",
                None,
                truetype_encoding(document, dict, &source),
            )
        }
        Format::Sfnt if machine && name_keyed_cff(program) => {
            ("Type1", "FontFile3", Some("OpenType"), names)
        }
        _ => return Err(NotEmbedded::NotDescribed),
    };
    let descriptor = if described {
        held_descriptor(document, dict, kind)?
    } else {
        // A fitted copy is measured as written: its box is the narrowed outlines'.
        let measured = match &bytes {
            Cow::Borrowed(_) => Measured::of(&face),
            Cow::Owned(program) if format == Format::BareCff => {
                Measured::of_cff(program, !symbolic)
            }
            Cow::Owned(program) => Measured::of_sfnt(program, !symbolic),
        };
        measured
            .ok_or(NotEmbedded::NotDescribed)?
            .descriptor(&base_font, face.request, None)
    };
    let mut entries = Dictionary::new();
    if kind.as_bytes() != stated_kind.as_slice() {
        entries.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(kind.as_bytes())),
        );
    }
    if let Some(encoding) = encoding {
        entries.insert(Name::new(&b"Encoding"[..]), Object::Dictionary(encoding));
    }
    // Table 109 makes the three present or absent together; a file that stated them laid its
    // text out by them, and they stay.
    if document.get_key(dict, "Widths").is_null() {
        state_widths(&mut entries, &|code| source.advance(code));
    }
    let program = ShippedProgram {
        program: bytes,
        face: if machine {
            "a face of this machine's"
        } else {
            face.describe()
        },
        key,
        stream_subtype,
        length1: key == "FontFile2",
        descriptor,
        entries,
    };
    let written = loaded_as_written(document, dict, name, &program)?;
    if !drawn_alike(&source, &written, shown, within) {
        return Err(NotEmbedded::DrawnDifferently);
    }
    Ok(program)
}

/// The face the window drew `source` from, by its bytes, its format, and whether it is a machine's
/// rather than the shipped `face` (ADR 2773: taken from the font as loaded, never from a second
/// search of the machine).
///
/// # Errors
///
/// [`NotEmbedded::EmbeddingForbidden`] where a machine's face's `OS/2` `fsType` forbids embedding
/// it, and [`NotEmbedded::NotAnUnembeddedSimpleFont`] where nothing stands in at all.
fn drawn<'a>(
    source: &'a LoadedFont,
    face: &ShippedFace,
) -> Result<(&'a [u8], Format, bool), NotEmbedded> {
    let drawn = source
        .substitute_program()
        .ok_or(NotEmbedded::NotAnUnembeddedSimpleFont)?;
    if drawn == face.program {
        return Ok((face.program, face.format, false));
    }
    let permitted = crate::embed::permission(drawn);
    if permitted.licence == crate::embed::Licence::Restricted || permitted.bitmaps_only {
        return Err(NotEmbedded::EmbeddingForbidden);
    }
    Ok((drawn, Format::Sfnt, true))
}

/// The glyph and laid-out width of every shown code, and whether the face is drawn as it is: at
/// no horizontal scale, every width its own advance within ISO 14289-1 section 7.21.5's unit.
///
/// # Errors
///
/// [`NotEmbedded::ShownCodeNotDrawn`] where a shown code reaches no glyph of the face.
fn laid_out(
    source: &LoadedFont,
    program: &[u8],
    format: Format,
    shown: &BTreeSet<u8>,
) -> Result<(bool, Vec<(u16, f32)>), NotEmbedded> {
    let mut faces_own = source.stretch().to_bits() == 1.0_f32.to_bits();
    let mut laid_out: Vec<(u16, f32)> = Vec::with_capacity(shown.len());
    for &byte in shown {
        let code = Code::single_byte(byte);
        let glyph = source
            .glyph_index(code)
            .filter(|glyph| *glyph != crate::NOTDEF_GLYPH)
            .ok_or(NotEmbedded::ShownCodeNotDrawn)?;
        let own = crate::restate::advance(program, format, glyph)
            .ok_or(NotEmbedded::ShownCodeNotDrawn)?;
        faces_own &= consistent(source.advance(code), own);
        laid_out.push((glyph, source.advance(code)));
    }
    Ok((faces_own, laid_out))
}

/// The face fitted to the widths `laid_out` states for each shown glyph, and to the window's
/// scale, renamed as this program's own: [`crate::fitted::face`] for a shipped face, and
/// [`crate::fitted::machine_face`] for a `machine`'s (ADR 5493).
///
/// The formats the faces come in are fitted: a `glyf` face's points, a bare Compact Font Format
/// face's charstrings (`doc/adr/5469`), and a machine's OpenType face's `CFF ` charstrings
/// (`doc/adr/2789`), each under the Table 124 row [`for_an_unembedded_font`] states it by. One
/// program states one advance per glyph, so two shown codes reaching one glyph at two widths are
/// refused.
fn fitted_copy(
    program: &[u8],
    format: Format,
    machine: bool,
    stretch: f32,
    laid_out: &[(u16, f32)],
) -> Result<crate::fitted::Fitted, NotEmbedded> {
    let fittable = format == Format::BareCff
        || (format == Format::Sfnt
            && crate::embedding::sfnt_tables(program).is_some_and(|tables| {
                tables.carries(b"glyf") || (machine && name_keyed_cff(program))
            }));
    if !fittable {
        return Err(NotEmbedded::WidthsNotTheFaces);
    }
    let mut widths: BTreeMap<u16, f32> = BTreeMap::new();
    for &(glyph, advance) in laid_out {
        if widths
            .insert(glyph, advance)
            .is_some_and(|other| other.to_bits() != advance.to_bits())
        {
            return Err(NotEmbedded::WidthsNotTheFaces);
        }
    }
    if machine {
        crate::fitted::machine_face(program, stretch, &widths)
    } else {
        crate::fitted::face(program, format, stretch, &widths)
    }
    .map_err(NotEmbedded::NotFitted)
}

/// Whether an OpenType program carries a `cmap` and a `CFF ` table whose Top DICT uses no
/// `CIDFont` operators, which is what Table 124's `/OpenType` row asks of a program under a
/// `Type1` dictionary.
fn name_keyed_cff(program: &[u8]) -> bool {
    let Some(tables) = crate::sfnt::sfnt_tables(program) else {
        return false;
    };
    tables.contains_key(b"cmap".as_slice())
        && tables
            .get(b"CFF ".as_slice())
            .and_then(|&(at, length)| program.get(at..at.checked_add(length)?))
            .is_some_and(|cff| matches!(crate::cff::uses_cid_operators(cff), Ok(false)))
}

/// The file's own descriptor, as the copy the face is embedded into: its references resolved,
/// the keys that name or describe another program taken out (Table 124's three, and `/CharSet`
/// and `/CIDSet`, which list a program's glyphs), and — under a `TrueType` dictionary — the
/// `/Flags` of the non-symbolic font its restated encoding makes it.
///
/// **Why non-symbolic**: §9.6.5.4 builds the code-to-name route a TrueType font reaches its
/// glyphs by only where the encoding is one of the two named ones or the Nonsymbolic flag is set,
/// and [`truetype_encoding`] states one built on `WinAnsiEncoding` over a face whose every glyph
/// it reaches is in Annex D.2's Latin set; Table 121 requires exactly one of the two flags. So
/// Symbolic (bit 3) is cleared and Nonsymbolic (bit 6) set, every other bit the file's — the
/// archive's reading (ADR 2278), and the read-back proof holds the result to the viewer's drawing.
fn held_descriptor(
    document: &Document,
    dict: &Dictionary,
    kind: &str,
) -> Result<Dictionary, NotEmbedded> {
    const SYMBOLIC: i64 = 1 << 2;
    const NONSYMBOLIC: i64 = 1 << 5;
    let stated = document.get_key(dict, "FontDescriptor");
    let copied = ResolvedCopy::of(document)
        .value(&stated)
        .ok_or(NotEmbedded::NotDescribed)?;
    let Object::Dictionary(mut descriptor) = copied else {
        return Ok(Dictionary::new());
    };
    for key in ["FontFile", "FontFile2", "FontFile3", "CharSet", "CIDSet"] {
        descriptor.remove(key);
    }
    if kind == "TrueType" {
        let flags = descriptor
            .get("Flags")
            .and_then(Object::as_integer)
            // not a repair: Table 121's flags are bits, and an absent `/Flags` sets none; the
            // restatement then sets only the Nonsymbolic bit its encoding makes true.
            .unwrap_or(0);
        descriptor.insert(
            Name::new(&b"Flags"[..]),
            Object::Integer((flags & !SYMBOLIC) | NONSYMBOLIC),
        );
    }
    Ok(descriptor)
}

/// How deep a font dictionary's entry is copied: an encoding dictionary whose `/Differences` is
/// itself an object, a `/Widths` array of indirect numbers. A reference cycle ends there.
const COPIED_DEPTH: u8 = 4;

/// The most values one font's copy holds.
///
/// A copy holds an array once for every place that names it, so within [`COPIED_DEPTH`] levels a
/// file of a few arrays, each naming the next a thousand times, asks for a copy of a million
/// million values. A composite font's `/W` and `/W2` state a few values for each of at most
/// 65 536 glyphs, and everything else a font dictionary holds is far smaller.
const COPIED_VALUES: usize = 1 << 20;

/// One font's entries copied out of its document, each reference replaced by what it names
/// (ADR 9622).
///
/// A stream is left out as null: the only one a simple font dictionary or its descriptor names
/// that selects a glyph is the program, which the caller writes itself.
#[derive(Debug)]
pub struct ResolvedCopy<'d> {
    document: &'d Document,
    /// The values this copy may still take, of [`COPIED_VALUES`].
    left: usize,
}

impl<'d> ResolvedCopy<'d> {
    /// A copy of one font of `document`, holding nothing yet.
    #[must_use]
    pub const fn of(document: &'d Document) -> Self {
        Self {
            document,
            left: COPIED_VALUES,
        }
    }

    /// `value` with its references followed, or `None` where the font's copy would hold more
    /// than a font has use for: a copy cut short is not the font, so the caller refuses it.
    pub fn value(&mut self, value: &Object) -> Option<Object> {
        self.within(value, COPIED_DEPTH)
    }

    /// [`Self::value`], `depth` levels deep, null below them.
    fn within(&mut self, value: &Object, depth: u8) -> Option<Object> {
        let Some(deeper) = depth.checked_sub(1) else {
            return Some(Object::Null);
        };
        Some(match self.document.resolve(value) {
            Object::Array(items) => {
                self.left = self.left.checked_sub(items.len())?;
                let copied: Option<Vec<Object>> =
                    items.iter().map(|item| self.within(item, deeper)).collect();
                Object::Array(copied?.into())
            }
            Object::Dictionary(dict) => {
                self.left = self.left.checked_sub(dict.len())?;
                let mut out = Dictionary::new();
                for (key, item) in dict.iter() {
                    out.insert(key.clone(), self.within(item, deeper)?);
                }
                Object::Dictionary(out)
            }
            Object::Stream(_) | Object::Reference(_) => Object::Null,
            other => other,
        })
    }
}

/// The font `program` describes, written with its program into a file of its own and read back
/// by [`LoadedFont`] — the reader every viewer of this program draws it with.
///
/// # Errors
///
/// [`NotEmbedded::DrawnDifferently`] where the file cannot be written or read back: a font this
/// cannot hold to the drawing is not one it may write.
fn loaded_as_written(
    document: &Document,
    dict: &Dictionary,
    name: &str,
    program: &ShippedProgram,
) -> Result<LoadedFont, NotEmbedded> {
    // Every step's own error is the one refusal: the font could not be held to the drawing.
    fn unheld<E>(_: E) -> NotEmbedded {
        NotEmbedded::DrawnDifferently
    }
    let mut assembly = Assembly::new(Vec::new());
    let mut stream = Dictionary::new();
    if let Some(subtype) = program.stream_subtype {
        stream.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(subtype.as_bytes())),
        );
    }
    if program.length1 {
        stream.insert(
            Name::new(&b"Length1"[..]),
            Object::Integer(i64::try_from(program.program.len()).map_err(unheld)?),
        );
    }
    let program_at = assembly
        .add(Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
            dict: stream,
            data: program.program.to_vec().into(),
            decryption_failed: false,
        })))
        .map_err(unheld)?;
    let mut descriptor = program.descriptor.clone();
    descriptor.insert(
        Name::new(program.key.as_bytes()),
        Object::Reference(program_at),
    );
    let descriptor_at = assembly
        .add(Object::Dictionary(descriptor))
        .map_err(unheld)?;
    let mut font = Dictionary::new();
    let mut copy = ResolvedCopy::of(document);
    for (key, value) in dict.iter() {
        // `/ToUnicode` selects no glyph, and the descriptor is the one written above.
        if !matches!(key.as_bytes(), b"ToUnicode" | b"FontDescriptor") {
            let copied = copy.value(value).ok_or(NotEmbedded::DrawnDifferently)?;
            font.insert(key.clone(), copied);
        }
    }
    for (key, value) in program.entries.iter() {
        font.insert(key.clone(), value.clone());
    }
    font.insert(
        Name::new(&b"FontDescriptor"[..]),
        Object::Reference(descriptor_at),
    );
    let font_at = assembly.add(Object::Dictionary(font)).map_err(unheld)?;
    let mut pages = Dictionary::new();
    pages.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Pages"[..])),
    );
    pages.insert(Name::new(&b"Kids"[..]), Object::Array(Vec::new().into()));
    pages.insert(Name::new(&b"Count"[..]), Object::Integer(0));
    let pages_at = assembly.add(Object::Dictionary(pages)).map_err(unheld)?;
    let mut catalog = Dictionary::new();
    catalog.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    catalog.insert(Name::new(&b"Pages"[..]), Object::Reference(pages_at));
    let root = assembly.add(Object::Dictionary(catalog)).map_err(unheld)?;
    assembly.set_root(root);
    let mut bytes = Vec::new();
    serialize(
        &assembly,
        Version { major: 1, minor: 7 },
        Options::new(Form::Table),
        &mut bytes,
    )
    .map_err(unheld)?;
    let written = Document::open_with_limits(bytes, Limits::DEFAULT).map_err(unheld)?;
    let font = written
        .get(font_at)
        .as_dict()
        .cloned()
        .ok_or(NotEmbedded::DrawnDifferently)?;
    LoadedFont::load(&written, &font, name).map_err(unheld)
}

/// Whether `written` draws every shown code as the viewer draws `source`: from its own program,
/// at no horizontal scale, and code by code the same glyph at the same advance, bit for bit, since
/// each is one reading of one statement and any difference is a difference in what is drawn.
///
/// The unmodified face is the very program the source is drawn from, so a glyph index names the
/// same outline in both. A fitted copy (`within`, the distance its writer holds a point to) is
/// held outline by outline as well: the written glyph drawn at no scale against the window's
/// fitted one ([`crate::fitted::draws_as_written`]), and its program's own advance consistent
/// with the width, which is ISO 14289-1 section 7.21.5's requirement read back.
fn drawn_alike(
    source: &LoadedFont,
    written: &LoadedFont,
    shown: &BTreeSet<u8>,
    within: Option<f32>,
) -> bool {
    written.substitute_program().is_none()
        && written.stretch().to_bits() == 1.0_f32.to_bits()
        && shown.iter().all(|&byte| {
            let code = Code::single_byte(byte);
            written.glyph_index(code) == source.glyph_index(code)
                && written.advance(code).to_bits() == source.advance(code).to_bits()
                && within.is_none_or(|within| fitted_alike(source, written, code, within))
        })
}

/// Whether a fitted copy draws `code` as the window drew it and states the width as its advance.
fn fitted_alike(source: &LoadedFont, written: &LoadedFont, code: Code, within: f32) -> bool {
    let outlines = match (source.outline(code), written.outline(code)) {
        (Some(before), Some(after)) => crate::fitted::draws_as_written(&before, &after, within),
        (None, None) => true,
        _ => false,
    };
    outlines
        && written
            .program_advance(code)
            .is_some_and(|own| consistent(written.advance(code), own))
}

/// Whether a stated width and a program's advance, in ems, are consistent: no more than one
/// thousandth of an em apart, the tolerance ISO 19005-2 section 6.2.11.5's validators read
/// "consistent" with, and ISO 14289-1 section 7.21.5 states the same requirement in the same word.
/// The margin is the operands' own `f32` rounding, four epsilons of each magnitude.
fn consistent(stated: f32, program: f32) -> bool {
    let margin =
        4.0 * f64::from(f32::EPSILON) * (f64::from(stated.abs()) + f64::from(program.abs()));
    (f64::from(stated) - f64::from(program)).abs() <= 0.001 + margin
}

/// Writes `/FirstChar`, `/LastChar` and `/Widths` into `entries` from the advance `laid_out`
/// answers for each code, in text-space units.
pub fn state_widths(entries: &mut Dictionary, laid_out: &dyn Fn(Code) -> f32) {
    let (first, last, widths) = laid_out_widths(laid_out);
    entries.insert(Name::new(&b"FirstChar"[..]), Object::Integer(first.into()));
    entries.insert(Name::new(&b"LastChar"[..]), Object::Integer(last.into()));
    entries.insert(Name::new(&b"Widths"[..]), Object::Array(widths.into()));
}

/// The PostScript name a shipped face's own program states: the `name` table's name ID 6 of an
/// sfnt program (ISO 32000-2 §9.6.3), the font name of a bare Compact Font Format program
/// (Table 109's `BaseFont` row). `None` where the program states none that a PDF name can carry
/// without a space or a control byte.
#[must_use]
pub fn postscript_name(face: &ShippedFace) -> Option<Vec<u8>> {
    let stated: Vec<u8> = match face.format {
        Format::Sfnt => {
            // not a repair: the shipped face compiled in, not a file's program.
            let font = skrifa::FontRef::new(face.program).ok()?;
            let name = font
                .localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
                .english_or_first()?;
            name.chars().collect::<String>().into_bytes()
        }
        Format::BareCff => CffFontRef::new_cff(face.program, 0, None)
            // not a repair: the shipped face compiled in, not a file's program.
            .ok()?
            .metadata()?
            .name()?
            .as_bytes()
            .to_vec(),
    };
    (!stated.is_empty() && stated.iter().all(u8::is_ascii_graphic)).then_some(stated)
}

/// The encoding a `TrueType` restatement of this font carries: `None` for the file's own,
/// untouched, and a restated one where the file's is not of the kind ISO 19005-2 section 6.2.11.6
/// admits for a non-symbolic TrueType font.
#[must_use]
pub fn truetype_encoding(
    document: &Document,
    dict: &Dictionary,
    source: &LoadedFont,
) -> Option<Dictionary> {
    let stated = document.get_key(dict, "Encoding");
    let admitted = |name: Option<&Name>| {
        name.is_some_and(|name| matches!(name.as_bytes(), b"WinAnsiEncoding" | b"MacRomanEncoding"))
    };
    if admitted(stated.as_name())
        || stated.as_dict().is_some_and(|encoding| {
            admitted(document.get_key(encoding, "BaseEncoding").as_name())
                && differences_are_listed_names(document, encoding)
        })
    {
        return None;
    }
    Some(restated_encoding(
        source,
        Some((BaseEncoding::WinAnsi, "WinAnsiEncoding")),
        &BTreeMap::new(),
    ))
}

/// Whether every name an encoding dictionary's `/Differences` states is a row of the Adobe Glyph
/// List.
///
/// ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6 let a non-symbolic TrueType font
/// state a `/Differences` array only where every glyph name in it is in the Adobe Glyph List — and
/// `.notdef`, which producers write over the codes they leave unused, is not. A `Type1` font may
/// state one freely, so the restatement as `TrueType` is where the rule first binds it, and an
/// encoding that fails it is restated rather than carried ([`restated_encoding`] names no code
/// `.notdef`). The reading is the validator's own, [`crate::encoding::is_listed`]: a name that
/// is not text is not one the list holds (`doc/adr/2278`), and nor is a name only the Adobe Glyph
/// List Specification's algorithm derives text for (`doc/adr/2540`).
fn differences_are_listed_names(document: &Document, encoding: &Dictionary) -> bool {
    let differences = document.get_key(encoding, "Differences");
    differences.as_array().is_none_or(|items| {
        items.iter().all(|item| match document.resolve(item) {
            Object::Name(name) => {
                std::str::from_utf8(name.as_bytes()).is_ok_and(crate::encoding::is_listed)
            }
            _ => true,
        })
    })
}

/// The source's code-to-name table, written as an encoding dictionary on `base`.
///
/// §9.6.5.1 makes an encoding exactly that table, so this restates it rather than changing it:
/// `/Differences` names, for every code whose glyph this reader selects by a name and the base does
/// not give that name, the name it selects by. That is the name the source's encoding states where it
/// states one, and this reader's own choice where it does not: a caller that writes the result says in
/// a `/ToUnicode` which characters nobody stated, since ISO 32000-2 §9.10.2 reads text by these names.
/// With no base, every named code is listed, which is
/// what a symbolic face needs: §9.6.5.1 makes the base of a dictionary without `/BaseEncoding` the
/// *program's* built-in encoding, and the Annex D.5 and D.6 table the viewer read the source's
/// names from is not the shipped program's. A caller that embeds the result checks that each
/// name reaches the same glyph (the archive's proof does, ADR 2146).
#[must_use]
pub fn restated_encoding(
    source: &LoadedFont,
    base: Option<(BaseEncoding, &str)>,
    empty: &BTreeMap<u8, String>,
) -> Dictionary {
    let mut differences = Vec::new();
    let mut run: Option<u8> = None;
    for code in 0..=u8::MAX {
        // A code given an empty glyph names it (the archive's `empty` glyphs); every other code
        // names what it named before.
        let wanted = empty.get(&code).map(String::as_str).or_else(|| {
            source
                .selected_glyph_name(Code::single_byte(code))
                .filter(|name| !name.is_empty() && *name != ".notdef")
        });
        let Some(name) = wanted else {
            continue;
        };
        if base.is_some_and(|(base, _)| base.glyph_name(code) == name) {
            continue;
        }
        // `/Differences` restarts its count at each integer; consecutive codes share one.
        if run.and_then(|last| last.checked_add(1)) != Some(code) {
            differences.push(Object::Integer(code.into()));
        }
        differences.push(Object::Name(Name::new(name.as_bytes())));
        run = Some(code);
    }
    let mut encoding = Dictionary::new();
    encoding.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Encoding"[..])),
    );
    if let Some((_, named)) = base {
        encoding.insert(
            Name::new(&b"BaseEncoding"[..]),
            Object::Name(Name::new(named.as_bytes())),
        );
    }
    if !differences.is_empty() {
        encoding.insert(
            Name::new(&b"Differences"[..]),
            Object::Array(differences.into()),
        );
    }
    encoding
}

/// `/FirstChar`, `/LastChar` and `/Widths` stating the advance the source is laid out by.
///
/// The range is every code whose advance is not the descriptor's `/MissingWidth` default of 0, so
/// a code outside it is laid out at 0 in the output exactly as in the source. A whole number of
/// glyph-space units is written as an integer, which is what the standard's own metrics are.
fn laid_out_widths(laid_out: &dyn Fn(Code) -> f32) -> (u8, u8, Vec<Object>) {
    let advance = |code: u8| laid_out(Code::single_byte(code)) * 1000.0;
    let first = (0..=u8::MAX)
        .find(|code| advance(*code) != 0.0)
        // not a repair: the first code this program states a non-zero advance for, 0 where none is.
        .unwrap_or(0);
    let last = (0..=u8::MAX)
        .rev()
        .find(|code| advance(*code) != 0.0)
        // not a repair: the last code this program states a non-zero advance for, 0 where none is.
        .unwrap_or(0);
    let widths = (first..=last)
        .map(|code| {
            let width = advance(code);
            let whole = width.round();
            if (width - whole).abs() < f32::EPSILON * width.abs().max(1.0) {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a glyph advance in thousandths of an em, rounded and checked whole"
                )]
                Object::Integer(whole as i64)
            } else {
                Object::Real(f64::from(width))
            }
        })
        .collect();
    (first, last.max(first), widths)
}

/// The numbers §9.8.1's Table 120 requires of a descriptor, read off one face's program.
///
/// Every one is a statement the program makes or a measurement of its outlines, in the
/// thousandths of an em §9.2.4 puts glyph space in:
///
/// - `/FontBBox`, `/ItalicAngle` and whether the face is fixed-pitch are the program's own
///   statements: a Compact Font Format Top DICT's `FontBBox`, `ItalicAngle` and `isFixedPitch`, an
///   sfnt's `head` bounding box and `post` table.
/// - `/Ascent`, `/Descent` and `/CapHeight` are measured, because Table 120 defines them as
///   measurements — "\[t]he maximum height above the baseline reached by glyphs in this font. The
///   height of glyphs for accented characters shall be excluded", "the maximum depth below the
///   baseline", "the vertical coordinate of the top of flat capital letters" — and a Compact Font
///   Format program states none of them. Over a Latin face the glyphs are those whose names the
///   Adobe Glyph List takes to a printable ASCII character, which holds no accented character and
///   every unaccented one of the standard Latin set's letters, digits and punctuation; over the two
///   symbolic faces, every glyph but `.notdef`; and the capital is `H`.
/// - `/StemV` is the Compact Font Format Private DICT's `StdVW`, the program's own statement of
///   its dominant vertical stem, and 0 for an sfnt, which states none — Table 120's own "\[a] value
///   of 0 indicates an unknown stem thickness".
#[derive(Debug, Clone, Copy)]
pub struct Measured {
    bbox: [f32; 4],
    italic_angle: f32,
    fixed_pitch: bool,
    ascent: f32,
    descent: f32,
    cap_height: Option<f32>,
    stem_v: f32,
}

impl Measured {
    /// Reads and measures one face, `None` where its program does not open.
    #[must_use]
    pub fn of(face: &ShippedFace) -> Option<Self> {
        let latin = !matches!(face.request.family, Family::Symbol | Family::ZapfDingbats);
        match face.format {
            Format::Sfnt => Self::of_sfnt(face.program, latin),
            Format::BareCff => Self::of_cff(face.program, latin),
        }
    }

    /// Reads and measures an sfnt program, `glyf` or `CFF ` alike, its Latin glyphs alone where
    /// `latin`; `None` where the program does not open.
    #[must_use]
    pub fn of_sfnt(program: &[u8], latin: bool) -> Option<Self> {
        // not a repair: the shipped face compiled in, not a file's program.
        let font = skrifa::FontRef::new(program).ok()?;
        let stated = font.metrics(Size::unscaled(), LocationRef::default());
        let units = f32::from(stated.units_per_em);
        if units <= 0.0 {
            return None;
        }
        let scale = 1000.0 / units;
        let bounds = stated.bounds?;
        let outlines = font.outline_glyphs();
        let mut extent = Extent::default();
        let mut cap_height = None;
        let charmap = font.charmap();
        let measured: Vec<(char, skrifa::GlyphId)> = if latin {
            ('!'..='~')
                .filter_map(|character| Some((character, charmap.map(character)?)))
                .collect()
        } else {
            charmap
                .mappings()
                .filter_map(|(character, glyph)| Some((char::from_u32(character)?, glyph)))
                .collect()
        };
        for (character, glyph) in measured {
            if glyph.to_u32() == 0 {
                continue;
            }
            let mut pen = Bounds::default();
            let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
            // not a repair: the shipped face compiled in, not a file's program.
            outlines.get(glyph)?.draw(settings, &mut pen).ok()?;
            extent.include(&pen);
            if latin && character == 'H' {
                cap_height = pen.y_max();
            }
        }
        Some(Self {
            bbox: [bounds.x_min, bounds.y_min, bounds.x_max, bounds.y_max].map(|v| v * scale),
            italic_angle: stated.italic_angle,
            fixed_pitch: stated.is_monospace,
            ascent: extent.y_max * scale,
            descent: extent.y_min * scale,
            cap_height: cap_height.map(|height| height * scale),
            stem_v: 0.0,
        })
    }

    /// Reads and measures a bare Compact Font Format program, its Latin glyphs alone where
    /// `latin`; `None` where the program does not open.
    #[must_use]
    pub fn of_cff(program: &[u8], latin: bool) -> Option<Self> {
        // not a repair: the shipped face compiled in, not a file's program.
        let font = CffFontRef::new_cff(program, 0, None).ok()?;
        // not a repair: the shipped face compiled in, not a file's program.
        let units = f32::from(u16::try_from(font.upem()).ok()?);
        if units <= 0.0 {
            return None;
        }
        let scale = 1000.0 / units;
        let meta = font.metadata()?;
        let bbox = meta.bbox();
        let mut extent = Extent::default();
        let mut cap_height = None;
        for (glyph, sid) in font.charset()?.iter() {
            if glyph.to_u32() == 0 {
                continue;
            }
            let name = font.string(sid)?;
            let character = std::str::from_utf8(name)
                // not a repair: the shipped face compiled in, not a file's program.
                .ok()
                .and_then(skrifa::raw::ps::agl::name_to_char);
            if latin && !character.is_some_and(|it| it.is_ascii_graphic()) {
                continue;
            }
            // not a repair: the shipped face compiled in, not a file's program.
            let subfont = font.subfont(font.subfont_index(glyph)?, &[]).ok()?;
            let mut pen = Bounds::default();
            // not a repair: the shipped face compiled in, not a file's program.
            crate::cff::draw_stated(&font, &subfont, glyph, &mut pen).ok()?;
            extent.include(&pen);
            if latin && character == Some('H') {
                cap_height = pen.y_max();
            }
        }
        Some(Self {
            bbox: [bbox.x_min, bbox.y_min, bbox.x_max, bbox.y_max].map(|v| v.to_f32() * scale),
            italic_angle: meta.italic_angle().to_f32(),
            fixed_pitch: meta.is_fixed_pitch(),
            ascent: extent.y_max * scale,
            descent: extent.y_min * scale,
            cap_height: cap_height.map(|height| height * scale),
            stem_v: std_vw(program).map_or(0.0, |stem| stem * scale),
        })
    }

    /// The descriptor dictionary, naming the program at `program` under the Table 124 key given
    /// with it where one is embedded; an unembedded font's descriptor names none.
    ///
    /// `/Flags` is §9.8.2's Table 121 read from the face: `FixedPitch` where the program says
    /// so, `Serif` for the face this program ships as Times, `Italic` where the program's angle is
    /// not zero, and exactly one of `Symbolic` and `Nonsymbolic` — the first for Symbol and
    /// `ZapfDingbats`, whose character sets are their own (Annex D.5, D.6), the second for a Latin
    /// face set with a Latin encoding, the reading ADR 1099's appended-page font already takes.
    #[must_use]
    pub fn descriptor(
        &self,
        font_name: &[u8],
        request: Request,
        program: Option<(&str, ObjectId)>,
    ) -> Dictionary {
        let symbolic = matches!(request.family, Family::Symbol | Family::ZapfDingbats);
        let mut flags = 0_i64;
        if self.fixed_pitch {
            flags |= 1;
        }
        if request.family == Family::Serif {
            flags |= 1 << 1;
        }
        flags |= if symbolic { 1 << 2 } else { 1 << 5 };
        if self.italic_angle != 0.0 {
            flags |= 1 << 6;
        }
        let number = |value: f32| {
            let whole = value.round();
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a font metric in thousandths of an em, rounded to the whole unit a \
                          descriptor states it in and clamped far inside i64"
            )]
            // not a repair: a shipped face's metric, rounded into an integer's range.
            Object::Integer(whole.clamp(-1.0e6, 1.0e6) as i64)
        };
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"FontDescriptor"[..])),
        );
        dict.insert(
            Name::new(&b"FontName"[..]),
            Object::Name(Name::new(font_name)),
        );
        dict.insert(Name::new(&b"Flags"[..]), Object::Integer(flags));
        dict.insert(
            Name::new(&b"FontBBox"[..]),
            Object::Array(self.bbox.iter().map(|side| number(*side)).collect()),
        );
        dict.insert(
            Name::new(&b"ItalicAngle"[..]),
            Object::Real(f64::from(self.italic_angle)),
        );
        dict.insert(Name::new(&b"Ascent"[..]), number(self.ascent));
        dict.insert(Name::new(&b"Descent"[..]), number(self.descent));
        if let Some(cap_height) = self.cap_height {
            dict.insert(Name::new(&b"CapHeight"[..]), number(cap_height));
        }
        dict.insert(Name::new(&b"StemV"[..]), number(self.stem_v));
        if let Some((key, program)) = program {
            dict.insert(Name::new(key.as_bytes()), Object::Reference(program));
        }
        dict
    }
}

/// A Compact Font Format program's Private DICT `StdVW`, where it states one.
fn std_vw(program: &[u8]) -> Option<f32> {
    // not a repair: the shipped face compiled in, not a file's program.
    let cff = skrifa::raw::tables::cff::Cff::read(skrifa::raw::FontData::new(program)).ok()?;
    let top = cff.top_dicts().get(0)?;
    let private = entries(top, None).find_map(|entry| match entry {
        Ok(Entry::PrivateDictRange(range)) => Some(range),
        _ => None,
    })?;
    let private = program.get(private)?;
    entries(private, None).find_map(|entry| match entry {
        Ok(Entry::StdVw(stem)) => Some(stem.to_f32()),
        _ => None,
    })
}

/// The union of several glyphs' vertical extents, in the program's units.
#[derive(Default)]
struct Extent {
    y_min: f32,
    y_max: f32,
}

impl Extent {
    fn include(&mut self, glyph: &Bounds) {
        if let Some((low, high)) = glyph.vertical() {
            self.y_min = self.y_min.min(low);
            self.y_max = self.y_max.max(high);
        }
    }
}

/// One glyph's outline, followed so that its exact vertical extent can be taken.
///
/// The extent of the *shape*, not of its control points: Table 120's quantities are heights a
/// glyph reaches, and a curve's off-curve points can lie beyond what it draws. Each segment's
/// endpoints are included, and a curve's interior extremes where its derivative in `y` is zero —
/// one root for a quadratic, at most two for a cubic — which is the whole of the exact answer for
/// a polynomial segment. Followed in `f64`, as the pen's own coordinates widen to.
#[derive(Default)]
struct Bounds {
    /// The point the next segment starts from.
    at: (f64, f64),
    /// The lowest and highest any segment reaches, `None` until one is drawn.
    reached: Option<(f64, f64)>,
    /// Whether the pen moved at all: a glyph of moves alone reaches the origin's height and no
    /// other, where one that never moved draws nothing.
    moved: bool,
}

impl Bounds {
    /// The lowest and highest the shape reaches, `None` for a glyph that draws nothing.
    fn vertical(&self) -> Option<(f32, f32)> {
        if !self.moved {
            return None;
        }
        // not a repair: a glyph of moves alone reaches only the origin's height.
        let (low, high) = self.reached.unwrap_or((0.0, 0.0));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "glyph coordinates in a program's own units, which an f32 holds exactly"
        )]
        Some((low as f32, high as f32))
    }

    fn y_max(&self) -> Option<f32> {
        self.vertical().map(|(_, high)| high)
    }

    /// Includes one height the shape reaches.
    fn reach(&mut self, y: f64) {
        self.reached = Some(match self.reached {
            Some((low, high)) => (low.min(y), high.max(y)),
            None => (y, y),
        });
    }

    /// Includes a segment from the current point through the control heights `controls` to `to`,
    /// at each parameter strictly inside it where the curve's height is extreme.
    fn segment(&mut self, controls: &[f64], to: (f64, f64)) {
        let from = self.at.1;
        self.reach(from);
        self.reach(to.1);
        match *controls {
            [c] => {
                // B(t) = (1-t)²·p0 + 2t(1-t)·c + t²·p1; B'(t) = 0 at t = (p0 - c) / (p0 - 2c + p1).
                let denominator = from - 2.0 * c + to.1;
                if denominator != 0.0 {
                    let t = (from - c) / denominator;
                    if t > 0.0 && t < 1.0 {
                        let u = 1.0 - t;
                        self.reach(u * u * from + 2.0 * t * u * c + t * t * to.1);
                    }
                }
            }
            [c0, c1] => {
                // B'(t)/3 = a·t² + b·t + k with these coefficients, from the cubic's control net.
                let a = -from + 3.0 * c0 - 3.0 * c1 + to.1;
                let b = 2.0 * (from - 2.0 * c0 + c1);
                let k = c0 - from;
                for t in quadratic_roots(a, b, k) {
                    if t > 0.0 && t < 1.0 {
                        let u = 1.0 - t;
                        self.reach(
                            u * u * u * from
                                + 3.0 * t * u * u * c0
                                + 3.0 * t * t * u * c1
                                + t * t * t * to.1,
                        );
                    }
                }
            }
            _ => {}
        }
        self.at = to;
    }
}

/// The real roots of `a·t² + b·t + k`, the linear case where `a` is zero, none where every
/// coefficient is.
fn quadratic_roots(a: f64, b: f64, k: f64) -> Vec<f64> {
    if a == 0.0 {
        return if b == 0.0 { Vec::new() } else { vec![-k / b] };
    }
    let discriminant = b * b - 4.0 * a * k;
    if discriminant < 0.0 {
        return Vec::new();
    }
    // The form that subtracts no two nearly equal numbers: q = -(b + sign(b)·√d) / 2, and the
    // roots are q / a and k / q.
    let q = -0.5 * (b + b.signum() * discriminant.sqrt());
    let mut roots = vec![q / a];
    if q != 0.0 {
        roots.push(k / q);
    }
    roots
}

impl OutlinePen for Bounds {
    fn move_to(&mut self, x: f32, y: f32) {
        self.moved = true;
        self.at = (f64::from(x), f64::from(y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segment(&[], (f64::from(x), f64::from(y)));
    }
    fn quad_to(&mut self, _cx: f32, cy: f32, x: f32, y: f32) {
        self.segment(&[f64::from(cy)], (f64::from(x), f64::from(y)));
    }
    fn curve_to(&mut self, _cx0: f32, cy0: f32, _cx1: f32, cy1: f32, x: f32, y: f32) {
        self.segment(
            &[f64::from(cy0), f64::from(cy1)],
            (f64::from(x), f64::from(y)),
        );
    }
    fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::collections::BTreeSet;

    use pdf_syntax::object::Object;

    use super::{ResolvedCopy, for_an_unembedded_font};
    use crate::fixture::font_dictionary;

    /// A font whose `/Encoding` names the font a thousand times asks for a copy of a million
    /// copies of it within four levels, which is refused and not cut short; an entry of a
    /// font's own size is copied whole.
    #[test]
    fn a_copy_of_a_graph_is_refused_past_what_a_font_holds() {
        let itself = "1 0 R ".repeat(1500);
        let (document, dict) = font_dictionary(&format!("/Widths [600 700] /Encoding [{itself}]"));
        let mut copy = ResolvedCopy::of(&document);
        let widths = copy.value(dict.get("Widths").expect("stated"));
        assert_eq!(
            widths
                .as_ref()
                .and_then(Object::as_array)
                .map(<[Object]>::len),
            Some(2)
        );
        assert_eq!(copy.value(dict.get("Encoding").expect("stated")), None);
    }

    /// Table 124's two rows for the shapes the fourteen ship in: Helvetica's `glyf` face under a
    /// `TrueType` dictionary and `/FontFile2` with `/Length1`, Times' bare Compact Font Format
    /// program under the `Type1` one and `/FontFile3` `/Type1C`. Both state the widths the text is
    /// laid out by, which are the standard's published metrics (Helvetica's `A` is 667).
    #[test]
    fn each_shape_of_the_fourteen_takes_its_table_124_row() {
        let shown: BTreeSet<u8> = b"Ab".iter().copied().collect();
        let (document, dict) = font_dictionary("/BaseFont /Helvetica");
        let sans = for_an_unembedded_font(&document, &dict, "F1", &shown).expect("Helvetica");
        assert_eq!(
            (sans.key, sans.stream_subtype, sans.length1),
            ("FontFile2", None, true)
        );
        assert_eq!(
            sans.entries
                .get("Subtype")
                .and_then(Object::as_name)
                .map(pdf_syntax::Name::as_bytes),
            Some(&b"TrueType"[..])
        );
        let first = sans.entries.get("FirstChar").and_then(Object::as_integer);
        let widths = sans
            .entries
            .get("Widths")
            .and_then(Object::as_array)
            .expect("widths");
        let a = usize::try_from(i64::from(b'A') - first.expect("a first code")).expect("in range");
        assert_eq!(widths.get(a).and_then(Object::as_integer), Some(667));

        let (document, dict) = font_dictionary("/BaseFont /Times-Roman");
        let serif = for_an_unembedded_font(&document, &dict, "F1", &shown).expect("Times");
        assert_eq!(
            (serif.key, serif.stream_subtype, serif.length1),
            ("FontFile3", Some("Type1C"), false)
        );
        assert!(
            serif.entries.get("Subtype").is_none(),
            "the Type1 dictionary stays"
        );
    }

    /// A simple font outside the fourteen, stated with no descriptor, is drawn from the shipped
    /// face as one of the fourteen is, and takes the same construction: a descriptor measured off
    /// the face under the file's own `/BaseFont`, and the widths it is laid out at.
    #[test]
    fn a_font_outside_the_fourteen_stated_by_name_alone_is_given_the_face_it_is_drawn_from() {
        let shown = BTreeSet::from(*b"A");
        let (document, dict) = font_dictionary("/BaseFont /Arial");
        let arial = for_an_unembedded_font(&document, &dict, "F1", &shown).expect("Arial");
        assert_eq!((arial.key, arial.length1), ("FontFile2", true));
        assert_eq!(
            arial
                .descriptor
                .get("FontName")
                .and_then(Object::as_name)
                .map(pdf_syntax::Name::as_bytes),
            Some(&b"Arial"[..]),
            "Table 120: the descriptor's FontName is the dictionary's BaseFont"
        );
        assert!(arial.entries.get("Widths").is_some(), "Table 109's widths");
    }

    /// A font whose descriptor names no program keeps that descriptor — Table 124's key is all
    /// it gains — and the widths it stated, where they are the face's own advances.
    #[test]
    fn a_described_font_whose_widths_are_the_faces_keeps_its_descriptor_and_widths() {
        let shown = BTreeSet::from(*b"A");
        let (document, dict) = font_dictionary(
            "/BaseFont /Arial /FirstChar 65 /LastChar 65 /Widths [667] /Encoding \
             /WinAnsiEncoding /FontDescriptor << /Type /FontDescriptor /FontName /Arial /Flags 32 \
             /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 /Descent -212 \
             /CapHeight 716 /StemV 80 /CharSet (/A) >>",
        );
        let arial = for_an_unembedded_font(&document, &dict, "F1", &shown).expect("Arial");
        assert!(
            arial.entries.get("Widths").is_none(),
            "the file's widths stay"
        );
        assert_eq!(
            arial
                .descriptor
                .get("CapHeight")
                .and_then(Object::as_integer),
            Some(716),
            "the file's own descriptor"
        );
        assert!(
            arial.descriptor.get("CharSet").is_none(),
            "a glyph list of another program is not carried"
        );
    }

    /// A font whose widths are not the face's own, drawn from Times — a bare Compact Font Format
    /// program — narrower than the face, is given a copy of the face with the window's fitting
    /// written into its charstrings, under Table 124's `/FontFile3` `/Type1C` (ADR 5469).
    #[test]
    fn a_times_at_widths_not_the_faces_is_given_the_face_fitted() {
        let shown = BTreeSet::from(*b"A");
        let (document, dict) =
            font_dictionary("/BaseFont /Times-Roman /FirstChar 65 /LastChar 65 /Widths [500]");
        let program = for_an_unembedded_font(&document, &dict, "F1", &shown)
            .expect("a fitted copy of the bare face");
        assert!(
            matches!(program.program, Cow::Owned(_)),
            "a copy, not the face"
        );
        assert_eq!(
            (program.key, program.stream_subtype, program.length1),
            ("FontFile3", Some("Type1C"), false)
        );
    }
}

#[cfg(test)]
#[path = "shipped_program_fitted_tests.rs"]
mod fitted_tests;
