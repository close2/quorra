//! A frame drawn on many threads is the frame drawn on one — the same bytes, the same
//! counters, and the same refusal.
//!
//! `Options::encode_threads` divides the one part of `encode` that is a pure function of
//! a mark's own geometry (`encode/parallel.rs`). Everything the frame's order depends on
//! stays on the calling thread, so byte equality is a property the design **has** rather
//! than a tolerance it approximates — and the caller's `doc/QUORRA_ENCODE_THREADS.md` section 5
//! asks for exactly that, in a tree whose own corpus gate holds four lanes to equality
//! and would find a violation after we shipped it.
//!
//! Every test here therefore states its claim as equality against the one-threaded
//! frame, at several thread counts including one far above what the divided work needs.
//! The fixtures are chosen so that a *missing* one of the encoder's drain points would
//! move a pixel: marks overlap, so draw order is visible; a stroke, a blended fill, a
//! curve-clipped fill, a curve-clipped stroke and a group sit between runs of fills, so a
//! queue that survived one of them out of order would reorder the page. The two clipped
//! marks are queued too, and their residue is multiplied in at the commit (ADR 1395); a
//! rectangle, a repeat of a queued glyph and a compute tile are queued behind the marks
//! before them and placed at their commits (ADR 1409).
//!
//! **One drain point is not among them, and this file cannot reach it.** Every op
//! `busy_page` pushes follows a `plan_child` that has drained already, so
//! `Encoder::push_op`'s own drain can be deleted and all four tests below go on passing —
//! measured by forcing exactly that, 2026-08-17. Reaching it needs a **rare-lane** command
//! (an image, a shading, a function paint) in the middle of a run of queued fills, which
//! is what `tests/encode_threads_nested.rs` puts there. An earlier version of this
//! paragraph claimed "an image-free rare paint" was already among the fixtures; there is
//! no rare paint in this file at all.
//!
//! `llvmpipe` by name, as most of this suite does, so CI on a software rasteriser reads
//! the same numbers.

// Test-file lint policy as in m1.rs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::arithmetic_side_effects
)]

#[path = "../../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use raster_gpu::{Counters, Coverage, Device, Options, Target, Viewport};
use raster_scene::{
    Affine, BlendMode, Color, Compose, FillRule, GroupSpec, LineCap, LineJoin, OutlineId, Paint,
    Point, Rect, Scene, SceneBuilder, Segment, Stroke,
};

const SIDE: u32 = 220;

/// The counts every equality below is asserted at: one, two that must split the work,
/// an odd count that cannot divide any of these fixtures evenly, and far more threads
/// than there is work for.
const COUNTS: [usize; 5] = [1, 2, 3, 7, 64];

fn device(threads: usize) -> Device {
    gpu_lock_hook::install();
    let device = Device::headless(&Options {
        adapter: Some("llvmpipe".into()),
        encode_threads: threads,
        ..Options::default()
    })
    .expect("llvmpipe is present wherever this suite runs");
    device.wait_until_warm();
    device
}

fn ink(shade: f32) -> Paint {
    Paint::Solid(Color::new(shade, 0.2, 1.0 - shade, 0.85))
}

/// A closed curve of `lobes` cubics, `radius` across — a letterform for costing
/// purposes, and small enough at `radius = 4` that the atlas admits it.
fn blob(lobes: u32, radius: f32) -> Vec<Segment> {
    let point = |angle: f32, r: f32| Point::new(r * angle.cos(), r * angle.sin());
    let mut path = vec![Segment::MoveTo(point(0.0, radius))];
    for step in 0..lobes {
        let from = f32::from(step as u16) / lobes as f32 * std::f32::consts::TAU;
        let to = f32::from(step as u16 + 1) / lobes as f32 * std::f32::consts::TAU;
        let (a, b) = (point(from, radius), point(to, radius * 0.8));
        path.push(Segment::CubicTo {
            c1: Point::new(a.x + (b.x - a.x) * 0.3, a.y + (b.y - a.y) * 0.1),
            c2: Point::new(a.x + (b.x - a.x) * 0.7, a.y + (b.y - a.y) * 0.9),
            to: b,
        });
    }
    path.push(Segment::Close);
    path
}

fn square(half: f32) -> Vec<Segment> {
    vec![
        Segment::MoveTo(Point::new(-half, -half)),
        Segment::LineTo(Point::new(half, -half)),
        Segment::LineTo(Point::new(half, half)),
        Segment::LineTo(Point::new(-half, half)),
        Segment::Close,
    ]
}

