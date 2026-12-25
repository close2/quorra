//! §12.7.4.3's commit reached from a host: a tab out of a field, Enter, and a refusal said.
//!
//! `ViewState::commit_field` runs Table 199's `/K` in its commit form and `/V`; this suite is the
//! viewer's half of it (ADR 1592) — the focus leaving a widget commits its field before Table
//! 197's `/Bl`, `Command::CommitField` commits it for a host whose own control had the keyboard,
//! the commit is an entry of the log so that a replay keeps it, and a refusal at either the commit
//! or a keystroke is a sentence a window shows.
//!
//! The fixture is the shape `crates/pdf-model/tests/aform.rs` and the window drive use: three
//! number fields under `AFNumber_Format` and `AFNumber_Keystroke`, and a total under
//! `AFSimple_Calculate` that Table 224's `/CO` names.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use pdf_syntax::{Document, ObjectId};
use viewer_core::{
    Answer, Command, Committing, DocumentId, Edit, Entered, Event, FocusMove, Query, Viewer,
};

const DOCUMENT: DocumentId = DocumentId(1);

/// The currency format and keystroke every number field states: two decimals, a comma between
/// thousands, the dollar sign before the number.
const CURRENCY: &str = "/F << /S /JavaScript /JS (AFNumber_Format\\(2, 0, 0, 0, \"$\", true\\);) >> \
                        /K << /S /JavaScript /JS (AFNumber_Keystroke\\(2, 0, 0, 0, \"$\", true\\);) >>";

/// Three priced lines and their total, widgets 4 to 7 on one page, in that tab order.
fn form() -> Vec<u8> {
    form_with(None)
}

/// [`form`], with a push-button 9 under it whose Table 197 `/D` opens a URI where `pressed` names
/// one: an action whose event says when it ran.
fn form_with(pressed: Option<&str>) -> Vec<u8> {
    let field = |name: &str, top: u32, actions: &str| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /F 4 \
             /Rect [20 {} 220 {top}] /DA (/Helv 12 Tf 0 g) /AA << {actions} >> >>",
            top.saturating_sub(30)
        )
    };
    let total = "/C << /S /JavaScript /JS (AFSimple_Calculate\\(\"SUM\", \
                 [\"Price1\", \"Price2\", \"Price3\"]\\);) >> \
                 /F << /S /JavaScript /JS (AFNumber_Format\\(2, 0, 0, 0, \"$\", true\\);) >>";
    let bodies = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R 7 0 R] \
         /CO [7 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] \
             /Annots [4 0 R 5 0 R 6 0 R 7 0 R{}] >>",
            if pressed.is_some() { " 9 0 R" } else { "" }
        ),
        field("Price1", 380, CURRENCY),
        field("Price2", 340, CURRENCY),
        field("Price3", 300, CURRENCY),
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Total) /Ff 1 /F 4 /Rect [20 230 220 260] \
             /DA (/Helv 12 Tf 0 g) /AA << {total} >> >>"
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    let button = pressed.map(|uri| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (Go) /F 4 \
             /Rect [20 100 220 160] /AA << /D << /S /URI /URI ({uri}) >> >> >>"
        )
    });
    file_of(&bodies.into_iter().chain(button).collect::<Vec<String>>())
}

/// A file of these objects, numbered from 1.
fn file_of(bodies: &[String]) -> Vec<u8> {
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

fn opened() -> Viewer {
    opened_on(form())
}

fn opened_on(bytes: Vec<u8>) -> Viewer {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DOCUMENT,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
}

fn typed(viewer: &mut Viewer, field: &str, text: &str) -> Vec<Event> {
    viewer
        .handle(Command::Edit(Edit::SetField {
            field: field.into(),
            value: Entered::Text(text.to_owned()),
        }))
        .collect()
}

fn value(viewer: &Viewer, field: &str) -> Option<String> {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        return None;
    };
    fields
        .into_iter()
        .find(|candidate| candidate.name.qualified == field)?
        .value
        .map(|shown| shown.text)
}

