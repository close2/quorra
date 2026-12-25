//! What a renderer draws while nobody waits does not cost the page on the window its encode.
//!
//! A window at rest draws the page small, for a later view to stand on, and the settled view at
//! twice its size (ADR 0699). Both are drawn beside the page's held scene (ADR 10140), so the first
//! frame after a rest replays: it is the frame a scroll begins with, and it shows a page that has
//! not changed.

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
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point, Size,
    TargetSpec, Transform,
};
use raster_gpu::{EncodeSource, wgpu};
use render_raster::{PresentFrame, QuorraWindowRenderer, WindowTextures};

/// The window every frame is drawn into.
const WINDOW: (u32, u32) = (200, 150);

/// How many outlines a page holds.
const MARKS: u8 = 12;

/// A page of filled triangles, each an outline of its own.
fn page(colour: Color) -> Arc<DisplayList> {
    let mut list = DisplayList::new(Size {
        width: 100.0,
        height: 150.0,
    });
    for mark in 0..MARKS {
        let at = 10.0 * f32::from(mark);
        let mut path = Path::new();
        for command in [
            PathCommand::MoveTo(Point::new(5.0, at)),
            PathCommand::LineTo(Point::new(95.0, at + 3.0)),
            PathCommand::LineTo(Point::new(40.0, at + 8.0)),
            PathCommand::Close,
        ] {
            path.push(command);
        }
        list.push(Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            paint: Paint::Solid(colour),
            clip: None,
            mask: None,
            blend: BlendMode::Normal,
        });
    }
    Arc::new(list)
}

/// `scale` device pixels to the unit, `x` device pixels to the right, on a target of `size`.
fn placed(size: (u32, u32), scale: f32, x: f32) -> TargetSpec {
    TargetSpec {
        width: size.0,
        height: size.1,
        transform: Transform::scale(scale, scale).then(Transform::translate(x, 0.0)),
    }
}

fn frame<'a>(
    size: (u32, u32),
    pages: &'a [(&'a Arc<DisplayList>, TargetSpec)],
) -> PresentFrame<'a> {
    PresentFrame {
        width: size.0,
        height: size.1,
        pages,
        raster: None,
        overlays: &[],
    }
}

fn texture(renderer: &QuorraWindowRenderer, size: (u32, u32)) -> wgpu::Texture {
    renderer
        .layer_texture("a layer of the test's", size.0, size.1)
        .expect("a layer this small is inside every adapter's limits")
}

/// Draws the window's frame of `pages` and answers where its page's encode came from.
fn window_frame(
    renderer: &mut QuorraWindowRenderer,
    pages: &[(&Arc<DisplayList>, TargetSpec)],
) -> (EncodeSource, bool) {
    let (page, chrome) = (texture(renderer, WINDOW), texture(renderer, WINDOW));
    renderer
        .render(
            frame(WINDOW, pages),
            WindowTextures {
                page: &page,
                chrome: &chrome,
            },
        )
        .expect("the device draws a window of triangles");
    let cost = renderer.last_frame();
    let source = cost
        .encode_source
        .expect("a drawn frame has an encode source");
    (source, cost.scene_kept)
}

/// One page, whose scene is true at every view, and a spread of two, whose scene is of its own
/// view and so has to be built again for any other: the two ways an idle draw is made.
#[test]
fn the_first_frame_after_a_rest_is_a_replay() {
    gpu_lock_hook::install();
    let (left, right) = (
        page(Color::rgb(0.8, 0.1, 0.1)),
        page(Color::rgb(0.1, 0.1, 0.8)),
    );
    let one = [(&left, placed(WINDOW, 1.0, 0.0))];
    let two = [
        (&left, placed(WINDOW, 1.0, 0.0)),
        (&right, placed(WINDOW, 1.0, 100.0)),
    ];
    for (shown, showing) in [("one page", &one[..]), ("two pages", &two[..])] {
        let mut renderer = QuorraWindowRenderer::new_headless()
            .unwrap_or_else(|error| panic!("no adapter available for raster: {error}"));
        assert_eq!(
            window_frame(&mut renderer, showing).0,
            EncodeSource::Encoded,
            "{shown}: the first frame encodes"
        );
        assert_eq!(
            window_frame(&mut renderer, showing),
            (EncodeSource::Replayed, true),
            "{shown}: control, the same frame again replays"
        );

        // The rest: each page small, and the view at twice its size.
        let mut uploads = 0;
        for (list, _) in showing {
            let small = (50, 75);
            let into = texture(&renderer, small);
            let cost = renderer
                .render_aside(frame(small, &[(*list, placed(small, 0.5, 0.0))]), &into)
                .expect("the device draws a page small");
            assert!(cost.device > std::time::Duration::ZERO, "{shown}: it drew");
            uploads += cost.uploads;
        }
        let twice = (WINDOW.0 * 2, WINDOW.1 * 2);
        let doubled: Vec<_> = showing
            .iter()
            .map(|(list, target)| {
                let mut target = *target;
                (target.width, target.height) = twice;
                target.transform = target.transform.then(Transform::scale(2.0, 2.0));
                (*list, target)
            })
            .collect();
        let into = texture(&renderer, twice);
        uploads += renderer
            .render_aside(frame(twice, &doubled), &into)
            .expect("the device draws the view at twice its size")
            .uploads;
        assert_eq!(
            uploads, 0,
            "{shown}: the idle draws find the page's outlines on the device"
        );

        assert_eq!(
            window_frame(&mut renderer, showing),
            (EncodeSource::Replayed, true),
            "{shown}: the first frame after the rest"
        );
    }
}
