//! The pages this process reads on threads beside the one that answers its host: the page the view has
//! come to, drawn while it is read, and the page the reader comes to next.
//!
//! **A read of the page on the screen does not hold an answer up** (ADR 10620). The host asks for a
//! command to be carried out beside it ([`protocol::FRAME_COMMAND_BESIDE`]) and is told that a page is
//! still being read; it asks for the read's end when it has nothing else to say
//! ([`protocol::FRAME_READ_ON`]). A host that asks for a command whole ([`protocol::FRAME_COMMAND`])
//! has the page in its answer.
//!
//! One page of the screen's is read at a time. A turn away from it lets it go: it stops at the
//! interpreter's next periodic check, what it read is dropped, and the page turned to is begun once its
//! thread has ended, so that no two threads of the kind are ever alive ([`super::BESIDE_STACKS`]).

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use pdf_model::progress::{Parts, Progress};
use render_cpu::{CpuRasterizer, Underway};
use viewer_core::{Anticipated, Command, Edit, Event, Find, Viewer};

use super::{BESIDE_STACK, RASTERISING_STACK, past_the_bound};
use crate::notice::Reads;
use crate::protocol;

/// How long a frame waits for the page that is being read before it is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Until {
    /// Not at all: what has ended is taken in.
    Now,
    /// So long that a page read in the time a person does not notice is in the answer, and no longer,
    /// because the host has nobody's next key to pass on meanwhile.
    Slice,
    /// Until nothing is being read.
    End,
}

/// [`Until::Slice`]: under a frame of a 60 Hz screen.
pub(super) const SLICE: Duration = Duration::from_millis(12);

/// A page's read as its thread hands it back: what was read, the hand-over that names its list, and the
/// drawing made beside it.
type Landing = (Anticipated, Parts, Option<Underway>);

/// The read of a page on the screen, on a thread of its own.
#[derive(Debug)]
struct Reading {
    /// The thread reading.
    thread: std::thread::JoinHandle<Landing>,
    /// Closed by that thread when the read has ended, however it ended.
    ended: Receiver<std::convert::Infallible>,
    /// Whether the view has gone on, so that what the thread brings back is dropped.
    let_go: bool,
}

impl Reading {
    /// Whether its thread has nothing more to do.
    fn has_ended(&self) -> bool {
        self.ended.try_recv() != Err(std::sync::mpsc::TryRecvError::Empty)
    }
}

/// The pages read beside the answers: the one the view has come to, drawn while it is read (ADR 1871),
/// and the one the reader comes to next.
///
/// **The in-process windows' arrangement (ADRs 1855, 2344), in the one process that links no host
/// crate**: `viewer_host::Ahead` brings the host's HTTP client and its TLS with it, which is
/// exactly what a confined process is not to hold, so the few steps it takes are taken here with
/// the two types they are made of — `pdf_model::progress::Parts` and `render_cpu::Underway`.
///
/// **It starts drawing at the first part the read hands over rather than after a wait**: a page under
/// `pdf_model::progress::FIRST_PART` commands hands nothing over and is drawn whole, so what an
/// ordinary turn pays is its two threads' spawn.
#[derive(Debug, Default)]
pub(super) struct Turning {
    /// The viewport the last `Command::Resize` stated, in device pixels, and its scale.
    pub(super) viewport: Option<((u32, u32), f32)>,
    /// Whether the host said it places a window of a page (`Command::Oversize`'s `Listed`), which
    /// is what admits a window of a page under the bound on its side of the pipe (ADR 2016).
    places_windows: bool,
    /// The page drawn while it was read, with the hand-over that names the list it was drawn from.
    drawn: Option<(Parts, Underway)>,
    /// The page the view has come to, while it is read.
    read: Option<Reading>,
    /// The page read ahead of the reader, which a turn or a scroll may come to before it is read.
    pub(super) ahead: ReadingAhead,
    /// Where the figure of the page being read goes.
    progress: Progress,
}

impl Turning {
    /// Nothing read yet, the figure of what will be going to `progress`.
    pub(super) fn telling(progress: Progress) -> Self {
        Self {
            progress,
            ..Self::default()
        }
    }

