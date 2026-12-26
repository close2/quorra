//! A tiling's joined sites against the same sites as separate copies, on **both** backends.
//!
//! ISO 32000-2 §8.7.3.1 paints the cell "as many times as necessary to fill an area", and past a
//! count of copies `pdf_render::JoinedCell` states a block of sites as one path instead (ADR
//! 10202). Two things are asked here of what that draws, at sites few enough to draw either way:
//!
//! - **where no device pixel holds two sites' marks, the two forms are one picture**, whatever
//!   the cell holds — either fill rule, a stroke, several commands, a translucent paint, a box
//!   that cuts the marks and marks that reach their neighbours';
//! - **where a pixel does hold two, the joined form is the one §11.6.2 asks for**: the shares add,
//!   because the tiling is one object (§11.6.7) and "\[p]ortions of an object shall not be
//!   composited with one another".

#![expect(
    clippy::expect_used,
    clippy::cast_precision_loss,
    reason = "test code: a cell that does not draw is the failure, and the lattices are small"
)]

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

use std::sync::Arc;

use pdf_render::display_list::Clip;
use pdf_render::{
    BlendMode, Cell, ClipId, Color, Command, DisplayList, FillRule, Image, ImageSource, JoinedCell,
    LineCap, Mark, Paint, Path, PathCommand, Point, Raster, Rasterizer, SampleAlpha, SampleLayout,
    Size, Stroke, TargetSpec, Transform,
};
use render_raster::QuorraRasterizer;

/// The page every tiling is drawn on.
const PAGE: Size = Size {
    width: 96.0,
    height: 96.0,
};

/// Columns and rows of the lattice, at a step of [`STEP`].
const SITES: i32 = 12;
/// The lattice's spacing, in page units and in device pixels at a scale of one.
const STEP: f32 = 8.0;

/// A closed polygon.
fn polygon(points: &[(f32, f32)]) -> Vec<PathCommand> {
    let mut commands: Vec<PathCommand> = points
        .iter()
        .enumerate()
        .map(|(at, &(x, y))| {
            if at == 0 {
                PathCommand::MoveTo(Point::new(x, y))
            } else {
                PathCommand::LineTo(Point::new(x, y))
            }
        })
        .collect();
    commands.push(PathCommand::Close);
    commands
}

/// A rectangle from one corner to the other.
fn rectangle(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<PathCommand> {
    polygon(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)])
}

fn path(commands: &[PathCommand]) -> Path {
    let mut path = Path::new();
    path.extend(commands);
    path
}

fn colour(r: f32, g: f32, b: f32, a: f32) -> Paint {
    Paint::Solid(Color { r, g, b, a })
}

