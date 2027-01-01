//! What is kept of a page while the document is worked in is what reading it again gives.
//!
//! The expected value of every comparison is a reading of the page made from nothing under the
//! state as it then stands: an interpretation is a function of the file, the state and the page, so
//! two ways to it that differ have one of them wrong (ADR 11264).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;

use pdf_model::content::Interpretation;
use pdf_model::view::{Entered, Pointer, QualifiedName};
use pdf_syntax::ObjectId;

use super::Viewer;
use crate::command::{Command, PageTarget, PointerAction, Selection};
use crate::open::{Interpreted, Open, Readback};
use crate::{AttachHome, DocumentId, Edit};

const DOCUMENT: DocumentId = DocumentId(1);
/// The pages of the document, each 200 units square and all of them on the screen in one column.
const PAGES: usize = 4;
/// The free text annotation and the note its producer put on page one.
const BOX: ObjectId = ObjectId::new(14, 0);
const NOTE: ObjectId = ObjectId::new(15, 0);
/// The check box on page one, and the button beside it that has an appearance for the pointer.
const CHECK: ObjectId = ObjectId::new(12, 0);
const BUTTON: ObjectId = ObjectId::new(13, 0);
/// The layer the marks of page four are on.
const LAYER: ObjectId = ObjectId::new(8, 0);

/// What the file knows of itself: one property of somebody's own (§14.3.2).
const PACKET: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF \
                      xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description \
                      rdf:about='' xmlns:a='urn:a'><a:of>theirs</a:of></rdf:Description></rdf:RDF>\
                      </x:xmpmeta>";

/// Four pages: a text field, a check box, a button and two marks on the first, the same text field
/// again on the second, no annotation on the third, and on the fourth the sum of the text field
/// and a file-select control, beside marks on a layer.
fn document() -> Vec<u8> {
    let content =
        |marks: &str| format!("<< /Length {} >>\nstream\n{marks}\nendstream", marks.len());
    let form = |marks: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length {} >>\nstream\n{marks}\n\
             endstream",
            marks.len()
        )
    };
    let page = |contents: u32, annotations: &str| {
        format!("<< /Type /Page /Parent 2 0 R /Contents {contents} 0 R {annotations} >>")
    };
    let widget = "/Type /Annot /Subtype /Widget /F 4";
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /PageLayout /OneColumn /AcroForm << /Fields [10 0 R 12 0 R \
         13 0 R 16 0 R 17 0 R] /CO [16 0 R] /DA (/F1 12 Tf 0 g) /DR << /Font << /F1 5 0 R >> >> >> \
         /OCProperties << /OCGs [8 0 R] /D << /Order [8 0 R] >> >> /Metadata 23 0 R >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R 6 0 R 7 0 R] /Count 4 /MediaBox [0 0 200 200] \
         /Resources << /Font << /F1 5 0 R >> /Properties << /L 8 0 R >> >> >>"
            .to_owned(),
        page(9, "/Annots [11 0 R 12 0 R 13 0 R 14 0 R 15 0 R]"),
        page(9, "/Annots [18 0 R]"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        page(9, ""),
        page(19, "/Annots [16 0 R 17 0 R]"),
        "<< /Type /OCG /Name (Layer) >>".to_owned(),
        content("BT /F1 12 Tf 20 20 Td (words) Tj ET 0.5 g 100 20 30 10 re f"),
        "<< /FT /Tx /T (name) /Kids [11 0 R 18 0 R] >>".to_owned(),
        format!("<< {widget} /Parent 10 0 R /Rect [20 160 120 180] >>"),
        format!(
            "<< {widget} /FT /Btn /T (check) /Rect [140 160 160 180] /AS /Off /AP << /N << /Yes 20 0 \
             R >> >> >>"
        ),
        format!(
            "<< {widget} /FT /Btn /Ff 65536 /T (press) /Rect [160 160 180 180] /AP << /N 20 0 R /R \
             21 0 R /D 22 0 R >> /A << /S /Hide /T 15 0 R >> >>"
        ),
        "<< /Type /Annot /Subtype /FreeText /F 4 /Rect [20 100 120 120] /DA (/F1 12 Tf 0 g) \
         /Contents (theirs) >>"
            .to_owned(),
        "<< /Type /Annot /Subtype /Text /F 28 /Rect [140 100 160 120] /Contents (noted) /Name /Note \
         >>"
            .to_owned(),
        format!(
            "<< {widget} /FT /Tx /T (total) /Rect [20 160 120 180] /AA << /C << /S /JavaScript /JS \
             (AFSimple_Calculate\\(\"SUM\", new Array\\(\"name\"\\)\\);) >> >> >>"
        ),
        format!("<< {widget} /FT /Tx /Ff 1048576 /T (file) /Rect [20 120 120 140] >>"),
        format!("<< {widget} /Parent 10 0 R /Rect [20 160 120 180] >>"),
        content("/OC /L BDC BT /F1 12 Tf 20 20 Td (layered) Tj ET EMC"),
        form("0 0 10 10 re f"),
        form("0 0 15 15 re f"),
        form("0 0 20 20 re f"),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PACKET}\nendstream",
            PACKET.len()
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in bodies.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = bodies.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The document open in a window `down` device pixels high.
fn opened(down: u32) -> Viewer {
    let mut viewer = Viewer::new(400, down, 1.0);
    does(&mut viewer, Command::Author(Some("A person".to_owned())));
    does(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: document().into(),
            password: None,
            fragment: None,
        },
    );
    does(
        &mut viewer,
        Command::Zoom {
            zoom: crate::Zoom::Scale(1.0),
            at: None,
        },
    );
    viewer
}

