//! A press on one of §12.7's controls told to the worker's viewer, and a note's text typed into its
//! window through the worker, against the in-process viewer given the same commands (ADR 5165).

use gtk4::prelude::*;
use viewer_core::{Command, Edit, Event, PointerAction};

use super::filling::{a_form, click, control, give, popups_placed, settled};
use super::pointer::{both_sides, on_page_one};
use super::{turn_until, written};
use crate::confined::ConfinedWindow;

/// Two pages of 300 by 200 points; page one holds a text field `name` (`/V` Ada) over
/// [160 140 280 180] whose Table 194 `/AA` gives its `/D` entry — "an action that shall be
/// performed when the mouse button is pressed inside the annotation's active area" — a §12.6.4.2
/// go-to of page two.
pub(super) fn a_field_that_turns_the_page() -> Vec<u8> {
    let content = "BT /F1 24 Tf 20 100 Td (Press the field) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /DR << /Font << /F1 3 0 R \
         >> >> /DA (/F1 12 Tf 0 g) >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 2 /Kids [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 3 0 R \
         >> >> /Contents 7 0 R /Annots [6 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /DA (/F1 12 Tf 0 g) \
         /Rect [160 140 280 180] /P 4 0 R /AA << /D << /S /GoTo /D [5 0 R /Fit] >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
    ];
    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(
            format!("{} 0 obj\n{body}\nendobj\n", index.saturating_add(1)).as_bytes(),
        );
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    out.extend_from_slice(format!("xref\n0 {size}\n0000000000 65535 f \n").as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

/// What a window has told its worker or holds for it: a command dispatched moves the held count,
/// or sends a batch and makes the worker busy; a pointer's command also moves the pointer.
fn told(window: &ConfinedWindow) -> (usize, bool, Option<(f32, f32)>) {
    (
        window.held.len(),
        window.worker.as_ref().is_some_and(|worker| worker.busy),
        window.pointer,
    )
}

/// **A press on a field's control runs the widget's `/D` in the worker, as in process** (ADR 5165):
/// the entry the window placed takes the press, and the press and its release are told to the
/// worker's viewer as the pointer's own, as `Host::pointer_through_a_control` tells the in-process
/// one, so §12.6.3's `/D` go-to turns both viewers to page two. A press beside the control is
/// the page's, and is not told twice.
#[gtk4::test]
fn a_press_on_a_control_runs_the_widget_s_down_action_through_the_worker() {
    let path = written("pressed", &a_field_that_turns_the_page());
    let (window, mut viewer) = both_sides(&path);
    let entry = control::<gtk4::Entry>(&window, "name");
    settled(&window);
    turn_until(&window, "allocated the field's control", |_| {
        entry.width() > 0 && entry.is_mapped()
    });
    let overlay = window.borrow().overlay.clone();
    let inside = entry
        .compute_point(&overlay, &gtk4::graphene::Point::new(4.0, 4.0))
        .expect("the entry is in the overlay");
    let (x, y) = (f64::from(inside.x()), f64::from(inside.y()));
    // Beside the control, on the page: not the control's press, so nothing is told for it. Read
    // as what the window has told or holds just before and just after, with no turn of the loop
    // between: the display's one pointer is every test window's, and a crossing as another test's
    // window maps or unmaps is told as a move at any turn, and waits in `held` while a batch is
    // out (ADR 7765).
    let before = told(&window.borrow());
    window
        .borrow_mut()
        .pointer_through_a_control(4.0, 4.0, PointerAction::Pressed);
    assert!(!window.borrow().on_a_control.is_down());
    assert_eq!(
        told(&window.borrow()),
        before,
        "a press beside the control is not told to the worker"
    );
    window
        .borrow_mut()
        .pointer_through_a_control(x, y, PointerAction::Pressed);
    window
        .borrow_mut()
        .pointer_through_a_control(x, y, PointerAction::Released);
    let scale = f64::from(window.borrow().viewport.map_or(1.0, |viewport| viewport.2));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a point inside the window is far inside f32's exact integer range"
    )]
    let at = ((x * scale) as f32, (y * scale) as f32);
    let mut events: Vec<Event> = viewer
        .handle(Command::Pointer {
            at,
            action: PointerAction::Pressed,
        })
        .collect();
    events.extend(viewer.handle(Command::Pointer {
        at,
        action: PointerAction::Released,
    }));
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PageChanged { index: 1, .. })),
        "the in-process viewer runs the widget's /D: {events:?}"
    );
    turn_until(&window, "turned to page two through the worker", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
    });
    let _ = std::fs::remove_file(&path);
}

