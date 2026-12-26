//! A page is found by whichever object leads to it, not only by the one its parent's `/Kids` names.
//!
//! ISO 32000-2 §7.3.10, NOTE:
//!
//! > Any object outside of an object stream (see 7.5.7, "Object streams") can consist solely of an
//! > object reference. PDF syntax thus permits chains of such objects.
//!
//! so `/Kids` may name a page by one object and a destination, a bead or a structure element by
//! another, and both name the one page. Everything that turns a page object into a page number is
//! asked here about each spelling, and the answer is the one §12.3.2.2 has: the page.

#![expect(
    clippy::expect_used,
    reason = "a fixture this file wrote that does not open must fail loudly"
)]

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::article::Articles;
use pdf_model::destination::Destination;
use pdf_model::outline::Outline;
use pdf_model::structure::{Child, Tree};
use pdf_syntax::{Document, Object, ObjectId};

const fn id(number: u32) -> ObjectId {
    ObjectId::new(number, 0)
}

/// Two pages, objects 3 and 4. `kid` is the object `/Kids` names the second by, and `named` the one
/// everything else does; objects 5 and 6 are references to page 4, and nothing more.
fn document(kid: u32, named: u32) -> Document {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R /StructTreeRoot 9 0 R /Threads [11 0 R] \
         /DPartRoot 13 0 R /Names << /Dests << /Names [(there) [N 0 R /Fit]] >> >> >>"
            .to_owned(),
        format!("<< /Type /Pages /Count 2 /Kids [3 0 R {kid} 0 R] >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Annots [16 0 R] >>".to_owned(),
        "4 0 R".to_owned(),
        "5 0 R".to_owned(),
        "<< /Type /Outlines /First 8 0 R /Last 8 0 R /Count 1 >>".to_owned(),
        "<< /Title (second) /Parent 7 0 R /Dest [N 0 R /Fit] >>".to_owned(),
        "<< /Type /StructTreeRoot /K 10 0 R >>".to_owned(),
        "<< /Type /StructElem /S /P /P 9 0 R /Pg N 0 R /K 0 >>".to_owned(),
        "<< /Type /Thread /F 12 0 R >>".to_owned(),
        "<< /Type /Bead /T 11 0 R /N 12 0 R /V 12 0 R /P N 0 R /R [0 0 9 9] >>".to_owned(),
        "<< /Type /DPartRoot /DPartRootNode 14 0 R >>".to_owned(),
        "<< /Type /DPart /Parent 13 0 R /Start N 0 R >>".to_owned(),
        "<< /S /GoToDp /Dp 14 0 R >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [0 0 9 9] /Dest [N 0 R /Fit] >>".to_owned(),
    ];
    let mut file = String::from("%PDF-2.0\n");
    for (index, object) in objects.iter().enumerate() {
        let object = object.replace("N 0 R /", &format!("{named} 0 R /"));
        let object = object.replace("/Start N", &format!("/Start {named}"));
        // Writing to a `String` cannot fail, here and below.
        let _ = write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        );
    }
    let _ = write!(file, "trailer\n<< /Root 1 0 R /Size 17 >>\n%%EOF\n");
    Document::open(file.into_bytes()).expect("the fixture opens")
}

/// Every spelling of the second page beside every other.
fn spellings() -> impl Iterator<Item = (u32, u32)> {
    [4, 5, 6]
        .into_iter()
        .flat_map(|kid| [4, 5, 6].map(|named| (kid, named)))
}

#[test]
fn a_destination_names_its_page_by_any_object_that_leads_to_it() {
    for (kid, named) in spellings() {
        let document = document(kid, named);
        let pages = Pages::new(&document);
        let said = format!("/Kids names {kid}, the destination {named}");
        assert_eq!(pages.len(), 2, "{said}");
        assert_eq!(pages.index_of(id(named)), Some(1), "{said}");

        let array = Object::Array(
            vec![
                Object::Reference(id(named)),
                Object::Name(pdf_syntax::Name::new(&b"Fit"[..])),
            ]
            .into(),
        );
        let indices = pages.indices();
        for object in [array, Object::String(b"there".to_vec().into())] {
            let destination = Destination::read(&document, &object).expect("a destination");
            assert_eq!(destination.page_index(&document, &pages), Some(1), "{said}");
            assert_eq!(
                destination.page_index_with(&document, &indices),
                Some(1),
                "{said}"
            );
        }
        // §12.3.2.3's: the page is the element's own `/Pg`.
        let element = Destination::read(
            &document,
            &Object::Array(
                vec![
                    Object::Reference(id(10)),
                    Object::Name(pdf_syntax::Name::new(&b"Fit"[..])),
                ]
                .into(),
            ),
        )
        .expect("a structure destination");
        assert_eq!(element.page_index(&document, &pages), Some(1), "{said}");

        let outline = Outline::read(&document, &pages);
        assert_eq!(outline.section_at(&document, &pages, 1), Some("second"));
        assert_eq!(outline.section_at(&document, &pages, 0), None, "{said}");

        let links = pdf_model::link::links(&document, &pages.get(1).expect("the second page"));
        assert_eq!(links.len(), 1, "{said}");
    }
}

#[test]
fn a_bead_a_document_part_and_an_element_are_on_the_page_they_name() {
    for (kid, named) in spellings() {
        let document = document(kid, named);
        let pages = Pages::new(&document);
        let said = format!("/Kids names {kid}, everything else {named}");
        let articles = Articles::read(&document);
        assert_eq!(articles.threads[0].beads[0].page_index(&pages), Some(1));
        let page = pages.get(1).and_then(|page| page.id).expect("an object");
        assert_eq!(articles.beads_on_page(&document, page).len(), 1, "{said}");
        let first = pages.get(0).and_then(|page| page.id).expect("an object");
        assert!(
            articles.beads_on_page(&document, first).is_empty(),
            "{said}"
        );

        let jump = pdf_model::action::DocumentPartJump { part: id(14) };
        assert_eq!(jump.page_in(&document, &pages), Some(1), "{said}");

        let tree = Tree::of(&document).expect("a structure tree");
        let on = |page| {
            tree.logical_order(&document, page)
                .items
                .into_iter()
                .filter(|child| matches!(child, Child::MarkedContent { .. }))
                .count()
        };
        assert_eq!(on(page), 1, "{said}");
        assert_eq!(on(first), 0, "{said}");
    }
}

/// The page objects a list of pages is made of are each there once, whatever objects name them.
#[test]
fn an_annotation_is_told_once_on_a_page_two_objects_name() {
    let document = document(5, 4);
    let pages = Pages::new(&document);
    let of_the_second: Vec<ObjectId> = pages
        .indices()
        .into_iter()
        .filter(|(_, index)| *index == 1)
        .map(|(page, _)| page)
        .collect();
    assert_eq!(of_the_second, [id(4), id(5)]);
}
