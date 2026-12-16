//! What the store and its warm-up promise, asked through them rather than of them.
//!
//! Two properties, and both are about a refusal rather than a picture: **a pipeline this
//! adapter cannot build is an `Err` that names it** (brief section 5, ADR 0042), and **a warm-up
//! that ends always says so**, including by panicking — the defect that used to hang the whole
//! suite on a `Condvar` with no notifier left alive, which is why every wait here is
//! bounded and runs on a thread of its own.
//!
//! One file for both halves of a module that is two files, deliberately: `--list` names a
//! test by its module path, so dividing these along the source's seam would rename every
//! one of them, and a rename is a change to the gate rather than to what is gated. It is
//! worth doing as its own round, with the renames as the only visible change.
#![allow(clippy::expect_used, clippy::panic)] // test-file policy: a fixture that cannot run must fail loudly

use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use raster_scene::{Affine, BlendMode, Color, ImageFilter, ImageSpec, Point, Rect, SceneBuilder};

use super::warm::{AfterFirstFrame, PAGE_KINDS, WarmUpGuard};
use super::{Kind, PipelineStore, WARM_FORMAT};
use crate::device::Device;
use crate::error::{PipelineProblem, RenderError};
use crate::startup::{Options, WarmUp};
use crate::target::Target;
use crate::viewport::Viewport;

/// The software adapter, as everywhere in this crate's tests.
fn device() -> Device {
    Device::headless(&Options {
        adapter: Some("llvmpipe".into()),
        ..Options::default()
    })
    .expect("llvmpipe is present wherever this suite runs")
}

/// **How long a wait is allowed to be before it counts as never ending.** Every
/// test here that could hang runs its wait on a thread and gives up after this, so
/// a regression fails the suite instead of wedging it — which is the trap the
/// defect these tests guard against actually sprang.
const PATIENCE: Duration = Duration::from_secs(30);

/// Call `wait` on a thread and insist it returns. Panics with `what` if it does
/// not, leaving the waiting thread behind: it is blocked on a `Condvar` and holds
/// nothing, so the process still exits.
fn within_patience<T: Send + 'static>(what: &str, wait: impl FnOnce() -> T + Send + 'static) {
    let (done, waited) = mpsc::channel();
    thread::spawn(move || {
        drop(wait());
        let _ = done.send(());
    });
    assert!(
        waited.recv_timeout(PATIENCE).is_ok(),
        "{what} did not return within {PATIENCE:?}"
    );
}

/// The defect ADR 0042 closes, stated as the property that failed: a warm-up that
/// ends by panicking must still release everything waiting on it. Before the guard,
/// this test hung — which is the whole reason the wait is bounded.
#[test]
fn a_warm_up_that_panics_still_releases_its_waiters() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let panicking = {
        let store = Arc::clone(&store);
        thread::spawn(move || {
            let _guard = WarmUpGuard::new(&store);
            panic!("a driver error wgpu reports by panicking rather than by an error scope");
        })
    };
    assert!(panicking.join().is_err(), "the thread panicked as staged");
    within_patience("wait_until_warm after a panicking warm-up", {
        let store = Arc::clone(&store);
        move || store.wait_until_warm()
    });
    assert_eq!(store.warm_up(), WarmUp::Abandoned);
    assert!(store.warm_duration().is_none());
}

/// A store whose warm-up has not run yet keeps `wait_until_warm` waiting — the
/// other half of the property above, so that "it returns" is not passing by
/// returning always.
#[test]
fn a_running_warm_up_is_reported_as_running() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    assert_eq!(store.warm_up(), WarmUp::Running);
}

/// Asking where the warm-up has got to does not wait for the store's table: with that lock
/// held here, both readers still answer, and answer `Running` (the caller's ADR 1558, where a
/// host's read of `Device::startup` at launch waited 4.1 to 4.3 ms on RADV for the warm set).
#[test]
fn the_warm_up_is_read_while_the_store_is_held() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let compiling = store.table();
    within_patience("warm_up and warm_duration while the store is held", {
        let store = Arc::clone(&store);
        move || {
            assert_eq!(store.warm_up(), WarmUp::Running);
            assert!(store.warm_duration().is_none());
        }
    });
    drop(compiling);
}