/// Where a mark goes: a tight lattice, on purpose.
///
/// The step is a quarter of the largest mark, so every mark overlaps several of its
/// neighbours and every mark is drawn at less than full alpha. That is what makes draw
/// **order** visible in the pixels — a page whose marks do not touch is a page that
/// compares equal however it was reordered, and a gate that cannot fail is not a gate
/// (`raster/doc/HANDOVER.md`).
fn at(index: u32) -> Affine {
    let columns = 6;
    let x = 30.0 + f32::from((index % columns) as u16) * 6.0;
    let y = 30.0 + f32::from((index / columns) as u16) * 6.0;
    Affine::translate(x, y)
}

/// A page whose marks **overlap** and whose runs of fills are interrupted by every other
/// kind of command the walk has: a rectangle instance, a stroke, a blended fill (which
/// becomes an implicit one-element group), a real group, and a curve-clipped fill and
/// stroke (whose tiles the fan-out makes and the commit multiplies the residue into).
///
/// The overlap is what makes draw order visible in the pixels: every mark is drawn at
/// 0.85 alpha, so a pair composited in the wrong sequence is a different colour, not the
/// same one.
/// The outlines `busy_page` draws with: one the atlas admits, one it will not, and one
/// the rectangle lane recognises.
struct Shapes {
    small: OutlineId,
    large: OutlineId,
    boxed: OutlineId,
}

/// One ordinary fill — the case the fan-out exists for, and the run every other arm
/// interrupts.
fn plain_fill(builder: &mut SceneBuilder, outline: OutlineId, index: u32, shade: f32) {
    builder
        .fill(
            outline,
            at(index),
            FillRule::NonZero,
            ink(shade),
            None,
            BlendMode::Normal,
            Compose::SrcOver,
            None,
        )
        .unwrap();
}

/// A stroke, which the fan-out also takes: expansion and a fill, both pure functions of
/// this command's own outline.
fn stroked(builder: &mut SceneBuilder, outline: OutlineId, index: u32, shade: f32) {
    builder
        .stroke(
            outline,
            at(index),
            Stroke {
                width: 2.0,
                adjust: false,
                cap: LineCap::Round,
                join: LineJoin::Miter,
                miter_limit: 4.0,
            },
            ink(shade),
            None,
            BlendMode::Normal,
            None,
        )
        .unwrap();
}

/// A group, which switches the plan under the walk — the boundary `plan_child` drains at,
/// twice.
fn grouped(builder: &mut SceneBuilder, small: OutlineId, index: u32, shade: f32) {
    builder
        .group(
            GroupSpec {
                alpha: 0.7,
                blend: BlendMode::Normal,
                clip: None,
                knockout: false,
                mask: None,
                alpha_is_shape: false,
                isolated: true,
                compose: Compose::SrcOver,
            },
            |body| {
                for inner in 0..4 {
                    body.fill(
                        small,
                        at(index + inner),
                        FillRule::NonZero,
                        ink(shade),
                        None,
                        BlendMode::Normal,
                        Compose::SrcOver,
                        None,
                    )?;
                }
                Ok(())
            },
        )
        .unwrap();
}

