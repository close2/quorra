//! ISO 32000-2 §12.8.3.4.5's verification in this window: made on a thread of its own, the state
//! before it lands on the status line (ADR 10232). Built on a display, under `Xvfb` in the gates.

use gtk4::glib;
use pdf_signature::signature::signed_octets_read_here;

use super::chrome_tests::a_window_on;

/// The status line says that nothing is known yet, then what the signature comes to, and the main
/// loop's thread digests none of the file.
#[gtk4::test]
fn the_report_is_made_beside_the_window_and_the_wait_is_said() {
    if super::hearing::is_only_here(
        "the worker checks the signatures, and the test waits until it has",
    ) {
        return;
    }
    let host = a_window_on(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
    )));
    let before = signed_octets_read_here();
    for command in viewer_host::report::owed() {
        host.borrow_mut().dispatch(command);
    }
    let mut lines: Vec<String> = Vec::new();
    let began = std::time::Instant::now();
    let context = glib::MainContext::default();
    loop {
        let line = host.borrow().ui.status.text().to_string();
        if lines.last() != Some(&line) {
            lines.push(line);
        }
        if landed() {
            break;
        }
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the report never landed: {lines:?}"
        );
        if !context.iteration(false) {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains(viewer_core::SIGNATURES_BEING_CHECKED)),
        "{lines:?}"
    );
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}

/// Whether the report's sentence about the signature is among the notices, where the words of the
/// standard stand (ADR 11213). The list is the process's, so it is asked for this document's alone.
fn landed() -> bool {
    viewer_host::message_line::kept::so_far()
        .newest_first()
        .any(|notice| {
            let line = notice.line.as_ref();
            line.is_some_and(|line| line.document == "current.pdf")
                && notice.whole().contains("verifies under")
        })
}
