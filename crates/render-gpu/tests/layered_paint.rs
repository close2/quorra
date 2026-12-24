//! What a mark drawn inside a layer of its own keeps of its paint: a soft mask's object its blend
//! mode (ISO 32000-2 §11.3.5, §11.6.4.3; ADR 9879), and a stroke the colours of the shading it
//! takes (§8.7.4.5.4, ADR 9880).

#![expect(
    clippy::expect_used,
    reason = "test code: a target or a scene refused is a failed test"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Ramp,
    Raster, Rasterizer, Shading, ShadingKind, Size, SoftMask, SoftMaskId, SoftMaskKind, Stroke,
    TargetSpec, Transform,
};
use render_gpu::GpuRasterizer;

/// The page's side, in units and in pixels.
const SIDE: u16 = 100;

/// The whole page filled with `paint`.
fn page(paint: Paint, mask: Option<SoftMaskId>, blend: BlendMode) -> Command {
    let side = f32::from(SIDE);
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(0.0, 0.0)));
    path.push(PathCommand::LineTo(Point::new(side, 0.0)));
    path.push(PathCommand::LineTo(Point::new(side, side)));
    path.push(PathCommand::LineTo(Point::new(0.0, side)));
    path.push(PathCommand::Close);
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask,
        blend,
    }
}

/// A list of a page a hundred units square.
fn list() -> DisplayList {
    DisplayList::new(Size::new(f32::from(SIDE), f32::from(SIDE)))
}

fn drawn(backend: &mut GpuRasterizer, list: &DisplayList) -> Raster {
    let target = TargetSpec::for_page(list, 1.0, 1 << 20).expect("a valid target");
    backend
        .rasterize(list, target)
        .expect("the scene is supported")
}

/// §11.3.6's formula at one pixel: a grey of 0.5 multiplied into a grey of 0.5 is 0.25, and a mask
/// of one half takes the page half way there from 0.5, to 0.375, which is 95.6 of 255. Drawn
/// under Normal the same mark is the page's own grey, 127.5.
#[test]
fn a_blend_mode_holds_under_a_soft_mask() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut backend = GpuRasterizer::new_headless().expect("a headless adapter");
    let grey = Color::rgb(0.5, 0.5, 0.5);
    let mut list = list();
    let half = list
        .add_soft_mask(SoftMask {
            commands: vec![page(
                Paint::Solid(Color::rgba(0.0, 0.0, 0.0, 0.5)),
                None,
                BlendMode::Normal,
            )],
            kind: SoftMaskKind::Alpha,
            transfer: None,
            luminance: None,
            black: None,
        })
        .expect("one mask");
    list.push(page(Paint::Solid(grey), None, BlendMode::Normal));
    list.push(page(Paint::Solid(grey), Some(half), BlendMode::Multiply));
    let raster = drawn(&mut backend, &list);
    let got = raster.data[(50 * usize::from(SIDE) + 50) * 4];
    assert!((95..=97).contains(&got), "{got}");
}

/// A pixel a stroke and a fill both cover whole owes one colour, since the shading's value at a
/// point does not depend on the operator that paints it (§8.7.4.1).
#[test]
fn a_stroke_and_a_fill_take_one_colour_from_a_cone() {
    let _gpu = gpu_lock::Hold::unless_software("vello-device");
    let mut backend = GpuRasterizer::new_headless().expect("a headless adapter");
    let side = f32::from(SIDE);
    let mut line = Path::new();
    line.push(PathCommand::MoveTo(Point::new(0.0, side / 2.0)));
    line.push(PathCommand::LineTo(Point::new(side, side / 2.0)));
    for extend in [(true, true), (false, false)] {
        // Circles of radii 20 and 5 whose centres are forty units apart: neither contains the
        // other.
        let cone = Paint::Shading(Arc::new(Shading {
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
        }));
        let mut filled = list();
        filled.push(page(cone.clone(), None, BlendMode::Normal));
        let mut stroked = list();
        stroked.push(Command::Stroke {
            path: Arc::new(line.clone()),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width: side,
                ..Stroke::default()
            },
            paint: cone,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
        let (one, other) = (drawn(&mut backend, &stroked), drawn(&mut backend, &filled));
        let worst = one
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(worst <= Some(1), "{extend:?}: {worst:?}");
    }
}