fn sentences(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reported {
                page: None, notes, ..
            } => Some(notes.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The decoded normal appearance a save writes for widget `number`.
fn saved_appearance(viewer: &mut Viewer, number: u32) -> String {
    let Some(Event::Saved { bytes, .. }) = viewer
        .handle(Command::Save)
        .find(|event| matches!(event, Event::Saved { .. }))
    else {
        panic!("a save hands the file back");
    };
    let saved = Document::open(bytes).expect("the update reads back");
    let object = saved.get(ObjectId {
        number,
        generation: 0,
    });
    let widget = object.as_dict().expect("a widget");
    let appearances = saved.get_key(widget, "AP");
    let normal = appearances
        .as_dict()
        .map(|appearances| saved.get_key(appearances, "N"))
        .expect("an /AP");
    let stream = normal.as_stream().expect("a stream");
    String::from_utf8_lossy(&saved.decoded_stream_data(stream).expect("decodes")).into_owned()
}

/// Table 197's `/Bl`: a tab out of the field commits it — what the field's script refuses goes
/// back at once, and what it accepts is saved with its format.
///
/// The refusal is the witness that the commit ran: a save draws every value through its format
/// whether or not it was committed, while only a commit puts a refused value back.
#[test]
fn a_tab_out_of_a_field_commits_it() {
    let mut viewer = opened();
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    let Answer::Focus { object, .. } = viewer.query(Query::Focus) else {
        panic!("the first tab focuses the first widget");
    };
    assert_eq!(object.number, 4);
    typed(&mut viewer, "Price1", "-");
    assert_eq!(value(&viewer, "Price1").as_deref(), Some("-"));
    let events: Vec<Event> = viewer.handle(Command::Focused(FocusMove::Next)).collect();
    let said = sentences(&events);
    assert_eq!(said.len(), 1, "{events:?}");
    assert!(said[0].starts_with("Price1: "), "{said:?}");
    assert_eq!(value(&viewer, "Price1").unwrap_or_default(), "");

    typed(&mut viewer, "Price2", "12.5");
    let events: Vec<Event> = viewer.handle(Command::Focused(FocusMove::Next)).collect();
    assert!(sentences(&events).is_empty(), "{events:?}");
    let content = saved_appearance(&mut viewer, 5);
    assert!(content.contains("($12.50) Tj"), "{content}");
    let total = saved_appearance(&mut viewer, 7);
    assert!(total.contains("($12.50) Tj"), "{total}");
}

/// A commit is an entry of the log: the next edit replays it rather than losing it, and an undo
/// takes it back with the typing it committed.
#[test]
fn a_commit_survives_the_next_edit_and_an_undo_takes_it_back() {
    let mut viewer = opened();
    typed(&mut viewer, "Price1", "-");
    viewer
        .handle(Command::CommitField {
            field: "Price1".into(),
            by: Committing::Unstated,
        })
        .for_each(drop);
    typed(&mut viewer, "Price2", "4");
    assert_eq!(
        value(&viewer, "Price1").unwrap_or_default(),
        "",
        "the replay the second edit made refused the first field's value again"
    );
    viewer.handle(Command::Undo).for_each(drop);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price1").unwrap_or_default(),
        "",
        "the commit undone takes the typing it committed with it (ADR 7933)"
    );
    assert_eq!(
        viewer
            .handle(Command::CommitField {
                field: "Price3".into(),
                by: Committing::Unstated,
            })
            .count(),
        0,
        "a field nobody typed into commits nothing and says nothing"
    );
}

/// XFA 3.3 page 402's `commitKey` 0: "The value was not committed (for example, the escape key
/// was pressed)". `Command::CancelField`, a host's Escape, puts back what the field showed before
/// the typing began, with no commit; it is an entry of the log, so the replay an undo makes does
/// not type the abandoned characters again; and a field nobody typed into abandons nothing (ADR 2756).
#[test]
fn an_abandoned_typing_puts_the_field_back_and_survives_the_next_edit() {
    let mut viewer = opened();
    typed(&mut viewer, "Price1", "5");
    viewer
        .handle(Command::CommitField {
            field: "Price1".into(),
            by: Committing::Enter,
        })
        .for_each(drop);
    let committed = value(&viewer, "Price1");
    typed(&mut viewer, "Price1", "9");
    assert_ne!(value(&viewer, "Price1"), committed, "the typing shows");
    let events: Vec<Event> = viewer
        .handle(Command::CancelField {
            field: "Price1".into(),
        })
        .collect();
    assert!(sentences(&events).is_empty(), "{events:?}");
    assert_eq!(
        value(&viewer, "Price1"),
        committed,
        "the typing is abandoned"
    );
    typed(&mut viewer, "Price2", "4");
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price1"),
        committed,
        "the replay an undo makes abandons the typing again"
    );
    assert_eq!(
        viewer
            .handle(Command::CancelField {
                field: "Price3".into(),
            })
            .count(),
        0,
        "a field nobody typed into abandons nothing and says nothing"
    );
}

/// A value the keystroke's commit form refuses goes back, and the window is told why.
#[test]
fn a_refused_commit_is_said_and_the_field_goes_back() {
    let mut viewer = opened();
    typed(&mut viewer, "Price2", "-");
    let events: Vec<Event> = viewer
        .handle(Command::CommitField {
            field: "Price2".into(),
            by: Committing::Unstated,
        })
        .collect();
    let said = sentences(&events);
    assert_eq!(said.len(), 1, "{events:?}");
    assert!(
        said[0].starts_with("Price2: the value entered does not match the format of the field"),
        "{said:?}"
    );
    assert_eq!(value(&viewer, "Price2").unwrap_or_default(), "");
}

