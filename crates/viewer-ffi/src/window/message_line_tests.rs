//! The line above the page as a C caller has it (ADR 11272). What is said and when is
//! `viewer_host::message_line`'s and tested there; here is what the window adds: a caller without a line
//! is as it was, the row, the acts it hands back, and the time.

use std::fmt::Write as _;

use viewer_core::{Command, RotateView, Zoom};
use viewer_host::message_line::{Act, Kind, Saying, Subject};
use viewer_host::native_window::NativeWindow as _;

use super::{ActKind, MessageKind, MessageTextKind, NoticeTextKind, Notices, Window};
use crate::Status;

/// How tall the caller says its line is, in device pixels.
const ROW: u32 = 48;

/// Two pages of 400 by 400 points, the first with a text field (§12.7.5.3) where `form` says so.
fn document(name: &str, form: bool) -> std::path::PathBuf {
    let (fields, annotations) = if form {
        ("/AcroForm << /Fields [5 0 R] >>", "/Annots [5 0 R]")
    } else {
        ("", "")
    };
    let page = "/Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >>";
    let objects = [
        format!("<< /Type /Catalog /Pages 2 0 R {fields} >>"),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        format!("<< {page} {annotations} >>"),
        format!("<< {page} >>"),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [50 100 150 120] >>"
            .to_owned(),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 6\n0000000000 65535 f \n");
    for (number, object) in (1..).zip(&objects) {
        writeln!(table, "{:010} 00000 n ", pdf.len()).expect("write");
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    write!(
        pdf,
        "{table}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    let path = std::env::temp_dir().join(format!("quorra-line-{}-{name}", std::process::id()));
    std::fs::write(&path, pdf).expect("the document is written");
    path
}

/// A window 400 device pixels a side on such a document, its caller's line `line` tall, once page one
/// was drawn and nothing runs beside it.
fn opened(name: &str, form: bool, line: u32) -> Window {
    let path = document(name, form);
    let window = opened_at(&path, line);
    std::fs::remove_file(path).expect("the document is removed");
    window
}

/// The same on the document at `path`, which stays.
fn opened_at(path: &std::path::Path, line: u32) -> Window {
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    if line > 0 {
        window.message_measured(line);
    }
    window.resize(400, 400, 1.0).expect("resize");
    for _ in 0..2_000 {
        window.tick();
        if window.state.anticipated.is_none() && window.interval().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    window.presented();
    window
}

/// A worker that was handed the bytes of a file on disk answers a save with the whole file: what it added
/// goes into the file where the person said so, and nothing is written beside it (ADR 11812).
#[test]
fn a_whole_file_from_a_worker_is_saved_where_the_person_said() {
    let path = document("whole", true);
    let mut window = opened_at(&path, ROW);
    window.state.look.save = viewer_host::saving::SaveTo::IntoTheFile;
    let mut whole = std::fs::read(&path).expect("the document is there");
    whole.extend_from_slice(b"% what a worker added\n");
    let document = window.state.documents.focused();
    let save = viewer_core::SaveNumber::new(1);
    let bytes = whole.clone();
    let mut queue = std::collections::VecDeque::new();
    window.react(
        viewer_core::Event::Saved {
            document,
            save,
            bytes,
        },
        &mut queue,
    );
    let written = std::fs::read(&path).expect("the document is there still");
    let beside = path.with_extension("edited.pdf");
    std::fs::remove_file(&path).expect("the document is removed");
    assert_eq!(written, whole);
    assert!(!beside.exists(), "{}", beside.display());
    assert!(window.status().starts_with("saved"), "{}", window.status());
}

fn sentence(window: &Window, index: usize) -> String {
    window
        .message_text(index, MessageTextKind::Sentence, 0)
        .expect("a line")
}

/// Something done, whose line goes by itself.
fn done() -> Saying {
    Saying {
        subject: Subject::Saved,
        kind: Kind::Done,
        sentence: "Saved.".to_owned(),
        longer: String::new(),
        details: Vec::new(),
        acts: [None; 5],
    }
}

/// A form's page one is drawn beneath a row that is there before its line, and the line comes to it.
#[test]
fn a_document_with_something_to_say_has_its_row_from_the_beginning() {
    let mut window = opened("form", true, ROW);
    assert_eq!(window.message_row(), ROW);
    assert!(window.messages_moved());
    assert!(!window.messages_moved(), "once");
    assert_eq!(sentence(&window, 0), "This document has fields to fill in.");
    let (number, kind, acts) = window.message(0).expect("a line");
    assert_eq!(kind, MessageKind::CanBeDone);
    assert_eq!(window.message(1), Err(Status::OutOfRange));
    for act in 0..acts {
        let words = window.message_text(0, MessageTextKind::Act, act);
        assert!(words.is_ok_and(|words| !words.is_empty()));
    }
    assert_eq!(
        window.message_text(0, MessageTextKind::Act, acts),
        Err(Status::OutOfRange)
    );
    let picture = window.message_text(0, MessageTextKind::Picture, 0);
    assert!(picture.is_ok_and(|path| path.starts_with("F1 M")));

    // Hidden, its row stays empty until the page moves.
    window.message_hide(number);
    assert!(window.messages_moved() && window.messages().is_empty());
    assert_eq!(window.message_row(), ROW);
    window.dispatch(Command::RotateView(RotateView::Left));
    assert_eq!(
        window.message_row(),
        ROW,
        "a turned view has a sentence of its own"
    );
}

/// A caller that never says it has a line is told what it always was, and its page stays whole.
#[test]
fn a_caller_without_a_line_has_no_row() {
    let mut window = opened("none", true, 0);
    assert_eq!(window.message_row(), 0);
    window.dispatch(Command::RotateView(RotateView::Left));
    assert_eq!(window.message_row(), 0);
}

/// A line that comes later lies over the page, and the page that is scrolled next stays under the hand:
/// it goes on by the row once its area has its new size.
#[test]
fn a_line_that_comes_later_takes_its_row_from_a_scroll() {
    let mut window = opened("later", false, ROW);
    assert_eq!((window.message_row(), window.messages().len()), (0, 0));
    window.dispatch(Command::Zoom {
        zoom: Zoom::Scale(4.0),
        at: None,
    });
    window.raise(None, done());
    assert_eq!(window.message_row(), 0, "nothing moves when a line comes");
    window.scroll(0.0, 100.0);
    assert_eq!(window.message_row(), ROW);
    let scrolled = |window: &Window| match window.state.viewer.query(viewer_core::Query::View) {
        viewer_core::Answer::View(view) => view.scroll.1,
        _ => f32::NAN,
    };
    let before = scrolled(&window);
    window
        .resize(400, 400 - ROW, 1.0)
        .expect("the area's new size");
    let on = scrolled(&window) - before;
    assert!((on - 48.0).abs() < 0.5, "the page went on by {on}");
}

/// What was done goes by itself, so the window asks to be looked at while its line stands, and not while
/// the pointer holds it.
#[test]
fn a_line_that_goes_by_itself_is_asked_after() {
    let mut window = opened("done", false, ROW);
    assert_eq!(window.interval(), None);
    window.raise(None, done());
    window.settle();
    assert!(window.interval().is_some_and(|left| left > 0));
    window.message_hold(true);
    assert_eq!(window.interval(), None);
    window.message_hold(false);
    assert!(window.interval().is_some());
}

/// The button of the longer words asks for the list, which holds the line they are of; a line that has
/// gone does nothing.
#[test]
fn the_longer_words_are_in_the_list_of_notices() {
    let mut window = opened("why", false, ROW);
    let words = "Nobody but this test says so.";
    window.raise(
        None,
        Saying {
            longer: words.to_owned(),
            sentence: "Something is said here.".to_owned(),
            acts: [Some(Act::notices("Why?")), None, None, None, None],
            ..done()
        },
    );
    let (number, ..) = window.message(0).expect("a line");
    assert_eq!(window.message_act(number, 0), (ActKind::Said, 0.0));
    let notices = Notices::so_far();
    let kept = (0..notices.len())
        .filter_map(|index| notices.get(index))
        .find(|said| said.text(NoticeTextKind::Words) == words)
        .expect("the line is kept");
    assert_eq!(
        kept.text(NoticeTextKind::Sentence),
        "Something is said here."
    );
    assert!(kept.at > 0);
    window.message_hide(number);
    assert_eq!(window.message_act(number, 0), (ActKind::Nothing, 0.0));
}

/// A caller that shows a sentence and words has the whole of a notice in them, and finds it by the line
/// whose button asked for it.
#[test]
fn a_notice_is_whole_over_the_interface() {
    let mut window = opened("whole", false, ROW);
    let notes = ["a picture was left out".to_owned()];
    window.raise(
        None,
        viewer_host::message_line::about::page_differs(6, &notes),
    );
    let notices = Notices::so_far();
    let kept = (0..notices.len())
        .filter_map(|index| notices.get(index))
        .find(|said| {
            said.text(NoticeTextKind::Sentence)
                == "Something on page 7 may not look as it was meant."
        })
        .expect("it is found by its line");
    assert_eq!(
        kept.text(NoticeTextKind::Words),
        "This is what was met while the page was drawn.\nA picture was left out."
    );
}

/// The first save asks where it goes, in three buttons, and waits for the answer; *Beside It* writes there,
/// and the next save asks nothing (ADR 11288). The one about the earlier text is not said again once a
/// person has read it (ADR 11290).
#[test]
fn a_save_asks_once_and_a_reply_is_the_window_s() {
    let mut window = opened("reply", true, ROW);
    let fill = |window: &mut Window, text: &str| {
        window.dispatch(Command::Edit(viewer_core::Edit::SetField {
            field: pdf_model::view::QualifiedName::root("name"),
            value: viewer_core::Entered::Text(text.to_owned()),
        }));
        window.dispatch(Command::Save);
    };
    let subjects = |window: &Window| -> Vec<Subject> {
        let messages = window.messages();
        messages
            .iter()
            .map(|message| message.saying.subject)
            .collect()
    };
    let beside = |window: &Window| -> std::path::PathBuf {
        let sentence = sentence(window, 0);
        let name = sentence
            .strip_prefix("Saved beside the file, as ")
            .and_then(|rest| rest.strip_suffix('.'));
        std::env::temp_dir().join(name.expect("where it went"))
    };
    fill(&mut window, "Ada");
    assert_eq!(subjects(&window).first(), Some(&Subject::WhereToSave));
    let (number, _, acts) = window.message(0).expect("the question");
    let asked = |act| window.message_text(0, MessageTextKind::Act, act);
    let at = (0..acts)
        .position(|act| asked(act).is_ok_and(|words| words == "Beside It"))
        .expect("its button");
    assert_eq!(window.message_act(number, at), (ActKind::Nothing, 0.0));
    assert_eq!(subjects(&window).first(), Some(&Subject::Saved));
    let place = beside(&window);
    std::fs::remove_file(&place).expect("the save is there");

    fill(&mut window, "Grace");
    assert!(!subjects(&window).contains(&Subject::WhereToSave));
    std::fs::remove_file(&place).expect("the second save is there");

    let front = window.state.documents.focused();
    window.raise(
        Some(front),
        viewer_host::message_line::about::earlier_text(),
    );
    let at = subjects(&window)
        .iter()
        .position(|subject| *subject == Subject::EarlierText)
        .expect("the line");
    let (number, ..) = window.message(at).expect("the line");
    // The first answer is the way to send the file without it; the second is the setting (ADR 11330).
    assert_eq!(window.message_act(number, 0), (ActKind::CleanCopy, 0.0));
    assert!(!window.state.look.earlier_text_known);
    assert_eq!(window.message_act(number, 1), (ActKind::Nothing, 0.0));
    assert!(window.state.look.earlier_text_known);
    assert!(!subjects(&window).contains(&Subject::EarlierText));
}

/// The bar of a task and the line share the room above the page: page one is drawn beneath the line, a
/// task taken up moves nothing, and the row holds the bar as well once the page moves (ADR 11323).
#[test]
fn the_bar_of_a_task_has_its_room_above_the_page() {
    const BAR: u32 = 40;
    let mut window = opened("bar", true, ROW);
    window.bar_measured(BAR);
    assert_eq!(window.message_row(), ROW, "no task, no bar");
    window.state.tools.form = viewer_host::tools::Form::Small;
    window.choose_task(1).expect("a task with a bar");
    assert_eq!(window.message_row(), ROW, "the page has not moved");
    window.resize(400, 352, 1.0).expect("resize");
    window.dispatch(Command::RotateView(RotateView::Left));
    assert_eq!(window.message_row(), ROW + BAR);
    window.choose_task(0).expect("no task");
    window.dispatch(Command::RotateView(RotateView::Right));
    assert_eq!(window.message_row(), ROW);
}

/// The menus' *Notices* asks the caller for the same list.
#[test]
fn the_menu_asks_for_the_list_too() {
    let mut window = opened("menu", false, ROW);
    let row = crate::menu::rows()
        .iter()
        .position(|entry| entry.label == "Notices")
        .expect("a row");
    assert_eq!(window.choose(row), Ok((ActKind::Said, 0.0)));
}

/// A panel is empty with the sentence of every window, and one with something in it is not (ADR 11274).
#[test]
fn an_empty_panel_says_why() {
    let window = opened("empty", false, 0);
    let index = crate::tabs::number(viewer_host::Tab::Layers);
    assert_eq!(
        window.why_empty(index).as_deref(),
        Ok("No layers in this document.")
    );
    for tab in [viewer_host::Tab::Pages, viewer_host::Tab::Document] {
        assert_eq!(
            window.why_empty(crate::tabs::number(tab)),
            Err(Status::NoAnswer)
        );
    }
    assert_eq!(window.why_empty(crate::TABS.len()), Err(Status::OutOfRange));
}

/// The row of a line that was put away stays empty when the area takes the size the row left it, and goes
/// when the window or a panel beside it gives the area another room, which moves the page anyway.
#[test]
fn a_row_left_empty_goes_with_another_size() {
    let mut window = opened("sized", true, ROW);
    let (number, ..) = window.message(0).expect("a line");
    window.message_hide(number);
    window
        .resize(400, 400 - ROW, 1.0)
        .expect("the area beneath the row");
    assert_eq!(
        window.message_row(),
        ROW,
        "the row's own doing moves nothing"
    );
    window
        .resize(300, 400 - ROW, 1.0)
        .expect("a panel opened beside the page");
    assert_eq!(window.message_row(), 0);
    window.resize(300, 400, 1.0).expect("the area whole again");
    assert_eq!(window.message_row(), 0);
}
