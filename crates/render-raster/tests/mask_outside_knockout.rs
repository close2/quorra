//! A soft mask's group is rendered on its own, whatever names it first (ISO 32000-2 §11.6.5.1;
//! review 2475, R04; ADR 8557).
//!
//! The encoder realises a mask on its first use and keeps the realisation for every later one. A
//! mask first named by an element of §11.4.6's knockout group was walked with the encoder's
//! knockout counters as that element left them, so §10.7.4's substitution for a sub-pixel stroke
//! was withheld in the mask's body — and the mask drew differently wherever else it was named. A
//! mask group has no knockout parent: it is composited onto a backdrop of its own.
//!
//! The mask's body carries a stroke under the special overprinting mode, which an element of a
//! knockout group draws with Normal's arithmetic (§11.3.6, `Encoder::knockout_element`) and a mask
//! group, which has no knockout parent, with the mode's operator.
//!
//! The discriminator is the backend against itself: the same mark under the same mask, drawn
//! where the mask is first realised outside any group and where it was first realised inside a
//! knockout group, must be the same pixels.

#![expect(
    clippy::expect_used,
    reason = "a test states a broken expectation by stopping"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, LineCap, Medium, Overprint, Paint, Path,
    PathCommand, Point, Rasterizer, Size, SoftMask, SoftMaskId, SoftMaskKind, Stroke, TargetSpec,
    Transform,
};
use render_raster::QuorraRasterizer;

/// The page: the knockout group's element in the top half, the mark under test in the bottom.
const PAGE: Size = Size {
    width: 80.0,
    height: 80.0,
};

/// The row that divides the two halves, in device pixels at scale 1 (rows count from the top).
const HALF: usize = 40;

fn rectangle((x0, y0): (f32, f32), (x1, y1): (f32, f32)) -> Arc<Path> {
    let mut path = Path::new();
    path.extend(&[
        PathCommand::MoveTo(Point::new(x0, y0)),
        PathCommand::LineTo(Point::new(x1, y0)),
        PathCommand::LineTo(Point::new(x1, y1)),
        PathCommand::LineTo(Point::new(x0, y1)),
        PathCommand::Close,
    ]);
    Arc::new(path)
}

fn fill(path: Arc<Path>, mask: Option<SoftMaskId>) -> Command {
    Command::Fill {
        path,
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color::rgb(0.1, 0.3, 0.7)),
        clip: None,
        mask,
        blend: BlendMode::Normal,
    }
}

/// A luminosity mask whose body is a white ground and, over it, a black stroke across each half of
/// the page under §11.7.4.3's special overprinting mode keeping red and green: drawn with the
/// mode's operator the stroke leaves yellow, `Y` ≈ 0.89, and drawn as Normal it leaves black.
fn overprinted_mask() -> SoftMask {
    let mut lines = Path::new();
    for y in [20.0_f32, 60.0] {
        lines.push(PathCommand::MoveTo(Point::new(8.0, y)));
        lines.push(PathCommand::LineTo(Point::new(72.0, y)));
    }
    SoftMask {
        commands: vec![
            Command::Fill {
                path: rectangle((0.0, 0.0), (80.0, 80.0)),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::WHITE),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            },
            Command::Stroke {
                path: Arc::new(lines),
                transform: Transform::IDENTITY,
                stroke: Stroke {
                    width: 6.0,
                    cap: LineCap::Butt,
                    ..Stroke::default()
                },
                paint: Paint::Solid(Color::BLACK),
                clip: None,
                mask: None,
                blend: BlendMode::Overprint(Overprint::new([true, true, false])),
            },
        ],
        kind: SoftMaskKind::Luminosity {
            backdrop: Color::BLACK,
        },
        transfer: None,
        luminance: None,
        black: None,
    }
}

/// The page, with the mask first named by a knockout group's element where `knockout_first`.
fn page(knockout_first: bool) -> DisplayList {
    let mut list = DisplayList::new(PAGE);
    let mask = list
        .add_soft_mask(overprinted_mask())
        .expect("the first soft mask of this list");
    let top = rectangle((0.0, 40.0), (80.0, 80.0));
    let bottom = rectangle((0.0, 0.0), (80.0, 40.0));
    if knockout_first {
        list.push(Command::Group {
            commands: vec![fill(top, Some(mask))],
            alpha: 1.0,
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
            isolated: true,
            knockout: true,
            alpha_is_shape: false,
            blending: None,
        });
    }
    list.push(fill(bottom, Some(mask)));
    list
}

#[test]
fn a_mask_first_named_inside_a_knockout_group_draws_as_it_does_outside_one() {
    gpu_lock_hook::install();
    let mut backend = QuorraRasterizer::new_headless()
        .expect("no adapter for raster — this test does not skip")
        .with_medium(Medium::NONE);
    let mut bottom_half = |knockout_first: bool| {
        let list = page(knockout_first);
        let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a page-sized target");
        let raster = backend.rasterize(&list, target).expect("the page");
        let row = raster.width as usize * 4;
        raster.data[HALF * row..].to_vec()
    };
    let alone = bottom_half(false);
    let after_knockout = bottom_half(true);
    assert!(
        alone.as_chunks::<4>().0.iter().any(|pixel| pixel[3] > 0),
        "the masked mark leaves ink"
    );
    let differing = alone
        .as_chunks::<4>()
        .0
        .iter()
        .zip(after_knockout.as_chunks::<4>().0)
        .filter(|(one, other)| one != other)
        .count();
    assert_eq!(
        differing, 0,
        "the mark under the mask differs in {differing} pixels once the mask was first realised \
         inside a knockout group"
    );
}
