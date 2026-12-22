//! The mitre ISO 32000-2 §8.4.3.5 admits, on **all three** backends, against the clause's own
//! arithmetic.
//!
//! §8.4.3.5 bounds one ratio and states it as a formula:
//!
//! > shall impose a maximum on the ratio of the miter length to the line width (see "Figure 15
//! > -Miter length"). When the limit is exceeded, the join is converted from a miter to a bevel.
//!
//! where Issue #154 (published on pdf-issues.pdfa.org) writes *The miter limit shall be a number
//! greater than or equal to 1.0 and* before it.
//!
//! `miterLength / lineWidth = 1 / sin(φ / 2)` for the angle φ between the segments, so a join at or
//! under the limit is drawn to the length its own angle implies and one over it is a bevel. The
//! mitre length spans the whole join — inner crossing to outer crossing — so the **tip sits
//! `(w/2) / sin(φ/2)` from the vertex**, and that is the number every assertion here is written
//! against. Nothing in this file is derived from another renderer: `mutool` and `ghostscript`
//! putting the tip within a few pixels of the same place is evidence that the reading is right, and
//! `poppler` and this tree's own processor drawing a bevel there for its whole life is what
//! `doc/todo/11` §6 was about.
//!
//! # Why all three backends and why this file exists
//!
//! The three strokers answered differently, which makes this trap 2's shape rather than one
//! library's bug: `tiny-skia` bevels every ratio over 90.51 before it reads the limit, while
//! `kurbo` and raster draw the spike. A fix in the backend that was wrong is only half of the
//! answer — the other half is a scene that holds each backend to the clause, so that the day a
//! library changes its mind in either direction, this fails and names which one.
//!
//! Two magnitudes, on purpose (trap 2's fifth instance). The **ratio** is the corpus witness's
//! 166.676, which is above what one stroker draws and inside the `333 M` the file states; and the
//! **coverage** is fractional the whole way, because a spike that long is under a pixel wide over
//! most of its length — so what is asserted is ink against an area rather than a shape against a
//! shape, and a construction that snapped the spike to whole pixels would fail as surely as one
//! that dropped it.
//!
//! `render-raster/examples/mitre_ladder` is the instrument to run when this fails: it prints what
//! each backend draws at every rung from 45° down to 0.2°.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "test code: the page's own coordinates are the small numbers below, and an index over \
              a raster this file sized itself cannot overflow"
)]
#![expect(
    clippy::expect_used,
    reason = "test code: a backend that cannot draw one stroked path onto a 200 x 1200 page is the \
              failure this file exists to report, and it reports it by name"
)]
#![expect(
    clippy::print_stdout,
    reason = "test code: the ink beside the closed form is the measurement, and `--nocapture` is \
              how it is read"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, LineCap, LineJoin, Paint, Path, PathCommand, Point,
    Raster, Rasterizer, Size, Stroke, TargetSpec, Transform,
};
use render_raster::QuorraRasterizer;

/// The page every scene is drawn on: tall enough to contain the tip the clause puts 833 units up.
const PAGE: Size = Size {
    width: 200.0,
    height: 1200.0,
};

/// Where the two segments meet, in page space.
const VERTEX: Point = Point { x: 100.0, y: 100.0 };

/// The line width, which is `LargeMitreLimit.pdf`'s own.
const WIDTH: f32 = 10.0;

/// The limit the corpus witness states, and the one this file uses where a mitre is admitted.
const LIMIT: f32 = 333.0;

/// `LargeMitreLimit.pdf`'s join, reduced to four points and translated so that the tip fits.
///
/// The outgoing segment leaves the vertex 0.9 units sideways over 75 down, so
/// φ = atan(0.9 / 75) = 0.687516°, the ratio is 166.676 — inside `333 M` — and both segments
/// descend from the vertex, which is what makes "ink above the vertex" the wedge's own area with
/// nothing of the stroke's body in it.
fn witness(limit: f32, alpha: f32) -> DisplayList {
    dashed_witness(limit, alpha, &[], 0.0)
}