    /// Takes in what a command says about the window: a resize's viewport, and whether the host
    /// places a window of a page.
    pub(super) fn told(&mut self, command: &Command) {
        match command {
            Command::Resize {
                width,
                height,
                scale,
            } => self.viewport = Some(((*width, *height), *scale)),
            Command::Oversize(oversize) => {
                self.places_windows = matches!(oversize, viewer_core::Oversize::Listed);
            }
            _ => {}
        }
    }

    /// Whether `request`, a page under the bound that crosses as pixels, is drawn here as the
    /// window shows it: for a host that places a window, behind a viewport, where the toolkit
    /// windows' rule holds ([`protocol::windowed::worth_a_window`], ADR 2016). The question is
    /// asked once for the request, at the viewport it was asked under, as theirs is.
    pub(super) fn draws_a_window_of(&self, request: &viewer_core::RenderRequest) -> bool {
        self.places_windows
            && self.viewport.is_some_and(|((width, height), _)| {
                width > 0
                    && height > 0
                    && protocol::windowed::worth_a_window(
                        &request.list,
                        request.target,
                        (width, height),
                    )
            })
    }

    /// The viewport a page is drawn in, or `None` before there is one.
    fn window(&self) -> Option<((u32, u32), f32)> {
        self.viewport
            .filter(|&((width, height), _)| width > 0 && height > 0)
    }

    /// Whether the view waits for a page that is being read: what the host is told.
    pub(super) fn is_waited_for(&self, viewer: &Viewer) -> bool {
        self.read
            .as_ref()
            .is_some_and(|read| !read.let_go || viewer.awaits_a_read())
    }

    /// Carries `command` out: what it raised, and what is to be drawn of the pages already read. The
    /// read of a page it brings onto the screen is begun beside it, or made here for a host that waits
    /// for it whatever it takes ([`Until::End`]).
    pub(super) fn carry_out(
        &mut self,
        viewer: &mut Viewer,
        rasterizer: &CpuRasterizer,
        command: Command,
        until: Until,
    ) -> Vec<Event> {
        if self.window().is_none() {
            return viewer.handle(command).collect();
        }
        let mut events = Vec::new();
        // The read moves the view itself once it is in, to a destination whose place only the page's
        // contents give, or to what a search found: a scroll done before it would be undone by it.
        if self.read.is_some() && moves_the_view(&command) && !viewer.view_moves_beside_the_read() {
            while let Some(more) = self.land(viewer, rasterizer, Until::End) {
                events.extend(more);
            }
        }
        // A search's step on the page that is being read waits for it, and its host sends the step
        // again: it waits here a while, so that the two do not run in a circle.
        if matches!(command, Command::Find(Find::Start { .. } | Find::Continue))
            && self.is_waited_for(viewer)
        {
            let until = until.max(Until::Slice);
            events.extend(self.land(viewer, rasterizer, until).unwrap_or_default());
        }
        // Behind a read let go the page the view has gone on to is unread, and nothing tells the core
        // that it will be read here: whatever the command is, that page is not read inside its answer.
        let one_is_ending = self.read.as_ref().is_some_and(|read| read.let_go);
        if one_is_ending || self.ahead.thread.is_some() || may_bring_a_page(&command, until) {
            events.extend(viewer.handle_unread(command));
            self.let_go_unless_wanted(viewer);
            self.begin(viewer, rasterizer, until, &mut events);
        } else {
            events.extend(viewer.handle(command));
            self.let_go_unless_wanted(viewer);
        }
        events
    }

    /// The host's loop rests: answers with where the read ahead stands.
    ///
    /// **None is begun beside a read of the screen's, one let go included** (ADR 10246): the core is told
    /// of that one no more, and its thread runs until its next check.
    pub(super) fn rested(&mut self, viewer: &mut Viewer) -> crate::Ahead {
        self.ahead.has_rested = true;
        // One let go that nothing waits for has its end seen by nobody else while the host rests.
        if !self.is_waited_for(viewer)
            && self.read.as_ref().is_some_and(Reading::has_ended)
            && let Some(read) = self.read.take()
        {
            say_what_is_read(Reads::NothingLeft);
            if let Err(panic) = read.thread.join() {
                std::panic::resume_unwind(panic);
            }
        }
        if self.read.is_some() {
            return crate::Ahead::Reading;
        }
        self.ahead.start(viewer)
    }