/// A fill of `commands` where they stand.
fn fill(
    commands: &[PathCommand],
    fill_rule: FillRule,
    paint: Paint,
    clip: Option<ClipId>,
) -> Command {
    Command::Fill {
        path: Arc::new(path(commands)),
        transform: Transform::IDENTITY,
        fill_rule,
        paint,
        clip,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// What draws one cell into a list, and the box it is clipped to where it is.
struct Figure {
    name: &'static str,
    /// Table 74's `/BBox`, where the cell needs it.
    boxed: Option<[f32; 4]>,
    draw: fn(Option<ClipId>) -> Vec<Command>,
    /// The classes the marks' reach divides the lattice into, along each axis.
    stride: (u32, u32),
}

/// A slanted line that enters the cell's box at its side and ends inside it, under `clip`.
///
/// Its first end is past the box and its second is not, so a cap is drawn and a side is cut.
fn line_past_the_box(cap: LineCap, clip: Option<ClipId>) -> Command {
    Command::Stroke {
        path: Arc::new(path(&[
            PathCommand::MoveTo(Point::new(-5.0, 3.0)),
            PathCommand::LineTo(Point::new(4.5, 4.6)),
        ])),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width: 1.4,
            cap,
            ..Stroke::default()
        },
        paint: colour(0.4, 0.0, 0.0, 1.0),
        clip,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// The cells: one for each way a site could be got wrong by being joined.
const FIGURES: [Figure; 11] = [
    Figure {
        name: "one filled polygon",
        boxed: None,
        draw: |clip| {
            vec![fill(
                &polygon(&[(1.0, 1.2), (6.0, 2.0), (2.5, 6.3)]),
                FillRule::NonZero,
                colour(0.0, 0.0, 0.5, 1.0),
                clip,
            )]
        },
        stride: (1, 1),
    },
    Figure {
        name: "a ring under the even-odd rule",
        boxed: None,
        draw: |clip| {
            let mut ring = rectangle(1.0, 1.0, 7.0, 7.0);
            ring.extend(rectangle(2.5, 2.5, 5.0, 5.5));
            vec![fill(
                &ring,
                FillRule::EvenOdd,
                colour(0.0, 0.4, 0.0, 1.0),
                clip,
            )]
        },
        stride: (1, 1),
    },
    Figure {
        name: "a stroked diagonal",
        boxed: None,
        draw: |clip| {
            vec![Command::Stroke {
                path: Arc::new(path(&[
                    PathCommand::MoveTo(Point::new(1.5, 1.5)),
                    PathCommand::LineTo(Point::new(6.0, 6.5)),
                ])),
                transform: Transform::IDENTITY,
                stroke: Stroke {
                    width: 1.4,
                    ..Stroke::default()
                },
                paint: colour(0.4, 0.0, 0.0, 1.0),
                clip,
                mask: None,
                blend: BlendMode::Normal,
            }]
        },
        stride: (1, 1),
    },
    Figure {
        name: "a ground and a mark on it",
        boxed: None,
        draw: |clip| {
            vec![
                fill(
                    &rectangle(0.0, 0.0, 8.0, 8.0),
                    FillRule::NonZero,
                    colour(1.0, 0.8, 0.8, 1.0),
                    clip,
                ),
                fill(
                    &polygon(&[(2.0, 2.0), (6.0, 3.0), (3.0, 6.0)]),
                    FillRule::NonZero,
                    colour(0.0, 0.0, 0.6, 1.0),
                    clip,
                ),
            ]
        },
        stride: (1, 1),
    },
    Figure {
        name: "translucent marks",
        boxed: None,
        draw: |clip| {
            vec![
                fill(
                    &rectangle(1.0, 1.0, 6.0, 6.0),
                    FillRule::NonZero,
                    colour(0.0, 0.0, 0.8, 0.5),
                    clip,
                ),
                fill(
                    &polygon(&[(2.0, 2.0), (7.0, 3.0), (3.0, 7.0)]),
                    FillRule::NonZero,
                    colour(0.8, 0.0, 0.0, 0.5),
                    clip,
                ),
            ]
        },
        stride: (1, 1),
    },
    Figure {
        name: "one colour reaching the next two cells",
        boxed: None,
        draw: |clip| {
            vec![fill(
                &rectangle(1.0, 1.0, 19.0, 5.0),
                FillRule::NonZero,
                colour(0.0, 0.0, 0.8, 0.5),
                clip,
            )]
        },
        stride: (3, 1),
    },
    Figure {
        name: "a fill the cell's box cuts",
        boxed: Some([0.0, 0.0, 6.0, 8.0]),
        draw: |clip| {
            vec![fill(
                &polygon(&[(-5.0, 1.0), (14.0, 2.0), (2.5, 6.3)]),
                FillRule::NonZero,
                colour(0.0, 0.0, 0.5, 1.0),
                clip,
            )]
        },
        stride: (1, 1),
    },
    Figure {
        name: "a stroke the cell's box cuts",
        boxed: Some([0.0, 0.0, 6.0, 8.0]),
        draw: |clip| vec![line_past_the_box(LineCap::Butt, clip)],
        stride: (1, 1),
    },
    Figure {
        name: "a stroke with square caps the cell's box cuts",
        boxed: Some([0.0, 0.0, 6.0, 8.0]),
        draw: |clip| vec![line_past_the_box(LineCap::Square, clip)],
        stride: (1, 1),
    },
    // A round cap's outline is curved, so the box stays a clip and the stroke's reach counts.
    Figure {
        name: "a stroke with round caps the cell's box cuts",
        boxed: Some([0.0, 0.0, 6.0, 8.0]),
        draw: |clip| vec![line_past_the_box(LineCap::Round, clip)],
        stride: (2, 1),
    },
    // Four samples a side over eight units, of four greys no neighbour shares.
    Figure {
        name: "a bitmap that fills its step",
        boxed: Some([0.0, 0.0, 8.0, 8.0]),
        draw: |clip| {
            let samples = (0_u8..16).map(|at| at.wrapping_mul(53)).collect();
            vec![Command::Image {
                image: ImageSource::Decoded(Image {
                    width: 4,
                    height: 4,
                    data: Arc::new(samples),
                    layout: SampleLayout::Grey,
                    interpolate: false,
                    sample_alpha: SampleAlpha::Opacity,
                }),
                transform: Transform::scale(8.0, 8.0),
                alpha: 1.0,
                clip,
                mask: None,
                blend: BlendMode::Normal,
            }]
        },
        stride: (1, 1),
    },
];

/// The two statements of one lattice: a copy a site, and one block a class.
fn both_forms(figure: &Figure) -> [DisplayList; 2] {
    [false, true].map(|joined| {
        let mut list = DisplayList::new(PAGE);
        let page = list
            .add_clip(Clip {
                path: path(&rectangle(3.0, 3.0, 90.0, 93.0)),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("a clip");
        let clip = figure.boxed.map_or(page, |[x0, y0, x1, y1]| {
            list.add_clip(Clip {
                path: path(&rectangle(x0, y0, x1, y1)),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: Some(page),
            })
            .expect("a clip")
        });
        let at = Mark::of(&list);
        for command in (figure.draw)(Some(clip)) {
            list.push(command);
        }
        let cell = Cell::drawn(&list, at, Some(page));
        let step =
            |column: i32, row: i32| Transform::translate(column as f32 * STEP, row as f32 * STEP);
        if joined {
            let joined = JoinedCell::of(&cell, &list, Transform::IDENTITY, (STEP, STEP))
                .expect("a cell of paths is joined");
            let (across, up) = joined.stride();
            assert_eq!(
                (across.get(), up.get()),
                figure.stride,
                "{}: the classes the marks' reach asks for",
                figure.name
            );
            list.split_off_commands(0);
            let (across, up) = (across.get().cast_signed(), up.get().cast_signed());
            for row in 0..up {
                for column in 0..across {
                    let mut sites = Vec::new();
                    for y in (row..SITES).step_by(up.unsigned_abs() as usize) {
                        for x in (column..SITES).step_by(across.unsigned_abs() as usize) {
                            let by = step(x, y);
                            sites.push(Point::new(by.e, by.f));
                        }
                    }
                    let side = SITES.unsigned_abs();
                    let block = if (across, up) == (1, 1) {
                        joined.whole_block(&sites, side, side)
                    } else {
                        joined.block(&sites)
                    };
                    block.lay(&mut list, Transform::IDENTITY).expect("a block");
                }
            }
        } else {
            for row in 0..SITES {
                for column in 0..SITES {
                    if (column, row) != (0, 0) {
                        cell.repeat(&mut list, step(column, row)).expect("a copy");
                    }
                }
            }
        }
        list
    })
}

/// `list` on the processor and on the device, `scale` device pixels to a page unit.
fn drawn(list: &DisplayList, scale: f32, device: &mut QuorraRasterizer) -> [Raster; 2] {
    let target = TargetSpec::for_page(list, scale, 1 << 28).expect("a page of a stated size");
    [
        render_cpu::CpuRasterizer::new()
            .rasterize(list, target)
            .expect("the processor draws it"),
        device.rasterize(list, target).expect("the device draws it"),
    ]
}

/// The most any channel of any pixel differs.
fn furthest(a: &Raster, b: &Raster) -> u8 {
    a.data
        .iter()
        .zip(&b.data)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

/// §8.7.3.1: a block of sites is those sites, on both backends.
///
/// Every figure's marks keep a whole device pixel clear of the next site's of its own class, so
/// the two statements are the same picture and nothing has to be allowed for but the last bit of
/// a channel. The processor's copies are what both backends' blocks are held to. The device's own
/// copies are held to it only where every site stands on a whole pixel: elsewhere its atlas places
/// a small outline at the nearest quantum of a pixel (`examples/quantum_diff`), which a block,
/// one large outline, is too big for.
#[test]
fn joined_sites_are_the_separate_ones_where_no_pixel_is_shared() {
    gpu_lock_hook::install();
    let mut device =
        QuorraRasterizer::new_headless().expect("no adapter for raster — these tests do not skip");
    for figure in &FIGURES {
        let [separate, joined] = both_forms(figure);
        assert!(
            joined.command_count() < separate.command_count() / 8,
            "{}: {} commands joined against {}",
            figure.name,
            joined.command_count(),
            separate.command_count()
        );
        for (scale, on_whole_pixels) in [(1.0, true), (2.5, false)] {
            let [expected, on_the_device] = drawn(&separate, scale, &mut device);
            let [processor, device] = drawn(&joined, scale, &mut device);
            let mut held = vec![
                ("blocks on the processor", processor),
                ("blocks on the device", device),
            ];
            if on_whole_pixels {
                held.push(("copies on the device", on_the_device));
            }
            for (form, raster) in &held {
                let apart = furthest(&expected, raster);
                assert!(
                    apart <= 1,
                    "{} at {scale}: {form} are {apart} of 255 from the processor's copies",
                    figure.name
                );
            }
        }
    }
}

/// §11.6.2: where two sites share a device pixel their shares add.
///
/// A cell half filled is half a tiling whatever its size: at two sites to a device pixel in each
/// direction every pixel holds four half-filled cells, so it is half covered — 127.5 of 255. The
/// copies composite their four eighths instead and leave `(7/8)^4` of the ground, 0.586, which is
/// 21 levels light.
#[test]
fn sites_that_share_a_pixel_add_their_coverage() {
    gpu_lock_hook::install();
    let mut device =
        QuorraRasterizer::new_headless().expect("no adapter for raster — these tests do not skip");
    let figure = Figure {
        name: "half a cell",
        boxed: None,
        draw: |clip| {
            vec![fill(
                &rectangle(0.0, 0.0, 4.0, 8.0),
                FillRule::NonZero,
                colour(0.0, 0.0, 0.0, 1.0),
                clip,
            )]
        },
        stride: (1, 1),
    };
    let [separate, joined] = both_forms(&figure);
    let scale = 1.0 / 16.0;
    // The pixel at (2, 2) is well inside the clip and the lattice both.
    let middle = |raster: &Raster| raster.data[(2 * raster.width as usize + 2) * 4];
    let copies = drawn(&separate, scale, &mut device).each_ref().map(middle);
    let blocks = drawn(&joined, scale, &mut device).each_ref().map(middle);
    for (copies, blocks) in copies.into_iter().zip(blocks) {
        assert!(
            blocks.abs_diff(127) <= 1,
            "four half-filled cells in a pixel cover half of it: {blocks} of 255"
        );
        assert!(
            copies.abs_diff(149) <= 3,
            "the copies leave (7/8)^4 of the ground: {copies} of 255"
        );
    }
}
