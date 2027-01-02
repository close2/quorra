//! A group's shape meets the clip at its composite as a set, on the graphics device and on the
//! processor alike (ADR 11744).
//!
//! ISO 32000-2 §8.5.4 has the clip influence "the shape of a transparency group", and §10.7.4 says how:
//!
//! > Subsequent painting operations shall affect a region that is the intersection of the set of
//! > pixels defined by the clipping region with the set of pixels for the region to be painted.
//!
//! The page is white. One black mark ends at 40.6, in the middle of a pixel, and the group that
//! holds it is clipped at the same place: of that pixel the mark covers 0.6, the clip admits 0.6, and
//! they are the same 0.6.
#![allow(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a panic with a message is the intended failure mode, and the arithmetic \
              is on literal page dimensions that cannot overflow"
)]
#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Clip, Color, Command, DisplayList, FillRule, Medium, Paint, Path, PathCommand,
    Point, Raster, Rasterizer as _, Size, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;
use render_raster::QuorraRasterizer;

/// Where the mark and the clip end.
const EDGE: f32 = 40.6;

fn rectangle(right: f32, top: f32) -> Path {
    let mut path = Path::new();
    path.extend(&[
        PathCommand::MoveTo(Point::new(0.0, 0.0)),
        PathCommand::LineTo(Point::new(right, 0.0)),
        PathCommand::LineTo(Point::new(right, top)),
        PathCommand::LineTo(Point::new(0.0, top)),
        PathCommand::Close,
    ]);
    path
}

fn fill(path: Path, color: Color) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(color),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// The page with one group on it: its one mark painted at `alpha`, and what the interpreter says of
/// its alpha.
fn page(alpha: f32, alpha_is_shape: bool, (isolated, blend): (bool, BlendMode)) -> DisplayList {
    let mut list = DisplayList::new(Size::new(60.0, 60.0));
    list.push(fill(rectangle(60.0, 60.0), Color::WHITE));
    let clip = list
        .add_clip(Clip {
            path: rectangle(EDGE, 60.0),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            parent: None,
        })
        .expect("a clip");
    let ink = Color {
        a: alpha,
        ..Color::BLACK
    };
    list.push(Command::Group {
        commands: vec![fill(rectangle(EDGE, 60.0), ink)],
        alpha: 1.0,
        clip: Some(clip),
        mask: None,
        blend,
        isolated,
        knockout: false,
        alpha_is_shape,
        blending: None,
    });
    list
}

/// The red of the pixel the edge runs through, in the middle of the page's height.
fn edge(raster: &Raster) -> u8 {
    raster.data[(30 * raster.width as usize + 40) * 4]
}

/// The values are the clause's. Where the constant alpha is shape (§11.6.4.4 under the alpha source
/// *shape*), the group's shape on the edge is 0.6 × 0.5 and lies within the clip's 0.6, so 0.3 of
/// the white is covered: 178.5. Where it is opacity, it is 0.5 on a shape of 0.6: the same 178.5, and
/// neither backend has the shape apart from the opacity, so both draw the product, 0.18, or 209.
#[test]
fn both_rasterisers_intersect_a_group_with_its_clip() {
    gpu_lock_hook::install();
    let mut device = QuorraRasterizer::new_headless()
        .expect("real adapter")
        .with_medium(Medium::NONE);
    let isolated = (true, BlendMode::Normal);
    let blended = (false, BlendMode::Multiply);
    for (alpha, alpha_is_shape, how, expected) in [
        (1.0, true, isolated, 102.0),
        (0.5, true, isolated, 178.5),
        (0.5, true, blended, 178.5),
        (0.5, false, isolated, 209.1),
    ] {
        let list = page(alpha, alpha_is_shape, how);
        let target = TargetSpec::for_page(&list, 1.0, 1 << 24).expect("a small target");
        let drawn = device
            .rasterize(&list, target)
            .expect("the device draws it");
        let oracle =
            (CpuRasterizer::new().rasterize(&list, target)).expect("the processor draws it");
        for (by, byte) in [("device", edge(&drawn)), ("processor", edge(&oracle))] {
            assert!(
                (f32::from(byte) - expected).abs() <= 2.0,
                "{by}: {byte} for {expected}, alpha {alpha}, a shape: {alpha_is_shape}, {how:?}"
            );
        }
    }
}
