//! *Make Smaller…* and the archive's three steps as a C caller has them (ADRs 11588, 11667). What the rows say is `viewer_host`'s and tested there.

use std::fmt::Write as _;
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

/// The number of the row that is called `title`.
fn row_named(read: &super::Smaller, title: &str) -> u32 {
    let at = (0..read.len())
        .find(|row| read.text(SmallerTextKind::Row, *row).as_deref() == Ok(title))
        .unwrap_or_else(|| panic!("no {title}: {read:?}"));
    read.row(at).expect("a row").id
}

/// Where the first row of this kind is, and what it is.
fn row_of(read: &super::Smaller, kind: u32) -> Option<(usize, super::SmallerRow)> {
    (0..read.len())
        .map(|row| (row, read.row(row).expect("a row")))
        .find(|(_, row)| row.kind == kind)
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

/// The three steps through the interface: the button goes on twice without a place, the conversion runs, and
/// the file goes where the caller's own chooser says. What was chosen is what the steps begin on next time.
#[test]
fn an_archive_is_made_in_three_steps_through_the_interface() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let directory = std::env::temp_dir().join(format!("quorra-ffi-steps-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("letter.pdf");
    std::fs::write(&path, LOOSE).expect("the document");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 600, 1.0).expect("resize");
    until(&mut window, "the document opens", |window| {
        window.state.awaiting.is_none()
    });
    window.archive_steps_open();
    let read = window.smaller().expect("up");
    assert!(owes(&mut window, OwedKind::Smaller));
    let kinds: Vec<_> = (0..read.len())
        .map(|row| read.row(row).expect("a row"))
        .collect();
    assert!(kinds.iter().any(|row| row.kind == 9), "{kinds:?}");
    let shown = kinds.iter().position(|row| row.kind == 7).expect("a step");
    assert!(
        read.text(SmallerTextKind::Row, shown)
            .expect("words")
            .starts_with("1. ")
    );
    assert!(!read.asks_where());
    window.smaller_goes().expect("the second");
    let read = window.smaller().expect("up");
    let as_shown = (0..read.len())
        .find(|row| read.text(SmallerTextKind::Row, *row).as_deref() == Ok("As shown"))
        .expect("offered");
    let id = read.row(as_shown).expect("a row").id;
    window.smaller_pressed(id).expect("a row");
    window.smaller_goes().expect("the third");
    let read = window.smaller().expect("up");
    assert!(read.asks_where());
    assert_eq!(read.stands(), (false, true));
    assert_eq!(window.smaller_goes(), Err(Status::NoAnswer));
    until(&mut window, "the archive", |window| {
        window
            .smaller()
            .is_ok_and(|read| read.stands() == (true, false))
    });
    let read = window.smaller().expect("up");
    let line = row_named(&read, "Copy as a command");
    assert_eq!(read.picture(0), Err(Status::WrongKind));
    window.smaller_pressed(line).expect("a row");
    assert!(owes(&mut window, OwedKind::Clipboard));
    assert_eq!(window.smaller_back(), Ok(false), "no page is looked at");
    window.smaller_goes().expect("a file");
    let place = directory.join(window.copy_name());
    assert_ne!(place, path);
    window.save_copy(window.document_shown(), &place);
    pdf_syntax::Document::open(std::fs::read(&place).expect("written")).expect("a document");
    assert_eq!(window.smaller().err(), Some(Status::NoAnswer));
    assert_eq!(window.smaller_back(), Err(Status::NoAnswer));
    let kept = window.state.archive_kept.as_ref().expect("kept");
    assert_eq!(kept.what().asked().profile, "as-shown");
    assert!(window.state.archive.is_none(), "the key asks again");
    std::fs::remove_dir_all(directory).expect("removed");
}

/// One page with a small picture that is to be smoothed (§8.9.5.3), which no archive may ask for.
fn with_a_smoothed_picture() -> Vec<u8> {
    let page = "q 100 0 0 100 50 50 cm /P Do Q";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R \
         /Resources << /XObject << /P 5 0 R >> >> >>"
            .to_owned(),
        format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()),
        "<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 \
         /ColorSpace /DeviceGray /Interpolate true /Length 4 >>\nstream\n0~~0\nendstream"
            .to_owned(),
    ];
    let mut file = "%PDF-1.7\n".to_owned();
    let mut table = String::new();
    for (number, object) in (1..).zip(&objects) {
        writeln!(table, "{:010} 00000 n ", file.len()).expect("a string takes it");
        write!(file, "{number} 0 obj\n{object}\nendobj\n").expect("a string takes it");
    }
    let at = file.len();
    write!(
        file,
        "xref\n0 6\n0000000000 65535 f \n{table}trailer\n<< /Size 6 /Root 1 0 R >>\n\
         startxref\n{at}\n%%EOF\n"
    )
    .expect("a string takes it");
    file.into_bytes()
}

/// ADR 11695 through the interface: a loss opens its page, whose dots are handed over four bytes each; held,
/// the same drawing is in sight as it is now, and Escape goes back to the rows once.
#[test]
fn a_page_is_seen_beside_its_archive_through_the_interface() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    super::worker_programs::require(&super::worker_programs::DIFFERENCE);
    let directory = std::env::temp_dir().join(format!("quorra-ffi-seen-{}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a directory");
    let path = directory.join("picture.pdf");
    std::fs::write(&path, with_a_smoothed_picture()).expect("the document");
    let mut window =
        Window::open(&path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(600, 600, 1.0).expect("resize");
    until(&mut window, "the document opens", |window| {
        window.state.awaiting.is_none()
    });
    window.archive_steps_open();
    window.smaller_goes().expect("the second");
    let as_shown = row_named(&window.smaller().expect("up"), "As shown");
    window.smaller_pressed(as_shown).expect("a row");
    window.smaller_goes().expect("the third");
    until(&mut window, "the archive, compared", |window| {
        window
            .smaller()
            .is_ok_and(|read| read.stands() == (true, false))
    });
    let read = window.smaller().expect("up");
    let (at, loss) = row_of(&read, 10).expect("a loss that opens");
    assert!(!loss.on);
    assert_eq!(read.picture(at), Err(Status::WrongKind));
    assert_ne!(read.first(), loss.id, "the step's own row");
    window.smaller_pressed(loss.id).expect("a row");
    until(&mut window, "the page", |window| {
        let read = window.smaller().expect("up");
        let page = row_of(&read, 11).expect("a page");
        read.picture(page.0).expect("its dots").0 > 0
    });
    let will_be = window.smaller().expect("up");
    let (at, page) = row_of(&will_be, 11).expect("a page");
    let (number, width, height, dots) = will_be.picture(at).expect("its dots");
    assert!(width > 0 && width == height, "the page is a square");
    assert_eq!(dots.len(), width as usize * height as usize * 4);
    assert!(!page.on);
    window.smaller_held(page.id, true).expect("held");
    let is = window.smaller().expect("up");
    let (at, held) = row_of(&is, 11).expect("a page");
    assert!(held.on);
    let (same, _, _, now) = is.picture(at).expect("its dots");
    assert_eq!(same, number);
    assert_ne!(now, dots, "smoothed, and not");
    window.smaller_held(page.id, false).expect("let go");
    assert_eq!(window.smaller_back(), Ok(true));
    let list = window.smaller().expect("up");
    assert!(row_of(&list, 11).is_none());
    assert_eq!(list.first(), loss.id, "where one came from");
    assert_eq!(window.smaller_back(), Ok(false));
    std::fs::remove_dir_all(directory).expect("removed");
}
