//! §13.3's sound through the worker (ADR 5334): the worker's viewer raises `Event::Media` for a
//! sound annotation activated through it, this side decides it at the reader's media-files level
//! by the in-process window's functions and plays it with the in-process window's player — the
//! samples decoded by `pdf-media-worker` in a confinement of its own — and Escape stops the sound
//! before it would end the worker. The audio device is the recording double the in-process
//! window's test plays to (`sounding.rs`): no person has heard a sound through this window.

use gtk4::prelude::*;
use viewer_core::Command;
use viewer_host::sound::{Hearing, Sounds};

use super::{a_window_confined, nothing_restricted, turn_until, written};

use crate::{sounding, worker_programs};

/// The window's title, as GTK holds it.
fn title(window: &crate::confined::ConfinedWindow) -> String {
    window.window.title().unwrap_or_default().to_string()
}

/// A confined window over `bytes` at the media-files level `level`, playing to the recording
/// double, with page one on the screen.
fn a_sounding_window(
    name: &str,
    bytes: &[u8],
    level: viewer_host::MediaFiles,
) -> (
    std::rc::Rc<std::cell::RefCell<crate::confined::ConfinedWindow>>,
    std::sync::Arc<std::sync::Mutex<sounding::Record>>,
    crate::scratch_dir::ScratchFile,
) {
    worker_programs::require(&worker_programs::MEDIA);
    let path = written(name, bytes);
    let window = a_window_confined(
        &path,
        None,
        crate::confined::Confining {
            media_files: level,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| window.at.is_some());
    let (open, record) = sounding::recording();
    {
        let mut window = window.borrow_mut();
        // The double in place of the helper, and the worker's viewer told so, as the in-process
        // window's test does: the window's own answer depends on which programs this build built.
        window.sounds = Sounds::opening_with(open).heard_by(Hearing::Here);
        window.dispatch(Command::PlaysHere(true));
    }
    (window, record, path)
}

/// **A sound activated through the worker sounds here, and Escape stops it and keeps the
/// worker.** The wrong answers excluded: the clip said unserved (what this window did before), a
/// device opened before the sound, the samples not §13.3's, a title that never names the key, and
/// Escape ending the worker while a sound sounds.
#[gtk4::test]
fn a_sound_activated_through_the_worker_plays_here_and_escape_stops_it() {
    let (window, record, path) = a_sounding_window(
        "sounding",
        &sounding::a_sounding_document(),
        viewer_host::MediaFiles::Open,
    );
    assert_eq!(
        sounding::record(&record).opened,
        0,
        "no device before the sound"
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::ANNOTATION));
    turn_until(&window, "said the sound was sounding", |window| {
        title(window).contains("playing a sound, Escape stops it")
    });
    {
        let record = sounding::record(&record);
        assert_eq!(record.opened, 1, "the device opened once, at this sound");
        assert_eq!(record.started, [sounding::SAMPLES.to_vec()]);
    }
    let taken = window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty());
    assert!(taken, "a sound that sounds takes Escape");
    turn_until(&window, "said the sound was stopped", |window| {
        !title(window).contains("playing a sound")
    });
    assert!(
        sounding::record(&record).stops >= 1,
        "the device was stopped"
    );
    assert!(
        window.borrow().stopped.is_none(),
        "the worker is kept: Escape stopped the sound"
    );
    window.borrow_mut().sounds.end();
    let _ = std::fs::remove_file(&path);
}

/// **A clip the reader's level refuses is said, and nothing plays**: the in-process window's
/// refusal, through the worker, with no device opened.
#[gtk4::test]
fn a_sound_the_level_refuses_is_said_and_nothing_plays() {
    let (window, record, path) = a_sounding_window(
        "refused-sound",
        &sounding::a_sounding_document(),
        viewer_host::MediaFiles::Refuse,
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::ANNOTATION));
    turn_until(&window, "said the sound was refused", |window| {
        window
            .said
            .as_deref()
            .is_some_and(|said| said.contains("set to"))
    });
    assert_eq!(sounding::record(&record).opened, 0, "no device was opened");
    assert!(!window.borrow().sounds.started(), "no player was made");
    let _ = std::fs::remove_file(&path);
}

/// **§12.6.4.14's stop with nothing sounding is the clause's "there is no effect"**, said through
/// the worker's `Event::OperateMedia` as the in-process window says it.
#[gtk4::test]
fn a_rendition_stop_with_nothing_playing_has_no_effect() {
    let (window, _record, path) = a_sounding_window(
        "unassociated",
        &sounding::a_rendition_document(),
        viewer_host::MediaFiles::Open,
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::STOP));
    turn_until(&window, "said the stop had no effect", |window| {
        window
            .said
            .as_deref()
            .is_some_and(|said| said.contains("had no effect"))
    });
    let _ = std::fs::remove_file(&path);
}

/// **§12.6.4.14's rendition through the worker plays here, and its stop, pause and resume reach
/// the sound** (ADR 3433): the worker's viewer raises `Event::Media` for the screen annotation's
/// embedded clip and `Event::OperateMedia` for each link, and this side's player performs each on
/// the sound associated with the annotation, as the in-process window's does.
#[gtk4::test]
fn a_rendition_through_the_worker_is_paused_resumed_and_stopped_here() {
    let (window, record, path) = a_sounding_window(
        "rendition",
        &sounding::a_rendition_document(),
        viewer_host::MediaFiles::Open,
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::SCREEN));
    turn_until(&window, "said the rendition was sounding", |window| {
        title(window).contains("playing a sound")
    });
    assert_eq!(
        sounding::record(&record).started,
        [sounding::SAMPLES.to_vec()]
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::PAUSE));
    turn_until(&window, "said the rendition was paused", |window| {
        title(window).contains(viewer_host::sound::PAUSED)
    });
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::RESUME));
    turn_until(&window, "said the rendition was sounding again", |window| {
        title(window).contains("playing a sound")
    });
    assert_eq!(
        sounding::record(&record).started.len(),
        2,
        "the resume started the stream again"
    );
    window
        .borrow_mut()
        .dispatch(Command::Activate(sounding::STOP));
    turn_until(&window, "said the rendition was stopped", |window| {
        !title(window).contains("playing a sound")
            && !title(window).contains(viewer_host::sound::PAUSED)
    });
    window.borrow_mut().sounds.end();
    let _ = std::fs::remove_file(&path);
}
