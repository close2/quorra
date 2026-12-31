//! The dialogues that are a list, and *Go to Page…*, as a C caller has them (ADRs 11312, 11330,
//! 11332 and 11420). The words and what an answer means are `viewer_host`'s and tested there.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use viewer_core::{Command, DocumentId, Edit};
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
    // The first resize joins the open for a while only, which a busy machine can be longer than.
    until(&mut window, "the document opens", |window| {
        window.state.awaiting.is_none()
    });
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
    assert_eq!(list.len(), 5);
    for row in 0..list.len() {
        assert_eq!(list.listed(row).expect("a row").kind, ListedKind::Tick);
        assert_ne!(list.text(ListTextKind::RowSentence, row), Ok(String::new()));
    }
    assert_eq!(list.listed(5), Err(Status::OutOfRange));
    let about = list.text(ListTextKind::About, 0).expect("words");
    assert!(about.contains("Hidden layers stay in it"), "{about}");
    assert_eq!(
        window.list_answered(&list, vec![true], 0),
        Err(Status::OutOfRange),
        "four ticks are missing"
    );
    let next = window.list_answered(&list, vec![true, false, false, false, false], 0);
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
        .list_answered(&list, vec![false; 5], 0)
        .expect("answered");
    assert_eq!(choose(&mut window, "Save a Copy…"), ActKind::SaveCopy);
    assert!(window.copy_name().ends_with(".edited.pdf"));
    std::fs::remove_dir_all(directory).expect("removed");
}

/// The people a copy is for are ticked and added by the calls the other lists have, each step is the same act
/// again, and the copy opens with the key of each and not without.
#[test]
fn a_copy_for_people_is_asked_step_by_step() {
    let people = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf-pki/tests/people");
    let (mut window, directory) = opened("people");
    assert_eq!(
        choose(&mut window, viewer_host::for_people::COMMAND),
        ActKind::CopyForPeople
    );
    let mut list = window.list_of(ActKind::CopyForPeople).expect("a list");
    let title = list.text(ListTextKind::ChooseTitle, 0).expect("a title");
    assert_eq!(title, viewer_host::for_people::FILES_TITLE);
    let endings = list.text(ListTextKind::ChooseEndings, 0).expect("endings");
    assert!(endings.lines().any(|ending| ending == "cer"), "{endings}");
    let kinds = |list: &super::AskedList| -> Vec<ListedKind> {
        (0..list.len())
            .map(|row| list.listed(row).expect("a row").kind)
            .collect()
    };
    let before = kinds(&list);
    let what_each = before.len() - 1;
    window
        .list_given(&mut list, what_each, 1, None)
        .expect("ticked");
    let more = before
        .iter()
        .position(|kind| *kind == ListedKind::More)
        .expect("More");
    assert_eq!(
        window.list_given(&mut list, more, 1, None),
        Err(Status::WrongKind)
    );
    let files = ["anna.cer", "ben.cer"].map(|name| people.join(name).display().to_string());
    window
        .list_given(&mut list, 0, 0, Some(&files.join("\n")))
        .expect("added");
    let now = kinds(&list);
    assert_eq!(now.len(), before.len() + 2);
    let ticked: Vec<bool> = (0..now.len())
        .filter(|row| now[*row] == ListedKind::Tick)
        .map(|row| list.listed(row).expect("a row").held != 0)
        .collect();
    // Oneself, the two and what each may do; whoever signed the document, if anybody, is not.
    assert_eq!(ticked.iter().filter(|ticked| **ticked).count(), 4);
    let next = window.list_answered(&list, ticked, 0);
    assert_eq!(next, Ok(ActKind::CopyForPeople));

    let list = window.list_of(ActKind::CopyForPeople).expect("who one is");
    assert_eq!(
        list.text(ListTextKind::Row, 1).as_deref(),
        Ok("Ben Beispiel")
    );
    let next = window.list_answered(&list, Vec::new(), 1);
    assert_eq!(next, Ok(ActKind::CopyForPeople));
    let list = window
        .list_of(ActKind::CopyForPeople)
        .expect("what Anna may");
    assert_eq!(list.text(ListTextKind::ChooseTitle, 0).as_deref(), Ok(""));
    let next = window.list_answered(&list, vec![true, false, false, false], 0);
    assert_eq!(next, Ok(ActKind::SaveCopy));
    assert!(window.copy_name().ends_with(".for-certain-people.pdf"));

    let place = directory.join("copy.pdf");
    window.save_copy(window.document_shown(), &place);
    until(&mut window, "the copy", |window| {
        !window.state.cleaner.is_running()
    });
    let words = said(&mut window);
    let names = |words: &String| words.contains("you and Anna Beispiel");
    assert!(words.iter().any(names), "{words:?}");
    let copy = std::fs::read(&place).expect("the copy");
    assert!(pdf_syntax::Document::open(copy).is_err());

    // Asked for anew it begins at its first step.
    choose(&mut window, viewer_host::for_people::COMMAND);
    let list = window.list_of(ActKind::CopyForPeople).expect("a list");
    assert_eq!(list.text(ListTextKind::Row, 0).as_deref(), Ok("You"));
    std::fs::remove_dir_all(directory).expect("removed");
}

