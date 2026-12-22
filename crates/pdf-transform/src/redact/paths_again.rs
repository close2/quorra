//! The written page's painted paths read by the interpreter, ISO 32000-2 §8.5 and §12.5.6.23.
//!
//! The check of the written file ([`super::verify`]) walks it with the removal's own walk, and a
//! walk that reads a path wrongly reads it wrongly twice: a segment it does not see is neither cut
//! from the source nor missed in the output. So the painted paths are read a second time by the
//! program's other reader of §8.5.2, the content interpreter, whose display list says where each
//! path's marks lie.
//!
//! **What is read.** The read-back walk hands over, for each path it saw painted, the producer's
//! own bytes for the path object with the transform and line parameters it was painted under
//! ([`record`]). They are run as one page that holds nothing else, so no glyph, image or `/RO`
//! form is among the marks and every fill and stroke on the list is a painted path's.
//!
//! **What the two readings share** is the transform, the line parameters and where a path object
//! starts and ends; what they do not is everything between: the operands each construction
//! operator takes, the current point, and the outline a stroke marks, which is taken here for
//! every stroke near the region rather than only for one whose widened box met it. ADR 9661.

use std::fmt::Write as _;
use std::sync::Arc;

use kurbo::{Affine, BezPath, ParamCurve as _, PathSeg, Point, Shape as _};
use pdf_model::Page;
use pdf_render::{Command, FillRule, LineCap, LineJoin, PathCommand, Stroke, Transform};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, Stream};

use super::{ARC_TOLERANCE, GraphicsState, mapping, paths, write_number};

/// How far inside the region a mark must reach to count: half the margin every cut leaves
/// outside it ([`paths::REGION_PAD`]), so that rounding is never read as a mark.
const DEPTH: f64 = paths::REGION_PAD / 2.0;

/// The side of the page the paths are run on, at the display list's own scale and origin. Regions
/// lie on the page, whose sides Annex C's limits keep below this.
const SIDE: f32 = 1_000_000.0;

/// How many times a segment is halved in looking for where it enters the region: past it the piece
/// left is shorter than any distance [`DEPTH`] could tell apart.
const HALVINGS: u32 = 40;

/// Adds one painted path to the content [`marks_under`] runs: its bytes up to its painting
/// operator `keyword`, between a `q` that sets the state it was painted in and the `Q` that ends it.
pub(super) fn record(
    out: &mut Vec<u8>,
    (path, keyword): (&[u8], &[u8]),
    ctm: Transform,
    state: &GraphicsState,
) {
    let mut text = format!(
        "q\n{} {} {} {} {} {} cm\n",
        ctm.a, ctm.b, ctm.c, ctm.d, ctm.e, ctm.f
    );
    for (value, operator) in [(state.width, "w"), (state.miter_limit, "M")] {
        write_number(&mut text, value);
        let _ = writeln!(text, " {operator}");
    }
    let _ = write!(text, "{} J {} j\n[", state.cap, state.join);
    for dash in &state.dashes {
        write_number(&mut text, *dash);
        text.push(' ');
    }
    text.push_str("] ");
    write_number(&mut text, state.dash_phase);
    text.push_str(" d\n");
    out.extend_from_slice(text.as_bytes());
    out.extend_from_slice(path);
    out.push(b' ');
    out.extend_from_slice(keyword);
    out.extend_from_slice(b"\nQ\n");
}

/// How many of the recorded paths' fills and strokes mark one of `regions`, boxes in the display
/// list's space.
pub(super) fn marks_under(
    document: &Document,
    page: &Page,
    recorded: &[u8],
    regions: &[[f64; 4]],
) -> usize {
    if recorded.is_empty() {
        return 0;
    }
    let mut length = Dictionary::new();
    length.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(recorded.len()).unwrap_or(i64::MAX)),
    );
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Contents"[..]),
        Object::Stream(Arc::new(Stream {
            dict: length,
            data: pdf_syntax::SharedBytes::from(recorded),
            decryption_failed: false,
        })),
    );
    // Drawn in the display list's own space: no rotation, no user unit and an origin at zero.
    let mut probe = page.clone();
    probe.dict = dict;
    probe.resources = Arc::new(Dictionary::new());
    probe.display_box = [0.0, 0.0, SIDE, SIDE];
    probe.clip_box = probe.display_box;
    probe.rotate = 0;
    probe.user_unit = 1.0;
    let drawn = super::interpret_allowed(document, &probe, None);
    drawn
        .display_list
        .commands()
        .iter()
        .filter(|command| marks(command, regions))
        .count()
}

