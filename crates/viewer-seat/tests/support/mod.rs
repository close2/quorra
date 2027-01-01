//! A window as a test holds one: it sends, is woken, hears, and draws the pages it is asked for.

#![allow(
    dead_code,
    reason = "each including test uses the part it needs, and a #[path] module is compiled per crate"
)]

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use pdf_render::Rasterizer as _;
use render_cpu::CpuRasterizer;
use viewer_core::{Command, DocumentId, Event, Query, RenderRequest, Rendered};
use viewer_seat::Seat;

#[path = "../../../../tools/conformance/test-support/worker_programs.rs"]
mod worker_programs;

pub(crate) const DOCUMENT: DocumentId = DocumentId(1);

/// The window's size, in device pixels at a scale of one.
pub(crate) const SIZE: (u32, u32) = (600, 800);

/// How long a wait may last before the test is failed: a bound on a hang, never a margin a passing test
/// depends on.
const LOST: Duration = Duration::from_secs(120);

pub(crate) struct Window {
    pub(crate) seat: Seat,
    woken: Receiver<()>,
    /// What was heard, but for the requests, which are drawn.
    pub(crate) events: Vec<Event>,
    /// The requests that were drawn.
    pub(crate) drawn: Vec<RenderRequest>,
}

impl Window {
    /// A window whose document is read by a worker.
    pub(crate) fn confined() -> Self {
        worker_programs::require(&worker_programs::VIEW);
        let (wake, woken) = channel();
        let (width, height) = SIZE;
        Self::over(
            Seat::confined(width, height, 1.0, move || {
                let _the_window_has_gone = wake.send(());
            }),
            woken,
        )
    }

    /// One whose document is read here, which has a page's pictures decoded by a worker of their own.
    pub(crate) fn here() -> Self {
        worker_programs::require(&worker_programs::SANDBOX);
        let (_, woken) = channel();
        Self::over(Seat::here(SIZE.0, SIZE.1, 1.0), woken)
    }

    fn over(seat: Seat, woken: Receiver<()>) -> Self {
        Self {
            seat,
            woken,
            events: Vec::new(),
            drawn: Vec::new(),
        }
    }

    /// Sends `command`, and waits for nothing.
    pub(crate) fn send(&mut self, command: Command) {
        let events = self.seat.handle(command);
        self.take(events);
    }

    /// Sends `command` and waits until everything it caused is heard and drawn.
    pub(crate) fn did(&mut self, command: Command) {
        self.send(command);
        self.settle();
    }

    /// Hears what there is and draws what is asked for.
    pub(crate) fn hear(&mut self) {
        let events = self.seat.hear();
        self.take(events);
    }

    fn take(&mut self, events: Vec<Event>) {
        for event in events {
            if let Event::NeedsRender(request) = event {
                let rendered = drawn(&request);
                let token = request.token;
                self.drawn.push(request);
                let events = self.seat.handle(Command::RenderReady { token, rendered });
                self.take(events);
            } else {
                self.events.push(event);
            }
        }
    }

    /// Reads what page one did not need, as a window does whose document is read in its own process, on
    /// a thread of its own there.
    pub(crate) fn prepare(&mut self) {
        if let Some(preparation) = self.seat.preparation() {
            let events = self.seat.prepared(preparation.run());
            self.take(events);
        }
    }

    /// Hears until `enough` says so, and fails the test where that does not come.
    pub(crate) fn hear_until(&mut self, enough: impl Fn(&Self) -> bool) {
        let began = Instant::now();
        loop {
            self.hear();
            if enough(self) {
                return;
            }
            let left = LOST.saturating_sub(began.elapsed());
            let woken = self.woken.recv_timeout(left);
            assert!(woken.is_ok(), "{woken:?}: {:?}", self.seat.ended());
        }
    }

    /// Hears until nothing is waited for.
    pub(crate) fn settle(&mut self) {
        self.hear_until(|window| !window.seat.waits() || window.seat.ended().is_some());
        assert!(self.seat.ended().is_none(), "{:?}", self.seat.ended());
    }

    /// Hears until `query` has an answer.
    pub(crate) fn hear_of(&mut self, query: Query<'_>) {
        self.hear_until(|window| window.seat.knows(query));
    }

    pub(crate) fn open(&mut self, bytes: impl Into<pdf_syntax::FileBytes>) {
        self.open_as(DOCUMENT, bytes);
    }

    pub(crate) fn open_as(&mut self, id: DocumentId, bytes: impl Into<pdf_syntax::FileBytes>) {
        self.send(Command::Open {
            id,
            bytes: bytes.into(),
            password: None,
            fragment: None,
        });
    }
}

/// `request` drawn on the processor, as the worker draws the pages that cross as pixels.
fn drawn(request: &RenderRequest) -> Rendered {
    match CpuRasterizer::new().rasterize(&request.list, request.target) {
        Ok(raster) => Rendered::Raster(raster),
        Err(why) => Rendered::Failed(why.to_string()),
    }
}

/// The pixels of a page drawn from `list` onto `target`, where it has one.
pub(crate) fn drawn_on(
    list: &pdf_render::DisplayList,
    target: Option<pdf_render::TargetSpec>,
) -> Option<Vec<u8>> {
    let raster = CpuRasterizer::new().rasterize(list, target?);
    Some(raster.expect("a small page is drawn").data)
}