fn does(viewer: &mut Viewer, command: Command) {
    viewer.handle(command).for_each(drop);
}

fn open(viewer: &Viewer) -> &Open {
    viewer
        .documents
        .get(&DOCUMENT)
        .expect("the document is open")
}

/// What a reading for a page's marks says beside its list. The list is compared as itself, since a
/// path remembers what it was asked of its shape and prints that too.
fn said(read: &Interpreted) -> String {
    format!(
        "{:?}\n{:?}\n{} {} {}",
        read.shortfall, read.measured_xobjects, read.view_dependent, read.bytes, read.rasters,
    )
}

/// Page `index` read from nothing under the state as it stands, for its marks or whole.
fn fresh(open: &Open, index: usize, for_its_marks: bool) -> Interpretation {
    let mut view = open.view.clone();
    view.set_structure_deferred(for_its_marks);
    let page = open.page(index).expect("the page is there");
    pdf_model::content::interpret_importing(
        &open.document,
        &page,
        &view,
        &pdf_model::FontCache::new(),
        &open.references,
    )
}

/// Holds every reading the document keeps — on the screen, off it, and the text a search has of
/// a page — against a fresh one.
fn everything_held_is_current(viewer: &mut Viewer, after: &str) {
    let open = open(viewer);
    assert!(!open.on_screen.is_empty(), "{after}: a page is shown");
    for on_screen in &open.on_screen {
        let page = on_screen.page;
        let held = on_screen
            .interpreted
            .as_ref()
            .expect("a page shown is read");
        let interpretation = fresh(open, page, true);
        let reports: Vec<String> = interpretation
            .unsupported
            .iter()
            .map(crate::report::describe)
            .collect();
        for report in &reports {
            assert!(
                held.reports.contains(report),
                "{after}: page {page} says {report}"
            );
        }
        let fresh = Interpreted::new(reports, interpretation);
        assert!(held.list == fresh.list, "{after}: the marks of page {page}");
        assert_eq!(
            said(held),
            said(&fresh),
            "{after}: page {page} on the screen"
        );
        let whole = Readback::taken_from(&mut self::fresh(open, page, false));
        assert_eq!(
            format!("{:?}", on_screen.readback(open)),
            format!("{:?}", Some(&whole)),
            "{after}: what page {page} reads back"
        );
    }
    for (page, held) in open.kept.readings() {
        let fresh = fresh(open, page, true);
        assert!(
            *held == fresh.display_list,
            "{after}: page {page} kept off the screen"
        );
    }
    let texts: Vec<(usize, String)> = (0..PAGES)
        .filter(|&page| open.readbacks.holds(page))
        .map(|page| (page, fresh(open, page, false).text))
        .collect();
    let open = viewer.documents.get_mut(&DOCUMENT).expect("it is open");
    for (page, fresh) in texts {
        let (held, _) = open.readbacks.get(page).expect("it holds the page");
        assert_eq!(*held, *fresh, "{after}: the text of page {page}");
    }
}

fn named(name: &str) -> QualifiedName {
    QualifiedName::parse(name)
}

fn payload(bytes: &[u8]) -> pdf_model::attachment::filing::Payload {
    bytes.to_vec().into()
}