/// The lines of a password are judged as they are typed, an answer they are not good for is refused, and the
/// copy that is written opens with what was typed and not without; a plain copy asked for afterwards has none.
#[test]
fn a_copy_is_locked_with_what_was_typed_twice() {
    let (mut window, directory) = opened("locked");
    assert_eq!(
        choose(&mut window, viewer_host::locked::COMMAND),
        ActKind::LockedCopy
    );
    let mut list = window.list_of(ActKind::LockedCopy).expect("a list");
    let kinds: Vec<ListedKind> = (0..list.len())
        .map(|row| list.listed(row).expect("a row").kind)
        .collect();
    let lines: Vec<usize> = (0..kinds.len())
        .filter(|row| kinds[*row] == ListedKind::Password)
        .collect();
    let none = vec![
        false;
        kinds
            .iter()
            .filter(|kind| **kind == ListedKind::Tick)
            .count()
    ];
    assert_eq!((lines.len(), none.len()), (4, 4), "{kinds:?}");
    let judged = list.judged(none.clone()).expect("judged");
    assert!(!judged.good && !judged.says.is_empty(), "{judged:?}");
    assert_eq!(list.judged(Vec::new()), Err(Status::OutOfRange));
    assert_eq!(
        window.list_answered(&list, none.clone(), 0),
        Err(Status::NoAnswer)
    );

    let word = "nineteen herons at low tide";
    let shows = list.len();
    assert_eq!(
        list.type_in(shows, word.to_owned().into()),
        Err(Status::OutOfRange)
    );
    assert_eq!(
        list.type_in(2, word.to_owned().into()),
        Err(Status::WrongKind)
    );
    list.type_in(lines[0], word.to_owned().into())
        .expect("typed");
    assert!(!list.judged(none.clone()).expect("judged").good);
    list.type_in(lines[1], word.to_owned().into())
        .expect("typed again");
    assert!(list.judged(none.clone()).expect("judged").good);
    assert!(!format!("{list:?}").contains("herons"));
    let mut held = none.clone();
    held[0] = true;
    assert!(
        !list.judged(held).expect("judged").good,
        "a tick needs the second password"
    );
    assert_eq!(window.list_answered(&list, none, 0), Ok(ActKind::SaveCopy));
    assert!(window.copying.is_some());
    window.no_copy();
    assert!(window.copying.is_none(), "no place, and nothing is kept");
    assert_eq!(
        window.list_answered(&list, vec![false; 4], 0),
        Ok(ActKind::SaveCopy)
    );
    let place = directory.join("locked.pdf");
    window.save_copy(window.document_shown(), &place);
    until(&mut window, "the locked copy", |window| {
        !window.state.cleaner.is_running()
    });
    let words = said(&mut window);
    assert!(
        !words.iter().any(|said| said.contains("herons")),
        "{words:?}"
    );
    // The viewer's name for the document, and not the caller's: that one counts through the whole process.
    let front = window.state.documents.focused();
    let command = viewer_host::message_line::Reply::CopyTheCommand;
    // No line stands before the first page is seen, and the copy can be written sooner than that.
    until(
        &mut window,
        &format!("the line that offers the command, after {words:?}"),
        |window| {
            let offered = window.state.messages.all(front);
            offered.iter().any(|line| line.saying.offers(command))
        },
    );
    window.replied(command);
    let owed = window.take_owed();
    let on_the_clipboard = (0..owed.len())
        .find(|index| owed.kind(*index) == Some(crate::OwedKind::Clipboard))
        .and_then(|index| owed.text(index).ok())
        .expect("the command");
    assert!(on_the_clipboard.starts_with("quorra-transform protect "));
    assert!(!on_the_clipboard.contains("herons"), "{on_the_clipboard}");
    let mut copy =
        Window::open(&place, None, viewer_host::policy::Words::default()).expect("the copy");
    copy.message_measured(48);
    copy.resize(600, 600, 1.0).expect("resize");
    let owed = copy.take_owed();
    assert!(
        (0..owed.len()).any(|index| owed.kind(index) == Some(crate::OwedKind::Password)),
        "the copy asks for its password: {words:?}"
    );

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

    // And is saved as exactly what was signed: this file ends with its one signature.
    let name = window.copy_name();
    assert!(name.ends_with("signed it.pdf"), "{name}");
    let place = directory.join(&name);
    assert_eq!(choose(&mut window, "Save a Copy…"), ActKind::SaveCopy);
    window.save_copy(window.document_shown(), &place);
    let shown = window
        .state
        .viewer
        .as_it_was(window.state.documents.focused());
    let shown = shown
        .expect("as it was")
        .whole()
        .expect("in memory")
        .to_vec();
    assert_eq!(std::fs::read(&place).expect("written"), shown);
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

/// After the yes the caller's system is told of the document, *Open Recent…* lists it with the one that is
/// gone, which only the second button takes, and what is forgotten is taken out of the system's list too.
#[test]
fn the_last_files_are_chosen_from_or_forgotten() {
    use viewer_host::remembered::{Files, Remember};
    let (mut window, directory) = opened("recent");
    window.state.files = Files::kept_at(Some(directory.join("files.txt")), false);
    let told = |window: &mut Window, kind| {
        let owed = window.take_owed();
        (0..owed.len())
            .filter(|index| owed.kind(*index) == Some(kind))
            .filter_map(|index| owed.text(index).ok().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let recent = "Open Recent…";
    until(&mut window, "a page to put up", |window| {
        !window.frames().is_empty()
    });
    window.presented();
    assert_eq!(
        told(&mut window, crate::OwedKind::FileOpened),
        Vec::<String>::new()
    );
    let row = |label: &str| menu::rows().iter().position(|entry| entry.label == label);
    let why = |window: &Window, label| {
        let at = row(label).expect("a row");
        menu::reason(Some(window), &menu::rows()[at])
    };
    assert_eq!(
        why(&window, recent),
        Some(viewer_host::remembered::NOT_REMEMBERED)
    );

    let _ = choose(&mut window, "Remember Files");
    assert_eq!(window.state.look.remember, Remember::On);
    let here = directory.join("letter.pdf").display().to_string();
    assert_eq!(
        told(&mut window, crate::OwedKind::FileOpened),
        std::slice::from_ref(&here)
    );
    let gone = directory.join("gone.pdf");
    let mut other = Files::kept_at(Some(directory.join("files.txt")), false);
    other.arrived(DocumentId(9), &gone, Remember::On, None);
    other.window_closed();

    assert_eq!(why(&window, recent), None);
    assert_eq!(choose(&mut window, recent), ActKind::OpenRecent);
    let list = window.list_of(ActKind::OpenRecent).expect("a list");
    let text = |part, row| list.text(part, row).expect("words");
    assert_eq!(text(ListTextKind::Go, 0), "Open");
    assert_eq!(text(ListTextKind::Other, 0), "Forget This File");
    assert_eq!(list.len(), 2);
    let at = (0..2)
        .find(|row| text(ListTextKind::Row, *row) == "gone.pdf")
        .expect("the one that is gone");
    assert_eq!(list.listed(at).map(|row| row.kind), Ok(ListedKind::Gone));
    assert_eq!(
        list.listed(1 - at).map(|row| row.kind),
        Ok(ListedKind::Choice)
    );
    assert_eq!(
        window.list_answered(&list, Vec::new(), at),
        Err(Status::NoAnswer)
    );
    assert_eq!(window.list_other(&list, 2), Err(Status::OutOfRange));
    assert_eq!(window.list_other(&list, at), Ok(()));
    assert_eq!(
        told(&mut window, crate::OwedKind::FileForgotten),
        [gone.display().to_string()]
    );
    assert_eq!(
        window.list_answered(&list, Vec::new(), 1 - at),
        Ok(ActKind::Nothing)
    );
    until(&mut window, "it opens beside", |window| {
        window.document_count() == 2
    });

    let _ = choose(&mut window, "Forget All Files");
    assert_eq!(told(&mut window, crate::OwedKind::FileForgotten), [here]);
    assert_eq!(
        window.list_of(ActKind::OpenRecent).err(),
        Some(Status::NoAnswer)
    );
    let states = window.list_of(ActKind::EarlierStates).expect("a list");
    assert_eq!(window.list_other(&states, 0), Err(Status::WrongKind));
    std::fs::remove_dir_all(directory).expect("removed");
}