/// Whether one fill or stroke marks any of the regions.
fn marks(command: &Command, regions: &[[f64; 4]]) -> bool {
    let Some(bounds) = command.device_bounds(Transform::IDENTITY) else {
        return false;
    };
    let near: Vec<kurbo::Rect> = regions
        .iter()
        .map(|[x0, y0, x1, y1]| kurbo::Rect {
            x0: x0 + DEPTH,
            y0: y0 + DEPTH,
            x1: x1 - DEPTH,
            y1: y1 - DEPTH,
        })
        .filter(|region| {
            region.x0 < region.x1
                && region.y0 < region.y1
                && f64::from(bounds.min.x) < region.x1
                && f64::from(bounds.max.x) > region.x0
                && f64::from(bounds.min.y) < region.y1
                && f64::from(bounds.max.y) > region.y0
        })
        .collect();
    if near.is_empty() {
        return false;
    }
    let (outline, even_odd, area) = match command {
        Command::Fill {
            path,
            transform,
            fill_rule,
            ..
        } => (
            placed(*transform, bezier(path.commands(), true)),
            *fill_rule == FillRule::EvenOdd,
            true,
        ),
        Command::Stroke {
            path,
            transform,
            stroke,
            ..
        } => {
            let line = bezier(path.commands(), false);
            // A zero width is the thinnest line the device draws (§8.4.3.2), which has no outline
            // in this space: the line itself is what is asked about.
            if stroke.width <= 0.0 {
                (placed(*transform, line), false, false)
            } else {
                let tolerance = ARC_TOLERANCE / mapping(*transform).norm().max(f64::MIN_POSITIVE);
                let outline = kurbo::stroke(
                    line,
                    &style(stroke),
                    &kurbo::StrokeOpts::default(),
                    tolerance,
                );
                (placed(*transform, outline), false, true)
            }
        }
        _ => return false,
    };
    near.iter().any(|region| {
        // The marks reach the region where their boundary enters it, or where it lies whole
        // within them, and then its centre is as good a point as any.
        outline
            .segments()
            .any(|segment| enters(segment, *region, HALVINGS))
            || area && {
                let winding = outline.winding(region.center());
                if even_odd {
                    winding % 2 != 0
                } else {
                    winding != 0
                }
            }
    })
}

/// Whether a segment has a point inside `region`: its two ends are asked, and where neither is, its
/// halves, as long as their control boxes, which contain them, meet it.
fn enters(segment: PathSeg, region: kurbo::Rect, halvings: u32) -> bool {
    if region.contains(segment.start()) || region.contains(segment.end()) {
        return true;
    }
    let mut points = vec![segment.start(), segment.end()];
    if let PathSeg::Cubic(cubic) = segment {
        points.extend([cubic.p1, cubic.p2]);
    }
    let reach = |pick: fn(&Point) -> f64| {
        points
            .iter()
            .map(pick)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), value| {
                (low.min(value), high.max(value))
            })
    };
    let ((x0, x1), (y0, y1)) = (reach(|point| point.x), reach(|point| point.y));
    if x0 >= region.x1 || x1 <= region.x0 || y0 >= region.y1 || y1 <= region.y0 || halvings == 0 {
        return false;
    }
    let next = halvings.saturating_sub(1);
    let (one, two) = segment.subdivide();
    enters(one, region, next) || enters(two, region, next)
}

/// A display-list path as `kurbo` states one, each open subpath closed where `closes` (§8.5.3.1
/// has a fill close them).
fn bezier(commands: &[PathCommand], closes: bool) -> BezPath {
    let at = |point: &pdf_render::Point| Point::new(f64::from(point.x), f64::from(point.y));
    let mut out = BezPath::new();
    let mut open = false;
    for command in commands {
        match command {
            PathCommand::MoveTo(to) => {
                if open && closes {
                    out.close_path();
                }
                out.move_to(at(to));
            }
            PathCommand::LineTo(to) => out.line_to(at(to)),
            PathCommand::CurveTo(one, two, to) => out.curve_to(at(one), at(two), at(to)),
            PathCommand::Close => out.close_path(),
        }
        open = !matches!(command, PathCommand::Close);
    }
    if open && closes {
        out.close_path();
    }
    out
}

