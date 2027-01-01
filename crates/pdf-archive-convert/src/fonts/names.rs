//! A font name ISO 19005 binds to UTF-8, restated where this conversion embeds the program it names
//! (`doc/adr/2846`).
//!
//! # What the clause asks, and of which names
//!
//! ISO 19005-2 section 6.1.8 and ISO 19005-4 section 6.1.7 hold font names, colourant names and
//! structure type names to valid UTF-8 once their number-sign escapes are expanded. A colourant
//! name is what a press and every other colour space naming the same ink find the separation by,
//! and a structure type name is what the role map and every element of that type are keyed by,
//! so neither changes here. A font name is different in one case, and this module is that case.
//!
//! # Why a name the embedding writes is the name the clauses ask for
//!
//! Where the file embeds no program for a font and this conversion embeds one, the routes that do
//! it (`super::pack`, `super::machine_cid`, `super::rekeyed`) already write the descendant's
//! `/BaseFont` and the descriptor's `/FontName` as the embedded program's own name, because ISO
//! 32000-2 §9.7.4's Table 115 makes a `CIDFont`'s `/BaseFont` its program's PostScript name, and
//! §9.8.1's Table 120 makes the descriptor's `/FontName` the same as that `/BaseFont`. The producer's
//! name was a request for a face; the face this conversion embedded answers it, and the request
//! is kept in the report and the file's history as the font's `requested` name.
//!
//! That leaves the Type 0 font above the descendant. §9.7.6.1's Table 119 gives its `/BaseFont`
//! a value of its own:
//!
//! > If the descendant is a Type 0 CIDFont, this name should be the concatenation of the CIDFont's
//! > BaseFont name, a hyphen, and the CMap name given in the Encoding entry (or the CMapName entry
//! > in the CMap). If the descendant is a Type 2 CIDFont, this name should be the same as the
//! > CIDFont's BaseFont name.
//!
//! and its NOTE says the name is "In principle, ... an arbitrary name, since there is no font
//! program associated directly with a Type 0 font dictionary". So where the descendant's name is
//! now the program's, the Type 0 font's is restated as the table composes it from that name, and
//! no processor computes anything different from the change.
//!
//! # What stays refused
//!
//! A place the output no longer reaches is not held to anything, because the rewriter writes what
//! it reaches from the catalog: a descriptor a route replaced with one of its own, and a font only
//! the resources of a page photographed for another reason named (`super::photographed`, ADR 2516),
//! go with what replaced them.
//!
//! A font name on a font whose program the file embeds itself (the program's own name is then the
//! one Table 115 asks for, and it is the invalid one), a font name no route rewrote, a font name
//! written inside another object, and every colourant and structure type name: the row is answered
//! only where every place it names is an object whose font names the output holds valid, and the
//! output is held to the target afterwards (`super::super::hold_the_output_to_the_target`).

use std::collections::BTreeSet;

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::fenced::staying::emptied as emptied_appearance;
use super::super::unreferenced::{Removal, with_removed};
use super::Substitutes;

/// The requirement this module answers, by the identifier the validator reports it under.
pub(crate) const ROW: &str = "file-structure/bound-names-are-valid-utf8";

/// The two entries a font or a font descriptor states a font name in.
const FONT_NAME_KEYS: [&str; 2] = ["BaseFont", "FontName"];

/// Restates each failing Type 0 font's `/BaseFont` from its descendant's new name, and records
/// whether every place [`ROW`] failed at now holds valid names.
///
/// `removal` is the named resource entries the output leaves out (`super::super::unreferenced`,
/// ADR 8437): a font only such an entry reached is in no object of the output.
pub(crate) fn restate(
    document: &Document,
    input: &pdf_archive::Report,
    substitutes: &mut Substitutes,
    removal: Option<&Removal>,
) {
    substitutes.font_names_restated = false;
    let Some(objects) = bound_name_objects(input) else {
        return;
    };
    for &id in &objects {
        if let Some(name) = type0_name(document, id, substitutes) {
            substitutes
                .described
                .entry(id)
                .or_default()
                .insert(Name::new(&b"BaseFont"[..]), Object::Name(name));
        }
    }
    let reached = reached(document, substitutes, removal);
    substitutes.font_names_restated = objects.iter().all(|&id| {
        names_are_valid(&effective(document, id, substitutes)) || !reached.contains(&id)
    });
}

/// The objects [`ROW`] failed at, or `None` where it did not fail or some place is unknown: one
/// naming no object, or one past the bound the validator cut its list at.
pub(crate) fn bound_name_objects(input: &pdf_archive::Report) -> Option<Vec<ObjectId>> {
    let judgement = input.failures().find(|judgement| judgement.id == ROW)?;
    // A list cut at the validator's own bound names objects this module never sees.
    let places = super::super::sites::places_failed(judgement).ok()?;
    places.iter().map(|place| place.object).collect()
}