    /// A command was answered: where it left the view scrolling, the next read begins beside the
    /// scroll, with nothing else being read.
    pub(super) fn scrolled(&mut self, viewer: &mut Viewer) {
        if self.read.is_none() && self.ahead.has_rested && viewer.is_scrolling() {
            self.ahead.start(viewer);
        }
    }

    /// Takes in the read of the page on the screen where it has ended, waiting for that as long as
    /// `until` says, and begins the next where one is owed: what that raised, or `None` where nothing
    /// ended.
    pub(super) fn land(
        &mut self,
        viewer: &mut Viewer,
        rasterizer: &CpuRasterizer,
        until: Until,
    ) -> Option<Vec<Event>> {
        let asked = until;
        // Nobody waits for the end of one let go unless another page is to be read after it.
        let until = if self.read.as_ref()?.let_go && !self.is_waited_for(viewer) {
            Until::Now
        } else {
            until
        };
        let ended = &self.read.as_ref()?.ended;
        let still_reading = match until {
            Until::End => {
                // Nothing is ever sent, so this answers only when the thread's end is gone.
                let _ = ended.recv();
                false
            }
            Until::Slice => ended.recv_timeout(SLICE) == Err(RecvTimeoutError::Timeout),
            Until::Now => !self.read.as_ref()?.has_ended(),
        };
        if still_reading {
            return None;
        }
        let read = self.read.take()?;
        if read.let_go {
            say_what_is_read(Reads::NothingLeft);
        }
        let mut events = Vec::new();
        match read.thread.join() {
            Ok(landing) if !read.let_go => events.extend(self.take_in(viewer, landing)),
            Ok(_) => {}
            Err(panic) => std::panic::resume_unwind(panic),
        }
        self.begin(viewer, rasterizer, asked, &mut events);
        Some(events)
    }

    /// Takes in a page's read, and keeps the drawing made beside it for the request that asks for it.
    fn take_in(
        &mut self,
        viewer: &mut Viewer,
        (anticipated, parts, drawn): Landing,
    ) -> impl Iterator<Item = Event> + use<> {
        let events = viewer.anticipated(anticipated, Some(&parts));
        self.drawn = drawn.map(|underway| (parts, underway));
        events
    }

    /// The page drawn while it was read, for the request that asks for its list at the target it
    /// was drawn at — and nothing for any other, after which a request for that list at another
    /// target has made the drawing a picture of nothing anybody will ask for.
    pub(super) fn take_for(&mut self, request: &viewer_core::RenderRequest) -> Option<Underway> {
        let (parts, underway) = self.drawn.as_ref()?;
        if !parts.is(&request.list) {
            return None;
        }
        let matches = underway.target() == request.target;
        let (_, underway) = self.drawn.take()?;
        matches.then_some(underway)
    }

    /// Lets the page being read go where the view no longer waits for it: a second turn drops the
    /// first one's page rather than wait behind it.
    fn let_go_unless_wanted(&mut self, viewer: &mut Viewer) {
        if let Some(read) = &mut self.read
            && !read.let_go
            && !viewer.wants_the_read()
        {
            viewer.let_go_of_the_read();
            read.let_go = true;
            // Its thread may still end this process, whatever is answered until it has ended.
            say_what_is_read(Reads::Left);
        }
    }

    /// Begins the read of the pages the view has come to, where one is owed and none is out, and asks
    /// for what is to be drawn of the others: the end of a [`Viewer::handle_unread`].
    fn begin(
        &mut self,
        viewer: &mut Viewer,
        rasterizer: &CpuRasterizer,
        until: Until,
        events: &mut Vec<Event>,
    ) {
        let beside = until != Until::End;
        if self.read.is_some() {
            events.extend(viewer.ask_for_what_is_read());
            return;
        }
        if let Some((viewport, scale)) = self.window() {
            self.take_over_the_read_ahead(viewer, rasterizer, (viewport, scale), beside, events);
            if self.read.is_none() && viewer.awaits_a_read() {
                say_what_is_read_here(viewer);
                if let Some(read_out) = viewer.read_out(viewport, scale) {
                    let target = read_out.foreseen().map(|foreseen| foreseen.target);
                    let read = move |parts: &Parts| read_out.read(parts);
                    let on = (target, Parts::new());
                    self.start(viewer, rasterizer, on, beside, read, events);
                }
            }
        }
        // What no thread could be had for, and a page placed again from what was read of it.
        events.extend(viewer.read_the_rest());
    }

