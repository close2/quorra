//! What was done to a document, as the list a window shows: every kind of edit told as what it was
//! and where it stands, one taken out from the middle, the saves among them, and the rule that no
//! edit is without its undo (ADRs 10840, 11256, 11257 and 11258).
//!
//! The clauses the fixtures rest on are ISO 32000-2's: a field's value is its `/V` (§12.7.4.1), the
//! name shown is `/TU` where there is one (§14.9.3), a page is called what `/PageLabels` calls it
//! (§12.4.2), and Table 231's bit 14 makes a text field one whose characters are not shown.

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: a fixture that is not what it states stops the test"
)]

use std::fmt::Write as _;

use pdf_model::view::{CommentState, Markup};
use pdf_syntax::ObjectId;
use viewer_core::{
    Answer, AttachHome, Command, Committing, Deed, DocumentId, Edit, Entered, Event, HeldBy,
    Holding, Moment, PageName, PageTarget, PastEntry, Query, SaveNumber, Selection, Thing, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);
/// The producer's note on the first page.
const THEIRS: ObjectId = ObjectId::new(10, 0);

/// What the document knows of itself: one property of somebody's own (§14.3.2).
const PACKET: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF \
                      xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'><rdf:Description \
                      rdf:about='' xmlns:a='urn:a'><a:of>theirs</a:of></rdf:Description></rdf:RDF>\
                      </x:xmpmeta>";

/// A document of two pages, called i and ii, with a form: a text field that says *30 May*, one that
/// hides what is typed, a check box, and one that a file is chosen in (Table 231, bit 21).
fn bytes() -> Vec<u8> {
    let page = |annots: &str| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 6 0 R /Resources << \
             /Font << /F1 5 0 R >> >> /Annots [{annots}] >>"
        )
    };
    let content = "BT /F1 24 Tf 100 300 Td (marked words) Tj ET";
    let widget = "/Type /Annot /Subtype /Widget /F 4";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /PageLabels << /Nums [0 << /S /r >>] >> /AcroForm << \
         /Fields [7 0 R 8 0 R 9 0 R 11 0 R] /DR << /Font << /F1 5 0 R >> >> /DA (/F1 12 Tf 0 g) >> /Metadata 12 0 R >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        page("10 0 R"),
        page("7 0 R 8 0 R 9 0 R 11 0 R"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        format!(
            "<< {widget} /FT /Tx /T (f1) /TU (Date of birth) /V (30 May) /Rect [100 100 200 120] >>"
        ),
        format!("<< {widget} /FT /Tx /Ff 8192 /T (word) /Rect [100 140 200 160] >>"),
        format!(
            "<< {widget} /FT /Btn /T (agree) /Rect [100 180 120 200] /AS /Off /AP << /N << /Yes 6 \
             0 R /Off 6 0 R >> >> >>"
        ),
        "<< /Type /Annot /Subtype /Text /Rect [20 20 40 40] /Contents (theirs) >>".to_owned(),
        format!("<< {widget} /FT /Tx /Ff 1048576 /T (scan) /Rect [100 220 200 240] >>"),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PACKET}\nendstream",
            PACKET.len()
        ),
    ];
    let mut file = String::from("%PDF-2.0\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(file.len());
        write!(
            file,
            "{} 0 obj\n{object}\nendobj\n",
            index.saturating_add(1)
        )
        .expect("a string takes it");
    }
    let table = file.len();
    let size = objects.len().saturating_add(1);
    write!(file, "xref\n0 {size}\n0000000000 65535 f \n").expect("the same");
    for offset in offsets {
        writeln!(file, "{offset:010} 00000 n ").expect("the same");
    }
    write!(
        file,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    )
    .expect("the same");
    file.into_bytes()
}

fn does(viewer: &mut Viewer, command: Command) -> Vec<Event> {
    viewer.handle(command).collect()
}

fn opened() -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    does(
        &mut viewer,
        Command::Open {
            id: DOCUMENT,
            bytes: bytes().into(),
            password: None,
            fragment: None,
        },
    );
    viewer
}

