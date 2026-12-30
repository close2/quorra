//! The strip beside the page in the window that draws its own controls: F6 to it, Enter on a plate, a
//! click on the box, and the two commands (ADRs 11102, 11106 and 11427). The files are `viewer-core`'s
//! made ones; their `README.md` says what each is.

use viewer_accessibility::Part;
use viewer_host::signature_strip::{NAME, Of};
use viewer_host::{ReaderWords, WindowAct};
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

use super::{App, at, window_on};

/// The window on a made file once its signatures were checked, as a frame of a window 1200 wide has it.
fn window(name: &str) -> App {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/signature_marks"
    ))
    .join(name);
    let mut app = window_on(&path, ReaderWords::default());
    app.follow_the_signatures_in(WINDOW);
    assert!(
        app.signatures.strip.shown().is_none(),
        "nothing before the signatures were checked"
    );
    app.first_page_seen();
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(began.elapsed() < std::time::Duration::from_mins(2));
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.follow_the_signatures_in(WINDOW);
    app
}

const WINDOW: (u32, u32, f32) = (1200, 1000, 1.0);

/// What the card says that is up.
fn card(app: &App) -> Option<String> {
    app.note_shown().map(|shown| shown.words)
}

#[test]
fn the_keyboard_goes_through_the_strip_and_opens_a_card() {
    let mut app = window("one-signed-one-drawn.pdf");
    assert_eq!(app.page_width(1200), 1200 - 176, "the page makes room");
    assert!(app.enter_the_signatures());
    assert!(app.chrome_takes_the_keys());
    let aloud = app.signatures.strip.shown().map(|shown| {
        viewer_ui::chrome::SignatureStrip {
            shown,
            corner: (0.0, 0.0),
            chosen: Some(0),
        }
        .aloud()
    });
    let aloud = aloud.expect("it is read out");
    assert_eq!(aloud.title, NAME);
    assert!(
        matches!(&aloud.parts[0], Part::Row { words, chosen: true } if words.contains("Anna Berg")),
        "{aloud:?}"
    );
    app.pressed(&Key::Named(NamedKey::ArrowDown));
    app.pressed(&Key::Named(NamedKey::Enter));
    assert_eq!(app.noting.told(), Some(Of::LooksSigned(0)));
    let words = card(&app).expect("a card is up");
    assert!(words.starts_with("This is part of the page."), "{words}");
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(card(&app).is_none());
    assert!(
        app.signatures.has_the_keyboard(),
        "Escape goes back to the strip"
    );
    app.pressed(&Key::Named(NamedKey::Escape));
    assert!(!app.chrome_takes_the_keys());
}

#[test]
fn a_click_on_a_signature_opens_its_card_and_the_layer_goes() {
    let mut app = window("one-signed-one-drawn.pdf");
    let frame = app.signatures.strip.over(None).strokes[0].points.clone();
    let middle = (
        f32::midpoint(frame[0].0, frame[2].0),
        f32::midpoint(frame[0].1, frame[2].1),
    );
    app.click_page(middle, ElementState::Pressed);
    app.click_page(middle, ElementState::Released);
    assert_eq!(app.noting.told(), Some(Of::Signature(0)));
    assert!(app.signatures.strip.over(app.noting.told()).shade.is_some());
    let beside = at(&app, 5.0, 5.0);
    app.click_page(beside, ElementState::Pressed);
    app.click_page(beside, ElementState::Released);
    assert!(card(&app).is_none(), "a press beside it takes it away");

    app.about_the_signatures(WindowAct::SignatureLayer);
    app.follow_the_signatures_in(WINDOW);
    assert!(app.signatures.strip.shown().is_none());
    assert_eq!(app.page_width(1200), 1200);
    assert!(!app.enter_the_signatures());
}

#[test]
fn is_this_signed_has_an_answer_where_nothing_is() {
    let mut app = window("speaks-of-signing.pdf");
    assert!(app.signatures.strip.shown().is_none());
    app.about_the_signatures(WindowAct::IsThisSigned);
    let words = card(&app).expect("a card is up");
    assert!(
        words.starts_with("No. This file holds no digital signature."),
        "{words}"
    );
}