    /// Makes the read ahead the read the screen waits for, where the view has come to its page before
    /// it ended: it is not begun again (`doc/questions/A2806`, ADR 10247).
    fn take_over_the_read_ahead(
        &mut self,
        viewer: &mut Viewer,
        rasterizer: &CpuRasterizer,
        (viewport, scale): ((u32, u32), f32),
        beside: bool,
        events: &mut Vec<Event>,
    ) {
        // Asked first: with no thread to wait for, the core keeps the page for the read made here.
        if self.ahead.thread.is_none() {
            return;
        }
        let Some(arrived) = viewer.read_ahead_arrived(viewport, scale) else {
            return;
        };
        let Some(thread) = self.ahead.thread.take() else {
            return;
        };
        say_what_is_read(Reads::Here(arrived.page));
        let target = arrived.foreseen.map(|foreseen| foreseen.target);
        let read = move |_: &Parts| match thread.join() {
            Ok(read) => read.arrived(),
            Err(panic) => std::panic::resume_unwind(panic),
        };
        let on = (target, arrived.parts);
        self.start(viewer, rasterizer, on, beside, read, events);
    }

    /// Runs `read` with the page drawn at `target` from `parts` beside it: on a thread of its own where
    /// it is made `beside`, and otherwise here, taken in at once.
    ///
    /// Where this process is refused the thread, the read is let go and the page is read by whoever
    /// asks for it next, which is [`Self::begin`]'s last line.
    fn start(
        &mut self,
        viewer: &mut Viewer,
        rasterizer: &CpuRasterizer,
        (target, parts): (Option<pdf_render::TargetSpec>, Parts),
        beside: bool,
        read: impl FnOnce(&Parts) -> Anticipated + Send + 'static,
        events: &mut Vec<Event>,
    ) {
        self.drawn = None;
        // A page past the bound is not drawn here at all, while it is read or after: its marks
        // cross or it is refused (ADR 1944).
        let target = target.filter(|target| !past_the_bound(*target));
        if !beside {
            let (anticipated, drawn) = drawn_beside(rasterizer, target, &parts, || read(&parts));
            events.extend(self.take_in(viewer, (anticipated, parts, drawn)));
            return;
        }
        let (alive, ended) = std::sync::mpsc::channel();
        let (rasterizer, progress) = (rasterizer.clone(), self.progress.clone());
        // Unnamed: naming a thread is a `prctl` the confinement forbids, and the worker dies of it.
        let started = std::thread::Builder::new()
            .stack_size(BESIDE_STACK)
            .spawn(move || {
                let _alive = alive;
                let (read, drawn) = drawn_beside(&rasterizer, target, &parts, || {
                    progress.watch(|| read(&parts))
                });
                (read, parts, drawn)
            });
        match started {
            Ok(thread) => {
                self.read = Some(Reading {
                    thread,
                    ended,
                    let_go: false,
                });
            }
            Err(_refused) => viewer.let_go_of_the_read(),
        }
    }
}

/// Whether `command` says where the view goes, so that it may come to a page nobody has read.
const fn moves_the_view(command: &Command) -> bool {
    matches!(
        command,
        Command::Scroll { .. }
            | Command::Zoom { .. }
            | Command::Layout(_)
            | Command::RotateView(_)
            | Command::View(_)
    )
}

/// Whether `command` may bring a page onto the screen that nobody has read: `viewer_host::loading`'s
/// `may_turn`, and the document that comes to the front.
///
/// Where the host waits for the page whatever it takes, what matters is only the drawing beside the
/// read, which is for a turn and a move of the view.
fn may_bring_a_page(command: &Command, until: Until) -> bool {
    moves_the_view(command)
        || matches!(command, Command::GoTo(_))
        || until != Until::End
            && matches!(
                command,
                Command::Resize { .. }
                    | Command::Tick { .. }
                    | Command::Activate(_)
                    | Command::Edit(Edit::Turn { .. })
                    | Command::Find(_)
                    | Command::History(_)
                    | Command::ShowChange(_)
                    | Command::ShowComment { .. }
                    | Command::Focus(_)
            )
}

