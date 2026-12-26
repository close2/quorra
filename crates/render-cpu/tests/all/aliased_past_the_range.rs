//! A mark drawn aliased past the scan converter's range is the page's on every surface — ISO
//! 32000-2 §10.7.4, ADR 5767.
//!
//! # What the expected values come from
//!
//! §10.7.4 identifies a pixel by its device coordinates alone:
//!
//! > Pixel boundaries always fall on integer coordinates in device space.
//!
//! A strip and a window are rectangles of the page's own device grid whose corners are whole
//! pixels, so every pixel of one is a pixel of the page and owes what the page drawn whole has
//! there. No renderer enters the expected value: each test draws the page whole and compares every
//! division of it with the same pixels of it, byte for byte.
//!
//! # What the marks are
//!
//! Shapes wider than `render_cpu`'s measured range of 32 767 pixels, which no measurement takes
//! and which are therefore drawn aliased: shallow polygons under both fill rules, a curve, and a
//! stroke's outline, each edge crossing every row the divisions below cut at at a fraction of a
//! pixel off a column. `tiny-skia`'s aliased converter chopped such an edge at a surface's first
//! row and stepped its fixed-point walk from the chop, so before ADR 5767 a strip's first rows
//! moved the edge by a pixel against the page drawn whole — 7 203 pixels on `evince-1013-0.pdf`.
//! A clip of the same width is drawn as a fill's region is, and is asked the same.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "test code: a panic with a message is the intended failure mode, and the arithmetic \
              is over rasters this file sized itself"
)]

use std::sync::Arc;

use pdf_render::{
    BlendMode, Clip, Color, Command, DisplayList, FillRule, LineCap, LineJoin, Paint, Path,
    PathCommand, Point, Raster, Rasterizer as _, Size, Stroke, TargetSpec, Transform,
};
use render_cpu::{CpuRasterError, CpuRasterizer, Shown};

/// The page's width in pixels: past the measured range of 32 767.
const WIDE: u32 = 40_000;

/// The page's height in pixels.
const TALL: u32 = 48;

/// The rows every division below cuts at.
const CUTS: [u32; 3] = [9, 22, 37];

/// A page inside every range: drawn aliased only where anti-aliasing is switched off.
const NARROW: u32 = 3_000;

/// One pixel a unit on a page `wide` pixels across, flipped as `TargetSpec::for_page` flips a page.
fn target(wide: u32) -> TargetSpec {
    TargetSpec {
        width: wide,
        height: TALL,
        transform: Transform::new(1.0, 0.0, 0.0, -1.0, 0.0, TALL as f32),
    }
}

/// The rasterizer each test draws with: anti-aliased as asked, or with it switched off.
fn rasterizer(anti_alias: bool) -> CpuRasterizer {
    CpuRasterizer::new().with_anti_alias(anti_alias)
}

/// A path of straight segments through `points`, closed where `close` says.
fn polygon(points: &[(f32, f32)], close: bool) -> Arc<Path> {
    let mut path = Path::new();
    let mut points = points.iter().map(|&(x, y)| Point::new(x, y));
    path.push(PathCommand::MoveTo(points.next().expect("a first point")));
    for point in points {
        path.push(PathCommand::LineTo(point));
    }
    if close {
        path.push(PathCommand::Close);
    }
    Arc::new(path)
}

/// A fill of `path` under `rule` in `color`.
fn fill(
    path: Arc<Path>,
    rule: FillRule,
    color: Color,
    clip: Option<pdf_render::ClipId>,
) -> Command {
    Command::Fill {
        path,
        transform: Transform::IDENTITY,
        fill_rule: rule,
        paint: Paint::Solid(color),
        clip,
        mask: None,
        blend: BlendMode::Normal,
    }
}

