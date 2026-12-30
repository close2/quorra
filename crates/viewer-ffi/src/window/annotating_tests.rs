//! `t`'s free text and a file carried to a page in a `quorra_window`, driven through the window's
//! own key and pointer entry points as the Windows host drives them (ADR 8430): §12.5.6.6's
//! annotation is made over the rectangle drawn and says what was typed into it (Table 166's
//! `/Contents`), §12.5.6.15's annotation is put on the page at the press, and none of the presses
//! reaches the page.

use std::fmt::Write as _;

use pdf_model::viewer_preferences::PageLayout;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Holding, PointerAction, Query, Zoom};
use viewer_host::native_window::NativeWindow as _;
use viewer_host::{Key, Modifiers};

use super::arranging_tests::{agree, bounds, document};
use super::in_order_tests::something_waits;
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
    assert_eq!(names(&window.state.viewer), Vec::<String>::new());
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
        names(&window.state.viewer),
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
        names(&window.state.viewer).len()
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
            names(&window.state.viewer).len(),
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
    let expected = names(in_process);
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
            .handle(Command::Edit(viewer_core::Edit::Detach {
                name: name.clone(),
            }))
            .count();
    }
    assert_eq!(names(&window.state.viewer), names(in_process));
    assert_eq!(
        window.detach_offered(0),
        Err(Status::NoAnswer),
        "the offer closed"
    );

    let _ = window.take_owed();
    assert_eq!(window.offer_detach(), 0);
    assert!(said(&mut window).contains(&*viewer_host::plain::plain(
        viewer_host::attaching::NOTHING_TO_DETACH
    )));
}

/// The free text annotation of [`pages`], and a point of page one inside it.
const WRITTEN: ObjectId = ObjectId::new(3, 0);
const INSIDE: (f32, f32) = (150.0, 130.0);

/// Six pages of 400 by 400, a free text annotation that says `the file's` on the first.
fn pages(path: &std::path::Path) {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R 7 0 R 8 0 R 9 0 R 10 0 R] /Count 6 >>".to_owned(),
        "<< /Type /Annot /Subtype /FreeText /Rect [100 100 200 160] /F 4 \
         /DA (/Helv 12 Tf 0 g) /Contents (the file's) >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Annots [3 0 R] >>".to_owned(),
    ];
    for _ in 0..5 {
        objects.push("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] >>".to_owned());
    }
    let mut pdf = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (number, object) in (1..).zip(&objects) {
        offsets.push(pdf.len());
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    pdf.push_str("xref\n0 11\n0000000000 65535 f \n");
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").expect("write");
    }
    write!(
        pdf,
        "trailer\n<< /Size 11 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    std::fs::write(path, pdf).expect("fixture");
}

