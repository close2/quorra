//! The pointer on the confined window, against the in-process viewer (ADR 5101): a link clicked, a
//! drag over text and a click on a form field come to the same thing on either side of the pipe.
//!
//! **The in-process side is a `viewer_core::Viewer` given the window's own commands** — its
//! viewport, the reader's levels, the open and each `Command::Pointer` — because that viewer is
//! what the in-process window asks (`WindowState::viewer`), and the decisions both windows take
//! over its answers are `viewer-host`'s, one function each: [`viewer_host::Under::at`] for the
//! cursor, [`viewer_host::field_at`] for a field, [`viewer_host::link`] for a URI. Comparing the
//! two viewers' answers through those functions is comparing the two windows' behaviour without
//! a second toolkit window on the same display.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use viewer_core::{Answer, Command, Event, PointerAction, Query, Viewer};
use viewer_host::answering::Answering;

use super::shown_of_the_worker;
use super::{a_window, shown, turn_until, written};
use crate::confined::{ConfinedWindow, DOCUMENT};

/// The URI §12.6.4.8's link names; absolute, so resolving it against the file changes nothing.
const URI: &str = "https://example.org/confined";

/// Two pages of 300 by 200 points. Page one holds a line of text (baseline 100, 24 points of
/// Helvetica from x 20), a §12.5.6.5 link with a URI action over [20 20 120 50], one with a
/// destination on page two over [160 20 280 50], and a text field's widget named `name`, whose
/// Table 226 `/TU` is "Your name", over [160 140 280 180], with the `/DA` §12.7.4.3 requires
/// for its value's appearance. Page two is empty.
fn a_page_to_point_at() -> Vec<u8> {
    let content = "BT /F1 24 Tf 20 100 Td (Hello confined) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] /DR << /Font << /F1 3 0 R >> \
         >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Count 2 /Kids [4 0 R 5 0 R] >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Resources << /Font << /F1 3 0 R \
         >> >> /Contents 9 0 R /Annots [6 0 R 7 0 R 8 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>".to_owned(),
        format!(
            "<< /Type /Annot /Subtype /Link /Rect [20 20 120 50] /Border [0 0 0] /A << /S /URI \
             /URI ({URI}) >> >>"
        ),
        "<< /Type /Annot /Subtype /Link /Rect [160 20 280 50] /Border [0 0 0] /Dest [5 0 R /Fit] \
         >>"
        .to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /TU (Your name) /V (Ada) /F 4 \
         /DA (/F1 12 Tf 0 g) \
         /Rect [160 140 280 180] /P 4 0 R >>"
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

/// The confined window on `path` with page one shown, and an in-process viewer given the same
/// viewport, levels and document.
pub(super) fn both_sides(path: &Path) -> (Rc<RefCell<ConfinedWindow>>, Viewer) {
    let window = a_window(path);
    turn_until(&window, "showed page one", |window| {
        window.viewport.is_some() && shown(window, 0)
    });
    let (width, height, scale) = window
        .borrow()
        .viewport
        .expect("the window was sized before page one was shown");
    let mut viewer = Viewer::new(width, height, scale);
    let commands = [
        Command::Restrict(viewer_core::RestrictionScope::Window(
            viewer_core::RestrictionPolicy::uniform(viewer_core::RestrictionLevel::Off),
        )),
        Command::Open {
            id: DOCUMENT,
            bytes: pdf_syntax::FileBytes::on_disk(path).expect("the test's document reads"),
            password: None,
            fragment: None,
        },
    ];
    for command in commands {
        let _ = viewer.handle(command).count();
    }
    // The courier asks for the frame after every batch, so the in-process viewer is asked too.
    let _ = viewer.query(Query::Frame);
    (window, viewer)
}

/// A point of page one in user space, in device pixels of the in-process viewer's viewport.
pub(super) fn on_page_one(viewer: &Viewer, (u, v): (f32, f32)) -> (f32, f32) {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is shown in the in-process viewer");
    };
    (
        geometry.origin.0 + u * geometry.scale,
        geometry.origin.1 + (geometry.page.height - v) * geometry.scale,
    )
}

