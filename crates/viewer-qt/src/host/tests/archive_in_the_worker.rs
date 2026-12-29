//! Shift + A in the Qt window converts in `quorra-transform-worker`, a process that is not the
//! window's, and Shift + Escape ends it with nothing written (ADRs 4441, 4442, A1751). Drives the
//! host's Rust callbacks without a `QApplication`, as `keyPressEvent` calls them.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::super::Host;
use pdf_model::view::WidgetAppearances;
use viewer_host::archiving::Arrived;
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

/// `Qt::Key_A`.
const A: u32 = 0x41;

/// The application note `doc/` ships.
fn document() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf")
}

/// Everything the converter says until `until` is among it.
fn read_until(host: &mut Host, until: impl Fn(&Arrived) -> bool) -> Vec<Arrived> {
    let began = Instant::now();
    let mut all = Vec::new();
    while began.elapsed() < Duration::from_mins(1) {
        let arrived = host.state.converter.collect();
        let done = arrived.iter().any(&until);
        all.extend(arrived);
        if done {
            return all;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("not said in a minute: {all:#?}");
}

#[test]
fn shift_a_converts_in_the_worker_and_shift_escape_ends_it() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let asked = viewer_host::archiving::chosen("2b:at-least-a-scan").expect("chosen");
    let mut host = Host::open(
        &document(),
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
        ReaderWords {
            archive: Some(asked.clone()),
            ..ReaderWords::default()
        },
        Trace::off(Instant::now()),
    )
    .expect("the document opens in the Qt host");
    host.resized(400, 400, 1.0);
    super::drawn(&mut host);

    host.key(A, true, false, false);
    assert!(
        host.state.converter.is_running(),
        "the grant started a conversion"
    );
    let started = read_until(&mut host, |one| matches!(one, Arrived::Started(_)));
    let process = started
        .iter()
        .find_map(|one| match one {
            Arrived::Started(process) => Some(*process),
            _ => None,
        })
        .expect("started");
    assert_ne!(
        process,
        std::process::id(),
        "the conversion is not the window's process"
    );

    host.key(crate::keys::ESCAPE, true, false, false);
    let ended = read_until(&mut host, |one| matches!(one, Arrived::Stopped(_)));
    assert!(
        !ended
            .iter()
            .any(|one| matches!(one, Arrived::Finished { .. })),
        "a stopped conversion finishes nothing: {ended:#?}"
    );
    assert!(!host.state.converter.is_running());
    assert!(
        !viewer_host::archiving::beside(&document(), asked.target).exists(),
        "nothing was written beside the document"
    );
}
