//! The render thread: spawned by the first job, and its one loop over what it is asked and what it
//! does while nothing is.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use pdf_render::Interrupt;
use raster_gpu::wgpu;
use render_raster::QuorraWindowRenderer;

use super::as_read::sent_read;
use super::device::{build_whole, draw, next_step_lane, prepare};
use super::lanes::RefusedLanes;
use super::retained::{Turn, retain_one};
use super::sharp::{SHARP_STALL_BUDGET, draw_sharp, sharp_pass_affordable, sharp_pass_cost};
use super::{Finished, Job, Known, Link, same_pages};

/// What the render thread does between jobs, as the window configured it.
#[derive(Debug)]
pub(super) struct Idle {
    /// How many whole pages it retains a low-resolution picture of.
    pub(super) proxy_pages: usize,
    /// `--supersample`'s factor.
    pub(super) supersample: u32,
    /// `--coverage`'s choice.
    pub(super) coverage: crate::lane::CoverageChoice,
    /// Where it leaves the flag that takes a whole page drawn on the processor back
    /// ([`Window::idle_interrupt`]).
    ///
    /// [`Window::idle_interrupt`]: super::Window::idle_interrupt
    pub(super) interrupt: Arc<std::sync::Mutex<Option<Interrupt>>>,
    /// Set by [`Link`]'s drop when the window closes: no job is begun after it, and every flag left
    /// after it is raised as it is left (review 2479, K08; ADR 8287).
    pub(super) closing: Arc<AtomicBool>,
}

/// Leaves the flag that takes a processor draw back where the window can raise it, and raises it at
/// once where the window has already begun to close.
///
/// **Under the slot's lock, so that a close cannot fall between the two** (review 2479, K08; ADR 8287):
/// [`Link`]'s drop sets `closing` before it takes this lock, so either the flag was here when it
/// looked, and it raised it, or the flag arrives after it let go, and `closing` is already set.
pub(super) fn leave(
    slot: &std::sync::Mutex<Option<Interrupt>>,
    interrupt: &Interrupt,
    closing: &AtomicBool,
) {
    let mut held = slot
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *held = Some(interrupt.clone());
    if closing.load(Ordering::Acquire) {
        interrupt.raise();
    }
}

/// Starts the render thread around a renderer, and hands back the channels to it.
///
/// # Errors
///
/// The machine's refusal of the thread, as a sentence for the window to say (review 2479, K09; ADR 8288):
/// the renderer went into the closure that never ran, so the window has no device from then on.
pub(super) fn spawn(
    renderer: QuorraWindowRenderer,
    idle: Idle,
    waker: Option<crate::Wake>,
) -> Result<Link, String> {
    spawn_with(renderer, idle, waker, |body| {
        std::thread::Builder::new()
            .name("page renderer".to_owned())
            .spawn(body)
    })
}

/// [`spawn`], with the thread started by `start` — the seam a test refuses the spawn through.
///
/// # Errors
///
/// As [`spawn`].
pub(super) fn spawn_with(
    renderer: QuorraWindowRenderer,
    idle: Idle,
    waker: Option<crate::Wake>,
    start: impl FnOnce(
        Box<dyn FnOnce() + Send + 'static>,
    ) -> std::io::Result<std::thread::JoinHandle<()>>,
) -> Result<Link, String> {
    // Both ends this function keeps are inside the device's lifetime section (ADR 4313): a job
    // still queued when the thread stops early carries a pair to reuse, and the thread's
    // closure releases what it captured after the renderer, which is after the device.
    let (jobs, incoming) = channel::<Job>();
    let incoming = renderer.in_section(incoming);
    let (outgoing, done) = channel::<Finished>();
    let (outgoing, done) = (renderer.in_section(outgoing), renderer.in_section(done));
    let drawing = Arc::new(std::sync::Mutex::new(None));
    let (idle_slot, closing) = (Arc::clone(&idle.interrupt), Arc::clone(&idle.closing));
    let frame_slot = Arc::clone(&drawing);
    // **A spawn this machine refuses is said, not swallowed** (review 2479, K09; ADR 8288): the window
    // would otherwise ask for frames nobody answers on every tick and draw nothing on either lane
    // with nothing said, which is principle 1's silent failure. `read_back` names the same
    // refusal in the same words.
    let thread = start(Box::new(move || {
        draw_until_told_to_stop(
            renderer,
            &idle,
            &frame_slot,
            waker.as_ref(),
            &incoming,
            &outgoing,
        );
    }))
    .map_err(|refused| {
        format!("this computer would not start another thread to draw the pages with: {refused}")
    })?;
    Ok(Link {
        jobs,
        done,
        thread: Some(thread),
        drawing,
        idle: idle_slot,
        closing,
    })
}

