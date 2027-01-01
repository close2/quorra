//! *What I Changed*, the words of undo and redo, and what was not saved, as a C caller has them (ADRs
//! 11321 and 11322). The sentences and the lists are `viewer_host`'s and tested there.

use viewer_core::{Command, Edit, Moment};
use viewer_host::native_window::NativeWindow as _;

use super::{OwedKind, Window};
use crate::kinds::RowKind;
use crate::menu::{self, MenuTextKind};
use crate::panels::{Panel, StandsKind};
use crate::{Stated, Status};

#[path = "../../../../tools/conformance/test-support/left_unsaved.rs"]
pub(super) mod left_unsaved;

/// A window over `document`, opened as a caller that keeps its settings opens it, once page one was drawn.
fn opened(document: &std::path::Path, settings: &Stated) -> Window {
    let mut window = Window::open_under(document, None, settings).expect("open");
    window.message_measured(48);
    window.resize(600, 400, 1.0).expect("resize");
    for _ in 0..2_000 {
        window.tick();
        if window.state.anticipated.is_none() && window.interval().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    window.presented();
    let _ = window.take_owed();
    window
}

fn note(window: &mut Window, text: &str) {
    window.dispatch(Command::Edit(Edit::Note {
        at: (100.0, 100.0),
        text: text.to_owned(),
    }));
    window.settle();
}

/// Whether the caller was told since the last asking to build the panel of the list again.
fn is_owed(window: &mut Window) -> bool {
    let owing = window.take_owed();
    (0..owing.len()).any(|record| owing.panel_remade(record, crate::tabs::DOCUMENT) == Ok(true))
}

/// The lines of the list with how each stands, and where the first is.
fn lines(panel: &Panel) -> (Vec<(String, StandsKind)>, usize) {
    let is_line = |&row: &usize| {
        panel.change(row).is_ok()
            && !matches!(
                panel.action(row),
                Ok((RowKind::BackTo | RowKind::TakeOut, ..))
            )
    };
    let rows: Vec<_> = (0..panel.len()).filter(is_line).collect();
    let said = rows.iter().map(|&row| {
        let change = panel.change(row).expect("a line");
        let words = panel.text(row, false).expect("a row").to_owned();
        (words, StandsKind::of(change.stands))
    });
    (said.collect(), rows.first().copied().unwrap_or(0))
}

/// Nothing is owed while nobody looks; in sight, the list follows what is done, and its rows act.
#[test]
fn the_list_is_there_once_it_is_in_sight_and_its_rows_act() {
    let (directory, document) = left_unsaved::a_form("ffi-list");
    let mut window = opened(&document, &Stated::default());
    note(&mut window, "one");
    assert!(!is_owed(&mut window), "nobody looks");
    let unseen = window.document_panel().expect("the information");
    assert_eq!(lines(&unseen).0, []);

    window.changes_in_sight(true);
    assert!(is_owed(&mut window));
    note(&mut window, "two");
    assert!(is_owed(&mut window));
    let panel = window.document_panel().expect("the panel");
    let done = |words: &str| (words.to_owned(), StandsKind::Done);
    let (said, newest) = lines(&panel);
    assert_eq!(
        said,
        [
            done("Note \"two\""),
            done("Note \"one\""),
            done("The Document as Opened")
        ]
    );
    let at = panel.change(newest).expect("the newest").at;
    let (kind, ..) = panel.action(newest).expect("a row");
    assert_eq!(kind, RowKind::ShowChange);
    window.act_on_a_change(kind, at).expect("shown");
    window
        .act_on_a_change(RowKind::CopyChanges, Moment::default())
        .expect("copied");
    let owing = window.take_owed();
    let copied = (0..owing.len())
        .find(|&record| owing.kind(record) == Some(OwedKind::Clipboard))
        .expect("the list is for the clipboard");
    let text = owing.text(copied).expect("its text");
    assert!(text.lines().count() == 2 && text.contains("one"), "{text}");

    window
        .act_on_a_change(RowKind::TakeOut, at)
        .expect("taken out");
    let (said, _) = lines(&window.document_panel().expect("the panel"));
    assert!(
        said.contains(&("Note \"two\"".to_owned(), StandsKind::TakenOut)),
        "{said:?}"
    );
    window
        .act_on_a_change(RowKind::BackTo, Moment::default())
        .expect("back");
    let (said, _) = lines(&window.document_panel().expect("the panel"));
    assert!(
        said.contains(&("Note \"one\"".to_owned(), StandsKind::TakenBack)),
        "{said:?}"
    );
    assert_eq!(
        window.act_on_a_change(RowKind::Toggle, at),
        Err(Status::WrongKind)
    );

    window.changes_in_sight(false);
    let _ = window.take_owed();
    note(&mut window, "three");
    assert!(!is_owed(&mut window), "nobody looks any more");
    let _ = std::fs::remove_dir_all(directory);
}

/// A line that is in sight has a small picture of its place, one that is not has none, and the list turned
/// away from keeps nobody waiting.
#[test]
fn a_line_in_sight_has_a_small_picture() {
    let (directory, document) = left_unsaved::a_form("ffi-steps");
    let mut window = opened(&document, &Stated::default());
    note(&mut window, "one");
    note(&mut window, "two");
    window.changes_in_sight(true);
    let panel = window.document_panel().expect("the panel");
    let pictured: Vec<Moment> = (0..panel.len())
        .filter(|&row| panel.pictured(row) == Ok(true))
        .map(|row| panel.change(row).expect("a line").at)
        .collect();
    let [newest, older] = pictured[..] else {
        panic!("two notes have a place: {pictured:?}");
    };
    let mut came = false;
    for _ in 0..6_000 {
        let (changed, again) = window.steps_in_sight(vec![newest], 2.0);
        came |= changed;
        if again.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(came, "the caller is told of it");
    let (width, height, bytes, ..) = window.step_picture(newest).expect("drawn").info();
    assert_eq!((width, height, bytes), (144, 96, 144 * 96 * 4));
    assert_eq!(
        window.step_picture(older),
        Err(Status::NoAnswer),
        "not seen"
    );

    let (_, again) = window.steps_in_sight(vec![older], 2.0);
    assert!(again.is_some(), "it is to be drawn");
    window.changes_in_sight(false);
    let (_, again) = window.steps_in_sight(vec![older], 2.0);
    assert!(again.is_none(), "nobody looks any more");
    let _ = std::fs::remove_dir_all(directory);
}

/// *Undo* and *Redo* say what they would do, every other row its own words, and *Find a Command* says it
/// beneath the two.
#[test]
fn undo_and_redo_say_what_they_will_do() {
    let (directory, document) = left_unsaved::a_form("ffi-words");
    let mut window = opened(&document, &Stated::default());
    let row = |label: &str| {
        let rows = menu::rows().iter();
        rows.clone()
            .position(|entry| entry.label == label)
            .expect("a row")
    };
    let words = |window: &Window, label: &str, part| {
        let words = window.menu_text(row(label), part);
        words.expect("a row").into_owned()
    };
    assert_eq!(words(&window, "Undo", MenuTextKind::Label), "Undo");
    note(&mut window, "one");
    let label = words(&window, "Undo", MenuTextKind::Label);
    assert!(label.starts_with("Undo: note \"one\""), "{label}");
    let tip = words(&window, "Undo", MenuTextKind::Tip);
    assert!(tip.starts_with("Takes back: note \"one\""), "{tip}");
    assert_eq!(words(&window, "Redo", MenuTextKind::Label), "Redo");
    assert_eq!(words(&window, "Save", MenuTextKind::Label), "Save");
    assert_eq!(
        window.menu_text(menu::rows().len(), MenuTextKind::Label),
        Err(Status::OutOfRange)
    );
    window.dispatch(Command::Undo);
    let label = words(&window, "Redo", MenuTextKind::Label);
    assert!(label.starts_with("Redo: note \"one\""), "{label}");
    let _ = std::fs::remove_dir_all(directory);
}

/// A save asks where it goes and writes into the file, and what was changed behind it when the window
/// ended is offered by the next one and put back.
#[test]
fn what_was_not_saved_is_put_back() {
    let (directory, document) = left_unsaved::a_form("ffi");
    left_unsaved::saves_and_ends(
        &mut opened(&document, &Stated::default()),
        &directory,
        super::CODEC,
    );
    left_unsaved::puts_them_back(
        &mut opened(&document, &Stated::default()),
        &directory,
        super::CODEC,
    );
    let _ = std::fs::remove_dir_all(directory);
}

/// Only a window whose settings are kept has a place for that list.
#[test]
fn a_window_that_keeps_nothing_keeps_no_list() {
    let (directory, document) = left_unsaved::a_form("ffi-shelf");
    let kept = Stated::kept_in(directory.join("settings.txt"), (1000, 1100));
    assert!(opened(&document, &kept).state.shelf.is_some());
    let none = opened(&document, &Stated::default());
    assert!(none.state.shelf.is_none());
    let _ = std::fs::remove_dir_all(directory);
}

#[path = "../../../../tools/conformance/test-support/files_everywhere.rs"]
mod files_everywhere;

/// Every file the document carries is listed once the caller says that the list of files is in sight, the
/// caller is told, and the document is not gone through before (ADR 11687).
#[test]
fn every_file_is_listed_once_the_list_of_files_is_in_sight() {
    let directory = std::env::temp_dir().join(format!("quorra-ffi-files-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let document = directory.join("files.pdf");
    std::fs::write(&document, files_everywhere::bytes()).expect("the document is written");
    let mut window = opened(&document, &Stated::default());
    let listed = |window: &Window| window.reads().attachments().expect("the files").len();
    assert_eq!(listed(&window), 1, "nobody sees the list");
    window.files_in_sight(true);
    let mut told = false;
    for _ in 0..2_000 {
        window.tick();
        let owing = window.take_owed();
        told |= (0..owing.len()).any(|record| {
            owing.panel_remade(record, crate::tabs::number(viewer_host::Tab::Files)) == Ok(true)
        });
        if told {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(told, "the caller is told of the longer list");
    assert_eq!(listed(&window), files_everywhere::EVERY_NAME.len());
    let _ = std::fs::remove_dir_all(&directory);
}