fn edit(viewer: &mut Viewer, edit: Edit) -> Vec<Event> {
    does(viewer, Command::Edit(edit))
}

/// Types `text` into a field a letter at a time, as a window does, and leaves the field.
fn typed(viewer: &mut Viewer, field: &str, text: &str) {
    going_on(viewer, field, text);
    does(
        viewer,
        Command::CommitField {
            field: field.into(),
            by: Committing::Enter,
        },
    );
}

/// The same with the keyboard still in the field.
fn going_on(viewer: &mut Viewer, field: &str, text: &str) {
    for (at, letter) in text.char_indices() {
        let value = Entered::Text(text[..at.saturating_add(letter.len_utf8())].to_owned());
        edit(
            viewer,
            Edit::SetField {
                field: field.into(),
                value,
            },
        );
    }
}

fn note(viewer: &mut Viewer, text: &str) -> ObjectId {
    edit(
        viewer,
        Edit::Note {
            at: (200.0, 100.0),
            text: text.to_owned(),
        },
    );
    match viewer.query(Query::Annotation(Holding::At((205.0, 105.0)))) {
        Answer::Annotation { annotation, .. } => annotation,
        other => panic!("the note is where it was put: {other:?}"),
    }
}

fn past(viewer: &Viewer) -> Vec<PastEntry> {
    viewer.past(DOCUMENT)
}

fn deeds(viewer: &Viewer) -> Vec<Deed> {
    past(viewer)
        .into_iter()
        .map(|entry| entry.step.deed)
        .collect()
}

fn newest(viewer: &Viewer) -> PastEntry {
    past(viewer).into_iter().next().expect("something was done")
}

fn dirty(viewer: &Viewer) -> bool {
    match viewer.query(Query::Dirty) {
        Answer::Dirty(dirty) => dirty,
        other => panic!("{other:?}"),
    }
}

fn value(viewer: &mut Viewer) -> String {
    does(viewer, Command::GoTo(PageTarget::Last));
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        panic!("the second page has fields");
    };
    let field = fields
        .iter()
        .find(|field| field.name.qualified == *"f1")
        .expect("the field of the date");
    field.value.clone().expect("a text field").text
}

/// How many notes the first page shows, the producer's among them.
fn notes_shown(viewer: &mut Viewer) -> usize {
    does(viewer, Command::GoTo(PageTarget::First));
    [(25.0, 375.0), (205.0, 105.0), (305.0, 105.0)]
        .into_iter()
        .filter(|at| {
            matches!(
                viewer.query(Query::Annotation(Holding::At(*at))),
                Answer::Annotation { .. }
            )
        })
        .count()
}

fn page(index: usize) -> Vec<PageName> {
    let label = if index == 0 { "i" } else { "ii" };
    vec![PageName {
        index,
        label: Some(label.to_owned()),
    }]
}

fn save(viewer: &mut Viewer) -> SaveNumber {
    does(viewer, Command::Save)
        .iter()
        .find_map(Event::save)
        .expect("a save that made bytes")
}

fn written(viewer: &mut Viewer) {
    let save = save(viewer);
    does(
        viewer,
        Command::Written {
            document: DOCUMENT,
            save,
        },
    );
}

#[test]
fn a_document_nothing_was_done_to_has_no_past() {
    let viewer = opened();
    assert_eq!(past(&viewer), []);
    assert_eq!(viewer.undo_and_redo(DOCUMENT), (None, None));
    assert_eq!(viewer.undo_and_redo(DocumentId(9)), (None, None));
}