/// The name of an edit's kind. A kind added to [`Edit`] does not compile here until it has one, and
/// [`every_edit`] has to state it.
const fn kind(edit: &Edit) -> &'static str {
    match edit {
        Edit::SetField { .. } => "a value",
        Edit::Turn { .. } => "a box turned",
        Edit::Markup { .. } => "a markup",
        Edit::Redact { .. } => "places marked for removal",
        Edit::DiscardRedactions => "marks discarded",
        Edit::Pages { .. } => "pages changed",
        Edit::FreeText { .. } => "a text box",
        Edit::SetFreeText { .. } => "a text box retyped",
        Edit::SetNoteText { .. } => "a note retyped",
        Edit::ChooseFile { .. } => "a file chosen",
        Edit::Attach { .. } => "a file attached",
        Edit::Detach { .. } => "a file detached",
        Edit::Note { .. } => "a note",
        Edit::Reply { .. } => "a reply",
        Edit::State { .. } => "a state",
        Edit::Delete { .. } => "a mark deleted",
        Edit::Comments { .. } => "several comments changed",
        Edit::Move { .. } => "a mark moved",
        Edit::Resize { .. } => "a mark resized",
        Edit::SetInformation { .. } => "something said of the document",
        Edit::TakeOutMetadata { .. } => "a thing known taken out",
    }
}

/// How many arms [`kind`] has.
const KINDS: usize = 21;

/// One edit of every kind, each of them one this document takes.
fn every_edit() -> Vec<Edit> {
    let attached = |name: &str, home| Edit::Attach {
        bytes: payload(b"attached"),
        name: name.to_owned(),
        description: None,
        mime: None,
        home,
    };
    [
        Edit::SetField {
            field: named("name"),
            value: Entered::Text("12".to_owned()),
        },
        // The next letter of the same word.
        Edit::SetField {
            field: named("name"),
            value: Entered::Text("123".to_owned()),
        },
        Edit::Turn {
            widget: CHECK,
            field: named("check"),
            value: Entered::Text("Yes".to_owned()),
            at: None,
        },
        Edit::Markup {
            kind: pdf_model::view::Markup::Highlight,
            colour: [1.0, 1.0, 0.0],
        },
        Edit::FreeText {
            from: (120.0, 120.0),
            to: (220.0, 160.0),
            colour: [0.0, 0.0, 0.0],
        },
        Edit::SetFreeText {
            annotation: BOX,
            text: "mine".to_owned(),
        },
        Edit::SetNoteText {
            annotation: NOTE,
            text: "noted again".to_owned(),
        },
        Edit::ChooseFile {
            field: named("file"),
            pathname: "chosen.txt".to_owned(),
            bytes: payload(b"chosen"),
            mime: None,
        },
        attached("on the page", AttachHome::Page { at: (180.0, 150.0) }),
        attached("beside it", AttachHome::Document),
        Edit::Detach {
            name: "beside it".to_owned(),
        },
        Edit::Note {
            at: (200.0, 170.0),
            text: "mine".to_owned(),
        },
        Edit::Reply {
            to: NOTE,
            text: "agreed".to_owned(),
        },
        Edit::State {
            to: NOTE,
            state: pdf_model::view::CommentState::Accepted,
        },
        Edit::Move {
            annotation: BOX,
            from: (130.0, 90.0),
            to: (140.0, 100.0),
        },
        Edit::Resize {
            annotation: BOX,
            from: (100.0, 100.0),
            to: (110.0, 110.0),
        },
        Edit::Comments {
            annotations: vec![NOTE],
            deed: crate::CommentDeed::Colour([0.0, 0.5, 1.0]),
        },
        Edit::Delete { annotation: BOX },
        Edit::Redact {
            at: crate::Marking::Selected,
            fill: pdf_model::view::MarkFill::Black,
        },
        Edit::DiscardRedactions,
        Edit::SetInformation {
            key: "Title".to_owned(),
            value: Some("A title".to_owned()),
        },
        Edit::TakeOutMetadata {
            name: pdf_model::xmp::Name {
                namespace: "urn:a".to_owned(),
                local: "of".to_owned(),
            },
        },
    ]
    .into_iter()
    .chain(every_page_work())
    .collect()
}

/// The pages turned, moved, taken out and duplicated.
fn every_page_work() -> [Edit; 4] {
    use crate::{PageWork, ViewTurn, WhichPages};
    [
        (vec![0], PageWork::Turn(ViewTurn::Quarter)),
        (vec![0, 2], PageWork::Down),
        (vec![2], PageWork::Delete),
        // The one with no field on it.
        (vec![2], PageWork::Duplicate),
    ]
    .map(|(pages, work)| Edit::Pages {
        which: WhichPages::These(pages),
        work,
    })
}