/// Every object the output reaches from the trailer where no font route ran: the source's objects,
/// less what `removal`'s entries alone reached.
pub(crate) fn reached_by_the_output(
    document: &Document,
    removal: Option<&Removal>,
) -> BTreeSet<ObjectId> {
    reached(document, &Substitutes::default(), removal)
}

/// Every object the output reaches from the trailer's `/Root` and `/Info`, read as the output
/// writes it: an object this conversion wrote in place of the source's, the source's with the
/// entries the routes gave it, a photographed page without what its photograph replaced, and an
/// object without the named resource entries `removal` takes out of it.
///
/// The rewriter writes what it reaches from the catalog, so a place the walk does not reach — a
/// descriptor a route replaced with one of its own, a font only a photographed page's resources
/// named, a font only an entry no content stream names reached — is in no object of the output,
/// and holds no name to be valid.
pub(crate) fn reached(
    document: &Document,
    substitutes: &Substitutes,
    removal: Option<&Removal>,
) -> BTreeSet<ObjectId> {
    let trailer = document.trailer();
    let mut pending: Vec<Object> = ["Root", "Info"]
        .into_iter()
        .filter_map(|key| trailer.get(key).cloned())
        .collect();
    let mut seen = BTreeSet::new();
    while let Some(object) = pending.pop() {
        match object {
            Object::Reference(id) => {
                if !seen.insert(id) {
                    continue;
                }
                let emptied = substitutes.emptied.as_ref();
                let stays = emptied.and_then(|(emptied, _)| emptied.get(&id));
                // An annotation whose marks went into a picture and that is not kept for them.
                if substitutes.along.contains(&id) && stays.is_none() {
                    continue;
                }
                let mut written = effective(document, id, substitutes);
                if let (Some(unshown), Some((_, nothing))) = (stays, emptied)
                    && let Some(appearance) = document.get_key(&written, "AP").as_dict()
                {
                    let left = emptied_appearance(document, appearance, *nothing, unshown);
                    written.insert(Name::new(&b"AP"[..]), Object::Dictionary(left));
                }
                for key in substitutes.keys_away(id) {
                    written.remove(key);
                }
                if let Some(removal) = removal {
                    written = with_removed(removal, id, written);
                }
                if let Some(photograph) = substitutes.photographs.get(&id) {
                    pending.push(Object::Reference(photograph.contents));
                    pending.push(Object::Dictionary(photograph.resources.clone()));
                }
                pending.extend(written.iter().map(|(_, value)| value.clone()));
                if let Some(Object::Array(items)) = substitutes.written.get(&id) {
                    pending.extend(items.iter().cloned());
                } else if let Object::Array(items) = document.get(id) {
                    pending.extend(items.iter().cloned());
                }
            }
            Object::Dictionary(dict) => pending.extend(dict.iter().map(|(_, value)| value.clone())),
            Object::Array(items) => pending.extend(items.iter().cloned()),
            Object::Stream(stream) => {
                pending.extend(stream.dict.iter().map(|(_, value)| value.clone()));
            }
            _ => {}
        }
    }
    seen
}

/// The name Table 119 composes for the Type 0 font at `id`, where it states one that is not
/// UTF-8 and its descendant's name, as this conversion writes it, is.
fn type0_name(document: &Document, id: ObjectId, substitutes: &Substitutes) -> Option<Name> {
    // A font this conversion wrote whole is not one the gains reach.
    if substitutes.written.contains_key(&id) {
        return None;
    }
    let font = document.get(id);
    let font = font.as_dict()?;
    if document.get_key(font, "Subtype").as_name()?.as_bytes() != b"Type0"
        || is_valid(document.get_key(font, "BaseFont").as_name()?)
    {
        return None;
    }
    let descendants = document.get_key(font, "DescendantFonts");
    let descendant = descendants.as_array()?.first()?.as_reference()?;
    let written = effective(document, descendant, substitutes);
    let base = written.get("BaseFont")?.as_name()?;
    if !is_valid(base) {
        return None;
    }
    let composed = match written.get("Subtype").and_then(Object::as_name) {
        Some(subtype) if subtype.as_bytes() == b"CIDFontType0" => {
            let cmap = cmap_name(document, font)?;
            let mut bytes = base.as_bytes().to_vec();
            bytes.push(b'-');
            bytes.extend_from_slice(cmap.as_bytes());
            Name::new(bytes)
        }
        Some(subtype) if subtype.as_bytes() == b"CIDFontType2" => base.clone(),
        _ => return None,
    };
    is_valid(&composed).then_some(composed)
}

