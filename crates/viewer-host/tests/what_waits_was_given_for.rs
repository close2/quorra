//! A command that waits behind a page's read is carried out where what it was given for is still there,
//! and is said where it is not (ADR 10262).
//!
//! No clause decides any of this: a command is a person's, and the expectation is that it reaches the
//! field, the place and the document that person had in front of them. The table names every edit the
//! vocabulary has and every kind of field a control stands over.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

use std::collections::VecDeque;
use std::fmt::Write as _;

use pdf_model::view::{CommentState, Markup, QualifiedName};
use pdf_syntax::ObjectId;
use viewer_core::{
    AttachHome, Command, DocumentId, Edit, Entered, PageTarget, PointerAction, Printing,
    RestrictionOverride, RestrictionScope, Sheet, Zoom,
};
use viewer_host::in_order::{Behind, Given, next_due};
use viewer_host::loading::{documents_with_an_edit, field_changed_by, fields_changed_behind};
use viewer_host::{Key, Modifiers};
use viewer_seat::Seat;

/// The document a person looks at first.
const FIRST: DocumentId = DocumentId(1);
/// A copy of it in a second tab: the same fields, objects, page size and places.
const SECOND: DocumentId = DocumentId(2);
/// The check box's widget.
const BOX: ObjectId = ObjectId::new(7, 0);
/// A point on the check box.
const ON_THE_BOX: (f32, f32) = (40.0, 360.0);

/// The fields of the form, one of each kind a control stands over, by name.
const FIELDS: [(&str, &str); 7] = [
    (
        "box",
        "/FT /Btn /V /Off /AS /Off /AP << /N << /Yes 5 0 R /Off 5 0 R >> >>",
    ),
    (
        "radio",
        "/FT /Btn /Ff 32768 /V /Off /AS /Off /AP << /N << /A 5 0 R /Off 5 0 R >> >>",
    ),
    ("text", "/FT /Tx"),
    ("password", "/FT /Tx /Ff 8192"),
    ("file", "/FT /Tx /Ff 1048576"),
    ("combo", "/FT /Ch /Ff 131072 /Opt [(one) (two)]"),
    ("list", "/FT /Ch /Opt [(one) (two)]"),
];

/// Two pages of 400 by 400, [`FIELDS`] on the first from its foot up, objects 7 on.
fn form() -> Vec<u8> {
    let widgets = (7..)
        .zip(FIELDS)
        .fold(String::new(), |mut out, (number, _)| {
            let _ = write!(out, "{number} 0 R ");
            out
        });
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /DA (/Helv 12 Tf 0 g) /Fields [{widgets}] >> >>"
        ),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [{widgets}] >>"),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 40 40] /Length 0 >>\nstream\n\nendstream"
            .to_owned(),
        "null".to_owned(),
    ];
    for (foot, (name, entries)) in (20..).step_by(45).zip(FIELDS) {
        objects.push(format!(
            "<< /Type /Annot /Subtype /Widget /T ({name}) /Rect [20 {foot} 60 {}] {entries} >>",
            i32::saturating_add(foot, 40)
        ));
    }
    let mut pdf = String::from("%PDF-1.7\n");
    for (number, object) in (1..).zip(&objects) {
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size {} /Root 1 0 R >>\n%%EOF\n",
        objects.len().saturating_add(1)
    )
    .expect("write");
    pdf.into_bytes()
}

/// `command`, handled.
fn does(viewer: &mut Seat, command: Command) {
    viewer.handle(command).into_iter().for_each(drop);
}

/// The form opened under `id`.
fn open(viewer: &mut Seat, id: DocumentId) {
    does(
        viewer,
        Command::Open {
            id,
            bytes: form().into(),
            password: None,
            fragment: None,
        },
    );
    does(
        viewer,
        Command::Zoom {
            zoom: Zoom::Scale(1.0),
            at: None,
        },
    );
}

/// A viewer with the form and its copy open, the first page of the first in front.
fn two_copies() -> Seat {
    let mut viewer = Seat::here(400, 400, 1.0);
    open(&mut viewer, SECOND);
    open(&mut viewer, FIRST);
    viewer
}

/// What an edit has to find when its turn comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    /// The document it names something of.
    Document,
    /// And the page it was given on.
    Page,
    /// The document of the tab the window has in front.
    Tab,
}

