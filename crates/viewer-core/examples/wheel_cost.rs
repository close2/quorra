//! What a wheel tick costs the event thread, and how many of a run's ticks interpret a page.
//!
//! `zoom_cost` prices a notch that changes the magnification. This prices the ticks a person
//! makes far more of: a scroll down a continuous document, a scroll against the end of it, and a
//! zoom notch past the magnification's bound — the last two being ticks over a view that does not
//! change, where §12.5.3 has nothing to re-place and nothing may be interpreted (`doc/todo/46`).
//!
//! ```sh
//! cargo run --profile gates -p viewer-core --example wheel_cost -- <file.pdf> [ticks] [page]
//! ```
//!
//! The page (one-based, as a reader counts) is where the run starts; the first page by default.
//! Starting on a page carrying a `NoZoom` annotation — `zoom_cost all` lists them — is what puts
//! §12.5.3 under the ticks.
//!
//! **An interpretation is counted from outside, by what a host can see**: a render request whose
//! display list is not the one the page was last drawn from. `RenderRequest::list` is shared with
//! the viewer, so one interpretation arrives as one `Arc` however often it is drawn, and a new
//! one is a new interpretation or a new re-placement of §12.5.3's annotations. The host answers
//! every request with `Rendered::Presented`, as a tier-2 host does, so that what is asked for
//! again is asked for because the viewer wanted it.

#![expect(
    clippy::print_stdout,
    reason = "an example whose entire output is the measurement"
)]

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_render::DisplayList;
use viewer_core::{Command, DocumentId, Event, PageTarget, Rendered, Viewer, Zoom};

/// The document this run measures.
const DOCUMENT: DocumentId = DocumentId(1);

/// The viewport every arm is driven in, in device pixels.
const VIEWPORT: (u32, u32) = (1100, 1200);

/// One wheel notch, in device pixels: what a native window sends for one.
const NOTCH: f32 = 48.0;

/// More zoom notches than the magnification's bound admits from any fit, so that the run ends
/// pressed against the bound.
const TO_THE_BOUND: usize = 64;

/// A host that draws on its own surface, and what it last drew each page from.
struct Host {
    viewer: Viewer,
    /// Each page's last display list. Held rather than remembered by address, because a list
    /// the host let go of frees its allocation for the next one, which can then land at the
    /// address the old one had and read as the same reading.
    lists: HashMap<usize, Arc<DisplayList>>,
}

/// What one command cost and caused.
#[derive(Default)]
struct Tick {
    span: Duration,
    /// Render requests the command raised.
    asked: usize,
    /// Of those, the ones carrying a display list the page was not last drawn from.
    read: usize,
}

impl Host {
    fn open(bytes: &[u8]) -> Option<Self> {
        let mut host = Self {
            viewer: Viewer::new(VIEWPORT.0, VIEWPORT.1, 1.0),
            lists: HashMap::new(),
        };
        let opened = host
            .viewer
            .handle(Command::Open {
                id: DOCUMENT,
                bytes: bytes.to_vec().into(),
                password: None,
                fragment: None,
            })
            .any(|event| matches!(event, Event::Opened { .. }));
        opened.then_some(host)
    }

    /// Sends one command, answers what it asks for, and says what that cost.
    fn send(&mut self, command: Command) -> Tick {
        let started = Instant::now();
        let events: Vec<Event> = self.viewer.handle(command).collect();
        let mut tick = Tick {
            span: started.elapsed(),
            ..Tick::default()
        };
        for event in events {
            let Event::NeedsRender(request) = event else {
                continue;
            };
            tick.asked = tick.asked.saturating_add(1);
            let same = self
                .lists
                .get(&request.page)
                .is_some_and(|list| Arc::ptr_eq(list, &request.list));
            if !same {
                tick.read = tick.read.saturating_add(1);
                self.lists.insert(request.page, Arc::clone(&request.list));
            }
            self.viewer
                .handle(Command::RenderReady {
                    token: request.token,
                    rendered: Rendered::Presented,
                })
                .for_each(drop);
        }
        tick
    }

    /// Sends `command` `ticks` times and prints what the run cost.
    fn run(&mut self, arm: &str, ticks: usize, command: impl Fn() -> Command) {
        let mut spans = Vec::with_capacity(ticks);
        let (mut asked, mut read, mut reading) = (0_usize, 0_usize, 0_usize);
        for _ in 0..ticks {
            let tick = self.send(command());
            asked = asked.saturating_add(tick.asked);
            read = read.saturating_add(tick.read);
            reading = reading.saturating_add(usize::from(tick.read > 0));
            spans.push(tick.span);
        }
        spans.sort_unstable();
        let median = spans.get(spans.len() / 2).copied().unwrap_or_default();
        let worst = spans.last().copied().unwrap_or_default();
        println!(
            "{arm:<10} ticks {ticks:>4}  reading {reading:>4}  lists {read:>4}  asked {asked:>4}  \
             median {median:>10.2?}  worst {worst:>10.2?}"
        );
    }
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let Some(path) = arguments.next() else {
        println!("usage: wheel_cost <file.pdf> [ticks] [page]");
        return;
    };
    let ticks: usize = arguments
        .next()
        .and_then(|count| count.parse().ok())
        .unwrap_or(200);
    let page = arguments
        .next()
        .and_then(|page| page.parse::<usize>().ok())
        .map_or(0, |page| page.saturating_sub(1));
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("{path}: {error}");
            return;
        }
    };
    let Some(mut host) = Host::open(&bytes) else {
        println!("{path}: did not open");
        return;
    };
    let scroll = |dy: f32| move || Command::Scroll { dx: 0.0, dy };
    let zoom = |zoom: Zoom| move || Command::Zoom { zoom, at: None };

    host.send(Command::GoTo(PageTarget::Index(page)));
    host.send(zoom(Zoom::FitWidth)());
    // Notches that do change the magnification, eight in and eight out: the ticks §12.5.3 is
    // owed on a page carrying a `NoZoom` annotation, and the ones `zoom_cost` prices.
    let step = Cell::new(0_usize);
    host.run("notches", ticks, || {
        let outward = (step.get() / 8).is_multiple_of(2);
        step.set(step.get().saturating_add(1));
        zoom(if outward { Zoom::In } else { Zoom::Out })()
    });
    host.send(zoom(Zoom::FitWidth)());
    // The ticks over a view that does not change come next, while the page the run was asked
    // for is still the one on the screen: a tick that moves nothing at all, and zoom notches
    // pressed against each of the magnification's bounds.
    host.run("still", ticks, scroll(0.0));
    host.run("to-bound", TO_THE_BOUND, zoom(Zoom::In));
    host.run("past-in", ticks, zoom(Zoom::In));
    host.run("to-floor", TO_THE_BOUND * 2, zoom(Zoom::Out));
    host.run("past-out", ticks, zoom(Zoom::Out));
    host.send(zoom(Zoom::FitWidth)());
    // Then the ticks that move: up to the top (clamped there on the first page), down the
    // document, where each arriving page's first reading is owed, and back up over it.
    host.run("up", ticks, scroll(-NOTCH));
    host.run("down", ticks, scroll(NOTCH));
    host.run("back", ticks, scroll(-NOTCH));
}
