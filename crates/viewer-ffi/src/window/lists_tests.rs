//! The two dialogues that are a list, and *Go to Page…*, as a C caller has them (ADRs 11312, 11330 and
//! 11332). The words and what an answer means are `viewer_host`'s and tested there.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::{Command, Edit};
use viewer_host::context_menu::Asked;
use viewer_host::native_window::NativeWindow as _;

use viewer_host::{Key, Modifiers};

use super::{ListTextKind, ListedKind, Window};
use crate::keyboard::ActKind;
use crate::{Status, menu};

/// A file with one signature and a comment added to it since, so that it was saved in more than one state
/// (ISO 32000-2 §7.5.6).
const SIGNED: &[u8] =
    include_bytes!("../../../pdf-signature/tests/fixtures/signed/16-valid-then-comment-added.pdf");

/// A directory of `test`'s own, with the signed file in it, and a window on that.
fn opened(test: &str) -> (Window, PathBuf) {
    let directory =
        std::env::temp_dir().join(format!("quorra-ffi-list-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("letter.pdf");
    std::fs::write(&path, SIGNED).expect("the document");
    let mut window = on(&path);
    let _ = said(&mut window);
    (window, directory)
}

fn on(path: &Path) -> Window {
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.message_measured(48);
    window.resize(600, 600, 1.0).expect("resize");
    window
}

/// Every sentence the window owes, taken.
fn said(window: &mut Window) -> Vec<String> {
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|index| owed.kind(*index) == Some(crate::OwedKind::Said))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect()
}

fn choose(window: &mut Window, label: &str) -> ActKind {
    let row = menu::rows()
        .iter()
        .position(|entry| entry.label == label)
        .expect("a row of that name");
    window.choose(row).expect("a row").0
}

fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while !done(window) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.tick();
    }
}

/// The ticks are shown as the shared dialogue has them, their answer asks for the place under the copy's own
/// name, and the clean copy is what is written there; a plain copy asked for afterwards is a plain one.
#[test]
fn a_clean_copy_is_ticked_and_then_placed() {
    let (mut window, directory) = opened("clean");
    assert_eq!(
        choose(&mut window, viewer_host::clean::COMMAND),
        ActKind::CleanCopy
    );
    let list = window.list_of(ActKind::CleanCopy).expect("a list");
    assert_eq!(list.len(), 3);
    for row in 0..list.len() {
        assert_eq!(list.listed(row).expect("a row").kind, ListedKind::Tick);
        assert_ne!(list.text(ListTextKind::RowSentence, row), Ok(String::new()));
    }
    assert_eq!(list.listed(3), Err(Status::OutOfRange));
    let about = list.text(ListTextKind::About, 0).expect("words");
    assert!(about.contains("Layers that are hidden"), "{about}");
    assert_eq!(
        window.list_answered(&list, vec![true], 0),
        Err(Status::OutOfRange),
        "two ticks are missing"
    );
    let next = window.list_answered(&list, vec![true, false, false], 0);
    assert_eq!(next, Ok(ActKind::SaveCopy));
    assert!(window.copy_name().ends_with(".clean.pdf"));

    let place = directory.join("copy.pdf");
    window.save_copy(window.document_shown(), &place);
    until(&mut window, "the clean copy", |window| {
        !window.state.cleaner.is_running()
    });
    let words = said(&mut window);
    let written = |words: &String| words.contains("The clean copy is written");
    assert!(words.iter().any(written), "{words:?}");
    assert!(
        std::fs::read(&place)
            .expect("the copy")
            .starts_with(b"%PDF-")
    );

    let list = window.list_of(ActKind::CleanCopy).expect("a list");
    window
        .list_answered(&list, vec![false; 3], 0)
        .expect("answered");
    assert_eq!(choose(&mut window, "Save a Copy…"), ActKind::SaveCopy);
    assert!(window.copy_name().ends_with(".edited.pdf"));
    std::fs::remove_dir_all(directory).expect("removed");
}