/// Table 199's `/K` rejecting a character: said, and no entry of the log.
#[test]
fn a_refused_keystroke_is_said_and_changes_nothing() {
    let mut viewer = opened();
    typed(&mut viewer, "Price3", "7");
    let events = typed(&mut viewer, "Price3", "7x");
    let said = sentences(&events);
    assert_eq!(said.len(), 1, "{events:?}");
    assert!(
        said[0].contains("AFNumber_Keystroke refused \"7x\""),
        "{said:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::NeedsRender(_) | Event::Dirty { .. })),
        "nothing changed, so nothing is drawn again: {events:?}"
    );
    assert_eq!(value(&viewer, "Price3").as_deref(), Some("7"));
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price3").unwrap_or_default(),
        "",
        "one undo takes back the one keystroke the log holds"
    );
}

/// What `Query::Fields` answers a field displays: the characters while they are being typed, Table
/// 199's `/F` applied once they are committed, and the characters where the field states no format
/// — and `value` stays the characters throughout, which is what a host's control holding the
/// keyboard shows (ADR 1604).
///
/// `AFNumber_Format(2, 0, 0, 0, "$", true)` is two decimals, a comma between thousands and the
/// dollar sign before the number, so 12.5 is displayed `$12.50` — the library's own reading of its
/// arguments, held against Adobe's reference by `crates/pdf-model/tests/aform.rs`.
#[test]
fn a_committed_value_is_answered_as_the_field_displays_it() {
    let shown = |viewer: &Viewer, field: &str| {
        let Answer::Fields(fields) = viewer.query(Query::Fields) else {
            panic!("the page has a form");
        };
        let field = fields
            .into_iter()
            .find(|candidate| candidate.name.qualified == field)
            .expect("the field is on the page");
        (field.value.map(|shown| shown.text), field.displayed)
    };
    let mut viewer = opened();
    assert_eq!(
        shown(&viewer, "Price1"),
        (Some(String::new()), Some(String::new())),
        "an empty field displays nothing"
    );
    typed(&mut viewer, "Price1", "12.5");
    assert_eq!(
        shown(&viewer, "Price1"),
        (Some("12.5".to_owned()), Some("12.5".to_owned())),
        "a field being typed into displays as typed"
    );
    viewer
        .handle(Command::CommitField {
            field: "Price1".into(),
            by: Committing::Unstated,
        })
        .for_each(drop);
    assert_eq!(
        shown(&viewer, "Price1"),
        (Some("12.5".to_owned()), Some("$12.50".to_owned()))
    );
    assert_eq!(
        shown(&viewer, "Total"),
        (Some("12.5".to_owned()), Some("$12.50".to_owned())),
        "Table 224's /CO recalculated the total, which displays through its own /F"
    );
}

/// An accessibility node's value is what the field displays — `$12.50` once `12.5` is committed
/// under `AFNumber_Format` — and what a person typed while they are typing, so that the text a
/// screen reader is given is the text whose characters the node places (ADR 1617).
#[test]
fn an_accessible_value_is_the_displayed_one() {
    let accessible = |viewer: &Viewer, field: &str| {
        let Answer::Accessibility(pages) = viewer.query(Query::AccessibilityTree) else {
            panic!("an open document answers the question");
        };
        pages
            .iter()
            .flat_map(|page| page.widgets.iter())
            .find(|node| node.name == field)
            .and_then(|node| node.value.as_ref())
            .map(|shown| shown.text.clone())
    };
    let mut viewer = opened();
    typed(&mut viewer, "Price1", "12.5");
    assert_eq!(
        accessible(&viewer, "Price1").as_deref(),
        Some("12.5"),
        "typing: what was typed"
    );
    viewer
        .handle(Command::CommitField {
            field: "Price1".into(),
            by: Committing::Unstated,
        })
        .for_each(drop);
    assert_eq!(accessible(&viewer, "Price1").as_deref(), Some("$12.50"));
    assert_eq!(
        accessible(&viewer, "Total").as_deref(),
        Some("$12.50"),
        "a calculated field is read as it displays too"
    );
}