#[test]
fn a_typing_is_one_entry_that_says_what_the_field_said_before_and_after() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "f1", "3 June");
    let entry = newest(&viewer);
    assert_eq!(past(&viewer).len(), 1);
    assert_eq!(
        entry.step.deed,
        Deed::Filled {
            field: "Date of birth".to_owned(),
            from: "30 May".to_owned(),
            to: "3 June".to_owned(),
        }
    );
    assert_eq!(entry.step.pages, page(1));
    assert_eq!(
        viewer.undo_and_redo(DOCUMENT),
        (Some(entry.step.clone()), None)
    );
    does(&mut viewer, Command::Undo);
    assert_eq!(viewer.undo_and_redo(DOCUMENT), (None, Some(entry.step)));
    assert!(newest(&viewer).taken_back);
    assert_eq!(value(&mut viewer), "30 May");
}

#[test]
fn a_typing_that_goes_on_is_one_entry_and_a_keystroke_of_it_undone_leaves_it() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    going_on(&mut viewer, "f1", "3 June");
    assert_eq!(past(&viewer).len(), 1);
    does(&mut viewer, Command::Undo);
    let past = past(&viewer);
    assert_eq!(past.len(), 1);
    assert!(!past[0].taken_back, "five letters of it are still there");
    assert_eq!(value(&mut viewer), "3 Jun");
}

#[test]
fn a_field_that_hides_its_characters_is_told_without_them() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "word", "swordfish");
    let entry = newest(&viewer);
    assert_eq!(
        entry.step.deed,
        Deed::Secret {
            field: "word".to_owned()
        }
    );
    assert!(!format!("{:?}", past(&viewer)).contains("swordfish"));
}

#[test]
fn a_box_is_ticked_and_unticked() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    let turn = |value| Edit::SetField {
        field: "agree".into(),
        value,
    };
    let ticked = |on| Deed::Ticked {
        field: "agree".to_owned(),
        on,
    };
    edit(&mut viewer, turn(Entered::Selected(ObjectId::new(9, 0))));
    does(
        &mut viewer,
        Command::CommitField {
            field: "agree".into(),
            by: Committing::Enter,
        },
    );
    edit(&mut viewer, turn(Entered::Cleared));
    assert_eq!(deeds(&viewer), [ticked(false), ticked(true)]);
}

#[test]
fn what_is_put_on_a_page_is_told_with_its_page_and_what_was_typed_into_it() {
    let mut viewer = opened();
    let made = note(&mut viewer, "");
    for text in ["l", "lo", "look"] {
        edit(
            &mut viewer,
            Edit::SetNoteText {
                annotation: made,
                text: text.to_owned(),
            },
        );
    }
    let entry = newest(&viewer);
    assert_eq!(past(&viewer).len(), 1, "a note and its words are one thing");
    assert_eq!(
        entry.step.deed,
        Deed::Note {
            text: "look".to_owned()
        }
    );
    assert_eq!(entry.step.pages, page(0));
    edit(&mut viewer, Edit::Delete { annotation: THEIRS });
    assert_eq!(newest(&viewer).step.deed, Deed::Deleted(Thing::Note));
    assert_eq!(newest(&viewer).step.pages, page(0));
}

#[test]
fn marked_words_are_told_with_the_words() {
    let mut viewer = opened();
    does(&mut viewer, Command::Select(Selection::All));
    edit(&mut viewer, highlight());
    assert_eq!(
        newest(&viewer).step.deed,
        Deed::Marked {
            markup: Markup::Highlight,
            words: "marked words".to_owned(),
        }
    );
}

fn black_out() -> Edit {
    Edit::Redact {
        at: viewer_core::Marking::Area {
            from: (100.0, 100.0),
            to: (200.0, 140.0),
        },
        fill: pdf_model::view::MarkFill::Black,
    }
}

fn highlight() -> Edit {
    Edit::Markup {
        kind: Markup::Highlight,
        colour: [1.0, 1.0, 0.0],
    }
}