/// A pipeline this adapter cannot build is an `Err` naming it, not a panic on
/// whichever thread asked (brief section 5: refused, never survived).
///
/// `Rgba8Snorm` is the instrument: WebGPU gives it no `RENDER_ATTACHMENT` usage, so
/// a colour target in that format is a validation error every backend agrees on,
/// reached without shipping a shader that does not parse.
#[test]
fn a_pipeline_the_adapter_refuses_is_an_error_and_not_a_panic() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let refused = store.get(Kind::Blit, wgpu::TextureFormat::Rgba8Snorm);
    match refused {
        Err(PipelineProblem::Pipeline {
            pipeline, format, ..
        }) => {
            assert_eq!(pipeline, "raster blit");
            assert_eq!(format, wgpu::TextureFormat::Rgba8Snorm);
        }
        other => panic!("expected a named pipeline refusal, got {other:?}"),
    }
    // Nothing was cached for the format that failed, and the store still works:
    // one refused format must not take the device with it.
    store
        .get(Kind::Blit, WARM_FORMAT)
        .expect("the blit pipeline builds for the format the frame actually uses");
}

/// A device made for a surface warms the presenting lanes in the surface's own
/// format (ADR 0043), so its first frame does not compile them inside itself —
/// asserted at the store, because this account has no window to present to.
/// `Composite` deliberately stays out of the second set: a composite's target is
/// always an internal accumulator (ADR 0038's hand-off), so warming it for the
/// surface's format would compile a pipeline no frame can reach.
#[test]
fn the_warm_set_includes_the_present_format_when_given_one() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let present = wgpu::TextureFormat::Bgra8Unorm;
    store.warm_up_now(Some(present));
    assert!(matches!(store.warm_up(), WarmUp::Warm(_)));
    for kind in [Kind::RectOver, Kind::CoverOver, Kind::Blit, Kind::Present] {
        assert!(
            store.is_compiled(kind, present),
            "{kind:?} missing for the present format"
        );
    }
    assert!(
        !store.is_compiled(Kind::Composite, present),
        "a composite never targets the surface, so warming it there is waste"
    );
    assert!(
        !store.is_compiled(Kind::Present, WARM_FORMAT),
        "a presenter draws onto the surface and onto nothing else"
    );
}

/// [`Kind::Present`] is the one member of the second set that is compiled even when
/// the surface negotiated [`WARM_FORMAT`] itself — the other three are already
/// built, and this one has no first set to be in (ADR 0056). This is what makes
/// `Device::detach_presenter` a move rather than a compile: the pipeline a presenter
/// needs exists before it is asked for, built by the thread nobody blocks on.
#[test]
fn the_presenting_pass_is_warmed_for_the_surfaces_format_whatever_it_is() {
    let device = device();
    let (gpu, _) = device.wgpu();
    for present in [WARM_FORMAT, wgpu::TextureFormat::Bgra8Unorm] {
        let store = PipelineStore::new(gpu.clone());
        store.warm_up_now(Some(present));
        assert!(matches!(store.warm_up(), WarmUp::Warm(_)));
        assert!(
            store.is_compiled(Kind::Present, present),
            "the present pass is missing for {present:?}"
        );
    }
    // And a headless device warms none of it: there is no surface to present to.
    let store = PipelineStore::new(gpu.clone());
    store.warm_up_now(None);
    assert!(
        !store
            .compiled_keys()
            .iter()
            .any(|(kind, _)| *kind == Kind::Present),
        "a headless device has no surface, so the presenting pass is waste"
    );
}

/// The other half of ADR 0043's rule, which the presenter relies on: a pipeline the
/// warm set did not build is built by the first ask, **inline**, and that ask says
/// what it cost — which is how `PresentCost::compiled` can be truthful about a
/// presenter detached before its device was warm.
#[test]
fn a_pipeline_the_warm_set_missed_is_compiled_by_the_first_ask_and_says_so() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let (_, compiled) = store
        .get(Kind::Present, WARM_FORMAT)
        .expect("the present pipeline builds for a format the adapter renders to");
    assert!(
        compiled.is_some(),
        "the ask that compiled a pipeline has to be able to say so"
    );
    let (_, again) = store
        .get(Kind::Present, WARM_FORMAT)
        .expect("and the second ask finds it cached");
    assert!(
        again.is_none(),
        "a cached pipeline costs nothing and must not claim a compile"
    );
}

/// The other half: a headless device (no present format) and a surface whose
/// format is already [`WARM_FORMAT`] compile no second set at all.
#[test]
fn the_warm_set_compiles_one_format_when_no_second_is_needed() {
    let device = device();
    let (gpu, _) = device.wgpu();
    for present in [None, Some(WARM_FORMAT)] {
        let store = PipelineStore::new(gpu.clone());
        store.warm_up_now(present);
        assert!(matches!(store.warm_up(), WarmUp::Warm(_)));
        assert!(
            store
                .compiled_keys()
                .iter()
                .all(|(_, format)| *format == WARM_FORMAT),
            "no pipeline outside {WARM_FORMAT:?} belongs in this warm set"
        );
    }
}

