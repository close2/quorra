//! A stroke painted with a radial shading whose circles make a cone takes the colour a fill of the
//! same shading takes there — ISO 32000-2 §8.7.4.5.4, ADR 9880.
//!
//! §8.7.4.1 lets a shading pattern paint with "S (stroke)" as with "f (fill)", so the shading's
//! colour at a point does not depend on the operator, and a pixel both cover whole owes one colour.
//! The clause gives a point on two blend circles that of the last painted: the greatest value of
//! `s` whose circle the extensions allow.

#![expect(
    clippy::expect_used,
    reason = "test code: a rasteriser that refuses one of these scenes should fail loudly"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Ramp,
    Rasterizer as _, Shading, ShadingKind, Size, Stroke, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;

/// The page's side, in units and in pixels.
const SIDE: u16 = 100;

/// Circles of radii 20 and 5 whose centres are forty units apart, so neither contains the other,
/// red at the first and blue at the second.
fn cone(extend: (bool, bool)) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(ShadingKind::Radial {
            start: Point::new(30.0, 50.0),
            start_radius: 20.0,
            end: Point::new(70.0, 50.0),
            end_radius: 5.0,
            ramp: Ramp::sample(|t| Color::rgb(1.0 - t, 0.0, t)),
            extend,
        }),
        transform: Transform::IDENTITY,
        background: None,
        anti_alias: false,
    }))
}

/// The page with `command` on it, as rows of pixels.
fn drawn(command: Command) -> Vec<[u8; 4]> {
    let side = f32::from(SIDE);
    let mut list = DisplayList::new(Size::new(side, side));
    list.push(command);
    let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the scene is supported");
    raster.data.as_chunks::<4>().0.to_vec()
}

#[test]
fn a_stroke_and_a_fill_take_one_colour_from_a_cone() {
    let side = f32::from(SIDE);
    for extend in [(true, true), (true, false), (false, true), (false, false)] {
        // A line the page's height wide, and a square the page's size.
        let mut line = Path::new();
        line.push(PathCommand::MoveTo(Point::new(0.0, side / 2.0)));
        line.push(PathCommand::LineTo(Point::new(side, side / 2.0)));
        let mut square = Path::new();
        square.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
        square.push(PathCommand::LineTo(Point::new(side, 0.0)));
        square.push(PathCommand::LineTo(Point::new(side, side)));
        square.push(PathCommand::LineTo(Point::new(0.0, side)));
        square.push(PathCommand::Close);
        let stroked = drawn(Command::Stroke {
            path: Arc::new(line),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width: side,
                ..Stroke::default()
            },
            paint: cone(extend),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let filled = drawn(Command::Fill {
            path: Arc::new(square),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: cone(extend),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let worst = stroked
            .iter()
            .zip(&filled)
            .enumerate()
            .map(|(at, (one, other))| {
                let apart = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b)).max();
                (apart, at, one, other)
            })
            .max()
            .expect("a page of pixels");
        assert!(worst.0 <= Some(1), "{extend:?}: {worst:?}");
    }
}
