//! The warm-up: what a device compiles before anyone asks, on a thread nobody blocks
//! on, and how it reports what became of it.
//!
//! One thing: a state machine with four states and exactly one writer. [`WarmUp`] runs,
//! then becomes `Warm`, `Refused` or `Abandoned`, once, and never moves again — and the
//! whole of the machinery that has to make that true lives here: the thread that does
//! the compiling, the guard that records an outcome on **every** exit path including an
//! unwind, and the two ways a caller observes the result. `PipelineStore`'s `warmed`
//! condition variable has exactly one notifier and it is in this file, which is the
//! invariant ADR 0042 exists to hold and the reason these belong together rather than
//! beside the compile they call.
//!
//! It compiles nothing itself. Every pipeline here is asked for through
//! [`PipelineStore::get`](super::PipelineStore::get), which is the store's business and
//! stays in its own file; **which** pipelines, and in which formats, is this file's — and
//! that question is a startup-latency argument (ADR 0040, ADR 0043, ADR 0056), not a
//! rendering one.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::error::PipelineProblem;
use crate::startup::WarmUp;

use super::{Kind, PipelineStore, WARM_FORMAT};

/// What the warm-up compiles once the device has completed its first frame, as the host asked
/// ([`Options::warm_page_kinds`](crate::startup::Options::warm_page_kinds) and
/// [`Options::warm_compute_lane`](crate::startup::Options::warm_compute_lane)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AfterFirstFrame {
    /// The page lane's kinds that compile on first use: [`PAGE_KINDS`].
    pub(crate) page_kinds: bool,
    /// The compute coverage lane's four pipelines (the caller's ADR 2354).
    pub(crate) compute_lane: bool,
}

impl AfterFirstFrame {
    /// What a host's options ask for after the first frame.
    pub(crate) const fn of(options: &crate::startup::Options) -> Self {
        Self {
            page_kinds: options.warm_page_kinds,
            compute_lane: options.warm_compute_lane,
        }
    }

    /// Whether anything at all waits for the first frame.
    const fn asks_anything(self) -> bool {
        self.page_kinds || self.compute_lane
    }
}

/// The page lane's kinds that are not in the warm set, in the format the page lane draws them
/// in, in the order they are compiled after the first frame (ADR 7493).
///
/// A window draws its page into a texture of [`WARM_FORMAT`], and a soft mask's reduction
/// writes an `R8Unorm` mask, so these are the keys a turn to a page with an image, a stroked
/// line, a shading or a soft mask asks for. Images come first because the first image page is
/// the turn the corpus's real documents lag on (ADR 7461); a one-segment stroke and a shading
/// follow, then the reduction, which is cheap everywhere. The knockout and blend variants
/// (`ImageErase`, `LineAdd` and the rest) stay on first use: a page needs them far more rarely,
/// and each would add its own compile to every session's burst.
pub(crate) const PAGE_KINDS: [(Kind, wgpu::TextureFormat); 4] = [
    (Kind::ImageOver, WARM_FORMAT),
    (Kind::LineOver, WARM_FORMAT),
    (Kind::ShadedOver, WARM_FORMAT),
    (Kind::Reduce, wgpu::TextureFormat::R8Unorm),
];

/// What the work after the first frame is waiting for (the caller's ADR 2354, ADR 7493): it
/// begins once the device has completed a frame, so that page one never shares the machine
/// with it, and gives up if the device goes first — or, between two compiles, if the device
/// goes while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LaneCue {
    /// Nothing after the first frame was asked for, so nothing waits and nothing is told.
    NotAsked,
    /// No frame completed yet, and the device is still here.
    Waiting,
    /// A frame was completed and handed back: the work after it may begin.
    FrameCompleted,
    /// The device is being dropped: compile nothing more, and let the join return.
    Released,
}

