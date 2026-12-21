//! The press's ending, worked from §11.3.4's additive form and §11.4.7's page over paper.

use std::sync::Arc;

use pdf_render::{
    BlendMode, BlendingSpace, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand,
    Point, Size, TargetSpec, Transform,
};

use crate::{CpuRasterError, CpuRasterizer};

/// A ten-by-ten page, one pixel a point.
const SIDE: u32 = 10;
/// [`SIDE`] in points.
const SIDE_POINTS: f32 = 10.0;

fn square(left: f32, top: f32, side: f32) -> Path {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(left, top)));
    path.push(PathCommand::LineTo(Point::new(left + side, top)));
    path.push(PathCommand::LineTo(Point::new(left + side, top + side)));
    path.push(PathCommand::LineTo(Point::new(left, top + side)));
    path.push(PathCommand::Close);
    path
}

fn fill(path: Path, color: Color) -> Command {
    Command::Fill {
        path: Arc::new(path),
        transform: Transform::IDENTITY,
        paint: Paint::Solid(color),
        fill_rule: FillRule::NonZero,
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    }
}

fn page() -> DisplayList {
    DisplayList::new(Size {
        width: SIDE_POINTS,
        height: SIDE_POINTS,
    })
}

fn target() -> TargetSpec {
    TargetSpec {
        width: SIDE,
        height: SIDE,
        transform: Transform::IDENTITY,
    }
}

/// A conversion out of the press, which the press's ending never reads: any grid of the right
/// shape will do.
fn any_space() -> BlendingSpace {
    BlendingSpace::new(2, Arc::from(vec![[0.5_f32; 3]; 16])).expect("a grid of side two")
}

/// Two marks, each given as the pair `pdf-model` builds (`DisplayList::set_blending`): the
/// chromatic list carries the additive complements of cyan, magenta and yellow, the black list
/// black's complement in each channel. A solid `0 0 0 1 k` over the left half, and a cyan
/// `1 0 0 0 k` at alpha one half over the right half's top.
fn press_page() -> DisplayList {
    let mut chromatic = page();
    let mut black = page();
    let left = square(0.0, 0.0, 5.0);
    let right = square(5.0, 0.0, 5.0);
    let colour = |r, g, b, a| Color { r, g, b, a };
    chromatic.push(fill(left.clone(), colour(1.0, 1.0, 1.0, 1.0)));
    black.push(fill(left, colour(0.0, 0.0, 0.0, 1.0)));
    chromatic.push(fill(right.clone(), colour(0.0, 1.0, 1.0, 0.5)));
    black.push(fill(right, colour(1.0, 1.0, 1.0, 0.5)));
    chromatic.set_blending(any_space(), black);
    chromatic
}

fn at(raster: &crate::PressRaster, x: u32, y: u32) -> [u8; 4] {
    let index = y
        .checked_mul(raster.width)
        .and_then(|row| row.checked_add(x))
        .and_then(|pixel| usize::try_from(pixel).ok())
        .expect("a pixel of the page");
    *raster
        .cmyk
        .as_chunks::<4>()
        .0
        .get(index)
        .expect("a pixel of the raster")
}

/// §8.6.5.7: in the press's own space the components are the output. A solid `K` is black alone
/// — no cyan, magenta or yellow comes back, which is the loss ADR 3909 priced — and a cyan at
/// alpha one half over paper is half the ink, `α − v` with `v` the premultiplied complement:
/// 128 − 0 for cyan, 128 − 128 for magenta and yellow. Paper nothing painted is no ink.
#[test]
fn a_press_page_is_its_own_ink_on_paper() {
    let drawn = CpuRasterizer::new()
        .rasterize_press(&press_page(), target())
        .expect("a page composited in four components");
    assert_eq!((drawn.width, drawn.height), (SIDE, SIDE));
    assert_eq!(
        drawn.cmyk.len(),
        400,
        "four bytes for each of a hundred pixels"
    );
    assert_eq!(at(&drawn, 2, 2), [0, 0, 0, 255]);
    assert_eq!(at(&drawn, 7, 2), [128, 0, 0, 0]);
    let unpainted = SIDE - 1;
    assert_eq!(at(&drawn, 7, unpainted), [0, 0, 0, 0]);
    let mut paper = page();
    paper.set_blending(any_space(), page());
    let blank = CpuRasterizer::new()
        .rasterize_press(&paper, target())
        .expect("an empty press page");
    assert!(blank.cmyk.iter().all(|&ink| ink == 0));
}

/// A list that composites in the device's three components is not a press's ink, and is refused
/// by name before anything is drawn.
#[test]
fn a_page_not_in_four_components_is_refused_by_name() {
    let mut list = page();
    list.push(fill(
        square(0.0, 0.0, 5.0),
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        },
    ));
    assert_eq!(
        CpuRasterizer::new().rasterize_press(&list, target()),
        Err(CpuRasterError::NotInPress(
            "the page does not composite in four components"
        ))
    );
}

