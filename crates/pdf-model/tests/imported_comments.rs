//! A comment an FDF import placed in this viewing session, as a person sees it before and after a
//! save (review 2379-N03 and N04; ADRs 7989 and 7990).
//!
//! ISO 32000-2 Table 166's `/M` is "\[t]he date and time when the annotation was most recently
//! modified", and importing a comment does not modify it. §12.5.6.14's popup "shall be used for
//! editing the parent's text", and a person's view of the document after an edit is the document
//! plus the log beside it, so an imported note's window opens, takes a press and is retyped in the
//! session that imported it, not only after a save and a reopen.
#![expect(
    clippy::expect_used,
    reason = "a broken fixture must fail where it is built"
)]

use std::fmt::Write as _;

use pdf_model::forms_data::FormsData;
use pdf_model::view::ViewState;
use pdf_syntax::{Document, Object, ObjectId};

const PAGE: ObjectId = ObjectId::new(3, 0);

/// What the import states as the colleague's last change, in §7.9.4's form.
const THEIR_TIME: &str = "D:20200101000000Z";

/// One empty page with an exact cross-reference table.
fn page() -> Document {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Resources << >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 0 >>\nstream\n\nendstream\nendobj\n";
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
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
    Document::open(out.into_bytes()).expect("the fixture is a valid PDF")
}

/// An FDF file carrying a colleague's text note with its open popup, and a free text annotation,
/// each with its own `/M`.
fn imported(document: &Document, view: &mut ViewState) {
    let fdf = Document::open(
        format!(
            "%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [2 0 R 3 0 R 4 0 R] >> >>\nendobj\n\
             2 0 obj\n<< /Type /Annot /Subtype /Text /Page 0 /NM (note) /Rect [10 10 30 30] \
             /Contents (Theirs) /M ({THEIR_TIME}) /Popup 3 0 R >>\nendobj\n\
             3 0 obj\n<< /Type /Annot /Subtype /Popup /Page 0 /Rect [40 40 150 120] \
             /Parent 2 0 R /Open true >>\nendobj\n\
             4 0 obj\n<< /Type /Annot /Subtype /FreeText /Page 0 /NM (box) \
             /Rect [100 150 190 190] /Contents (Boxed) /DA (/Helv 10 Tf 0 g) \
             /M ({THEIR_TIME}) >>\nendobj\n\
             trailer\n<< /Root 1 0 R >>\n%%EOF\n"
        )
        .into_bytes(),
    )
    .expect("an FDF file");
    let data = FormsData::read(&fdf).expect("an FDF catalog");
    let outcome = view.import(document, &data);
    assert_eq!(outcome.annotations, 3, "{outcome:?}");
}

/// The added annotation the import placed under `subtype`.
fn added(view: &ViewState, subtype: &[u8]) -> ObjectId {
    view.additions()
        .iter()
        .find(|added| {
            added
                .dict
                .get("Subtype")
                .and_then(Object::as_name)
                .is_some_and(|name| name.as_bytes() == subtype)
        })
        .expect("the import placed it")
        .id
}

fn now() -> pdf_syntax::Date {
    pdf_syntax::Date {
        year: 2026,
        month: 11,
        day: 29,
        hour: 9,
        minute: 0,
        second: 0,
        offset: Some(0),
    }
}

/// Table 166's `/M` on each written annotation, by `/NM`.
fn written_times(view: &ViewState, document: &Document) -> Vec<(String, Option<String>)> {
    let written = view.save(document).expect("it can be written").bytes;
    let saved = Document::open(written).expect("what was written can be read");
    let page = saved.get(PAGE);
    let annots = saved.get_key(page.as_dict().expect("a page"), "Annots");
    let annots = annots
        .as_array()
        .expect("the import's annotations are on the page");
    annots
        .iter()
        .filter_map(|entry| {
            let object = saved.resolve(entry);
            let dict = object.as_dict()?.clone();
            let text = |key: &str| {
                saved
                    .get_key(&dict, key)
                    .as_string()
                    .map(pdf_syntax::text_string)
            };
            Some((text("NM")?, text("M")))
        })
        .collect()
}

/// An imported comment nobody here changed keeps its author's `/M` through a save; the one a person
/// retyped carries the host's instant. The pair is the point (trap 8): the same save, the same
/// clock, and only the retyping differs.
#[test]
fn a_save_keeps_an_imported_comments_own_modification_date_until_a_person_retypes_it() {
    let document = page();
    let mut view = ViewState::of(&document);
    view.set_modification_time(Some(now()));
    imported(&document, &mut view);

    let untouched = written_times(&view, &document);
    assert_eq!(
        untouched,
        vec![
            ("note".to_owned(), Some(THEIR_TIME.to_owned())),
            ("box".to_owned(), Some(THEIR_TIME.to_owned())),
        ]
    );

    let note = added(&view, b"Text");
    assert!(view.set_note_text(&document, note, "Mine"));
    let retyped = written_times(&view, &document);
    assert_eq!(
        retyped,
        vec![
            ("note".to_owned(), Some("D:20261129090000Z00'00".to_owned())),
            ("box".to_owned(), Some(THEIR_TIME.to_owned())),
        ],
        "the retyped note is modified now, the free text box still when its author said"
    );
}

/// The imported note's window is in the list, open as its `/Open` says, showing the note's text;
/// a press on the icon finds the note; and its text is retyped in this session.
#[test]
fn an_imported_note_opens_takes_a_press_and_is_retyped_before_any_save() {
    let document = page();
    let mut view = ViewState::of(&document);
    imported(&document, &mut view);
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let note = added(&view, b"Text");
    let popup = added(&view, b"Popup");

    let windows = pdf_model::popup::popups(&document, &page, &view);
    let window = windows
        .iter()
        .find(|window| window.annotation == popup)
        .expect("the imported popup is a window");
    assert!(window.open, "Table 186's /Open true");
    assert_eq!(window.text.as_deref(), Some("Theirs"));
    assert_eq!(window.parent, Some(note));
    assert_eq!(
        windows.len(),
        1,
        "the note has its popup and no second window: {windows:?}"
    );

    assert_eq!(
        pdf_model::view::annotation_at(&document, &page, &view, 20.0, 20.0),
        Some(note),
        "a press on the icon lands on the note"
    );
    assert_eq!(
        pdf_model::popup::popup_in_view(&document, &view, note),
        Some(popup),
        "the press toggles the note's own window"
    );
    assert_eq!(
        pdf_model::popup::retyped_by(&document, &view, window),
        Some(note)
    );

    assert!(view.set_note_text(&document, note, "Mine"));
    let windows = pdf_model::popup::popups(&document, &page, &view);
    assert_eq!(
        windows.first().and_then(|window| window.text.as_deref()),
        Some("Mine")
    );
}