/// [`witness`] under a dash pattern of §8.4.3.6, which decides whether the join is still a join.
///
/// Measured along the path the vertex sits 85.36 units in — `25√2` along the first segment and 50
/// along the second — so a pattern that has a dash over that length keeps the join and its mitre,
/// and one with a gap there leaves two dash ends and no join at all.
fn dashed_witness(limit: f32, alpha: f32, dash_array: &[f32], dash_phase: f32) -> DisplayList {
    stroked_witness(WIDTH, limit, alpha, (dash_array, dash_phase))
}

/// [`witness`]'s join stroked at `width`, under the dash pattern `dash`.
fn stroked_witness(width: f32, limit: f32, alpha: f32, dash: (&[f32], f32)) -> DisplayList {
    let (dash_array, dash_phase) = dash;
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(75.0, VERTEX.y - 75.0)));
    path.push(PathCommand::LineTo(Point::new(100.0, VERTEX.y - 50.0)));
    path.push(PathCommand::LineTo(VERTEX));
    path.push(PathCommand::LineTo(Point::new(100.9, VERTEX.y - 75.0)));

    let mut list = DisplayList::new(PAGE);
    list.push(Command::Stroke {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width,
            cap: LineCap::Round,
            join: LineJoin::Miter,
            miter_limit: limit,
            dash_array: dash_array.to_vec(),
            dash_phase,
            ..Stroke::default()
        },
        paint: Paint::Solid(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: alpha,
        }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    list
}

/// §8.4.3.5's own arithmetic for the scene above: the angle, the ratio, and the tip's reach.
fn closed_form() -> (f64, f64, f64) {
    let phi = (0.9_f64 / 75.0).atan();
    let ratio = 1.0 / (phi / 2.0).sin();
    (phi, ratio, f64::from(WIDTH) / 2.0 * ratio)
}

/// The ink, in device pixels, above the page-space height `y`.
///
/// Ink rather than coverage: the paint is black at the scene's own alpha over white, so one fully
/// painted pixel is `alpha` and the sum is comparable with an area times that alpha.
fn ink_above(raster: &Raster, y: f32, scale: f32) -> f64 {
    let rows = ((PAGE.height - y) * scale) as u32;
    let mut total = 0.0;
    for row in 0..rows.min(raster.height) {
        let start = (row * raster.width * 4) as usize;
        let end = start + (raster.width * 4) as usize;
        for pixel in raster.data[start..end].as_chunks::<4>().0 {
            total += 1.0 - f64::from(pixel[0]) / 255.0;
        }
    }
    total / f64::from(scale * scale)
}

/// The highest page-space height carrying any ink at all.
fn reaches(raster: &Raster, scale: f32) -> f64 {
    for row in 0..raster.height {
        let start = (row * raster.width * 4) as usize;
        let end = start + (raster.width * 4) as usize;
        if raster.data[start..end]
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] < 255)
        {
            return f64::from(PAGE.height) - f64::from(row) / f64::from(scale);
        }
    }
    0.0
}

/// How far a backend's ink may sit from the wedge's own area, as a fraction of it.
///
/// **Measured rather than chosen**, and the measurement is the surprise: over the whole wedge the
/// three backends land within **0.11%** of the closed form's 4166.97 device pixels at both scales
/// and both alphas, the worst single figure being raster's −0.11% at scale 2.5. An eight-bit
/// raster's rounding cancels along a spike a thousand rows tall, which is what makes this the
/// number to assert rather than the per-row coverage. 2% is eighteen times the worst residual and
/// still fails by the whole quantity on the bevel this file was written for, which puts **nothing**
/// above the vertex.
const TOLERANCE: f64 = 0.02;

/// How short of the clause's tip a backend's last visible ink may fall, in user units.
///
/// The spike ends in a point, so the question is where its coverage drops under one level of 255:
/// at `1/255` of a pixel wide the remaining length is `1 / (2 × 255 × tan(φ/2))` = 0.33 units. The
/// two device backends stop 0.4 and 1.0 short of the tip and the processor 10.4, which is
/// `tiny-skia` quantising a nearly vertical sliver's run to quarter pixels rather than anything
/// this construction states. 20 units is slack of a factor of two on the worst of the three,
/// against a bevel that falls 833 short.
const TIP_SHORTFALL: f64 = 20.0;

