//! The menu under the pointer in a `quorra_window`, asked for and chosen from as a C caller does it (ADR
//! 11232). What fits which thing is `viewer_host::context_menu`'s and tested there; here is what the
//! window adds: the rows of its own menus, the acts it hands back, and the menu that is open.

use std::fmt::Write as _;

use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Holding, Query, Selection};
use viewer_host::context_menu::Asked;
use viewer_host::native_window::NativeWindow as _;

use super::{ActKind, Window};
use crate::{Status, menu};

const COMMENT: ObjectId = ObjectId::new(8, 0);

/// Two pages of 400 by 400 points; on the first a line of words, a link to the second (ISO 32000-2
/// §12.5.6.5), a square somebody drew (§12.5.6.8) and a text field (§12.7.5.3).
pub(super) fn document(name: &str) -> std::path::PathBuf {
    let shown = "BT /F0 20 Tf 50 300 Td (harbour lights) Tj ET";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [9 0 R] /DA (/F0 0 Tf 0 g) \
         /DR << /Font << /F0 6 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 5 0 R \
         /Resources << /Font << /F0 6 0 R >> >> /Annots [7 0 R 8 0 R 9 0 R] >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Resources << >> >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{shown}\nendstream",
            shown.len().saturating_add(1)
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
        "<< /Type /Annot /Subtype /Link /Rect [50 200 150 220] /Dest [4 0 R /Fit] >>".to_owned(),
        "<< /Type /Annot /Subtype /Square /Rect [200 200 300 220] /C [1 0 0] >>".to_owned(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /F 4 /Rect [50 100 150 120] >>"
            .to_owned(),
    ];
    let mut pdf = String::from("%PDF-1.7\n");
    let mut table = String::from("xref\n0 10\n0000000000 65535 f \n");
    for (number, object) in (1..).zip(&objects) {
        writeln!(table, "{:010} 00000 n ", pdf.len()).expect("write");
        writeln!(pdf, "{number} 0 obj\n{object}\nendobj").expect("write");
    }
    let start = pdf.len();
    write!(
        pdf,
        "{table}trailer\n<< /Size 10 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    )
    .expect("write");
    let path = std::env::temp_dir().join(format!("quorra-under-{}-{name}", std::process::id()));
    std::fs::write(&path, pdf).expect("the document is written");
    path
}

pub(super) fn opened(name: &str) -> Window {
    let path = document(name);
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    std::fs::remove_file(path).expect("the document is removed");
    window
}

/// The point `(u, v)` of page one's default user space, asked at.
fn at(window: &Window, (u, v): (f32, f32)) -> Asked {
    let Answer::Geometry(geometry) = window.state.viewer.query(Query::PageGeometry(0)) else {
        panic!("page one is shown");
    };
    Asked::At((
        geometry.origin.0 + u * geometry.scale,
        geometry.origin.1 + (geometry.page.height - v) * geometry.scale,
    ))
}

/// The names in the menu `asked` for, a list for each group, and how many groups are pictures.
fn lines(window: &mut Window, asked: Asked) -> (Vec<Vec<&'static str>>, usize) {
    let (groups, pictured) = window.open_the_menu(asked).expect("a menu opens");
    let names = |group| {
        let rows = window.menu_lines(group).expect("a group");
        rows.iter().map(|&row| menu::rows()[row].label).collect()
    };
    ((0..groups).map(names).collect(), pictured)
}

/// The lines at a comment, the first two groups of which are its box's.
fn of_a_comment() -> Vec<Vec<&'static str>> {
    vec![
        vec!["Reply", "Done"],
        vec!["Accepted", "Rejected", "Cancelled", "Undecided"],
        vec!["Move or Resize", "Delete"],
    ]
}

fn row(label: &str) -> usize {
    let named = |entry: &viewer_host::menu::Entry| entry.label == label;
    menu::rows()
        .iter()
        .position(named)
        .expect("a row of that name")
}

fn page_shown(window: &Window) -> usize {
    match window.state.viewer.query(Query::CurrentPage) {
        Answer::Page { index, .. } => index,
        other => panic!("a page is in front, not {other:?}"),
    }
}

/// The page, a link, a comment and a field each have the lines the shared model gives them, as rows of
/// this window's menus, and *Find a Command…*, which has a field beside the tools, is not among them.
#[test]
fn each_thing_has_its_own_lines() {
    let mut window = opened("lines.pdf");
    for (place, expected) in [
        (
            (350.0, 50.0),
            vec![
                vec!["Select All", "Note", "Text Box"],
                vec!["Fit Page", "Fit Width", "Left", "Right"],
            ],
        ),
        (
            (100.0, 210.0),
            vec![vec!["Follow the Link"], vec!["Delete"]],
        ),
        ((250.0, 210.0), of_a_comment()),
        ((100.0, 110.0), vec![vec!["Fit Fields"]]),
    ] {
        let asked = at(&window, place);
        assert_eq!(lines(&mut window, asked), (expected, 0), "{place:?}");
    }
    assert_eq!(
        lines(&mut window, Asked::InThePages).0,
        [
            vec!["Quarter Left", "Quarter Right"],
            vec![
                "Move Page Up",
                "Move Page Down",
                "Duplicate Page",
                "Delete Pages"
            ],
            vec!["Every Page", "The Other Pages"],
        ]
    );
    assert_eq!(
        lines(&mut window, Asked::InAField),
        (vec![vec!["Fit Fields"]], 0)
    );
}

