//! §13.3's sound played in the GTK window, at the window: the sound annotation activated, the
//! level `open` playing it here, the confined media worker decoding it, the player's thread waking
//! GTK's loop, the title naming Escape, Escape stopping it, a sound helper that will not start
//! said in the window, and a window launched without one handing the sound to this machine's
//! player (RFC 0015 section 5, step 3; ADRs 3329, 3417).
//!
//! **The window is the one `quorra-gtk` builds** (ADR 3098), on a registered application that is
//! never run, as `trusted_lists_shift_t` builds it. The audio device is a recording double
//! (`sounding.rs` in `tools/conformance/test-support`): no person has heard a sound through
//! this window. The worker is the program beside the test binary: `cargo build -p
//! pdf-media-worker --bins` first (trap 10's construction).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::view::WidgetAppearances;
use viewer_core::Command;
use viewer_host::policy::PortalCalls;
use viewer_host::sound::{Hearing, Sounds};
use viewer_host::{ReaderWords, Scripts, Settings, trace::Trace};

use super::{Host, Opening};

use crate::sounding;

#[cfg(unix)]
#[path = "../../../../tools/conformance/test-support/runnable.rs"]
mod runnable;

fn temporary(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pdf-viewer-gtk-{name}-{}", std::process::id()))
}

/// The window's loop, turned until `done` holds or two minutes pass.
fn turn_until(host: &Rc<RefCell<Host>>, what: &str, done: impl Fn(&Host) -> bool) {
    let began = Instant::now();
    let context = glib::MainContext::default();
    while !done(&host.borrow()) {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the window never {what}"
        );
        if !context.iteration(false) {
            std::thread::sleep(viewer_host::loading::TICK);
        }
    }
}

/// The GTK window over the sounding document at the level `open`, with `sounds` in place of the
/// helper's, the document taken in.
fn a_window(document: &Path, sounds: Sounds) -> Rc<RefCell<Host>> {
    a_window_over(document, &sounding::a_sounding_document(), sounds)
}

/// [`a_window`] over the document `bytes`.
fn a_window_over(document: &Path, bytes: &[u8], sounds: Sounds) -> Rc<RefCell<Host>> {
    std::fs::write(document, bytes).expect("write the document");
    let opening = Opening::start(
        document,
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
            media_files: viewer_host::MediaFiles::Open,
            import_data: viewer_host::ImportedData::Ask,
            full_screen: viewer_host::FullScreen::Ask,
            print_losses: viewer_host::printing::PrintLosses::Ask,
        },
        ReaderWords::default(),
    )
    .expect("the sounding document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().resized(400, 400);
    turn_until(&host, "took the opened document", |host| {
        host.state.anticipated.is_none() && host.state.awaiting.is_none()
    });
    // The core told what the double plays, whatever the launch found beside the test binary
    // (ADR 3417).
    let plays_here = sounds.hearing().plays_here();
    host.borrow_mut().state.sounds = sounds;
    host.borrow_mut().dispatch(Command::PlaysHere(plays_here));
    host
}

/// **The sound reaches the device as §13.3's arithmetic gives it, the player's thread wakes the
/// window, the title names the key that stops it, and Escape does.** The wrong answers excluded:
/// the WAVE file handed to this machine's player instead (which `open` would do in a window that
/// does not play sounds), a device opened at the launch, a title that never says the sound is
/// sounding, and Escape left to the key table while a sound sounds. Closing the window ends the
/// player.
#[gtk4::test]
fn a_sound_plays_in_the_gtk_window_and_escape_stops_it() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let document = temporary("sounding.pdf");
    let (open, record) = sounding::recording();
    let host = a_window(&document, Sounds::opening_with(open));
    assert!(
        !host.borrow().state.sounds.started(),
        "nothing is made for a sound before the first"
    );
    assert_eq!(sounding::record(&record).opened, 0, "no device at launch");

    host.borrow_mut()
        .dispatch(Command::Activate(sounding::ANNOTATION));
    turn_until(&host, "said the sound was sounding", |host| {
        host.state
            .title_notes()
            .contains("playing a sound, Escape stops it")
    });
    {
        let record = sounding::record(&record);
        assert_eq!(record.opened, 1, "the device opened once, at this sound");
        assert_eq!(record.started, [sounding::SAMPLES.to_vec()]);
    }
    let title = host
        .borrow()
        .ui
        .window
        .title()
        .unwrap_or_default()
        .to_string();
    assert!(
        title.contains("playing a sound, Escape stops it"),
        "the title bar carries it: {title}"
    );

    let taken = host
        .borrow_mut()
        .key(gtk4::gdk::Key::Escape, viewer_host::Modifiers::default());
    assert!(taken, "a sound that sounds takes Escape");
    turn_until(&host, "said the sound was stopped", |host| {
        !host.state.title_notes().contains("playing a sound")
    });
    assert!(
        sounding::record(&record).stops >= 1,
        "the device was stopped"
    );
    let said = host.borrow().ui.status.text().to_string();
    assert!(said.contains("stopped"), "the window says so: {said}");
    assert!(
        !host.borrow_mut().state.sounds.stop(),
        "with nothing sounding, Escape is the key table's again"
    );

    let window = host.borrow().ui.window.clone();
    window.close();
    assert!(
        !host.borrow().state.sounds.started(),
        "the window's close ends the player"
    );
    let _ = std::fs::remove_file(&document);
}

