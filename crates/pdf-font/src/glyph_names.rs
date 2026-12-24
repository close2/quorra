//! The glyph name each of a simple font's 256 character codes selects.
//!
//! This is the half of ISO 32000-2 §9.6.5's mapping that the *document* determines: a base
//! encoding, named by `/Encoding` or by an encoding dictionary's `/BaseEncoding`, with a
//! `/Differences` array layered over it. What a name then reaches belongs to the font
//! program — [`crate::name_keyed`] for a charset, [`crate::truetype`] for a `cmap` — and the
//! encodings' own tables are [`crate::encoding`]'s.

use std::borrow::Cow;

use pdf_syntax::{Dictionary, Document, Object};

use crate::encoding::{self, BaseEncoding};
use crate::loading::{CodeSet, FontError};
use crate::stated::carries_a_program;
use crate::truetype::is_symbolic;

/// The glyph name each of a simple font's 256 character codes selects.
///
/// Borrowed for a name a base encoding supplies and owned for one a `/Differences` array
/// writes — a subsetter's `/gid2436`, say. Both have to be kept: an unrecognised name is *not* an
/// unencoded code, and the font's own `post` table or CFF charset may hold the glyph under
/// exactly that spelling; see [`apply_differences`].
pub(crate) type GlyphNames = Box<[Cow<'static, str>; 256]>;

/// A table of 256 unencoded codes, which every encoding starts from.
pub(crate) fn no_names() -> GlyphNames {
    Box::new(std::array::from_fn(|_| Cow::Borrowed("")))
}

/// The glyph name each character code selects, according to the PDF encoding alone.
///
/// This is the half of the mapping the *document* determines, shared by every route to a
/// glyph: a bare CFF resolves these names through its charset, a substitute resolves them
/// through the Adobe Glyph List, and text extraction falls back to them when a font has no
/// `/ToUnicode`. An empty name means the code is unencoded and the font's own encoding
/// applies.
pub(crate) fn encoding_names(
    document: &Document,
    dict: &Dictionary,
    name: &str,
    symbolic_font: Option<encoding::SymbolicEncoding>,
    fall_back_to_standard: bool,
) -> Result<GlyphNames, FontError> {
    let mut names = no_names();

    if let Some(symbolic) = symbolic_font {
        // The two symbolic standard-14 fonts have their own encoding and no Latin base.
        for (code, slot) in names.iter_mut().enumerate() {
            if let Ok(code) = u8::try_from(code) {
                *slot = Cow::Borrowed(symbolic.glyph_name(code));
            }
        }
    } else {
        let base = base_encoding(document, dict, name)?
            .or(fall_back_to_standard.then_some(BaseEncoding::Standard));
        if let Some(base) = base {
            for (code, slot) in names.iter_mut().enumerate() {
                if let Ok(code) = u8::try_from(code) {
                    *slot = Cow::Borrowed(base.glyph_name(code));
                }
            }
        }
    }

    apply_differences(document, dict, &mut names);
    Ok(names)
}

/// The codes [`encoding_names`] names from `StandardEncoding` because it was asked to fall back to
/// it, where neither the file nor the standard makes that the font's encoding.
///
/// Two clauses make it one. ISO 32000-2 §9.6.5.1, Table 112, of a font stating no base encoding:
///
/// > Otherwise, for a nonsymbolic font, it shall be StandardEncoding , and for a symbolic font, it
/// > shall be the font's built -in encoding.
///
/// — *otherwise* being a font whose program is not embedded, since an embedded one's base is its
/// program's own encoding. And §9.6.5.4 fills from `StandardEncoding` what a nonsymbolic `TrueType`
/// font's encoding *dictionary* leaves undefined. Everywhere else the names are this reader's
/// assumption: good enough to draw a stand-in by, and no statement of the file's about any code. A
/// code the file's `/Differences` names is never among them.
pub(crate) fn assumed_names(
    document: &Document,
    dict: &Dictionary,
    descriptor: Option<&Dictionary>,
    name: &str,
) -> CodeSet {
    let mut assumed = CodeSet::default();
    let symbolic = descriptor.is_some_and(|d| is_symbolic(document, d));
    let embedded = descriptor.is_some_and(|d| carries_a_program(document, d));
    let truetype = document
        .get_key(dict, "Subtype")
        .as_name()
        .is_some_and(|subtype| subtype.as_bytes() == b"TrueType");
    let filled = truetype && document.get_key(dict, "Encoding").as_dict().is_some();
    let by_the_standard = !symbolic && (!embedded || filled);
    if by_the_standard || !matches!(base_encoding(document, dict, name), Ok(None)) {
        return assumed;
    }
    let mut stated = no_names();
    apply_differences(document, dict, &mut stated);
    for (code, _) in (0..).zip(stated.iter()).filter(|(_, name)| name.is_empty()) {
        assumed.insert(code);
    }
    assumed
}

/// The names Table 109 permits `/Encoding` to hold, and Table 112 `/BaseEncoding`.
///
/// ISO 32000-2 §9.6.2.1, Table 109, of a font dictionary's `/Encoding`:
///
/// > The value of Encoding shall be either the name of a predefined encoding (
/// > MacRomanEncoding, MacExpertEncoding , or WinAnsiEncoding , as described in Annex D,
/// > "Character sets and encodings") or an encoding dictionary
///
/// The standard encoding is not on the table's list, and Table D.1 says of its name, in
/// ISO 32000-2 §D.1:
///
/// > PDF processors shall not have a predefined encoding named StandardEncoding.
///
/// So a font naming it has named no encoding, and `base_encoding` reads it as it reads any
/// other name the table does not list, noting it under a class of its own
/// (`font/encoding-name-standard`, ADR 3753) because a validator answers it
/// differently from a name that means nothing at all. [`BaseEncoding::by_name`] still knows the
/// name: §9.6.5.1 and §9.6.5.4 fill a font's undefined codes from the standard encoding, and
/// a Type 3 font's `/BaseEncoding` is read through the same table and the same refusal of the
/// name. The two lists answer different questions, *may a font say this* and *does this crate
/// have the table*; `an_encoding_name_the_table_does_not_permit_is_no_encoding_at_all` asserts
/// every name here has a table.
pub const PERMITTED_ENCODING_NAMES: [&[u8]; 3] = [
    b"MacRomanEncoding",
    b"MacExpertEncoding",
    b"WinAnsiEncoding",
];

/// The name Table D.1 says no processor has an encoding under.
pub(crate) const STANDARD_ENCODING_NAME: &[u8] = b"StandardEncoding";

/// Reads the base encoding a font dictionary names, if it names one.
///
/// # A name the table does not permit is not an encoding this font uses
///
/// Table 109 makes `/Encoding` **optional** and says what its absence means in the same cell —
/// it is "\[a] specification of the font's character encoding **if different from its built-in
/// encoding**" — so a font that states nothing readable there has stated nothing, and the
/// built-in encoding stands. A name outside the three above is therefore treated as absent
/// rather than refused: refusing draws no text at all where the clause states which text to
/// draw, which is ADR 0106's rule about an optional entry erasing what a clause requires.
/// `bug859204.pdf` writes `/Encoding /NULL` on an embedded Type 1 program and lost its whole
/// page for it.
///
/// **The refusal below has no member today.** It fires where a name the table *permits* has no
/// table in this crate — `MacExpertEncoding` was that name until Annex D.4 was transcribed —
/// and it is kept rather than removed because the distinction is the load-bearing one: a name
/// the table permits carries a meaning a fallback would lose, and a name it does not permit
/// carries none. Six of the expert set's codes mean exactly what they mean in `WinAnsiEncoding`
/// — space, comma, hyphen, period, colon, semicolon — so a fallback would have got a document's
/// punctuation right and every letter wrong, which is why it was never taken.
pub(crate) fn base_encoding(
    document: &Document,
    dict: &Dictionary,
    name: &str,
) -> Result<Option<BaseEncoding>, FontError> {
    let encoding = document.get_key(dict, "Encoding");
    let named = encoding
        .as_name()
        .map(|value| value.as_bytes().to_vec())
        .or_else(|| {
            encoding
                .as_dict()
                .map(|d| document.get_key(d, "BaseEncoding"))
                .and_then(|value| value.as_name().map(|n| n.as_bytes().to_vec()))
        });

    match named {
        None => Ok(None),
        Some(named) if !PERMITTED_ENCODING_NAMES.contains(&named.as_slice()) => {
            let class = if named == STANDARD_ENCODING_NAME {
                &crate::repair::ENCODING_NAME_STANDARD
            } else {
                &crate::repair::ENCODING_NAME_UNKNOWN
            };
            crate::repair::noted(document, class, crate::repair::site(dict, "Encoding"));
            Ok(None)
        }
        Some(named) => {
            BaseEncoding::by_name(&named)
                .map(Some)
                .ok_or_else(|| FontError::UnsupportedEncoding {
                    name: name.to_owned(),
                    encoding: String::from_utf8_lossy(&named).into_owned(),
                })
        }
    }
}

/// Layers an `/Encoding` dictionary's `/Differences` array over a table of glyph names.
///
/// # A name this crate does not recognise still names the code
///
/// An earlier version kept only names with a `'static` spelling and left the base
/// encoding's name in place for the rest, which meant a code the document had explicitly
/// reassigned silently kept its old meaning. `issue20504.pdf` writes
/// `/Differences [33 /gid2436 …]` — a subsetter's convention for naming a glyph by its
/// index, which §9.6.5 does not define but does not forbid either — and every one of its
/// four codes fell back to `StandardEncoding`, so a page of Chinese was drawn as `!"#$`
/// with nothing reported. §9.6.5.4's "any *undefined* entries in the table shall be filled
/// using `StandardEncoding`" is about codes the encoding never assigned, not about codes it
/// assigned to a name we happen not to know.
///
/// So every name is kept. A recognised one keeps its static spelling and costs no
/// allocation, which is the case for nearly every name a real document writes; a novel one
/// is owned, and reaches the font's own `post` table or CFF charset where it may well be
/// found.
fn apply_differences(document: &Document, dict: &Dictionary, names: &mut GlyphNames) {
    let encoding = document.get_key(dict, "Encoding");
    let Some(encoding) = encoding.as_dict() else {
        return;
    };
    let differences = document.get_key(encoding, "Differences");
    let malformed = || {
        crate::repair::noted(
            document,
            &crate::repair::DIFFERENCES_MALFORMED,
            crate::repair::site(dict, "Encoding"),
        );
    };
    let Some(items) = differences.as_array() else {
        // not a repair where the entry is absent: Table 112 makes `/Differences` optional.
        if !matches!(differences, Object::Null) {
            malformed();
        }
        return;
    };

    let mut code: Option<usize> = None;
    for item in items {
        let item = document.resolve(item);
        match document.read_as_integer(item, crate::repair::site(dict, "Encoding")) {
            Object::Integer(value) => {
                // A negative code names no slot of Table 112's array; it is logged by
                // `malformed` (`DIFFERENCES_MALFORMED`) and its names are passed over.
                code = usize::try_from(value).ok();
                if code.is_none() {
                    malformed();
                }
            }
            Object::Name(glyph_name) => {
                let Some(at) = code else {
                    malformed();
                    continue;
                };
                if let Some(slot) = names.get_mut(at) {
                    *slot = glyph_name_of(glyph_name.as_bytes());
                }
                code = at.checked_add(1);
            }
            _ => malformed(),
        }
    }
}

/// Returns a `/Differences` name as the document spells it.
///
/// Owned, always. Borrowing a listed spelling instead meant searching the standard strings and
/// four encodings' tables for every name — about 1400 comparisons for a name in none of them,
/// against one small allocation — which was 28% of `issue4550.pdf`'s page (ADR 1584). Glyph
/// names are ASCII by specification; a font that breaks that is malformed, not a reason to lose
/// the name, so the conversion is lossy rather than fallible.
fn glyph_name_of(name: &[u8]) -> Cow<'static, str> {
    Cow::Owned(String::from_utf8_lossy(name).into_owned())
}