#[test]
fn back_to_a_moment_is_one_step_and_goes_both_ways() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "f1", "1");
    let first = newest(&viewer).at;
    typed(&mut viewer, "f1", "2");
    typed(&mut viewer, "f1", "3");
    let last = newest(&viewer).at;
    does(&mut viewer, Command::BackTo(first));
    assert_eq!(value(&mut viewer), "1");
    let undone: Vec<bool> = past(&viewer).iter().map(|entry| entry.taken_back).collect();
    assert_eq!(undone, [true, true, false], "the list keeps what is undone");
    does(&mut viewer, Command::BackTo(last));
    assert_eq!(value(&mut viewer), "3");
    does(&mut viewer, Command::BackTo(Moment::default()));
    assert_eq!(value(&mut viewer), "30 May");
    assert!(!dirty(&viewer));
}

/// The page and its scroll.
fn stands_at(viewer: &Viewer) -> (usize, (f32, f32)) {
    match viewer.query(Query::View) {
        Answer::View(view) => (view.page, view.scroll),
        other => panic!("{other:?}"),
    }
}

/// The place of a change is brought to the middle of the window, the document stays as it is, and the
/// way back leads to where the reader was.
#[test]
fn a_change_is_gone_to_and_nothing_is_changed() {
    let mut viewer = opened();
    note(&mut viewer, "look");
    let on_one = newest(&viewer).at;
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "f1", "3 June");
    let on_two = newest(&viewer).at;
    let scale = viewer_core::Zoom::Scale(4.0);
    does(
        &mut viewer,
        Command::Zoom {
            zoom: scale,
            at: None,
        },
    );
    let (list, count) = (past(&viewer), viewer.past_count(DOCUMENT));

    does(&mut viewer, Command::ShowChange(on_one));
    let (page, scroll) = stands_at(&viewer);
    assert_eq!(page, 0);
    // The note was put at (200, 100) of a window 400 pixels a side that showed the whole page.
    let middle = (scroll.0 + 200.0, scroll.1 + 200.0);
    assert!(
        (middle.0 - 800.0).abs() < 2.0 && (middle.1 - 400.0).abs() < 2.0,
        "{middle:?}"
    );
    does(&mut viewer, Command::ShowChange(on_two));
    assert_eq!(stands_at(&viewer).0, 1);
    does(&mut viewer, Command::History(viewer_core::Retrace::Back));
    assert_eq!(stands_at(&viewer), (0, scroll));

    assert_eq!(past(&viewer), list);
    assert_eq!(viewer.past_count(DOCUMENT), count, "nothing was done");
    let gone = Moment { edits: 99, acts: 0 };
    does(&mut viewer, Command::ShowChange(gone));
    assert_eq!(stands_at(&viewer), (0, scroll), "a moment nobody has");
}

/// Whatever may give another list gives another number, and nothing done is 0.
#[test]
fn another_list_has_another_number() {
    let mut viewer = opened();
    assert_eq!(viewer.past_count(DOCUMENT), 0);
    let mut told = vec![0];
    note(&mut viewer, "one");
    told.push(viewer.past_count(DOCUMENT));
    let at = newest(&viewer).at;
    does(&mut viewer, Command::Undo);
    told.push(viewer.past_count(DOCUMENT));
    does(&mut viewer, Command::Redo);
    told.push(viewer.past_count(DOCUMENT));
    written(&mut viewer);
    told.push(viewer.past_count(DOCUMENT));
    does(&mut viewer, Command::TakeOut(at));
    told.push(viewer.past_count(DOCUMENT));
    does(&mut viewer, Command::BackTo(at));
    told.push(viewer.past_count(DOCUMENT));
    assert!(told.is_sorted_by(|one, next| one < next), "{told:?}");
}

