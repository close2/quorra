//! A clip's pictures and §13.4's poster through the worker (ADR 5357): the worker's viewer raises
//! `Event::Media` for a screen annotation activated through it and `Event::Poster` for a movie
//! whose Table 306 `/Poster` is `true`, `pdf-media-worker` decodes the pictures in its own
//! confinement, and the in-process window's functions hold them up over the rectangle the worker
//! answered `Query::Screen` with. The clip has no sound track, so no audio device is opened.

use std::time::Instant;

use gtk4::prelude::*;
use viewer_core::Command;
use viewer_host::sound::{Hearing, Sounds};

use super::{a_window_confined, nothing_restricted, turn_until, written};

use crate::host::pictures::ShowsPictures as _;
use crate::{pcm_stream, showing, worker_programs};

/// A confined window over the document `of` makes of a clip of `count` pictures, told it shows a
/// clip's pictures itself, with page one on the screen; and the pictures the clip carries.
fn a_showing_window(
    name: &str,
    count: u32,
    of: impl FnOnce(&[u8]) -> Vec<u8>,
) -> (
    std::rc::Rc<std::cell::RefCell<crate::confined::ConfinedWindow>>,
    Vec<pdf_media_worker::video::Picture>,
    crate::scratch_dir::ScratchFile,
) {
    worker_programs::require(&worker_programs::MEDIA);
    let (sets, units, pictures) =
        pcm_stream::stream(count, 16, 16, pcm_stream::Coding::Progressive);
    let clip = pcm_stream::mp4(&sets, &units, 16, 16);
    let path = written(name, &of(&clip));
    let window = a_window_confined(
        &path,
        None,
        crate::confined::Confining {
            media_files: viewer_host::MediaFiles::Open,
            ..nothing_restricted()
        },
    );
    turn_until(&window, "showed page one", |window| window.at.is_some());
    let missing = std::env::temp_dir().join("viewer-gtk-confined-no-such-helper");
    {
        let mut window = window.borrow_mut();
        // Stated rather than looked for, as the in-process window's test states it: whether
        // `quorra-sound` was built is the build's (ADR 4789). The clip has no sound track, so a
        // helper is never started.
        window.sounds = Sounds::opening_with(Box::new(move || {
            viewer_host::sound::helper::open_at(&missing)
        }))
        .heard_by(Hearing::HereWithPicturesInWindows(
            crate::host::media_window::SCREENS,
        ));
        window.dispatch(Command::PlaysHere(true));
        window.dispatch(Command::ShowsVideoHere(true));
        window.dispatch(Command::OpensMediaWindows(
            crate::host::media_window::SCREENS,
        ));
    }
    (window, pictures, path)
}

/// The picture held up over the page, as RGBA bytes, where one is up.
fn held_up(window: &crate::confined::ConfinedWindow) -> Option<Vec<u8>> {
    let widget = window.shown.widget()?;
    if !widget.is_visible() {
        return None;
    }
    let texture = widget.paintable()?.downcast::<gtk4::gdk::Texture>().ok()?;
    let mut downloader = gtk4::gdk::TextureDownloader::new(&texture);
    downloader.set_format(gtk4::gdk::MemoryFormat::R8g8b8a8);
    let (bytes, _stride) = downloader.download_bytes();
    Some(bytes.to_vec())
}

/// Which of the clip's pictures `rgba` is: the one whose samples, converted by the oracle, are
/// those pixels.
fn which(rgba: &[u8], pictures: &[pdf_media_worker::video::Picture]) -> Option<usize> {
    pictures.iter().position(|samples| {
        let planes = pdf_render::video::Planes {
            width: 16,
            height: 16,
            y: &samples.y,
            cb: &samples.u,
            cr: &samples.v,
        };
        let conversion =
            pdf_render::video::Conversion::for_signal(pdf_render::video::Signal::default(), 16)
                .expect("the default signal converts");
        render_cpu::video::convert_picture(&planes, &conversion)
            .is_ok_and(|raster| raster.data == rgba)
    })
}