/// The marks: every edge runs the page's width and climbs a few rows across it, so it crosses a
/// row the divisions cut at somewhere along it at a fraction of a pixel off a column.
fn page(wide: u32) -> DisplayList {
    let mut list = DisplayList::new(Size::new(wide as f32, TALL as f32));
    let right = wide as f32 - 31.7;
    let across = wide as f32 / WIDE as f32;
    // A shallow quadrilateral under the non-zero rule.
    list.push(fill(
        polygon(
            &[
                (13.3, 3.21),
                (right, 17.83),
                (right - 9.1, 29.4),
                (41.9, 11.07),
            ],
            true,
        ),
        FillRule::NonZero,
        Color::BLACK,
        None,
    ));
    // Two overlapping bands under the even-odd rule, which leaves their overlap open.
    list.push(fill(
        polygon(
            &[
                (7.7, 20.13),
                (right, 33.61),
                (right, 41.29),
                (7.7, 27.9),
                (7.7, 24.55),
                (right, 26.02),
                (right, 36.77),
                (7.7, 35.31),
            ],
            true,
        ),
        FillRule::EvenOdd,
        Color {
            r: 0.2,
            g: 0.4,
            b: 0.9,
            a: 1.0,
        },
        None,
    ));
    // A curve across the page.
    let mut curve = Path::new();
    curve.push(PathCommand::MoveTo(Point::new(3.9, 44.1)));
    curve.push(PathCommand::CurveTo(
        Point::new(9_000.3 * across, 2.7),
        Point::new(27_000.9 * across, 47.3),
        Point::new(right, 6.37),
    ));
    curve.push(PathCommand::LineTo(Point::new(right, 9.91)));
    curve.push(PathCommand::Close);
    list.push(fill(
        Arc::new(curve),
        FillRule::NonZero,
        Color {
            r: 0.9,
            g: 0.3,
            b: 0.1,
            a: 1.0,
        },
        None,
    ));
    // A stroke whose outline is the shape.
    list.push(Command::Stroke {
        path: polygon(&[(5.1, 39.17), (right, 2.93)], false),
        transform: Transform::IDENTITY,
        stroke: Stroke {
            width: 2.3,
            adjust: false,
            cap: LineCap::Round,
            join: LineJoin::Miter,
            miter_limit: 10.0,
            dash_array: Vec::new(),
            dash_phase: 0.0,
        },
        paint: Paint::Solid(Color {
            r: 0.1,
            g: 0.7,
            b: 0.2,
            a: 1.0,
        }),
        clip: None,
        mask: None,
        blend: BlendMode::Normal,
    });
    clipped(&mut list, right);
    list
}

/// A rectangle under a clip as wide as the page, whose right-hand corner is at `right`: a clip is
/// drawn as a fill's region is.
fn clipped(list: &mut DisplayList, right: f32) {
    let clip = list
        .add_clip(Clip {
            path: Arc::unwrap_or_clone(polygon(
                &[(2.3, 1.37), (right, 30.71), (19.9, 46.43)],
                true,
            )),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            parent: None,
        })
        .expect("the clip is added");
    list.push(fill(
        polygon(
            &[(0.0, 0.0), (1_000.0, 0.0), (1_000.0, 48.0), (0.0, 48.0)],
            true,
        ),
        FillRule::NonZero,
        Color {
            r: 0.6,
            g: 0.1,
            b: 0.6,
            a: 1.0,
        },
        Some(clip),
    ));
}

/// The pixel at `(x, y)` of `raster`.
fn pixel(raster: &Raster, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * raster.width + x) * 4) as usize;
    raster.data[at..at + 4].try_into().expect("four bytes")
}

/// The pixels of `part` that are not the page's at `shown`, with the first of them.
fn differing(page: &Raster, shown: Shown, part: &Raster) -> (usize, Option<String>) {
    let mut count = 0;
    let mut first = None;
    for y in 0..shown.height {
        for x in 0..shown.width {
            let (whole, own) = (
                pixel(page, shown.left + x, shown.top + y),
                pixel(part, x, y),
            );
            if whole != own {
                count += 1;
                first.get_or_insert_with(|| {
                    format!(
                        "page ({}, {}): {whole:?} against {own:?}",
                        shown.left + x,
                        shown.top + y
                    )
                });
            }
        }
    }
    (count, first)
}

/// The page drawn whole, which holds every mark.
fn whole(list: &DisplayList, wide: u32, anti_alias: bool) -> Raster {
    let page = rasterizer(anti_alias)
        .with_strips(1)
        .rasterize(list, target(wide))
        .expect("the page draws");
    let marked = page
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| **pixel != [255; 4])
        .count();
    assert!(
        marked > wide as usize * 10,
        "the page holds {marked} marked pixels"
    );
    page
}

/// The page cut into strips at every row about each cut is the page drawn whole.
#[test]
fn a_strip_holds_the_page_s_aliased_marks() {
    let moved = strips_moved(WIDE, true);
    assert!(
        moved.is_empty(),
        "{} divisions are not the page:\n{}",
        moved.len(),
        moved.join("\n")
    );
}

