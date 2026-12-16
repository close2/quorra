//! ISO 32000-2 §8.4.3.6 places each dash at its distance *along the path*, and §8.5.3.2 paints a
//! zero-length dash's caps: under a round cap `[0 1] 0 d` is a dot every unit of arc length. The
//! position of the thirteenth dot on a circle is therefore the point at arc length 12, which the
//! circle's closed form gives, at whatever scale the page is drawn.
//!
//! A circle of radius 2 units drawn at 50 pixels a unit is measured short by an arc-length
//! measure that stops at half a *path unit* of flatness, and every dot after the first then
//! lands early: the thirteenth by about a third of a unit, 16 pixels. The same dots under
//! `[0.001 0.999]`, which the clause makes all but identical, are dashed at the device's
//! resolution, so the two patterns are drawn here and their dots compared as well.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::expect_used,
    reason = "test code: the scene is bounded to a 6-unit page and a 300-pixel raster, and a \
              rasteriser that refuses this supported scene should fail loudly"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, LineCap, Paint, Path, PathCommand, Point, Raster,
    Rasterizer, Size, Stroke, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;

/// The page's side in units, and the pixels a unit is drawn at.
const SIDE: f64 = 6.0;
const SCALE: f64 = 50.0;
/// The circle's centre and radius, in page units.
const CENTRE: (f64, f64) = (3.0, 3.0);
const RADIUS: f64 = 2.0;

/// A circle of `RADIUS` about `CENTRE` as four cubics, counter-clockwise from angle 0, each
/// quarter with the usual control distance `4/3·(√2 − 1)` of the radius.
fn circle() -> Path {
    let kappa = 4.0 / 3.0 * (2.0_f64.sqrt() - 1.0) * RADIUS;
    let at = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        (CENTRE.0 + RADIUS * cos, CENTRE.1 + RADIUS * sin)
    };
    let point = |(x, y): (f64, f64)| Point::new(x as f32, y as f32);
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(point(at(0.0))));
    for quarter in 0..4 {
        let start = f64::from(quarter) * std::f64::consts::FRAC_PI_2;
        let end = start + std::f64::consts::FRAC_PI_2;
        let (from, to) = (at(start), at(end));
        // The tangent at angle θ of a counter-clockwise circle is (−sin θ, cos θ).
        let first = (from.0 - kappa * start.sin(), from.1 + kappa * start.cos());
        let second = (to.0 + kappa * end.sin(), to.1 - kappa * end.cos());
        path.push(PathCommand::CurveTo(point(first), point(second), point(to)));
    }
    path
}

fn dotted(dash_array: Vec<f32>) -> Raster {
    let mut list = DisplayList::new(Size {
        width: SIDE as f32,
        height: SIDE as f32,
    });
    list.push(Command::Stroke {
        path: Arc::new(circle()),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width: 0.2,
            cap: LineCap::Round,
            dash_array,
            dash_phase: 0.0,
            ..Stroke::default()
        },
        paint: Paint::Solid(Color::BLACK),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let target = TargetSpec::for_page(&list, SCALE as f32, 1 << 22).expect("a valid target");
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the CPU backend strokes a dashed circle")
}

/// The device point of the circle at arc length `length` from its start: angle `length / r`,
/// the page's `y` turned down.
fn on_the_circle(length: f64) -> (f64, f64) {
    let angle = length / RADIUS;
    let (sin, cos) = angle.sin_cos();
    (
        (CENTRE.0 + RADIUS * cos) * SCALE,
        (SIDE - (CENTRE.1 + RADIUS * sin)) * SCALE,
    )
}

/// The ink-weighted centroid of the pixels within `reach` of `near`, and their ink in pixels.
/// The dots stand a unit, 50 pixels, apart and are 10 across, and the thirteenth stands 0.57
/// units, 28 pixels, before the circle's end, where the first dot is: a reach of 20 holds one.
fn dot_near(raster: &Raster, near: (f64, f64), reach: f64) -> ((f64, f64), f64) {
    let (mut ink, mut x, mut y) = (0.0, 0.0, 0.0);
    for row in 0..raster.height {
        for column in 0..raster.width {
            let centre = (f64::from(column) + 0.5, f64::from(row) + 0.5);
            if (centre.0 - near.0).hypot(centre.1 - near.1) > reach {
                continue;
            }
            let at = ((row * raster.width + column) * 4) as usize;
            let red = raster.data.get(at).copied().expect("a pixel of the raster");
            let here = f64::from(255 - red) / 255.0;
            ink += here;
            x += here * centre.0;
            y += here * centre.1;
        }
    }
    assert!(ink > 0.0, "no dot near {near:?}");
    ((x / ink, y / ink), ink)
}

#[test]
fn a_zero_length_dash_along_a_magnified_curve_is_placed_by_its_arc_length() {
    let expected = on_the_circle(12.0);
    let zero = dotted(vec![0.0, 1.0]);
    let (dot, ink) = dot_near(&zero, expected, 20.0);
    // §8.5.3.2: the round caps of the zero-length dash are painted, a disc of the line's width,
    // 10 pixels across: about 78.5 pixels of ink.
    assert!(
        ink > 60.0,
        "the 13th dot's caps are painted: {ink} pixels of ink"
    );
    let off = (dot.0 - expected.0).hypot(dot.1 - expected.1);
    assert!(
        off < 1.0,
        "the 13th dot lies at arc length 12, {expected:?}; it is drawn at {dot:?}, {off} pixels away"
    );

    let short = dotted(vec![0.001, 0.999]);
    let (other, _) = dot_near(&short, expected, 20.0);
    let apart = (dot.0 - other.0).hypot(dot.1 - other.1);
    assert!(
        apart < 1.0,
        "[0 1] and [0.001 0.999] put the 13th dot within a pixel of each other: {dot:?} and \
         {other:?}"
    );
}
