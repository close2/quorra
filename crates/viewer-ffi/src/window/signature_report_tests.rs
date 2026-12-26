//! ISO 32000-2 §12.8.3.4.5's verification in a `quorra_window`: made on a thread of its own, the
//! state before it lands said where every sentence is (ADR 10232).

use pdf_signature::signature::signed_octets_read_here;
use viewer_host::native_window::NativeWindow as _;

use super::{OwedKind, Window};

/// Every sentence the window says once it is asked for the report reaches the caller in order: that
/// nothing is known yet, then what the signature comes to; and the thread the caller ticks the
/// window on digests none of the file.
#[test]
fn the_report_is_made_beside_the_window_and_the_wait_is_said() {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
    ));
    let mut window = Window::open(path, None, viewer_host::policy::Words::default()).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    let before = signed_octets_read_here();
    for command in viewer_host::report::owed() {
        window.dispatch(command);
    }
    let mut said: Vec<String> = Vec::new();
    let began = std::time::Instant::now();
    while !said.iter().any(|line| line.contains("verifies under")) {
        assert!(
            began.elapsed() < std::time::Duration::from_mins(2),
            "the report never landed: {said:?}"
        );
        window.tick();
        let owed = window.take_owed();
        said.extend(
            (0..owed.len())
                .filter(|index| owed.kind(*index) == Some(OwedKind::Said))
                .filter_map(|index| owed.text(index).ok().map(str::to_owned)),
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let first = |words: &str| said.iter().position(|line| line.contains(words));
    let waited = first(viewer_core::SIGNATURES_BEING_CHECKED).expect("the wait is said");
    assert!(Some(waited) < first("verifies under"), "{said:?}");
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}
