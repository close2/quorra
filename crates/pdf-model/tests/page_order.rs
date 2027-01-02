//! The pages of an open document deleted, moved, turned and duplicated, and what a save makes of it
//! (ISO 32000-2 §7.7.3, §12.3.3, §12.4.2; ADR 11675).
//!
//! Each expected order is the one the deeds say, worked out by hand, and every document is asked twice:
//! as it is open, and as the saved file is read by itself.
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a missing value is a failure, and the fixture's numbers are small"
)]

use std::fmt::Write as _;

use pdf_model::Pages;
use pdf_model::outline::Outline;
use pdf_model::page_label::PageLabels;
use pdf_model::page_order::{PageDeed, PageRefusal, PageSource};
use pdf_model::view::{Saving, ViewState};
use pdf_syntax::{Document, Object, ObjectId};

/// A file of `objects`, numbered from 1, the first its catalog.
fn file(objects: &[String]) -> Document {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index.saturating_add(1));
    }
    let table = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("the fixture opens")
}

/// Six pages in two nodes, each page as wide as its number in the file: 101 to 106. The first node
/// states a `/Rotate` and a `/CropBox` its pages take from it, and the second its pages' `/MediaBox`.
///
/// Page 1 has a link to page 3 and one to page 5, page 2 a note, and page 6 a field. The outline has an
/// item for page 2, one for page 3 with one for page 4 under it, and one for page 5.
fn document(catalog: &str) -> Document {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /Outlines 14 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 6 >>".to_owned(),
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R 7 0 R] /Count 3 /Rotate 90 \
         /CropBox [0 0 50 60] >>"
            .to_owned(),
        "<< /Type /Pages /Parent 2 0 R /Kids [8 0 R 9 0 R 10 0 R] /Count 3 \
         /MediaBox [0 0 300 400] >>"
            .to_owned(),
    ];
    for page in 1..=6 {
        let parent = if page <= 3 { 3 } else { 4 };
        let annots = match page {
            1 => "/Annots [11 0 R 12 0 R]",
            2 => "/Annots [13 0 R]",
            6 => "/Annots [20 0 R]",
            _ => "",
        };
        let sheet = if page <= 3 {
            format!("/MediaBox [0 0 {} 200]", page + 100)
        } else {
            format!("/CropBox [0 0 {} 200]", page + 100)
        };
        objects.push(format!(
            "<< /Type /Page /Parent {parent} 0 R {sheet} {annots} >>"
        ));
    }
    objects.extend(
        [
            "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [7 0 R /Fit] >>",
            "<< /Type /Annot /Subtype /Link /Rect [1 1 9 9] /Dest [9 0 R /Fit] >>",
            "<< /Type /Annot /Subtype /Text /P 6 0 R /Rect [1 1 9 9] /Contents (kept) >>",
            "<< /Type /Outlines /First 15 0 R /Last 18 0 R /Count 4 >>",
            "<< /Title (two) /Parent 14 0 R /Next 16 0 R /Dest [6 0 R /Fit] >>",
            "<< /Title (three) /Parent 14 0 R /Prev 15 0 R /Next 18 0 R /First 17 0 R \
             /Last 17 0 R /Count 1 /Dest [7 0 R /Fit] >>",
            "<< /Title (four) /Parent 16 0 R /Dest [8 0 R /Fit] >>",
            "<< /Title (five) /Parent 14 0 R /Prev 16 0 R /Dest [9 0 R /Fit] >>",
            "null",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /P 10 0 R /Rect [1 1 9 9] >>",
        ]
        .map(str::to_owned),
    );
    file(&objects)
}

/// What each page is, by its crop and what it is turned by: the number it had in the fixture.
fn shown(pages: &Pages<'_>) -> Vec<(u32, u16)> {
    let every = pages.every();
    assert_eq!(every.len(), pages.len());
    (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("a page stands at each place");
            let same = every[index].as_ref().expect("and is among them all");
            assert_eq!((page.id, page.rotate), (same.id, same.rotate));
            let id = page.id.expect("a page is an object");
            assert_eq!(
                pages.index_of(id),
                Some(index),
                "it is found where it stands"
            );
            assert_eq!(pages.indices().get(&id), Some(&index));
            let source = pages.source(index).expect("it is some page");
            assert_eq!(pages.place_of(source), Some(index));
            let width = if page.media_box[2] < 200.0 {
                // The first three: cropped by what their node states.
                assert_eq!(page.crop_box, [0.0, 0.0, 50.0, 60.0]);
                page.media_box[2]
            } else {
                assert_eq!(page.media_box, [0.0, 0.0, 300.0, 400.0]);
                page.crop_box[2]
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "the fixture's own small whole numbers"
            )]
            let number = width as u32 - 100;
            (number, page.rotate)
        })
        .collect()
}