/// Every kind of edit, done, undone and done again, leaves what a fresh reading of each page gives:
/// on the pages it changed and on those that kept their reading.
#[test]
fn what_is_kept_over_an_edit_is_what_a_fresh_reading_gives() {
    let mut viewer = opened(1000);
    assert_eq!(
        open(&viewer).on_screen.len(),
        PAGES,
        "the column is shown whole"
    );
    everything_held_is_current(&mut viewer, "the open");
    let mut kinds = BTreeSet::new();
    for edit in every_edit() {
        let name = kind(&edit);
        kinds.insert(name);
        if matches!(edit, Edit::Markup { .. } | Edit::Redact { .. }) {
            does(&mut viewer, Command::Select(Selection::All));
        }
        let logged = open(&viewer).log.len();
        let asked = format!("{edit:?}");
        let said: Vec<_> = viewer.handle(Command::Edit(edit)).collect();
        assert!(
            open(&viewer).log.len() > logged,
            "{name} was made: {asked}: {said:?}"
        );
        everything_held_is_current(&mut viewer, name);
        does(&mut viewer, Command::Undo);
        everything_held_is_current(&mut viewer, &format!("{name}, undone"));
        does(&mut viewer, Command::Redo);
        everything_held_is_current(&mut viewer, &format!("{name}, done again"));
    }
    assert_eq!(kinds.len(), KINDS, "every kind of edit was made: {kinds:?}");
    // And back to the document as it was opened, and to the last of them.
    while open(&viewer).cursor > 0 {
        does(&mut viewer, Command::Undo);
    }
    everything_held_is_current(&mut viewer, "all of it undone");
    while open(&viewer).cursor < open(&viewer).log.len() {
        does(&mut viewer, Command::Redo);
    }
    everything_held_is_current(&mut viewer, "all of it done again");
}

/// What a person changes that is no edit: §12.5.5's appearances under the pointer, §8.11's layer,
/// a value committed and one abandoned, a zoom, the view turned, a turn away from the page and back.
#[test]
fn what_is_kept_over_the_rest_is_what_a_fresh_reading_gives() {
    let mut viewer = opened(1000);
    let type_it = |text: &str| {
        Command::Edit(Edit::SetField {
            field: named("name"),
            value: Entered::Text(text.to_owned()),
        })
    };
    // The middle of the button, in the window: a page as wide as the window is not, is centred.
    let origin = open(&viewer).on(0).expect("page one").origin;
    let button = (origin.0 + 170.0, origin.1 + 30.0);
    let pointer = |at, action| Command::Pointer { at, action };
    let steps = [
        (
            "the pointer over the button",
            pointer(button, PointerAction::Moved),
        ),
        ("the button down", pointer(button, PointerAction::Pressed)),
        ("and up", pointer(button, PointerAction::Released)),
        (
            "the pointer gone",
            pointer((1.0, 1.0), PointerAction::Moved),
        ),
        ("typed", type_it("7")),
        ("typed on", type_it("78")),
        (
            "committed",
            Command::CommitField {
                field: named("name"),
                by: crate::Committing::Enter,
            },
        ),
        ("typed again", type_it("789")),
        (
            "the layer off",
            Command::SetGroup {
                group: LAYER,
                on: false,
            },
        ),
        ("typed under it", type_it("5")),
        (
            "the layer on",
            Command::SetGroup {
                group: LAYER,
                on: true,
            },
        ),
        ("typed after it", type_it("6")),
        (
            "nearer",
            Command::Zoom {
                zoom: crate::Zoom::Scale(1.5),
                at: None,
            },
        ),
        ("typed nearer", type_it("61")),
        // Every page lies another way, and no state of the document has moved (ADR 11248).
        ("turned", Command::RotateView(crate::RotateView::Right)),
        ("typed on it lying", type_it("612")),
        (
            "turned back",
            Command::RotateView(crate::RotateView::AsInTheFile),
        ),
        // The note the button hid stays hidden: a look alone is no step (ADR 11284).
        ("the letter taken back", Command::Undo),
    ];
    for (what, step) in steps {
        let over = matches!(what, "the pointer over the button");
        does(&mut viewer, step);
        if over {
            assert_eq!(open(&viewer).pointer, Some((BUTTON, Pointer::Over)));
        }
        everything_held_is_current(&mut viewer, what);
    }
    // One page at a time, so that a page is left, kept and come back to.
    let mut viewer = opened(200);
    for page in [1, 2, 3, 0, 2] {
        does(&mut viewer, Command::GoTo(PageTarget::Index(page)));
        everything_held_is_current(&mut viewer, "a turn");
        does(&mut viewer, type_it(&page.to_string()));
        everything_held_is_current(&mut viewer, "typed after a turn");
    }
}

