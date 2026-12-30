//! A C caller's window that keeps how the person had it (ADR 11275). The file and its rules are
//! `viewer_host::kept_settings`'s and tested there; here is that a handle carries them into a window and
//! what the person changes carries back.

use std::path::{Path, PathBuf};

use pdf_model::viewer_preferences::PageLayout;

use super::{AskedList, ListTextKind, ListedKind, OwedKind, Window};
use crate::keyboard::ActKind;
use crate::{Stated, Status};

const DELIVERED: (u32, u32) = (1000, 1100);

/// A file of settings of this test's own, holding `text`, or none yet for nothing.
fn file(name: &str, text: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("quorra-kept-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("settings.txt");
    if !text.is_empty() {
        std::fs::write(&path, text).expect("the settings");
    }
    path
}

fn window(settings: &Stated) -> Window {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf");
    Window::open_under(&fixture, None, settings).expect("open")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default() // not a repair: no file is no line.
}

/// What the file says is what the window begins with, and a word typed for the same thing is nearer.
#[test]
fn a_window_begins_as_the_person_left_it() {
    let path = file("begins", "window-size = 900x700\ntools = row\n");
    let mut settings = Stated::kept_in(path, DELIVERED);
    assert_eq!(settings.window_size(), Some((900, 700)));
    assert_eq!(settings.ribbon().form, 0);
    assert_eq!(window(&settings).ribbon().form, 0);
    assert_eq!(settings.take("--tools=ribbon", None), Ok(1));
    assert_eq!(settings.ribbon().form, 1);
    assert_eq!(window(&settings).ribbon().form, 1);
    let list = settings.list().expect("the list");
    assert!(
        list.contains("the command line") && list.contains("the file"),
        "{list}"
    );
    assert_eq!(Stated::default().list(), Err(Status::NoAnswer));
}

/// What the person changes is in the file at once, and the size at the closing where they gave it one.
#[test]
fn what_the_person_changes_is_kept() {
    let path = file("changes", "");
    let mut settings = Stated::kept_in(path.clone(), DELIVERED);
    settings.sized(DELIVERED);
    let mut window = window(&settings);
    window.takes_size(DELIVERED);
    assert_eq!(window.closes_at(DELIVERED), None);
    assert_eq!(read(&path), "", "nothing was changed");

    window.lay_out(PageLayout::TwoColumnLeft);
    let links = window
        .restriction_rows()
        .iter()
        .position(|row| matches!(row, viewer_host::Row::ActLevel(_)))
        .expect("a level of an act");
    window.choose_restriction(links).expect("a level");
    assert_eq!(window.closes_at((640, 480)), None);
    let kept = read(&path);
    for line in ["page-layout", "640x480"] {
        assert!(kept.contains(line), "{line} is not in {kept:?}");
    }
    // A window without a document keeps its size by the handle.
    assert_eq!(settings.closes_at((700, 500)), None);
    assert!(read(&path).contains("700x500"));
}

/// Under a handle that reads no file, nothing is kept and nothing said.
#[test]
fn a_window_of_any_other_handle_keeps_nothing() {
    let mut window = window(&Stated::default());
    window.takes_size(DELIVERED);
    window.lay_out(PageLayout::OneColumn);
    assert_eq!(window.closes_at((640, 480)), None);
    assert!(Stated::kept(true, DELIVERED).window_size().is_none());
}

/// Where a save goes is a word for a handle that keeps its settings.
#[test]
fn a_handle_that_keeps_takes_the_word_for_saves() {
    let mut kept = Stated::kept(true, DELIVERED);
    assert_eq!(kept.take("--save=beside", None), Ok(1));
}

/// The place of the row called `title`.
fn row(list: &AskedList, title: &str) -> usize {
    (0..list.len())
        .find(|row| list.text(ListTextKind::Row, *row).as_deref() == Ok(title))
        .expect("a row of that name")
}

fn text(list: &AskedList, part: ListTextKind, row: usize) -> String {
    list.text(part, row).expect("words")
}

/// Every setting crosses with the page it stands on; what is chosen, switched or written holds at once
/// and is in the file, and what is no value changes nothing and says why beside its row.
#[test]
fn the_settings_are_a_list_whose_rows_hold_as_they_are_changed() {
    let path = file("list", "");
    let mut window = window(&Stated::kept_in(path.clone(), DELIVERED));
    let mut list = window.list_of(ActKind::Preferences).expect("the settings");
    let pages: Vec<_> = (0..)
        .map_while(|page| list.text(ListTextKind::Page, page).ok())
        .collect();
    assert_eq!(pages.len(), 5, "{pages:?}");
    let memory = row(&list, "Memory for pictures");
    let stands = list.listed(memory).expect("a row");
    assert_eq!(
        (stands.kind, stands.page),
        (ListedKind::Number, pages.len() - 1)
    );
    assert_eq!(text(&list, ListTextKind::Go, 0), "");
    assert_eq!(list.leads(), Err(Status::NoAnswer));

    let layout = row(&list, "How pages are laid out");
    let words = list.listed(layout).expect("a row");
    assert_eq!(words.kind, ListedKind::Words);
    assert_eq!(list.word(layout, words.words), Err(Status::OutOfRange));
    let other = usize::from(words.held == 0);
    assert_eq!(window.list_given(&mut list, layout, other, None), Ok(()));
    assert_eq!(list.listed(layout).map(|row| row.held), Ok(other));
    assert_eq!(
        text(&list, ListTextKind::RowValue, layout),
        list.word(layout, other).expect("a word")
    );
    assert_eq!(
        window.list_given(&mut list, layout, words.words, None),
        Err(Status::OutOfRange)
    );

    let before = text(&list, ListTextKind::RowText, memory);
    let lots = window.list_given(&mut list, memory, 0, Some("lots"));
    assert_eq!(lots, Err(Status::NoAnswer));
    assert!(text(&list, ListTextKind::Refused, memory).ends_with('.'));
    assert_eq!(text(&list, ListTextKind::Refused, layout), "");
    assert_eq!(text(&list, ListTextKind::RowText, memory), before);
    assert_eq!(
        window.list_given(&mut list, memory, 0, None),
        Err(Status::NullArgument)
    );
    assert_eq!(window.list_given(&mut list, memory, 0, Some("7")), Ok(()));
    assert_eq!(text(&list, ListTextKind::Refused, memory), "");
    assert_eq!(text(&list, ListTextKind::RowText, memory), "7");
    // What page one does not need is in a file of its own beside the first.
    let more = read(&path.with_file_name("settings-more.txt"));
    assert!(
        read(&path).contains("page-layout") && more.contains("= 7"),
        "{more}"
    );

    assert_eq!(window.list_back(&mut list, stands.page), Ok(()));
    assert_eq!(text(&list, ListTextKind::RowText, memory), before);
    assert_eq!(list.listed(layout).map(|row| row.held), Ok(other));
    assert_eq!(
        window.list_back(&mut list, pages.len()),
        Err(Status::OutOfRange)
    );
    assert_eq!(
        window.list_answered(&list, Vec::new(), 0),
        Err(Status::WrongKind)
    );
}

/// What the document in front may do has one page and leads to the settings' page of the same; a level
/// given there is this document's and in no file.
#[test]
fn a_document_s_own_levels_are_a_list_too() {
    let path = file("document", "");
    let mut window = window(&Stated::kept_in(path.clone(), DELIVERED));
    window.resize(400, 400, 1.0).expect("resize");
    let mut list = window
        .list_of(ActKind::Restrictions)
        .expect("what this document may do");
    assert_eq!(list.text(ListTextKind::Page, 1), Err(Status::OutOfRange));
    assert_ne!(text(&list, ListTextKind::Heading, 0), "");
    let printing = row(&list, "Printing");
    assert!(text(&list, ListTextKind::RowValue, printing).starts_with("As in Settings"));
    assert_eq!(window.list_given(&mut list, printing, 1, None), Ok(()));
    assert_eq!(
        text(&list, ListTextKind::RowValue, printing),
        "Allow Anyway"
    );
    assert_eq!(read(&path), "");
    let (act, page) = list.leads().expect("a way to the settings");
    let settings = window.list_of(act).expect("the settings");
    assert_eq!(
        text(&settings, ListTextKind::Page, page),
        "What a Document May Do"
    );
    assert_eq!(window.list_back(&mut list, 0), Ok(()));
    assert!(text(&list, ListTextKind::RowValue, printing).starts_with("As in Settings"));
}

/// What another window writes holds here once this one is told, which is owed once; its own writing is
/// no news to it.
#[test]
fn a_setting_changed_in_another_window_is_owed() {
    let path = file("heard", "");
    let settings = Stated::kept_in(path.clone(), DELIVERED);
    let mut window = window(&settings);
    let folder = window.settings_folder().expect("a folder");
    assert_eq!(Some(Path::new(&folder)), path.parent());
    let owed = |window: &mut Window| {
        let owed = window.take_owed();
        (0..owed.len())
            .filter(|at| owed.kind(*at) == Some(OwedKind::Settings))
            .count()
    };
    let mut list = window.list_of(ActKind::Preferences).expect("the settings");
    let memory = row(&list, "Memory for pictures");
    assert_eq!(window.list_given(&mut list, memory, 0, Some("9")), Ok(()));
    window.hear_the_settings();
    assert_eq!(owed(&mut window), 0, "its own");

    let mut other = self::window(&settings);
    let mut theirs = other.list_of(ActKind::Preferences).expect("the settings");
    assert_eq!(other.list_given(&mut theirs, memory, 0, Some("11")), Ok(()));
    window.hear_the_settings();
    assert_eq!(owed(&mut window), 1);
    assert_eq!(text(&list, ListTextKind::RowText, memory), "9");
    assert_eq!(window.list_again(&mut list), Ok(()));
    assert_eq!(text(&list, ListTextKind::RowText, memory), "11");
    assert_eq!(self::window(&Stated::default()).settings_folder(), None);
}

/// *Settings…* of a handle that has no window yet: a change is kept, holds in a window opened afterwards,
/// and a page goes back as delivered. A word typed at the start is what the rows show.
#[test]
fn the_settings_are_changed_before_there_is_a_window() {
    let path = file("without", "");
    let mut settings = Stated::kept_in(path.clone(), DELIVERED);
    assert_eq!(settings.take("--remember-files=on", None), Ok(1));
    assert_eq!(settings.take("--private", None), Ok(1));
    let mut list = settings.rows().expect("the rows");
    let at = |list: &AskedList, name: &str| {
        (0..list.len())
            .find(|row| list.text(ListTextKind::Row, *row).as_deref() == Ok(name))
            .unwrap_or_else(|| panic!("{name} is a row"))
    };
    let remember = viewer_host::settings_dialogue::pages(&settings.keeper(), |_| None)
        .into_iter()
        .flat_map(|page| page.rows)
        .position(|row| row.name == viewer_host::kept_settings::Name::RememberFiles)
        .expect("the switch");
    assert_eq!(
        list.text(ListTextKind::RowValue, remember).as_deref(),
        Ok("On")
    );
    assert!(settings.keeper().files().is_private());

    let tools = at(&list, "Tools");
    let held = list.listed(tools).expect("a row").held;
    assert_eq!(settings.row_given(&mut list, tools, 1 - held, None), Ok(()));
    assert_eq!(list.listed(tools).map(|row| row.held), Ok(1 - held));
    assert!(read(&path).contains("tools"), "{}", read(&path));
    let form = settings.ribbon().form;
    assert_eq!(window(&settings).ribbon().form, form);
    let page = list.listed(tools).expect("a row").page;
    assert_eq!(settings.rows_back(&mut list, page), Ok(()));
    assert_ne!(settings.ribbon().form, form);
    assert!(!read(&path).contains("tools"), "{}", read(&path));

    // Without a file there is no such list, and a caller's own handle has none.
    assert_eq!(Stated::default().rows().err(), Some(Status::NoAnswer));
    assert_eq!(Stated::default().starting().err(), Some(Status::NoAnswer));
}
