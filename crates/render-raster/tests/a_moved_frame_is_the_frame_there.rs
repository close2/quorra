//! A window's frame moved by whole device pixels is the frame drawn there (ADR 10141).
//!
//! A scroll puts every page on a whole pixel (`viewer-core`'s `whole_pixel_places`), so the view it
//! reaches is the one it left moved by whole rows, wherever the two overlap. Whether the device
//! draws it so is a property of the lane: the coverage of a mark is asked at a pixel's own place on
//! the target, and moving the page moves that place by a whole number. ISO 32000-2 §10.7.4 states
//! which pixels a shape paints by the pixel's square and the shape alone, neither of which a move of
//! both by whole pixels changes; what is left is the rounding of the arithmetic, one level.

#![expect(
    clippy::expect_used,
    reason = "test code: an explanatory panic is the intended failure"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, LineCap, LineJoin, Paint, Path, PathCommand,
    Point, Raster, Size, Stroke, TargetSpec, Transform,
};
use raster_gpu::Coverage;
use render_raster::{PresentFrame, QuorraRasterizer};

/// The window.
const WINDOW: (u32, u32) = (240, 160);

/// How far the view is moved, in rows.
const MOVED: u32 = 37;

/// Slanted lines, curves and overlapping translucent fills at fractional places: marks whose every
/// edge is partly covered pixels.
fn page() -> Arc<DisplayList> {
    let mut list = DisplayList::new(Size {
        width: 240.0,
        height: 320.0,
    });
    for row in 0..20_u8 {
        for column in 0..6_u8 {
            let (x, y) = (3.3 + 39.7 * f32::from(column), 2.6 + 15.9 * f32::from(row));
            let mut leaf = Path::new();
            leaf.push(PathCommand::MoveTo(Point::new(x, y)));
            leaf.push(PathCommand::CurveTo(
                Point::new(x + 12.1, y - 5.2),
                Point::new(x + 25.4, y + 4.3),
                Point::new(x + 30.7, y + 11.2),
            ));
            leaf.push(PathCommand::LineTo(Point::new(x + 7.2, y + 13.6)));
            leaf.push(PathCommand::Close);
            list.push(Command::Fill {
                path: Arc::new(leaf),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                paint: Paint::Solid(Color::rgba(0.1, 0.3, 0.7, 0.6)),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
            let mut line = Path::new();
            line.push(PathCommand::MoveTo(Point::new(x, y + 1.0)));
            line.push(PathCommand::LineTo(Point::new(x + 33.0, y + 9.0)));
            list.push(Command::Stroke {
                path: Arc::new(line),
                transform: Transform::IDENTITY,
                stroke: Stroke {
                    width: 0.7,
                    adjust: false,
                    cap: LineCap::Butt,
                    join: LineJoin::Miter,
                    miter_limit: 10.0,
                    dash_array: Vec::new(),
                    dash_phase: 0.0,
                },
                paint: Paint::Solid(Color::rgb(0.6, 0.1, 0.1)),
                clip: None,
                mask: None,
                blend: BlendMode::Normal,
            });
        }
    }
    Arc::new(list)
}

/// The window's frame of `list` with its top `down` device pixels above the window's.
fn drawn(gpu: &mut QuorraRasterizer, list: &Arc<DisplayList>, down: f32) -> Raster {
    let target = TargetSpec {
        width: WINDOW.0,
        height: WINDOW.1,
        transform: Transform::translate(0.0, -down),
    };
    gpu.rasterize_frame(&PresentFrame {
        width: WINDOW.0,
        height: WINDOW.1,
        pages: &[(list, target)],
        raster: None,
        overlays: &[],
    })
    .expect("the device draws a window of marks")
}

/// `from` moved up by [`MOVED`] rows against `there`: how many of the shared pixels differ, and by
/// how many levels at most.
fn differing(from: &Raster, there: &Raster) -> (usize, u8) {
    let left = usize::try_from(WINDOW.0.saturating_mul(MOVED)).expect("a few rows");
    let (moved, _) = from.data.as_chunks::<4>();
    let moved = moved.get(left..).expect("fewer rows than the window has");
    let (there, _) = there.data.as_chunks::<4>();
    let levels: Vec<u8> = moved
        .iter()
        .zip(there)
        .map(|(a, b)| {
            a.iter()
                .zip(b)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0)
        })
        .filter(|levels| *levels > 0)
        .collect();
    (levels.len(), levels.iter().copied().max().unwrap_or(0))
}

#[test]
fn a_frame_moved_by_whole_rows_is_the_frame_drawn_there() {
    gpu_lock_hook::install();
    let list = page();
    let rows = f32::from(u8::try_from(MOVED).expect("a few rows"));
    for lane in [Coverage::Cpu, Coverage::Compute] {
        let mut gpu = QuorraRasterizer::new_headless().expect("a device for the window's lane");
        gpu.set_coverage(lane);
        let from = drawn(&mut gpu, &list, 20.0);
        let there = drawn(&mut gpu, &list, 20.0 + rows);
        let (count, levels) = differing(&from, &there);
        eprintln!("{lane:?}: {count} pixels differ, by {levels} level(s)");
        assert!(levels <= 1, "{lane:?}: {count} pixels, by {levels} levels");

        let between = drawn(&mut gpu, &list, 20.5 + rows);
        let (_, levels) = differing(&from, &between);
        assert!(
            levels > 1,
            "{lane:?}: control, half a pixel further is another picture"
        );
    }
}