/// Records the warm-up's outcome and releases its waiters on **every** exit path,
/// including an unwind.
///
/// [`PipelineStore::wait_until_warm`] is a `Condvar` with exactly one notifier, so a
/// notifier that leaves by a route which does not notify leaves every waiter waiting
/// forever. That is not a hypothetical: a reserved keyword in `blit.wgsl` panicked this
/// thread inside `wgpu`, and the test binary then sat silent until it was killed — the
/// defect ADR 0042 exists to close. The error scopes in
/// [`captured`](super::captured) make the *known* panic a value; this guard is what
/// makes the promise hold for the ones that are not.
pub(super) struct WarmUpGuard<'a> {
    store: &'a PipelineStore,
    /// What to record. Still `None` when the thread is unwinding, which is exactly
    /// [`WarmUp::Abandoned`] — the state with no reason to give, because there is none.
    outcome: Option<WarmUp>,
}

impl<'a> WarmUpGuard<'a> {
    pub(super) fn new(store: &'a PipelineStore) -> Self {
        Self {
            store,
            outcome: None,
        }
    }

    /// Record `outcome` and release the waiters, by dropping.
    fn finish(mut self, outcome: WarmUp) {
        self.outcome = Some(outcome);
    }
}

impl Drop for WarmUpGuard<'_> {
    fn drop(&mut self) {
        *self.store.warm_state() = self.outcome.take().unwrap_or(WarmUp::Abandoned);
        self.store.warmed.notify_all();
    }
}

impl PipelineStore {
    /// Compile the warm set on a background thread, so device construction returns
    /// first. section 2.1 of the brief also says a device must not *require* a background
    /// thread: if the host cannot spawn one, the warm set compiles inline instead —
    /// construction blocks for the compile, which is the documented cost of a host
    /// with no threads to give, and `warm_up` keeps meaning what it says.
    ///
    /// The handle goes to the [`Device`], which joins it when it is dropped. Nothing
    /// *waits* on it — completion is observed through `warm_up`/`wait_until_warm`, and
    /// a frame that arrives early compiles what it needs on the spot — but a thread
    /// inside the driver must not outlive the device it is compiling for (ADR 0018).
    ///
    /// **`later.page_kinds` compiles [`PAGE_KINDS`] on the same thread, once the warm set has
    /// been recorded and the device's first frame is complete** (ADR 7493). Each of them is a
    /// compile the first page that needs it otherwise pays inside its frame, up to 1.2 s on
    /// Direct3D 12 WARP (ADR 7461), so a turn to the first page with an image or a rule lagged
    /// where page one did not. The first frame neither waits for them nor shares the machine with
    /// them; a turn that needs one before it is built waits for that one compile in
    /// [`PipelineStore::get`] and for nothing else, and a turn that needs none waits for nothing.
    /// A device dropped while they compile stops between two of them, so its join waits for at
    /// most the one in flight.
    ///
    /// **`later.compute_lane` compiles the compute lane's four pipelines on the same thread,
    /// after the page kinds** (the caller's ADR 2354). The warm set is answered for exactly as it is without it —
    /// `warm_up`, `wait_until_warm` and the startup figure — and the first page shares no
    /// processor and no driver with the lane's compile, because the compile does not begin
    /// until that page's frame has been handed back ([`PipelineStore::a_frame_was_completed`]);
    /// nor does any render pipeline's ask wait behind it, since it holds the store's cell for
    /// the lane and no other lock. A host asks for it where its own rule takes the lane on a
    /// moved view, whose first frame otherwise compiles the four inside itself. A device
    /// dropped before it completes a frame releases the thread with nothing compiled
    /// ([`PipelineStore::release_the_lane_warm_up`]). Where no thread could be spawned the lane
    /// is left to its first frame, since compiling it inline would put a lane the first page
    /// does not draw with on the constructor's critical path.
    ///
    /// [`Device`]: crate::device::Device
    pub(crate) fn spawn_warm_up(
        self: &Arc<Self>,
        present_format: Option<wgpu::TextureFormat>,
        later: AfterFirstFrame,
    ) -> Option<thread::JoinHandle<()>> {
        if later.asks_anything() {
            *self.lane_cue_state() = LaneCue::Waiting;
        }
        let store = Arc::clone(self);
        let spawned = thread::Builder::new()
            .name("raster-warm-up".into())
            .spawn(move || {
                store.warm_up_now(present_format);
                if later.asks_anything() && store.wait_for_the_lane_cue() == LaneCue::FrameCompleted
                {
                    if later.page_kinds {
                        store.warm_page_kinds();
                    }
                    if later.compute_lane && store.still_wanted() {
                        store.warm_compute_lane();
                    }
                }
            });
        let Ok(handle) = spawned else {
            // Nothing will wait for the cue, so nobody is to be told it.
            *self.lane_cue_state() = LaneCue::NotAsked;
            self.warm_up_now(present_format);
            return None;
        };
        Some(handle)
    }