/// A window on [`pages`] in one column, and a copy of it in the tab behind.
fn two_copies(name: &str) -> Window {
    let path = |which| {
        std::env::temp_dir().join(format!("quorra-{name}-{which}-{}.pdf", std::process::id()))
    };
    let (first, second) = (path("first"), path("second"));
    pages(&first);
    pages(&second);
    let mut window =
        Window::open(&first, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window.open_beside(&second);
    window
        .choose_document(0)
        .expect("the first is brought back");
    for path in [first, second] {
        std::fs::remove_file(path).expect("the copies are removed");
    }
    window.dispatch(Command::Layout(PageLayout::OneColumn));
    window.dispatch(Command::Zoom {
        zoom: Zoom::Scale(1.0),
        at: None,
    });
    let _ = window.take_owed();
    window
}

/// What the annotation of the document in the viewer's front says, wherever its page stands.
fn says(window: &Window) -> Option<String> {
    let Answer::Annotation { quad, .. } = window
        .state
        .viewer
        .query(Query::Annotation(Holding::Object(WRITTEN)))
    else {
        return None;
    };
    let (left, top, right, bottom) = bounds(quad);
    let at = (f32::midpoint(left, right), f32::midpoint(top, bottom));
    viewer_host::annotating::free_text_at(&window.state.viewer, at).map(|(_, text)| text)
}

/// [`says`] in each tab.
fn both_say(window: &mut Window) -> [Option<String>; 2] {
    [0, 1].map(|tab| {
        window.choose_document(tab).expect("a tab");
        window.reads_end();
        says(window)
    })
}

/// **A press on the document that is left opens no editor on the one that was chosen**: the tab chosen
/// waits for a page's read, the picture and every answer are the other document's until then, and what
/// is typed goes into neither.
#[test]
fn a_press_while_the_chosen_tab_waits_opens_no_editor_on_it() {
    let mut window = two_copies("press-waits");
    something_waits(&mut window, 20.0);
    let at = on_page(&window, INSIDE);
    window.choose_document(1).expect("the copy is chosen");
    assert!(window.state.waits_for_its_document());
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    window.reads_end();
    let editor = window.free_text_typed(Some("typed over the first"));
    let expected = Some("the file's".to_owned());
    assert_eq!(both_say(&mut window), [expected.clone(), expected]);
    assert_eq!(editor, Err(Status::NoAnswer), "no editor was owed");
}

/// The same for `e`'s mode: a press takes hold of nothing in the document that was chosen, so Delete
/// takes nothing out of it, and neither does Delete while it waits.
#[test]
fn a_press_while_the_chosen_tab_waits_holds_nothing_in_it() {
    let mut window = two_copies("hold-waits");
    window.choose_document(1).expect("the copy");
    window.press(Key::E, Modifiers::NONE);
    window.choose_document(0).expect("the first again");
    something_waits(&mut window, 20.0);
    let at = on_page(&window, INSIDE);
    window.choose_document(1).expect("the copy is chosen");
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    assert!(
        window.state.showing.annotating.is_arranging(),
        "the mode stays"
    );
    window.reads_end();
    window.press(Key::Delete, Modifiers::NONE);
    let expected = Some("the file's".to_owned());
    assert_eq!(both_say(&mut window), [expected.clone(), expected]);
}

/// What is held in the tab that was chosen is not outlined on the other document's page, and Delete
/// there deletes nothing that is not shown.
#[test]
fn what_is_held_in_a_tab_that_waits_is_neither_shown_nor_deleted() {
    let mut window = two_copies("held-waits");
    window.choose_document(1).expect("the copy");
    window.press(Key::E, Modifiers::NONE);
    let at = on_page(&window, INSIDE);
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    assert!(window.held_annotation().is_ok(), "control: it is held");
    window.choose_document(0).expect("the first again");
    something_waits(&mut window, 20.0);
    window.choose_document(1).expect("the copy is chosen");
    assert_eq!(window.held_annotation(), Err(Status::NoAnswer));
    window.press(Key::Delete, Modifiers::NONE);
    window.reads_end();
    assert!(window.held_annotation().is_ok(), "held as it was");
    let expected = Some("the file's".to_owned());
    assert_eq!(both_say(&mut window), [expected.clone(), expected]);
}

/// A rectangle drawn while something waits is made, once that is done, and its editor owed: before,
/// the window said that a restriction or an empty rectangle had kept it from being made.
#[test]
fn a_rectangle_drawn_while_something_waits_is_typed_into() {
    let mut window = two_copies("drawn-waits");
    something_waits(&mut window, 20.0);
    window.press(Key::T, Modifiers::NONE);
    let (from, to) = (
        on_page(&window, (220.0, 300.0)),
        on_page(&window, (320.0, 220.0)),
    );
    window.pointer(from, PointerAction::Pressed);
    window.pointer(to, PointerAction::Dragged);
    window.pointer(to, PointerAction::Released);
    window.reads_end();
    assert_ne!(window.status(), viewer_host::annotating::NO_FREE_TEXT);
    assert_eq!(editor_owed(&mut window).as_deref(), Some(""));
    window
        .free_text_typed(Some("typed"))
        .expect("the editor was owed");
    let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    assert_eq!(
        viewer_host::annotating::free_text_at(&window.state.viewer, middle).map(|(_, text)| text),
        Some("typed".to_owned())
    );
}

/// **A drag ends with its tab**: its release goes to the tab that was chosen meanwhile, so back in the
/// first the pointer moves nothing.
#[test]
fn a_drag_left_in_another_tab_is_over() {
    let mut window = two_copies("drag-left");
    window.press(Key::E, Modifiers::NONE);
    let at = on_page(&window, INSIDE);
    let to = (at.0 + 40.0, at.1 + 30.0);
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    let (_, held) = window.held_annotation().expect("held");
    window.pointer(at, PointerAction::Pressed);
    window.pointer(to, PointerAction::Dragged);
    window.choose_document(1).expect("the copy");
    window.pointer(to, PointerAction::Released);
    window.choose_document(0).expect("the first again");
    window.pointer(to, PointerAction::Dragged);
    assert_eq!(window.held_annotation().map(|(_, quad)| quad), Ok(held));
    window.pointer(to, PointerAction::Released);
    assert_eq!(window.held_annotation().map(|(_, quad)| quad), Ok(held));
}

/// **And only then** (ADR 10373; review 3359's C04): a file named behind opens during the drag and gives the
/// front back in the same turn. The button is still down over the same page, so the drag goes on and its
/// release moves the annotation.
#[test]
fn a_drag_outlives_a_document_opened_behind() {
    let mut window = two_copies("drag-behind");
    window.press(Key::E, Modifiers::NONE);
    let at = on_page(&window, INSIDE);
    let to = (at.0 + 40.0, at.1 + 30.0);
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    let (_, held) = window.held_annotation().expect("held");
    window.pointer(at, PointerAction::Pressed);
    window.pointer(to, PointerAction::Dragged);
    let third = std::env::temp_dir().join(format!("quorra-behind-{}.pdf", std::process::id()));
    pages(&third);
    window
        .state
        .arrivals
        .wait(viewer_host::Named::file(third.clone()), true);
    window.later_open_the_next();
    window.tick();
    window.reads_end();
    std::fs::remove_file(third).expect("the third is removed");
    assert_eq!(window.state.documents.len(), 3, "the control: it opened");
    window.pointer(to, PointerAction::Released);
    window.reads_end();
    assert_ne!(window.held_annotation().map(|(_, quad)| quad), Ok(held));
}

/// §12.9's path is traced on the page that is shown: a point put down while the tab that was chosen
/// waits is a point of the other document's page, and joins neither path.
#[test]
fn a_point_put_down_while_the_chosen_tab_waits_joins_no_path() {
    let mut window = two_copies("point-waits");
    window.choose_document(1).expect("the copy");
    window.state.showing.measuring.toggle();
    window.choose_document(0).expect("the first again");
    something_waits(&mut window, 20.0);
    window.choose_document(1).expect("the copy is chosen");
    window.pointer((30.0, 30.0), PointerAction::Pressed);
    assert_eq!(window.state.showing.measuring.points(), [[0.0_f32; 2]; 0]);
}

/// The names a removal offers are the attachments of the tab that was chosen, not of the document that
/// is still in the viewer's front.
#[test]
fn a_removal_offered_while_the_chosen_tab_waits_lists_its_own_files() {
    let mut window = two_copies("offer-waits");
    let filed = std::env::temp_dir().join(format!("quorra-listed-{}.txt", std::process::id()));
    std::fs::write(&filed, b"attached to the first\n").expect("the test's file writes");
    window.attach_chosen(&filed, false);
    std::fs::remove_file(&filed).expect("the test's file is removed");
    something_waits(&mut window, 20.0);
    window.choose_document(1).expect("the copy is chosen");
    assert_eq!(window.offer_detach(), 0, "the copy holds none");
}

/// The names a removal is chosen from in `viewer`.
fn names(viewer: &viewer_core::Viewer) -> Vec<String> {
    viewer_host::attaching::detachable(viewer).expect("a viewer in this process knows")
}
