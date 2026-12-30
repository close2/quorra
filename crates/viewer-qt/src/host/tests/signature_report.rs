//! ISO 32000-2 §12.8.3.4.5's verification in the Qt window: made on a thread of its own, the state
//! before it lands on the status line, and the window's timer armed until it does (ADR 10232).

use std::path::Path;
use std::time::{Duration, Instant};

use pdf_model::view::WidgetAppearances;
use pdf_signature::signature::signed_octets_read_here;
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

use super::super::Host;

/// The timer is armed until the report is in, the line says that nothing is known yet and
/// then what the signature comes to, and the window's thread digests none of the file.
#[test]
fn the_report_is_made_beside_the_window_and_the_wait_is_said() {
    let mut host = Host::open(
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../viewer-core/tests/fixtures/current_crl_report/current.pdf"
        )),
        None,
        WidgetAppearances::Delegated,
        Settings {
            restrictions: viewer_core::RestrictionPolicy::uniform(
                viewer_core::RestrictionLevel::Off,
            ),
            links: viewer_host::Links::Refuse,
            remote_documents: viewer_host::RemoteDocuments::Refuse,
            embedded_documents: viewer_host::EmbeddedDocuments::Refuse,
            submissions: viewer_host::Submissions::Refuse,
            separations: false,
            scripts: Scripts::Off,
            launched_documents: viewer_host::LaunchedDocuments::Refuse,
            media_files: viewer_host::MediaFiles::Refuse,
            import_data: viewer_host::ImportedData::Ask,
            full_screen: viewer_host::FullScreen::Ask,
            print_losses: viewer_host::printing::PrintLosses::Ask,
        },
        ReaderWords::default(),
        Trace::off(Instant::now()),
    )
    .expect("the signed document opens in the Qt host");
    let before = signed_octets_read_here();
    // The window asks for the report itself, once page one is on the screen.
    host.resized(400, 400, 1.0);
    let mut lines = vec![host.message.clone()];
    let began = Instant::now();
    while !landed() {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the report never landed: {lines:?}"
        );
        let wait = host.drawing_wait();
        assert!(wait >= 0, "the timer is armed until the report is in");
        std::thread::sleep(Duration::from_millis(u64::from(wait.unsigned_abs())));
        host.drawing_pump();
        lines.push(host.message.clone());
    }
    assert!(
        lines
            .iter()
            .any(|line| line.contains(viewer_core::SIGNATURES_BEING_CHECKED)),
        "{lines:?}"
    );
    // The list is the process's, and a neighbour of this test opens signed files too.
    let waits = viewer_host::message_line::kept::so_far()
        .newest_first()
        .filter(|notice| is_about_it(notice) && notice.whole().contains("still being checked"))
        .map(|notice| notice.times)
        .collect::<Vec<u32>>();
    assert_eq!(waits, [1], "Notices says once that the check is running");
    assert_eq!(signed_octets_read_here(), before, "digested on this thread");
}

/// Whether the report's sentence about the signature is among the notices, where the words of the
/// standard stand (ADR 11213).
fn landed() -> bool {
    viewer_host::message_line::kept::so_far()
        .newest_first()
        .any(|notice| is_about_it(notice) && notice.whole().contains("verifies under"))
}

/// Whether `notice` is about the document of this test.
fn is_about_it(notice: &viewer_host::message_line::kept::Notice) -> bool {
    notice
        .line
        .as_ref()
        .is_some_and(|line| line.document == "current.pdf")
}
