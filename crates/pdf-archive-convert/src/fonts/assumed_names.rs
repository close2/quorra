//! The map beside a face whose glyphs this reader selected by names it assumed.
//!
//! A font that states no encoding is drawn from a stand-in by the names this reader gives its codes,
//! and the archive has to select the same glyphs. A `Type1` dictionary states those names, so that
//! another reader draws the same (ADR 2147, ADR 6773); a symbolic `TrueType` one has a program whose
//! `cmap` takes each code there. Where the file gives a code no name, that name is a choice of this
//! reader's. ISO 32000-2 §9.10.2 reads a font without a `/ToUnicode` by the names of its encoding, and
//! where it has none a reader may ask the program what its glyph is, so written alone the choice would
//! read as the producer's word for the character (ADR 10001).
//!
//! So a `/ToUnicode` goes beside either, by the function an encoding given to an embedded font uses
//! ([`map_beside`], ADR 10272): what the file states of a code stands, and a code shown that it states
//! nothing of is U+FFFD. The glyphs are chosen as before.

use std::collections::BTreeMap;

use pdf_archive::survey::SelectedFont;
use pdf_font::LoadedFont;
use pdf_font::shipped_program::restated_encoding;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::super::decision::Because;
use super::super::prepare::Spare;
use super::super::to_unicode::beside_encoding::{Otherwise, map_beside};
use super::super::to_unicode::unknown::font_name;
use super::{NO_SPARE_OBJECT, Substitutes, gain, name_of, selected};

/// Puts a `/ToUnicode` in `entries`, what the font `used` gains, where the face it gains is selected for a
/// code shown by a name that nothing in the file states.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where no object number is left for the map.
pub(super) fn said_unknown(
    document: &Document,
    used: &SelectedFont,
    entries: &mut Dictionary,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    let Some((target, counting)) = substitutes.target else {
        return Ok(());
    };
    if entries.get("ToUnicode").is_some()
        || name_of(document, &used.dict, "Subtype").as_deref() == Some("Type0")
    {
        return Ok(());
    }
    let mut written = used.dict.clone();
    gain(&mut written, entries);
    let Ok(before) = LoadedFont::load(document, &used.dict, &used.name) else {
        return Ok(());
    };
    // Each glyph is the face's own for the name, so without an encoding its program says what the names
    // would.
    if document.get_key(&written, "Encoding").is_null() {
        let names = restated_encoding(&before, None, &BTreeMap::new());
        written.insert(Name::new(b"Encoding".as_slice()), Object::Dictionary(names));
    }
    // The program is no object of the document yet, and what the names say does not depend on it.
    let Ok(after) = LoadedFont::load(document, &written, &used.name) else {
        return Ok(());
    };
    let Some(map) = map_beside(
        (document, target, counting),
        &used.dict,
        (&before, &after),
        used,
        Otherwise::TheProducers { as_read: false },
    )
    .filter(|map| map.unknown > 0 || map.lost.is_some()) else {
        return Ok(());
    };
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    let ours = map.counted_on_to();
    substitutes.written.insert(at, map.stream);
    entries.insert(Name::new(b"ToUnicode".as_slice()), Object::Reference(at));
    substitutes
        .unknown
        .extend(map.lost.map(|lost| (selected(used), lost)));
    substitutes.said.push((
        selected(used),
        format!(
            "font {}: a ToUnicode map beside its embedded face, whose glyphs are selected by names this \
             viewer chose; of the {} codes shown, {} read as unknown (U+FFFD), because {} no character \
             for them{}, and the others as they do in the source{}",
            font_name(document, &used.dict, &used.name),
            map.shown,
            map.unknown,
            if map.unread.is_empty() {
                "the file states"
            } else {
                "this converter found"
            },
            ours,
            map.unread,
        ),
    ));
    Ok(())
}
