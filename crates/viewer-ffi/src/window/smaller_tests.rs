//! *Make Smaller…* as a C caller has it (ADR 11588). What the rows say is `viewer_host`'s and tested there.

use std::time::{Duration, Instant};

use viewer_host::smaller::{COMMAND, Choice, Id};

use super::{SmallerTextKind, Window};
use crate::keyboard::ActKind;
use crate::{OwedKind, Status, menu};

const LOOSE: &[u8] = include_bytes!("../../../viewer-host/tests/fixtures/packed-loosely.pdf");

fn owes(window: &mut Window, wanted: OwedKind) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| owed.kind(index) == Some(wanted))
}

fn until(window: &mut Window, what: &str, done: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while !done(window) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what}");
        std::thread::sleep(Duration::from_millis(5));
        window.tick();
    }
}

/// The act is the caller's to answer; the dialogue is read, told what was pressed and typed, and its file
/// goes where the caller's own chooser says. Each time it is another that is owed, and it is gone once the
/// file is written.
#[test]
fn a_smaller_copy_is_made_through_the_interface() {
    let directory = std::env::temp_dir().join(format!("quorra-ffi-smaller-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("letter.pdf");
    std::fs::write(&path, LOOSE).expect("the document");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 600, 1.0).expect("resize");
    until(&mut window, "the document opens", |window| {
        window.state.awaiting.is_none()
    });
    let row = menu::rows()
        .iter()
        .position(|entry| entry.label == COMMAND)
        .expect("in the menus");
    assert_eq!(window.choose(row).expect("a row").0, ActKind::MakeSmaller);
    assert_eq!(window.smaller().err(), Some(Status::NoAnswer));
    assert_eq!(window.smaller_goes(), Err(Status::NoAnswer));

    window.smaller_open();
    until(&mut window, "the dialogue", |window| {
        window.smaller().is_ok()
    });
    assert!(owes(&mut window, OwedKind::Smaller));
    until(&mut window, "the sizes", |window| {
        window
            .smaller()
            .is_ok_and(|read| read.stands() == (true, false))
    });
    let good = Id::Choice(Choice::Good).number();
    window.smaller_pressed(good).expect("a row");
    assert_eq!(window.smaller_pressed(8), Err(Status::OutOfRange));
    assert!(owes(&mut window, OwedKind::Smaller));
    let read = window.smaller().expect("up");
    let rows: Vec<_> = (0..read.len())
        .map(|row| read.row(row).expect("a row"))
        .collect();
    assert_eq!(rows[0].kind, 0);
    assert_eq!(rows[0].slices, 5);
    let across: u32 = (0..5).map(|at| read.slice(0, at).expect("a part").0).sum();
    assert!((995..=1000).contains(&across), "{across}");
    let at = rows.iter().position(|row| row.id == good).expect("there");
    assert!(rows[at].on);
    let aloud = read.text(SmallerTextKind::Aloud, at).expect("words");
    assert!(aloud.contains(", chosen"), "{aloud}");
    assert_eq!(read.row(rows.len()), Err(Status::OutOfRange));

    window.smaller_goes().expect("a file");
    assert_eq!(window.copy_name(), "letter.smaller.pdf");
    let place = directory.join("copy.pdf");
    window.save_copy(window.document_shown(), &place);
    assert!(std::fs::metadata(&place).expect("written").len() < LOOSE.len() as u64);
    assert_eq!(window.smaller().err(), Some(Status::NoAnswer));
    assert!(owes(&mut window, OwedKind::Smaller));
    std::fs::remove_dir_all(directory).expect("removed");
}
