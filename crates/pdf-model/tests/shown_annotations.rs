//! Every reader of a page's annotations reads the page as a viewing session shows it — tab order,
//! a link's activation, retrieval and §14.7.5.3's object references — and a resize keeps its
//! appearance stream (ADRs 8165, 8166).
//!
//! Every expected value is a clause's: §12.5.1's `R` order for the tab key, Table 176's region for a
//! link, Table 166's `/Rect`, Tables 179 and 180's `/QuadPoints` and `/RD` for where a resize puts
//! an annotation, §12.5.5's Algorithm 8.1 for the appearance kept, and Table 358 and §14.7.5.4 for
//! what the structure tree says once an annotation it names is deleted.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use pdf_model::view::{RearrangeRefusal, ViewState};
use pdf_syntax::object::ObjectId;
use pdf_syntax::{Document, Object};

const fn id(number: u32) -> ObjectId {
    ObjectId {
        number,
        generation: 0,
    }
}

const PAGE: ObjectId = id(3);
/// A link at the top of the page, the content of structure element 21 by an object reference.
const LINK: ObjectId = id(4);
/// A square with Table 180's `/RD` and its own appearance stream, object 7; the only content of
/// structure element 22.
const SQUARE: ObjectId = id(5);
/// A highlight at the bottom, with `/QuadPoints`.
const HIGHLIGHT: ObjectId = id(6);
const SQUARE_APPEARANCE: ObjectId = id(7);
const LINK_ELEMENT: ObjectId = id(9);
const SQUARE_ELEMENT: ObjectId = id(10);
/// In [`unkeyed_fixture`], the element whose `/K` names the highlight.
const HIGHLIGHT_ELEMENT: ObjectId = id(12);
/// The structure tree root.
const STRUCTURE_ROOT: ObjectId = id(8);
/// The section [`unkeyed_fixture`] adds, which holds the highlight's element.
const SECTION: ObjectId = id(11);

/// One tagged page whose `/Tabs /R` orders its three annotations by row, topmost first.
fn fixture() -> Vec<u8> {
    assembled(
        "1 0 obj << /Type /Catalog /Pages 2 0 R /StructTreeRoot 8 0 R \
         /MarkInfo << /Marked true >> >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Tabs /R \
         /Annots [4 0 R 5 0 R 6 0 R] >> endobj\n\
         4 0 obj << /Type /Annot /Subtype /Link /Rect [50 300 150 320] /StructParent 0 \
         /Dest [3 0 R /Fit] >> endobj\n\
         5 0 obj << /Type /Annot /Subtype /Square /Rect [100 100 200 150] /RD [2 4 2 4] \
         /StructParent 1 /AP << /N 7 0 R >> >> endobj\n\
         6 0 obj << /Type /Annot /Subtype /Highlight /Rect [60 20 160 40] \
         /QuadPoints [60 40 160 40 60 20 160 20] >> endobj\n\
         7 0 obj << /Type /XObject /Subtype /Form /BBox [0 0 100 50] /Length 0 >> stream\n\
         \nendstream\nendobj\n\
         8 0 obj << /Type /StructTreeRoot /K [9 0 R 10 0 R] \
         /ParentTree << /Nums [0 9 0 R 1 10 0 R] >> /ParentTreeNextKey 2 >> endobj\n\
         9 0 obj << /Type /StructElem /S /Link /P 8 0 R /Pg 3 0 R \
         /K [<< /Type /OBJR /Obj 4 0 R >>] >> endobj\n\
         10 0 obj << /Type /StructElem /S /Annot /P 8 0 R /Pg 3 0 R \
         /K << /Type /OBJR /Obj 5 0 R >> >> endobj\n",
    )
}

