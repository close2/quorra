//! A font that names a descriptor this conversion renamed, and that nothing in the conversion
//! touched, keeps a descriptor stating its own name.
//!
//! ISO 32000-2 §9.8.1 (Table 120) makes a descriptor's `/FontName` the name its fonts state:
//!
//! > This name shall be the same as the value of BaseFont in the font or CIDFont dictionary that
//! > refers to this font descriptor.
//!
//! The re-keying route (ADR 2378) and the CJK pack's (ADR 2302) embed a face under the descriptor
//! the font names and rename it, `/FontName` and the font's `/BaseFont` together, for the face
//! they embed. Another font dictionary that names the same descriptor object — a descendant the
//! pages never show, or one an earlier page of a form shows — is not part of that decision: its
//! `/BaseFont` is the producer's and stays, so after the rename its descriptor would name a font
//! it does not describe. **The descriptor it keeps is a copy of the one the producer wrote**,
//! unembedded as the producer left it, which is the font it always was; ISO 19005-2 section
//! 6.2.11.4.1 asks a program of the fonts a document renders, and this one is rendered by no page
//! (`doc/adr/2476`).
//!
//! The walk is over every object of the document rather than over the fonts the pages name,
//! because Table 120 speaks of every dictionary that refers to the descriptor; it runs only when
//! a route renamed a descriptor, so a document no such route touched pays nothing. It asks for the
//! objects the cross-reference holds and not for every number below the trailer's `/Size`, which
//! is one integer of the file and states no object (`doc/adr/9638`).
//!
//! **A font written directly inside another dictionary** — a resource dictionary's `/Font`
//! entry, a Type 0 font's `/DescendantFonts` array — has no object number to put a copy beside,
//! and its `/FontDescriptor` is a reference to the renamed object (Tables 109, 110 and 115 say
//! "shall be an indirect reference" of that entry in a Type 1 or TrueType, a Type 3 and a
//! `CIDFont` dictionary), so the entry that must change is the direct dictionary's own. The walk
//! finds such a dictionary by value, writes it out as an object of its own with the copy in its
//! `/FontDescriptor`, and the rewriter puts a reference to that object where the dictionary stood
//! (`doc/adr/2162`, which does the same for a shown font). ISO 32000-2 §7.3.10 makes the two
//! spellings one value:
//!
//! > Except where documented to the contrary, any object value may be a direct or an indirect
//! > reference; the semantics are equivalent.
//!
//! Nothing documents the contrary for an element of `/DescendantFonts` or an entry of a `/Font`
//! subdictionary, and Table 119 asks only that the array specify the `CIDFont` dictionary
//! (`doc/adr/2487`).

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::decision::Because;
use super::super::prepare::Spare;
use super::{FontsByValue, Substitutes};

/// Points every font dictionary that names a descriptor this conversion renamed, and that the
/// conversion left its own `/BaseFont`, at a copy of the descriptor as the producer wrote it —
/// the dictionaries that are objects, and those written directly inside another dictionary.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where no object number is spare for a copy.
pub(super) fn keep_their_own_descriptors(
    document: &Document,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<(), Because> {
    let renamed: BTreeSet<ObjectId> = substitutes
        .described
        .iter()
        .filter(|(_, gains)| gains.get("FontName").is_some())
        .map(|(descriptor, _)| *descriptor)
        .collect();
    if renamed.is_empty() {
        return Ok(());
    }
    let mut copies: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
    let mut inline: FontsByValue<ObjectId> = FontsByValue::new();
    for number in document.xref().object_numbers() {
        #[cfg(test)]
        crate::counted::one(crate::counted::Work::ObjectAsked);
        let font_at = document.defined_id(number);
        let font = document.get(font_at);
        collect_inline(&font, &renamed, 0, &mut inline);
        let Some(descriptor) = font
            .as_dict()
            .and_then(|font| font.get("FontDescriptor"))
            .and_then(Object::as_reference)
        else {
            continue;
        };
        if !renamed.contains(&descriptor) || the_conversion_names(substitutes, font_at) {
            continue;
        }
        let copy = if let Some(copy) = copies.get(&descriptor) {
            *copy
        } else {
            let at = copy_of(document, descriptor, spare, substitutes)?;
            copies.insert(descriptor, at);
            at
        };
        substitutes
            .described
            .entry(font_at)
            .or_default()
            .insert(Name::new(&b"FontDescriptor"[..]), Object::Reference(copy));
    }
    for (font, descriptor) in inline.iter() {
        if the_conversion_writes(substitutes, font) {
            continue;
        }
        let copy = if let Some(copy) = copies.get(descriptor) {
            *copy
        } else {
            let at = copy_of(document, *descriptor, spare, substitutes)?;
            copies.insert(*descriptor, at);
            at
        };
        let at = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(super::NO_SPARE_OBJECT))?;
        let mut written = font.clone();
        written.insert(Name::new(&b"FontDescriptor"[..]), Object::Reference(copy));
        substitutes.written.insert(at, Object::Dictionary(written));
        substitutes.direct.push(font.clone(), at);
    }
    Ok(())
}

/// How deep [`collect_inline`] descends into an object: past a page's or a form's `/Resources`
/// and its `/Font` with room to spare, and a bound on a hostile nesting of arrays, as the
/// rewriter's own search for a direct font is bounded.
const INLINE_DEPTH: usize = 32;