/// Tells the host which page is about to be read, so that it knows which one ended this process if it
/// does (ADR 10406). A notice nobody heard costs the host that knowledge and nothing else.
pub(super) fn say_what_is_read(reads: Reads) {
    let _ = confined_transport::link::tell_the_host(&crate::notice::encode_reads(reads));
}

/// [`say_what_is_read`] for every page on the screen that is about to be read here.
fn say_what_is_read_here(viewer: &Viewer) {
    for page in viewer.unread_pages() {
        say_what_is_read(Reads::Here(page));
    }
}

/// What `read` answers, run on this thread, and the page drawn from `parts` on a thread beside it —
/// `None` where there is no `target` to draw at.
fn drawn_beside<T>(
    rasterizer: &CpuRasterizer,
    target: Option<pdf_render::TargetSpec>,
    parts: &Parts,
    read: impl FnOnce() -> T,
) -> (T, Option<Underway>) {
    std::thread::scope(|scope| {
        // The pool's own stack: the drawer draws what a strip draws. Unnamed, because naming a
        // thread is a `prctl` the filter kills this process for, which `tests/confined.rs`'s page
        // turn found. A spawn this process is refused is a turn drawn whole, as it was before there
        // was a drawer.
        let drawer = target.and_then(|target| {
            std::thread::Builder::new()
                .stack_size(RASTERISING_STACK)
                .spawn_scoped(scope, move || draw_beside(rasterizer, target, parts))
                .ok()
        });
        let read = read();
        let drawn = drawer.and_then(|drawer| match drawer.join() {
            Ok(drawn) => drawn,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        (read, drawn)
    })
}

/// The drawer's side of [`Turning::start`]: every part the read hands over, drawn into one target as
/// it arrives — `None` where nothing was handed over, or what was drawn cannot be the page.
///
/// It ends when the read's hand-over does: `Parts::during` concludes it however the read ends.
fn draw_beside(
    rasterizer: &CpuRasterizer,
    target: pdf_render::TargetSpec,
    parts: &Parts,
) -> Option<Underway> {
    use pdf_model::progress::Handed;

    // How long a take waits before it asks again; the hand-over wakes it the moment a part or the
    // end arrives, so this bounds nothing but a wake that was missed.
    const POLL: Duration = Duration::from_millis(5);
    let mut underway = None;
    loop {
        match parts.take(POLL) {
            Some(Handed::Part(part)) => {
                let drawing = match underway.as_mut() {
                    Some(drawing) => drawing,
                    None => underway.insert(Underway::new(rasterizer, target)?),
                };
                if !drawing.take(part) {
                    return None;
                }
            }
            Some(Handed::Ended(Ok(_))) => return underway,
            Some(Handed::Ended(Err(_))) => return None,
            None => {}
        }
    }
}

/// The page the reader comes to next, read on a thread of this process while the host's loop rests
/// and while it scrolls (`doc/questions/A1203` and `A2806`, ADRs 4227, 4244 and 10246).
///
/// **The worker is the host of this core**, so the read ahead is its to run, on a thread as
/// `quorra` runs it: the host says when it rests ([`protocol::FRAME_READ_AHEAD`]), and the read is
/// taken in at the next frame of any kind that finds it ended. **While a scroll goes on the host
/// never rests**, so this process begins the next read itself once a scroll has been answered, from
/// the first time the host said it rested: a host that never says so is read nothing ahead. A
/// command that no longer wants the page cancels it in [`Viewer::handle`], and its result is dropped
/// when it is taken in; one that comes to the page first makes it the read the screen waits for
/// ([`Turning::take_over_the_read_ahead`]). The
/// thread reads
/// under no [`pdf_model::progress::Progress`]: a reading relayed from it would arrive inside
/// whatever exchange the host is in, as a figure for a page nobody asked for.
///
/// **A face the page wants is asked in the next exchange** (ADR 4300): the thread outlives the
/// frame that started it, and [`confined_transport::link::while_the_host_waits`] holds its
/// question until the host is waiting on this process again, rather than letting it reach a host
/// that reads nothing.
#[derive(Debug, Default)]
pub(super) struct ReadingAhead {
    /// The thread reading, until a frame finds it ended.
    pub(super) thread: Option<std::thread::JoinHandle<viewer_core::AheadRead>>,
    /// Whether the host has said that its loop rests, which it does once its first frame is up.
    has_rested: bool,
}

impl ReadingAhead {
    /// Takes the read in where its thread has ended. A thread that panicked keeps nothing; the
    /// turn onto its page reads it again, where what it meets is told.
    pub(super) fn look(&mut self, viewer: &mut Viewer) {
        if let Some(thread) = self.thread.take_if(|thread| thread.is_finished()) {
            say_what_is_read(Reads::NothingAhead);
            if let Ok(read) = thread.join() {
                viewer.read_ahead_done(read);
            }
        }
    }

    /// Starts the next read where nothing is out and the core hands one out.
    fn start(&mut self, viewer: &mut Viewer) -> crate::Ahead {
        if self.thread.is_some() {
            crate::Ahead::Reading
        } else if let Some(ahead) = viewer.read_ahead() {
            // Before the thread, which may end this process at once.
            say_what_is_read(Reads::Ahead(ahead.page()));
            // Unnamed: naming a thread is a `prctl` the confinement forbids, and the worker dies
            // of it (`SIGSYS`).
            if let Ok(thread) = std::thread::Builder::new()
                .stack_size(BESIDE_STACK)
                .spawn(move || ahead.read())
            {
                self.thread = Some(thread);
                crate::Ahead::Started
            } else {
                // No thread for it: the read handed out stays out until the core no longer wants
                // it, and the turn reads its page as a turn always did.
                say_what_is_read(Reads::NothingAhead);
                crate::Ahead::Nothing
            }
        } else {
            crate::Ahead::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use pdf_model::progress::Parts;
    use viewer_core::{Command, PageTarget, Viewer};

    use super::super::tests::{a_turn_to_many_marks, presented, showing_page_one};
    use super::{Reading, Turning, Until};

    /// The view goes back from page two while its read is held at `gate`: the core and the pages read
    /// beside it, with that read let go and not ended.
    fn gone_back_from_page_two() -> (Viewer, Turning, std::sync::mpsc::Sender<()>) {
        let (mut viewer, mut turning) = showing_page_one(a_turn_to_many_marks());
        viewer
            .handle_unread(Command::GoTo(PageTarget::Next))
            .for_each(drop);
        let read_out = viewer.read_out((300, 300), 1.0).expect("page two");
        let (gate, opens) = std::sync::mpsc::channel::<()>();
        let (alive, ended) = std::sync::mpsc::channel();
        turning.read = Some(Reading {
            thread: std::thread::spawn(move || {
                let _alive = alive;
                let _ = opens.recv();
                let parts = Parts::new();
                (read_out.read(&parts), parts, None)
            }),
            ended,
            let_go: false,
        });
        let back = Command::GoTo(PageTarget::Previous);
        let rasterizer = render_cpu::CpuRasterizer::new();
        let events = turning.carry_out(&mut viewer, &rasterizer, back, Until::Now);
        presented(&mut viewer, events);
        assert!(turning.read.as_ref().is_some_and(|read| read.let_go));
        assert!(!turning.is_waited_for(&viewer), "page one is there");
        (viewer, turning, gate)
    }

    /// **Nothing is read ahead beside a read of the screen's whose thread has not ended** (review 3453's
    /// C08): the core has let go of it, and this process has not.
    #[test]
    fn a_read_let_go_and_not_ended_has_none_begun_beside_it() {
        let (mut viewer, mut turning, gate) = gone_back_from_page_two();
        assert_eq!(turning.rested(&mut viewer), crate::Ahead::Reading);
        assert!(turning.ahead.thread.is_none(), "page two is begun again");
        drop(gate);
        while turning.rested(&mut viewer) == crate::Ahead::Reading {
            assert!(turning.ahead.thread.is_none());
            std::thread::yield_now();
        }
        assert!(turning.read.is_none());
        let ahead = turning.ahead.thread.take().expect("page two, read ahead");
        ahead.join().expect("the read ends");
    }
}
