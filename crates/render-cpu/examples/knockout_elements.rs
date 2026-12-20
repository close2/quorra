//! Times the CPU lane's non-isolated knockout group over many small elements, and prints a
//! digest of what it drew.
//!
//! ISO 32000-2 §11.4.6 composites each element of a knockout group with the group's initial
//! backdrop, which `render_cpu` does per element with scratch buffers the size of the surface.
//! This is the measurement review 2327's H08 asked for: one page of 1600 by 1000, a backdrop
//! fill, and one non-isolated knockout group of 500 elements of 10 by 10 each, drawn under the
//! group's Normal mode and again under Multiply (which pays §11.4.4's second accumulation).
//! The digest is what shows a change to the construction draws the same bytes.
//!
//! `cargo run --release -p render-cpu --example knockout_elements`, or with `--once` for one draw of
//! each, which is what a run under `valgrind --tool=callgrind` counts.

#![expect(
    clippy::print_stdout,
    reason = "an example whose output is its measurement"
)]
#![expect(
    clippy::expect_used,
    reason = "an example: a page that does not draw has nothing to measure"
)]
#![expect(
    clippy::cast_precision_loss,
    reason = "element indices below 500 and page sides below 2000, far inside f32's exact range"
)]

use std::sync::Arc;
use std::time::Instant;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
    Rasterizer as _, Size, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;

const WIDTH: u32 = 1600;
const HEIGHT: u32 = 1000;
const ELEMENTS: usize = 500;
const RUNS: usize = 5;

fn square(left: f32, bottom: f32, side: f32) -> Arc<Path> {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(left, bottom)));
    path.push(PathCommand::LineTo(Point::new(left + side, bottom)));
    path.push(PathCommand::LineTo(Point::new(left + side, bottom + side)));
    path.push(PathCommand::LineTo(Point::new(left, bottom + side)));
    path.push(PathCommand::Close);
    Arc::new(path)
}

fn fill(path: Arc<Path>, color: Color, blend: BlendMode) -> Command {
    Command::Fill {
        path,
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(color),
        clip: None,
        mask: None,
        blend,
    }
}

fn page(group_blend: BlendMode) -> DisplayList {
    let mut list = DisplayList::new(Size::new(WIDTH as f32, HEIGHT as f32));
    list.push(fill(
        square(0.0, 0.0, WIDTH as f32),
        Color::rgb(0.25, 0.5, 1.0),
        BlendMode::Normal,
    ));
    let commands = (0..ELEMENTS)
        .map(|index| {
            let left = (index % 50) as f32 * 31.0 + 5.0;
            let bottom = (index / 50) as f32 * 97.0 + 5.0;
            let path = square(left, bottom, 10.0);
            Command::Shaped {
                object: Box::new(fill(
                    Arc::clone(&path),
                    Color::rgb(1.0, 0.2, 0.1),
                    BlendMode::Multiply,
                )),
                shape: Box::new(fill(path, Color::BLACK, BlendMode::Normal)),
            }
        })
        .collect();
    list.push(Command::Group {
        commands,
        alpha: 1.0,
        clip: None,
        mask: None,
        blend: group_blend,
        isolated: false,
        knockout: true,
        alpha_is_shape: false,
        blending: None,
    });
    list
}

/// FNV-1a over the raster, so two builds can be compared by one number.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn main() {
    let target = TargetSpec {
        width: WIDTH,
        height: HEIGHT,
        transform: Transform::IDENTITY,
    };
    let runs = if std::env::args().any(|arg| arg == "--once") {
        1
    } else {
        RUNS
    };
    for blend in [BlendMode::Normal, BlendMode::Multiply] {
        let list = page(blend);
        let mut times = Vec::with_capacity(runs);
        let mut drawn = 0;
        for _ in 0..runs {
            let start = Instant::now();
            let raster = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("the page draws");
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            drawn = digest(&raster.data);
        }
        times.sort_by(f64::total_cmp);
        let median = times.get(runs / 2).copied().unwrap_or_default();
        println!(
            "group {blend:?}: {ELEMENTS} elements at {WIDTH}x{HEIGHT}: median {median:.1} ms of \
             {runs}, digest {drawn:016x}"
        );
    }
}