/// The refusal above must reach a caller in the words of the error, not only as a
/// variant — a person reading a log has to be able to attribute it.
#[test]
fn a_refusal_names_the_pipeline_and_the_format() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let Err(reason) = store.get(Kind::Composite, wgpu::TextureFormat::Rgba8Snorm) else {
        panic!("Rgba8Snorm is not a renderable format");
    };
    let message = reason.to_string();
    assert!(message.contains("raster composite"), "{message}");
    assert!(message.contains("Rgba8Snorm"), "{message}");
}

/// A pipeline `create_render_pipeline` refuses takes the frame that needs it with it, by name,
/// and nothing else (ADR 1929): the frame is a [`RenderError`] a window answers by drawing on
/// the processor, the next frame that needs the pipeline is refused in the same words without a
/// second compile, and a frame that does not need it still draws on the device.
///
/// The plant is the image lane built against an entry point its module does not have — a
/// refusal every backend agrees on, as the owner's DX12 compiler refused the lane's real one.
#[test]
fn a_frame_whose_pipeline_will_not_build_is_refused_by_name_and_only_that_frame() {
    let mut device = device();
    device.pipelines().break_pipeline(Kind::ImageOver);
    let image = device
        .upload_image(&ImageSpec {
            width: 2,
            height: 2,
            data: Arc::from(vec![255_u8; 16]),
            layout: raster_scene::SampleLayout::Rgba,
        })
        .expect("a two-by-two image uploads");
    let mut builder = SceneBuilder::new();
    builder
        .image(
            image,
            Affine {
                a: 8.0,
                d: 8.0,
                ..Affine::IDENTITY
            },
            1.0,
            ImageFilter::Auto { interpolate: false },
            None,
            BlendMode::Normal,
            None,
        )
        .expect("an image command is a valid scene");
    let with_image = builder.finish();
    let mut refusal = || match device.render(
        &with_image,
        &Viewport::full(8, 8, Affine::IDENTITY),
        Target::Readback,
    ) {
        Err(RenderError::PipelineUnavailable {
            reason: PipelineProblem::Pipeline {
                pipeline, detail, ..
            },
        }) => (pipeline, detail),
        other => panic!("expected the image lane refused by name, got {other:?}"),
    };
    let first = refusal();
    assert_eq!(first.0, "raster image");
    assert_eq!(
        refusal(),
        first,
        "the second frame hears the first refusal's words"
    );
    assert!(
        device.pipelines().is_refused(Kind::ImageOver, WARM_FORMAT),
        "the refusal is kept, so the second frame compiled nothing"
    );
    let mut builder = SceneBuilder::new();
    builder
        .rect(
            Rect::new(Point { x: 0.0, y: 0.0 }, Point { x: 8.0, y: 8.0 }),
            Affine::IDENTITY,
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            None,
            None,
        )
        .expect("a rectangle is a valid scene");
    device
        .render(
            &builder.finish(),
            &Viewport::full(8, 8, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("a frame with no image does not need the refused pipeline");
}

/// A store asked to warm the compute lane has its four pipelines built by the warm-up thread
/// once a frame is completed, after the warm set has been recorded, so the lane's first frame
/// asks and compiles nothing (the caller's ADR 2354); one not asked leaves them to that frame,
/// which compiles them and says so.
#[test]
fn the_compute_lane_is_compiled_after_a_frame_only_where_asked() {
    let device = device();
    let (gpu, _) = device.wgpu();
    for asked in [true, false] {
        let store = PipelineStore::new(gpu.clone());
        let warming = store
            .spawn_warm_up(
                None,
                AfterFirstFrame {
                    compute_lane: asked,
                    ..AfterFirstFrame::default()
                },
            )
            .expect("this suite can spawn a thread");
        store.a_frame_was_completed();
        warming.join().expect("the warm-up returned");
        assert!(
            matches!(store.warm_up(), WarmUp::Warm(_)),
            "the warm set is recorded whether or not the lane follows it"
        );
        assert_eq!(
            store.compute.get().is_some(),
            asked,
            "the warm-up compiles the compute lane exactly where it was asked to"
        );
        let (kept, compiled) = store.compute_lane();
        assert!(kept.is_ok(), "the four pipelines build on this adapter");
        assert_eq!(
            compiled.is_none(),
            asked,
            "a warmed lane costs its first frame no compile, and an unwarmed one names its own"
        );
    }
}

/// A device that goes before completing a frame releases a warm-up waiting for one, with nothing
/// compiled, so the device's join of its warm-up thread returns (ADR 0018, the caller's ADR 2354);
/// and no wait for the cue begins before the warm set is recorded.
#[test]
fn a_lane_warm_up_released_before_any_frame_compiles_nothing_and_returns() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let warming = store
        .spawn_warm_up(
            None,
            AfterFirstFrame {
                compute_lane: true,
                ..AfterFirstFrame::default()
            },
        )
        .expect("this suite can spawn a thread");
    within_patience("the warm set, while the lane waits for a frame", {
        let store = Arc::clone(&store);
        move || store.wait_until_warm()
    });
    assert!(
        store.compute.get().is_none(),
        "the lane does not compile before a frame is completed"
    );
    store.release_the_lane_warm_up();
    let (joined, returned) = mpsc::channel();
    thread::spawn(move || {
        let _ = joined.send(warming.join().is_ok());
    });
    assert_eq!(
        returned.recv_timeout(PATIENCE),
        Ok(true),
        "the released warm-up returned within {PATIENCE:?}"
    );
    assert!(store.compute.get().is_none(), "and compiled nothing");
}

/// The device's own cue: a device built with
/// [`Options::warm_compute_lane`](crate::startup::Options::warm_compute_lane) has nothing of the
/// lane compiled when its warm set is, and has the lane built after its first completed frame,
/// which never took the lane (the caller's ADR 2354).
#[test]
fn a_device_that_asks_compiles_the_lane_after_its_first_frame() {
    let mut device = Device::headless(&Options {
        adapter: Some("llvmpipe".into()),
        warm_compute_lane: true,
        ..Options::default()
    })
    .expect("llvmpipe is present wherever this suite runs");
    device.wait_until_warm();
    assert!(
        device.pipelines().compute.get().is_none(),
        "nothing of the lane before a frame"
    );
    let mut builder = SceneBuilder::new();
    builder
        .rect(
            Rect::new(Point { x: 0.0, y: 0.0 }, Point { x: 8.0, y: 8.0 }),
            Affine::IDENTITY,
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 1.0,
            },
            None,
            None,
        )
        .expect("a rectangle is a valid scene");
    device
        .render(
            &builder.finish(),
            &Viewport::full(8, 8, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("a frame on the processor's lane draws");
    let asked = std::time::Instant::now();
    while device.pipelines().compute.get().is_none() {
        assert!(
            asked.elapsed() < PATIENCE,
            "the lane was not compiled within {PATIENCE:?} of the first frame"
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert!(
        matches!(device.pipelines().compute.get(), Some(Ok(_))),
        "the four pipelines build on this adapter"
    );
}

/// Whether the store holds a compiled pipeline for each of [`PAGE_KINDS`].
fn page_kinds_compiled(store: &PipelineStore) -> [bool; 4] {
    PAGE_KINDS.map(|(kind, format)| store.is_compiled(kind, format))
}

/// A store asked to warm the page kinds has them built by the warm-up thread once a frame is
/// completed and not before, so the first page that needs one asks and compiles nothing; one
/// not asked leaves every one of them to that page (ADR 7493).
#[test]
fn the_page_kinds_are_compiled_after_a_frame_only_where_asked() {
    let device = device();
    let (gpu, _) = device.wgpu();
    for asked in [true, false] {
        let store = PipelineStore::new(gpu.clone());
        let warming = store
            .spawn_warm_up(
                None,
                AfterFirstFrame {
                    page_kinds: asked,
                    ..AfterFirstFrame::default()
                },
            )
            .expect("this suite can spawn a thread");
        if asked {
            within_patience("the warm set, while the page kinds wait for a frame", {
                let store = Arc::clone(&store);
                move || store.wait_until_warm()
            });
            assert_eq!(
                page_kinds_compiled(&store),
                [false; 4],
                "no page kind compiles before a frame is completed"
            );
        }
        store.a_frame_was_completed();
        warming.join().expect("the warm-up returned");
        assert_eq!(
            page_kinds_compiled(&store),
            [asked; 4],
            "the warm-up compiles the page kinds exactly where it was asked to"
        );
        for (kind, format) in PAGE_KINDS {
            let (_, compiled) = store.get(kind, format).expect("the kind builds here");
            assert_eq!(
                compiled.is_none(),
                asked,
                "a warmed kind costs its first page no compile, and an unwarmed one names its own"
            );
        }
    }
}

/// A compile holds up only the asks for the pipeline it is compiling (CLAUDE.md
/// principle 2: nothing on the launch path waits for warmth). With one pipeline's compile
/// stopped part-way, an ask for a pipeline already built, a bind-group layout, and the compile of
/// a third pipeline all return; before each pipeline had a slot of its own, every one of them
/// waited for the stopped compile, and this test failed by patience.
#[test]
fn a_compile_holds_up_no_ask_for_another_pipeline() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    store
        .get(Kind::RectOver, WARM_FORMAT)
        .expect("the rectangle lane builds on this adapter");
    let (begun, has_begun) = mpsc::channel();
    let (release, released) = mpsc::channel();
    store.stall_compile(Kind::Blit, begun, released);
    let stalled = {
        let store = Arc::clone(&store);
        thread::spawn(move || store.get(Kind::Blit, WARM_FORMAT).map(|_| ()))
    };
    has_begun
        .recv_timeout(PATIENCE)
        .expect("the blit's compile began");
    within_patience("asks for other pipelines during an unfinished compile", {
        let store = Arc::clone(&store);
        move || {
            let (_, compiled) = store
                .get(Kind::RectOver, WARM_FORMAT)
                .expect("the rectangle lane is kept");
            assert!(compiled.is_none(), "a kept pipeline claims no compile");
            drop(store.globals_layout());
            store
                .get(Kind::CoverOver, WARM_FORMAT)
                .expect("the coverage lane builds beside the unfinished blit");
        }
    });
    release
        .send(())
        .expect("the stalled compile is still waiting");
    stalled
        .join()
        .expect("the stalled ask did not panic")
        .expect("the blit builds once released");
}

/// The other half of the property above, so that "it returns" is not passing by never
/// waiting: a second ask for the pipeline being compiled waits for that compile in its slot
/// rather than starting another, and the pipeline is compiled exactly once.
#[test]
fn a_second_ask_for_a_pipeline_being_compiled_waits_and_compiles_nothing() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let (begun, has_begun) = mpsc::channel();
    let (release, released) = mpsc::channel();
    store.stall_compile(Kind::Blit, begun, released);
    let ask = || {
        let store = Arc::clone(&store);
        thread::spawn(move || store.get(Kind::Blit, WARM_FORMAT).map(|(_, paid)| paid))
    };
    let first = ask();
    has_begun
        .recv_timeout(PATIENCE)
        .expect("the blit's compile began");
    let (answered, has_answered) = mpsc::channel();
    let second = {
        let store = Arc::clone(&store);
        thread::spawn(move || {
            let paid = store.get(Kind::Blit, WARM_FORMAT).map(|(_, paid)| paid);
            let _ = answered.send(());
            paid
        })
    };
    assert!(
        has_answered
            .recv_timeout(Duration::from_millis(200))
            .is_err(),
        "the second ask answered while the only compile of its pipeline was unfinished"
    );
    release
        .send(())
        .expect("the stalled compile is still waiting");
    for asked in [first, second] {
        let paid = asked
            .join()
            .expect("an ask did not panic")
            .expect("the blit builds");
        assert!(
            paid.is_some(),
            "both asks waited for the compile, so both name what it cost them"
        );
    }
    assert_eq!(store.compiles_of(Kind::Blit, WARM_FORMAT), 1);
}

/// A device that goes while the page kinds compile stops the warm-up between two compiles, so
/// its join waits for the one in flight and no more (ADR 0018, ADR 7493). The first kind's
/// compile is stopped part-way by the test, and the device goes before it is let go.
#[test]
fn a_device_going_while_the_page_kinds_compile_stops_them_between_two() {
    let device = device();
    let (gpu, _) = device.wgpu();
    let store = PipelineStore::new(gpu.clone());
    let first = PAGE_KINDS[0];
    let (begun, has_begun) = mpsc::channel();
    let (release, released) = mpsc::channel();
    store.stall_compile(first.0, begun, released);
    let warming = store
        .spawn_warm_up(
            None,
            AfterFirstFrame {
                page_kinds: true,
                compute_lane: true,
            },
        )
        .expect("this suite can spawn a thread");
    store.a_frame_was_completed();
    has_begun
        .recv_timeout(PATIENCE)
        .expect("the first page kind's compile began");
    store.release_the_lane_warm_up();
    release
        .send(())
        .expect("the stalled compile is still waiting");
    let (joined, returned) = mpsc::channel();
    thread::spawn(move || {
        let _ = joined.send(warming.join().is_ok());
    });
    assert_eq!(
        returned.recv_timeout(PATIENCE),
        Ok(true),
        "the released warm-up returned within {PATIENCE:?}"
    );
    let compiled = page_kinds_compiled(&store);
    assert_eq!(
        compiled.get(1..),
        Some(&[false; 3][..]),
        "nothing after the kind in flight was compiled"
    );
    assert!(store.compute.get().is_none(), "nor was the compute lane");
}