/// What each kind of edit needs. A kind added to the vocabulary does not compile until it is here, and
/// [`every_edit`] is held to name each.
const fn needs(edit: &Edit) -> (usize, Needs) {
    match edit {
        Edit::SetField { .. } => (0, Needs::Document),
        Edit::Turn { .. } => (1, Needs::Page),
        Edit::Markup { .. } => (2, Needs::Document),
        Edit::FreeText { .. } => (3, Needs::Page),
        Edit::SetFreeText { .. } => (4, Needs::Document),
        Edit::SetNoteText { .. } => (5, Needs::Document),
        Edit::ChooseFile { .. } => (6, Needs::Document),
        Edit::Attach { .. } => (7, Needs::Tab),
        Edit::Detach { .. } => (8, Needs::Document),
        Edit::Note { .. } => (9, Needs::Page),
        Edit::Reply { .. } => (10, Needs::Document),
        Edit::State { .. } => (11, Needs::Document),
        Edit::Delete { .. } => (12, Needs::Document),
        Edit::Move { .. } => (13, Needs::Page),
        Edit::Resize { .. } => (14, Needs::Page),
        Edit::SetInformation { .. } => (15, Needs::Document),
        Edit::TakeOutMetadata { .. } => (16, Needs::Document),
        Edit::Comments { .. } => (17, Needs::Document),
        Edit::Redact {
            at: viewer_core::Marking::Area { .. },
            ..
        } => (18, Needs::Page),
        Edit::Redact { .. } => (19, Needs::Document),
        Edit::DiscardRedactions => (20, Needs::Document),
        Edit::Pages { .. } => (21, Needs::Document),
    }
}

/// The kinds [`needs`] tells apart.
const KINDS: usize = 22;

/// One edit of every kind, and one for every kind of field.
#[expect(clippy::too_many_lines, reason = "one entry for each kind of edit")]
fn every_edit() -> Vec<Edit> {
    let text = || String::from("typed");
    let bytes = || pdf_model::attachment::filing::Payload::from(vec![1_u8]);
    let (annotation, colour, from, to) = (BOX, [0.0; 3], ON_THE_BOX, (90.0, 380.0));
    let mut edits: Vec<Edit> = FIELDS
        .iter()
        .zip(7..)
        .map(|((name, entries), number)| {
            let field = QualifiedName::root(*name);
            let widget = ObjectId::new(number, 0);
            if entries.contains("/Btn") {
                let value = Entered::Text("Yes".to_owned());
                return Edit::Turn {
                    widget,
                    field,
                    value,
                    at: None,
                };
            }
            if *name == "file" {
                return Edit::ChooseFile {
                    field,
                    pathname: text(),
                    bytes: bytes(),
                    mime: None,
                };
            }
            let value = if entries.contains("/Opt") {
                Entered::Chosen(vec![1])
            } else {
                Entered::Text(text())
            };
            Edit::SetField { field, value }
        })
        .collect();
    edits.extend([
        Edit::Turn {
            widget: BOX,
            field: QualifiedName::root("box"),
            value: Entered::Text("Yes".to_owned()),
            at: Some(ON_THE_BOX),
        },
        Edit::Markup {
            kind: Markup::Highlight,
            colour,
        },
        Edit::Redact {
            at: viewer_core::Marking::Selected,
            fill: pdf_model::view::MarkFill::Black,
        },
        Edit::Redact {
            at: viewer_core::Marking::Area { from, to },
            fill: pdf_model::view::MarkFill::Black,
        },
        Edit::DiscardRedactions,
        Edit::Pages {
            which: viewer_core::WhichPages::InFront,
            work: viewer_core::PageWork::Turn(viewer_core::ViewTurn::Half),
        },
        Edit::FreeText { from, to, colour },
        Edit::SetFreeText {
            annotation,
            text: text(),
        },
        Edit::SetNoteText {
            annotation,
            text: text(),
        },
        Edit::Attach {
            bytes: bytes(),
            name: text(),
            description: None,
            mime: None,
            home: AttachHome::Document,
        },
        Edit::Detach { name: text() },
        Edit::SetInformation {
            key: "Title".to_owned(),
            value: Some(text()),
        },
        Edit::TakeOutMetadata {
            name: pdf_model::xmp::Name {
                namespace: text(),
                local: text(),
            },
        },
        Edit::Note {
            at: from,
            text: text(),
        },
        Edit::Reply {
            to: annotation,
            text: text(),
        },
        Edit::State {
            to: annotation,
            state: CommentState::Accepted,
        },
        Edit::Delete { annotation },
        Edit::Comments {
            annotations: vec![annotation],
            deed: viewer_core::CommentDeed::Delete,
        },
        Edit::Move {
            annotation,
            from,
            to,
        },
        Edit::Resize {
            annotation,
            from,
            to,
        },
    ]);
    edits
}