/// One command of the busy page, chosen so that every lane the walk has appears between
/// runs of ordinary fills.
fn busy_command(
    builder: &mut SceneBuilder,
    shapes: &Shapes,
    clip: raster_scene::ClipId,
    index: u32,
) {
    let shade = f32::from((index % 7) as u16) / 7.0;
    match index % 15 {
        // A rectangle instance: a lane that emits while a run of fills may be queued.
        3 => builder
            .rect(
                Rect::new(Point::new(10.0, 10.0), Point::new(30.0, 20.0)),
                at(index),
                Color::new(shade, 0.6, 0.1, 0.5),
                None,
                None,
            )
            .unwrap(),
        5 => stroked(builder, shapes.large, index, shade),
        // A blended fill: §11.3.5's implicit one-element group, so `plan_child` runs in
        // the middle of a run.
        7 => builder
            .fill(
                shapes.large,
                at(index),
                FillRule::NonZero,
                ink(shade),
                None,
                BlendMode::Multiply,
                Compose::SrcOver,
                None,
            )
            .unwrap(),
        // A clipped fill: the residue path, whose product the commit takes.
        9 => builder
            .fill(
                shapes.large,
                at(index),
                FillRule::NonZero,
                ink(shade),
                Some(clip),
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
            .unwrap(),
        // A clipped stroke: the residue path for an expansion, which is the one that
        // costs (ADR 1395).
        1 => builder
            .stroke(
                shapes.large,
                at(index),
                Stroke {
                    width: 3.0,
                    adjust: false,
                    cap: LineCap::Butt,
                    join: LineJoin::Round,
                    miter_limit: 4.0,
                },
                ink(shade),
                Some(clip),
                BlendMode::Normal,
                None,
            )
            .unwrap(),
        11 => grouped(builder, shapes.small, index, shade),
        // A rect-hinted fill, which takes ADR 0047's analytic lane.
        13 => plain_fill(builder, shapes.boxed, index, shade),
        // Everything else is an ordinary fill: the atlas takes the small one and the
        // sheet takes the large one, so both deferred lanes are populated.
        other if other % 2 == 0 => plain_fill(builder, shapes.small, index, shade),
        _ => plain_fill(builder, shapes.large, index, shade),
    }
}

fn busy_page(device: &mut Device) -> Scene {
    let shapes = Shapes {
        small: device.upload_outline(&blob(6, 4.0)).unwrap(),
        large: device.upload_outline(&blob(24, 22.0)).unwrap(),
        boxed: device.upload_outline(&square(9.0)).unwrap(),
    };
    let mut builder = SceneBuilder::new();
    let clip = builder
        .clip(
            shapes.large,
            Affine::translate(60.0, 60.0),
            FillRule::NonZero,
            None,
        )
        .unwrap();
    for index in 0..90_u32 {
        busy_command(&mut builder, &shapes, clip, index);
    }
    builder.finish()
}

/// A page of one outline placed at one transform, over and over: every placement shares
/// an atlas key, so this is the guard in `encode/parallel.rs` — two queued jobs may not
/// rasterise one key — asked for directly.
fn repeated_key(device: &mut Device) -> Scene {
    let small = device.upload_outline(&blob(6, 4.0)).unwrap();
    let mut builder = SceneBuilder::new();
    for index in 0..200_u32 {
        builder
            .fill(
                small,
                // Whole pixels and one transform: the key is identical every time.
                Affine::translate(20.0, 20.0),
                FillRule::NonZero,
                ink(f32::from((index % 5) as u16) / 5.0),
                None,
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
            .unwrap();
    }
    builder.finish()
}

fn draw(threads: usize, scene: impl Fn(&mut Device) -> Scene) -> (Vec<u8>, Counters) {
    let mut device = device(threads);
    let scene = scene(&mut device);
    let frame = device
        .render(
            &scene,
            &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("the fixture is inside every budget");
    let counters = frame.counters();
    (frame.into_raster().unwrap().into_pixels(), counters)
}

/// brief section 4.6, and the caller's section 5: *a frame drawn on 24 threads must be the same bytes as the
/// same frame drawn on one.*
#[test]
fn a_busy_page_is_the_same_bytes_at_every_thread_count() {
    let (alone, counters) = draw(1, busy_page);
    assert!(
        alone.iter().skip(3).step_by(4).any(|&a| a > 0),
        "the fixture draws something, or every equality below is between two blank pages"
    );
    assert!(
        counters.tiles > 0 && counters.atlas_distinct_keys > 0,
        "the fixture populates both deferred lanes: {counters:?}"
    );
    for threads in COUNTS.into_iter().skip(1) {
        let (divided, also) = draw(threads, busy_page);
        assert_eq!(
            counters, also,
            "the counters moved between 1 thread and {threads}"
        );
        assert!(
            divided == alone,
            "the page drawn on {threads} threads is not the page drawn on one"
        );
    }
}

/// The atlas guard: a run of placements that all share one key rasterises it once,
/// whatever the thread count, and draws the same page.
#[test]
fn a_repeated_atlas_key_is_rasterised_once_at_every_thread_count() {
    let (alone, counters) = draw(1, repeated_key);
    assert_eq!(
        counters.atlas_distinct_keys, 1,
        "two hundred placements of one outline at one transform are one key"
    );
    for threads in COUNTS.into_iter().skip(1) {
        let (divided, also) = draw(threads, repeated_key);
        assert_eq!(counters, also, "the counters moved at {threads} threads");
        assert!(divided == alone, "the page moved at {threads} threads");
    }
}

/// **The refusals must not move** (the caller's section 5): a frame that exceeds its budget
/// refuses with the same variant and the same two numbers on any thread count, because
/// the commit charges in encounter order whoever rasterised.
#[test]
fn a_budget_refusal_names_the_same_numbers_at_every_thread_count() {
    let refusal = |threads: usize| {
        gpu_lock_hook::install();
        let mut device = Device::headless(&Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            // Room for the instance streams the walk charges up front, and not for many
            // of the coverage tiles that follow — so the refusal happens *inside* the run
            // of fills rather than before it.
            max_frame_bytes: 40_000,
            ..Options::default()
        })
        .expect("llvmpipe is present wherever this suite runs");
        device.wait_until_warm();
        let scene = busy_page(&mut device);
        let error = device
            .render(
                &scene,
                &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
                Target::Readback,
            )
            .expect_err("this budget cannot hold this page");
        format!("{error:?}")
    };
    let alone = refusal(1);
    assert!(
        alone.contains("FrameBudgetExceeded"),
        "the fixture must refuse on the budget, not on something else: {alone}"
    );
    for threads in COUNTS.into_iter().skip(1) {
        assert_eq!(
            alone,
            refusal(threads),
            "the refusal moved at {threads} threads"
        );
    }
}

/// A blank scene is a legitimate scene (principle 6), and a thread count does not make
/// one into an error.
#[test]
fn a_blank_scene_draws_the_same_nothing_at_every_thread_count() {
    let blank = |_: &mut Device| SceneBuilder::new().finish();
    let (alone, counters) = draw(1, blank);
    for threads in COUNTS.into_iter().skip(1) {
        let (divided, also) = draw(threads, blank);
        assert_eq!(counters, also);
        assert!(divided == alone, "a blank page moved at {threads} threads");
    }
}

/// A run of curve-clipped fills and strokes, heavy enough that the fan-out takes it: every
/// tile is made off the walk's thread and meets its clip at the commit (ADR 1395).
///
/// The clip is a curve centred at (60, 60) whose boundary lies between 48 and 60 pixels
/// from its centre; the marks are a curve centred at (110, 110) whose boundary lies between
/// 32 and 40 from its own. So (90, 90) — 28 from the marks' centre, 42 from the clip's — is
/// inside both, and (110, 110) — the marks' centre, 71 from the clip's — is inside the
/// marks and outside the clip, where §8.5.4 leaves nothing of them. It is inside the clip's
/// control-hull box, which sizes the tile (ADR 0057), so only the residue's product can
/// leave it empty.
fn clipped_run(device: &mut Device) -> Scene {
    let mark = device.upload_outline(&blob(24, 40.0)).unwrap();
    let region = device.upload_outline(&blob(24, 60.0)).unwrap();
    let mut builder = SceneBuilder::new();
    let clip = builder
        .clip(
            region,
            Affine::translate(60.0, 60.0),
            FillRule::NonZero,
            None,
        )
        .unwrap();
    for index in 0..300_u32 {
        let shade = f32::from((index % 7) as u16) / 7.0;
        if index % 2 == 0 {
            builder
                .fill(
                    mark,
                    Affine::translate(110.0, 110.0),
                    FillRule::NonZero,
                    ink(shade),
                    Some(clip),
                    BlendMode::Normal,
                    Compose::SrcOver,
                    None,
                )
                .unwrap();
        } else {
            builder
                .stroke(
                    mark,
                    Affine::translate(110.0, 110.0),
                    Stroke {
                        width: 3.0,
                        adjust: false,
                        cap: LineCap::Butt,
                        join: LineJoin::Round,
                        miter_limit: 4.0,
                    },
                    ink(shade),
                    Some(clip),
                    BlendMode::Normal,
                    None,
                )
                .unwrap();
        }
    }
    builder.finish()
}

/// The residue a queued mark carries is multiplied in: what lies outside the clip is left
/// transparent and what lies inside is drawn, at every thread count, on the same bytes as
/// the one-threaded frame.
#[test]
fn a_clipped_run_meets_its_clip_at_every_thread_count() {
    let alpha = |pixels: &[u8], x: u32, y: u32| pixels[((y * SIDE + x) * 4 + 3) as usize];
    let (alone, counters) = draw(1, clipped_run);
    assert!(alpha(&alone, 90, 90) > 0, "inside the clip and the marks");
    assert_eq!(
        alpha(&alone, 110, 110),
        0,
        "outside the clip, inside its box"
    );
    for threads in COUNTS.into_iter().skip(1) {
        let (divided, also) = draw(threads, clipped_run);
        assert_eq!(counters, also, "the counters moved at {threads} threads");
        assert!(
            divided == alone,
            "the clipped run drawn on {threads} threads is not the run drawn on one"
        );
    }
}

/// A page shaped like text: a few dozen letterforms, each placed many times at whole-pixel
/// origins so that its placements share one atlas key, with a translucent rule every ninth
/// mark — the page on which every drain used to be forced by a repeated key or by a
/// rectangle, and none reached the fan-out's floor (ADR 1409).
///
/// Sixty letterforms of 42 to 101 segments weigh more than the floor's 4 096 between them,
/// so the run is divided only if a repeat and a rule queue behind the marks before them
/// rather than drain.
fn text_page(device: &mut Device) -> Scene {
    let letters: Vec<OutlineId> = (0..60_u32)
        .map(|n| device.upload_outline(&blob(40 + n, 4.0)).unwrap())
        .collect();
    let rule = device.upload_outline(&square(9.0)).unwrap();
    let mut builder = SceneBuilder::new();
    for index in 0..420_u32 {
        let x = 10.0 + f32::from((index % 34) as u16) * 6.0;
        let y = 10.0 + f32::from((index / 34) as u16) * 6.0;
        let shade = f32::from((index % 7) as u16) / 7.0;
        let outline = if index % 9 == 4 {
            rule
        } else {
            letters[(index as usize * 7) % letters.len()]
        };
        builder
            .fill(
                outline,
                Affine::translate(x, y),
                FillRule::NonZero,
                ink(shade),
                None,
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
            .unwrap();
    }
    builder.finish()
}

fn draw_with(options: &Options, scene: impl Fn(&mut Device) -> Scene) -> (Vec<u8>, Counters) {
    gpu_lock_hook::install();
    let mut device =
        Device::headless(options).expect("llvmpipe is present wherever this suite runs");
    device.wait_until_warm();
    let scene = scene(&mut device);
    let frame = device
        .render(
            &scene,
            &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("the fixture is inside every budget");
    let counters = frame.counters();
    (frame.into_raster().unwrap().into_pixels(), counters)
}

/// **A repeat reads the entry its first placement leaves, at the commit** (ADR 1409): a page
/// of repeated letterforms and rules draws the same bytes and counts the same numbers at
/// every thread count — with an atlas that holds every letterform, and with one that holds
/// a handful, where a repeat's first placement found the atlas full and the repeat is walked
/// again at its commit.
#[test]
fn a_text_page_is_the_same_bytes_at_every_thread_count() {
    for atlas_budget in [Options::default().atlas_budget, 32 * 32] {
        let options = |threads: usize| Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            atlas_budget,
            ..Options::default()
        };
        let (alone, counters) = draw_with(&options(1), text_page);
        assert!(
            counters.atlas_distinct_keys >= 60 && counters.lanes.rectangle > 0,
            "the fixture places every letterform and draws its rules: {counters:?}"
        );
        if atlas_budget == 32 * 32 {
            assert!(
                counters.atlas_overflow_tiles > 0,
                "the small atlas is full before the page is, or the walk-again is not reached: \
                 {counters:?}"
            );
        }
        for threads in COUNTS.into_iter().skip(1) {
            let (divided, also) = draw_with(&options(threads), text_page);
            assert_eq!(
                counters, also,
                "the counters moved at {threads} threads (atlas {atlas_budget})"
            );
            assert!(
                divided == alone,
                "the text page drawn on {threads} threads is not the page drawn on one \
                 (atlas {atlas_budget})"
            );
        }
    }
}

/// **The compute lane divides its strokes too** (ADR 1409): a zoom step draws on
/// [`Coverage::Compute`], whose kernels take the fills and leave every stroke and every
/// curve-clipped mark to the processor, and those are the fan-out's jobs there as on the
/// page-turn lane — so the busy page and the clipped run are the same bytes at every thread
/// count on that lane as well.
#[test]
fn the_compute_lanes_strokes_are_the_same_bytes_at_every_thread_count() {
    let options = |threads: usize| Options {
        adapter: Some("llvmpipe".into()),
        encode_threads: threads,
        coverage: Coverage::Compute,
        ..Options::default()
    };
    for (name, scene) in [
        ("busy page", busy_page as fn(&mut Device) -> Scene),
        ("clipped run", clipped_run),
    ] {
        let (alone, counters) = draw_with(&options(1), scene);
        assert!(
            alone.iter().skip(3).step_by(4).any(|&a| a > 0),
            "the {name} draws something on the compute lane"
        );
        for threads in COUNTS.into_iter().skip(1) {
            let (divided, also) = draw_with(&options(threads), scene);
            assert_eq!(
                counters, also,
                "the {name}'s counters moved at {threads} threads"
            );
            assert!(
                divided == alone,
                "the {name} drawn on {threads} threads is not the one drawn on one"
            );
        }
    }
}

/// Sixty more letterforms than [`text_page`] places, at four times its placements: a page the
/// frame budget below refuses part way through its run of glyphs, after the atlas has taken
/// some of them.
fn long_text_page(device: &mut Device) -> Scene {
    let letters: Vec<OutlineId> = (0..120_u32)
        .map(|n| device.upload_outline(&blob(30 + n, 4.0)).unwrap())
        .collect();
    let mut builder = SceneBuilder::new();
    for index in 0..1_680_u32 {
        let x = 10.0 + f32::from((index % 34) as u16) * 6.0;
        let y = 10.0 + f32::from((index / 34 % 34) as u16) * 6.0;
        builder
            .fill(
                letters[(index as usize * 13) % letters.len()],
                Affine::translate(x + 0.37 * f32::from((index % 3) as u16), y),
                FillRule::NonZero,
                ink(f32::from((index % 5) as u16) / 5.0),
                None,
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
            .unwrap();
    }
    builder.finish()
}

/// **A refused frame's atlas inserts are the one-threaded walk's, and they stand** (ADR 1419):
/// a device keeps its atlas from frame to frame, a frame refused by its budget has committed
/// every insert before the refusing charge, and the page after it is drawn on that atlas. So
/// the refused frame, then a text page, is the same refusal and the same bytes at every thread
/// count. The text page then finds the atlas full of entries it never uses, is refused room,
/// resets it and is encoded again (ADR 1467 section 4), so it is also the page a fresh device
/// draws, and its counters say it repacked.
#[test]
fn the_page_after_a_refused_frame_is_the_same_bytes_at_every_thread_count() {
    let history = |threads: usize, refused_first: bool| {
        gpu_lock_hook::install();
        let mut device = Device::headless(&Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            atlas_budget: 64 * 64,
            // Room for the text page, and not for the long one's coverage tiles.
            max_frame_bytes: 200_000,
            ..Options::default()
        })
        .expect("llvmpipe is present wherever this suite runs");
        device.wait_until_warm();
        let viewport = Viewport::full(SIDE, SIDE, Affine::IDENTITY);
        let refusal = refused_first.then(|| {
            let long = long_text_page(&mut device);
            let error = device
                .render(&long, &viewport, Target::Readback)
                .expect_err("this budget cannot hold the long page");
            format!("{error:?}")
        });
        let page = text_page(&mut device);
        let frame = device
            .render(&page, &viewport, Target::Readback)
            .expect("the text page is inside the budget");
        let counters = frame.counters();
        (
            refusal,
            frame.into_raster().unwrap().into_pixels(),
            counters,
        )
    };
    let (refusal, alone, counters) = history(1, true);
    let (_, fresh_pixels, fresh) = history(1, false);
    assert!(
        refusal
            .as_deref()
            .is_some_and(|r| r.contains("FrameBudgetExceeded")),
        "the long page must refuse on the budget: {refusal:?}"
    );
    // The refused frame's inserts fill the atlas the next page finds; that page is refused
    // room among entries it never uses, resets the atlas and is encoded again, so it is the
    // page a fresh device draws, and says it repacked (ADR 1467 section 4).
    assert!(
        counters.atlas_repacked && !fresh.atlas_repacked,
        "the page after the refused frame must find the atlas full of it and reclaim it, or \
         this fixture tests nothing: {fresh:?} against {counters:?}"
    );
    assert_eq!(
        Counters {
            atlas_repacked: false,
            ..counters
        },
        fresh,
        "and is otherwise the page a fresh device draws"
    );
    assert!(fresh_pixels == alone, "to the byte");
    for threads in COUNTS.into_iter().skip(1) {
        let (also_refused, divided, also) = history(threads, true);
        assert_eq!(
            refusal, also_refused,
            "the refusal moved at {threads} threads"
        );
        assert_eq!(counters, also, "the counters moved at {threads} threads");
        assert!(
            divided == alone,
            "the page after the refused frame moved at {threads} threads"
        );
    }
}

/// Where [`repeated_stroke`] places its `index`th copy: a lattice wide enough that no two
/// copies meet, at offsets that are not whole pixels, so that no two placements share a
/// sub-pixel phase.
fn stroke_at(index: u32) -> (f32, f32) {
    let step = f32::from(index as u16);
    (
        24.0 + f32::from((index % 6) as u16) * 32.0 + step * 0.37,
        24.0 + f32::from((index / 6) as u16) * 32.0 + step * 0.21,
    )
}

/// One curve stroked wider than it bends, so that its pieces are tiled (ADR 1375), placed at
/// each of `placements` — or at the one `only` names.
fn repeated_stroke(device: &mut Device, placements: u32, only: Option<u32>) -> Scene {
    let outline = device.upload_outline(&blob(7, 6.0)).unwrap();
    let mut builder = SceneBuilder::new();
    for index in (0..placements).filter(|index| only.is_none_or(|only| only == *index)) {
        let (x, y) = stroke_at(index);
        builder
            .stroke(
                outline,
                Affine::translate(x, y),
                Stroke {
                    width: 9.0,
                    adjust: false,
                    cap: LineCap::Butt,
                    join: LineJoin::Round,
                    miter_limit: 4.0,
                },
                ink(0.4),
                None,
                BlendMode::Normal,
                None,
            )
            .unwrap();
    }
    builder.finish()
}

/// **A stroke placed many times draws, at each placement, what it draws placed alone**, at
/// every thread count and whether or not the frame's share had room to keep its expansion
/// (ADR 1445): the pieces are made under the linear part and moved into place, so a copy
/// that read another placement's expansion and one that made its own are the same bytes.
#[test]
fn a_stroke_placed_many_times_draws_what_it_draws_placed_alone() {
    const PLACEMENTS: u32 = 30;
    // The default frame budget, whose share keeps the expansion, and one whose sixteenth
    // is smaller than it, so that every placement makes its own.
    for max_frame_bytes in [Options::default().max_frame_bytes, 250_000] {
        let options = |threads: usize| Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            max_frame_bytes,
            ..Options::default()
        };
        let (page, _) = draw_with(&options(1), |device| {
            repeated_stroke(device, PLACEMENTS, None)
        });
        for index in [0, 7, PLACEMENTS - 1] {
            let (alone, _) = draw_with(&options(1), |device| {
                repeated_stroke(device, PLACEMENTS, Some(index))
            });
            // Fourteen pixels up and left of the copy's placement, which `stroke_at` puts at
            // whole cells plus a hundredth-exact fraction below eleven pixels.
            let (column, row) = ((index % 6) as usize, (index / 6) as usize);
            let (x0, y0) = (
                10 + column * 32 + (index as usize * 37) / 100,
                10 + row * 32 + (index as usize * 21) / 100,
            );
            let window = |pixels: &[u8]| -> Vec<u8> {
                (y0..y0 + 30)
                    .flat_map(|row| {
                        let start = (row * SIDE as usize + x0) * 4;
                        pixels[start..start + 30 * 4].to_vec()
                    })
                    .collect()
            };
            assert!(
                window(&alone).iter().skip(3).step_by(4).any(|&a| a > 0),
                "the copy at {index} draws something inside its window"
            );
            assert!(
                window(&page) == window(&alone),
                "the copy at {index} is not the stroke placed alone (budget {max_frame_bytes})"
            );
        }
        for threads in COUNTS.into_iter().skip(1) {
            let (divided, _) = draw_with(&options(threads), |device| {
                repeated_stroke(device, PLACEMENTS, None)
            });
            assert!(
                divided == page,
                "the repeated stroke drawn on {threads} threads is not the one drawn on one \
                 (budget {max_frame_bytes})"
            );
        }
    }
}

/// More line commands than `lines_ahead`'s floor, so that their closed forms are made on other
/// threads ahead of the walk (ADR 1884): lines under no clip, under a rectangle clip and under a
/// curve clip (whose residue the stroke road meets), dots, lines off the target (culled), lines
/// under a rotation (the stroke road) and, unless `plain`, lines under a soft mask — interrupted
/// by fills, which queue, so that runs of lines wait behind queued marks, and by a group, whose
/// plan the walk switches to and back.
///
/// The lines overlap at less than full alpha, so a line drawn out of order is a different
/// colour, not the same one. `plain` leaves out every structure a record replay refuses (the
/// mask, the curve clip and the group), so that the page is replayed at a second view.
fn lines_page(device: &mut Device, plain: bool) -> Scene {
    let small = device.upload_outline(&blob(6, 4.0)).unwrap();
    let large = device.upload_outline(&blob(24, 22.0)).unwrap();
    let boxed = device.upload_outline(&square(40.0)).unwrap();
    let mut builder = SceneBuilder::new();
    let boxed_clip = builder
        .clip(
            boxed,
            Affine::translate(110.0, 110.0),
            FillRule::NonZero,
            None,
        )
        .unwrap();
    let curve_clip = builder
        .clip(
            large,
            Affine::translate(60.0, 60.0),
            FillRule::NonZero,
            None,
        )
        .unwrap();
    let mask = (!plain).then(|| {
        builder
            .mask(raster_scene::MaskKind::Alpha, None, |body| {
                body.fill(
                    large,
                    Affine::translate(150.0, 70.0),
                    FillRule::NonZero,
                    ink(0.5),
                    None,
                    BlendMode::Normal,
                    Compose::SrcOver,
                    None,
                )
            })
            .unwrap()
    });
    let caps = [LineCap::Butt, LineCap::Round, LineCap::Square];
    for index in 0..30_000_u32 {
        let step = f32::from((index % 997) as u16);
        let shade = f32::from((index % 11) as u16) / 11.0;
        let from = Point::new(8.0 + (step * 0.211) % 200.0, 8.0 + (step * 0.377) % 200.0);
        let to = match index % 5 {
            // A dot: §8.5.3.2's filled circle where the cap is round.
            0 => from,
            1 => Point::new(from.x + 9.5, from.y),
            2 => Point::new(from.x, from.y + 7.25),
            _ => Point::new(from.x + 5.0, from.y + 3.0),
        };
        let cap = caps[(index % 3) as usize];
        if from == to && cap != LineCap::Round {
            continue;
        }
        let transform = match index % 401 {
            // Off the target, whole: culled.
            17 => Affine::translate(400.0, 0.0),
            // A rotation, which the closed form does not reach: the stroke road.
            29 => Affine {
                a: 0.8,
                b: 0.6,
                c: -0.6,
                d: 0.8,
                e: 20.0,
                f: 0.0,
            },
            _ => Affine::IDENTITY,
        };
        let clip = match index % 7 {
            2 => Some(boxed_clip),
            5 if !plain => Some(curve_clip),
            _ => None,
        };
        let masked = mask.filter(|_| index % 211 == 3);
        builder
            .line(
                (from, to),
                transform,
                (f32::from((index % 4) as u16) * 0.75, index % 9 == 0),
                cap,
                Color::new(shade, 0.3, 1.0 - shade, 0.6),
                clip,
                masked,
            )
            .unwrap();
        // A fill where the lines are, so that a line drawn on the wrong side of it shows.
        if index % 97 == 0 {
            builder
                .fill(
                    if index % 2 == 0 { small } else { large },
                    Affine::translate(from.x, from.y),
                    FillRule::NonZero,
                    ink(shade),
                    None,
                    BlendMode::Normal,
                    Compose::SrcOver,
                    None,
                )
                .unwrap();
        }
        if !plain && index == 15_000 {
            grouped(&mut builder, small, index, shade);
        }
    }
    builder.finish()
}

/// **A line whose form was made ahead of the walk is the line the walk makes** (ADR 1884): a page
/// of thirty thousand lines between queued fills draws the same bytes and counts the same numbers
/// at every thread count, on the page-turn lane and on the compute lane.
#[test]
fn a_page_of_lines_is_the_same_bytes_at_every_thread_count() {
    for coverage in [Coverage::Cpu, Coverage::Compute] {
        let options = |threads: usize| Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            coverage,
            ..Options::default()
        };
        let scene = |device: &mut Device| lines_page(device, false);
        let (alone, counters) = draw_with(&options(1), scene);
        assert!(
            counters.lanes.line > 16_384 && counters.commands_culled > 0 && counters.tiles > 0,
            "the fixture has more lines than the floor, culls some and strokes some: \
             {counters:?}"
        );
        for threads in COUNTS.into_iter().skip(1) {
            let (divided, also) = draw_with(&options(threads), scene);
            assert_eq!(
                counters, also,
                "the counters moved at {threads} threads ({coverage:?})"
            );
            assert!(
                divided == alone,
                "the page of lines drawn on {threads} threads is not the one drawn on one \
                 ({coverage:?})"
            );
        }
    }
}

/// The same, where the walk is a record replay at a second view (ADR 0087): a line command is a
/// slow record, made ahead like the walk's own, so a zoom step on the compute lane draws the bytes
/// a one-threaded replay draws.
#[test]
fn a_replayed_page_of_lines_is_the_same_bytes_at_every_thread_count() {
    let replayed = |threads: usize| {
        gpu_lock_hook::install();
        let mut device = Device::headless(&Options {
            adapter: Some("llvmpipe".into()),
            encode_threads: threads,
            coverage: Coverage::Compute,
            ..Options::default()
        })
        .expect("llvmpipe is present wherever this suite runs");
        device.wait_until_warm();
        let scene = lines_page(&mut device, true);
        let mut retained = raster_gpu::RetainedScene::new(scene);
        device
            .render_retained(
                &mut retained,
                &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
                Target::Readback,
            )
            .expect("the fixture is inside every budget");
        let frame = device
            .render_retained(
                &mut retained,
                &Viewport::full(SIDE, SIDE, Affine::scale(1.25, 1.25)),
                Target::Readback,
            )
            .expect("the fixture is inside every budget");
        assert_eq!(
            frame.encode_source(),
            raster_gpu::EncodeSource::RecordReplayed,
            "the plain page replays at a second view, or this test walks it"
        );
        let counters = frame.counters();
        (frame.into_raster().unwrap().into_pixels(), counters)
    };
    let (alone, counters) = replayed(1);
    for threads in COUNTS.into_iter().skip(1) {
        let (divided, also) = replayed(threads);
        assert_eq!(counters, also, "the counters moved at {threads} threads");
        assert!(
            divided == alone,
            "the replayed page drawn on {threads} threads is not the one drawn on one"
        );
    }
}
