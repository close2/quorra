//! An image or mesh whose texture would have a side past the adapter's
//! `max_texture_dimension_2d` refuses its frame by name before anything is allocated
//! (ADR 7117), rather than reaching `create_texture` — where it is a wgpu validation error,
//! and on a headless device, which installs no handler, wgpu's default handler panics.
//!
//! The image is one sample wide and one sample taller than the limit: 64 KiB of samples, so
//! the case costs nothing to build, and the refused texture is never made. Drawn at one device
//! pixel a sample it needs the full-size texture; drawn shrunk to the target it needs only its
//! reduction's grid, and that frame draws. A refused frame leaves the device drawing the next.

// Test-file lint policy as in m1.rs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss
)]

mod common;

use std::sync::Arc;

use raster_gpu::{Device, RenderError, Target, Viewport};
use raster_scene::{
    Affine, BlendMode, Compose, FillRule, ImageFilter, ImageId, ImageSpec, MeshSpec, Paint, Point,
    Rect, SceneBuilder,
};

use common::headless::device;
use common::scene::rect_outline;

/// The target every frame is drawn into.
const SIDE: u32 = 64;

/// One sample wide, `height` samples tall, every sample opaque white.
fn strip(height: u32) -> ImageSpec {
    ImageSpec {
        width: 1,
        height,
        data: Arc::from(vec![255_u8; height as usize * 4]),
        layout: raster_scene::SampleLayout::Rgba,
    }
}

/// `image` drawn over a unit-wide, `extent`-tall rectangle at the origin.
fn draw_image(device: &mut Device, image: ImageId, extent: f32) -> Result<(), RenderError> {
    let mut builder = SceneBuilder::new();
    builder
        .image(
            image,
            Affine {
                a: SIDE as f32,
                b: 0.0,
                c: 0.0,
                d: extent,
                e: 0.0,
                f: 0.0,
            },
            1.0,
            ImageFilter::Auto { interpolate: false },
            None,
            BlendMode::Normal,
            None,
        )
        .unwrap();
    let scene = builder.finish();
    device
        .render(
            &scene,
            &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
            Target::Readback,
        )
        .map(drop)
}

#[test]
fn an_image_sampled_at_full_size_past_the_limit_is_refused_and_its_reduction_draws() {
    let mut device = device();
    let limit = device.limits().max_target_size;
    let tall = limit + 1;
    let image = device
        .upload_image(&strip(tall))
        .expect("64 KiB is in budget");

    // One device pixel a sample: the frame needs the full-size texture, and is refused.
    let refusal = draw_image(&mut device, image, tall as f32);
    assert!(
        matches!(
            refusal,
            Err(RenderError::PaintTextureTooLarge { resource: "image", width: 1, height, limit: l })
                if height == tall && l == limit
        ),
        "{refusal:?}"
    );

    // The same image shrunk to the target needs its reduction's grid alone, which fits.
    draw_image(&mut device, image, SIDE as f32).expect("a reduced texture fits");

    // An image at the limit is the adapter's to create.
    let at_limit = device.upload_image(&strip(limit)).expect("in budget");
    draw_image(&mut device, at_limit, limit as f32).expect("a side of the limit fits");
}

#[test]
fn a_mesh_past_the_limit_is_refused() {
    let mut device = device();
    let limit = device.limits().max_target_size;
    let mesh = device
        .upload_mesh(&MeshSpec {
            left: 0,
            top: 0,
            image: strip(limit + 1),
        })
        .expect("64 KiB is in budget");
    let outline = device
        .upload_outline(&rect_outline(Rect::new(
            Point::new(0.0, 0.0),
            Point::new(SIDE as f32, SIDE as f32),
        )))
        .expect("upload");
    let mut builder = SceneBuilder::new();
    builder
        .fill(
            outline,
            Affine::IDENTITY,
            FillRule::NonZero,
            Paint::Mesh(mesh),
            None,
            BlendMode::Normal,
            Compose::SrcOver,
            None,
        )
        .expect("a valid mesh fill");
    let scene = builder.finish();
    let refusal = device
        .render(
            &scene,
            &Viewport::full(SIDE, SIDE, Affine::IDENTITY),
            Target::Readback,
        )
        .map(drop);
    assert!(
        matches!(
            refusal,
            Err(RenderError::PaintTextureTooLarge { resource: "mesh", width: 1, height, limit: l })
                if height == limit + 1 && l == limit
        ),
        "{refusal:?}"
    );
}