/// `command` given to the document in front, the window having `tab` in front, and then carried out
/// once `first` has been: whether it is.
fn carried_out(command: Command, tab: DocumentId, first: impl FnOnce(&mut Seat)) -> bool {
    let mut viewer = two_copies();
    let mut due = VecDeque::from([Behind::new(command, &viewer, tab)]);
    first(&mut viewer);
    let due = next_due(&mut due, &viewer, None);
    assert_eq!(
        due.command.is_none(),
        due.gone.is_some(),
        "what is not carried out is said"
    );
    due.gone.is_none()
}

/// The second tab brought to the front of the viewer.
fn another_document(viewer: &mut Seat) {
    does(viewer, Command::Focus(SECOND));
}

/// The page turned.
fn another_page(viewer: &mut Seat) {
    does(viewer, Command::GoTo(PageTarget::Next));
}

/// Another file in the first tab's place, under its name.
fn another_file(viewer: &mut Seat) {
    open(viewer, FIRST);
}

#[test]
fn every_edit_reaches_the_document_and_the_page_it_was_given_for() {
    let mut met = [false; KINDS];
    for (at, edit) in every_edit().iter().enumerate() {
        let (kind, needs) = needs(edit);
        met[kind] = true;
        let given = || Command::Edit(every_edit().swap_remove(at));
        assert!(
            carried_out(given(), FIRST, |_| ()),
            "{edit:?}: nothing moved"
        );
        assert!(!carried_out(given(), FIRST, another_document), "{edit:?}");
        // The person chose the second tab before the edit: what is on the screen is the first's still,
        // and only a file attached is meant for the tab.
        let of_the_tab = needs == Needs::Tab;
        assert_eq!(
            carried_out(given(), SECOND, another_document),
            of_the_tab,
            "{edit:?}"
        );
        // A file attached is meant for the file that stood in the tab, too (ADR 10374).
        assert!(!carried_out(given(), FIRST, another_file), "{edit:?}");
        assert_eq!(
            carried_out(given(), FIRST, another_page),
            needs != Needs::Page,
            "{edit:?}"
        );
    }
    assert!(met.iter().all(|met| *met), "an edit of every kind: {met:?}");
}

#[test]
fn a_press_and_what_names_an_object_reach_their_document() {
    let pointer = |action| Command::Pointer {
        at: ON_THE_BOX,
        action,
    };
    let pressed = || pointer(PointerAction::Pressed);
    assert!(carried_out(pressed(), FIRST, |_| ()));
    assert!(!carried_out(pressed(), FIRST, another_document));
    assert!(!carried_out(pressed(), FIRST, another_page));
    // The viewer is always told that the button is up: alone it does nothing.
    assert!(carried_out(
        pointer(PointerAction::Released),
        FIRST,
        another_document
    ));
    // A control on the page goes with it; an outline's item is on none.
    let activated = |number| Command::Activate(ObjectId::new(number, 0));
    assert!(!carried_out(activated(7), FIRST, another_page));
    assert!(carried_out(activated(2), FIRST, another_page));
    assert!(!carried_out(activated(2), FIRST, another_document));
    let field = || QualifiedName::root("text");
    for command in [
        Command::CancelField { field: field() },
        Command::OpeningList { field: field() },
        Command::Extract {
            name: "a".to_owned(),
        },
        Command::SetGroup {
            group: BOX,
            on: true,
        },
    ] {
        assert!(!carried_out(command, SECOND, another_document));
    }
    // What was selected was selected in the document that was in front.
    assert!(!carried_out(Command::Copy, SECOND, another_document));
    // An undo and a save are the tab's, and so are the work on the document as a whole and the levels
    // it is read under; a view moved is nobody's.
    for command in [
        || Command::Undo,
        || Command::Redo,
        || Command::Save,
        || {
            Command::Print(Printing::Start(Sheet {
                media: None,
                scale: 1.0,
                page_scale: 1.0,
            }))
        },
        || {
            let choosing = viewer_host::archiving::Choosing::starting_on(None);
            Command::Archive(choosing.chosen())
        },
        || Command::Restrict(RestrictionScope::Document(RestrictionOverride::NONE)),
    ] {
        assert!(carried_out(command(), SECOND, another_document));
        assert!(!carried_out(command(), FIRST, another_document));
        // And of the file that stood in the tab: a tab keeps its name when another opens in it.
        assert!(!carried_out(command(), FIRST, another_file));
    }
    assert!(carried_out(
        Command::GoTo(PageTarget::Last),
        FIRST,
        another_document
    ));
}