/// The pointer at `at` (device pixels) told to both sides, the confined window in its own logical
/// pixels as GTK would; the in-process viewer's events are returned.
pub(super) fn point(
    window: &Rc<RefCell<ConfinedWindow>>,
    viewer: &mut Viewer,
    at: (f32, f32),
    action: PointerAction,
) -> Vec<Event> {
    let scale = f64::from(window.borrow().viewport.map_or(1.0, |viewport| viewport.2));
    window
        .borrow_mut()
        .pointer(f64::from(at.0) / scale, f64::from(at.1) / scale, action);
    viewer.handle(Command::Pointer { at, action }).collect()
}

/// The pointer moved to `at` on both sides, and the window has heard the worker's answers there.
///
/// **Told again where the display moved it**: `xvfb-run` gives every test process of a run one
/// display, so another test's window opening over this one, or closing, sends this window the
/// display's own crossing — a leave, which forgets the point, or an enter at the display's real
/// pointer, which replaces it. The window is right to follow those; the test says its point again
/// once the window is idle and heard about another. The gestures after a hover are sent without
/// turning the loop, so nothing from the display reaches the window between the two.
pub(super) fn hover(window: &Rc<RefCell<ConfinedWindow>>, viewer: &mut Viewer, at: (f32, f32)) {
    let _ = point(window, viewer, at, PointerAction::Moved);
    let began = std::time::Instant::now();
    loop {
        turn_until(window, "answered the pointer's batch", |window| {
            window
                .worker
                .as_ref()
                .is_some_and(|worker| worker.waits_since().is_none())
        });
        // Both halves: a leave the display sent after the answer forgets the window's point and
        // shows nothing under it, while the answer it heard still names the point.
        let held = window.borrow().pointer == Some(at);
        if held
            && window
                .borrow()
                .heard
                .pointed()
                .is_some_and(|pointed| pointed.at == at)
        {
            return;
        }
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the confined window never heard the worker about the pointer's point"
        );
        let _ = point(window, viewer, at, PointerAction::Moved);
    }
}