#[test]
fn one_in_the_middle_is_taken_out_and_an_undo_puts_it_back() {
    let mut viewer = opened();
    let first = note(&mut viewer, "first");
    let name = newest(&viewer).at;
    edit(
        &mut viewer,
        Edit::Note {
            at: (300.0, 100.0),
            text: "second".to_owned(),
        },
    );
    let Answer::Annotation { annotation, .. } =
        viewer.query(Query::Annotation(Holding::At((305.0, 105.0))))
    else {
        panic!("the second note is there");
    };
    // Named by its number, which it has to keep when the first is gone.
    edit(
        &mut viewer,
        Edit::SetNoteText {
            annotation,
            text: "changed".to_owned(),
        },
    );
    assert_ne!(first, annotation);
    assert_eq!(notes_shown(&mut viewer), 3);
    does(&mut viewer, Command::TakeOut(name));
    assert_eq!(notes_shown(&mut viewer), 2);
    let list = past(&viewer);
    assert!(matches!(
        &list[0].step.deed,
        Deed::TakenOut { deed, at } if *at == name && **deed == Deed::Note { text: "first".to_owned() }
    ));
    assert!(list[2].taken_out && !list[2].taken_back);
    assert_eq!(
        list[1].step.deed,
        Deed::Note {
            text: "changed".to_owned()
        }
    );
    // The second still answers to its number.
    edit(&mut viewer, Edit::Delete { annotation });
    assert_eq!(notes_shown(&mut viewer), 1);
    does(&mut viewer, Command::Undo);
    does(&mut viewer, Command::Undo);
    assert_eq!(
        notes_shown(&mut viewer),
        3,
        "the taking out is undone like any edit"
    );
    does(&mut viewer, Command::Redo);
    does(&mut viewer, Command::Redo);
    assert_eq!(notes_shown(&mut viewer), 1);
}

#[test]
fn what_something_later_rests_on_stays_and_the_list_says_what() {
    let mut viewer = opened();
    let made = note(&mut viewer, "ask");
    let asked = newest(&viewer).at;
    edit(
        &mut viewer,
        Edit::Reply {
            to: made,
            text: "answer".to_owned(),
        },
    );
    let answered = newest(&viewer).at;
    let by = past(&viewer)[1].held_by;
    assert_eq!(by, Some(HeldBy::Later(answered)));
    let events = does(&mut viewer, Command::TakeOut(asked));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::HeldInPlace { document: DOCUMENT, by: HeldBy::Later(at) } if *at == answered
    )));
    assert_eq!(past(&viewer).len(), 2);
    // Once the answer is out nothing rests on the question.
    does(&mut viewer, Command::TakeOut(answered));
    does(&mut viewer, Command::TakeOut(asked));
    assert_eq!(notes_shown(&mut viewer), 1);
    assert!(!dirty(&viewer), "nothing is left of either");
}

#[test]
fn a_field_filled_twice_is_held_by_the_second_filling() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "f1", "1");
    typed(&mut viewer, "word", "x");
    typed(&mut viewer, "f1", "2");
    let list = past(&viewer);
    assert_eq!(list[2].held_by, Some(HeldBy::Later(list[0].at)));
    assert_eq!(list[1].held_by, None);
}

#[test]
fn a_save_is_a_line_and_the_mark_is_right_on_both_sides_of_it() {
    let mut viewer = opened();
    does(&mut viewer, Command::GoTo(PageTarget::Last));
    typed(&mut viewer, "f1", "1");
    let bytes_made = save(&mut viewer);
    assert_eq!(past(&viewer).len(), 1, "not on the disk yet");
    does(
        &mut viewer,
        Command::Written {
            document: DOCUMENT,
            save: bytes_made,
        },
    );
    assert_eq!(deeds(&viewer)[0], Deed::Saved);
    assert!(!dirty(&viewer));
    typed(&mut viewer, "f1", "2");
    assert!(dirty(&viewer));
    does(&mut viewer, Command::Undo);
    assert!(!dirty(&viewer), "as the file has it");
    does(&mut viewer, Command::Undo);
    assert!(dirty(&viewer), "the file holds what was undone");
    assert_eq!(value(&mut viewer), "30 May");
    let list = past(&viewer);
    assert_eq!(list[1].step.deed, Deed::Saved);
    assert!(list[1].taken_back);
    does(&mut viewer, Command::Redo);
    assert!(!dirty(&viewer));
    // A new edit in place of what was undone: a save of what is gone is no moment of this past.
    does(&mut viewer, Command::Undo);
    typed(&mut viewer, "f1", "other");
    assert!(!deeds(&viewer).contains(&Deed::Saved));
}

