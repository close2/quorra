//! One object drawn in portions meets the backdrop once — ISO 32000-2 §11.6.2, ADR 9686.
//!
//! # What the expected values come from
//!
//! §11.6.2:
//!
//! > Portions of an object shall not be composited with one another, even if they are described in
//! > a way that would seem to cause overlaps
//!
//! So black at an alpha of one half over white leaves 128 wherever the object covers a whole pixel,
//! however many of its portions cover it, and a portion that covers a share `f` of a pixel leaves
//! `255 · (1 − f/2)`. A round dot of width `w` covers `πw²/4` of a square pixel around it: §8.5.3.2
//! makes it a "filled circle centred at the single point", and §8.4.3.3 gives a zero-length dash
//! two semicircular caps "with a diameter equal to the line width".

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a rasteriser that refuses one of these scenes should fail loudly, and \
              the arithmetic is over a raster of known size"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Color, Command, DisplayList, FillRule, LineCap, Paint, Path, PathCommand, Point,
    Raster, Rasterizer as _, Size, Stroke, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;

/// The page's side, in units and in pixels.
const SIDE: u16 = 80;

/// Black at an alpha of one half.
const HALF: Paint = Paint::Solid(Color::rgba(0.0, 0.0, 0.0, 0.5));

/// The device row of a page ordinate, `y` a pixel's centre.
fn row(y: f32) -> usize {
    (0..usize::from(SIDE))
        .find(|row| {
            let centre = f32::from(u16::try_from(*row).unwrap_or(0)) + 0.5;
            (f32::from(SIDE) - y - centre).abs() < 0.5
        })
        .expect("on the page")
}

/// A path of these commands.
fn path(commands: &[PathCommand]) -> Arc<Path> {
    let mut path = Path::new();
    path.extend(commands);
    Arc::new(path)
}

/// `x y w h re`.
fn re(x: f32, y: f32, width: f32, height: f32) -> [PathCommand; 5] {
    [
        PathCommand::MoveTo(Point::new(x, y)),
        PathCommand::LineTo(Point::new(x + width, y)),
        PathCommand::LineTo(Point::new(x + width, y + height)),
        PathCommand::LineTo(Point::new(x, y + height)),
        PathCommand::Close,
    ]
}

/// A fill of `path` in `paint`.
fn fill(path: Arc<Path>, paint: Paint, blend: BlendMode) -> Command {
    Command::Fill {
        path,
        transform: Transform::IDENTITY,
        fill_rule: FillRule::NonZero,
        paint,
        clip: None,
        mask: None,
        blend,
    }
}

/// A round-capped stroke of `path`.
fn stroke(path: Arc<Path>, width: f32, dash: &[f32], paint: Paint, blend: BlendMode) -> Command {
    Command::Stroke {
        path,
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width,
            cap: LineCap::Round,
            dash_array: dash.to_vec(),
            ..Stroke::default()
        },
        paint,
        clip: None,
        mask: None,
        blend,
    }
}

/// The red channel of `command` drawn over white at one pixel a unit, row by row.
fn reds(command: Command) -> Vec<Vec<u8>> {
    let side = f32::from(SIDE);
    let mut list = DisplayList::new(Size::new(side, side));
    list.push(fill(
        path(&re(0.0, 0.0, side, side)),
        Paint::Solid(Color::WHITE),
        BlendMode::Normal,
    ));
    list.push(command);
    let target = TargetSpec::for_page(&list, 1.0, 1 << 20).expect("a valid target");
    let raster: Raster = CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("the scene is supported");
    raster
        .data
        .as_chunks::<4>()
        .0
        .chunks(usize::from(SIDE))
        .map(|row| row.iter().map(|pixel| pixel[0]).collect())
        .collect()
}

/// The darkness of columns `from..until` of every row, in black pixels.
fn ink(rows: &[Vec<u8>], from: usize, until: usize) -> f64 {
    rows.iter()
        .flat_map(|row| &row[from..until])
        .map(|&red| f64::from(255 - red) / 255.0)
        .sum()
}

