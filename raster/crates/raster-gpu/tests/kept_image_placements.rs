//! An image placement's binding is kept between frames and never drawn with once what it was
//! made of has changed (ADR 10254).
//!
//! A device that has drawn other frames holds bindings a new device does not, so each scene
//! here is drawn on both: a device that drew every scene before it, and one that drew nothing.
//! The two frames are the same to the byte, because a frame is a function of its scene and
//! never of the frames before it. Each scene differs from the one before in one thing a
//! binding is made of: the texture (another image, another reduction, another format, an image
//! released and replaced), or the uniform (place, alpha, filter, clip, attachment).
//!
//! The counts are [`raster_gpu::device_objects`]'s, on the calling thread.

// Test-file lint policy as in m1.rs.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::arithmetic_side_effects
)]

mod common;

use std::sync::Arc;

use common::headless::{device, render};
use raster_gpu::{Device, device_objects};
use raster_scene::{
    Affine, BlendMode, FillRule, ImageFilter, ImageId, ImageSpec, MaskKind, Point, Rect,
    SampleLayout, Scene, SceneBuilder, Segment,
};

/// The bindings a device keeps, as `device::kept_images` states them.
const KEPT: usize = 256;

/// The attachment every scene but one is drawn into.
const FRAME: u32 = 96;

/// A square image whose every texel is its own function of `seed`.
fn samples(side: u32, seed: u32, layout: SampleLayout) -> ImageSpec {
    let bytes = if layout == SampleLayout::Grey { 1 } else { 4 };
    let step = seed.wrapping_mul(2_654_435_761) | 1;
    let data: Vec<u8> = (0..side * side * bytes)
        .map(|at| ((at + 1).wrapping_mul(step) >> 24) as u8 | 1)
        .collect();
    ImageSpec {
        width: side,
        height: side,
        data: Arc::from(data),
        layout,
    }
}

/// What a placement is clipped by.
#[derive(Clone, Copy, PartialEq)]
enum Cut {
    Whole,
    /// A rectangle, which is four numbers of the uniform.
    Box,
    /// A triangle, whose coverage is read from the frame's scratch.
    Triangle,
}

/// How one placement is drawn.
#[derive(Clone, Copy)]
struct Placed {
    at: f32,
    side: f32,
    alpha: f32,
    interpolate: bool,
    masked: bool,
    cut: Cut,
}

const PLAIN: Placed = Placed {
    at: 8.0,
    side: 64.0,
    alpha: 1.0,
    interpolate: false,
    masked: false,
    cut: Cut::Whole,
};

/// `id` drawn once on `device` as `how` says.
fn scene(device: &mut Device, id: ImageId, how: Placed) -> Scene {
    let mut builder = SceneBuilder::new();
    let corners: &[(f32, f32)] = match how.cut {
        Cut::Whole => &[],
        Cut::Box => &[(20.0, 20.0), (60.0, 20.0), (60.0, 50.0), (20.0, 50.0)],
        Cut::Triangle => &[(10.0, 10.0), (70.0, 25.0), (30.0, 70.0)],
    };
    let clip = corners.split_first().map(|(&(x, y), rest)| {
        let mut path = vec![Segment::MoveTo(Point::new(x, y))];
        path.extend(rest.iter().map(|&(x, y)| Segment::LineTo(Point::new(x, y))));
        path.push(Segment::Close);
        let outline = device.upload_outline(&path).unwrap();
        builder
            .clip(outline, Affine::IDENTITY, FillRule::NonZero, None)
            .unwrap()
    });
    let mask = how.masked.then(|| {
        let half = Rect::new(Point::new(0.0, 0.0), Point::new(40.0, 96.0));
        let paint = raster_scene::Color::new(0.0, 0.0, 0.0, 0.6);
        builder
            .mask(MaskKind::Alpha, None, |body| {
                body.rect(half, Affine::IDENTITY, paint, None, None)
            })
            .unwrap()
    });
    place(&mut builder, id, (how.at, how.at), how, clip, mask);
    builder.finish()
}

fn place(
    builder: &mut SceneBuilder,
    id: ImageId,
    (e, f): (f32, f32),
    how: Placed,
    clip: Option<raster_scene::ClipId>,
    mask: Option<raster_scene::MaskId>,
) {
    let transform = Affine {
        a: how.side,
        b: 0.0,
        c: 0.0,
        d: how.side,
        e,
        f,
    };
    let filter = ImageFilter::Auto {
        interpolate: how.interpolate,
    };
    builder
        .image(
            id,
            transform,
            how.alpha,
            filter,
            clip,
            BlendMode::Normal,
            mask,
        )
        .unwrap();
}

/// One image drawn on a device that has drawn nothing.
fn on_a_new_device(spec: &ImageSpec, how: Placed, side: u32) -> Vec<u8> {
    let mut fresh = device();
    let id = fresh.upload_image(spec).unwrap();
    let scene = scene(&mut fresh, id, how);
    render(&mut fresh, &scene, side, side)
}

/// Buffers and bind groups `draw` made.
fn made(draw: impl FnOnce()) -> (u64, u64) {
    let before = device_objects::read();
    draw();
    let since = device_objects::read().since(&before);
    (since.buffers, since.bind_groups)
}