#[test]
fn what_is_taken_out_is_not_in_the_file() {
    let mut viewer = opened();
    note(&mut viewer, "first");
    let name = newest(&viewer).at;
    written(&mut viewer);
    does(&mut viewer, Command::TakeOut(name));
    assert!(dirty(&viewer), "the file holds the note");
    let events = does(&mut viewer, Command::Save);
    let bytes = events
        .iter()
        .find_map(|event| match event {
            Event::Saved { bytes, .. } => Some(bytes.clone()),
            _ => None,
        })
        .expect("a whole file for a document in memory");
    assert!(!bytes.windows(7).any(|bytes| bytes == b"(first)"));
}

/// What stands for each kind of edit in the rule below. The match is what holds the rule: a kind
/// added to [`Edit`] does not compile here before it is among [`every_kind`].
fn kind(edit: &Edit) -> usize {
    match edit {
        Edit::SetField { .. } => 0,
        Edit::Turn { .. } => 1,
        Edit::ChooseFile { .. } => 2,
        Edit::Markup { .. } => 3,
        Edit::FreeText { .. } => 4,
        Edit::SetFreeText { .. } => 5,
        Edit::SetNoteText { .. } => 6,
        Edit::Attach { .. } => 7,
        Edit::Detach { .. } => 8,
        Edit::Note { .. } => 9,
        Edit::Reply { .. } => 10,
        Edit::State { .. } => 11,
        Edit::Delete { .. } => 12,
        Edit::Move { .. } => 13,
        Edit::Resize { .. } => 14,
        Edit::SetInformation { .. } => 15,
        Edit::TakeOutMetadata { .. } => 16,
        Edit::Comments { .. } => 17,
        Edit::Redact { .. } => 18,
        Edit::DiscardRedactions => 19,
        Edit::Pages { .. } => 20,
    }
}

/// One edit of each kind, with the edits that have to stand before it.
#[expect(clippy::too_many_lines, reason = "one entry for each kind of edit")]
fn every_kind() -> Vec<(Vec<Edit>, Edit)> {
    let attach = |name: &str| Edit::Attach {
        bytes: b"kept".to_vec().into(),
        name: name.to_owned(),
        description: None,
        mime: None,
        home: AttachHome::Document,
    };
    let text_box = || Edit::FreeText {
        from: (100.0, 100.0),
        to: (200.0, 140.0),
        colour: [0.0; 3],
    };
    // The first number past the file's twelve objects is the first thing put on a page.
    let made = ObjectId::new(13, 0);
    let text = String::from("words");
    vec![
        (
            vec![],
            Edit::SetField {
                field: "f1".into(),
                value: Entered::Text(text.clone()),
            },
        ),
        (
            vec![],
            Edit::Turn {
                widget: ObjectId::new(9, 0),
                field: "agree".into(),
                value: Entered::Selected(ObjectId::new(9, 0)),
                at: None,
            },
        ),
        (
            vec![],
            Edit::ChooseFile {
                field: "scan".into(),
                pathname: "/home/a/list.txt".to_owned(),
                bytes: b"kept".to_vec().into(),
                mime: None,
            },
        ),
        (vec![], highlight()),
        (vec![], text_box()),
        (
            vec![text_box()],
            Edit::SetFreeText {
                annotation: made,
                text: text.clone(),
            },
        ),
        (
            vec![],
            Edit::SetNoteText {
                annotation: THEIRS,
                text: text.clone(),
            },
        ),
        (vec![], attach("a.txt")),
        (
            vec![attach("a.txt")],
            Edit::Detach {
                name: "a.txt".to_owned(),
            },
        ),
        (
            vec![],
            Edit::Note {
                at: (200.0, 100.0),
                text: text.clone(),
            },
        ),
        (vec![], Edit::Reply { to: THEIRS, text }),
        (
            vec![],
            Edit::State {
                to: THEIRS,
                state: CommentState::Accepted,
            },
        ),
        (vec![], black_out()),
        (vec![black_out()], Edit::DiscardRedactions),
        (
            vec![],
            Edit::Pages {
                which: viewer_core::WhichPages::InFront,
                work: viewer_core::PageWork::Turn(viewer_core::ViewTurn::Quarter),
            },
        ),
        (vec![], Edit::Delete { annotation: THEIRS }),
        (
            vec![],
            Edit::Comments {
                annotations: vec![THEIRS],
                deed: viewer_core::CommentDeed::Colour([0.0, 0.5, 1.0]),
            },
        ),
        (
            vec![],
            Edit::Move {
                annotation: THEIRS,
                from: (30.0, 370.0),
                to: (60.0, 300.0),
            },
        ),
        (
            vec![text_box()],
            Edit::Resize {
                annotation: made,
                from: (100.0, 100.0),
                to: (250.0, 180.0),
            },
        ),
        (
            vec![],
            Edit::SetInformation {
                key: "Title".to_owned(),
                value: Some("A title".to_owned()),
            },
        ),
        (
            vec![],
            Edit::TakeOutMetadata {
                name: pdf_model::xmp::Name {
                    namespace: "urn:a".to_owned(),
                    local: "of".to_owned(),
                },
            },
        ),
    ]
}

