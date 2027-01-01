//! A document that names a font it does not carry is drawn with this machine's where the window lends it,
//! and without where it does not, which is what a window gets that says nothing (`doc/questions/A24`,
//! ADR 11596).
//!
//! In a program of its own, because the other tests take the machine's fonts away from their whole
//! process.

#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::path::Path;

#[path = "support/recorded.rs"]
#[expect(dead_code, reason = "only the picture is used here")]
mod recorded;
mod support;
#[path = "../../viewer-confined/tests/support/worker_process.rs"]
mod worker_process;

use recorded::pixels;
use support::Window;
use viewer_core::Command;

/// The first page of `bytes`, whose worker is lent the machine's faces where `lends`.
fn drawn(bytes: &[u8], lends: bool) -> Window {
    let mut window = Window::confined();
    if lends {
        window.seat.lend_machine_faces();
    }
    window.open(bytes.to_vec());
    window.settle();
    window
}

#[test]
fn the_machine_s_fonts_are_lent_where_the_window_says_so_and_to_the_next_worker_too() {
    let place =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/XiaoBiaoSong.pdf");
    if !place.exists() {
        println!("skipped: pdf.js's test documents are not in this checkout");
        return;
    }
    let bytes = std::fs::read(place).expect("it is there");
    let mut here = Window::here();
    here.open(bytes.clone());
    assert!(
        pixels(&drawn(&bytes, false)) != pixels(&here),
        "the document is to name a font of this machine"
    );
    let mut lent = drawn(&bytes, true);
    assert!(pixels(&lent) == pixels(&here), "with the machine's fonts");
    worker_process::kill(worker_process::the_worker());
    lent.did(Command::Scroll { dx: 0.0, dy: 0.0 });
    assert_eq!(lent.seat.replaced(), [support::DOCUMENT]);
    assert!(pixels(&lent) == pixels(&here), "in the new worker");
}
