//! ISO 32000-2 §12.8.3.4.5's verification in this window: made on a thread of its own, and named in
//! the title, which is the window's name to an assistive technology, until it lands (ADR 10232).

use pdf_signature::signature::signed_octets_read_here;
use viewer_host::ReaderWords;
use viewer_host::status::CHECKING_SIGNATURES;

use super::window_on;

/// The title names the wait from the frame that asks until the report is in, and the thread that
/// answers the reader digests none of the file.
#[test]
fn the_title_names_the_wait_and_the_window_digests_nothing() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
    ));
    let mut app = window_on(path, ReaderWords::default());
    let before = signed_octets_read_here();
    assert!(!app.said_about_the_drawing().contains(CHECKING_SIGNATURES));
    for command in viewer_host::report::owed() {
        app.dispatch(command);
    }
    let title = app.said_about_the_drawing();
    assert!(title.contains(CHECKING_SIGNATURES), "{title}");
    let began = std::time::Instant::now();
    while app.viewer.report_waits() {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the report never landed"
        );
        app.take_the_preparation();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let title = app.said_about_the_drawing();
    assert!(!title.contains(CHECKING_SIGNATURES), "{title}");
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}