/// ISO 32000-2 §10.5 on the press: "a CMYK device shall use all four" functions, each on its
/// colourant's additive form — "If the component is subtractive … it shall be converted to
/// additive form by subtracting it from 1.0 before it is passed to the transfer function" — and
/// its output "is always in additive form". Under `1 − x` on every component a solid `0 0 0 1 k`
/// is, per colourant `c`, additive `1 − c`, mapped to `c`, so its ink is `1 − c`: cyan, magenta
/// and yellow solid and no black. Paper no mark covers takes the page's default and stays no ink.
#[test]
fn transfer_functions_go_on_the_presss_planes() {
    let mut chromatic = page();
    let mut black = page();
    let left = square(0.0, 0.0, 5.0);
    let colour = |r, g, b| Color { r, g, b, a: 1.0 };
    let mark = fill(left.clone(), colour(1.0, 1.0, 1.0));
    let mut table = [0_u8; 256];
    for (input, output) in (0_u8..=255).zip(table.iter_mut()) {
        *output = 255 - input;
    }
    let mut transfers = pdf_render::TransferBuilder::default();
    transfers.push(
        Some(Arc::new(pdf_render::TransferMap::uniform(table))),
        &mark,
    );
    chromatic.push(mark);
    black.push(fill(left, colour(0.0, 0.0, 0.0)));
    chromatic.set_transfers(transfers.finish().expect("one mark carries a function"));
    chromatic.set_blending(any_space(), black);
    let drawn = CpuRasterizer::new()
        .rasterize_press(&chromatic, target())
        .expect("a press page carrying transfer functions");
    assert_eq!(at(&drawn, 2, 2), [255, 255, 255, 0]);
    assert_eq!(at(&drawn, 7, 2), [0, 0, 0, 0]);
}

/// ISO 32000-2 §10.5 on a page converted into a press at the output: "the PDF processor shall
/// apply the transfer function after performing any needed conversions between colour spaces", and
/// "a CMYK device shall use all four". So the draw for the conversion leaves the screen's colour as
/// the page painted it — a red `1 0 0 rg` square stays `(255, 0, 0)` though `rasterize` maps it
/// through `1 − x` to `(0, 255, 255)` — and the functions go on the converted ink. There, each
/// colourant `c` is passed as additive `1 − c` ("converted to additive form by subtracting it from
/// 1.0") and `1 − x` answers `c`, additive again, so the ink is `1 − c`: a converted
/// `(255, 128, 0, 64)` becomes `(0, 127, 255, 191)` under the mark. Paper outside it takes the
/// page's default and keeps whatever the conversion gave it.
#[test]
fn a_converted_page_takes_its_transfer_functions_on_the_presss_four() {
    let mut list = page();
    let mark = fill(
        square(0.0, 0.0, 5.0),
        Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        },
    );
    let mut table = [0_u8; 256];
    for (input, output) in (0_u8..=255).zip(table.iter_mut()) {
        *output = 255 - input;
    }
    let mut transfers = pdf_render::TransferBuilder::default();
    transfers.push(
        Some(Arc::new(pdf_render::TransferMap::uniform(table))),
        &mark,
    );
    list.push(mark);
    list.set_transfers(transfers.finish().expect("one mark carries a function"));
    let mut rasterizer = CpuRasterizer::new();
    let pixel = |raster: &pdf_render::Raster, x: usize, y: usize| -> [u8; 4] {
        *raster
            .data
            .as_chunks::<4>()
            .0
            .get(y * SIDE as usize + x)
            .expect("a pixel of the raster")
    };
    let screen = pdf_render::Rasterizer::rasterize(&mut rasterizer, &list, target())
        .expect("the screen's draw");
    assert_eq!(pixel(&screen, 2, 2), [0, 255, 255, 255]);
    let unmapped = rasterizer
        .rasterize_for_conversion(&list, target())
        .expect("the draw a conversion takes");
    assert_eq!(pixel(&unmapped, 2, 2), [255, 0, 0, 255]);
    let mut cmyk = [255_u8, 128, 0, 64].repeat(SIDE as usize * SIDE as usize);
    rasterizer
        .transfer_converted(&list, target(), &mut cmyk)
        .expect("the functions on the converted page");
    let converted = crate::PressRaster {
        width: SIDE,
        height: SIDE,
        cmyk,
    };
    assert_eq!(at(&converted, 2, 2), [0, 127, 255, 191]);
    assert_eq!(at(&converted, 7, 7), [255, 128, 0, 64]);
}
