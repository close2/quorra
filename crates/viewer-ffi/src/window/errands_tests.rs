//! An errand as a C caller has it (ADR 11659): begun with a file and no page drawn, and the line at its end
//! with what the caller's own program can do.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use viewer_host::errand::Errand;
use viewer_host::smaller::{Choice, Id};

use super::errands::{
    ErrandTextKind, HAND_GOES_ON, HAND_SENDS, HAND_SHOWS, WorkKind, at, menu_row,
};
use super::message_line::MessageTextKind;
use super::{Owing, Window};
use crate::keyboard::ActKind;
use crate::{OwedKind, Status, menu};

const LOOSE: &[u8] = include_bytes!("../../../viewer-host/tests/fixtures/packed-loosely.pdf");

fn opened(name: &str) -> (PathBuf, Window) {
    let directory = std::env::temp_dir().join(format!("quorra-ffi-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("letter.pdf");
    std::fs::write(&path, LOOSE).expect("the document");
    let window = Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    (directory, window)
}

fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while !done(window) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.tick();
    }
}

fn owed(window: &mut Window, wanted: OwedKind) -> Option<(Owing, usize)> {
    let owed = window.take_owed();
    let found = (0..owed.len()).find(|index| owed.kind(*index) == Some(wanted));
    found.map(|index| (owed, index))
}

/// Presses the button called `label` on the line that is up.
fn press(window: &mut Window, label: &str) -> ActKind {
    let (number, _, acts) = window.message(0).expect("a line");
    let act = (0..acts).find(|act| {
        window
            .message_text(0, MessageTextKind::Act, *act)
            .as_deref()
            == Ok(label)
    });
    window.message_act(number, act.expect(label)).0
}

/// Every tile has its words, and its name and picture are its command's.
#[test]
fn the_tiles_are_read_through_the_interface() {
    for (place, errand) in Errand::ALL.into_iter().enumerate() {
        assert_eq!(at(place), Ok(errand));
        let row = menu_row(errand).expect("in the menus");
        assert_eq!(menu::rows()[row].label, errand.command());
    }
    assert_eq!(at(Errand::ALL.len()), Err(Status::OutOfRange));
    assert_eq!(ErrandTextKind::Word.of(Errand::Smaller), "smaller");
}

/// A file is made smaller without a size of the window, so without a frame; then what the caller said it can
/// do is offered and owed.
#[test]
fn an_errand_is_done_without_a_page() {
    let (directory, mut window) = opened("errand");
    window.message_measured(40);
    assert_eq!(window.hands(8), Err(Status::OutOfRange));
    window
        .hands(HAND_SHOWS | HAND_SENDS | HAND_GOES_ON)
        .expect("its bits");
    window.begin(Errand::Smaller).expect("no size yet");
    assert_eq!(window.begin(Errand::Smaller), Err(Status::WrongKind));
    until(&mut window, "the dialogue", |window| {
        window.smaller().is_ok()
    });
    assert!(owed(&mut window, OwedKind::Smaller).is_some());
    assert_eq!(window.frame_count(), 0);
    window
        .smaller_pressed(Id::Choice(Choice::Good).number())
        .expect("a row");
    until(&mut window, "the sizes", |window| {
        window
            .smaller()
            .is_ok_and(|read| read.stands() == (true, false))
    });
    window.smaller_goes().expect("a file");
    let place = directory.join("copy.pdf");
    window.save_copy(window.document_shown(), &place);
    let place = place.to_str().expect("UTF-8");

    assert_eq!(press(&mut window, "Show in Folder"), ActKind::Nothing);
    let (record, index) = owed(&mut window, OwedKind::ShowFile).expect("owed");
    assert_eq!(record.text(index), Ok(place));
    press(&mut window, "Send…");
    assert!(owed(&mut window, OwedKind::SendFile).is_some());
    assert_eq!(press(&mut window, "Next…"), ActKind::NextErrand);
    let list = window.list_of(ActKind::NextErrand).expect("the short list");
    window.list_answered(&list, Vec::new(), 1).expect("a row");
    let (record, index) = owed(&mut window, OwedKind::BeginErrand).expect("owed");
    assert_eq!(record.text(index), Ok(place));
    assert_eq!(record.errand(index).and_then(at), Ok(Errand::BlackOut));
    assert_eq!(window.frame_count(), 0);
    // Nothing is being made, by which a caller knows that another errand may take its place.
    assert_eq!(window.work(), WorkKind::Nothing);

    // *Open* has the new file beside the one it was made of, which nobody asked to see: the caller closes
    // that one, and the window has its size then.
    press(&mut window, "Open");
    assert_eq!(window.document_count(), 2);
    window.choose_document(0).expect("the first");
    assert!(!window.close_document());
    assert_eq!(window.document_count(), 1);
    window.resize(600, 600, 1.0).expect("a size");
    until(&mut window, "the page", |window| window.frame_count() > 0);
    assert!(window.title().contains("copy.pdf"), "{}", window.title());
    std::fs::remove_dir_all(directory).expect("removed");
}

/// The archive file's chooser comes without a page too, and an errand on the pages waits for one.
#[test]
fn the_other_two_begin_as_they_are_done() {
    let (directory, mut window) = opened("errand-archive");
    window.begin(Errand::Archive).expect("no size yet");
    until(&mut window, "the chooser", |window| {
        window.choosing.is_some()
    });
    assert!(owed(&mut window, OwedKind::Archive).is_some());
    window.archive_steps_open();
    until(&mut window, "the steps in its place", |window| {
        window.smaller().is_ok()
    });
    assert_eq!(window.archive(0, 0), Err(Status::NoAnswer));
    std::fs::remove_dir_all(directory).expect("removed");

    let (directory, mut window) = opened("errand-black-out");
    window.begin(Errand::BlackOut).expect("no size yet");
    window.resize(600, 600, 1.0).expect("a size");
    until(&mut window, "the tool", |window| {
        window.state.errand.is_none() && window.frame_count() > 0
    });
    assert!(window.state.showing.annotating.blacks_out());
    std::fs::remove_dir_all(directory).expect("removed");
}