/// The pages at `places`, by what stays with them.
fn at(view: &ViewState, document: &Document, places: &[usize]) -> Vec<PageSource> {
    let pages = view.pages_of(document);
    places
        .iter()
        .map(|place| pages.source(*place).expect("a page"))
        .collect()
}

/// Does `deed` to the pages at `places`.
fn act(view: &mut ViewState, document: &Document, places: &[usize], deed: PageDeed) {
    let pages = at(view, document, places);
    assert_eq!(view.do_to_pages(document, &pages, deed), Ok(true));
}

/// The saved file read by itself, after it is checked that it shows what is open: by an update, and by
/// a whole copy.
fn saved(view: &ViewState, document: &Document) -> Document {
    let standing = view.document_with_supplement(document);
    let document = standing.as_ref().unwrap_or(document);
    let open = shown(&view.pages_of(document));
    let update = view.save(document).expect("it is saved");
    let original = document.bytes().whole().expect("they are held").to_vec();
    assert!(update.bytes.starts_with(&original), "over the file's bytes");
    let update = Document::open(update.bytes).expect("the update opens");
    assert_eq!(shown(&Pages::new(&update)), open);
    assert_tree_is_sound(&update);
    let copy = view
        .save_with(
            document,
            Saving::FreshCopy {
                encryption: pdf_syntax::write::CopyEncryption::Removed,
                entropy: &mut pdf_syntax::SystemEntropy,
            },
        )
        .expect("it is copied");
    let copy = Document::open(copy.bytes).expect("the copy opens");
    assert_eq!(shown(&Pages::new(&copy)), open);
    assert_tree_is_sound(&copy);
    update
}

/// ISO 32000-2 Tables 30 and 31: each child names its parent, each `/Count` is the pages beneath, and no
/// node is empty.
fn assert_tree_is_sound(document: &Document) {
    fn under(document: &Document, node: ObjectId) -> i64 {
        let value = document.value_of(node);
        let dict = value.as_dict().expect("a dictionary");
        let Some(kids) = document.get_key(dict, "Kids").as_array().map(<[_]>::to_vec) else {
            return 1;
        };
        assert_ne!(kids.len(), 0);
        let pages = kids
            .iter()
            .map(|kid| {
                let kid = kid.as_reference().expect("a reference");
                let value = document.value_of(kid);
                let parent = value.as_dict().and_then(|kid| kid.get("Parent").cloned());
                assert_eq!(parent, Some(Object::Reference(node)));
                under(document, kid)
            })
            .sum();
        assert_eq!(document.integer_key(dict, "Count"), Some(pages));
        pages
    }
    let catalog = document.catalog().expect("a catalog");
    let root = catalog.get("Pages").and_then(Object::as_reference);
    under(document, root.expect("a tree"));
}

fn titles(outline: &Outline) -> Vec<(String, Vec<String>, bool)> {
    outline
        .items
        .iter()
        .map(|item| {
            (
                item.title.clone(),
                item.children.iter().map(|one| one.title.clone()).collect(),
                item.destination.is_some(),
            )
        })
        .collect()
}

#[test]
fn a_document_nobody_rearranged_is_the_files() {
    let document = document("");
    let view = ViewState::of(&document);
    assert!(!view.has_page_order());
    assert_eq!(
        shown(&view.pages_of(&document)),
        [(1, 90), (2, 90), (3, 90), (4, 0), (5, 0), (6, 0)]
    );
    assert!(view.save(&document).expect("it is saved").unchanged);
}

