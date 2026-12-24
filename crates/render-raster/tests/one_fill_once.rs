//! A fill whose collapsed subpath lies inside its own area meets the page once: ISO 32000-2
//! §11.6.2, ADR 9686.
//!
//! > Portions of an object shall not be composited with one another, even if they are described
//! > in a way that would seem to cause overlaps
//!
//! §10.7.4 gives the subpath of no height a line one pixel wide, which is a portion of the same
//! fill as the square around it.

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
    BlendMode, Color, Command, DisplayList, FillRule, LineCap, Paint, Path, PathCommand, Point,
    Raster, Rasterizer, Size, SoftMask, SoftMaskKind, Stroke, TargetSpec, Transform,
};
use render_raster::QuorraRasterizer;

/// The page's side, in units and in pixels.
const SIDE: f32 = 80.0;

/// `x y w h re`.
fn re(path: &mut Path, x: f32, y: f32, width: f32, height: f32) {
    path.push(PathCommand::MoveTo(Point::new(x, y)));
    path.push(PathCommand::LineTo(Point::new(x + width, y)));
    path.push(PathCommand::LineTo(Point::new(x + width, y + height)));
    path.push(PathCommand::LineTo(Point::new(x, y + height)));
    path.push(PathCommand::Close);
}

/// `path` filled with `colour` under `blend`.
fn fill(path: Path, colour: Color, blend: BlendMode) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(colour),
        clip: None,
        mask: None,
        blend,
    }
}

/// `10 10 40 40 re 20 30.25 50 0 re f` in black at alpha one half, over a white page.
fn scene(blend: BlendMode) -> DisplayList {
    let mut list = DisplayList::new(Size::new(SIDE, SIDE));
    let mut page = Path::new();
    re(&mut page, 0.0, 0.0, SIDE, SIDE);
    list.push(fill(page, Color::WHITE, BlendMode::Normal));
    let mut ruled = Path::new();
    re(&mut ruled, 10.0, 10.0, 40.0, 40.0);
    re(&mut ruled, 20.0, 30.25, 50.0, 0.0);
    list.push(fill(ruled, Color::rgba(0.0, 0.0, 0.0, 0.5), blend));
    list
}

/// An object in opaque black over a white page, under an alpha soft mask of one half: [`scene`]'s
/// ruled square, or where `stroked` a line across the page with a dot on it.
///
/// §11.3.7.2 multiplies the mask's value into the object's shape, so the object is black at one
/// half and its portions are laid down once (ADR 9879).
fn masked_scene(stroked: bool) -> DisplayList {
    let page = || {
        let mut page = Path::new();
        re(&mut page, 0.0, 0.0, SIDE, SIDE);
        page
    };
    let mut list = DisplayList::new(Size::new(SIDE, SIDE));
    let half = Color::rgba(0.0, 0.0, 0.0, 0.5);
    let mask = list
        .add_soft_mask(SoftMask {
            commands: vec![fill(page(), half, BlendMode::Normal)],
            kind: SoftMaskKind::Alpha,
            transfer: None,
            luminance: None,
            black: None,
        })
        .expect("one mask");
    list.push(fill(page(), Color::WHITE, BlendMode::Normal));
    let mut path = Path::new();
    let paint = Paint::Solid(Color::BLACK);
    list.push(if stroked {
        path.push(PathCommand::MoveTo(Point::new(10.0, 30.5)));
        path.push(PathCommand::LineTo(Point::new(70.0, 30.5)));
        path.push(PathCommand::MoveTo(Point::new(35.5, 30.5)));
        path.push(PathCommand::LineTo(Point::new(35.5, 30.5)));
        Command::Stroke {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            stroke: Stroke {
                width: 4.0,
                cap: LineCap::Round,
                ..Stroke::default()
            },
            paint,
            clip: None,
            mask: Some(mask),
            blend: BlendMode::Normal,
        }
    } else {
        re(&mut path, 10.0, 10.0, 40.0, 40.0);
        re(&mut path, 20.0, 30.25, 50.0, 0.0);
        Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint,
            clip: None,
            mask: Some(mask),
            blend: BlendMode::Normal,
        }
    });
    list
}

/// The red channel at a device pixel.
fn red(raster: &Raster, column: usize, row: usize) -> u8 {
    raster.data[(row * raster.width as usize + column) * 4]
}

/// One application of alpha one half over white is 127 or 128 wherever the object lies: in the
/// square alone, in the ruling alone, and in both. Two applications are 64.
fn once(raster: &Raster, case: &str) {
    // Page ordinate 30.25 lies in the fiftieth row from the top, which is row 49.
    for (column, what) in [(15, "the area"), (35, "both"), (60, "the mark")] {
        let got = red(raster, column, 49);
        assert!((127..=128).contains(&got), "{case}, {what}: {got}");
    }
    assert_eq!(red(raster, 60, 48), 255, "{case}: the mark is one row");
}

fn check(coverage: raster_gpu::Coverage) {
    gpu_lock_hook::install();
    let mut backend = QuorraRasterizer::with_options(&raster_gpu::Options {
        coverage,
        ..render_raster::options()
    })
    .expect("the requested coverage lane is available");
    for blend in [BlendMode::Normal, BlendMode::Multiply] {
        let list = scene(blend);
        let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("bounded target fits");
        let raster = backend
            .rasterize(&list, target)
            .expect("scene is supported");
        once(&raster, &format!("{blend:?}"));
    }
    for stroked in [false, true] {
        let list = masked_scene(stroked);
        let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("bounded target fits");
        let raster = backend
            .rasterize(&list, target)
            .expect("scene is supported");
        for column in [15, 35, 60] {
            let got = red(&raster, column, 49);
            assert!(
                (127..=128).contains(&got),
                "masked, stroked {stroked}, column {column}: {got}"
            );
        }
    }
}

#[test]
fn a_mark_inside_its_own_area_is_composited_once_on_the_gpu_lane() {
    check(raster_gpu::Coverage::Gpu);
}

#[test]
fn a_mark_inside_its_own_area_is_composited_once_on_the_compute_lane() {
    check(raster_gpu::Coverage::Compute);
}
