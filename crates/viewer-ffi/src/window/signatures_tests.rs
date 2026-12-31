//! The strip that says who signed in a `quorra_window`, driven through the record it owes, a press on a
//! plate, a click on the page and the two commands about it (ADR 11471). What stands in it is
//! `viewer_host::signature_strip`'s and tested there; the file is `viewer-core`'s made one, whose `README.md`
//! says what it is.

use std::time::{Duration, Instant};

use viewer_core::PointerAction;
use viewer_host::WindowAct;
use viewer_host::menu::{Does, ENTRIES};

use super::{BoxButtonKind, BoxTextKind, OwedKind, SignaturesLineKind, SignaturesTextKind, Window};
use crate::Status;

/// A window as wide as this on the file one person signed and a page draws the like of a second in, once its
/// strip was owed.
fn signed(width: u32) -> Window {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/signature_marks/one-signed-one-drawn.pdf"
    ));
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(width, 900, 1.0).expect("resize");
    assert_eq!(window.signatures(false).counts(), (0, 0), "nothing before");
    for command in viewer_host::report::owed() {
        viewer_host::native_window::NativeWindow::dispatch(&mut window, command);
    }
    let began = Instant::now();
    while !owes(&mut window) {
        assert!(began.elapsed() < Duration::from_mins(2), "no strip came");
        window.tick();
        std::thread::sleep(Duration::from_millis(5));
    }
    window
}

/// Whether the strip is owed.
fn owes(window: &mut Window) -> bool {
    let owed = window.take_owed();
    (0..owed.len()).any(|index| owed.kind(index) == Some(OwedKind::Signatures))
}

fn words(window: &Window) -> String {
    let shown = window.note_box().expect("a card is up");
    shown.text(BoxTextKind::Words, 0).expect("its words")
}

/// A row of the menus by what it does.
fn row(does: Does) -> usize {
    ENTRIES
        .iter()
        .position(|entry| entry.does == does)
        .expect("a row")
}

/// Each plate comes with its sentence, an edge that closes inside the strip and stays inside the plate's
/// height, a shape in a square of one by one, and a frame on the page with what ties it to the strip; the
/// drawn one is dashed in all of them.
#[test]
fn the_strip_is_owed_and_read_as_lines_and_words() {
    let window = signed(1100);
    let read = window.signatures(false);
    let (width, wide) = read.width();
    assert!(wide && width > 100.0, "{width}");
    assert_eq!(read.counts(), (2, 4), "a frame and a leader for each");
    let sentence = |index| read.text(SignaturesTextKind::Sentence, index);
    assert!(sentence(0).expect("the first").contains("Anna Berg"));
    assert_eq!(
        sentence(1),
        Ok("The frame with “Jonas Vale” on page 1 is part of the page and no signature.")
    );
    assert_eq!(sentence(2), Err(Status::OutOfRange));
    for index in 0..2 {
        let plate = read.plate(index).expect("a plate").clone();
        let (edge, points) = read
            .line(SignaturesLineKind::Edge, index, 0)
            .expect("an edge");
        assert_eq!((edge.closed, points.len()), (1, edge.points * 2));
        assert_eq!(edge.dash > 0.0, index == 1);
        for at in points.as_chunks::<2>().0 {
            assert!(
                (0.0..=width).contains(&at[0]) && (-0.01..=plate.height + 0.01).contains(&at[1])
            );
        }
        for line in 0..read.symbol_lines(index).expect("a shape") {
            let (_, points) = read
                .line(SignaturesLineKind::Symbol, index, line)
                .expect("a line of it");
            assert!(points.iter().all(|at| (0.0..=1.0).contains(at)));
        }
        let (frame, _) = read
            .line(SignaturesLineKind::Over, index * 2, 0)
            .expect("a frame");
        assert_eq!((frame.closed, frame.dash > 0.0), (1, index == 1));
    }
    assert_eq!(
        read.line(SignaturesLineKind::Edge, 0, 1),
        Err(Status::OutOfRange)
    );
    // The strip of a dark window has lighter colours, and paper keeps its own.
    let dark = window.signatures(true);
    let ink = |read: &super::Signatures, of| read.line(of, 0, 0).expect("a line").0.colour;
    assert_ne!(
        ink(&dark, SignaturesLineKind::Symbol),
        ink(&read, SignaturesLineKind::Symbol)
    );
    assert_eq!(
        ink(&dark, SignaturesLineKind::Over),
        ink(&read, SignaturesLineKind::Over)
    );
    assert!(!signed(600).signatures(false).width().1, "shapes alone");
}

/// A plate that is pressed brings its card through the calls of a note's box, the page dark but for the box
/// the card is about, and Escape makes it light again.
#[test]
fn a_plate_that_is_pressed_puts_up_its_card_and_darkens_the_page() {
    let mut window = signed(1100);
    let read = window.signatures(false);
    assert_eq!(read.shade(), None);
    assert_eq!(window.press_a_plate(&read, 2), Err(Status::OutOfRange));
    window.press_a_plate(&read, 0).expect("the first plate");
    assert!(owes(&mut window), "what lies over the page is another");
    assert!(words(&window).starts_with("Signed in the name of Anna Berg"));
    let card = window.note_box().expect("a card");
    assert_eq!(
        card.button(0).map(|(which, enabled, _)| (which, enabled)),
        Ok((BoxButtonKind::ShowSigned, true))
    );
    assert!(matches!(
        window.signatures(false).shade(),
        Some((_, Some(_)))
    ));
    window.note_box_leave();
    assert!(owes(&mut window));
    assert_eq!(window.signatures(false).shade(), None);
}

/// A click in the frame on the page comes to the same card as its plate.
#[test]
fn a_click_on_the_page_where_it_looks_signed_puts_up_the_card() {
    let mut window = signed(1100);
    let read = window.signatures(false);
    let (_, frame) = read
        .line(SignaturesLineKind::Over, 2, 0)
        .expect("the drawn one's frame");
    let at = (
        f32::midpoint(frame[0], frame[4]),
        f32::midpoint(frame[1], frame[5]),
    );
    window.pointer(at, PointerAction::Pressed);
    window.pointer(at, PointerAction::Released);
    assert!(words(&window).starts_with("This is part of the page."));
}

/// Both commands can be chosen: *Is This Signed?* answers in a card, and *Signature Layer* takes the strip
/// away and brings it again.
#[test]
fn the_two_commands_do_what_they_say() {
    let mut window = signed(1100);
    for does in [Does::IsThisSigned, Does::SignatureLayer] {
        assert_eq!(
            crate::menu::reason(Some(&window), &ENTRIES[row(does)]),
            None
        );
    }
    window.window_act(WindowAct::IsThisSigned);
    let card = window.note_box().expect("a card");
    assert_eq!(
        card.text(BoxTextKind::Name, 0).as_deref(),
        Ok("Is This Signed?")
    );
    window.note_box_leave();
    let _ = window.take_owed();
    window.window_act(WindowAct::SignatureLayer);
    assert!(owes(&mut window));
    assert_eq!(window.signatures(false).counts(), (0, 0));
    window.window_act(WindowAct::SignatureLayer);
    assert_eq!(window.signatures(false).counts().0, 2);
}
