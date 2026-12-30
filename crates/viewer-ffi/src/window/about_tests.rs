//! The fields of *About* as a C caller has them (ADRs 11314 and 11388). What the rows say is
//! `viewer_host::about`'s and tested there; ISO 32000-2 §14.3.3's Table 349 states the entries.

use viewer_core::Command;
use viewer_host::native_window::NativeWindow as _;

use super::Window;
use super::changes_tests::left_unsaved;
use crate::Status;
use crate::kinds::RowKind;
use crate::panels::Panel;

fn opened(test: &str) -> Window {
    let (directory, document) = left_unsaved::a_form(test);
    let mut window =
        Window::open(&document, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 400, 1.0).expect("resize");
    let _ = window.take_owed();
    std::fs::remove_dir_all(directory).expect("removed");
    window
}

/// The panel now, and where its first row of `kind` is.
fn at(window: &Window, kind: RowKind) -> (Panel, Option<usize>) {
    let panel = window.document_panel().expect("the information");
    let row = (0..panel.len()).find(|row| panel.action(*row).expect("a row").0 == kind);
    (panel, row)
}

/// What stands beneath the name of the first field, and the words its line begins with.
fn title(window: &Window) -> (String, String) {
    let (panel, row) = at(window, RowKind::Type);
    let row = row.expect("the title is typed in");
    let name = panel.name(row).expect("a row").to_owned();
    (panel.text(row, true).expect("a row").to_owned(), name)
}

/// What is typed is the document's title, Undo takes it back, and nothing typed leaves it without one.
#[test]
fn a_title_is_typed_and_taken_back() {
    let mut window = opened("ffi-title");
    let nothing = viewer_host::about::SAYS_NOTHING;
    assert_eq!(title(&window), (nothing.to_owned(), String::new()));
    let says = |window: &mut Window, words: &str| {
        let (panel, row) = at(window, RowKind::Type);
        window.act_on_a_row(&panel, row.expect("a field"), Some(words))
    };
    assert_eq!(says(&mut window, "Harbour Lights"), Ok(()));
    let harbour = || ("Harbour Lights".to_owned(), "Harbour Lights".to_owned());
    assert_eq!(title(&window), harbour());
    window.dispatch(Command::Undo);
    assert_eq!(title(&window).0, nothing);
    window.dispatch(Command::Redo);
    assert_eq!(title(&window), harbour());
    assert_eq!(says(&mut window, ""), Ok(()));
    assert_eq!(title(&window).0, nothing);
}

/// A field without words, a row that says nothing of the document and a row past the last are refused, and
/// the document stays as it was.
#[test]
fn a_row_that_is_no_field_is_refused() {
    let mut window = opened("ffi-refused");
    let (panel, row) = at(&window, RowKind::Type);
    let row = row.expect("a field");
    assert_eq!(
        window.act_on_a_row(&panel, row, None),
        Err(Status::NullArgument)
    );
    assert_eq!(
        window.act_on_a_row(&panel, panel.len(), Some("x")),
        Err(Status::OutOfRange)
    );
    let pages = Panel::of_rows(&[viewer_host::PanelRow::item("A row".to_owned())]);
    assert_eq!(
        window.act_on_a_row(&pages, 0, Some("x")),
        Err(Status::WrongKind)
    );
    assert_eq!(title(&window).0, viewer_host::about::SAYS_NOTHING);
}

/// One single thing that is known is taken out by its own row, and the list of all of them is written beside
/// the file, which is said.
#[test]
fn a_known_thing_is_taken_out_by_its_row() {
    let mut window = opened("ffi-known");
    let (panel, row) = at(&window, RowKind::Type);
    window
        .act_on_a_row(&panel, row.expect("a field"), Some("Harbour Lights"))
        .expect("typed");
    let (panel, save) = at(&window, RowKind::SaveKnown);
    assert!(save.is_some(), "there is a list to be saved");
    let taken = (0..panel.len()).find(|row| {
        panel.action(*row).expect("a row").0 == RowKind::Say
            && panel.text(*row, false) == Ok("Take This Out")
    });
    window
        .act_on_a_row(&panel, taken.expect("a thing to take out"), None)
        .expect("taken out");
    let known = |window: &Window| {
        let (panel, _) = at(window, RowKind::Type);
        (0..panel.len())
            .filter(|row| panel.text(*row, false) == Ok("Take This Out"))
            .count()
    };
    let left = known(&window);
    window.dispatch(Command::Undo);
    assert_eq!(known(&window), left.saturating_add(1));
}