/// A page moved from under the node that turns it is turned still, and one moved under that node is
/// upright still: §7.7.3.4's values go with the page.
#[test]
fn a_moved_page_keeps_what_it_inherited() {
    let document = document("");
    let mut view = ViewState::of(&document);
    let before = at(&view, &document, &[1])[0];
    act(&mut view, &document, &[4], PageDeed::Before(Some(before)));
    act(&mut view, &document, &[0], PageDeed::Before(None));
    let wanted = [(5, 0), (2, 90), (3, 90), (4, 0), (6, 0), (1, 90)];
    assert_eq!(shown(&view.pages_of(&document)), wanted);
    saved(&view, &document);
}

/// Only the page that moved and the nodes it left and joined are written.
#[test]
fn one_page_moved_writes_one_page() {
    let document = document("");
    let mut view = ViewState::of(&document);
    let before = at(&view, &document, &[0])[0];
    act(&mut view, &document, &[2], PageDeed::Before(Some(before)));
    let (changed, _) = view.changed_objects(&document).expect("it can be written");
    let changed: Vec<u32> = changed.keys().map(|id| id.number).collect();
    assert_eq!(changed, [3, 7]);
}

#[test]
fn every_page_the_other_way_round() {
    let document = document("");
    let mut view = ViewState::of(&document);
    for place in 0..5 {
        let before = at(&view, &document, &[place])[0];
        act(&mut view, &document, &[5], PageDeed::Before(Some(before)));
    }
    let wanted = [(6, 0), (5, 0), (4, 0), (3, 90), (2, 90), (1, 90)];
    assert_eq!(shown(&view.pages_of(&document)), wanted);
    saved(&view, &document);
}

/// A page taken out is counted from where it led, the bookmark goes, the link stays, and the file has no
/// page there any more.
#[test]
fn pages_taken_out_are_gone_from_the_file() {
    let document = document("");
    let mut view = ViewState::of(&document);
    let pages = at(&view, &document, &[2, 4]);
    let led = view.leads_to(&document, &pages);
    assert_eq!((led.links, led.bookmarks), (2, 2));
    act(&mut view, &document, &[2, 4], PageDeed::Delete);
    let wanted = [(1, 90), (2, 90), (4, 0), (6, 0)];
    assert_eq!(shown(&view.pages_of(&document)), wanted);
    let saved = saved(&view, &document);
    for gone in [7, 9] {
        assert!(saved.get(ObjectId::new(gone, 0)).is_null());
    }
    let outline = Outline::read(&saved, &Pages::new(&saved));
    assert_eq!(
        titles(&outline),
        [
            ("two".to_owned(), vec![], true),
            // A heading with one under it that stays.
            ("three".to_owned(), vec!["four".to_owned()], false),
        ]
    );
    assert_eq!(outline.stated_count, Some(3));
    let links = saved.value_of(ObjectId::new(5, 0));
    let links = links.as_dict().and_then(|page| page.get("Annots").cloned());
    assert_eq!(
        links.and_then(|all| all.as_array().map(<[_]>::len)),
        Some(2)
    );
}

/// What was done to the marks of a page goes with the page: nothing of it is missed by the save.
#[test]
fn marks_changed_on_a_page_taken_out_go_with_it() {
    let document = document("");
    let note = ObjectId::new(13, 0);
    let mut moved = ViewState::of(&document);
    moved
        .move_annotation(&document, note, [20.0, 20.0])
        .expect("the note is on the page");
    let mut removed = ViewState::of(&document);
    removed
        .remove_annotation(&document, note)
        .expect("the note is on the page");
    for mut view in [moved, removed] {
        act(&mut view, &document, &[1], PageDeed::Delete);
        let saved = saved(&view, &document);
        assert!(saved.get(ObjectId::new(6, 0)).is_null());
    }
}

/// A node whose pages have all gone goes too, and what was put on a page taken out is not in the file.
#[test]
fn a_node_left_empty_goes() {
    let document = document("");
    let mut view = ViewState::of(&document);
    view.add_note(
        &document,
        ObjectId::new(8, 0),
        [5.0, 5.0],
        "of the page taken out",
    );
    view.add_note(
        &document,
        ObjectId::new(5, 0),
        [5.0, 5.0],
        "of one that stays",
    );
    act(&mut view, &document, &[3, 4, 5], PageDeed::Delete);
    let saved = saved(&view, &document);
    assert!(saved.get(ObjectId::new(4, 0)).is_null());
    let said: Vec<String> = saved
        .xref()
        .object_numbers()
        .filter_map(|number| {
            let object = saved.get(ObjectId::new(number, 0));
            match object.as_dict()?.get("Contents")? {
                Object::String(bytes) => Some(pdf_syntax::text_string(bytes)),
                _ => None,
            }
        })
        .collect();
    assert!(said.contains(&"of one that stays".to_owned()), "{said:?}");
    assert!(!said.contains(&"of the page taken out".to_owned()));
}

