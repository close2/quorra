//! `t`'s free text and a file carried to a page in a `quorra_window`, driven through the window's
//! own key and pointer entry points as the Windows host drives them (ADR 8430): §12.5.6.6's
//! annotation is made over the rectangle drawn and says what was typed into it (Table 166's
//! `/Contents`), §12.5.6.15's annotation is put on the page at the press, and none of the presses
//! reaches the page.

use viewer_core::{Answer, Holding, PointerAction, Query};
use viewer_host::{Key, Modifiers};

use super::arranging_tests::{agree, bounds, document};
use super::{ActKind, OwedKind, Window};
use crate::Status;

/// A window on a page of 300 by 300 points, sized, with nothing the document restricts.
fn opened(name: &str) -> Window {
    let path = std::env::temp_dir().join(format!(
        "quorra-annotating-{name}-{}.pdf",
        std::process::id()
    ));
    document(&path);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    window
}

/// The point `(u, v)` of page one's default user space, in device pixels of the viewport.
fn on_page(window: &Window, (u, v): (f32, f32)) -> (f32, f32) {
    let Answer::Geometry(geometry) = window.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is shown");
    };
    (
        geometry.origin.0 + u * geometry.scale,
        geometry.origin.1 + (geometry.page.height - v) * geometry.scale,
    )
}

/// What the editor the window owes says, where it owes one.
fn editor_owed(window: &mut Window) -> Option<String> {
    let owed = window.take_owed();
    (0..owed.len())
        .find(|&index| owed.kind(index) == Some(OwedKind::FreeText))
        .map(|index| owed.text(index).expect("the editor's text").to_owned())
}