/// **A missing sound helper is said in the window, and the window goes on**: the sentence names
/// the helper and how to build it, in the status line and the title.
#[gtk4::test]
fn a_missing_sound_helper_is_said_in_the_gtk_window() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let document = temporary("helperless.pdf");
    let missing = temporary("no-such-helper");
    let host = a_window(
        &document,
        Sounds::opening_with(Box::new(move || {
            viewer_host::sound::helper::open_at(&missing)
        })),
    );
    host.borrow_mut()
        .dispatch(Command::Activate(sounding::ANNOTATION));
    turn_until(&host, "said the sound was not played", |host| {
        host.state.title_notes().contains("no-such-helper")
    });
    let said = host.borrow().ui.status.text().to_string();
    assert!(
        said.contains("no-such-helper"),
        "the status line says it: {said}"
    );
    assert!(
        host.borrow().state.answers_interval().is_none(),
        "a refused sound leaves nothing for the timer to look at"
    );
    let _ = std::fs::remove_file(&document);
}

/// **A window launched without its sound helper hands the sound to this machine's player, and
/// says so** (ADR 3417): the file goes through the portal — a double here, which records the call
/// and starts no player — the status line names the missing helper, the title says a sound is
/// handed on, and nothing is made for playing it here. The wrong answers excluded: the sound kept
/// for a player that cannot start, said only as a refusal and handed nowhere (what the window did
/// before), and a device opened for it.
#[cfg(unix)]
#[gtk4::test]
fn a_window_without_its_helper_hands_the_sound_to_this_machines_player() {
    const MISSING: &str = "the sound helper `quorra-sound` was not found next to this test";
    let document = temporary("handed-on.pdf");
    let called = temporary("handed-on-call");
    let portal = temporary("handed-on-gdbus");
    let _ = std::fs::remove_file(&called);
    runnable::write_runnable(
        &portal,
        format!(
            "#!/bin/sh\ncat > /dev/null\necho \"$@\" > '{}'\nexit 0\n",
            called.display()
        ),
    )
    .expect("the portal's double is written runnable");
    let (open, record) = sounding::recording();
    let host = a_window(
        &document,
        Sounds::opening_with(open).heard_by(Hearing::WithoutHelper(MISSING.to_owned())),
    );
    host.borrow_mut().state.portal_calls = PortalCalls::calling(portal.clone());

    host.borrow_mut()
        .dispatch(Command::Activate(sounding::ANNOTATION));
    turn_until(&host, "handed the sound on", |host| {
        host.state
            .title_notes()
            .contains(viewer_host::sound::HANDED_ON)
    });
    let said = host.borrow().ui.status.text().to_string();
    assert!(
        said.contains(MISSING) && said.contains("this machine's player"),
        "the status line names the missing helper: {said}"
    );
    turn_until(&host, "called the portal", |_| {
        std::fs::read_to_string(&called).is_ok_and(|call| !call.is_empty())
    });
    assert!(
        !host.borrow().state.sounds.started(),
        "nothing is made for playing it here"
    );
    assert_eq!(sounding::record(&record).opened, 0, "no device was opened");
    for file in [&document, &called, &portal] {
        let _ = std::fs::remove_file(file);
    }
}

/// **§12.6.4.14's pause, resume and stop reach the sound a rendition action plays in the GTK
/// window** (ADR 3433): the screen annotation's `/OP` 0 plays the WAVE clip here, a link's `/OP` 2
/// pauses it — the device's stream stopped, the title saying it is paused — `/OP` 3 starts it again
/// on the same device, and `/OP` 1 stops it and says so; a second stop, with nothing associated,
/// is said to have no effect. The wrong answers excluded: an operation said "not performed", a
/// pause that leaves the device sounding, and a resume that opens a second device.
#[gtk4::test]
fn a_rendition_pauses_resumes_and_stops_the_sound_in_the_gtk_window() {
    super::worker_programs::require(&super::worker_programs::MEDIA);
    let document = temporary("rendition.pdf");
    let (open, record) = sounding::recording();
    let host = a_window_over(
        &document,
        &sounding::a_rendition_document(),
        Sounds::opening_with(open),
    );
    let status = |host: &Rc<RefCell<Host>>| host.borrow().ui.status.text().to_string();
    host.borrow_mut()
        .dispatch(Command::Activate(sounding::SCREEN));
    turn_until(&host, "said the rendition was sounding", |host| {
        host.state.title_notes().contains("playing a sound")
    });
    assert_eq!(
        sounding::record(&record).started,
        [sounding::SAMPLES.to_vec()]
    );

    host.borrow_mut()
        .dispatch(Command::Activate(sounding::PAUSE));
    turn_until(&host, "said the rendition was paused", |host| {
        host.state
            .title_notes()
            .contains(viewer_host::sound::PAUSED)
    });
    assert_eq!(sounding::record(&record).stops, 1, "the stream was stopped");

    host.borrow_mut()
        .dispatch(Command::Activate(sounding::RESUME));
    turn_until(&host, "said the rendition was sounding again", |host| {
        host.state.title_notes().contains("playing a sound")
    });
    {
        let record = sounding::record(&record);
        assert_eq!(record.opened, 1, "a resume opens no second device");
        assert_eq!(record.started.len(), 2, "{:?}", record.started);
    }

    host.borrow_mut()
        .dispatch(Command::Activate(sounding::STOP));
    turn_until(&host, "said the rendition was stopped", |host| {
        !host.state.title_notes().contains("playing a sound")
    });
    assert!(status(&host).contains("was stopped"), "{}", status(&host));
    host.borrow_mut()
        .dispatch(Command::Activate(sounding::STOP));
    assert!(
        status(&host).contains("no effect"),
        "a stop with nothing associated is said: {}",
        status(&host)
    );
    let window = host.borrow().ui.window.clone();
    window.close();
    let _ = std::fs::remove_file(&document);
}
