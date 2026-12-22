//! A shape with no area is marked whatever fills it: ISO 32000-2 §10.7.4, ADR 9687.
//!
//! # What the expected values come from
//!
//! `zero_area_fill.rs` has the reading for a solid colour: "[t]his ensures that no shape ever
//! disappears", so a rectangle of no height is one device pixel of ink per device pixel of its
//! length. The clause speaks of the shape alone, and §8.7.4.1 lets a shading pattern be what "f
//! (fill)" paints it with. Each shading here is black at every point of the page, so each leaves
//! the ink the solid black leaves, whichever way this backend evaluates it: a gradient of the
//! library's for an axial shading, and samples of its own for a shading with a `/Background` or an
//! `/AntiAlias`, for a radial one whose circles make a cone, and for a mesh.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a rasteriser that refuses one of these scenes should fail loudly, and \
              the arithmetic is over a raster of known size"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, Corners, DisplayList, FillRule, Paint, Path, PathCommand, Point,
    Ramp, Rasterizer as _, Shading, ShadingKind, Size, TargetSpec, Transform, Triangle,
};
use render_cpu::CpuRasterizer;

/// The page's side, in units and in pixels.
const SIDE: f32 = 100.0;

/// A shading of `kind`, in the page's own space.
fn shading(kind: ShadingKind, background: Option<Color>, anti_alias: bool) -> Paint {
    Paint::Shading(Arc::new(Shading {
        kind: Arc::new(kind),
        transform: Transform::IDENTITY,
        background,
        anti_alias,
    }))
}

/// An axial shading of `colour` along the page's width.
fn axial(colour: Color) -> ShadingKind {
    ShadingKind::Axial {
        start: Point::new(0.0, 0.0),
        end: Point::new(SIDE, 0.0),
        ramp: Ramp::sample(|_| colour),
        extend: (true, true),
    }
}

/// Two circles of one radius with their centres apart, so that neither contains the other
/// (§8.7.4.5.4's NOTE 3); extended both ways they cover the page's middle forty rows.
fn cone() -> ShadingKind {
    ShadingKind::Radial {
        start: Point::new(0.0, SIDE / 2.0),
        start_radius: 20.0,
        end: Point::new(SIDE, SIDE / 2.0),
        end_radius: 20.0,
        ramp: Ramp::sample(|_| Color::BLACK),
        extend: (true, true),
    }
}

/// Two black triangles that are the page.
fn mesh() -> ShadingKind {
    let corner = |x: f32, y: f32| Point::new(x * SIDE, y * SIDE);
    let triangle = |points: [Point; 3]| Triangle {
        points,
        corners: Corners::Colours([Color::BLACK; 3]),
    };
    ShadingKind::Mesh {
        triangles: Arc::from(vec![
            triangle([corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)]),
            triangle([corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)]),
        ]),
        patches: None,
        ramp: None,
    }
}

/// Every way this backend paints a black shading.
fn blacks() -> [(&'static str, Paint); 5] {
    [
        ("axial", shading(axial(Color::BLACK), None, false)),
        (
            "axial with /Background",
            shading(axial(Color::BLACK), Some(Color::BLACK), false),
        ),
        (
            "axial with /AntiAlias",
            shading(axial(Color::BLACK), None, true),
        ),
        ("cone", shading(cone(), None, false)),
        ("mesh", shading(mesh(), None, false)),
    ]
}

/// `x y w h re`.
fn re(x: f32, y: f32, width: f32, height: f32) -> [PathCommand; 5] {
    [
        PathCommand::MoveTo(Point::new(x, y)),
        PathCommand::LineTo(Point::new(x + width, y)),
        PathCommand::LineTo(Point::new(x + width, y + height)),
        PathCommand::LineTo(Point::new(x, y + height)),
        PathCommand::Close,
    ]
}

/// The red channel of `commands` filled with `paint` over white, at one pixel a unit.
fn reds(commands: &[PathCommand], paint: Paint) -> Vec<u8> {
    let mut path = Path::new();
    path.extend(commands);
    let mut list = DisplayList::new(Size::new(SIDE, SIDE));
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a valid target");
    let raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the scene is supported");
    raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| pixel[0])
        .collect()
}

/// Darkness, in black pixels.
fn ink(reds: &[u8]) -> f64 {
    reds.iter().map(|&red| f64::from(255 - red) / 255.0).sum()
}

/// `10 50.5 80 0 re f`, eighty pixels long and no pixel high.
#[test]
fn a_rectangle_of_no_height_is_marked_in_every_shading() {
    for (name, paint) in blacks() {
        let got = ink(&reds(&re(10.0, 50.5, 80.0, 0.0), paint));
        assert!(
            (got - 80.0).abs() < 1.0,
            "{name}: {got} pixels of ink where the shape is 80 long"
        );
    }
}

/// A line across the page's axes that encloses nothing, whose mark is a band one pixel wide along
/// it: `√2 · 30` pixels of it, less nothing the shading's samples do not reach.
#[test]
fn a_slanted_line_filled_is_marked_in_every_shading() {
    let slanted = [
        PathCommand::MoveTo(Point::new(35.25, 35.0)),
        PathCommand::LineTo(Point::new(65.25, 65.0)),
        PathCommand::Close,
    ];
    let expected = ink(&reds(&slanted, Paint::Solid(Color::BLACK)));
    assert!(expected > 40.0, "the solid colour marks it: {expected}");
    for (name, paint) in blacks() {
        let got = ink(&reds(&slanted, paint));
        assert!(
            (got - expected).abs() < 1.0,
            "{name}: {got} pixels of ink where the solid colour leaves {expected}"
        );
    }
}

/// A thousandth of a pixel high: under one level of 255, so its area alone is no ink at all, and
/// the least the raster can hold is one level in each of the eighty pixels it lies in.
#[test]
fn a_rectangle_under_the_rasters_quantum_is_marked_in_every_shading() {
    for (name, paint) in blacks() {
        let row = reds(&re(10.0, 50.5, 80.0, 0.001), paint);
        let marked = row.iter().filter(|red| **red < 255).count();
        assert!(
            (80..=82).contains(&marked),
            "{name}: {marked} pixels are marked where the shape lies in 80"
        );
    }
}

/// §11.6.2 holds for a shading drawn as samples too: a collapsed subpath inside the area it is
/// part of adds nothing to a translucent one.
#[test]
fn a_translucent_sampled_shading_covers_a_collapsed_subpath_once() {
    let mut shape = re(10.0, 10.0, 60.0, 60.0).to_vec();
    shape.extend(re(20.0, 40.5, 40.0, 0.0));
    let half = Color::rgba(0.0, 0.0, 0.0, 0.5);
    let drawn = reds(&shape, shading(axial(half), None, true));
    // Page ordinate 40.5 is device row 59 of a hundred.
    let across = &drawn[59 * 100 + 11..59 * 100 + 69];
    assert!(
        across.iter().all(|red| (126..=129).contains(red)),
        "one object at one alpha is one level: {across:?}"
    );
}
