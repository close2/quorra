//! Every page of a document as its picture, each on a page of a file that holds nothing else.
//!
//! A page photographed inside its document (the module above) keeps the document: its page object,
//! its annotations, its outline. This one keeps none of it, because it is asked for where the
//! document itself cannot be written again (`super::super::super::as_pictures`, ADR 11577). So the
//! picture is drawn with every annotation the window draws, and the page is a new one: as large as
//! the window shows it, upright, with its origin at the lower left corner. A picture's place is
//! then its place in the display list, and so is that of the text under it.

use std::collections::{BTreeMap, BTreeSet};

use pdf_model::Pages;
use pdf_render::Transform;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::super::decision::Because;
use super::super::super::prepare::Spare;
use super::super::Substitutes;
use super::kept::Asked;
use super::{
    Gate, NO_SPARE_OBJECT, PhotographedPage, Seen, admitted, by_font_name, fixed_groups, kept,
    photographed_page, srgb_profile, text_layer, text_under, what_the_document_states, written,
};

/// What a document drawn as pictures comes to.
#[derive(Debug, Default)]
pub(in super::super::super) struct EveryPage {
    /// The new pages, in order.
    pub(in super::super::super) kids: Vec<ObjectId>,
    /// Every object of the new file but its catalog and its page tree.
    pub(in super::super::super) written: BTreeMap<ObjectId, Object>,
    /// What each picture is, and what it does not show.
    pub(in super::super::super) pages: Vec<PhotographedPage>,
    /// How many places of the source's page tree hold no page this reader reads.
    pub(in super::super::super) absent: usize,
}

/// Draws every page of `source` for a file whose objects `file` numbers, each page naming `parent`.
///
/// # Errors
///
/// The gate's sentence for a page it does not photograph; [`NOTHING_DRAWN`] where no page has a mark
/// and something of one could not be drawn.
pub(in super::super::super) fn every_page(
    source: &Document,
    gate: Gate<'_>,
    (file, spare, parent): (&Document, &mut Spare, ObjectId),
) -> Result<EveryPage, Because> {
    let stated = what_the_document_states(source, gate)?;
    let mut fonts = text_layer::Fonts::default();
    let mut out = EveryPage::default();
    let mut seen = Vec::new();
    let mut marked = false;
    for (index, page) in Pages::new(source).every().into_iter().enumerate() {
        let Some(page) = page else {
            out.absent = out.absent.saturating_add(1);
            continue;
        };
        let (read, ledger) = pdf_model::content::interpret_ledgered(source, &page);
        let missing = admitted((&read, &ledger), &[], &[], gate)?;
        marked |= !read.display_list.commands().is_empty();
        // The new page's user space is the display list's own.
        let into_user = Transform::IDENTITY;
        let (text, unknown) =
            text_under(file, gate, (&read, &ledger), into_user, (spare, &mut fonts))?;
        let mut record = photographed_page(index, &read.text, (&[], None), &[], (&text, &missing));
        record.anywhere = true;
        record.unknown_characters = unknown;
        record.unnamed_in = by_font_name(source, &text.unnamed_in);
        record.counted_in = by_font_name(source, &text.counted_in);
        record.text_unread = ledger.text_unread();
        record.optional_content = stated
            .layered
            .then(|| fixed_groups(source, &page, Some(&page), stated.configuration.as_ref()));
        let key = kept::Key {
            page: index,
            annotations: (0..pdf_model::page_annots(source, &page.dict)
                .as_array()
                .map_or(0, <[Object]>::len))
                .collect(),
            redrawn: BTreeSet::new(),
        };
        let id = spare
            .take(file)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        seen.push(Seen {
            id,
            content: page,
            key,
            along: BTreeSet::new(),
            size: read.display_list.page_size,
            into_user,
            text,
            record,
        });
    }
    let blank = !marked && seen.iter().any(|page| !page.record.missing.is_empty());
    if blank || seen.is_empty() {
        return Err(Because::NotBuiltYet(NOTHING_DRAWN));
    }
    let asked: Vec<Asked<'_>> = seen
        .iter()
        .map(|page| Asked {
            key: page.key.clone(),
            size: page.size,
            list: Box::new(|| {
                pdf_model::content::interpret_ledgered(source, &page.content)
                    .0
                    .display_list
            }),
        })
        .collect();
    let drawn = gate.pictures.of(&asked)?;
    drop(asked);
    let mut substitutes = Substitutes::default();
    let mut icc = None;
    for (page, picture) in seen.into_iter().zip(&drawn) {
        let colours = srgb_profile(file, spare, &mut substitutes, &mut icc)?;
        let photograph = written(file, (&page, picture), colours, spare, &mut substitutes)?;
        let dict = page_showing(parent, page.size, photograph);
        out.written.insert(page.id, Object::Dictionary(dict));
        out.kids.push(page.id);
        out.pages.push(PhotographedPage {
            dots_per_inch: picture.resolution.dots_per_inch(),
            width: picture.width,
            height: picture.height,
            bytes: picture.bytes,
            parts: picture.parts.len(),
            ..page.record
        });
    }
    out.written.append(&mut substitutes.written);
    out.written.extend(fonts.written(file, spare)?);
    Ok(out)
}

/// A page of `size` under `parent`, showing `photograph`.
fn page_showing(
    parent: ObjectId,
    size: pdf_render::Size,
    photograph: super::Photograph,
) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Page"[..])),
    );
    dict.insert(Name::new(&b"Parent"[..]), Object::Reference(parent));
    dict.insert(
        Name::new(&b"MediaBox"[..]),
        Object::Array(
            [0.0, 0.0, size.width, size.height]
                .map(|side| Object::Real(f64::from(side)))
                .to_vec()
                .into(),
        ),
    );
    dict.insert(
        Name::new(&b"Contents"[..]),
        Object::Reference(photograph.contents),
    );
    dict.insert(
        Name::new(&b"Resources"[..]),
        Object::Dictionary(photograph.resources),
    );
    dict
}

/// Why a document none of whose pages could be drawn is not kept as pictures: they would be blank,
/// and an archive of blank pages says of the document what is not so.
const NOTHING_DRAWN: &str = "this viewer draws no mark of any page of the document, so there is no \
     picture of it to keep";