/// **What names its document names the file it was about** (ADR 10374): a server's answer to a form, and the
/// word that a save is on the disk, reach it in front or behind, and not the file that opened in its tab
/// since. Of the two the person is told of the answer, which was to something they did.
#[test]
fn what_names_a_document_reaches_the_file_it_was_about() {
    let answered = || Command::Unanswered { document: FIRST };
    let written = || Command::OnDisk { document: FIRST };
    for command in [answered, written] {
        assert!(carried_out(command(), SECOND, another_document));
        let mut viewer = two_copies();
        let mut due = VecDeque::from([Behind::new(command(), &viewer, FIRST)]);
        another_file(&mut viewer);
        let next = next_due(&mut due, &viewer, None);
        assert!(next.command.is_none() && next.gone.is_none(), "{next:?}");
    }
    let fresh = Command::SaveFreshCopy {
        document: FIRST,
        protection: viewer_core::CopyProtection::Carried,
    };
    let mut viewer = two_copies();
    let mut due = VecDeque::from([Behind::new(fresh, &viewer, FIRST)]);
    another_file(&mut viewer);
    let next = next_due(&mut due, &viewer, None);
    assert!(
        next.command.is_none() && next.gone.is_some(),
        "it is said: {next:?}"
    );
}

/// The commands of `due` as they are carried out, none of them moving anything, and whether the button
/// of a press that was passed over is still down.
fn in_turn(due: &mut VecDeque<Behind>, viewer: &Seat) -> (Vec<Command>, bool) {
    let mut done = Vec::new();
    let mut down = false;
    loop {
        let next = next_due(due, viewer, None);
        down |= next.button_down;
        let Some(command) = next.command else {
            return (done, down);
        };
        done.push(command);
    }
}

/// **A press that is passed over takes its gesture with it**: the pointer's way to the release would move
/// the end of the selection that stands from before, and what was then marked or copied would be that
/// one. The release is told, and the next press is a gesture of its own.
#[test]
fn a_press_that_is_passed_over_takes_its_drag_with_it() {
    let mut viewer = two_copies();
    let pointer = |action| Command::Pointer {
        at: ON_THE_BOX,
        action,
    };
    let pressed_on = |viewer: &Seat| Behind::new(pointer(PointerAction::Pressed), viewer, FIRST);
    // Three presses on the first page, and all that follows on the second, where they are carried out.
    let mut presses = [(); 3].map(|()| pressed_on(&viewer)).into_iter();
    another_page(&mut viewer);
    let mut due_after = |rest: Vec<Command>| {
        let mut due: VecDeque<Behind> = presses.by_ref().take(1).collect();
        due.extend(
            rest.into_iter()
                .map(|command| Behind::new(command, &viewer, FIRST)),
        );
        in_turn(&mut due, &viewer)
    };
    let marked = || {
        Command::Edit(Edit::Markup {
            kind: Markup::Highlight,
            colour: [0.0; 3],
        })
    };

    let (done, down) = due_after(vec![
        pointer(PointerAction::Dragged),
        pointer(PointerAction::Released),
        marked(),
        Command::Separations(true),
    ]);
    assert!(
        matches!(
            done.as_slice(),
            [
                Command::Pointer {
                    action: PointerAction::Released,
                    ..
                },
                Command::Separations(true)
            ]
        ),
        "{done:?}"
    );
    assert!(!down, "the button came up");

    let (done, down) = due_after(vec![pointer(PointerAction::Dragged), Command::Copy]);
    assert!(done.is_empty(), "{done:?}");
    assert!(down, "the rest of the drag is still to come");

    let (done, down) = due_after(vec![
        pointer(PointerAction::Released),
        pointer(PointerAction::Pressed),
        pointer(PointerAction::Dragged),
        marked(),
    ]);
    assert_eq!(done.len(), 4, "the second press selects: {done:?}");
    assert!(!down);
}