/// A dot under a pixel wide keeps its own area where the stroke's rest and its dots are united.
///
/// `[6 3 0 3] 0 d` from x = 10.5: a dash of six units ends at 16.75 with its cap, the zero-length
/// one is at 19.5, and the next begins at 22.25. So columns 17 to 21 hold one dot and nothing
/// else, and its ink is its circle's area at the paint's alpha.
#[test]
fn a_thin_dot_beside_its_dashes_keeps_its_area() {
    let line = || {
        path(&[
            PathCommand::MoveTo(Point::new(10.5, 50.5)),
            PathCommand::LineTo(Point::new(70.5, 50.5)),
        ])
    };
    let width = 0.5_f32;
    let circle = std::f64::consts::FRAC_PI_4 * f64::from(width * width);
    for (paint, blend, alpha) in [
        (HALF, BlendMode::Normal, 0.5),
        (Paint::Solid(Color::BLACK), BlendMode::Multiply, 1.0),
    ] {
        let rows = reds(stroke(line(), width, &[6.0, 3.0, 0.0, 3.0], paint, blend));
        let (got, expected) = (ink(&rows, 17, 22), circle * alpha);
        assert!(
            (got - expected).abs() < 0.2 * expected,
            "{blend:?}: {got} of a pixel of ink where the dot's area is {expected}"
        );
    }
}

/// `1 J 1 w 20 50.5 m 40 50.5 l 30 50.5 m h S`: the line fills one row of pixels, so the dot adds
/// nothing to it.
#[test]
fn a_dot_on_its_own_stroke_adds_nothing_to_it() {
    let rows = reds(stroke(
        path(&[
            PathCommand::MoveTo(Point::new(20.0, 50.5)),
            PathCommand::LineTo(Point::new(40.0, 50.5)),
            PathCommand::MoveTo(Point::new(30.0, 50.5)),
            PathCommand::Close,
        ]),
        1.0,
        &[],
        HALF,
        BlendMode::Normal,
    ));
    let line = &rows[row(50.5)][21..39];
    assert!(
        line.iter().all(|red| (127..=128).contains(red)),
        "one object at one alpha is one level: {line:?}"
    );
}

/// `10 10 40 40 re 20 30.5 20 0 re f`: the rectangle of no height lies inside the square, so the
/// mark §10.7.4 gives it covers pixels the square has covered already.
#[test]
fn a_collapsed_subpath_inside_its_own_fill_adds_nothing_to_it() {
    let mut commands = re(10.0, 10.0, 40.0, 40.0).to_vec();
    commands.extend(re(20.0, 30.5, 20.0, 0.0));
    let shape = path(&commands);
    for (paint, blend, level) in [
        (HALF, BlendMode::Normal, 127..=128),
        (
            Paint::Solid(Color::rgb(0.5, 0.5, 0.5)),
            BlendMode::Multiply,
            127..=128,
        ),
    ] {
        let rows = reds(fill(Arc::clone(&shape), paint, blend));
        let across = &rows[row(30.5)][11..49];
        assert!(
            across.iter().all(|red| level.contains(red)),
            "{blend:?}: one object at one alpha is one level: {across:?}"
        );
    }
}

/// The part of such a mark outside the area is still drawn, at the same single application.
#[test]
fn a_collapsed_subpath_crossing_its_own_fill_is_drawn_outside_it() {
    let mut commands = re(10.0, 10.0, 40.0, 40.0).to_vec();
    commands.extend(re(20.0, 30.5, 50.0, 0.0));
    let rows = reds(fill(path(&commands), HALF, BlendMode::Normal));
    let across = &rows[row(30.5)][11..69];
    assert!(
        across.iter().all(|red| (127..=128).contains(red)),
        "one level from inside the square to the mark's end: {across:?}"
    );
    assert_eq!(rows[row(31.5)][60], 255, "and no row beside the mark");
}