/// **A link is the same link through the worker** (ADRs 5101, 5102): over each link both viewers
/// say a press would follow it, and the window shows the link's cursor; a click on the URI's link
/// hands the in-process viewer `Event::OpenUri`, and the confined window carries the same URI out
/// at the reader's level (here *refuse*) in the in-process window's sentence; a click on the
/// destination's link turns both to page two.
#[gtk4::test]
fn a_link_clicked_through_the_worker_is_followed_as_in_process() {
    let path = written("link", &a_page_to_point_at());
    let (window, mut viewer) = both_sides(&path);
    let on_the_uri = on_page_one(&viewer, (70.0, 35.0));
    hover(&window, &mut viewer, on_the_uri);
    assert_eq!(
        viewer_host::Under::at(&window.borrow().heard, on_the_uri),
        viewer_host::Under::at(&viewer, on_the_uri),
    );
    assert_eq!(window.borrow().under, viewer_host::Under::Link);
    let _ = point(&window, &mut viewer, on_the_uri, PointerAction::Pressed);
    let events = point(&window, &mut viewer, on_the_uri, PointerAction::Released);
    let handed: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            Event::OpenUri { uri, .. } => Some(uri.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(handed, [URI], "the in-process viewer hands the URI over");
    let viewer_host::Link::Say(note) = viewer_host::link(
        &viewer_host::resolve_uri(Some(&path), URI),
        viewer_host::Links::Refuse,
    ) else {
        panic!("the refuse level answers with a sentence");
    };
    let note = shown_of_the_worker(note);
    turn_until(
        &window,
        "carried the URI out at the reader's level",
        |window| window.said.as_deref() == Some(note.as_str()),
    );
    let to_page_two = on_page_one(&viewer, (220.0, 35.0));
    hover(&window, &mut viewer, to_page_two);
    assert_eq!(window.borrow().under, viewer_host::Under::Link);
    let _ = point(&window, &mut viewer, to_page_two, PointerAction::Pressed);
    let _ = point(&window, &mut viewer, to_page_two, PointerAction::Released);
    assert!(
        matches!(
            viewer.query(Query::CurrentPage),
            Answer::Page { index: 1, .. }
        ),
        "the in-process viewer followed the destination"
    );
    turn_until(&window, "turned to page two", |window| {
        window.at.as_ref().is_some_and(|at| at.0 == 1)
    });
    let _ = std::fs::remove_file(&path);
}

/// **A drag over the text selects the same text through the worker** (ADR 5101): over the line
/// both viewers say a press would start a selection and the window shows the text cursor; a press,
/// a drag and a release across it leave both viewers holding the same text and the same shapes,
/// and the window draws those shapes.
#[gtk4::test]
fn a_drag_selects_the_same_text_through_the_worker() {
    let path = written("drag", &a_page_to_point_at());
    let (window, mut viewer) = both_sides(&path);
    let from = on_page_one(&viewer, (21.0, 108.0));
    let to = on_page_one(&viewer, (100.0, 108.0));
    let end = on_page_one(&viewer, (190.0, 108.0));
    hover(&window, &mut viewer, from);
    assert_eq!(
        viewer_host::Under::at(&window.borrow().heard, from),
        viewer_host::Under::at(&viewer, from),
    );
    assert_eq!(window.borrow().under, viewer_host::Under::Text);
    let _ = point(&window, &mut viewer, from, PointerAction::Pressed);
    let _ = point(&window, &mut viewer, to, PointerAction::Dragged);
    let _ = point(&window, &mut viewer, end, PointerAction::Dragged);
    let _ = point(&window, &mut viewer, end, PointerAction::Released);
    let Answer::Selected(in_process) = Answering::query(&viewer, Query::Selection) else {
        panic!("the drag selected text in the in-process viewer");
    };
    assert!(
        in_process.text.contains("Hello"),
        "the drag selected the line: {:?}",
        in_process.text
    );
    let expected = (in_process.text.to_string(), in_process.quads.clone());
    turn_until(&window, "heard the same selection", |window| {
        matches!(
            window.heard.query(Query::Selection),
            Answer::Selected(selected)
                if (selected.text.as_ref(), &selected.quads) == (expected.0.as_str(), &expected.1)
        )
    });
    assert_eq!(
        window.borrow().chrome.borrow().selection(),
        expected.1.as_slice(),
        "the window draws the worker's shapes"
    );
    let _ = std::fs::remove_file(&path);
}

/// **A form field's widget names the same field through the worker** (ADR 5101): the field the
/// worker says is under the point is the field the in-process viewer says is, with Table 226's
/// `/TU` as §14.9.3's name to show, and the confined window has put the in-process window's
/// control over it, showing the value the worker read (ADR 5141); off the widget neither viewer
/// names a field.
#[gtk4::test]
fn a_click_on_a_field_names_the_same_field_through_the_worker() {
    let path = written("field", &a_page_to_point_at());
    let (window, mut viewer) = both_sides(&path);
    let on_the_field = on_page_one(&viewer, (220.0, 160.0));
    hover(&window, &mut viewer, on_the_field);
    let in_process = viewer_host::field_at(&viewer, on_the_field);
    assert_eq!(
        in_process.as_ref().map(|name| name.shown().into_owned()),
        Some("Your name".to_owned())
    );
    assert_eq!(
        viewer_host::field_at(&window.borrow().heard, on_the_field),
        in_process
    );
    let entry = super::filling::control::<gtk4::Entry>(&window, "name");
    assert_eq!(gtk4::prelude::EditableExt::text(&entry), "Ada");
    let off_the_field = on_page_one(&viewer, (220.0, 100.0));
    hover(&window, &mut viewer, off_the_field);
    assert_eq!(viewer_host::field_at(&viewer, off_the_field), None);
    assert_eq!(
        viewer_host::field_at(&window.borrow().heard, off_the_field),
        None
    );
    let _ = std::fs::remove_file(&path);
}