#[test]
fn a_placement_that_differs_in_anything_is_not_drawn_with_a_kept_binding() {
    let mut old = device();
    let first = samples(96, 1, SampleLayout::Rgba);
    let id = old.upload_image(&first).unwrap();
    let changes = [
        ("as it was first drawn", PLAIN, FRAME),
        ("moved", Placed { at: 13.5, ..PLAIN }, FRAME),
        (
            "larger than its samples",
            Placed {
                side: 200.0,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "reduced",
            Placed {
                side: 20.0,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "translucent",
            Placed {
                alpha: 0.4,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "filtered",
            Placed {
                side: 200.0,
                interpolate: true,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "under a rectangle",
            Placed {
                cut: Cut::Box,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "under a triangle",
            Placed {
                cut: Cut::Triangle,
                ..PLAIN
            },
            FRAME,
        ),
        (
            "under a soft mask",
            Placed {
                masked: true,
                ..PLAIN
            },
            FRAME,
        ),
        ("into a larger attachment", PLAIN, FRAME + 40),
        ("as it was first drawn, again", PLAIN, FRAME),
    ];
    let mut pictures = Vec::new();
    for (what, how, side) in changes {
        let scene = scene(&mut old, id, how);
        // Twice, so that the second frame is the one drawn with what the first one kept.
        render(&mut old, &scene, side, side);
        let kept = render(&mut old, &scene, side, side);
        assert!(
            kept == on_a_new_device(&first, how, side),
            "{what}: a device that drew other frames draws another picture"
        );
        pictures.push(kept);
    }
    for (at, picture) in pictures.iter().enumerate().skip(1).take(changes.len() - 2) {
        assert!(
            *picture != pictures[0],
            "{}: the change shows nothing, so the frame above proves nothing",
            changes[at].0
        );
    }
}

#[test]
fn another_image_in_the_same_place_is_drawn_with_its_own_binding() {
    let mut old = device();
    let mut shown = Vec::new();
    for (what, spec) in [
        ("the first image", samples(96, 1, SampleLayout::Rgba)),
        ("another of its size", samples(96, 2, SampleLayout::Rgba)),
        ("one byte a sample", samples(96, 3, SampleLayout::Grey)),
        ("another size", samples(48, 4, SampleLayout::Rgba)),
    ] {
        let id = old.upload_image(&spec).unwrap();
        let scene = scene(&mut old, id, PLAIN);
        render(&mut old, &scene, FRAME, FRAME);
        let kept = render(&mut old, &scene, FRAME, FRAME);
        assert!(
            kept == on_a_new_device(&spec, PLAIN, FRAME),
            "{what}: drawn from an image of the frames before"
        );
        assert!(!shown.contains(&kept), "{what}: the images look alike");
        shown.push(kept);
        // The next image is uploaded where this one was let go.
        old.release(id).unwrap();
    }
}

/// `count` placements of one image on a grid whose origin is `shift`.
fn grid(id: ImageId, count: usize, shift: f32) -> Scene {
    let mut builder = SceneBuilder::new();
    let how = Placed { side: 5.0, ..PLAIN };
    for at in 0..count {
        let corner = (
            shift + (at % 20) as f32 * 6.0,
            shift + (at / 20) as f32 * 6.0,
        );
        place(&mut builder, id, corner, how, None, None);
    }
    builder.finish()
}

#[test]
fn a_page_past_the_bound_keeps_the_bound_and_draws_the_rest_anew() {
    let spec = samples(5, 1, SampleLayout::Rgba);
    let mut old = device();
    let id = old.upload_image(&spec).unwrap();
    let empty = SceneBuilder::new().finish();
    render(&mut old, &empty, 128, 128);
    let bare = made(|| drop(render(&mut old, &grid(id, 1, 0.0), 128, 128)));
    let again = made(|| drop(render(&mut old, &grid(id, 1, 0.0), 128, 128)));
    assert_eq!(
        (bare.0 - again.0, bare.1 - again.1),
        (1, 1),
        "one placement is one buffer and one bind group, made once"
    );
    let count = KEPT + 44;
    // The second page's placements are none of the first's, so its kept bindings make way.
    for shift in [0.25, 0.5] {
        let page = grid(id, count, shift);
        render(&mut old, &page, 128, 128);
        let mut kept = Vec::new();
        let repeat = made(|| kept = render(&mut old, &page, 128, 128));
        assert_eq!(
            (repeat.0 - again.0, repeat.1 - again.1),
            (44, 44),
            "all but the bound's placements, at {shift}"
        );
        let mut fresh = device();
        let fresh_id = fresh.upload_image(&spec).unwrap();
        assert!(kept == render(&mut fresh, &grid(fresh_id, count, shift), 128, 128));
    }
}

/// Bytes the driver holds for textures and buffers together, once every frame is finished with.
fn held(device: &Device) -> u64 {
    let (gpu, _) = device.wgpu();
    gpu.poll(wgpu::PollType::wait_indefinitely())
        .expect("the device is there");
    gpu.generate_allocator_report()
        .expect("Vulkan reports its allocations")
        .total_allocated_bytes
}

#[test]
fn a_released_image_leaves_no_binding_holding_its_texture() {
    let side = 1024_u32;
    let mut device = device();
    let id = device
        .upload_image(&samples(side, 1, SampleLayout::Rgba))
        .unwrap();
    // At its own size and reduced, which are two textures.
    for extent in [side as f32, 100.0] {
        let how = Placed {
            side: extent,
            ..PLAIN
        };
        let page = scene(&mut device, id, how);
        render(&mut device, &page, FRAME, FRAME);
    }
    let drawn = held(&device);
    device.release(id).unwrap();
    let released = held(&device);
    let texture = u64::from(side) * u64::from(side) * 4;
    assert!(
        drawn.saturating_sub(released) >= texture,
        "releasing an image freed {} bytes of a texture of {texture}",
        drawn.saturating_sub(released)
    );
}