/// **What waits again waits as what it was**: a command that has to wait for a second read keeps its
/// place and what it was first given for, and what comes after it is not asked about before it — the
/// save of the tab that was chosen, behind the `Command::Focus` that brings it to the front.
#[test]
fn what_waits_for_a_second_read_is_not_asked_about_before_its_turn() {
    let mut viewer = two_copies();
    let mut due = VecDeque::from([
        Behind::new(Command::GoTo(PageTarget::Last), &viewer, FIRST),
        Behind::new(Command::Focus(SECOND), &viewer, SECOND),
        Behind::new(Command::Save, &viewer, SECOND),
    ]);
    let mut behind = VecDeque::new();
    let next = next_due(&mut due, &viewer, Some(&mut behind));
    assert!(next.command.is_none() && next.gone.is_none(), "{next:?}");
    assert_eq!(
        behind.len(),
        3,
        "the turn waits for the read, and they for it"
    );
    assert!(matches!(
        behind.pop_front().as_ref().and_then(Behind::command),
        Some(Command::GoTo(_))
    ));
    does(&mut viewer, Command::Focus(SECOND));
    assert!(matches!(
        behind.pop_front().as_ref().and_then(Behind::command),
        Some(Command::Focus(_))
    ));
    let next = next_due(&mut behind, &viewer, None);
    assert!(matches!(next.command, Some(Command::Save)), "{next:?}");
}

/// The same place on the same page of a copy is another document's all the same, for a click and for a
/// key on the control with the focus.
#[test]
fn a_click_and_a_key_are_told_from_the_same_ones_in_a_copy() {
    let mut viewer = two_copies();
    for document in [SECOND, FIRST] {
        does(&mut viewer, Command::Focus(document));
        does(&mut viewer, Command::Focused(viewer_core::FocusMove::Next));
    }
    let key = |viewer: &Seat| Given::to_a_key(viewer, Key::Space, Modifiers::default());
    let given = [Given::to_a_click(&viewer, ON_THE_BOX), key(&viewer)];
    assert!(given.iter().all(|given| given.stands(&viewer).is_there()));
    another_document(&mut viewer);
    assert!(given.iter().all(|given| !given.stands(&viewer).is_there()));

    // A key that operated nothing is the page's, but in another document it may not turn a box.
    let mut viewer = two_copies();
    let page = key(&viewer);
    does(&mut viewer, Command::Focused(viewer_core::FocusMove::Next));
    assert!(
        page.stands(&viewer).is_there(),
        "what came first gave it the focus"
    );
    does(&mut viewer, Command::Focus(SECOND));
    assert!(page.stands(&viewer).is_there(), "it scrolls there as here");
    does(&mut viewer, Command::Focused(viewer_core::FocusMove::Next));
    assert!(!page.stands(&viewer).is_there(), "and turns nothing there");
}

/// Every kind of field's control is left alone while a change to it waits, and no other edit names one.
#[test]
fn a_waiting_change_names_its_field_whatever_the_kind() {
    let viewer = two_copies();
    let mut named: Vec<QualifiedName> = Vec::new();
    for edit in every_edit() {
        let gives_a_value = matches!(
            edit,
            Edit::SetField { .. } | Edit::Turn { .. } | Edit::ChooseFile { .. }
        );
        let command = Command::Edit(edit);
        assert_eq!(field_changed_by(&command).is_some(), gives_a_value);
        named.extend(fields_changed_behind(&VecDeque::from([Behind::new(
            command, &viewer, FIRST,
        )])));
    }
    for (name, _) in FIELDS {
        assert!(named.contains(&QualifiedName::root(name)), "{name}");
    }
}

/// The queue is walked with the document each command will meet: the window's front has moved on, the
/// viewer's has not.
#[test]
fn a_waiting_edit_is_the_work_of_the_document_it_will_reach() {
    let viewer = two_copies();
    let mut behind = VecDeque::new();
    let mut waits = |command, tab| {
        behind.push_back(Behind::new(command, &viewer, tab));
        documents_with_an_edit(&behind, &viewer)
            .into_iter()
            .collect::<Vec<_>>()
    };
    let edit = || {
        Command::Edit(Edit::Detach {
            name: "a".to_owned(),
        })
    };
    assert_eq!(waits(Command::Separations(true), FIRST), []);
    assert_eq!(waits(edit(), FIRST), [FIRST]);
    assert_eq!(waits(Command::Focus(SECOND), SECOND), [FIRST]);
    assert_eq!(waits(Command::Undo, SECOND), [FIRST, SECOND]);
    assert_eq!(waits(Command::Close(SECOND), FIRST), [FIRST]);
}