/// One backend: its name and a closure that draws a scene with it.
///
/// A closure rather than a `dyn Rasterizer`, because the three rasterisers have three error types
/// and what this file wants from each is one raster or a loud failure.
type Backend = (
    &'static str,
    Box<dyn FnMut(&DisplayList, TargetSpec) -> Raster>,
);

/// The three backends, each built once per scene so that a device is not held across the run.
fn backends() -> Vec<Backend> {
    let mut cpu = render_cpu::CpuRasterizer::new();
    gpu_lock_hook::install();
    let mut raster = QuorraRasterizer::new_headless().expect("a raster device");
    // The hold goes with the device into its closure (ADR 4317).
    let mut gpu =
        gpu_lock::HeldDevice::bring_up("vello-device", render_gpu::GpuRasterizer::new_headless)
            .expect("a vello device");
    vec![
        (
            "processor",
            Box::new(move |list, target| cpu.rasterize(list, target).expect("a cpu raster")),
        ),
        (
            "raster",
            Box::new(move |list, target| raster.rasterize(list, target).expect("a raster raster")),
        ),
        (
            "vello",
            Box::new(move |list, target| {
                gpu.device()
                    .rasterize(list, target)
                    .expect("a vello raster")
            }),
        ),
    ]
}

/// The mitre a `333 M` admits is drawn to the length its own angle implies, on every backend.
///
/// At two scales, one of them fractional so that the join and the tip land between device pixels:
/// a construction that snapped either would pass at scale 1 and fail here.
#[test]
fn every_backend_draws_the_mitre_the_limit_admits() {
    let (phi, ratio, reach) = closed_form();
    println!(
        "phi {:.6}° ratio {ratio:.4} tip {reach:.3} above the join",
        phi.to_degrees()
    );
    // The wedge is a triangle of half-angle φ/2 and height `reach`, so its area is
    // `reach² tan(φ/2)`; both segments descend from the vertex, so nothing else is up there.
    let area = reach * reach * (phi / 2.0).tan();

    for scale in [1.0_f32, 2.5] {
        for alpha in [1.0_f32, 0.6] {
            let list = witness(LIMIT, alpha);
            let target = TargetSpec::for_page(&list, scale, 1 << 30).expect("a valid target");
            for (name, draw) in &mut backends() {
                let raster = draw(&list, target);
                let ink = ink_above(&raster, VERTEX.y, scale);
                let expected = area * f64::from(alpha);
                let reached = reaches(&raster, scale) - f64::from(VERTEX.y);
                println!(
                    "  scale {scale} alpha {alpha} {name:>9}: ink {ink:9.2} of {expected:9.2} \
                     ({:+.2}%), reaches {reached:8.2} of {reach:.2}",
                    (ink / expected - 1.0) * 100.0
                );
                assert!(
                    (ink / expected - 1.0).abs() < TOLERANCE,
                    "{name} at scale {scale} alpha {alpha}: {ink:.2} of the wedge's own \
                     {expected:.2} device pixels"
                );
                assert!(
                    reached > reach - TIP_SHORTFALL,
                    "{name} at scale {scale} alpha {alpha}: the mitre reaches {reached:.2} where \
                     §8.4.3.5 puts its tip at {reach:.2}"
                );
            }
        }
    }
}

/// A ratio over the file's own limit is a bevel, which puts nothing above the join.
///
/// The discrimination in the other direction, and the reason this is not "draw a spike whenever a
/// join is sharp": with the same geometry and a limit of 100 the clause converts the join, and a
/// backend that drew the mitre anyway would be as wrong as one that never drew it.
#[test]
fn every_backend_bevels_a_ratio_over_the_limit() {
    let (_, ratio, reach) = closed_form();
    let list = witness(100.0, 1.0);
    assert!(
        ratio > 100.0,
        "the scene's own ratio has to exceed the limit"
    );
    let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("a valid target");
    for (name, draw) in &mut backends() {
        let raster = draw(&list, target);
        // The bevel's own outer corner sits a hundredth of a unit above the vertex, so the honest
        // bound is a fraction of a pixel rather than nothing at all.
        let ink = ink_above(&raster, VERTEX.y + 1.0, 1.0);
        println!("  {name:>9}: {ink:.4} device pixels above the join, tip would be at {reach:.1}");
        assert!(
            ink < 1.0,
            "{name} draws {ink:.4} device pixels above a join §8.4.3.5 converts to a bevel"
        );
    }
}