/// The rule of ADR 10840's fifth point: no edit without its undo. Each kind changes what a save
/// would write, is a line of the list, says what an undo would take back, and is gone after it.
#[test]
fn no_kind_of_edit_is_without_its_undo() {
    let all = every_kind();
    let mut kinds: Vec<usize> = all.iter().map(|(_, edit)| kind(edit)).collect();
    kinds.sort_unstable();
    assert_eq!(kinds, (0..21).collect::<Vec<_>>(), "one of each kind");
    for (before, wanted) in all {
        let mut viewer = opened();
        does(&mut viewer, Command::Select(Selection::All));
        // §12.5.6.3's state is written with an author or not at all.
        does(&mut viewer, Command::Author(Some("Ada".to_owned())));
        for one in before {
            edit(&mut viewer, one);
        }
        let said = format!("{wanted:?}");
        let kind_is_of_no_page = matches!(
            wanted,
            Edit::Attach { .. }
                | Edit::Detach { .. }
                | Edit::SetInformation { .. }
                | Edit::TakeOutMetadata { .. }
        );
        let (stood, on_disk) = (viewer.undo_and_redo(DOCUMENT).0, save(&mut viewer));
        does(
            &mut viewer,
            Command::Written {
                document: DOCUMENT,
                save: on_disk,
            },
        );
        assert!(!dirty(&viewer), "{said}");
        edit(&mut viewer, wanted);
        assert!(dirty(&viewer), "changes what a save writes: {said}");
        let done = viewer.undo_and_redo(DOCUMENT).0.expect("a step to undo");
        assert_ne!(Some(&done), stood.as_ref(), "{said}");
        assert!(
            !done.pages.is_empty() || kind_is_of_no_page,
            "{said}: {done:?}"
        );
        does(&mut viewer, Command::Undo);
        assert!(!dirty(&viewer), "the undo takes all of it back: {said}");
        assert_eq!(
            viewer.undo_and_redo(DOCUMENT),
            (stood, Some(done)),
            "{said}"
        );
    }
}

/// What a command can do to what a save writes.
#[derive(Debug, PartialEq, Eq)]
enum Reach {
    /// It is an entry of the log, or moves along it.
    TheLog,
    /// It may have the document act, or answer it, and what the act changes is an entry of the log.
    AnAct,
    /// It writes a file.
    AFile,
    /// It opens, closes or sets how a document is read, or looks at it.
    Nothing,
}