/// The render thread's whole life: draw what is asked for, send it back, and draw a whole page at
/// a fraction of the size while nothing else is asked of it.
///
/// Ends when the event thread drops its sender, which is when the window is closing.
///
/// **The order is the whole of `CLAUDE.md`'s startup rule here.** A job always wins: the channel
/// is asked first, a proxy is drawn only when it is empty, and one page is drawn per idle turn so
/// that a view change arriving mid-way waits for one low-resolution frame rather than for a set of
/// them. Nothing about this runs before the first job, because the thread does not exist until
/// there is one.
#[expect(
    clippy::too_many_lines,
    reason = "the render thread's one loop, its kinds of work in the order they win: a look, a \
              frame, the sharp pass, a retained page, the idle build. Each kind's work is a \
              function already; what is left here is the order, which reads best in one place"
)]
fn draw_until_told_to_stop(
    mut renderer: QuorraWindowRenderer,
    idle: &Idle,
    drawing: &std::sync::Mutex<Option<Interrupt>>,
    waker: Option<&crate::Wake>,
    jobs: &Receiver<Job>,
    done: &Sender<Finished>,
) {
    use std::sync::mpsc::TryRecvError;

    let (supersample, coverage) = (idle.supersample, idle.coverage);
    let mut proxies: crate::stale::Proxies<Arc<wgpu::Texture>> =
        crate::stale::Proxies::new(idle.proxy_pages);
    // What the last frame drew, which is the only set of pages this thread has display lists for.
    let mut showing: Vec<crate::stale::Placed> = Vec::new();
    // The window size the last frame was drawn for — what the sharp pass doubles.
    let mut shown_size = (0_u32, 0_u32);
    // Whether the view on hand has had its sharp pass. True after one attempt either way:
    // a refusal (a device limit, most likely) must not spin, exactly as `draw_whole_page`'s
    // silence must not — the next view change resets it.
    let mut sharpened = false;
    // What the last frame this thread had to *build* cost — [`sharp_pass_affordable`]'s
    // prediction. A replay says what a replay costs and nothing about what a 4× render
    // will, which is the same reading the event thread makes for rule 5's prediction
    // (`quorra::surface`'s `adopt`, ADR 0384).
    let mut last_built: Option<Duration> = None;
    // The pages whose whole-page picture the device would not draw, which are not asked for again
    // (ADR 1821). `draw_whole_page`'s silence stays: a proxy is a picture nobody asked for. What
    // changes is that its refusal stops being paid once per frame — on a page the device refuses
    // that was the scene built and priced again after every frame, in front of the next one.
    let mut no_proxy: Vec<crate::stale::Picture> = Vec::new();
    // The pages whose last frame the processor drew — refused by the device, or predicted cheaper
    // there (ADR 1831). Their whole-page picture is the processor's too: the device would refuse
    // it or take as long over it as over the frame, and a device draw cannot be taken back when
    // the next job arrives, where the processor's can.
    let mut on_the_processor: Vec<crate::stale::Picture> = Vec::new();
    // The coverage lanes the adapter refused, learned from the frames and from the retained
    // layer's own ask, so that a retained picture of a refused lane is not asked of the device
    // either (ADR 1984), nor a frame of one asked before the window was told (ADR 2000).
    let mut refused_lanes = RefusedLanes::default();
    // What building the device's scene of the pages on hand is predicted to cost, where the last
    // frame was the processor's and the window asked for the build ([`Job::build_ahead`]).
    let mut build_ahead: Option<Duration> = None;
    // What the device's last frame cost, where its walk culled a line and so kept nothing for the
    // next view of these pages — how long the view must be still before the idle build (ADR 2134)
    // — and the lane the step from it will take.
    let mut whole_due: Option<(Duration, raster_gpu::Coverage)> = None;
    // The texture the idle build draws into, for the window's size; nobody presents it.
    let mut whole_target: Option<(u32, u32, wgpu::Texture)> = None;
    let mut waiting: Option<Job> = None;
    loop {
        // A window that has begun to close wants nothing begun for it: a job still queued is of a
        // view nobody will see (review 2479, K08; ADR 8287).
        if idle.closing.load(Ordering::Acquire) {
            return;
        }
        let job = match waiting.take() {
            Some(job) => Some(job),
            None => match jobs.try_recv() {
                Ok(job) => Some(job),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => return,
            },
        };
        if let Some(mut job) = job {
            if let Some(look) = job.look.take() {
                if !sent_read(&mut renderer, (job.width, job.height), &look, (done, waker)) {
                    return;
                }
                continue;
            }
            // A job of the same pages at the same size — a chrome-only change, a selection,
            // the find bar — leaves the sharp picture true, so it is not paid for again.
            if !(same_pages(&showing, &job.pages) && shown_size == (job.width, job.height)) {
                sharpened = false;
            }
            showing.clone_from(&job.pages);
            shown_size = (job.width, job.height);
            // **A lane this thread heard refused answers a job the window asked before it was
            // told** (ADR 2000): the retained layer's ask can hear the refusal while the job is on
            // its way, and the device would be asked the lane again for nothing. Only a job the
            // device would have been asked for: one predicted the processor's, or finished from the
            // page drawn while it was read, is drawn as it was asked.
            if job.known_refusal.is_none()
                && job.cheaper.is_none()
                && job.ahead.is_none()
                && let Some((said, of)) = refused_lanes.said(&job.pages, job.coverage)
            {
                job.known_refusal = Some(Known {
                    said: said.to_owned(),
                    of,
                });
            }
            let asked_ahead = job.build_ahead.take();
            let drawn_lane = job.coverage;
            leave(drawing, &job.interrupt, &idle.closing);
            let finished = draw(&mut renderer, job, done, waker);
            if let Ok(mut held) = drawing.lock() {
                *held = None;
            }
            if let Some(said) = finished.fell_back.as_deref() {
                refused_lanes.learn(finished.known.or(finished.refused_now), said);
            }
            // Only after a frame the processor drew and the device was not asked: a refusal is the
            // device's answer for these pages, and a frame taken back is of a view nobody wants.
            build_ahead = asked_ahead.filter(|_| {
                finished.on_the_processor()
                    && finished.fell_back.is_none()
                    && !finished.abandoned
                    && finished.refused.is_none()
            });
            // Only after a frame the device built: a replay or a frame that kept the lines of the
            // view before leaves the next view nothing to gain, and raster says which.
            whole_due =
                (finished.device_drew.is_some() && renderer.page_wants_whole_walk()).then(|| {
                    (
                        finished.cost.device,
                        next_step_lane(&renderer, coverage, drawn_lane),
                    )
                });
            // Where the frame was sent, not whether it began: a frame taken back before the
            // processor started was still the processor's, and its page's picture is too.
            let drawn_there = finished.on_the_processor();
            for placed in &finished.pages {
                on_the_processor.retain(|picture| *picture != placed.of);
                if drawn_there {
                    on_the_processor.push(placed.of);
                }
            }
            // **A view the device refused is not sharpened by it** (ADR 1821): the pass is the
            // same view at four times the pixels, which raster prices higher rather than lower,
            // so asking would build and price a scene to hear the answer this frame already gave.
            // Nor one the processor drew because it was the faster lane (ADR 1831): the device
            // was predicted to take seconds over the view at one times the pixels.
            let processor_frame = finished.on_the_processor();
            if processor_frame {
                sharpened = true;
            }
            if let Some(built) = finished.built() {
                last_built = Some(built);
            }
            // A send that fails is an event thread that has gone, and there is nobody left to draw
            // for. The loop would end at the next `recv` anyway; leaving now saves a frame nobody
            // would see.
            if done.send(Finished::Frame(Box::new(finished))).is_err() {
                return;
            }
            // Woken, as for the sharp pass, a look and a scene, so that the window takes the frame
            // when it lands rather than at whatever wakes the loop next (ADR 1926).
            if let Some(waker) = waker {
                waker.wake();
            }
            continue;
        }
        // The sharp pass goes before the proxies: it is what the person is looking at now,
        // where a proxy is for a view change that has not happened yet. Declined without a
        // word where the prediction says the machine cannot afford it — `draw_sharp`'s own
        // silence rule: this is a picture nobody asked for, and what a decline costs is a
        // seam drawn at full width rather than half (ADR 0699), not a wrong pixel. The flag
        // is set either way, so a declined view is not re-asked until the view changes.
        if supersample >= 2 && !sharpened && !showing.is_empty() {
            // **The view has to have been still for as long as the pass will take before the
            // pass may begin** (ADR 1289). It cannot be taken back once begun, so a view change
            // arriving during it waits for all of it, and on the owner's 890M the worst page's
            // pass costs what a zoom step does (57–63 ms against 55–62): begun the moment the
            // thread is idle, it puts a whole step in front of every step of a gesture, and the
            // window shows a stand-in from the first notch to the last. Waiting out the pass's
            // own predicted length first is the rent-or-buy bound: a view change is delayed by
            // the pass only after the person has already been still for at least as long as the
            // delay, and never by a pass begun in a pause shorter than itself.
            if let Some(stillness) =
                sharp_pass_cost(last_built).filter(|pass| *pass <= SHARP_STALL_BUDGET)
            {
                match jobs.recv_timeout(stillness) {
                    Ok(job) => {
                        waiting = Some(job);
                        continue;
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            sharpened = true;
            if sharp_pass_affordable(last_built)
                && let Some(sharp) = draw_sharp(&mut renderer, &showing, shown_size, coverage)
            {
                if done.send(Finished::Sharp(Box::new(sharp))).is_err() {
                    return;
                }
                // The loop this picture is for may be at rest — a settled view is exactly
                // when it is — so it is woken. A send to a loop that has exited is nothing.
                if let Some(waker) = waker {
                    waker.wake();
                }
                continue;
            }
        }
        // **The device's scene of the pages on hand, built while nobody waits** (ADR 1898), before
        // the retained pages: it is what the person's next view of these pages is drawn from,
        // where a retained page stands in for a view nobody has asked for. It cannot be taken back
        // once begun, so it waits out its own predicted length first — the sharp pass's
        // rent-or-buy bound (ADR 1289) — and a job arriving in that time is drawn instead.
        if let Some(stillness) = build_ahead.take() {
            match jobs.recv_timeout(stillness) {
                Ok(job) => {
                    waiting = Some(job);
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }
            if let Some(prepared) = prepare(&mut renderer, &showing, shown_size) {
                if done.send(Finished::Scene(Box::new(prepared))).is_err() {
                    return;
                }
                // Woken so that the window's record of what the device holds is true before the
                // next view is priced, rather than at whatever input comes next.
                if let Some(waker) = waker {
                    waker.wake();
                }
            }
            continue;
        }
        match retain_one(
            &mut renderer,
            (&showing, &on_the_processor),
            (&mut proxies, &mut no_proxy, &mut refused_lanes),
            idle,
            jobs,
            done,
        ) {
            Turn::Drew => continue,
            Turn::Job(job) => {
                waiting = Some(*job);
                continue;
            }
            Turn::Stop => return,
            Turn::Nothing => {}
        }
        // **The idle build, last** (ADR 2134): a window opened zoomed culled the lines its first
        // frame did not show, so every step from it would walk them all again; the page walked once
        // more at the view it was left at, culling none, while nobody waits, is what the next step
        // keeps its lines from (ADR 2056). Last because every picture above stands in for a view
        // the person may ask for next and costs less than this does. It cannot be taken back once
        // begun, so it waits out the frame it repeats first, the sharp pass's rent-or-buy bound
        // (ADR 1289), and a job arriving in that time is drawn instead. Never before the first
        // frame: only a frame the device drew asks for it.
        if let Some((stillness, lane)) = whole_due.take() {
            match jobs.recv_timeout(stillness) {
                Ok(job) => {
                    waiting = Some(job);
                    continue;
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }
            build_whole(
                &mut renderer,
                (&showing, lane),
                shown_size,
                &mut whole_target,
            );
            continue;
        }
        match jobs.recv() {
            Ok(job) => waiting = Some(job),
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    use pdf_render::{
        BlendMode, Clip, Color, Command, DisplayList, FillRule, Interrupt, LineCap, LineJoin,
        Paint, Path, PathCommand, Point, Size, Stroke, TargetSpec, Transform,
    };
    use render_raster::QuorraWindowRenderer;

    use super::super::{Finished, Job};
    use super::{Idle, spawn};
    use crate::stale::{Depicts, Picture, Placed};

    /// The window every frame is drawn into.
    const WINDOW: (u32, u32) = (200, 150);

    /// The window's middle, in its own pixels.
    const WINDOW_MIDDLE: (f32, f32) = (100.0, 75.0);

    /// The page, at one device pixel per user unit at scale one.
    const PAGE: Size = Size {
        width: 400.0,
        height: 300.0,
    };

    fn closed(points: &[(f32, f32)]) -> Path {
        let mut path = Path::new();
        for (at, (x, y)) in points.iter().enumerate() {
            let point = Point::new(*x, *y);
            path.push(if at == 0 {
                PathCommand::MoveTo(point)
            } else {
                PathCommand::LineTo(point)
            });
        }
        path.push(PathCommand::Close);
        path
    }

    /// Segments over the whole page, and one fill under a triangle's clip, a residue no record
    /// replays, so that a step walks the page rather than its records (ADR 0087).
    fn lines() -> Arc<DisplayList> {
        let mut list = DisplayList::new(PAGE);
        let clip = list
            .add_clip(Clip {
                path: closed(&[(150.0, 100.0), (260.0, 120.0), (190.0, 210.0)]),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .ok();
        list.push(Command::Fill {
            path: Arc::new(closed(&[
                (140.0, 90.0),
                (270.0, 90.0),
                (270.0, 220.0),
                (140.0, 220.0),
            ])),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(Color::rgb(0.9, 0.6, 0.2)),
            clip,
            mask: None,
            blend: BlendMode::Normal,
        });
        for row in 0..12_u8 {
            for column in 0..4_u8 {
                let (x, y) = (
                    10.0 + 98.0 * f32::from(column),
                    12.0 + 24.0 * f32::from(row),
                );
                let mut path = Path::new();
                path.push(PathCommand::MoveTo(Point::new(x, y)));
                path.push(PathCommand::LineTo(Point::new(x + 80.0, y + 2.0)));
                list.push(Command::Stroke {
                    path: Arc::new(path),
                    transform: Transform::IDENTITY,
                    stroke: Stroke {
                        width: 0.5,
                        adjust: false,
                        cap: LineCap::Butt,
                        join: LineJoin::Miter,
                        miter_limit: 10.0,
                        dash_array: Vec::new(),
                        dash_phase: 0.0,
                    },
                    paint: Paint::Solid(Color::rgb(0.1, 0.1, 0.3)),
                    clip: None,
                    mask: None,
                    blend: BlendMode::Normal,
                });
            }
        }
        Arc::new(list)
    }

    /// The page at `zoom` in the window, its middle on the window's.
    fn placed(list: &Arc<DisplayList>, zoom: f32) -> Placed {
        let (width, height) = WINDOW;
        let transform = Transform::scale(zoom, -zoom)
            .then(Transform::translate(0.0, PAGE.height * zoom))
            .then(Transform::translate(
                WINDOW_MIDDLE.0 - PAGE.width * zoom * 0.5,
                WINDOW_MIDDLE.1 - PAGE.height * zoom * 0.5,
            ));
        Placed {
            of: Picture::new(viewer_core::DocumentId(1), 0, 0),
            list: Arc::clone(list),
            target: TargetSpec {
                width,
                height,
                transform,
            },
            depicts: Depicts::Page,
        }
    }

    fn job(page: Placed) -> Job {
        Job {
            width: WINDOW.0,
            height: WINDOW.1,
            pages: vec![page],
            overlays: Vec::new(),
            coverage: raster_gpu::Coverage::Compute,
            reuse: None,
            known_refusal: None,
            cheaper: None,
            interrupt: Interrupt::new(),
            on_the_processor: Arc::new(AtomicBool::new(false)),
            ahead: None,
            look: None,
            build_ahead: None,
        }
    }

    /// **A close during a processor frame returns without waiting for the frame** (review 2479,
    /// K08; ADR 8287; ADR 1821: the processor's half is the half that can be taken back).
    ///
    /// The frame is twenty thousand fills of the whole of a 2000×1500 window, drawn on the
    /// processor because the job carries the lane's refusal: 6.0 × 10¹⁰ composited pixels, under
    /// the processor's bound of 2³⁶ for one draw, which is tens of seconds of drawing where the
    /// interrupt is honoured between two commands. The bound is two seconds, which is the device's
    /// teardown at the join and one fill, and nothing of the frame's remainder.
    #[test]
    fn a_close_during_a_processor_frame_returns_without_waiting_for_it() {
        super::super::gpu_lock_hook::install();
        let Ok(renderer) = QuorraWindowRenderer::new_headless() else {
            panic!("no adapter for raster — this test does not skip");
        };
        let idle = Idle {
            proxy_pages: 0,
            supersample: 1,
            coverage: crate::lane::CoverageChoice::Auto,
            interrupt: Arc::default(),
            closing: Arc::default(),
        };
        let link = spawn(renderer, idle, None).expect("this machine starts the render thread");
        let (width, height) = (2000_u32, 1500_u32);
        let mut list = DisplayList::new(PAGE);
        let whole = Arc::new(closed(&[
            (0.0, 0.0),
            (PAGE.width, 0.0),
            (PAGE.width, PAGE.height),
            (0.0, PAGE.height),
        ]));
        for _ in 0..20_000 {
            list.push(Command::Fill {
                path: Arc::clone(&whole),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::rgb(0.2, 0.4, 0.6)),
                clip: None,
                mask: None,
                blend: BlendMode::Multiply,
            });
        }
        let list = Arc::new(list);
        let mut page = placed(&list, 1.0);
        page.target = TargetSpec {
            width,
            height,
            transform: Transform::scale(5.0, -5.0).then(Transform::translate(0.0, 1500.0)),
        };
        let mut asked = job(page);
        (asked.width, asked.height) = (width, height);
        asked.known_refusal = Some(super::super::Known {
            said: "frame refused: remembered".to_owned(),
            of: super::super::Kept::Lane(raster_gpu::Coverage::Compute),
        });
        let drawing = Arc::clone(&asked.on_the_processor);
        assert!(link.jobs.send(asked).is_ok());
        let deadline = std::time::Instant::now() + Duration::from_mins(2);
        while !drawing.load(std::sync::atomic::Ordering::Acquire) {
            assert!(
                std::time::Instant::now() < deadline,
                "the processor never began the frame"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let closed_at = std::time::Instant::now();
        drop(link);
        let took = closed_at.elapsed();
        println!("the close took {took:?}");
        assert!(
            took < Duration::from_secs(2),
            "the close waited for the frame: {took:?}"
        );
    }

    /// **A render thread the machine refuses is said, in a sentence a host can show** (review
    /// 2479, K09; ADR 8288; `CLAUDE.md` principle 1): before, the refusal became `thread: None` and every
    /// later ask was answered by nothing.
    #[test]
    fn a_refused_render_thread_is_said() {
        super::super::gpu_lock_hook::install();
        let Ok(renderer) = QuorraWindowRenderer::new_headless() else {
            panic!("no adapter for raster — this test does not skip");
        };
        let idle = Idle {
            proxy_pages: 0,
            supersample: 1,
            coverage: crate::lane::CoverageChoice::Auto,
            interrupt: Arc::default(),
            closing: Arc::default(),
        };
        let refused = super::spawn_with(renderer, idle, None, |_| {
            Err(std::io::Error::other("no thread to spare"))
        });
        assert_eq!(
            refused.err().as_deref(),
            Some(
                "this computer would not start another thread to draw the pages with: no thread to spare"
            )
        );
    }

    /// **What the window never collected is released inside the device's lifetime section**
    /// (2479-K01, ADR 4313): the device goes with the render thread at the join, and the
    /// channel's textures are released before the section ends rather than after it.
    ///
    /// The test waits for the first wake only. The thread sends nothing that wakes the window
    /// before the job's frame (or a look at it, `Finished::Partial`), and each of those carries a
    /// pair, so whatever has landed by then holds textures in the channel. The sharp pass is idle
    /// work that a prediction may decline under load, so the test does not wait for it; where it
    /// has landed by the drop, its texture is in the channel too and is held to the same rule.
    #[test]
    fn what_the_window_never_collected_is_released_inside_the_section() {
        super::super::gpu_lock_hook::install();
        let Ok(renderer) = QuorraWindowRenderer::new_headless() else {
            panic!("no adapter for raster — this test does not skip");
        };
        let device = renderer.video_sink().device().clone();
        let idle = Idle {
            proxy_pages: 0,
            supersample: 2,
            coverage: crate::lane::CoverageChoice::Auto,
            interrupt: Arc::default(),
            closing: Arc::default(),
        };
        let (wake, woken) = std::sync::mpsc::channel();
        let waker = crate::Wake::new(move || {
            // A test that stopped listening has its answer already.
            let _ = wake.send(());
        });
        let link =
            spawn(renderer, idle, Some(waker)).expect("this machine starts the render thread");
        let list = lines();
        assert!(link.jobs.send(job(placed(&list, 1.0))).is_ok());
        assert!(
            woken.recv_timeout(Duration::from_mins(5)).is_ok(),
            "the job's frame never landed"
        );
        super::super::gpu_lock_hook::watch(device.clone());
        drop(link);
        let at_end = super::super::gpu_lock_hook::at_lifetime_end()
            .expect("the device's lifetime section ended with the render thread");
        assert_eq!(
            at_end,
            super::super::gpu_lock_hook::held(&device),
            "device memory was freed after the device's lifetime section ended"
        );
    }

    /// **The first frame after a rest replays** (ADR 10140): the thread draws the page small, and
    /// the view at twice its size where the machine affords it, while nobody waits; and the frame
    /// that ends the rest is of a page neither of them touched.
    #[test]
    fn the_frame_after_a_rest_replays_the_page() {
        super::super::gpu_lock_hook::install();
        let Ok(renderer) = QuorraWindowRenderer::new_headless() else {
            panic!("no adapter for raster — this test does not skip");
        };
        let idle = Idle {
            proxy_pages: 4,
            supersample: 2,
            coverage: crate::lane::CoverageChoice::Fixed(raster_gpu::Coverage::Compute),
            interrupt: Arc::default(),
            closing: Arc::default(),
        };
        let link = spawn(renderer, idle, None).expect("this machine starts the render thread");
        let list = lines();
        let next = || match link.done.recv_timeout(Duration::from_mins(2)) {
            Ok(finished) => finished,
            Err(error) => panic!("nothing came back: {error}"),
        };
        assert!(link.jobs.send(job(placed(&list, 1.0))).is_ok());
        // The page small is the idle turn's last picture: the sharp pass goes before it.
        let mut drawn = false;
        loop {
            match next() {
                Finished::Frame(first) => drawn = first.device_drew.is_some(),
                Finished::Page(_) => break,
                _ => {}
            }
        }
        assert!(drawn, "the device drew the first frame");
        assert!(link.jobs.send(job(placed(&list, 1.0))).is_ok());
        let after = loop {
            if let Finished::Frame(after) = next() {
                break after;
            }
        };
        assert_eq!(
            after.cost.encode_source,
            Some(raster_gpu::EncodeSource::Replayed),
            "the page did not change while nobody waited"
        );
    }

    /// **A window opened zoomed steps without sending its lines once the view has been still**
    /// (ADR 2134): its first frame sends the window's lines, the render thread builds the page
    /// whole while nobody waits, and the step after it sends none of the line stream — where a step
    /// asked before the view had been still for as long as the frame took sends them again.
    #[test]
    fn a_window_opened_zoomed_steps_without_its_lines_after_the_idle_build() {
        for still in [false, true] {
            super::super::gpu_lock_hook::install();
            let Ok(renderer) = QuorraWindowRenderer::new_headless() else {
                panic!("no adapter for raster — this test does not skip");
            };
            let idle = Idle {
                proxy_pages: 0,
                supersample: 1,
                coverage: crate::lane::CoverageChoice::Fixed(raster_gpu::Coverage::Compute),
                interrupt: Arc::default(),
                closing: Arc::default(),
            };
            let link = spawn(renderer, idle, None).expect("this machine starts the render thread");
            let list = lines();
            let frame = |zoom: f32| {
                assert!(link.jobs.send(job(placed(&list, zoom))).is_ok());
                loop {
                    match link.done.recv_timeout(Duration::from_mins(2)) {
                        Ok(Finished::Frame(done)) => return done,
                        Ok(_) => {}
                        Err(error) => panic!("no frame came back: {error}"),
                    }
                }
            };
            let first = frame(2.4);
            assert!(
                first.device_drew.is_some(),
                "the device drew the first frame"
            );
            assert!(
                first.cost.commands_culled > 0,
                "the window culls the page's lines"
            );
            assert!(first.cost.streams.line_instances > 0);
            if still {
                // Longer than the frame the build waits out, and than the build itself.
                std::thread::sleep(first.cost.device.saturating_mul(4) + Duration::from_secs(1));
            }
            let stepped = frame(3.0);
            assert!(stepped.device_drew.is_some(), "the device drew the step");
            assert_eq!(
                stepped.cost.streams.line_instances == 0,
                still,
                "the step sends no line byte only after the idle build"
            );
        }
    }
}