/// Marked words have two groups of small pictures, and stay marked while the menu opens. Find hands
/// back the find bar's act, with the words to show in it.
#[test]
fn marked_words_go_into_the_find_bar() {
    let mut window = opened("words.pdf");
    window.dispatch(Command::Select(Selection::All));
    let marked = |window: &Window| match window.state.viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.text.into_owned(),
        other => panic!("words are marked, not {other:?}"),
    };
    let on_the_words = at(&window, (80.0, 306.0));
    let (names, pictured) = lines(&mut window, on_the_words);
    assert_eq!(
        names,
        [
            vec!["Copy"],
            vec![
                "Highlight",
                "Underline",
                "Wavy Underline",
                "Strike Out",
                "Note"
            ],
            vec!["Find…", "Black Out…"]
        ]
    );
    assert_eq!(pictured, 2);
    assert_eq!(marked(&window).trim(), "harbour lights");
    assert_eq!(
        window.choose_in_the_menu(row("Find…")),
        Ok((ActKind::Find, 0.0))
    );
    assert_eq!(window.needle(), "harbour lights");
}

/// A line is about the thing the menu was opened at, held or not: the link is followed, and the comment
/// taken away.
#[test]
fn a_line_is_about_the_thing_under_the_pointer() {
    let mut window = opened("about.pdf");
    let comment = at(&window, (250.0, 210.0));
    let there = |window: &Window| {
        matches!(
            window
                .state
                .viewer
                .query(Query::Annotation(Holding::Object(COMMENT))),
            Answer::Annotation { .. }
        )
    };
    lines(&mut window, comment);
    window
        .choose_in_the_menu(row("Move or Resize"))
        .expect("a line");
    assert_eq!(window.state.showing.annotating.held(), Some(COMMENT));
    window.state.showing.annotating = viewer_host::Annotating::default();
    lines(&mut window, comment);
    assert!(there(&window));
    window.choose_in_the_menu(row("Delete")).expect("a line");
    assert!(!there(&window));
    let link = at(&window, (100.0, 210.0));
    lines(&mut window, link);
    assert_eq!(
        window.choose_in_the_menu(row("Follow the Link")),
        Ok((ActKind::Nothing, 0.0))
    );
    assert_eq!(page_shown(&window), 1);
}

/// *Reply* on a comment puts its box up, in which the answer is written.
#[test]
fn an_answer_is_written_in_the_box_of_the_comment() {
    let mut window = opened("reply.pdf");
    let comment = at(&window, (250.0, 210.0));
    lines(&mut window, comment);
    window.choose_in_the_menu(row("Reply")).expect("a line");
    let shown = window.note_box().expect("the comment's box");
    assert_ne!(shown.field(), 0);
}

/// A menu is over with its line, and a row that is no line of it does nothing.
#[test]
fn only_a_line_of_the_open_menu_is_done() {
    let mut window = opened("over.pdf");
    let fits = row("Fit Width");
    assert_eq!(window.choose_in_the_menu(fits), Err(Status::NoAnswer));
    assert_eq!(window.menu_lines(0), Err(Status::NoAnswer));
    let empty = at(&window, (350.0, 50.0));
    lines(&mut window, empty);
    assert_eq!(window.menu_lines(2), Err(Status::OutOfRange));
    assert_eq!(
        window.choose_in_the_menu(row("Print…")),
        Err(Status::NoAnswer)
    );
    lines(&mut window, empty);
    window.choose_in_the_menu(fits).expect("a line");
    assert_eq!(window.choose_in_the_menu(fits), Err(Status::NoAnswer));
    assert_eq!(
        window.choose_in_the_menu(menu::rows().len()),
        Err(Status::OutOfRange)
    );
}

/// With the keyboard on nothing the menu is the page's and stands beside nothing; on a held comment it
/// is the comment's and stands beside it.
#[test]
fn the_key_opens_it_at_what_has_the_focus() {
    let mut window = opened("key.pdf");
    let (names, _) = lines(&mut window, Asked::WithTheKeyboard);
    assert_eq!(names[0][0], "Select All");
    assert_eq!(window.menu_open().expect("open").beside, None);
    let _ = window.state.showing.annotating.hold(COMMENT);
    let (names, _) = lines(&mut window, Asked::WithTheKeyboard);
    assert_eq!(names, of_a_comment());
    assert!(window.menu_open().expect("open").beside.is_some());
}

/// *Close Tab* on a tab behind closes that one and leaves the one in front in front; on the one in front
/// it is the caller's act, as the last one takes the window with it.
#[test]
fn a_tab_behind_closes_and_the_front_stays() {
    let mut window = opened("front.pdf");
    let beside = document("behind.pdf");
    window.open_beside(&beside);
    std::fs::remove_file(beside).expect("the document is removed");
    assert_eq!(window.document_count(), 2);
    let front = window.focused_document();
    let behind = 1 - front;
    let label = window.document_label(front).map(str::to_owned);
    assert_eq!(
        lines(&mut window, Asked::AtTab(front)),
        (vec![vec!["Close Tab"], vec!["Open Recent…"]], 0),
        "no tab was closed yet that could be opened again"
    );
    let close = row("Close Tab");
    assert_eq!(
        window.choose_in_the_menu(close),
        Ok((ActKind::CloseDocument, 0.0))
    );
    lines(&mut window, Asked::AtTab(behind));
    assert_eq!(
        window.choose_in_the_menu(close),
        Ok((ActKind::Nothing, 0.0))
    );
    assert_eq!(window.document_count(), 1);
    assert_eq!(window.document_label(0).map(str::to_owned), label);
    assert_eq!(
        window.open_the_menu(Asked::AtTab(1)),
        Err(Status::OutOfRange)
    );
}