/// What the window owed to say, joined.
fn said(window: &mut Window) -> String {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|&index| owed.kind(index) == Some(OwedKind::Said))
        .filter_map(|index| owed.text(index).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

/// **`t` through the key table, then a drag, makes the annotation over the rectangle and owes its
/// editor**; the answer is what it says, and a press on it owes the editor again on that text.
#[test]
fn a_free_text_is_drawn_typed_and_typed_again_through_the_window() {
    let mut window = opened("free-text");
    assert!(matches!(
        window.press(Key::T, Modifiers::NONE).0,
        ActKind::Nothing
    ));
    assert!(window.state.showing.annotating.is_armed());
    let from = on_page(&window, (180.0, 280.0));
    let to = on_page(&window, (280.0, 200.0));
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    assert!(!window.pointer(from, PointerAction::Pressed));
    assert!(!window.pointer(to, PointerAction::Dragged));
    assert!(!window.pointer(to, PointerAction::Released));
    assert!(!window.state.showing.annotating.is_armed());
    assert_eq!(editor_owed(&mut window).as_deref(), Some(""));
    let Answer::Annotation { quad, .. } = window
        .state
        .viewer
        .query(Query::Annotation(Holding::At(middle)))
    else {
        panic!("the free text annotation is on the page");
    };
    let expected = (from.0, from.1, to.0, to.1);
    assert!(
        agree(bounds(quad), expected),
        "{:?} spans the drag {expected:?}",
        bounds(quad)
    );

    window
        .free_text_typed(Some("typed through the window"))
        .expect("the editor was owed");
    let Answer::FreeText { text, .. } = window.state.viewer.query(Query::FreeTextAt { at: middle })
    else {
        panic!("the annotation answers at its middle");
    };
    assert_eq!(text, "typed through the window");

    assert!(!window.pointer(middle, PointerAction::Pressed));
    assert!(!window.pointer(middle, PointerAction::Released));
    assert_eq!(
        editor_owed(&mut window).as_deref(),
        Some("typed through the window")
    );
    window.free_text_typed(None).expect("the editor was up");
    assert_eq!(window.free_text_typed(None), Err(Status::NoAnswer));
}

/// **A file the caller's chooser named is read here and carried to the next press**, where
/// §12.5.6.15's annotation is put; one for the document goes into §7.7.4's tree at once; a path
/// that names no file is said and carries nothing.
#[test]
fn a_carried_file_is_placed_where_the_next_press_is_through_the_window() {
    let mut window = opened("attach");
    window.attach_chosen(&std::env::temp_dir(), true);
    assert!(said(&mut window).contains("is not a file"));
    assert!(!window.state.showing.annotating.is_armed());

    let dirty =
        |window: &Window| matches!(window.state.viewer.query(Query::Dirty), Answer::Dirty(true));
    let file = std::env::temp_dir().join(format!("quorra-carried-{}.txt", std::process::id()));
    std::fs::write(&file, b"carried by the window\n").expect("the test's file writes");
    window.attach_chosen(&file, true);
    assert!(window.state.showing.annotating.is_armed());
    assert!(!dirty(&window), "nothing is placed before the press");
    let at = on_page(&window, (220.0, 60.0));
    assert!(!window.pointer(at, PointerAction::Pressed));
    assert!(!window.pointer(at, PointerAction::Released));
    assert!(!window.state.showing.annotating.is_armed());
    // §12.5.6.15's file is the annotation's rather than §7.7.4's tree's, so the press is seen in
    // the edit log and on the page rather than in `Query::Attachments`' list.
    assert!(dirty(&window), "the press placed the file");
    assert_eq!(
        viewer_host::attaching::detachable(&window.state.viewer),
        Vec::<String>::new()
    );
    let placed = [(4.0, 4.0), (4.0, -4.0), (-4.0, 4.0), (-4.0, -4.0)]
        .into_iter()
        .any(|(dx, dy)| {
            matches!(
                window
                    .state
                    .viewer
                    .query(Query::Annotation(Holding::At((at.0 + dx, at.1 + dy)))),
                Answer::Annotation { .. }
            )
        });
    assert!(placed, "the file attachment annotation is at the press");

    let _ = std::fs::remove_file(&file);
    // Another name: the annotation's file already holds this one, and §7.9.6's keys do not overlap.
    let filed = std::env::temp_dir().join(format!("quorra-filed-{}.txt", std::process::id()));
    std::fs::write(&filed, b"filed by the window\n").expect("the test's file writes");
    window.attach_chosen(&filed, false);
    let _ = std::fs::remove_file(&filed);
    let name = filed
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .expect("the test's file has a name");
    assert_eq!(
        viewer_host::attaching::detachable(&window.state.viewer),
        vec![name],
        "a file for the document is filed in its tree at once"
    );
}

/// **A file goes into the document its chooser was opened over** (ADR 10011): chosen once a second
/// document is in front, it is attached to neither, carried to no press, and the window says why;
/// back in front, the first takes it.
#[test]
fn a_file_chosen_for_one_document_goes_into_no_other_through_the_window() {
    let mut window = opened("attach-first");
    let filed = std::env::temp_dir().join(format!("quorra-meant-{}.txt", std::process::id()));
    std::fs::write(&filed, b"meant for the first\n").expect("the test's file writes");
    let beside = std::env::temp_dir().join(format!(
        "quorra-annotating-attach-second-{}.pdf",
        std::process::id()
    ));
    document(&beside);
    let first = window.document_shown();
    window.open_beside(&beside);
    assert_ne!(
        window.document_shown(),
        first,
        "control: the second is in front"
    );
    for to_page in [false, true] {
        let _ = said(&mut window);
        window.attach_chosen_for(first, &filed, to_page);
        assert_eq!(said(&mut window), viewer_host::attaching::ASKED_OF_ANOTHER);
        assert!(!window.state.showing.annotating.is_armed());
    }
    let filed_in = |window: &mut Window, tab| {
        window.choose_document(tab).expect("a tab");
        viewer_host::attaching::detachable(&window.state.viewer).len()
    };
    assert_eq!((filed_in(&mut window, 1), filed_in(&mut window, 0)), (0, 0));
    assert_eq!(
        window.document_shown(),
        first,
        "the same file, in front again"
    );
    window.attach_chosen_for(first, &filed, false);
    assert_eq!((filed_in(&mut window, 0), filed_in(&mut window, 1)), (1, 0));
    let _ = std::fs::remove_file(&filed);
    let _ = std::fs::remove_file(&beside);
}

/// **A removal is answered for the file it was offered for** (ADR 9743): two documents each with an
/// attachment of one name, the first's offered and answered once the second is in front, lose
/// nothing and the window says why.
#[test]
fn a_removal_offered_for_one_document_takes_nothing_out_of_another() {
    let mut window = opened("detach-first");
    let filed = std::env::temp_dir().join(format!("quorra-both-{}.txt", std::process::id()));
    std::fs::write(&filed, b"attached to both\n").expect("the test's file writes");
    window.attach_chosen(&filed, false);
    let beside = std::env::temp_dir().join(format!(
        "quorra-annotating-detach-second-{}.pdf",
        std::process::id()
    ));
    document(&beside);
    window.open_beside(&beside);
    window.attach_chosen(&filed, false);
    window.choose_document(0).expect("the first tab");
    assert_eq!(window.offer_detach(), 1);
    window.choose_document(1).expect("the second tab");
    let _ = said(&mut window);
    window.detach_offered(0).expect("the offer is answered");
    assert_eq!(
        said(&mut window),
        viewer_host::attaching::OFFERED_BY_ANOTHER
    );
    for tab in [1, 0] {
        window.choose_document(tab).expect("a tab");
        assert_eq!(
            viewer_host::attaching::detachable(&window.state.viewer).len(),
            1,
            "tab {tab} keeps its file"
        );
    }
    let _ = std::fs::remove_file(&filed);
    let _ = std::fs::remove_file(&beside);
}

/// **A removal is offered as the window's list and answered by position** (ADR 8494): the names
/// offered are the ones an in-process viewer given the same edit lists, a position past them is
/// out of range, the one chosen is `Edit::Detach` — after which the window's list is the in-process
/// viewer's again, empty — and an offer with nothing to remove is said and counts zero.
#[test]
fn an_attached_file_is_removed_through_the_window_as_in_process() {
    let mut window = opened("detach");
    assert_eq!(window.detach_offered(0), Err(Status::NoAnswer));
    let filed = std::env::temp_dir().join(format!("quorra-removed-{}.txt", std::process::id()));
    std::fs::write(&filed, b"removed by the window\n").expect("the test's file writes");
    window.attach_chosen(&filed, false);
    // The witness: a second window's in-process viewer on the same page, given the same edits.
    let mut witness = opened("detach-witness");
    let in_process = &mut witness.state.viewer;
    let chosen = viewer_host::attaching::read_to_attach(&filed).expect("the test's file reads");
    let _ = std::fs::remove_file(&filed);
    let _ = in_process
        .handle(chosen.into_command(viewer_core::AttachHome::Document))
        .count();
    let expected = viewer_host::attaching::detachable(in_process);
    assert_eq!(expected.len(), 1, "the in-process tree holds the file");

    assert_eq!(window.offer_detach(), expected.len());
    let offered: Vec<String> = (0..expected.len())
        .map(|index| window.detachable(index).map(str::to_owned))
        .collect::<Result<_, _>>()
        .expect("each offered name reads");
    assert_eq!(offered, expected, "the window offers the in-process list");
    assert_eq!(window.detachable(expected.len()), Err(Status::OutOfRange));
    assert_eq!(
        window.detach_offered(expected.len()),
        Err(Status::OutOfRange)
    );
    window
        .detach_offered(0)
        .expect("the offered file is removed");
    for name in &expected {
        let _ = in_process
            .handle(viewer_core::Command::Edit(viewer_core::Edit::Detach {
                name: name.clone(),
            }))
            .count();
    }
    assert_eq!(
        viewer_host::attaching::detachable(&window.state.viewer),
        viewer_host::attaching::detachable(in_process),
    );
    assert_eq!(
        window.detach_offered(0),
        Err(Status::NoAnswer),
        "the offer closed"
    );

    let _ = window.take_owed();
    assert_eq!(window.offer_detach(), 0);
    assert!(said(&mut window).contains(viewer_host::attaching::NOTHING_TO_DETACH));
}