/// **A clip activated through the worker shows its pictures over its screen annotation, and
/// Escape takes them down and keeps the worker.** Each picture held up is one of the clip's own
/// samples converted, and later pictures replace earlier ones. The wrong answers excluded: the clip
/// handed to this machine's player (a window that never told the worker it shows video), a picture
/// never placed because no exchange asked where its rectangle is, a picture of other pixels, and
/// Escape ending the worker while a clip shows.
#[gtk4::test]
fn a_clip_activated_through_the_worker_shows_its_pictures_and_escape_stops_them() {
    // `/Mode /Open` holds the last picture until the clip is stopped, so however slowly the loop
    // turns the clip is still up when Escape is pressed.
    let (window, pictures, path) = a_showing_window("pictures", 12, |clip| {
        showing::a_movie_document(clip, "/Poster false", "<< /Mode /Open >>")
    });
    window
        .borrow_mut()
        .dispatch(Command::Activate(showing::MOVIE));
    let seen = std::cell::RefCell::new(Vec::new());
    turn_until(&window, "held up the clip's last picture", |window| {
        let Some(rgba) = held_up(window) else {
            return false;
        };
        let index = which(&rgba, &pictures);
        assert!(index.is_some(), "the picture up is one of the clip's own");
        let mut seen = seen.borrow_mut();
        if seen.last() != index.as_ref() {
            seen.extend(index);
        }
        index.is_some() && index == pictures.len().checked_sub(1)
    });
    let seen = seen.into_inner();
    assert!(
        seen.windows(2).all(|pair| pair[0] < pair[1]),
        "later pictures replace earlier ones: {seen:?}"
    );
    {
        let window = window.borrow();
        assert!(
            window.screen_of(showing::MOVIE).is_some(),
            "the worker answered where the movie annotation is"
        );
    }
    let taken = window
        .borrow_mut()
        .pressed(gtk4::gdk::Key::Escape, gtk4::gdk::ModifierType::empty());
    assert!(taken, "a clip that shows takes Escape");
    turn_until(&window, "took the picture down", |window| {
        held_up(window).is_none()
    });
    assert!(
        window.borrow().stopped.is_none(),
        "the worker is kept: Escape stopped the clip"
    );
    window.borrow_mut().clips.end();
    let _ = std::fs::remove_file(&path);
}

/// **§13.4's poster is held up over the movie annotation until the movie plays in its place**
/// (Table 306 `/Poster` `true`, ADR 3609), and a press on Table 307's bar pauses the movie (ADR
/// 3610), through the worker. The wrong answers excluded: the poster said unserved (what this
/// window did before), a poster left up under the playing movie, and a press on the bar sent to
/// the worker's viewer as a click on the page.
#[gtk4::test]
fn a_movie_s_poster_is_held_up_until_it_plays_through_the_worker() {
    let (window, _, path) = a_showing_window("poster", 8, |clip| {
        showing::a_movie_document(clip, "/Poster true", "<< /ShowControls true /Mode /Open >>")
    });
    turn_until(&window, "held up the poster", |window| {
        window.shown.posters_shown() == 1
    });
    window
        .borrow_mut()
        .dispatch(Command::Activate(showing::MOVIE));
    turn_until(&window, "played the movie in its place", |window| {
        held_up(window).is_some() && window.shown.posters_shown() == 0 && window.shown.bar_shown()
    });
    let quad = window
        .borrow()
        .screen_of(showing::MOVIE)
        .expect("the movie annotation is on the page placed");
    let left = quad[0].min(quad[2]).min(quad[4]).min(quad[6]);
    let bottom = quad[1].max(quad[3]).max(quad[5]).max(quad[7]);
    assert!(
        window
            .borrow_mut()
            .press_the_bar((left + 5.0, bottom - 5.0)),
        "the press is the bar's"
    );
    assert!(
        window
            .borrow()
            .clips
            .controller(Instant::now())
            .is_some_and(|bar| !bar.playing),
        "the bar's button paused the movie"
    );
    window.borrow_mut().clips.end();
    let _ = std::fs::remove_file(&path);
}

/// **A tab that closes takes its clip's own window with it** (review 3174's H14): a floating
/// window (ISO 32000-2 Table 294's `/W` 0) is up for the clip, and closing the tab beside another,
/// or the window, leaves no window behind with nothing in it.
#[gtk4::test]
fn a_closed_tab_leaves_no_media_window_behind() {
    for beside in [true, false] {
        let (window, _, path) = a_showing_window("closed-floating", 40, |clip| {
            showing::a_video_document_in(clip, "/MH << /W 0 /F << /D [48 32] >> >>")
        });
        window
            .borrow_mut()
            .dispatch(Command::Activate(showing::SCREEN));
        turn_until(&window, "opened the clip's window", |window| {
            window.shown.media_toplevel().is_some()
        });
        let media = window.borrow().shown.media_toplevel().expect("it is up");
        assert!(gtk4::Window::list_toplevels().contains(media.upcast_ref()));
        let strip = std::rc::Rc::clone(&window.borrow().strip);
        if beside {
            let _second = strip.open(&path, None, true);
        }
        strip.close_the_front();
        assert!(window.borrow().shown.media_toplevel().is_none());
        assert!(
            !gtk4::Window::list_toplevels().contains(media.upcast_ref()),
            "the clip's window went with its document"
        );
        let _ = std::fs::remove_file(&path);
    }
}