/// Table 31's `/Rotate` is the sum of what the file states and the turns.
#[test]
fn turned_pages_say_so() {
    let document = document("");
    let mut view = ViewState::of(&document);
    act(&mut view, &document, &[0, 5], PageDeed::Turn(1));
    act(&mut view, &document, &[0], PageDeed::Turn(3));
    act(&mut view, &document, &[1], PageDeed::Turn(3));
    let wanted = [(1, 90), (2, 0), (3, 90), (4, 0), (5, 0), (6, 90)];
    assert_eq!(shown(&view.pages_of(&document)), wanted);
    saved(&view, &document);
}

/// A duplicate has the annotations of its original as objects of its own, those a person added among
/// them, and what is done to one is not done to the other.
#[test]
fn a_duplicate_is_a_page_of_its_own() {
    let document = document("");
    let mut view = ViewState::of(&document);
    view.add_note(&document, ObjectId::new(6, 0), [5.0, 5.0], "added");
    act(&mut view, &document, &[1], PageDeed::Duplicate);
    let standing = view
        .document_with_supplement(&document)
        .expect("there are new objects");
    let wanted = [(1, 90), (2, 90), (2, 90), (3, 90), (4, 0), (5, 0), (6, 0)];
    assert_eq!(shown(&view.pages_of(&standing)), wanted);
    let copy = view.pages_of(&standing).get(2).expect("the duplicate");
    let id = copy.id.expect("an object");
    view.add_note(&standing, id, [15.0, 15.0], "on the duplicate");
    let notes = |document: &Document, page: &pdf_model::Page| -> Vec<(ObjectId, String)> {
        let listed = document.get_key(&page.dict, "Annots");
        listed
            .as_array()
            .expect("annotations")
            .iter()
            .filter_map(|entry| {
                let note = entry.as_reference().expect("an object");
                let value = document.value_of(note);
                let dict = value.as_dict().expect("a dictionary");
                assert_eq!(dict.get("P"), page.id.map(Object::Reference).as_ref());
                match dict.get("Contents")? {
                    Object::String(bytes) => Some((note, pdf_syntax::text_string(bytes))),
                    other => panic!("{other:?}"),
                }
            })
            .collect()
    };
    let saved = saved(&view, &document);
    let pages = Pages::new(&saved);
    let original = notes(&saved, &pages.get(1).expect("the original"));
    let duplicate = notes(&saved, &pages.get(2).expect("the duplicate"));
    let text = |notes: &[(ObjectId, String)]| -> Vec<String> {
        notes.iter().map(|(_, text)| text.clone()).collect()
    };
    assert_eq!(text(&original), ["kept", "added"]);
    assert_eq!(text(&duplicate), ["kept", "added", "on the duplicate"]);
    assert!(
        original
            .iter()
            .all(|(id, _)| duplicate.iter().all(|(other, _)| other != id))
    );
}

/// A duplicate taken out again leaves nothing behind.
/// Pages copied to a place stand there together, and the ones they are of stay.
#[test]
fn copies_stand_where_they_are_put() {
    for (before, wanted) in [
        (Some(0), vec![2, 4, 1, 2, 3, 4, 5, 6]),
        (Some(1), vec![1, 2, 4, 2, 3, 4, 5, 6]),
        (Some(4), vec![1, 2, 3, 4, 2, 4, 5, 6]),
        (None, vec![1, 2, 3, 4, 5, 6, 2, 4]),
    ] {
        let document = document("");
        let mut view = ViewState::of(&document);
        let before = before.map(|place: usize| at(&view, &document, &[place])[0]);
        act(&mut view, &document, &[1, 3], PageDeed::CopyBefore(before));
        let standing = view
            .document_with_supplement(&document)
            .expect("there are new objects");
        let pages: Vec<u32> = shown(&view.pages_of(&standing))
            .iter()
            .map(|(page, _)| *page)
            .collect();
        assert_eq!(pages, wanted);
        saved(&view, &document);
    }
}