/// The patterns that keep the join: a dash from 70 to 120 runs over the vertex at 85.36 under
/// both, and the second states a zero-length dash besides, whose round cap §8.5.3.2 draws as a dot
/// — which is a separate route through the processor's dasher. Neither dot nor dash end reaches
/// above the vertex, so the ink there is still the wedge's own.
const PATTERNS_OVER_THE_JOIN: [&[f32]; 2] = [&[60.0, 10.0], &[50.0, 10.0, 0.0, 10.0]];

/// A dash that runs over a join keeps it, and §8.4.3.5 draws its mitre as it does on a solid line.
///
/// ISO 32000-2 §8.4.3.6:
///
/// > The ends of each dash shall be treated with the current line cap style, and corners within
/// > dashes shall be treated with the current line join style.
///
/// So a corner a dash spans is §8.4.3.5's mitre exactly as on a solid line, and its 166.676 ratio
/// is inside `333 M`. A construction that declines the mitre under any pattern leaves `tiny-skia`'s
/// stroker to bevel it, as it bevels every ratio past 90.51.
#[test]
fn every_backend_draws_the_mitre_inside_a_dash() {
    let (phi, _, reach) = closed_form();
    let area = reach * reach * (phi / 2.0).tan();
    for pattern in PATTERNS_OVER_THE_JOIN {
        for scale in [1.0_f32, 2.5] {
            let list = dashed_witness(LIMIT, 1.0, pattern, 0.0);
            let target = TargetSpec::for_page(&list, scale, 1 << 30).expect("a valid target");
            for (name, draw) in &mut backends() {
                let raster = draw(&list, target);
                let ink = ink_above(&raster, VERTEX.y, scale);
                let reached = reaches(&raster, scale) - f64::from(VERTEX.y);
                println!(
                    "  {pattern:?} scale {scale} {name:>9}: ink {ink:9.2} of {area:9.2} ({:+.2}%), \
                     reaches {reached:8.2} of {reach:.2}",
                    (ink / area - 1.0) * 100.0
                );
                assert!(
                    (ink / area - 1.0).abs() < TOLERANCE,
                    "{name} under {pattern:?} at scale {scale}: {ink:.2} of the wedge's own \
                     {area:.2} device pixels"
                );
                assert!(
                    reached > reach - TIP_SHORTFALL,
                    "{name} under {pattern:?} at scale {scale}: the mitre reaches {reached:.2} \
                     where §8.4.3.5 puts its tip at {reach:.2}"
                );
            }
        }
    }
}

/// A gap over the vertex leaves two dash ends and no join, so nothing is drawn above it.
///
/// The discrimination the test above needs, from the same clause's NOTE — "\[i]f a corner is not
/// contained within any dashed segment the corner is not painted" — since a construction that
/// walked the undashed path would put the same mitre here, at a vertex the pattern removed.
#[test]
fn no_backend_draws_a_mitre_where_a_gap_removes_the_join() {
    // The dash from 0 to 80 ends 5.36 units short of the vertex and the next begins 4.64 past it.
    let list = dashed_witness(LIMIT, 1.0, &[80.0, 10.0], 0.0);
    let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("a valid target");
    for (name, draw) in &mut backends() {
        let raster = draw(&list, target);
        let ink = ink_above(&raster, VERTEX.y + 1.0, 1.0);
        println!("  {name:>9}: {ink:.4} device pixels above a vertex the pattern cut away");
        assert!(
            ink < 1.0,
            "{name} draws {ink:.4} device pixels above a vertex §8.4.3.6's gap removed"
        );
    }
}

/// How far a backend's ink may sit from the wedge's own area on a stroke under one device pixel.
///
/// Measured, at widths 0.3 and 0.6 and scales 1 and 1.5: the processor and raster land within
/// 0.41% of the closed form, Vello between −19.3% and +17.6%, its own coverage of a sliver
/// that is a fraction of a pixel wide over its whole length. A quarter is that worst figure with
/// a little slack, and it still fails by the whole quantity on the join a hairline would draw,
/// which has none (`doc/todo/11` item 6).
const SUB_PIXEL_TOLERANCE: f64 = 0.25;

