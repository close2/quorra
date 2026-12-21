//! The device's winding lane draws a shape only where every partial sum of its fan is exact.
//!
//! The lane accumulates each fan triangle's ±1 into an `f16` texture, exact on integers to
//! 2048, and the sum at a sample passes through every value its triangles add in draw order.
//! A path whose final winding number is 0 can still run past 2048 on the way there: the +1 that
//! would make 2049 rounds back to 2048 and is lost, and the −1s that follow end the sum nonzero.
//! ISO 32000-2 §8.5.3.3 paints a point by its winding number, so such a sample would be painted
//! under both §8.5.3.3.2's non-zero rule and §8.5.3.3.3's even-odd rule where neither paints it
//! (ADR 9495).

// Test-file lint policy as in m1.rs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::arithmetic_side_effects
)]

#[path = "../../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use raster_gpu::{Coverage, Device, Options, Target, Viewport};
use raster_scene::{
    Affine, BlendMode, Color, Compose, FillRule, Paint, Point, Scene, SceneBuilder, Segment,
};

/// The frame's side, and the large square's: large enough that the tile's area prices the
/// fan's triangles under the processor's coverage (ADR 0026), so the triangle count is the only
/// test that can send the shape to the processor.
const SIDE: u32 = 1500;
const LARGE: f32 = 1400.0;

/// The side of the squares wound many times: small, because the device fills every one of
/// them and the frame's cost is their area times their count.
const SMALL: f32 = 8.0;

/// Squares wound each way: past [`raster_gpu`]'s 2048 by enough that the clockwise run alone
/// reaches 2100 at every sample inside.
const TURNS: usize = 2100;

/// The device under test, on the sampled lane, with an atlas too small to hold the tile.
fn device() -> Device {
    gpu_lock_hook::install();
    Device::headless(&Options {
        adapter: Some("llvmpipe".into()),
        coverage: Coverage::Gpu,
        atlas_budget: 64 * 1024,
        ..Options::default()
    })
    .expect("llvmpipe is present wherever this suite runs")
}

/// One square's outline of `side` from (50, 50), wound clockwise on the page or anticlockwise.
fn square(segments: &mut Vec<Segment>, side: f32, clockwise: bool) {
    let (near, far) = (50.0, 50.0 + side);
    let corners = if clockwise {
        [(far, near), (far, far), (near, far)]
    } else {
        [(near, far), (far, far), (far, near)]
    };
    segments.push(Segment::MoveTo(Point::new(near, near)));
    for (x, y) in corners {
        segments.push(Segment::LineTo(Point::new(x, y)));
    }
    segments.push(Segment::Close);
}

/// The frame `scene` draws, as RGBA bytes.
fn render(device: &mut Device, scene: &Scene) -> Vec<u8> {
    device
        .render(
            scene,
            &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("renders")
        .into_raster()
        .unwrap()
        .into_pixels()
}

#[test]
fn a_fan_whose_partial_sums_pass_f16_is_not_drawn_by_them() {
    let mut device = device();
    // The large square, wound once each way around everything else, makes the tile large
    // and adds 1 to the partial sums inside the small one; the small square's 2100 turns
    // each way carry them past 2048 and back.
    let mut segments = Vec::new();
    square(&mut segments, LARGE, true);
    for _ in 0..TURNS {
        square(&mut segments, SMALL, true);
    }
    for _ in 0..TURNS {
        square(&mut segments, SMALL, false);
    }
    square(&mut segments, LARGE, false);
    let outline = device.upload_outline(&segments).unwrap();
    let empty = render(&mut device, &SceneBuilder::new().finish());
    for rule in [FillRule::NonZero, FillRule::EvenOdd] {
        let mut builder = SceneBuilder::new();
        builder
            .fill(
                outline,
                Affine::IDENTITY,
                rule,
                Paint::Solid(Color::new(0.15, 0.3, 0.65, 1.0)),
                None,
                BlendMode::Normal,
                Compose::SrcOver,
                None,
            )
            .unwrap();
        let drawn = render(&mut device, &builder.finish());
        let painted = drawn
            .iter()
            .zip(&empty)
            .filter(|(drawn, empty)| drawn != empty)
            .count();
        assert_eq!(
            painted, 0,
            "{rule:?}: a path whose winding number is 0 at every point painted {painted} channels"
        );
    }
}