    /// The warm-up itself: the two over-lanes a page of text needs, the two passes
    /// a page with a group needs (brief section 7 — the knockout variants, the reduction and the
    /// winding lane still compile on first use), and — for a device constructed for a
    /// surface — the presenting lanes again in the surface's own format.
    ///
    /// **Why the surface's format is a second set** (ADR 0043): every pipeline is
    /// keyed by `(kind, target format)`, the warm set compiles [`WARM_FORMAT`], and a
    /// surface negotiates `Bgra8Unorm` where the adapter offers it — so a presenting
    /// host's first frame compiled the lane it drew with *inside that frame*,
    /// measured on RADV at 0.3–1.0 ms per fresh device, one entry every time, flat or
    /// layered (`examples/surface_measure.rs`). [`Kind::Composite`] is deliberately
    /// not in the second set: a composite's target is always an internal accumulator
    /// (ADR 0038's hand-off means the surface only ever receives the lanes or the
    /// blit), so a `Bgra8` composite would warm a pipeline no frame can reach.
    ///
    /// **Why the compositor's two are here** (ADR 0040): a first frame with a group
    /// compiles [`Kind::Composite`] and [`Kind::Blit`] inside itself, and
    /// `Timings::phases` prices the pair at **0.75 ms at the minimum of 40 runs and
    /// 2.6 ms on the quietest one** on RADV — a third to a half of the 5 to 6 ms such a
    /// frame costs over its successors. Neither compile depends on the target's size,
    /// which is why no size hint could ever have moved them, and why the thread nobody
    /// blocks on is where they belong. A device that never composites pays for two
    /// pipelines it does not use, off the critical path, and reaches `is_warm` about
    /// 1.1 ms later.
    ///
    /// **[`Kind::Present`] is in the second set and only there** (ADR 0056). A
    /// presenter draws onto the surface and onto nothing else, so the pass has exactly
    /// one format it can ever be asked for and `WARM_FORMAT` is not it unless the
    /// surface negotiated that — which is why it is compiled whenever a present format
    /// exists, including when that format equals `WARM_FORMAT`, while the other three
    /// of the second set are skipped in that case as already compiled. A host that
    /// detaches its presenter therefore finds the pipeline built by this thread, and
    /// `Device::detach_presenter` compiles nothing itself; a host on a surface that
    /// never presents pays one pipeline on the thread nobody blocks on.
    ///
    /// **A refusal is kept rather than retried** (ADR 0042), and the guard records one
    /// on every exit path including an unwind — a warm-up that ends without saying so
    /// leaves every waiter on a `Condvar` nobody will notify, which is how an invalid
    /// shader used to hang the process instead of failing it.
    pub(super) fn warm_up_now(&self, present_format: Option<wgpu::TextureFormat>) {
        let guard = WarmUpGuard::new(self);
        let started = Instant::now();
        let compiled = self
            .get(Kind::RectOver, WARM_FORMAT)
            .and_then(|_| self.get(Kind::CoverOver, WARM_FORMAT))
            .and_then(|_| self.get(Kind::Composite, WARM_FORMAT))
            .and_then(|_| self.get(Kind::Blit, WARM_FORMAT))
            .and_then(|_| self.warm_presenting_lanes(present_format));
        guard.finish(match compiled {
            Ok(()) => WarmUp::Warm(started.elapsed()),
            Err(reason) => WarmUp::Refused(reason),
        });
    }