/// The mitre of a stroke under one device pixel is drawn too, on every backend.
///
/// §8.4.3.5 states the ratio against the line width and has no width below which a join stops
/// being one, and §10.7.4's "no shape ever disappears" is about exactly this size of mark. A
/// stroker that drew such a stroke as a hairline — which has no joins at all — would put nothing
/// above the vertex, where the clause puts a spike 166.676 half-widths long.
#[test]
fn every_backend_draws_the_mitre_of_a_stroke_under_one_device_pixel() {
    let (phi, ratio, _) = closed_form();
    for width in [0.3_f32, 0.6] {
        let reach = f64::from(width) / 2.0 * ratio;
        let area = reach * reach * (phi / 2.0).tan();
        for scale in [1.0_f32, 1.5] {
            assert!(
                width * scale < 1.0,
                "the scene's stroke has to be under one device pixel"
            );
            let list = stroked_witness(width, LIMIT, 1.0, (&[], 0.0));
            let target = TargetSpec::for_page(&list, scale, 1 << 30).expect("a valid target");
            for (name, draw) in &mut backends() {
                let raster = draw(&list, target);
                let ink = ink_above(&raster, VERTEX.y, scale);
                let reached = reaches(&raster, scale) - f64::from(VERTEX.y);
                println!(
                    "  width {width} scale {scale} {name:>9}: ink {ink:7.3} of {area:7.3} \
                     ({:+.2}%), reaches {reached:6.2} of {reach:.2}",
                    (ink / area - 1.0) * 100.0
                );
                assert!(
                    (ink / area - 1.0).abs() < SUB_PIXEL_TOLERANCE,
                    "{name} at width {width} scale {scale}: {ink:.3} of the wedge's own {area:.3} \
                     device pixels"
                );
                // The spike is under one level of 255 for its last `1 / (2 × 255 × tan(φ/2))`,
                // 0.33 units; Vello stops 1.0 short, so 2 units is twice the worst.
                assert!(
                    reached > reach - 2.0,
                    "{name} at width {width} scale {scale}: the mitre reaches {reached:.2} where \
                     §8.4.3.5 puts its tip at {reach:.2}"
                );
            }
        }
    }
}

/// A rectangle whose last line returns to its start before `h` is the rectangle `h` closes.
///
/// ISO 32000-2 §8.5.2.1 closes a subpath with "a straight line segment from the current point to
/// the starting point", and there is no length left to append where the path is back already. So
/// both corners at the start are one join of two sides at right angles, and no mitre of a segment
/// without a direction stands out from it — which is what `pdf_render::stroked_bounds` may rest on.
#[test]
fn every_backend_makes_one_join_where_a_path_closes_at_its_own_start() {
    let rectangle = |returned: bool| {
        let corners = [(60.3, 60.3), (140.3, 60.3), (140.3, 110.3), (60.3, 110.3)];
        let mut path = Path::new();
        for (index, (x, y)) in corners.into_iter().enumerate() {
            let at = Point::new(x, y);
            path.push(if index == 0 {
                PathCommand::MoveTo(at)
            } else {
                PathCommand::LineTo(at)
            });
        }
        if returned {
            path.push(PathCommand::LineTo(Point::new(60.3, 60.3)));
        }
        path.push(PathCommand::Close);
        let mut list = DisplayList::new(PAGE);
        list.push(Command::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width: WIDTH,
                join: LineJoin::Miter,
                miter_limit: 10.0,
                ..Stroke::default()
            },
            paint: Paint::Solid(Color::BLACK),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        list
    };
    for scale in [1.0_f32, 1.5] {
        let (closed, returned) = (rectangle(false), rectangle(true));
        let target = TargetSpec::for_page(&closed, scale, 1 << 30).expect("a valid target");
        for (name, draw) in &mut backends() {
            let (closed, returned) = (draw(&closed, target), draw(&returned, target));
            let furthest = closed
                .data
                .iter()
                .zip(&returned.data)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(
                furthest.is_some_and(|levels| levels <= 1),
                "{name} at scale {scale}: the two rectangles part by {furthest:?} levels"
            );
        }
    }
}