/// A state that is chosen opens in a tab of its own under a name of its own, where nothing can be changed;
/// an answer that comes after another document took the front does nothing, and that is said.
#[test]
fn an_earlier_state_opens_beside_the_file() {
    let (mut window, directory) = opened("states");
    assert_eq!(
        choose(&mut window, "Earlier States…"),
        ActKind::EarlierStates
    );
    let list = window.list_of(ActKind::EarlierStates).expect("a list");
    assert!(list.len() >= 2, "{list:?}");
    assert_eq!(list.listed(0).map(|row| row.kind), Ok(ListedKind::Choice));
    assert_eq!(
        window.list_answered(&list, Vec::new(), list.len()),
        Err(Status::OutOfRange)
    );
    let oldest = list.len().saturating_sub(1);
    assert_eq!(
        window.list_answered(&list, Vec::new(), oldest),
        Ok(ActKind::Nothing)
    );
    until(&mut window, "the state opens", |window| {
        window.document_count() == 2
    });
    assert_eq!(window.focused_document(), 1);
    let label = window.document_label(1).expect("a tab");
    assert!(label.contains("in state 1"), "{label}");
    let title = window.title();
    assert!(title.contains("in state 1 (read-only) — page 1"), "{title}");
    let _ = said(&mut window);
    window.dispatch(Command::Edit(Edit::Note {
        at: (100.0, 100.0),
        text: "no".to_owned(),
    }));
    let words = said(&mut window);
    assert!(!words.is_empty(), "a note is refused, and that is said");
    let front = window.state.documents.focused();
    assert_eq!(viewer_host::past::lines(&window.state.viewer, front), []);

    let _ = said(&mut window);
    assert_eq!(
        window.list_answered(&list, Vec::new(), oldest),
        Ok(ActKind::Nothing)
    );
    let words = said(&mut window);
    let gone = viewer_host::asker::ASKER_GONE;
    assert!(words.iter().any(|said| said.contains(gone)), "{words:?}");
    assert_eq!(window.document_count(), 2);
    std::fs::remove_dir_all(directory).expect("removed");
}

/// What a signature signed opens the same way, from the menu over the signature, which the keyboard reaches
/// too, and the line above it says what is shown.
#[test]
fn what_was_signed_opens_from_the_menu_over_the_signature() {
    let (mut window, directory) = opened("signed");
    let signed = menu::rows()
        .iter()
        .position(|entry| entry.label == "Show the Signed Version")
        .expect("a row of that name");
    let offers = |window: &Window, groups: usize| {
        (0..groups).any(|group| window.menu_lines(group).expect("a group").contains(&signed))
    };
    let reached = (0..4).any(|_| {
        window.press(Key::Tab, Modifiers::default());
        let menu = window.open_the_menu(Asked::WithTheKeyboard);
        menu.is_ok_and(|(groups, _)| offers(&window, groups))
    });
    assert!(reached, "Tab comes to the signature");
    assert_eq!(
        window.choose_in_the_menu(signed),
        Ok((ActKind::Nothing, 0.0))
    );
    until(&mut window, "the signed version opens", |window| {
        window.document_count() == 2 && !window.messages().is_empty()
    });
    assert_eq!(window.focused_document(), 1);
    let label = window.document_label(1).expect("a tab");
    assert!(label.contains("signed it"), "{label}");
    let title = window.title();
    assert!(title.contains("signed it (read-only)"), "{title}");
    std::fs::remove_dir_all(directory).expect("removed");
}

/// The page's field is asked for with the tools in sight, also where the person hid them; where the document
/// asks for a window without tools that is said, and the caller is given nothing to do (§12.2's
/// `/HideToolbar`, Table 147).
#[test]
fn go_to_page_has_its_field_or_says_why_not() {
    let (mut window, directory) = opened("page");
    window.state.tools.hidden = true;
    assert_eq!(choose(&mut window, "Go to Page…"), ActKind::GoToPage);
    assert!(!window.state.tools.hidden);

    let bare = directory.join("bare.pdf");
    let catalog = "/ViewerPreferences << /HideToolbar true >>";
    super::chrome_tests::document_stating(&bare, catalog, "1");
    let mut window = on(&bare);
    let _ = said(&mut window);
    assert_eq!(choose(&mut window, "Go to Page…"), ActKind::Nothing);
    let words = said(&mut window);
    let why = viewer_host::tools::NO_PAGE_FIELD;
    assert!(words.iter().any(|said| said.contains(why)), "{words:?}");
    std::fs::remove_dir_all(directory).expect("removed");
}

/// Another act has no list, and is told so.
#[test]
fn an_act_without_a_list_is_refused() {
    let (mut window, directory) = opened("none");
    assert_eq!(
        window.list_of(ActKind::Print).err(),
        Some(Status::WrongKind)
    );
    std::fs::remove_dir_all(directory).expect("removed");
}