/// The display list's stroke as `kurbo`'s.
fn style(stroke: &Stroke) -> kurbo::Stroke {
    kurbo::Stroke::new(f64::from(stroke.width))
        .with_caps(match stroke.cap {
            LineCap::Butt => kurbo::Cap::Butt,
            LineCap::Round => kurbo::Cap::Round,
            LineCap::Square => kurbo::Cap::Square,
        })
        .with_join(match stroke.join {
            LineJoin::Miter => kurbo::Join::Miter,
            LineJoin::Round => kurbo::Join::Round,
            LineJoin::Bevel => kurbo::Join::Bevel,
        })
        .with_miter_limit(f64::from(stroke.miter_limit).max(1.0))
        .with_dashes(
            f64::from(stroke.dash_phase),
            stroke.dash_array.iter().map(|dash| f64::from(*dash)),
        )
}

/// A path in the space a transform carries it into.
fn placed(transform: Transform, mut path: BezPath) -> BezPath {
    path.apply_affine(affine(transform));
    path
}

fn affine(transform: Transform) -> Affine {
    let map = mapping(transform);
    Affine::new([map.a, map.b, map.c, map.d, map.e, map.f])
}

#[cfg(test)]
mod tests {
    use super::{GraphicsState, marks_under, record};
    use pdf_model::Pages;
    use pdf_render::Transform;
    use pdf_syntax::{Document, Limits};

    /// How many marks of one painted path the second reading finds in `region`.
    fn found(path: &str, keyword: &str, state: &GraphicsState, region: [f64; 4]) -> usize {
        let file = "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
                    2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
                    3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >> endobj\n\
                    trailer << /Root 1 0 R /Size 4 >>\n%%EOF\n";
        let document = Document::open_with_limits(file.as_bytes().to_vec(), Limits::DEFAULT)
            .expect("the fixture opens");
        let page = Pages::new(&document).get(0).expect("page one");
        let mut recorded = Vec::new();
        record(
            &mut recorded,
            (path.as_bytes(), keyword.as_bytes()),
            Transform::IDENTITY,
            state,
        );
        marks_under(&document, &page, &recorded, &[region])
    }

    /// A curve begun by no `m` after an `h` (§8.5.2.1), which rises over (100, 65), and a region its
    /// boundary never enters: the centre says so, as the edge does where the boundary enters.
    #[test]
    fn a_curve_after_a_closed_subpath_is_found() {
        let path = "20 20 m 40 20 l 40 40 l h 20 180 180 180 180 20 c";
        let state = GraphicsState::default();
        assert_eq!(found(path, "f", &state, [90.0, 60.0, 110.0, 70.0]), 1);
        assert_eq!(found(path, "f", &state, [90.0, 130.0, 110.0, 150.0]), 1);
        assert_eq!(found(path, "f", &state, [90.0, 145.0, 110.0, 150.0]), 0);
    }

    /// Table 53's projecting square cap: a diagonal line 20 wide ending at (150, 150) has its cap's
    /// two far corners at (150, 150) + 10·(√2, 0) and + 10·(0, √2).
    #[test]
    fn a_projecting_caps_corner_is_found() {
        let state = GraphicsState {
            width: 20.0,
            cap: 2,
            miter_limit: 1.0,
            ..GraphicsState::default()
        };
        let corner = [163.0, 149.5, 165.0, 150.5];
        assert_eq!(found("50 50 m 150 150 l", "S", &state, corner), 1);
        let butt = GraphicsState { cap: 0, ..state };
        assert_eq!(found("50 50 m 150 150 l", "S", &butt, corner), 0);
    }

    /// What lies beside the region, or shares an edge with it, does not mark it.
    #[test]
    fn a_path_beside_the_region_is_not_found() {
        let state = GraphicsState::default();
        let region = [100.0, 100.0, 120.0, 120.0];
        assert_eq!(found("80 100 20 20 re", "f", &state, region), 0);
        // A frame round the region, whose box contains it.
        let frame = "80 80 60 60 re 95 95 30 30 re";
        assert_eq!(found(frame, "f*", &state, region), 0);
        assert_eq!(found(frame, "f", &state, region), 1);
    }
}