/// A fixture with §7.5.4's cross-reference table written, which §7.5.6's update is defined
/// against. Objects are numbered from 1 in the order written.
fn assembled(objects: &str) -> Vec<u8> {
    use std::fmt::Write as _;

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects.split_inclusive("endobj\n") {
        if !object.contains(" 0 obj") {
            continue;
        }
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

fn opened() -> (Document, ViewState) {
    let document = Document::open(fixture()).expect("the fixture opens");
    let view = ViewState::of(&document);
    (document, view)
}

fn page(document: &Document) -> pdf_model::Page {
    pdf_model::Pages::new(document).get(0).expect("page one")
}

fn tab_order(document: &Document, view: &ViewState) -> Vec<ObjectId> {
    pdf_model::tab_order::order(document, view, &page(document), PAGE)
}

fn link_at(document: &Document, view: &ViewState, x: f32, y: f32) -> Option<ObjectId> {
    pdf_model::view::link_at(document, &page(document), view, x, y).and_then(|link| link.id)
}

fn numbers(document: &Document, dict: &pdf_syntax::Dictionary, key: &str) -> Vec<f64> {
    document
        .get_key(dict, key)
        .as_array()
        .map_or_default(|entries| entries.iter().filter_map(Object::as_number).collect())
}

fn saved(document: &Document, view: &ViewState) -> Document {
    saved_over(&fixture(), document, view).0
}

/// The save of `view` over the document opened from `original`, read back, and what it said.
fn saved_over(
    original: &[u8],
    document: &Document,
    view: &ViewState,
) -> (Document, pdf_model::view::Written) {
    let mut written = view.save(document).expect("it can be written");
    let out = std::mem::take(&mut written.bytes);
    assert!(
        out.starts_with(original),
        "§7.5.6 appends: the producer's bytes are untouched underneath"
    );
    (
        Document::open(out).expect("what was written can be read"),
        written,
    )
}

/// The fixture with the highlight, which states no `/StructParent`, named by an object reference
/// two levels below the root: in element 12, inside section 11, beside a marked-content sequence.
/// With `inline`, the section also holds an element written inline in its `/K`, whose own `/K`
/// names the highlight again: a reference held in section 11's bytes.
fn unkeyed_fixture(inline: bool) -> Vec<u8> {
    let fixture = String::from_utf8(fixture()).expect("the fixture is text");
    let body_end = fixture.find("xref\n").expect("the fixture has a table");
    let inline_kid = if inline {
        " << /Type /StructElem /S /Span /P 11 0 R /K [<< /Type /OBJR /Obj 6 0 R >>] >>"
    } else {
        ""
    };
    let objects = fixture
        .get("%PDF-1.7\n".len()..body_end)
        .expect("the objects")
        .replace("/K [9 0 R 10 0 R]", "/K [9 0 R 10 0 R 11 0 R]")
        + &format!(
            "11 0 obj << /Type /StructElem /S /Sect /P 8 0 R /K [12 0 R{inline_kid}] >> endobj\n\
             12 0 obj << /Type /StructElem /S /Annot /P 11 0 R /Pg 3 0 R \
             /K [<< /Type /OBJR /Obj 6 0 R >> 0] >> endobj\n"
        );
    assembled(&objects)
}

/// §12.5.1's `R`: "rows running horizontally across the page", the topmost first. A highlight moved
/// to the top of the page is visited first, and a deleted square is not visited at all.
#[test]
fn the_tab_order_visits_the_page_as_shown() {
    let (document, mut view) = opened();
    assert_eq!(tab_order(&document, &view), [LINK, SQUARE, HIGHLIGHT]);
    view.move_annotation(&document, HIGHLIGHT, [0.0, 340.0])
        .expect("a highlight moves");
    assert_eq!(tab_order(&document, &view), [HIGHLIGHT, LINK, SQUARE]);
    view.remove_annotation(&document, SQUARE)
        .expect("a square is deleted");
    assert_eq!(tab_order(&document, &view), [HIGHLIGHT, LINK]);
}

/// Table 176's region is the link's `/Rect` where it states no `/QuadPoints`: after a move the old
/// place activates nothing and the new one activates the link, and a deleted link is followed
/// nowhere.
#[test]
fn a_link_is_activated_where_it_is_shown_and_not_once_deleted() {
    let (document, mut view) = opened();
    assert_eq!(link_at(&document, &view, 100.0, 310.0), Some(LINK));
    view.move_annotation(&document, LINK, [0.0, -100.0])
        .expect("a link moves");
    assert_eq!(link_at(&document, &view, 100.0, 310.0), None);
    assert_eq!(link_at(&document, &view, 100.0, 210.0), Some(LINK));
    view.remove_annotation(&document, LINK)
        .expect("a link is deleted");
    assert_eq!(link_at(&document, &view, 100.0, 210.0), None);
}

/// Retrieval in a session reads what the session shows: the moved highlight's `/QuadPoints` where
/// it now is, which is what `text_under` reads the words under, and no deleted square.
#[test]
fn retrieval_reads_the_annotations_as_shown() {
    let (document, mut view) = opened();
    view.move_annotation(&document, HIGHLIGHT, [10.0, 5.0])
        .expect("a highlight moves");
    view.remove_annotation(&document, SQUARE)
        .expect("a square is deleted");
    let shown = pdf_model::retrieval::shown_annotations(&document, &view, &page(&document));
    assert_eq!(shown.len(), 2, "the link and the highlight");
    let highlight = shown
        .iter()
        .find(|dict| {
            document
                .get_key(dict, "Subtype")
                .as_name()
                .map(|n| n.as_bytes().to_vec())
                == Some(b"Highlight".to_vec())
        })
        .expect("the highlight is shown");
    assert_eq!(
        numbers(&document, highlight, "QuadPoints"),
        [70.0, 45.0, 170.0, 45.0, 70.0, 25.0, 170.0, 25.0]
    );
    // The file's own answer is unchanged: it holds a document and no session.
    assert_eq!(
        pdf_model::retrieval::annotations(&document, &page(&document)).len(),
        3
    );
}

/// §14.7.5.3's object reference places its element where the annotation is shown, and names no
/// place for one deleted.
#[test]
fn an_object_reference_is_placed_where_its_annotation_is_shown() {
    let (document, mut view) = opened();
    view.move_annotation(&document, LINK, [5.0, -10.0])
        .expect("a link moves");
    view.remove_annotation(&document, SQUARE)
        .expect("a square is deleted");
    let places =
        pdf_model::structure::shown_annotation_rectangles(&document, &view, &page(&document));
    assert_eq!(places.get(&LINK), Some(&[55.0, 290.0, 155.0, 310.0]));
    assert_eq!(places.get(&SQUARE), None);
}

/// Table 358 makes `/Obj` required and an indirect reference; a deletion takes the reference out of
/// the element §14.7.5.4's parent tree names under the annotation's `/StructParent`, so the saved
/// tree names no freed object. The element keeps its other content, and one left with none states
/// no `/K` (ADR 8165).
#[test]
fn a_deleted_annotations_object_reference_leaves_the_structure_tree_on_save() {
    let (document, mut view) = opened();
    view.remove_annotation(&document, SQUARE)
        .expect("a square is deleted");
    let reopened = saved(&document, &view);
    let element = reopened.get(SQUARE_ELEMENT);
    let element = element.as_dict().expect("the element is still there");
    assert!(
        element.get("K").is_none(),
        "the element held only the reference, and states no /K now"
    );
    let link = reopened.get(LINK_ELEMENT);
    let link = link.as_dict().expect("the link's element");
    let kids = reopened.get_key(link, "K");
    let kids = kids.as_array().expect("its /K is as it was");
    assert_eq!(kids.len(), 1, "the link's own reference stays");
    assert!(
        reopened.get(SQUARE).as_dict().is_none(),
        "the square is free in the update"
    );
}

/// An annotation stating no `/StructParent` is found by the element's own `/K`, which §14.7.5.3
/// has identify it: the highlight's reference two levels down is taken out on save, and the
/// marked-content sequence beside it stays (Table 358, ADR 8245).
#[test]
fn a_deleted_annotation_without_a_key_is_found_in_the_tree() {
    let original = unkeyed_fixture(false);
    let document = Document::open(original.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.remove_annotation(&document, HIGHLIGHT)
        .expect("a highlight is deleted");
    let (reopened, written) = saved_over(&original, &document, &view);
    assert_eq!(
        written.structure_unsearched,
        Vec::<ObjectId>::new(),
        "every element was searched"
    );
    let element = reopened.get(HIGHLIGHT_ELEMENT);
    let element = element.as_dict().expect("the element is still there");
    let kids = reopened.get_key(element, "K");
    let kids = kids.as_array().expect("its /K is an array");
    assert_eq!(
        kids.iter().map(Object::as_integer).collect::<Vec<_>>(),
        [Some(0)],
        "the reference is gone and the sequence stays"
    );
    let square = reopened.get(SQUARE_ELEMENT);
    let square = square.as_dict().expect("the square's element");
    assert!(
        square.get("K").is_some(),
        "an element naming no deleted annotation is as it was"
    );
}

/// An element written inline in its parent's `/K` is a direct object in the parent's bytes
/// (§7.3.10), so the reference it holds is taken out by writing the section again in the same
/// §7.5.6 update: the inline element keeps its place and its `/S`, and states no `/K` once its only
/// content item is gone (Table 355 makes `/K` optional; ADRs 8165, 8325). Nothing is reported.
#[test]
fn a_reference_held_by_an_inline_element_is_taken_out() {
    let original = unkeyed_fixture(true);
    let document = Document::open(original.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.remove_annotation(&document, HIGHLIGHT)
        .expect("a highlight is deleted");
    let (reopened, written) = saved_over(&original, &document, &view);
    assert_eq!(
        written.structure_unsearched,
        Vec::<ObjectId>::new(),
        "the inline element was entered"
    );
    let element = reopened.get(HIGHLIGHT_ELEMENT);
    let element = element.as_dict().expect("the element is still there");
    let kids = reopened.get_key(element, "K");
    assert_eq!(
        kids.as_array().map(<[Object]>::len),
        Some(1),
        "the numbered element loses its reference as before"
    );
    let section = reopened.get(SECTION);
    let section = section.as_dict().expect("the section is still there");
    let kids = reopened.get_key(section, "K");
    let kids = kids.as_array().expect("the section's /K is an array");
    assert_eq!(kids.len(), 2, "both of the section's children stay");
    assert_eq!(
        kids.first().and_then(Object::as_reference),
        Some(HIGHLIGHT_ELEMENT),
        "the numbered child is still named by reference"
    );
    let inline = kids
        .get(1)
        .and_then(Object::as_dict)
        .expect("the inline element stays inline");
    assert_eq!(
        inline
            .get("S")
            .and_then(Object::as_name)
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Span".to_vec()),
        "the producer's entries are kept"
    );
    assert!(
        inline.get("K").is_none(),
        "the inline element held only the reference, and states no /K now"
    );
}

/// The same edit where no numbered element is above the inline one: the root's own `/K` holds an
/// element written inline, so the root is the object written again (Table 354's `/K`, ADR 8325).
#[test]
fn a_reference_held_inline_in_the_root_is_taken_out() {
    let fixture = String::from_utf8(unkeyed_fixture(false)).expect("the fixture is text");
    let body_end = fixture.find("xref\n").expect("the fixture has a table");
    let objects = fixture
        .get("%PDF-1.7\n".len()..body_end)
        .expect("the objects")
        .replace(
            "/K [9 0 R 10 0 R 11 0 R]",
            "/K [9 0 R 10 0 R 11 0 R << /S /Figure /K << /Type /OBJR /Obj 6 0 R >> >>]",
        );
    let original = assembled(&objects);
    let document = Document::open(original.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.remove_annotation(&document, HIGHLIGHT)
        .expect("a highlight is deleted");
    let (reopened, written) = saved_over(&original, &document, &view);
    assert_eq!(written.structure_unsearched, Vec::<ObjectId>::new());
    let root = reopened.get(STRUCTURE_ROOT);
    let root = root.as_dict().expect("the root is still there");
    let kids = reopened.get_key(root, "K");
    let kids = kids.as_array().expect("the root's /K is an array");
    assert_eq!(kids.len(), 4, "every child of the root stays");
    let figure = kids
        .get(3)
        .and_then(Object::as_dict)
        .expect("the inline figure");
    assert!(figure.get("K").is_none(), "its reference is gone");
}

/// A resize keeps Table 168's `/W` and dash array and Table 166's `/Border`: each is a length "in
/// points" or "in default user space units", the unit `/Rect` is stated in, and not a share of the
/// rectangle a resize maps (ADR 8246).
#[test]
fn a_resize_keeps_the_stated_border() {
    let original = assembled(
        &String::from_utf8(fixture())
            .expect("the fixture is text")
            .replace(
                "/RD [2 4 2 4]",
                "/RD [2 4 2 4] /BS << /W 3 /D [3 2] >> /Border [4 4 2]",
            )
            .split_once("xref\n")
            .expect("the fixture has a table")
            .0
            .replace("%PDF-1.7\n", ""),
    );
    let document = Document::open(original.clone()).expect("the fixture opens");
    let mut view = ViewState::of(&document);
    view.resize_annotation(&document, SQUARE, [100.0, 100.0, 400.0, 300.0])
        .expect("a square is resized");
    let (reopened, _) = saved_over(&original, &document, &view);
    let square = reopened.get(SQUARE);
    let square = square.as_dict().expect("the square");
    assert_eq!(
        numbers(&reopened, square, "Rect"),
        [100.0, 100.0, 400.0, 300.0]
    );
    let style = reopened.get_key(square, "BS");
    let style = style.as_dict().expect("the border style");
    assert_eq!(reopened.get_key(style, "W").as_number(), Some(3.0));
    assert_eq!(numbers(&reopened, style, "D"), [3.0, 2.0]);
    assert_eq!(numbers(&reopened, square, "Border"), [4.0, 4.0, 2.0]);
}

/// A resize maps the square's rectangle onto the new one: Table 166's `/Rect` is the new rectangle,
/// Table 180's `/RD` is scaled horizontally by 2 and vertically by 3, and the `/AP` is the same
/// stream, which §12.5.5's Algorithm 8.1 draws into the new rectangle. Saved and read back.
#[test]
fn a_resized_square_keeps_its_appearance_and_scales_its_differences() {
    let (document, mut view) = opened();
    view.resize_annotation(&document, SQUARE, [300.0, 250.0, 100.0, 100.0])
        .expect("a square is resized");
    let reopened = saved(&document, &view);
    let square = reopened.get(SQUARE);
    let square = square.as_dict().expect("the square");
    assert_eq!(
        numbers(&reopened, square, "Rect"),
        [100.0, 100.0, 300.0, 250.0]
    );
    assert_eq!(numbers(&reopened, square, "RD"), [4.0, 12.0, 4.0, 12.0]);
    let appearance = reopened.get_key(square, "AP");
    let normal = appearance
        .as_dict()
        .and_then(|ap| ap.get("N"))
        .and_then(Object::as_reference);
    assert_eq!(
        normal,
        Some(SQUARE_APPEARANCE),
        "the producer's stream is kept"
    );
}

/// A highlight resized twice: its `/QuadPoints` go through the composed map, so they stay the
/// rectangle's corners.
#[test]
fn a_resized_highlight_carries_its_quadrilaterals() {
    let (document, mut view) = opened();
    view.resize_annotation(&document, HIGHLIGHT, [60.0, 20.0, 260.0, 40.0])
        .expect("a highlight is widened");
    view.resize_annotation(&document, HIGHLIGHT, [0.0, 0.0, 100.0, 40.0])
        .expect("and resized again");
    let placement = view.placement(HIGHLIGHT).expect("it was placed");
    // Twice as wide then half as wide, and twice as tall: the scales compose.
    assert_eq!(placement.scale, [1.0, 2.0]);
    let reopened = saved(&document, &view);
    let highlight = reopened.get(HIGHLIGHT);
    let highlight = highlight.as_dict().expect("the highlight");
    assert_eq!(
        numbers(&reopened, highlight, "Rect"),
        [0.0, 0.0, 100.0, 40.0]
    );
    assert_eq!(
        numbers(&reopened, highlight, "QuadPoints"),
        [0.0, 40.0, 100.0, 40.0, 0.0, 0.0, 100.0, 0.0]
    );
}

/// A rectangle with no height is no scale, and a number that is not finite is no rectangle.
#[test]
fn a_resize_to_nothing_is_refused() {
    let (document, mut view) = opened();
    assert_eq!(
        view.resize_annotation(&document, SQUARE, [100.0, 100.0, 200.0, 100.0]),
        Err(RearrangeRefusal::Degenerate)
    );
    assert_eq!(
        view.resize_annotation(&document, SQUARE, [100.0, 100.0, f32::NAN, 200.0]),
        Err(RearrangeRefusal::NotFinite)
    );
    assert_eq!(view.placement(SQUARE), None, "nothing was placed");
}

/// One page with one text note named `a`, Table 166's `/NM`.
fn named_note() -> Document {
    Document::open(assembled(
        "1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >> endobj\n\
         4 0 obj << /Type /Annot /Subtype /Text /Rect [10 260 30 280] /NM (a) \
         /Contents (asked) >> endobj\n",
    ))
    .expect("the fixture opens")
}

/// The `/Rect` of an annotation this session added.
fn added_rect(view: &ViewState, reply: ObjectId) -> Vec<f64> {
    view.additions()
        .iter()
        .find(|added| added.id == reply)
        .and_then(|added| added.dict.get("Rect"))
        .and_then(Object::as_array)
        .map(|edges| edges.iter().filter_map(Object::as_number).collect())
        .expect("the reply is an addition with a rectangle")
}

/// A reply's icon hangs from the upper-left corner of what it answers, so a reply to a note a
/// person moved by (100, 50) stands (100, 50) from where a reply to the note unmoved does.
#[test]
fn a_reply_to_a_moved_note_is_placed_by_where_the_note_now_is() {
    let document = named_note();
    let mut unmoved = ViewState::of(&document);
    let reply = unmoved
        .add_reply(&document, id(4), "answered")
        .expect("a note is answered");
    let before = added_rect(&unmoved, reply);

    let mut moved = ViewState::of(&document);
    moved
        .move_annotation(&document, id(4), [100.0, 50.0])
        .expect("the note moves");
    let reply = moved
        .add_reply(&document, id(4), "answered")
        .expect("a moved note is answered");
    let after = added_rect(&moved, reply);
    assert_eq!((before.len(), after.len()), (4, 4));
    for ((from, to), by) in before.iter().zip(&after).zip([100.0, 50.0, 100.0, 50.0]) {
        assert!((to - from - by).abs() < 1e-3, "{before:?} {after:?}");
    }
}

/// Table 172's `/IRT`: "Both annotations shall be on the same page of the document." A note a
/// person deleted is on no page, and the save that writes an imported reply to it frees it, so the
/// reply is placed without `/IRT` and the import says so.
#[test]
fn an_imported_reply_to_a_deleted_note_is_said_to_answer_nothing() {
    let document = named_note();
    let fdf = Document::open(
        b"%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [2 0 R] >> >>\nendobj\n\
          2 0 obj\n<< /Type /Annot /Subtype /Text /Page 0 /Rect [60 10 80 30] /IRT (a) /RT /R \
          /Contents (answered) >>\nendobj\n\
          trailer\n<< /Root 1 0 R >>\n%%EOF\n"
            .to_vec(),
    )
    .expect("an FDF file is opened by the PDF reader");
    let data = pdf_model::forms_data::FormsData::read(&fdf).expect("an FDF catalog");

    let mut kept = ViewState::of(&document);
    let outcome = kept.place_imported(&document, &data);
    assert_eq!(outcome.refused, Vec::<String>::new(), "control");
    assert!(
        kept.additions()
            .iter()
            .any(|added| added.dict.get("IRT") == Some(&Object::Reference(id(4)))),
        "control: the reply answers the note while it is there"
    );

    let mut deleted = ViewState::of(&document);
    deleted
        .remove_annotation(&document, id(4))
        .expect("the note is deleted");
    let outcome = deleted.place_imported(&document, &data);
    assert!(
        outcome.refused.iter().any(|said| said.contains("/IRT")),
        "{:?}",
        outcome.refused
    );
    assert_eq!(deleted.additions().len(), 1, "the reply is still placed");
    assert!(
        deleted
            .additions()
            .iter()
            .all(|added| added.dict.get("IRT").is_none()),
        "and names no object the save frees"
    );
}