/// A window whose corner is anywhere on the page holds the page's pixels there.
#[test]
fn a_window_holds_the_page_s_aliased_marks() {
    let moved = windows_moved(WIDE, true, [(0, WIDE), (17_003, 4_001), (31_337, 8_000)]);
    assert!(
        moved.is_empty(),
        "{} windows are not the page:\n{}",
        moved.len(),
        moved.join("\n")
    );
}

/// A page inside every range, drawn with anti-aliasing switched off, cut into strips at every row
/// about each cut, is the page drawn whole.
#[test]
fn a_strip_holds_the_page_s_marks_drawn_aliased_by_request() {
    let moved = strips_moved(NARROW, false);
    assert!(
        moved.is_empty(),
        "{} divisions are not the page:\n{}",
        moved.len(),
        moved.join("\n")
    );
}

/// A window of a page drawn with anti-aliasing switched off holds the page's pixels there.
#[test]
fn a_window_holds_the_page_s_marks_drawn_aliased_by_request() {
    let moved = windows_moved(NARROW, false, [(0, NARROW), (1_103, 401), (2_337, 650)]);
    assert!(
        moved.is_empty(),
        "{} windows are not the page:\n{}",
        moved.len(),
        moved.join("\n")
    );
}

/// A page past the range drawn with anti-aliasing switched off, in strips.
#[test]
fn a_strip_past_the_range_holds_the_page_s_marks_drawn_aliased_by_request() {
    let moved = strips_moved(WIDE, false);
    assert!(
        moved.is_empty(),
        "{} divisions are not the page:\n{}",
        moved.len(),
        moved.join("\n")
    );
}

/// Each division of a page `wide` across into two strips about each cut that is not the page.
fn strips_moved(wide: u32, anti_alias: bool) -> Vec<String> {
    let list = page(wide);
    let page = whole(&list, wide, anti_alias);
    let all = Shown {
        left: 0,
        top: 0,
        width: wide,
        height: TALL,
    };
    let mut moved = Vec::new();
    for &cut in &CUTS {
        for row in cut - 2..cut + 2 {
            let strips = rasterizer(anti_alias)
                .with_cuts(&[0, row, TALL])
                .rasterize(&list, target(wide))
                .expect("the strips draw");
            let (count, first) = differing(&page, all, &strips);
            if count > 0 {
                moved.push(format!(
                    "cut at {row}: {count}, {}",
                    first.unwrap_or_default()
                ));
            }
        }
    }
    moved
}

/// Each window `(left, width)` of a page `wide` across, eleven rows from about each cut, that is
/// not the page.
fn windows_moved(wide: u32, anti_alias: bool, spans: [(u32, u32); 3]) -> Vec<String> {
    let list = page(wide);
    let page = whole(&list, wide, anti_alias);
    let mut moved = Vec::new();
    for &cut in &CUTS {
        for (left, width) in spans {
            for top in cut - 1..=cut {
                let shown = Shown {
                    left,
                    top,
                    width,
                    height: 11,
                };
                let window = rasterizer(anti_alias)
                    .with_strips(1)
                    .rasterize_window(&list, target(wide), shown)
                    .expect("the window draws");
                let (count, first) = differing(&page, shown, &window);
                if count > 0 {
                    moved.push(format!("{shown:?}: {count}, {}", first.unwrap_or_default()));
                }
            }
        }
    }
    moved
}

/// A closed path of `curves` cubics along the page, each of whose two control points stands twenty
/// million pixels off it, so that each curve is flattened into the most chords one curve may take.
fn far_curves(curves: usize) -> Arc<Path> {
    let mut path = Path::new();
    path.push(PathCommand::MoveTo(Point::new(1.0, 24.0)));
    for k in 1..=curves {
        let x = 1.0 + 30.0 * k as f32;
        path.push(PathCommand::CurveTo(
            Point::new(x - 20.0, 2.0e7),
            Point::new(x - 10.0, -2.0e7),
            Point::new(x, 24.0),
        ));
    }
    path.push(PathCommand::Close);
    Arc::new(path)
}

/// What drawing `list` on the wide page answers, the raster left out.
fn refusal(list: &DisplayList) -> Option<CpuRasterError> {
    rasterizer(true).rasterize(list, target(WIDE)).err()
}