/// The `CMap` name Table 119 composes the Type 0 font's name with: the `/Encoding` entry's own
/// name, or the `/CMapName` of the `CMap` stream it names.
fn cmap_name(document: &Document, font: &Dictionary) -> Option<Name> {
    match document.get_key(font, "Encoding") {
        Object::Name(name) => Some(name),
        Object::Stream(cmap) => document.get_key(&cmap.dict, "CMapName").as_name().cloned(),
        _ => None,
    }
}

/// The dictionary the output writes at `id`: the object this conversion wrote in its place, or the
/// source's with the entries the font routes gave it.
fn effective(document: &Document, id: ObjectId, substitutes: &Substitutes) -> Dictionary {
    if let Some(written) = substitutes.written.get(&id) {
        return written.as_dict().cloned().unwrap_or_default();
    }
    let source = document.get(id);
    let mut dict = source.as_dict().cloned().unwrap_or_default();
    if let Some(gains) = substitutes.described.get(&id) {
        for (key, value) in gains.iter() {
            dict.insert(key.clone(), value.clone());
        }
    }
    dict
}

/// Whether `dict` is a font or a font descriptor whose font names are all valid UTF-8.
///
/// A dictionary stating neither entry is no font the clause's font names are read from, so a place
/// there is a colourant, a structure type or a font written inside another object, and the row
/// keeps its refusal for it.
fn names_are_valid(dict: &Dictionary) -> bool {
    let mut stated = FONT_NAME_KEYS
        .iter()
        .filter_map(|key| dict.get(key))
        .peekable();
    stated.peek().is_some() && stated.all(|value| value.as_name().is_some_and(is_valid))
}

/// ISO 19005-2 section 6.1.8's test: the name's bytes, its escapes already expanded by the parser,
/// are a valid UTF-8 sequence.
fn is_valid(name: &Name) -> bool {
    name.as_str().is_some()
}

/// The name a simple font the file did not embed is written under where this conversion embeds
/// `program` for it and the font's own `/BaseFont` is no valid UTF-8 (`doc/adr/3210`): the
/// program's PostScript name, `None` where the font's name is valid or the program states none a
/// PDF name can carry.
///
/// ISO 32000-2 §9.6.3 reads a TrueType font's `/BaseFont` off its program:
///
/// > If the TrueType or OpenType font program's "name" table contains a PostScript language name,
/// > it should be used.
///
/// and §9.8.1's Table 120 makes the descriptor's `/FontName` the same name. The producer's name
/// asked for a face the file never carried; the program embedded answers it, as on the composite
/// routes this module's head describes, and the request stays in the report and the file's history
/// as the font's `requested` name. A valid name is left as the producer wrote it.
pub(super) fn embedded_program_name(
    document: &Document,
    font: &Dictionary,
    program: &[u8],
) -> Option<Name> {
    use skrifa::MetadataProvider as _;
    if document
        .get_key(font, "BaseFont")
        .as_name()
        .is_none_or(is_valid)
    {
        return None;
    }
    let stated: String = match skrifa::FontRef::new(program) {
        Ok(face) => face
            .localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
            .english_or_first()?
            .chars()
            .collect(),
        Err(_) => skrifa::raw::ps::cff::CffFontRef::new_cff(program, 0, None)
            .ok()?
            .metadata()?
            .name()?
            .to_owned(),
    };
    // A PostScript name is printable ASCII and holds none of §7.2.3's delimiters.
    let usable = !stated.is_empty()
        && stated
            .chars()
            .all(|c| c.is_ascii_graphic() && !"()<>[]{}/%#".contains(c));
    usable.then(|| Name::new(stated.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(bytes: &[u8]) -> Object {
        Object::Name(Name::new(bytes))
    }

    fn dict(entries: &[(&str, Object)]) -> Dictionary {
        let mut dict = Dictionary::new();
        for (key, value) in entries {
            dict.insert(Name::new(key.as_bytes()), value.clone());
        }
        dict
    }

    #[test]
    fn a_font_name_is_valid_only_where_every_stated_name_is_utf8() {
        // ISO 19005-2 section 6.1.8: "Font names ... shall be valid UTF-8 character sequences".
        // GBK's bytes for the two characters of a Chinese face name are no UTF-8 sequence.
        let gbk = b"\xba\xda\xcc\xe5".as_slice();
        assert!(names_are_valid(&dict(&[(
            "BaseFont",
            name(b"ABCDEF+NotoSansCJKsc")
        )])));
        assert!(!names_are_valid(&dict(&[("BaseFont", name(gbk))])));
        assert!(!names_are_valid(&dict(&[
            ("BaseFont", name(b"Valid")),
            ("FontName", name(gbk)),
        ])));
        // A dictionary stating no font name is not one this module answers for.
        assert!(!names_are_valid(&dict(&[("Type", name(b"Font"))])));
    }
}
