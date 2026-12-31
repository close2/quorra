//! The strip beside the page as this window hands it to Qt: nothing before the signatures were checked,
//! then a plate for each with whole sentences, its card and the shade (ADRs 11102, 11106 and 11427). The
//! files are `viewer-core`'s made ones; their `README.md` says what each is.

use std::time::{Duration, Instant};

use viewer_host::WindowAct;

use super::super::Host;
use super::opened;

fn window(name: &str) -> Host {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/signature_marks"
    ))
    .join(name);
    let mut host = opened(&path);
    host.resized(1200, 900, 1.0);
    let began = Instant::now();
    while !host
        .state
        .viewer
        .report_is_made(host.state.documents.focused())
    {
        assert!(began.elapsed() < Duration::from_mins(2));
        assert!(host.strip(false).plates.is_empty(), "nothing before it");
        std::thread::sleep(Duration::from_millis(5));
        host.drawing_pump();
    }
    host.mind_the_popups();
    host
}

#[test]
fn a_plate_and_a_click_open_the_card() {
    let mut host = window("one-signed-one-drawn.pdf");
    let strip = host.strip(false);
    assert!(strip.wide && strip.width > 0.0);
    assert_eq!(strip.plates.len(), 2);
    assert!(strip.plates[0].sentence.contains("Anna Berg"));
    assert!(!strip.plates[0].dashed && strip.plates[1].dashed);
    assert_ne!(
        strip.plates[0].picture[0].green,
        host.strip(true).plates[0].picture[0].green,
        "a dark window has colours of its own"
    );
    let over = host.over_the_page();
    assert_eq!(over.strokes.len(), 4, "a frame and a leader for each");
    assert_eq!(over.shade, 0);

    host.press_a_plate(1);
    let shown = host.note_box();
    assert!(shown.up && shown.words.starts_with("This is part of the page."));
    let over = host.over_the_page();
    assert!(over.shade > 0 && over.light.len() == 1);
    host.note_box_press(4);
    assert!(!host.note_box().up);
    assert_eq!(host.over_the_page().shade, 0);

    let frame = &host.over_the_page().strokes[0].points;
    let middle = (
        f32::midpoint(frame[0], frame[4]),
        f32::midpoint(frame[1], frame[5]),
    );
    // Pressed and let go.
    for action in [1, 3] {
        host.pointer(middle.0, middle.1, action);
    }
    assert!(host.note_box().up, "a click on the box opens it too");
}

#[test]
fn the_command_takes_the_strip_away_and_brings_it_back() {
    let mut host = window("drawn-only.pdf");
    assert_eq!(host.strip(false).plates.len(), 1);
    host.about_the_signatures(WindowAct::SignatureLayer);
    assert!(host.strip(false).plates.is_empty());
    assert!(host.over_the_page().strokes.is_empty());
    host.about_the_signatures(WindowAct::SignatureLayer);
    assert_eq!(host.strip(false).plates.len(), 1);
}