/// Every command, by what it can change. **No arm for the rest**: a command added to the boundary
/// does not compile here until somebody says whether it changes a document, and then how it is
/// undone (ADR 10840, point 5).
fn reach(command: &Command) -> Reach {
    match command {
        Command::Edit(_)
        | Command::Undo
        | Command::Redo
        | Command::BackTo(_)
        | Command::TakeOut(_)
        | Command::CommitField { .. }
        | Command::CancelField { .. } => Reach::TheLog,
        Command::GoTo(_)
        | Command::ShowChange(_)
        | Command::ShowComment { .. }
        | Command::DrawPale(_)
        | Command::Tick { .. }
        | Command::Close(_)
        | Command::Answer { .. }
        | Command::AnswerScripts { .. }
        | Command::AnswerScript { .. }
        | Command::OpeningList { .. }
        | Command::OpenedList { .. }
        | Command::Presented
        | Command::Reopened { .. }
        | Command::Activate(_)
        | Command::Pointer { .. }
        | Command::Focused(_)
        | Command::Supply { .. }
        | Command::SupplyFor { .. }
        | Command::Respond { .. }
        | Command::Unanswered { .. } => Reach::AnAct,
        Command::Save
        | Command::SaveRevocation
        | Command::SaveFreshCopy { .. }
        | Command::Written { .. }
        | Command::OnDisk { .. }
        | Command::Extract { .. }
        | Command::OpenSignedRevision { .. }
        | Command::OpenEarlierState { .. }
        | Command::AsSigned(_)
        | Command::Archive(_)
        | Command::Print(_)
        | Command::Copy => Reach::AFile,
        Command::Open { .. }
        | Command::Present(_)
        | Command::Focus(_)
        | Command::Resize { .. }
        | Command::Zoom { .. }
        | Command::Scroll { .. }
        | Command::View(_)
        | Command::History(_)
        | Command::Restrict(_)
        | Command::Trust(_)
        | Command::Recipient(_)
        | Command::References(_)
        | Command::Audience(_)
        | Command::Clock(_)
        | Command::Author(_)
        | Command::TypingLanguage(_)
        | Command::Separations(_)
        | Command::Guidelines(_)
        | Command::NullFontSubstitute(_)
        | Command::PlaysHere(_)
        | Command::ShowsVideoHere(_)
        | Command::OpensMediaWindows(_)
        | Command::PlayingIn { .. }
        | Command::InHand { .. }
        | Command::Oversize(_)
        | Command::Beside(_)
        | Command::OpensElsewhere(_)
        | Command::ReachedBy { .. }
        | Command::InAnswerTo { .. }
        | Command::Scripts(_)
        | Command::SequenceBudget(_)
        | Command::MemoBudget(_)
        | Command::Keys(_)
        | Command::Layout(_)
        | Command::Delegate(_)
        | Command::Report
        | Command::Select(_)
        | Command::Find(_)
        | Command::SetGroup { .. }
        | Command::PolicyCopy { .. }
        | Command::RevocationMaterial { .. }
        | Command::RenderReady { .. }
        | Command::RotateView(_)
        | Command::LayoutWhereUnstated(_)
        | Command::Declined { .. } => Reach::Nothing,
    }
}

/// What is not in the log leaves nothing to save: a layer switched, words marked with the pointer, a
/// setting. A document that says it is changed with an empty list would be one nobody can undo.
#[test]
fn what_is_not_in_the_log_leaves_nothing_to_save() {
    let mut viewer = opened();
    for command in [
        Command::Presented,
        Command::GoTo(PageTarget::Next),
        Command::Select(Selection::All),
        Command::SetGroup {
            group: ObjectId::new(5, 0),
            on: false,
        },
        Command::Author(Some("Ada".to_owned())),
        Command::Guidelines(true),
        Command::Copy,
        Command::Report,
        Command::Undo,
        Command::Redo,
    ] {
        let said = format!("{command:?}");
        let reach = reach(&command);
        does(&mut viewer, command);
        assert!(!dirty(&viewer), "{said}, which is {reach:?}");
        assert_eq!(viewer.undo_and_redo(DOCUMENT), (None, None), "{said}");
        assert!(viewer.past(DOCUMENT).is_empty(), "{said}");
    }
    assert_eq!(reach(&Command::Undo), Reach::TheLog);
}
