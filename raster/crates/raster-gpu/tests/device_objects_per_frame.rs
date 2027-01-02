//! What one frame costs in device objects, counted (ADR 8802).
//!
//! The frame makes uniform buffers and bind groups per pass, per composite, per soft mask, per
//! image and per shading op, storage buffers per compute frame and a scratch coverage texture.
//! [`raster_gpu::device_objects`] counts every `create_buffer`,
//! `create_bind_group` and `create_texture` the crate makes, on the calling thread (ADR 7885),
//! and the host time spent inside those calls. This file reads the count around a frame and
//! prints it beside the frame's own wall time, so a cache for any of them is argued from a share
//! of the frame rather than from the number of sites.
//!
//! The count is a function of the scene and the device's state: the same scene drawn again on
//! the same device makes the same objects, which is what the test holds, and a page of images
//! drawn again makes no more of them than a page of none (ADR 10254).

// Test-file lint policy as in m1.rs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::arithmetic_side_effects
)]

#[path = "../../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::time::{Duration, Instant};

use raster_gpu::device_objects::{self, Census};
use raster_gpu::{Device, Options, Target, Viewport};
use raster_pages::{IMAGE_PAGE, MEDIAN_PAGE, scene};
use raster_scene::{
    Affine, BlendMode, Color, Compose, GroupSpec, MaskKind, Point, Rect, Scene, SceneBuilder,
};

const WIDTH: u32 = 1191;
const HEIGHT: u32 = 1684;

/// llvmpipe, as every test in this suite asks: the counts are a function of the scene and the
/// device's state and not of the adapter (ADR 8802 counted the same objects under radv and
/// llvmpipe); only the printed share of the frame differs, and ADR 8802 states each adapter's.
fn device() -> Device {
    gpu_lock_hook::install();
    let device = Device::headless(&Options {
        adapter: Some("llvmpipe".into()),
        ..Options::default()
    })
    .expect("llvmpipe is present wherever this suite runs");
    device.wait_until_warm();
    println!("adapter: {}", device.description());
    device
}

/// Group, blended group and soft mask: the layer, composite and mask passes a plain page lacks.
fn layered() -> Scene {
    let spec = |blend, mask| GroupSpec {
        alpha: 0.8,
        blend,
        clip: None,
        knockout: false,
        mask,
        alpha_is_shape: false,
        isolated: true,
        compose: Compose::SrcOver,
    };
    let patch = |i: u32| {
        let x = (i % 8) as f32 * 140.0;
        let y = (i / 8) as f32 * 140.0;
        Rect::new(Point::new(x, y), Point::new(x + 120.0, y + 120.0))
    };
    let mut builder = SceneBuilder::new();
    let mask = builder
        .mask(MaskKind::Alpha, None, |body| {
            body.rect(
                patch(9),
                Affine::IDENTITY,
                Color::new(0.0, 0.0, 0.0, 0.7),
                None,
                None,
            )
        })
        .unwrap();
    for i in 0..16_u32 {
        let t = (i % 7) as f32 / 7.0;
        let blend = if i % 2 == 0 {
            BlendMode::Normal
        } else {
            BlendMode::Multiply
        };
        let mask = (i % 4 == 0).then_some(mask);
        builder
            .group(spec(blend, mask), |body| {
                body.rect(
                    patch(i),
                    Affine::IDENTITY,
                    Color::new(0.2 + 0.7 * t, 0.9 - 0.6 * t, 0.4, 1.0),
                    None,
                    None,
                )
            })
            .unwrap();
    }
    builder.finish()
}

/// One frame: what it created, the wall time of render plus readback, and the frame's own
/// host total.
fn frame(device: &mut Device, scene: &Scene) -> (Census, Duration, Duration) {
    let before = device_objects::read();
    let started = Instant::now();
    let frame = device
        .render(
            scene,
            &Viewport::full(WIDTH, HEIGHT, Affine::IDENTITY),
            Target::Readback,
        )
        .expect("draws");
    let wall = started.elapsed();
    let host = frame.timings().host_total();
    drop(frame.into_raster().expect("Readback carries its pixels"));
    (device_objects::read().since(&before), wall, host)
}

fn census_of(name: &str, device: &mut Device, scene: &Scene) -> Census {
    let (first, first_wall, first_host) = frame(device, scene);
    let (repeat, repeat_wall, repeat_host) = frame(device, scene);
    let (again, again_wall, _) = frame(device, scene);
    for (which, c, wall, host) in [
        ("first ", first, first_wall, first_host),
        ("repeat", repeat, repeat_wall, repeat_host),
        ("again ", again, again_wall, repeat_host),
    ] {
        println!(
            "{name:12} {which}: {:3} buffers {:3} bind groups {:2} textures; create {:8.3} ms of frame wall {:8.3} ms ({:4.1}%), host_total {:8.3} ms",
            c.buffers,
            c.bind_groups,
            c.textures,
            c.host_time().as_secs_f64() * 1e3,
            wall.as_secs_f64() * 1e3,
            100.0 * c.host_time().as_secs_f64() / wall.as_secs_f64(),
            host.as_secs_f64() * 1e3,
        );
    }
    assert!(
        first.buffers > 0 && first.bind_groups > 0,
        "{name}: a drawn frame creates device objects, and the count missed them: {first:?}"
    );
    assert!(
        first.host_nanos > 0,
        "{name}: the create calls took no time at all"
    );
    assert_eq!(
        (repeat.buffers, repeat.bind_groups, repeat.textures),
        (again.buffers, again.bind_groups, again.textures),
        "{name}: the same scene on a settled device makes the same objects"
    );
    repeat
}

#[test]
fn a_frame_counts_the_device_objects_it_creates() {
    let mut device = device();
    let uploaded = |device: &mut Device, shape: &raster_pages::Archetype| {
        let outlines: Vec<_> = raster_pages::outlines(shape)
            .iter()
            .map(|path| device.upload_outline(path).unwrap())
            .collect();
        let image = raster_pages::image_spec(shape).map(|spec| device.upload_image(&spec).unwrap());
        scene(shape, &outlines, image).expect("an archetype builds")
    };
    let median = uploaded(&mut device, &MEDIAN_PAGE);
    let plain = census_of("median page", &mut device, &median);
    let image = uploaded(&mut device, &IMAGE_PAGE);
    let images = census_of("image page", &mut device, &image);
    // Thirty-two placements, and none of them makes an object the second time (ADR 10254): what
    // is left is what a page of no images makes.
    assert_eq!(
        (images.buffers, images.bind_groups),
        (plain.buffers, plain.bind_groups),
        "a repeated frame makes its image placements' bindings again"
    );
    census_of("layered", &mut device, &layered());
}
