//! Taking a word out of a document as a C caller does it (ADR 11495). What is a mark, what is said of the
//! marks and what the removal reaches is `viewer_host`'s and `pdf_transform`'s and tested there.

use std::path::Path;
use std::time::{Duration, Instant};

use viewer_core::{Command, Selection};
use viewer_host::menu::Task;
use viewer_host::native_window::NativeWindow as _;
use viewer_seat::unheard::Asked;

use super::{ActKind, ListTextKind, Window};
use crate::{OwedKind, Status, menu};

/// A window with a line above its page on [`super::context_menu_tests::document`], in `directory`.
fn opened(directory: &Path) -> Window {
    std::fs::create_dir_all(directory).expect("a directory");
    let made = super::context_menu_tests::document("blackout");
    let path = directory.join("letter.pdf");
    std::fs::copy(&made, &path).expect("the document");
    std::fs::remove_file(made).expect("the first of it");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.message_measured(48);
    window.resize(600, 600, 1.0).expect("resize");
    until(&mut window, "a page to put up", |window| {
        !window.frames().is_empty()
    });
    window.presented();
    window
}

fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while !done(window) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.tick();
    }
}

fn row(label: &str) -> usize {
    menu::rows()
        .iter()
        .position(|entry| entry.label == label)
        .expect("a row of that name")
}

/// The number of the line that says `sentence`, and the place of its button `act`.
fn button(window: &Window, sentence: &str, act: &str) -> Option<(u64, usize)> {
    window
        .messages()
        .iter()
        .find(|line| line.saying.sentence.contains(sentence))
        .and_then(|line| {
            let at = line.acts().position(|does| does.label == act)?;
            Some((line.number, at))
        })
}

fn press(window: &mut Window, sentence: &str, act: &str) -> ActKind {
    until(window, sentence, |window| {
        button(window, sentence, act).is_some()
    });
    let (number, at) = button(window, sentence, act).expect("a button");
    window.message_act(number, at).0
}

/// Every word of the page in front, as a copy of it has them, and nothing marked after it: words that
/// are marked are the ones *Black Out Every Place…* looks for.
fn words(window: &mut Window) -> String {
    let _ = window.take_owed();
    window.dispatch(Command::Select(Selection::All));
    window.choose(row("Copy")).expect("a row");
    window.dispatch(Command::Select(Selection::None));
    let owed = window.take_owed();
    (0..owed.len())
        .filter(|index| owed.kind(*index) == Some(OwedKind::Clipboard))
        .filter_map(|index| owed.text(index).ok().map(str::to_owned))
        .collect()
}

/// A word is looked for, its places marked, what goes is said in a dialogue without a row, the place is asked
/// for under a name of its own, and the new file opens from the line, without the word and beside the first.
#[test]
fn a_word_is_taken_out_into_a_new_file_that_is_opened_from_the_line() {
    let directory =
        std::env::temp_dir().join(format!("quorra-ffi-blackout-{}", std::process::id()));
    let mut window = opened(&directory);
    let takes_out = row("Take Out What Is Marked…");
    let entry = &menu::rows()[takes_out];
    assert_eq!(entry.task, Task::Edit);
    assert_eq!(
        menu::reason(Some(&window), entry),
        Some(viewer_host::blackout::NOTHING_MARKED)
    );
    assert_eq!(
        window.list_of(ActKind::TakeOut).err(),
        Some(Status::NoAnswer)
    );
    assert_eq!(words(&mut window), "harbour lights");

    window.find("harbour", false);
    let every = window.choose(row("Black Out Every Place…")).expect("a row");
    assert_eq!(every.0, ActKind::Nothing);
    until(&mut window, "the word is found", |window| {
        !window.state.looking()
    });
    let found: Vec<_> = window
        .messages()
        .iter()
        .flat_map(|line| line.acts().map(|act| act.label).collect::<Vec<_>>())
        .collect();
    assert!(found.contains(&"Mark It"), "{found:?}");
    assert_eq!(press(&mut window, "harbour", "Mark It"), ActKind::Nothing);

    assert_eq!(menu::reason(Some(&window), entry), None);
    assert_eq!(
        press(&mut window, "Nothing is removed yet", "Take Them Out…"),
        ActKind::TakeOut
    );
    // Whether the document may be changed, or what is marked in it, is not known yet: that is said, and not
    // that nothing is marked (ADR 11566).
    for unknown in [
        |asked: Asked<'_>| matches!(asked, Asked::Allowed),
        |asked: Asked<'_>| matches!(asked, Asked::MarkedPages),
    ] {
        let _silence = viewer_seat::unheard::for_the_next(1, unknown);
        assert_eq!(
            window.list_of(ActKind::TakeOut).err(),
            Some(Status::NoAnswer)
        );
        assert!(
            window
                .messages()
                .iter()
                .any(|line| line.saying.sentence == viewer_host::answering::NOT_ANSWERED_YET)
        );
    }
    let list = window.list_of(ActKind::TakeOut).expect("the words");
    assert!(list.is_empty(), "there is nothing to choose");
    let about = list.text(ListTextKind::About, 0).expect("words");
    assert!(
        about.starts_with("1 place is marked: 1 on page 1."),
        "{about}"
    );
    assert!(list.judged(Vec::new()).expect("judged").good);
    assert_eq!(
        window.list_answered(&list, Vec::new(), 0),
        Ok(ActKind::SaveCopy)
    );
    assert_eq!(window.copy_name(), "letter.blacked-out.pdf");
    let place = directory.join("away.pdf");
    window.save_copy(window.document_shown(), &place);
    until(&mut window, "the new file", |window| {
        !window.state.cleaner.is_running()
    });

    let done = "1 place on 1 page taken out, and its words are nowhere else in the new file.";
    assert!(button(&window, done, "What Was Taken Out").is_some());
    assert_eq!(
        press(&mut window, done, "Open the New File"),
        ActKind::Nothing
    );
    until(&mut window, "it opens beside", |window| {
        window.document_count() == 2
            && window.title().starts_with("away.pdf")
            && !window.frames().is_empty()
    });
    assert_eq!(words(&mut window).trim(), "lights");
    std::fs::remove_dir_all(directory).expect("removed");
}
