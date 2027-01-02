//! The strip beside the page in the in-process window: when it stands there, what a screen reader is
//! told, and what a press on a plate opens (ADRs 11102, 11106 and 11427). Built on a display, under
//! `Xvfb` in the gates. The files are `viewer-core`'s made ones; their `README.md` says what each is.

use gtk4::prelude::*;
use viewer_host::WindowAct;
use viewer_host::noting::Button;
use viewer_host::signature_strip::Of;

use super::Host;
use super::chrome_tests::{a_window_on, turn_until};

/// A made file on the disk.
fn made(name: &str) -> std::path::PathBuf {
    std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/signature_marks"
    ))
    .join(name)
}

/// The words a card shows now.
fn card(host: &Host) -> Option<String> {
    viewer_host::noting::shown(&host.state).map(|shown| shown.words)
}

#[gtk4::test]
fn the_strip_comes_with_its_plates_and_goes_with_the_command() {
    let host = a_window_on(&made("one-signed-one-drawn.pdf"));
    assert!(
        super::hearing::is_only_here("the test waits until the signatures are checked")
            || !host.borrow().ui.strip.all.is_visible(),
        "nothing of it before the signatures were checked"
    );
    turn_until(&host, "put up the strip", |host| {
        host.ui.strip.buttons().len() == 2
    });
    turn_until(&host, "made room for it", |host| {
        let page = host.ui.page_area.width();
        let strip = host.ui.beside.width().saturating_sub(page);
        let asked = host.state.strip.shown().map(|shown| f64::from(shown.width));
        asked == Some(f64::from(strip))
    });
    {
        let host = host.borrow();
        let tips: Vec<String> = host
            .ui
            .strip
            .buttons()
            .iter()
            .filter_map(WidgetExt::tooltip_text)
            .map(Into::into)
            .collect();
        assert!(tips[0].contains("Anna Berg"), "{tips:?}");
        assert_eq!(
            tips[1],
            "The frame with “Jonas Vale” on page 1 is part of the page and no signature."
        );
    }
    host.borrow_mut()
        .about_the_signatures(WindowAct::SignatureLayer);
    assert!(!host.borrow().ui.strip.all.is_visible());
    host.borrow_mut()
        .about_the_signatures(WindowAct::SignatureLayer);
    assert!(host.borrow().ui.strip.all.is_visible());
}

#[gtk4::test]
fn a_plate_opens_its_card_and_close_takes_it_away() {
    let host = a_window_on(&made("one-signed-one-drawn.pdf"));
    turn_until(&host, "put up the strip", |host| {
        host.ui.strip.buttons().len() == 2
    });
    let plate = host.borrow().ui.strip.buttons()[1].clone();
    plate.emit_clicked();
    turn_until(&host, "opened the card", |host| host.note_box.is_some());
    assert_eq!(
        host.borrow().state.showing.noting.told(),
        Some(Of::LooksSigned(0))
    );
    let words = card(&host.borrow()).expect("a card is up");
    assert!(words.starts_with("This is part of the page."), "{words}");
    let shade = host.borrow().chrome.borrow().over.shade;
    assert!(shade.is_some_and(|(_, light)| light.is_some()), "{shade:?}");
    assert!(host.borrow().chrome.borrow().card.is_some());
    host.borrow_mut()
        .at_the_note_box(|noting, viewer, preferences| {
            noting.press(viewer, preferences, Button::Close)
        });
    assert!(host.borrow().note_box.is_none());
    assert_eq!(host.borrow().chrome.borrow().over.shade, None);
}

#[gtk4::test]
fn a_document_without_a_signature_has_an_answer_and_no_strip() {
    let host = a_window_on(&made("speaks-of-signing.pdf"));
    turn_until(&host, "read the report", |host| {
        host.state
            .viewer
            .report_is_made(host.state.documents.focused())
    });
    assert!(!host.borrow().ui.strip.all.is_visible());
    host.borrow_mut()
        .about_the_signatures(WindowAct::IsThisSigned);
    let words = card(&host.borrow()).expect("a card is up");
    assert!(
        words.starts_with("No. This file holds no digital signature."),
        "{words}"
    );
    assert!(host.borrow().note_box.is_some());
}

/// What lies round two places that meet: every point of the whole but theirs, and none twice.
#[test]
fn the_dark_leaves_out_both_places_and_is_nowhere_twice_as_dark() {
    let whole = [0.0, 0.0, 10.0, 10.0];
    let places = [[2.0, 2.0, 4.0, 4.0], [4.0, 4.0, 8.0, 3.0]];
    let within = |at: (f64, f64), [left, top, wide, tall]: [f64; 4]| {
        at.0 > left && at.0 < left + wide && at.1 > top && at.1 < top + tall
    };
    let pieces = super::signature_strip::all_but(whole, &places);
    for row in 0..10 {
        for column in 0..10 {
            let at = (f64::from(column) + 0.5, f64::from(row) + 0.5);
            let light = places.iter().any(|place| within(at, *place));
            let times = pieces.iter().filter(|piece| within(at, **piece)).count();
            assert_eq!(times, usize::from(!light), "{at:?}");
        }
    }
}
