//! The blend circle a point of a radial shading takes its colour from, as the device's own shader
//! finds it (ISO 32000-2 §8.7.4.5.4, ADR 9880).
//!
//! The clause paints the circles in order of increasing `s`, each over the ones before it, so a
//! point takes the last circle that passes through it. A circle past an end the shading does not
//! extend is not painted, and there is none whose radius would be negative.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "small bounded target and explicit setup assertions"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Ramp,
    Rasterizer as _, Shading, ShadingKind, Size, Stroke, TargetSpec, Transform,
};
use render_raster::QuorraRasterizer;

/// The page's side, in units and in pixels.
const SIDE: f32 = 100.0;

/// The whole page, filled with `paint`.
fn filled(paint: Paint) -> Command {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
    path.push(PathCommand::LineTo(Point::new(SIDE, 0.0)));
    path.push(PathCommand::LineTo(Point::new(SIDE, SIDE)));
    path.push(PathCommand::LineTo(Point::new(0.0, SIDE)));
    path.push(PathCommand::Close);
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// The whole page, painted by one line as wide as the page is high.
fn stroked(paint: Paint) -> Command {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(0.0, SIDE / 2.0)));
    path.push(PathCommand::LineTo(Point::new(SIDE, SIDE / 2.0)));
    Command::Stroke {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width: SIDE,
            ..Stroke::default()
        },
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// Circles about two points of the row the page's middle is, red at the first and blue at the
/// second.
fn radial(start: (f32, f32), end: (f32, f32), extend: (bool, bool)) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(ShadingKind::Radial {
            start: Point::new(start.0, SIDE / 2.0),
            start_radius: start.1,
            end: Point::new(end.0, SIDE / 2.0),
            end_radius: end.1,
            ramp: Ramp::sample(|t| Color::rgb(1.0 - t, 0.0, t)),
            extend,
        }),
        transform: Transform::IDENTITY,
        background: None,
        anti_alias: false,
    }))
}

/// The pixel of the middle row in `column`, with `command` over a white page.
fn at(command: Command, column: usize) -> [u8; 3] {
    let mut list = DisplayList::new(Size::new(SIDE, SIDE));
    list.push(filled(Paint::Solid(Color::WHITE)));
    list.push(command);
    let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a valid target");
    let mut backend = QuorraRasterizer::new_headless().expect("a headless adapter");
    let raster = backend
        .rasterize(&list, target)
        .expect("the scene is supported");
    let first = (49 * raster.width as usize + column) * 4;
    [
        raster.data[first],
        raster.data[first + 1],
        raster.data[first + 2],
    ]
}

/// Asserts the ramp's colour at `s`, within three levels: the row's centres lie half a unit off the
/// circles' axis, which moves `s` by less than a hundredth.
fn holds(got: [u8; 3], s: f32, case: &str) {
    let expected = [255.0 * (1.0 - s), 0.0, 255.0 * s];
    for (got, expected) in got.into_iter().zip(expected) {
        assert!(
            (f32::from(got) - expected).abs() <= 3.0,
            "{case}: {got} for {expected}"
        );
    }
}

/// Centres at 30 and 70, radii 20 and 5. Column 72's centre is 42.5 past the first, so it lies on
/// the circles with `42.5 − 40s = 20 − 15s`, which is `s = 0.9`, and `40s − 42.5 = 20 − 15s`, which
/// is past 1. Where the end is not extended the second is not painted, and the first shows.
#[test]
fn a_circle_an_unextended_end_leaves_out_hides_nothing() {
    gpu_lock_hook::install();
    let cone = |extend| radial((30.0, 20.0), (70.0, 5.0), extend);
    for (paint, case) in [
        (stroked as fn(Paint) -> Command, "stroked"),
        (filled, "filled"),
    ] {
        holds(at(paint(cone((false, false))), 72), 0.9, case);
        holds(at(paint(cone((true, true))), 72), 1.0, case);
    }
}

/// Centres at 30 and 50, radii 20 and 0: every circle touches the others at 50, and past `s = 1`
/// there is none, extended or not. Column 40's centre is 10.5 past the first, on the circle with
/// `20s − 10.5 = 20 − 20s`, and column 70 lies outside them all.
#[test]
fn a_point_outside_circles_that_touch_is_not_painted() {
    gpu_lock_hook::install();
    let nested = || radial((30.0, 20.0), (50.0, 0.0), (true, true));
    for (paint, case) in [
        (stroked as fn(Paint) -> Command, "stroked"),
        (filled, "filled"),
    ] {
        holds(at(paint(nested()), 40), 0.7625, case);
        assert_eq!(at(paint(nested()), 70), [255; 3], "{case}");
    }
}
