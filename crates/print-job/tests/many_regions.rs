//! A page of many small regions the oracle draws, among marks the markup states: what each region
//! costs is the marks that touch it, and not the page's marks up to it (ADR 10212).
//!
//! The page is a grid of cells, each a plain square with a `Multiply` one laid over half of it
//! (§11.3.5: "source and backdrop colours are multiplied", which XPS cannot state), so that every
//! second command is a region of its own and each region shows two marks.
#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that does not write must fail loudly, and the arithmetic is on \
              a page of a few thousand small squares"
)]

use std::sync::Arc;

use pdf_render::paint::{BlendMode, Color, Paint};
use pdf_render::{
    Command, DisplayList, FillRule, Path, PathCommand, Point, Rect, Size, TargetSpec, Transform,
};
use print_job::check;
use print_job::ticket::Ticket;
use print_job::xps::{self, Construct, Limits, PageToWrite, Written};

/// The side of one cell in points; its marks are 2 across, which leaves clear pixels between one
/// region and the next.
const CELL: u16 = 8;

fn square(x: f32, y: f32, green: f32, blend: BlendMode) -> Command {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(x, y)));
    path.push(PathCommand::LineTo(Point::new(x + 2.0, y)));
    path.push(PathCommand::LineTo(Point::new(x + 2.0, y + 2.0)));
    path.push(PathCommand::LineTo(Point::new(x, y + 2.0)));
    path.push(PathCommand::Close);
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint: Paint::Solid(Color {
            r: 0.9,
            g: green,
            b: 0.4,
            a: 1.0,
        }),
        clip: None,
        mask: None,
        blend,
    }
}

/// `columns` × `rows` cells, so as many regions and twice as many commands.
fn cells(columns: u16, rows: u16) -> DisplayList {
    let size = Size::new(f32::from(columns * CELL), f32::from(rows * CELL));
    let mut list = DisplayList::new(size);
    list.set_content_clip(Rect::from_corners(
        Point::new(0.0, 0.0),
        Point::new(size.width, size.height),
    ));
    for row in 0..rows {
        for column in 0..columns {
            let (x, y) = (f32::from(column * CELL) + 2.0, f32::from(row * CELL) + 2.0);
            let green = f32::from(column % 7) / 7.0;
            list.push(square(x, y, green, BlendMode::Normal));
            list.push(square(x + 1.0, y + 1.0, 0.8, BlendMode::Multiply));
        }
    }
    list
}

fn target(list: &DisplayList) -> TargetSpec {
    TargetSpec::for_page(list, 1.0, 1 << 26).expect("a small page")
}

fn written(list: &DisplayList) -> Written {
    xps::write(
        &[PageToWrite {
            list,
            target: target(list),
            glyphs: &[],
            tiled_fills: &[],
            images: &[],
            colours: &[],
        }],
        &Ticket::default(),
        &xps::Options::default(),
    )
    .expect("the page writes")
}

/// The oracle is given each region's own marks and what stands near them, so four times the
/// regions is about four times the commands given to it. Given the page up to each region, it
/// would be sixteen times: the k-th of `n` regions is shown by `2k` commands, `n(n + 1)` in all.
///
/// A region at the page's edge has fewer neighbours than one inside it, and the smaller page has
/// the larger share of those; the bound of five leaves room for that and none for the square.
#[test]
fn what_the_oracle_is_given_grows_with_the_regions_and_not_with_their_square() {
    let given = |columns: u16, rows: u16| {
        let written = written(&cells(columns, rows));
        let regions = usize::from(columns) * usize::from(rows);
        assert_eq!(written.fallbacks.len(), regions);
        assert!(
            written
                .fallbacks
                .iter()
                .all(|region| region.construct == Construct::BlendMode && region.commands >= 2)
        );
        written
            .fallbacks
            .iter()
            .map(|region| region.commands)
            .sum::<usize>()
    };
    let (few, many) = (given(20, 20), given(40, 40));
    assert!(
        many <= few * 5,
        "{few} commands for 400 regions, {many} for 1600"
    );
}

/// What is left out marks nothing: the page reads back as the oracle draws it, at every region.
#[test]
fn the_page_of_many_regions_reads_back_as_the_oracle_draws_it() {
    let list = cells(20, 20);
    let written = written(&list);
    let read = xps::read(&written.package, &Limits::default()).expect("the package reads back");
    let compared = check::read_back(&list, &read[0], target(&list)).expect("both draw");
    assert!(compared.within_bound(), "{compared:?}");
    assert!(compared.keeps_every_mark(), "{compared:?}");
}
