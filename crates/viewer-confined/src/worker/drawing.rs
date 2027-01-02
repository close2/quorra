//! The pages that cross as pixels, drawn on a thread beside the one that answers the host.
//!
//! A page crosses as pixels where its marks are the larger of the two (ADR 0607), so it is often a page
//! that takes long to draw. Drawn inside the answer to the command that asked for it, it held back what the
//! window needs at once: where the page now is and how large, over which the window shows the page's last
//! pixels until the new ones are there. So a host that has its commands carried out beside the page ([`Until`])
//! is answered without the page and told that one is on its way, as it is of a page that is being read
//! ([`super::turning`]), and has it from a later answer (ADR 11716).
//!
//! One page is drawn at a time, in the order they were asked for. A newer request for a page takes the place
//! of the one before, whose drawing stops at the rasteriser's next check.

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::thread::JoinHandle;

use pdf_render::Interrupt;
use render_cpu::{CpuRasterizer, Underway};
use viewer_core::{Declined, DocumentId, RenderRequest, RenderToken, Rendered, Viewer};

use super::turning::{SLICE, Until, say_what_is_read};
use super::{BESIDE_STACK, drawn_whole};
use crate::notice::Reads;

/// From how many marks on a page is drawn beside the answer: as many as make the first part of a page that
/// is drawn while it is read. Fewer are drawn in less time than a second exchange takes.
const MANY: usize = pdf_model::progress::FIRST_PART;

/// A page that was drawn, or that could not be.
#[derive(Debug)]
pub(super) struct Drawn {
    /// Which request it answers.
    pub(super) token: RenderToken,
    pub(super) document: DocumentId,
    pub(super) page: usize,
    /// The ink it was drawn under ([`RenderRequest::ink`]).
    pub(super) ink: u64,
    pub(super) rendered: Rendered,
    /// The marks its draw left to the library's converter (ADR 2290).
    pub(super) declined: Vec<Declined>,
}

/// A request, and the page as far as it was drawn while it was read.
type Asked = (RenderRequest, Option<Underway>);

/// The drawing of a page on a thread of its own.
#[derive(Debug)]
struct Job {
    document: DocumentId,
    page: usize,
    thread: JoinHandle<Drawn>,
    /// Closed by that thread when it has drawn, however that ended.
    ended: Receiver<std::convert::Infallible>,
    /// Stops it.
    interrupt: Interrupt,
    /// Whether nobody asks for the page as it is being drawn any more.
    let_go: bool,
}

/// The pages drawn beside the answers.
#[derive(Debug, Default)]
pub(super) struct Drawing {
    waiting: VecDeque<Asked>,
    job: Option<Job>,
    /// What was drawn on the answering thread, since this process was refused another.
    drawn_here: VecDeque<Drawn>,
}

impl Drawing {
    /// Whether `request` is one for this thread, where the host waits `until` then.
    pub(super) fn is_for(request: &RenderRequest, until: Until) -> bool {
        until != Until::End && request.list.commands().len() >= MANY
    }

    /// Lets go of an older request for the page of `request`, which takes its place wherever it is drawn.
    pub(super) fn forget(&mut self, request: &RenderRequest) {
        self.stop_where(|document, page| (document, page) == (request.document, request.page));
    }

    /// Takes `request` on, `ahead` being what was drawn of it while it was read.
    pub(super) fn ask(
        &mut self,
        rasterizer: &CpuRasterizer,
        request: RenderRequest,
        ahead: Option<Underway>,
    ) {
        self.waiting.push_back((request, ahead));
        self.start(rasterizer);
    }

    /// Whether a page is on its way that somebody waits for.
    pub(super) fn is_waited_for(&self) -> bool {
        !self.waiting.is_empty()
            || !self.drawn_here.is_empty()
            || self.job.as_ref().is_some_and(|job| !job.let_go)
    }

    /// Lets go what the view has left: a page that comes back is asked for anew. What is asked for a document
    /// behind the one in front stays asked for, and is drawn.
    pub(super) fn let_go_of_what_left(&mut self, viewer: &Viewer) {
        let front = viewer.in_front().map(|front| front.document());
        self.stop_where(|document, page| {
            front == Some(document) && super::placement(viewer, page).is_none()
        });
    }

    fn stop_where(&mut self, is_over: impl Fn(DocumentId, usize) -> bool) {
        self.waiting
            .retain(|(request, _)| !is_over(request.document, request.page));
        if let Some(job) = &mut self.job
            && is_over(job.document, job.page)
        {
            job.interrupt.raise();
            job.let_go = true;
        }
    }

    /// The next page that was drawn, waited for as long as `until` says; `None` where there is none by then.
    pub(super) fn land(&mut self, rasterizer: &CpuRasterizer, until: Until) -> Option<Drawn> {
        loop {
            if let Some(drawn) = self.drawn_here.pop_front() {
                return Some(drawn);
            }
            // Nobody waits for the end of one that was let go unless another page is to be drawn after it.
            let until = if self.is_waited_for() {
                until
            } else {
                Until::Now
            };
            let ended = &self.job.as_ref()?.ended;
            let still_drawing = match until {
                Until::End => {
                    // Nothing is ever sent, so this answers only when the thread's end is gone.
                    let _ = ended.recv();
                    false
                }
                Until::Slice => ended.recv_timeout(SLICE) == Err(RecvTimeoutError::Timeout),
                Until::Now => ended.try_recv() == Err(TryRecvError::Empty),
            };
            if still_drawing {
                return None;
            }
            let job = self.job.take()?;
            let drawn = match job.thread.join() {
                Ok(drawn) => drawn,
                Err(panic) => std::panic::resume_unwind(panic),
            };
            self.start(rasterizer);
            if !job.let_go {
                return Some(drawn);
            }
        }
    }

    /// Begins the next page where none is being drawn.
    fn start(&mut self, rasterizer: &CpuRasterizer) {
        if self.job.is_some() {
            return;
        }
        let Some((request, ahead)) = self.waiting.pop_front() else {
            return;
        };
        // A page may end this process as it is drawn, and the host is to know which one did.
        say_what_is_read(Reads::Here(request.page));
        let interrupt = Interrupt::new();
        let (document, page) = (request.document, request.page);
        let (alive, ended) = std::sync::mpsc::channel();
        // Unnamed: naming a thread is a `prctl` the confinement forbids, and the worker dies of it.
        let started = std::thread::Builder::new().stack_size(BESIDE_STACK).spawn({
            let request = request.clone();
            let mut rasterizer = rasterizer.clone().interruptible(interrupt.clone());
            move || {
                let _alive = alive;
                draw(&mut rasterizer, &request, ahead)
            }
        });
        match started {
            Ok(thread) => {
                self.job = Some(Job {
                    document,
                    page,
                    thread,
                    ended,
                    interrupt,
                    let_go: false,
                });
            }
            Err(_refused) => {
                let drawn = draw(&mut rasterizer.clone(), &request, None);
                self.drawn_here.push_back(drawn);
            }
        }
    }
}

/// `request` drawn whole.
fn draw(rasterizer: &mut CpuRasterizer, request: &RenderRequest, ahead: Option<Underway>) -> Drawn {
    let (rendered, declined) = drawn_whole(rasterizer, request, ahead);
    Drawn {
        token: request.token,
        document: request.document,
        page: request.page,
        ink: request.ink,
        rendered,
        declined,
    }
}
