//! What a fine tiling costs each backend, a copy a site against blocks of joined sites.
//!
//! # What it is for
//!
//! ISO 32000-2 §8.7.3.1 paints the cell "as many times as necessary to fill an area", and past a
//! count of copies the interpreter states a block of sites as one path
//! ([`pdf_render::JoinedCell`], ADR 10202). How many sites a block should hold, and how many
//! segments one tiling may come to, are choices about time, and this prints the times they were
//! chosen from: an A4 page of half-filled cells at a given step, drawn as copies and as blocks of
//! several sizes, on the processor and on the device's first and second frames.
//!
//! The copies are skipped past a quarter of a million sites, where they are what the bound on
//! copies exists to refuse.
//!
//! # Running it
//!
//! ```sh
//! cargo run --release -p render-raster --example tiling_cost -- 2 1 0.5
//! ```
//!
//! Each argument is a step in points.

#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a measurement example: the table on stdout is the point, and a backend that does \
              not draw must stop the run"
)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_render::{
    BlendMode, Cell, Color, Command, DisplayList, FillRule, JoinedCell, Mark, Paint, Path,
    PathCommand, Point, Rasterizer, Size, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;
use render_raster::QuorraRasterizer;

/// ISO A4 in points.
const PAGE: Size = Size {
    width: 595.0,
    height: 842.0,
};

/// Sites along one side of a block: from fewer than the interpreter lays to more.
const SIDES: [u16; 4] = [8, 32, 64, 128];

/// Most sites drawn as copies.
const MOST_COPIES: usize = 250_000;

/// The first cell of a lattice at `step`: its left half filled black.
fn cell(list: &mut DisplayList, step: f32) -> Cell {
    let at = Mark::of(list);
    let mut path = Path::new();
    path.extend(&[
        PathCommand::MoveTo(Point::new(0.0, 0.0)),
        PathCommand::LineTo(Point::new(step / 2.0, 0.0)),
        PathCommand::LineTo(Point::new(step / 2.0, step)),
        PathCommand::LineTo(Point::new(0.0, step)),
        PathCommand::Close,
    ]);
    list.push(Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color::BLACK),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    Cell::drawn(list, at, None)
}

/// How far each site along an axis of `length` stands from the first.
fn along(length: f32, step: f32) -> Vec<f32> {
    (0..=u16::MAX)
        .map(|at| f32::from(at) * step)
        .take_while(|at| *at < length)
        .collect()
}

/// The page with a copy of the cell at every site.
fn copies(step: f32) -> DisplayList {
    let mut list = DisplayList::new(PAGE);
    let cell = cell(&mut list, step);
    for y in along(PAGE.height, step) {
        for x in along(PAGE.width, step) {
            if (x, y) != (0.0, 0.0) {
                cell.repeat(&mut list, Transform::translate(x, y))
                    .expect("a copy of a cell with no clip");
            }
        }
    }
    list
}

/// The page with blocks of `side` by `side` sites, the last of each row and column over the edge.
fn blocks(step: f32, side: u16) -> DisplayList {
    let mut list = DisplayList::new(PAGE);
    let cell = cell(&mut list, step);
    let joined = JoinedCell::of(&cell, &list, Transform::IDENTITY, (step, step))
        .expect("a cell of one filled path");
    list.split_off_commands(0);
    let reach = f32::from(side) * step;
    let sites: Vec<Point> = along(reach, step)
        .into_iter()
        .flat_map(|y| {
            along(reach, step)
                .into_iter()
                .map(move |x| Point::new(x, y))
        })
        .collect();
    let block = joined.block(&sites);
    for y in along(PAGE.height, reach) {
        for x in along(PAGE.width, reach) {
            block
                .lay(&mut list, Transform::translate(x, y))
                .expect("a block with no clip");
        }
    }
    list
}

/// How long `draw` takes.
fn timed(draw: impl FnOnce()) -> Duration {
    let from = Instant::now();
    draw();
    from.elapsed()
}

/// One row of the table.
fn measure(name: &str, list: &DisplayList, device: &mut QuorraRasterizer) {
    let target = TargetSpec::for_page(list, 1.0, 1 << 28).expect("a page of a stated size");
    let processor = timed(|| {
        CpuRasterizer::new()
            .rasterize(list, target)
            .expect("the processor draws it");
    });
    let [first, second] = [(); 2].map(|()| {
        timed(|| {
            device.rasterize(list, target).expect("the device draws it");
        })
    });
    println!(
        "  {name:<14} {:>7} commands  processor {processor:>9.1?}  device {first:>9.1?} then {second:>9.1?}",
        list.command_count()
    );
}

fn main() {
    let steps: Vec<f32> = std::env::args()
        .skip(1)
        .map(|step| step.parse().expect("a step in points"))
        .collect();
    assert!(
        steps.iter().all(|step| *step > 0.0) && !steps.is_empty(),
        "name at least one step, in points and above zero"
    );
    let mut device = QuorraRasterizer::with_options(&render_raster::options()).expect("an adapter");
    for step in steps {
        let sites = along(PAGE.width, step)
            .len()
            .saturating_mul(along(PAGE.height, step).len());
        println!(
            "every {step} pt: {sites} sites, {} path segments",
            sites.saturating_mul(5)
        );
        if sites <= MOST_COPIES {
            measure("copies", &copies(step), &mut device);
        }
        for side in SIDES {
            measure(
                &format!("blocks of {side}²"),
                &blocks(step, side),
                &mut device,
            );
        }
    }
}