/// The colour the refusal tests paint in; what is drawn does not matter to them.
const INK: Color = Color {
    r: 0.2,
    g: 0.4,
    b: 0.6,
    a: 1.0,
};

/// 1 025 curves of 4 096 chords, the closing segment and the fill's own closing of the subpath at
/// the path's end — a point, counted as stated and dropped as horizontal — are 4 198 402 edges, past
/// the 4 194 304 one path may be flattened into: the fill is refused by name rather than drawn
/// without it (ADR 6285).
#[test]
fn a_fill_flattened_past_the_bound_on_a_path_s_edges_is_refused() {
    let mut list = DisplayList::new(Size::new(WIDE as f32, TALL as f32));
    list.push(fill(far_curves(1_025), FillRule::NonZero, INK, None));
    assert_eq!(
        refusal(&list),
        Some(CpuRasterError::PathEdges {
            edges: 4_198_402,
            limit: 4_194_304,
        })
    );
}

/// A clip is converted as a fill's region is (`scan::mask_fill`), and is bounded the same way.
#[test]
fn a_clip_flattened_past_the_bound_on_a_path_s_edges_is_refused() {
    let mut list = DisplayList::new(Size::new(WIDE as f32, TALL as f32));
    let clip = list
        .add_clip(Clip {
            path: Arc::unwrap_or_clone(far_curves(1_025)),
            transform: Transform::IDENTITY,
            fill_rule: FillRule::NonZero,
            parent: None,
        })
        .expect("the clip is added");
    list.push(fill(
        polygon(&[(0.0, 0.0), (900.0, 0.0), (900.0, 48.0)], true),
        FillRule::NonZero,
        INK,
        Some(clip),
    ));
    assert!(
        matches!(
            refusal(&list),
            Some(CpuRasterError::PathEdges { edges, limit }) if edges > limit
        ),
        "{:?}",
        refusal(&list)
    );
}

/// The same curves a thousand fewer are drawn: the bound is on the count, not on the shape.
#[test]
fn a_path_flattened_inside_the_bound_on_its_edges_is_drawn() {
    let mut list = DisplayList::new(Size::new(WIDE as f32, TALL as f32));
    list.push(fill(far_curves(25), FillRule::NonZero, INK, None));
    assert_eq!(refusal(&list), None);
}

/// Two wedges between the lines `x = y / 2` and `x = 2 y`, meeting at the page's first corner, whose
/// far corners stand 2^41 pixels off the page on both sides of it, with a square wound against the
/// one on the page cut out of its middle.
///
/// §8.5.3.3 says which points are inside, under either rule and by hand: those strictly between the
/// two lines and out of the square, where the two windings cancel. §10.7.4 says which pixels that
/// paints — every one whose square region the shape meets, "no matter how small the intersection
/// is" — so a pixel is painted where its nearest corner to each line is on the inner side of it. The
/// far corners are powers of two, so the lines the path states are the lines meant. An extent past
/// 2^31 on both sides is what a converter that keeps it in 32 bits drops the whole fill for.
#[test]
fn a_fill_whose_corners_are_past_any_page_paints_the_page_s_share_of_it() {
    const SIDE: u32 = 100;
    let far = 2.0_f32.powi(41);
    let mut path = Path::new();
    for corners in [
        [
            (-far / 2.0, -far),
            (far / 2.0, far),
            (far, far / 2.0),
            (-far, -far / 2.0),
        ],
        [(40.0, 40.0), (60.0, 40.0), (60.0, 60.0), (40.0, 60.0)],
    ] {
        path.extend(polygon(&corners, true).commands());
    }
    for rule in [FillRule::NonZero, FillRule::EvenOdd] {
        let mut list = DisplayList::new(Size::new(SIDE as f32, SIDE as f32));
        list.push(fill(Arc::new(path.clone()), rule, INK, None));
        let page = rasterizer(true)
            .rasterize(
                &list,
                TargetSpec {
                    width: SIDE,
                    height: SIDE,
                    transform: Transform::IDENTITY,
                },
            )
            .expect("the page draws");
        let wrong = (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (left, top) = (x as f32, y as f32);
                let square = |at: u32| (40..60).contains(&at);
                let inside =
                    left + 1.0 > top / 2.0 && left < 2.0 * (top + 1.0) && !(square(x) && square(y));
                (pixel(&page, x, y) != [255; 4]) != inside
            })
            .count();
        assert_eq!(wrong, 0, "{rule:?}: pixels on the wrong side of the path");
    }
}
