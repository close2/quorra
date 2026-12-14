//! A mark drawn aliased paints every pixel it meets — ISO 32000-2 §10.7.4, ADR 7270.
//!
//! # What the expected values come from
//!
//! §10.7.4 states the pixels a whole-pixel device paints:
//!
//! > A shape shall be scan-converted by painting any pixel whose half-open square region intersects
//! > the shape, no matter how small the intersection is.
//!
//! and makes the shape half-open as the pixel is, "boundaries along their 'floor' sides, but not
//! along their 'ceiling' sides". For a shape with area that is a pixel whose square's interior the
//! shape's interior meets. Each test below states that set without the converter: for a convex
//! shape, a pixel is expected exactly where the shape clipped to the pixel's square
//! (Sutherland–Hodgman) keeps a positive area; for rectangles the set is read off their edges by
//! hand. No renderer enters an expected value.
//!
//! The clause's second sentence is checked beside the first wherever it is implied: "The area
//! covered by painted pixels shall always be at least as large as the area of the original shape."
//! Every mark is drawn with anti-aliasing switched off, which is where this tree paints whole
//! pixels; the anti-aliased branches paint a crossed pixel at its area instead, which is the
//! departure ADR 1560 argues.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    reason = "test code: a panic with a message is the intended failure mode, and the arithmetic \
              and indexing are over rasters this file sized itself"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Clip, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand, Point,
    Raster, Rasterizer as _, Size, TargetSpec, Transform,
};
use render_cpu::CpuRasterizer;

/// The surface's width and height in pixels.
const SIDE: u32 = 20;

/// A path of straight segments through `points`, closed.
fn polygon(subpaths: &[&[(f32, f32)]]) -> Arc<Path> {
    let mut path = Path::new();
    for points in subpaths {
        let mut points = points.iter().map(|&(x, y)| Point::new(x, y));
        path.push(PathCommand::MoveTo(points.next().expect("a first point")));
        for point in points {
            path.push(PathCommand::LineTo(point));
        }
        path.push(PathCommand::Close);
    }
    Arc::new(path)
}

