//! Where a thing was done, as the small picture beside its line in *What I Changed* is drawn from it: the
//! page as it was right after, whatever was done since, and nothing where the page is not in the document
//! any more (ADR 11535).
//!
//! A page is brought into a document by ISO 32000-2 §12.7.8.3.3's `/TRef`, which names a template of the
//! document's own (§12.7.7).

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: a fixture that is not what it states stops the test"
)]

use viewer_core::{
    Answer, Command, DocumentId, Edit, PageTarget, PastEntry, Purpose, Query, ReadPlace, StepPlace,
    Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// One page of 120 by 120 whose link takes form data in, and a template of 100 by 100.
const FILE: &str = "%PDF-2.0
1 0 obj
<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> /Names << /Templates << /Names [(stamp) 6 0 R] >> >> >>
endobj
2 0 obj
<< /Type /Pages /Kids [3 0 R] /Count 1 >>
endobj
3 0 obj
<< /Type /Page /Parent 2 0 R /MediaBox [0 0 120 120] /Resources << >> /Annots [4 0 R] >>
endobj
4 0 obj
<< /Type /Annot /Subtype /Link /Rect [5 5 30 30] /F 4 /A << /Type /Action /S /ImportData /F (pages.fdf) >> >>
endobj
6 0 obj
<< /Type /Template /MediaBox [0 0 100 100] /Resources << >> >>
endobj
trailer
<< /Size 7 /Root 1 0 R >>
%%EOF
";

const DATA: &str = "%FDF-1.2
1 0 obj
<< /Version /1.4 /FDF << /Pages [<< /Templates [<< /TRef << /Name (stamp) >> >>] >>] >> >>
endobj
trailer
<< /Root 1 0 R >>
%%EOF
";

fn does(viewer: &mut Viewer, command: Command) {
    viewer.handle(command).for_each(drop);
}

fn opened() -> Viewer {
    let mut viewer = Viewer::new(240, 240, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: FILE.as_bytes().to_vec().into(),
            password: None,
            fragment: None,
        },
    );
    viewer
}

fn note(viewer: &mut Viewer, at: (f32, f32)) -> PastEntry {
    does(
        viewer,
        Command::Edit(Edit::Note {
            at,
            text: "here".to_owned(),
        }),
    );
    newest(viewer)
}

fn newest(viewer: &Viewer) -> PastEntry {
    viewer.past(DOCUMENT).into_iter().next().expect("done")
}

fn pages(viewer: &Viewer) -> usize {
    match viewer.query(Query::PageCount) {
        Answer::Count(count) => count,
        other => panic!("{other:?}"),
    }
}

fn read(viewer: &mut Viewer, entry: &PastEntry) -> ReadPlace {
    match viewer.step_place(DOCUMENT, entry.at) {
        StepPlace::At(reader) => reader.read().expect("nobody stopped it"),
        other => panic!("{entry:?} has a place, and not {other:?}"),
    }
}

/// The first note is shown alone though a second was put beside it, and asking changes nothing.
#[test]
fn a_step_is_seen_as_it_was_right_after() {
    let mut viewer = opened();
    let first = note(&mut viewer, (20.0, 60.0));
    let second = note(&mut viewer, (60.0, 60.0));
    let before = (viewer.past(DOCUMENT), viewer.past_count(DOCUMENT));

    let alone = read(&mut viewer, &first);
    let both = read(&mut viewer, &second);
    assert!(alone.list.commands().len() < both.list.commands().len());
    let at = alone.at.expect("a note has a place on its page");
    // Twenty and sixty pixels from the top left, of which there are two to a unit of this page.
    assert_eq!((at.min.x, at.min.y), (10.0, 90.0));
    assert_eq!(at.min, at.max, "a note is put at a point");
    assert_eq!((viewer.past(DOCUMENT), viewer.past_count(DOCUMENT)), before);

    // One that was taken back can still be looked at.
    does(&mut viewer, Command::Undo);
    let entry = newest(&viewer);
    assert!(entry.taken_back);
    assert_eq!(
        read(&mut viewer, &entry).list.commands().len(),
        both.list.commands().len()
    );
}

/// What was done on a page that came with form data has no place once those are taken back, and says so.
#[test]
fn a_step_on_a_page_that_is_gone_has_no_place() {
    let mut viewer = opened();
    does(
        &mut viewer,
        Command::Activate(pdf_syntax::ObjectId::new(4, 0)),
    );
    does(
        &mut viewer,
        Command::Supply {
            purpose: Purpose::ImportData,
            bytes: Some(DATA.as_bytes().to_vec()),
        },
    );
    assert_eq!(pages(&viewer), 2);
    does(&mut viewer, Command::GoTo(PageTarget::Index(1)));
    let there = note(&mut viewer, (50.0, 50.0));
    assert_eq!(there.step.pages[0].index, 1);
    assert!(!there.page_gone);
    assert!(matches!(
        viewer.step_place(DOCUMENT, there.at),
        StepPlace::At(_)
    ));

    does(&mut viewer, Command::Undo);
    does(&mut viewer, Command::Undo);
    assert_eq!(pages(&viewer), 1);
    let gone = newest(&viewer);
    assert_eq!(gone.at, there.at);
    assert!(gone.taken_back && gone.page_gone);
    assert!(matches!(
        viewer.step_place(DOCUMENT, gone.at),
        StepPlace::Gone
    ));
}

/// A window that lays its own controls over the page has their fields drawn empty there, and full in a
/// small picture, where no control stands.
#[test]
fn a_field_is_seen_with_what_was_typed_under_a_windows_own_controls() {
    let file = FILE.replace("/Fields []", "/Fields [5 0 R] /DA (/Helv 12 Tf 0 g)").replace(
        "/Annots [4 0 R]",
        "/Annots [4 0 R 5 0 R]",
    ).replace(
        "6 0 obj",
        "5 0 obj\n<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [10 50 110 70] >>\nendobj\n6 0 obj",
    );
    let commands = |appearances| {
        let mut viewer = Viewer::new(240, 240, 1.0);
        does(&mut viewer, Command::Delegate(appearances));
        does(
            &mut viewer,
            Command::Open {
                id: DOCUMENT,
                bytes: file.as_bytes().to_vec().into(),
                password: None,
                fragment: None,
            },
        );
        does(
            &mut viewer,
            Command::Edit(Edit::SetField {
                field: "name".into(),
                value: viewer_core::Entered::Text("Ada".to_owned()),
            }),
        );
        let entry = newest(&viewer);
        let place = read(&mut viewer, &entry);
        let at = place.at.expect("a field has a place");
        assert_eq!((at.min.x, at.max.x), (10.0, 110.0), "all of it");
        place.list.commands().len()
    };
    assert_eq!(
        commands(pdf_model::view::WidgetAppearances::Delegated),
        commands(pdf_model::view::WidgetAppearances::Drawn)
    );
}