/// Every dictionary written directly inside `object`, at any depth, that names a descriptor of
/// `renamed` — the dictionary `object` is itself excluded, since the walk's caller meets it as an
/// object of its own — each once, with the descriptor it names.
fn collect_inline(
    object: &Object,
    renamed: &BTreeSet<ObjectId>,
    depth: usize,
    found: &mut FontsByValue<ObjectId>,
) {
    if depth > INLINE_DEPTH {
        return;
    }
    let held: Vec<&Object> = match object {
        Object::Dictionary(dict) => dict.iter().map(|(_, value)| value).collect(),
        Object::Stream(stream) => stream.dict.iter().map(|(_, value)| value).collect(),
        Object::Array(items) => items.iter().collect(),
        _ => return,
    };
    for value in held {
        if let Object::Dictionary(dict) = value
            && let Some(descriptor) = dict.get("FontDescriptor").and_then(Object::as_reference)
            && renamed.contains(&descriptor)
            && found.find(dict).is_none()
        {
            found.push(dict.clone(), descriptor);
        }
        collect_inline(value, renamed, depth.saturating_add(1), found);
    }
}

/// Whether the conversion already writes this directly-written font out as an object of its own:
/// a font it embedded into, whose entries it chose.
fn the_conversion_writes(substitutes: &Substitutes, font: &Dictionary) -> bool {
    substitutes.direct.find(font).is_some()
}

/// The producer's descriptor, written again as an object of its own, and where.
fn copy_of(
    document: &Document,
    descriptor: ObjectId,
    spare: &mut Spare,
    substitutes: &mut Substitutes,
) -> Result<ObjectId, Because> {
    let producers = document
        .get(descriptor)
        .as_dict()
        .cloned()
        .ok_or(Because::NotBuiltYet(super::DESCRIPTOR_NOT_A_DICTIONARY))?;
    let at = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(super::NO_SPARE_OBJECT))?;
    substitutes
        .written
        .insert(at, Object::Dictionary(producers));
    Ok(at)
}

/// Whether the conversion gives this font dictionary a `/BaseFont` or a descriptor of its own:
/// the fonts a route embedded into, whose names it chose.
fn the_conversion_names(substitutes: &Substitutes, font: ObjectId) -> bool {
    substitutes.described.get(&font).is_some_and(|gains| {
        gains.get("BaseFont").is_some() || gains.get("FontDescriptor").is_some()
    })
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
    use pdf_syntax::{Document, Limits};

    use super::super::super::prepare::Spare;
    use super::super::Substitutes;
    use super::keep_their_own_descriptors;
    use crate::counted::{Work, during};

    /// The descriptor every fixture's fonts name.
    const DESCRIPTOR: ObjectId = ObjectId::new(3, 0);

    /// A file of a catalog, an empty page tree, a descriptor and `more` objects, whose trailer
    /// states `/Size {size}`.
    fn stating_size(size: u32, more: &[String]) -> Document {
        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
            "<< /Type /FontDescriptor /FontName /Producers /Flags 32 >>".to_owned(),
        ];
        objects.extend(more.iter().cloned());
        let mut out = "%PDF-1.7\n".to_owned();
        let mut table = format!(
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for (index, object) in objects.iter().enumerate() {
            let _ = writeln!(table, "{:010} 00000 n ", out.len());
            let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
        }
        let at = out.len();
        let _ = write!(
            out,
            "{table}trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n"
        );
        Document::open_with_limits(out.into_bytes(), Limits::DEFAULT).expect("it opens")
    }

    /// The preparation after a route renamed [`DESCRIPTOR`].
    fn renamed() -> Substitutes {
        let mut gains = Dictionary::new();
        gains.insert(
            Name::new(&b"FontName"[..]),
            Object::Name(Name::new(&b"ABCDEF+Face"[..])),
        );
        let mut substitutes = Substitutes::default();
        substitutes.described.insert(DESCRIPTOR, gains);
        substitutes
    }

    /// ISO 32000-2 §7.5.5's Table 15 makes `/Size` one integer of the trailer, so a file of a few
    /// hundred bytes may state any; what the walk asks for is the objects the sections state.
    #[test]
    fn the_walk_asks_for_the_objects_the_file_holds_and_not_for_its_size() {
        let document = stating_size(
            60_000,
            &[
                "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /Producers \
               /FontDescriptor 3 0 R >>"
                    .to_owned(),
            ],
        );
        let mut substitutes = renamed();
        let mut spare = Spare { next: 60_000 };
        let (kept, asked) = during(Work::ObjectAsked, || {
            keep_their_own_descriptors(&document, &mut spare, &mut substitutes)
        });
        assert_eq!(kept, Ok(()));
        assert!(
            substitutes
                .described
                .get(&ObjectId::new(4, 0))
                .is_some_and(|gains| gains.get("FontDescriptor").is_some()),
            "Table 120: the font the conversion did not name is given the producer's descriptor"
        );
        assert_eq!(asked, 4, "one question an object");
    }

    /// Two thousand distinct fonts written directly in one resource dictionary, each naming the
    /// renamed descriptor: each is told from the others without a comparison with every one.
    #[test]
    fn direct_fonts_are_told_apart_without_comparing_each_with_all() {
        let fonts = (0..2_000).fold(String::new(), |mut fonts, number| {
            let _ = write!(
                fonts,
                "/F{number} << /Type /Font /Subtype /CIDFontType0 /BaseFont /P{number} \
                 /FontDescriptor 3 0 R >> "
            );
            fonts
        });
        let document = stating_size(5, &[format!("<< /Font << {fonts} >> >>")]);
        let mut substitutes = renamed();
        let mut spare = Spare { next: 5 };
        let (kept, compared) = during(Work::FontCompared, || {
            keep_their_own_descriptors(&document, &mut spare, &mut substitutes)
        });
        assert_eq!(kept, Ok(()));
        assert_eq!(substitutes.direct.iter().count(), 2_000);
        assert!(compared <= 4_000, "{compared} comparisons of 2000 fonts");
    }
}