    /// [`PAGE_KINDS`], one at a time, stopping between two if the device is going.
    ///
    /// A refusal is not this thread's to report: [`PipelineStore::get`] keeps it (ADR 1929), and
    /// the first frame that needs the kind is refused by it in the same words, as it would have
    /// been by its own compile.
    fn warm_page_kinds(&self) {
        for (kind, format) in PAGE_KINDS {
            if !self.still_wanted() {
                return;
            }
            let _kept_by_the_store = self.get(kind, format);
        }
    }

    /// Whether the device that asked for the work after its first frame is still here.
    fn still_wanted(&self) -> bool {
        *self.lane_cue_state() != LaneCue::Released
    }

    /// The second set: what a device built for a surface compiles in the surface's own
    /// negotiated format. Nothing at all for a headless device.
    fn warm_presenting_lanes(
        &self,
        present_format: Option<wgpu::TextureFormat>,
    ) -> Result<(), PipelineProblem> {
        let Some(format) = present_format else {
            return Ok(());
        };
        if format != WARM_FORMAT {
            self.get(Kind::RectOver, format)?;
            self.get(Kind::CoverOver, format)?;
            self.get(Kind::Blit, format)?;
        }
        self.get(Kind::Present, format)?;
        Ok(())
    }

    /// The warm-up's state, under its own lock — never the store's, which the warm-up thread
    /// holds while it parses the modules (see `PipelineStore::warm_up`'s field).
    fn warm_state(&self) -> std::sync::MutexGuard<'_, WarmUp> {
        // Poisoned only by a panic while the state was being written, and the write is one
        // assignment, so the value is whole either way.
        self.warm_up
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Where the background warm-up has got to.
    pub(crate) fn warm_up(&self) -> WarmUp {
        self.warm_state().clone()
    }

    /// How long the warm set took to compile, once it has.
    pub(crate) fn warm_duration(&self) -> Option<Duration> {
        match *self.warm_state() {
            WarmUp::Warm(duration) => Some(duration),
            _ => None,
        }
    }

    /// Tells a waiting warm-up that the device has completed a frame. Called at the end of every
    /// completed frame, so after the first it is one lock and one comparison.
    pub(crate) fn a_frame_was_completed(&self) {
        self.cue_the_lane(LaneCue::FrameCompleted);
    }

    /// Tells the warm-up that the device is going, so that the device's join of its warm-up
    /// thread waits neither for a frame that will never come nor for the compiles after the one
    /// in flight (ADR 0018).
    pub(crate) fn release_the_lane_warm_up(&self) {
        self.cue_the_lane(LaneCue::Released);
    }

    /// A frame's cue counts once, while the warm-up waits; the device going counts after a frame
    /// too, because the work after the frame checks it between compiles. A device that asked for
    /// nothing after its first frame is told nothing, so its frames pay a lock and a comparison
    /// and no wake.
    fn cue_the_lane(&self, cue: LaneCue) {
        let mut state = self.lane_cue_state();
        if matches!(
            (*state, cue),
            (LaneCue::Waiting, _) | (LaneCue::FrameCompleted, LaneCue::Released)
        ) {
            *state = cue;
            self.lane_cued.notify_all();
        }
    }

    /// Block the warm-up thread until the device completes a frame or goes, and say which.
    fn wait_for_the_lane_cue(&self) -> LaneCue {
        let mut state = self.lane_cue_state();
        while *state == LaneCue::Waiting {
            state = self
                .lane_cued
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        *state
    }

    /// The cue, under its own lock. Poisoned only by a panic while it was being written, and
    /// the write is one assignment, so the value is whole either way.
    fn lane_cue_state(&self) -> std::sync::MutexGuard<'_, LaneCue> {
        self.lane_cue
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Block until the warm-up reports what became of it, and say what that was.
    /// Measurement support: startup numbers need a defined "fully warm" moment to be
    /// comparable.
    ///
    /// Returns for every outcome, including a warm-up that panicked
    /// ([`WarmUp::Abandoned`]) — see [`WarmUpGuard`].
    pub(crate) fn wait_until_warm(&self) -> WarmUp {
        let mut state = self.warm_state();
        while matches!(*state, WarmUp::Running) {
            state = self
                .warmed
                .wait(state)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
        state.clone()
    }
}
