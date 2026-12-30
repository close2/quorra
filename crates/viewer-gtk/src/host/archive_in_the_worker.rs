//! Shift + A in the GTK window converts in `quorra-transform-worker`, a process that is not the
//! window's, and Shift + Escape ends it with nothing written (ADRs 4441, 4442, A1751).

use std::path::PathBuf;
use std::time::{Duration, Instant};

use pdf_model::view::WidgetAppearances;
use viewer_host::archiving::Arrived;
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

use super::{Host, Opening};

/// The application note `doc/` ships, which every window test opens.
fn document() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../doc/PDF20_AN001-BPC.pdf")
}

#[gtk4::test]
fn shift_a_converts_in_the_worker_and_shift_escape_ends_it() {
    super::worker_programs::require(&super::worker_programs::TRANSFORM);
    let opening = Opening::start(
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
            archive: Some(viewer_host::archiving::chosen("2b:at-least-a-scan").expect("chosen")),
            ..ReaderWords::default()
        },
    )
    .expect("the document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().resized(400, 400);
    let context = gtk4::glib::MainContext::default();
    let began = Instant::now();
    while host.borrow().state.anticipated.is_some() || host.borrow().state.awaiting.is_some() {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the document never opened"
        );
        if !context.iteration(false) {
            std::thread::sleep(viewer_host::loading::TICK);
        }
    }

    {
        let converter = &mut host.borrow_mut().state.converter;
        *converter = std::mem::take(converter).holding_the_worker();
    }
    // The window's timer is not turned from here on, so what the conversion says is read off its
    // converter by this test rather than taken by the window.
    assert!(
        host.borrow_mut()
            .key(gtk4::gdk::Key::A, viewer_host::Modifiers::SHIFT),
        "Shift + A is a key the window binds"
    );
    assert!(
        host.borrow().state.converter.is_running(),
        "the grant started a conversion"
    );
    let began = Instant::now();
    let process = loop {
        assert!(
            began.elapsed() < Duration::from_mins(1),
            "no worker was started"
        );
        let arrived = host.borrow_mut().state.converter.collect();
        if let Some(process) = arrived.iter().find_map(|one| match one {
            Arrived::Started(process) => Some(*process),
            _ => None,
        }) {
            break process;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_ne!(
        process,
        std::process::id(),
        "the conversion is not the window's process"
    );

    assert!(
        host.borrow_mut()
            .key(gtk4::gdk::Key::Escape, viewer_host::Modifiers::SHIFT),
        "Shift + Escape is a key the window binds"
    );
    let began = Instant::now();
    loop {
        assert!(
            began.elapsed() < Duration::from_mins(1),
            "the stop was never said"
        );
        let arrived = host.borrow_mut().state.converter.collect();
        assert!(
            !arrived
                .iter()
                .any(|one| matches!(one, Arrived::Finished { .. })),
            "a stopped conversion finishes nothing: {arrived:#?}"
        );
        if arrived.iter().any(|one| matches!(one, Arrived::Stopped(_))) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!host.borrow().state.converter.is_running());
    let target = viewer_host::archiving::chosen("2b:at-least-a-scan")
        .expect("chosen")
        .target;
    assert!(
        !viewer_host::archiving::beside(&document(), target).exists(),
        "nothing was written beside the document"
    );
}