/// **A note's text typed into its window is the worker's note, as in process** (ADR 5165): with
/// the note's §12.5.6.14 window open, a press on it gives the in-process window's editor in its
/// place, holding Table 166's `/Contents`; the text typed is sent as `Edit::SetNoteText`, the
/// in-process viewer is given the same edit, and both answer the same open window, with the
/// typed text, while the editor keeps the keyboard; a return typed is a carriage return in both.
#[gtk4::test]
fn a_note_s_text_typed_through_the_worker_is_the_note_s_text_as_in_process() {
    let path = written("noted", &a_form());
    let (window, mut viewer) = both_sides(&path);
    settled(&window);
    let on_the_note = on_page_one(&viewer, (22.0, 172.0));
    click(&window, &mut viewer, on_the_note);
    turn_until(&window, "showed the note's window", |window| {
        popups_placed(window) == 1
    });
    settled(&window);
    let opened = viewer_host::popup::open(&viewer);
    let note = opened
        .first()
        .and_then(|window| window.note)
        .expect("the open window's text is a note a person may retype");
    let (x, y, width, height) = viewer_host::bounds(opened[0].quad);
    let scale = f64::from(window.borrow().viewport.map_or(1.0, |viewport| viewport.2));
    let middle = (
        f64::from(x + width / 2.0) / scale,
        f64::from(y + height / 2.0) / scale,
    );
    window
        .borrow_mut()
        .pointer(middle.0, middle.1, PointerAction::Pressed);
    window
        .borrow_mut()
        .pointer(middle.0, middle.1, PointerAction::Released);
    let opening = format!(
        "typing into the text note {} {} ",
        note.number, note.generation
    );
    assert!(
        window
            .borrow()
            .said
            .as_deref()
            .is_some_and(|said| said.starts_with(&opening)),
        "the window names the note it is typing into"
    );
    let buffer = window
        .borrow()
        .note_editor
        .as_ref()
        .expect("a press on the note's window gives it an editor")
        .buffer();
    assert_eq!(
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .as_str(),
        "A note through the pipe"
    );
    let typed = "Retyped through the pipe";
    buffer.set_text(typed);
    give(
        &mut viewer,
        vec![Command::Edit(Edit::SetNoteText {
            annotation: note,
            text: typed.to_owned(),
        })],
    );
    let in_process = viewer_host::popup::open(&viewer);
    assert_eq!(in_process[0].text.as_deref(), Some(typed));
    turn_until(&window, "heard the note take the typed text", |window| {
        viewer_host::popup::open(&window.heard)
            .first()
            .is_some_and(|open| open.text.as_deref() == Some(typed))
    });
    settled(&window);
    assert_eq!(viewer_host::popup::open(&window.borrow().heard), in_process);
    assert!(
        window
            .borrow()
            .note_editor
            .as_ref()
            .is_some_and(|editor| editor.note == note),
        "the editor stays over the window it is typing into"
    );
    // §12.5.6.2 as Issue #90 corrects it: "When providing the Contents key, if separating text
    // into paragraphs, a CARRIAGE RETURN (0Dh) shall be used". A return typed into the editor is
    // its own line feed, and the note both viewers then hold has a carriage return there (ADR
    // 5533).
    buffer.set_text("one\ntwo");
    give(
        &mut viewer,
        vec![Command::Edit(Edit::SetNoteText {
            annotation: note,
            text: "one\ntwo".to_owned(),
        })],
    );
    let in_process = viewer_host::popup::open(&viewer);
    assert_eq!(in_process[0].text.as_deref(), Some("one\rtwo"));
    turn_until(&window, "heard the note's paragraphs written", |window| {
        viewer_host::popup::open(&window.heard)
            .first()
            .is_some_and(|open| open.text.as_deref() == Some("one\rtwo"))
    });
    // 3174-H24: an undo that does not come from the editor is shown in it, and the next key adds to
    // the note's words and not to the ones taken back.
    let shows = || {
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .to_string()
    };
    window.borrow_mut().dispatch(Command::Undo);
    turn_until(&window, "showed the undone note in its editor", |window| {
        shows() != "one\ntwo"
            && viewer_host::popup::open(&window.heard)
                .first()
                .is_some_and(|open| open.text.as_deref() == Some(shows().as_str()))
    });
    let more = format!("{}!", shows());
    buffer.insert(&mut buffer.end_iter(), "!");
    turn_until(&window, "heard the key after the undo", |window| {
        viewer_host::popup::open(&window.heard)
            .first()
            .is_some_and(|open| open.text.as_deref() == Some(more.as_str()))
    });
    let _ = std::fs::remove_file(&path);
}