/// A line of the list taken out by itself, and the document gone back to a line of it, leave what a
/// fresh reading of each page gives (ADR 11257).
#[test]
fn what_is_kept_over_the_list_of_what_was_done_is_what_a_fresh_reading_gives() {
    let mut viewer = opened(1000);
    for edit in every_edit() {
        if matches!(edit, Edit::Markup { .. } | Edit::Redact { .. }) {
            does(&mut viewer, Command::Select(Selection::All));
        }
        does(&mut viewer, Command::Edit(edit));
    }
    let past = viewer.past(DOCUMENT);
    let mut taken = 0;
    for entry in past.iter().filter(|entry| entry.held_by.is_none()) {
        does(&mut viewer, Command::TakeOut(entry.at));
        everything_held_is_current(&mut viewer, &format!("{:?} taken out", entry.step));
        does(&mut viewer, Command::Undo);
        everything_held_is_current(&mut viewer, &format!("{:?} put back", entry.step));
        taken += 1;
    }
    assert!(taken > 1, "some of them can be taken out by themselves");
    for entry in past.iter().step_by(3) {
        does(&mut viewer, Command::BackTo(entry.at));
        everything_held_is_current(&mut viewer, &format!("back to {:?}", entry.step));
    }
}

/// The second letter of a word reads no page: page one and page two are drawn again from the
/// content half the first letter's reading kept, and the page with none of the field's widgets
/// keeps the list it had.
#[test]
fn a_letter_after_the_first_reads_no_page_s_content() {
    let mut viewer = opened(1000);
    let typed = |viewer: &mut Viewer, text: &str| {
        does(
            viewer,
            Command::Edit(Edit::SetField {
                field: named("name"),
                value: Entered::Text(text.to_owned()),
            }),
        );
    };
    let list = |viewer: &Viewer, page| {
        let read = open(viewer)
            .on(page)
            .and_then(|page| page.interpreted.as_ref());
        Arc::clone(&read.expect("the page is read").list)
    };
    let content = |viewer: &Viewer, page| {
        open(viewer)
            .on(page)
            .and_then(|page| page.replaceable.as_ref())
            .map(|kept| Arc::clone(&kept.replacement))
    };
    let untouched = list(&viewer, 2);
    typed(&mut viewer, "a");
    let kept: Vec<_> = [0, 1]
        .map(|page| content(&viewer, page).expect("it is kept"))
        .into();
    let first = list(&viewer, 0);
    typed(&mut viewer, "ab");
    for (page, before) in kept.iter().enumerate() {
        let after = content(&viewer, page).expect("it is kept");
        assert!(Arc::ptr_eq(before, &after), "page {page} was read again");
    }
    assert!(
        !Arc::ptr_eq(&first, &list(&viewer, 0)),
        "page one shows the letter"
    );
    assert!(
        Arc::ptr_eq(&untouched, &list(&viewer, 2)),
        "page three shows none"
    );
    assert!(content(&viewer, 2).is_none(), "nor is anything kept for it");
}

/// A value a search reads: the text of the page typed in is forgotten, that of a page with none of
/// the field's widgets is not.
#[test]
fn a_value_typed_forgets_the_text_of_the_pages_it_is_on() {
    let mut viewer = opened(1000);
    does(
        &mut viewer,
        Command::Edit(Edit::SetNoteText {
            annotation: NOTE,
            text: "noted again".to_owned(),
        }),
    );
    let open = viewer.documents.get_mut(&DOCUMENT).expect("it is open");
    for page in 0..PAGES {
        let listed = pdf_model::view::Listed::on(
            &open.document,
            &open.page(page).expect("the page is there"),
        );
        open.readbacks
            .put(page, (&Arc::from("held"), &Arc::default()), listed);
    }
    open.view.set_field(
        &open.document,
        named("name"),
        &Entered::Text("4".to_owned()),
    );
    open.stale();
    let held: Vec<usize> = (0..PAGES)
        .filter(|&page| open.readbacks.holds(page))
        .collect();
    // The sum on page four is calculated when the value is committed.
    assert_eq!(held, [2, 3]);
}