/// A field's typing and the commit that ended it are one undo step: an undo never leaves a field
/// typed and uncommitted while the focus is elsewhere, where no `/Bl` would commit it again
/// (ADR 7933). Typing that no commit has ended yet keeps one step per entry.
#[test]
fn an_undo_takes_a_committed_typing_whole() {
    let mut viewer = opened();
    let untouched = value(&viewer, "Price1");
    typed(&mut viewer, "Price1", "1");
    typed(&mut viewer, "Price1", "12");
    let commit = |viewer: &mut Viewer, field: &str| {
        viewer
            .handle(Command::CommitField {
                field: field.into(),
                by: Committing::Unstated,
            })
            .for_each(drop);
    };
    commit(&mut viewer, "Price1");
    let committed = value(&viewer, "Price1");
    assert_eq!(committed.as_deref(), Some("12"));
    typed(&mut viewer, "Price2", "4");
    typed(&mut viewer, "Price2", "45");
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price2").as_deref(),
        Some("4"),
        "typing nothing has committed is undone a keystroke at a time"
    );
    commit(&mut viewer, "Price2");
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price2"),
        untouched,
        "the second field's typing and commit, whole"
    );
    assert_eq!(value(&viewer, "Price1"), committed);
    viewer.handle(Command::Undo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price1"),
        untouched,
        "the first field's, whole"
    );
    let last: Vec<_> = viewer.handle(Command::Undo).collect();
    assert!(
        matches!(last[..], [Event::PassedNoEdit { .. }]),
        "nothing is left to undo: the typing and its commit were one step"
    );
    viewer.handle(Command::Redo).for_each(drop);
    assert_eq!(
        value(&viewer, "Price1"),
        committed,
        "a redo puts the typing back committed"
    );
}

/// Table 200's `/WS` is performed "before saving the document", and what makes typed characters a
/// field's value is the commit (ADR 1592): a save while a field holds typing commits it first, so the
/// total `/CO` calculates from it is written as it now stands (ADR 7935).
#[test]
fn a_save_commits_the_typing_in_progress() {
    let mut viewer = opened();
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    typed(&mut viewer, "Price1", "5");
    let total = saved_appearance(&mut viewer, 7);
    assert!(total.contains("($5.00) Tj"), "{total}");
    let Answer::Focus { object, .. } = viewer.query(Query::Focus) else {
        panic!("the focus stays where it was");
    };
    assert_eq!(object.number, 4, "the save does not move the focus");
}

/// Where the press lands, in the window's device pixels, for a point of page one's user space.
fn at(viewer: &Viewer, x: f32, y: f32) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("page one has a geometry");
    };
    (
        geometry.origin.0 + x * geometry.scale,
        geometry.origin.1 + (geometry.page.height - y) * geometry.scale,
    )
}

/// A press on a second widget is where the first loses the focus, so the first's `/Bl` and the
/// commit it carries come before the second's `/D` (ADR 7936): the commit's refusal is said before
/// the URI the `/D` opens is handed over.
#[test]
fn a_press_elsewhere_commits_the_field_before_the_new_widget_s_down() {
    let mut viewer = opened_on(form_with(Some("https://example.org/")));
    viewer
        .handle(Command::Focused(FocusMove::Next))
        .for_each(drop);
    typed(&mut viewer, "Price1", "-");
    let events: Vec<Event> = viewer
        .handle(Command::Pointer {
            at: at(&viewer, 120.0, 130.0),
            action: viewer_core::PointerAction::Pressed,
        })
        .collect();
    let refused = events.iter().position(|event| {
        matches!(event, Event::Reported { page: None, notes, .. }
            if notes.iter().any(|note| note.starts_with("Price1: ")))
    });
    let opened = events
        .iter()
        .position(|event| matches!(event, Event::OpenUri { .. }));
    assert!(
        refused.is_some() && opened.is_some() && refused < opened,
        "{events:?}"
    );
}

/// Table 231's bit 24 leaves out what a full field has no room for, and each time is said: the
/// second paste cut like the first is cut as much. An undo and a redo replay entries that were told
/// of when they were made, and say nothing (ADR 10107). §14.9.3 has the field called by its `/TU`.
#[test]
fn every_entry_a_full_field_cuts_is_said_and_no_replay_says_it() {
    let field = |entries: &str| {
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [4 0 R] >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Tx /T (code) /TU (Postal code) /F 4 \
                 /MaxLen 5 /V (ABCDE) /Rect [20 20 220 50] /DA (/Helv 12 Tf 0 g) {entries} >>"
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        ])
    };
    let mut viewer = opened_on(field(""));
    for paste in ["the first paste", "the second"] {
        let said = sentences(&typed(&mut viewer, "code", "ABCDExy"));
        assert_eq!(said.len(), 1, "{paste}: {said:?}");
        assert!(
            said.iter()
                .all(|one| one.starts_with("Postal code: ") && one.contains(" 2 of the characters")),
            "{said:?}"
        );
    }
    assert_eq!(value(&viewer, "code").as_deref(), Some("ABCDE"));
    for command in [Command::Undo, Command::Redo] {
        let events: Vec<Event> = viewer.handle(command).collect();
        assert_eq!(sentences(&events), [] as [String; 0]);
    }
}