/// A black fill of `path` under `rule`, clipped by `clip`.
fn fill(path: Arc<Path>, rule: FillRule, clip: Option<pdf_render::ClipId>) -> Command {
    Command::Fill {
        path,
        transform: Transform::IDENTITY,
        fill_rule: rule,
        paint: Paint::Solid(Color::BLACK),
        clip,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// `list` drawn without anti-aliasing on a surface whose pixels are the page's units unflipped, so
/// that a pixel `(i, j)` is the square `[i, i+1) × [j, j+1)` of the coordinates the marks state.
fn drawn(list: &DisplayList) -> Raster {
    CpuRasterizer::new()
        .with_anti_alias(false)
        .rasterize(
            list,
            TargetSpec {
                width: SIDE,
                height: SIDE,
                transform: Transform::IDENTITY,
            },
        )
        .expect("the page draws")
}

/// The pixels of `raster` that are not the page's white, as `(column, row)`.
fn painted(raster: &Raster) -> Vec<(u32, u32)> {
    let mut painted = Vec::new();
    for row in 0..raster.height {
        for column in 0..raster.width {
            let at = ((row * raster.width + column) * 4) as usize;
            if raster.data[at..at + 4] != [255; 4] {
                painted.push((column, row));
            }
        }
    }
    painted
}

/// A page holding `path` filled under `rule`.
fn page_of(path: Arc<Path>, rule: FillRule) -> DisplayList {
    let mut list = DisplayList::new(Size::new(SIDE as f32, SIDE as f32));
    list.push(fill(path, rule, None));
    list
}

/// The area of the convex polygon `shape` inside the square `[i, i+1] × [j, j+1]`: the polygon
/// clipped by each of the square's four half-planes in turn, then the shoelace formula.
fn area_in_square(shape: &[(f64, f64)], (column, row): (f64, f64)) -> f64 {
    // Each side as `(a, b, c)`, the half-plane `a x + b y >= c` holding the square.
    let sides: [(f64, f64, f64); 4] = [
        (1.0, 0.0, column),
        (-1.0, 0.0, -(column + 1.0)),
        (0.0, 1.0, row),
        (0.0, -1.0, -(row + 1.0)),
    ];
    let mut kept: Vec<(f64, f64)> = shape.to_vec();
    for (along_x, along_y, bound) in sides {
        let past = |point: (f64, f64)| along_x * point.0 + along_y * point.1 - bound;
        let mut next = Vec::new();
        for index in 0..kept.len() {
            let (from, to) = (kept[index], kept[(index + 1) % kept.len()]);
            let (from_past, to_past) = (past(from), past(to));
            if from_past >= 0.0 {
                next.push(from);
            }
            // Opposite signs, so the two differ and the division is by no zero.
            if (from_past < 0.0) != (to_past < 0.0) {
                let fraction = from_past / (from_past - to_past);
                next.push((
                    from.0 + fraction * (to.0 - from.0),
                    from.1 + fraction * (to.1 - from.1),
                ));
            }
        }
        kept = next;
        if kept.is_empty() {
            return 0.0;
        }
    }
    shoelace(&kept)
}

/// The area of the polygon on `points`.
fn shoelace(points: &[(f64, f64)]) -> f64 {
    let twice: f64 = (0..points.len())
        .map(|k| {
            let (p, q) = (points[k], points[(k + 1) % points.len()]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum();
    twice.abs() / 2.0
}

/// The pixels §10.7.4 paints for the convex polygon `shape`: those whose square it meets with a
/// positive area.
fn expected_for_convex(shape: &[(f32, f32)]) -> Vec<(u32, u32)> {
    let shape: Vec<(f64, f64)> = shape
        .iter()
        .map(|&(x, y)| (f64::from(x), f64::from(y)))
        .collect();
    let mut expected = Vec::new();
    for row in 0..SIDE {
        for column in 0..SIDE {
            if area_in_square(&shape, (f64::from(column), f64::from(row))) > 0.0 {
                expected.push((column, row));
            }
        }
    }
    expected
}

/// How many of `pixels` have their centre inside the convex polygon `shape`.
fn centres_inside(shape: &[(f32, f32)], pixels: &[(u32, u32)]) -> usize {
    pixels
        .iter()
        .filter(|&&(column, row)| {
            let centre = (column as f32 + 0.5, row as f32 + 0.5);
            let sides = (0..shape.len()).map(|k| {
                let (p, q) = (shape[k], shape[(k + 1) % shape.len()]);
                (q.0 - p.0) * (centre.1 - p.1) - (q.1 - p.1) * (centre.0 - p.0)
            });
            let signs: Vec<f32> = sides.collect();
            signs.iter().all(|&s| s > 0.0) || signs.iter().all(|&s| s < 0.0)
        })
        .count()
}

/// A sliver a fiftieth of a pixel tall, across the page at a slant, covers almost no pixel's centre.
/// §10.7.4's "no matter how small the intersection is" paints every pixel it passes through, "so
/// that no shape ever disappears as a result of unfavourable placement relative to the device pixel
/// grid".
#[test]
fn a_sliver_paints_every_pixel_it_passes_through() {
    let sliver = [(1.3, 2.17), (18.6, 9.41), (18.6, 9.43), (1.3, 2.19)];
    let drawn = painted(&drawn(&page_of(polygon(&[&sliver]), FillRule::NonZero)));
    let expected = expected_for_convex(&sliver);
    assert!(
        expected.len() > 20,
        "the sliver crosses {} pixels",
        expected.len()
    );
    assert!(
        centres_inside(&sliver, &expected) < 2,
        "the sliver is a test of the intersection only where it covers almost no centre"
    );
    assert_eq!(drawn, expected, "the pixels the sliver meets");
}

/// A triangle whose oblique sides cross pixels off their centres: each of those is painted, none
/// beyond them, and the painted pixels' area is at least the triangle's, which is §10.7.4's "The
/// area covered by painted pixels shall always be at least as large as the area of the original
/// shape".
#[test]
fn a_triangle_paints_the_pixels_it_meets_and_at_least_its_area() {
    let triangle = [(2.6, 3.3), (17.2, 5.9), (8.1, 16.7)];
    let drawn = painted(&drawn(&page_of(polygon(&[&triangle]), FillRule::NonZero)));
    let expected = expected_for_convex(&triangle);
    assert!(
        centres_inside(&triangle, &expected) < expected.len(),
        "some pixel the triangle meets has its centre outside it"
    );
    assert_eq!(drawn, expected, "the pixels the triangle meets");
    let triangle: Vec<(f64, f64)> = triangle
        .iter()
        .map(|&(x, y)| (f64::from(x), f64::from(y)))
        .collect();
    assert!(
        drawn.len() as f64 >= shoelace(&triangle),
        "painted area against the shape's"
    );
}

/// A rectangle on whole coordinates paints the pixels from its floor sides up to, and not across,
/// its ceiling sides — §10.7.4's half-open shape — and one on fractions paints every pixel it
/// reaches into.
#[test]
fn a_rectangle_paints_from_its_floor_sides_to_its_ceiling_sides() {
    let whole = polygon(&[&[(3.0, 2.0), (9.0, 2.0), (9.0, 6.0), (3.0, 6.0)]]);
    let drawn_whole = painted(&drawn(&page_of(whole, FillRule::NonZero)));
    let expected: Vec<(u32, u32)> = (2..6)
        .flat_map(|row| (3..9).map(move |c| (c, row)))
        .collect();
    assert_eq!(drawn_whole, expected, "columns 3 to 8 and rows 2 to 5");

    let fractional = polygon(&[&[(3.25, 2.5), (8.75, 2.5), (8.75, 5.5), (3.25, 5.5)]]);
    let drawn_fractional = painted(&drawn(&page_of(fractional, FillRule::NonZero)));
    let expected: Vec<(u32, u32)> = (2..6)
        .flat_map(|row| (3..9).map(move |c| (c, row)))
        .collect();
    assert_eq!(
        drawn_fractional, expected,
        "every pixel the rectangle reaches into"
    );
}

/// The pixels of a ring under the even-odd rule: outer `[2.5, 17.5] × [2.5, 13.5]`, hole
/// `[6.25, 13.75] × [5.25, 10.75]`. A pixel's open square meets the ring's interior where it meets
/// the outer rectangle's — columns 2 to 17, rows 2 to 13 — and does not lie within the hole, which
/// the squares of columns 7 to 12 and rows 6 to 9 do.
fn ring_pixels() -> Vec<(u32, u32)> {
    (2..=13)
        .flat_map(|row| (2..=17).map(move |column| (column, row)))
        .filter(|&(column, row)| !((7..=12).contains(&column) && (6..=9).contains(&row)))
        .collect()
}

/// The ring's two subpaths.
fn ring() -> Arc<Path> {
    polygon(&[
        &[(2.5, 2.5), (17.5, 2.5), (17.5, 13.5), (2.5, 13.5)],
        &[(6.25, 5.25), (13.75, 5.25), (13.75, 10.75), (6.25, 10.75)],
    ])
}

/// A hole's edge that crosses a pixel off its centre leaves the pixel painted: the ring meets it.
#[test]
fn a_hole_s_edge_leaves_the_pixels_it_crosses_painted() {
    let drawn = painted(&drawn(&page_of(ring(), FillRule::EvenOdd)));
    assert!(
        drawn.contains(&(6, 7)),
        "the hole's left edge at 6.25 crosses column 6"
    );
    assert_eq!(drawn, ring_pixels(), "the pixels the ring meets");
}

/// "For clipping, the clipping region consists of the set of pixels that would be included by a
/// fill operation": the ring as a clip admits the ring's pixels.
#[test]
fn a_clip_admits_the_pixels_its_fill_paints() {
    let mut list = DisplayList::new(Size::new(SIDE as f32, SIDE as f32));
    let clip = list
        .add_clip(Clip {
            path: Arc::unwrap_or_clone(ring()),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::EvenOdd,
            parent: None,
        })
        .expect("the clip is added");
    let everything = polygon(&[&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)]]);
    list.push(fill(everything, FillRule::NonZero, Some(clip)));
    assert_eq!(
        painted(&drawn(&list)),
        ring_pixels(),
        "the pixels the clip admits"
    );
}

/// A subpath that retraces itself off any one line encloses nothing, and marks nothing (ADR 2330):
/// its edges, stated twice in opposite directions, cancel.
#[test]
fn a_subpath_that_retraces_itself_marks_nothing() {
    let retraced = polygon(&[&[(2.3, 1.7), (15.1, 7.9), (9.4, 13.3), (15.1, 7.9)]]);
    assert_eq!(
        painted(&drawn(&page_of(retraced, FillRule::NonZero))),
        Vec::<(u32, u32)>::new(),
        "no pixel"
    );
}