#[test]
fn a_duplicate_taken_out_is_nowhere() {
    let document = document("");
    let mut view = ViewState::of(&document);
    act(&mut view, &document, &[1], PageDeed::Duplicate);
    act(&mut view, &document, &[2], PageDeed::Delete);
    act(&mut view, &document, &[0], PageDeed::Turn(1));
    let saved = saved(&view, &document);
    assert!(saved.get(ObjectId::new(21, 0)).is_null());
    assert!(saved.get(ObjectId::new(22, 0)).is_null());
}

#[test]
fn what_cannot_be_done_is_refused() {
    let plain = document("");
    let mut view = ViewState::of(&plain);
    let every = at(&view, &plain, &[0, 1, 2, 3, 4, 5]);
    assert_eq!(
        view.do_to_pages(&plain, &every, PageDeed::Delete),
        Err(PageRefusal::TheLastPage)
    );
    assert_eq!(
        view.do_to_pages(&plain, &every[5..], PageDeed::Duplicate),
        Err(PageRefusal::HoldsFields(5))
    );
    assert_eq!(
        view.do_to_pages(&plain, &every[..1], PageDeed::Before(Some(every[0]))),
        Ok(false)
    );
    assert!(!view.has_page_order());
    let parts = document("/DPartRoot 19 0 R");
    let mut view = ViewState::of(&parts);
    let first = at(&view, &parts, &[0]);
    assert_eq!(
        view.do_to_pages(&parts, &first, PageDeed::Delete),
        Err(PageRefusal::DocumentParts)
    );
    assert_eq!(
        view.do_to_pages(&parts, &first, PageDeed::Turn(1)),
        Ok(true)
    );
}

/// Labels that only count go on counting; any other stays with its page.
#[test]
fn labels_stay_with_their_pages_unless_they_count() {
    let spelled = |labels: &PageLabels, pages: usize| -> Vec<Option<String>> {
        (0..pages).map(|index| labels.label(index)).collect()
    };
    for (stated, wanted) in [
        ("", vec![None; 5]),
        (
            "/PageLabels << /Nums [0 << /S /D >>] >>",
            ["1", "2", "3", "4", "5"]
                .map(|one| Some(one.to_owned()))
                .to_vec(),
        ),
        (
            "/PageLabels << /Nums [0 << /S /r >> 2 << /S /D /St 7 >> 5 << /P (A) >>] >>",
            ["ii", "7", "8", "A", "9"]
                .map(|one| Some(one.to_owned()))
                .to_vec(),
        ),
    ] {
        let document = document(stated);
        let mut view = ViewState::of(&document);
        act(&mut view, &document, &[0], PageDeed::Delete);
        act(&mut view, &document, &[3], PageDeed::Before(None));
        let file = PageLabels::read(&document);
        let open = view.labels_in_order(&file).unwrap_or(file);
        assert_eq!(spelled(&open, 5), wanted);
        let saved = saved(&view, &document);
        assert_eq!(spelled(&PageLabels::read(&saved), 5), wanted);
    }
}

/// A tree whose counts are wrong is written anew, with every page under its root and each as it was.
#[test]
fn a_tree_that_miscounts_is_written_flat() {
    let document = file(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /Rotate 180 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 101 9] /CropBox [0 0 50 60] >>".to_owned(),
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R] /Count 7 /Rotate 90 \
         /MediaBox [0 0 102 99] /CropBox [0 0 50 60] >>"
            .to_owned(),
        "<< /Type /Page /Parent 4 0 R >>".to_owned(),
    ]);
    let mut view = ViewState::of(&document);
    act(&mut view, &document, &[0], PageDeed::Before(None));
    let open: Vec<u16> = view
        .pages_of(&document)
        .every()
        .into_iter()
        .map(|page| page.expect("a page").rotate)
        .collect();
    let bytes = view.save(&document).expect("it is saved").bytes;
    let saved = Document::open(bytes).expect("it opens");
    assert_tree_is_sound(&saved);
    let pages = Pages::new(&saved);
    assert_eq!((pages.len(), open), (2, vec![90, 180]));
    let rotate = |index: usize| pages.get(index).expect("a page").rotate;
    assert_eq!((rotate(0), rotate(1)), (90, 180));
}
