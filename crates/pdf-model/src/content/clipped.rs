//! Whether a clip leaves anything of a box on the page, by the clip's own path.
//!
//! ISO 32000-2 section 8.5.4 has the clipping path "limit the regions of the page affected by
//! painting operators". The rectangle around a clip answers a drawing whose command is merely
//! bounded; it does not answer whether a word can be seen, since a clip that is a circle or the
//! outline of a letter leaves out much that is inside its rectangle. This asks the path itself, for
//! the one caller that writes down which text the page shows ([`super::ledger`], ADR 10067).
//!
//! Every answer errs towards "something is left": a box that touches the path is in, a curve is taken
//! for the hull of its control points, an eighth of it at a time, and a box that each clip of a chain leaves some of is in
//! though the clips have nothing in common. So text the page shows is never said to be hidden.

use pdf_render::geom::PathCommand;
use pdf_render::{Clip, ClipId, DisplayList, FillRule, Point};

/// How many steps the text of one run of a page may take here, a step being one command of a
/// clip's path looked at once. Past it the rectangles decide alone, as they do for every other mark.
///
/// Both counts are the file's to choose, the commands of a clip and the characters under it, and so
/// their product is bounded here (`CLAUDE.md` principle 3).
pub(super) const MOST_STEPS: usize = 1 << 25;

/// A box as `super::Placed::quad` has one: four corners in order.
type Quad = [f32; 8];

/// Whether `clip`, or one of the clips it stands in short of `around`, leaves nothing of `quad`.
///
/// `steps` is what is left of [`MOST_STEPS`]; where it does not cover a clip, that clip says nothing.
pub(super) fn leaves_nothing_of(
    list: &DisplayList,
    (clip, around): (ClipId, Option<ClipId>),
    quad: &Quad,
    steps: &mut usize,
) -> bool {
    let corners = corners(quad);
    // `add_clip` gives a clip a parent that is in the table already, so the chain ends.
    let mut at = Some(clip);
    while at != around
        && let Some(clip) = at.and_then(|id| list.clip(id))
    {
        let cost = clip.path.commands().len().max(1);
        let Some(left) = steps.checked_sub(cost) else {
            return false;
        };
        *steps = left;
        if is_outside(clip, &corners) {
            return true;
        }
        at = clip.parent;
    }
    false
}

/// The corners of `quad`.
fn corners(quad: &Quad) -> [Point; 4] {
    let [ax, ay, bx, by, cx, cy, dx, dy] = *quad;
    [
        Point::new(ax, ay),
        Point::new(bx, by),
        Point::new(cx, cy),
        Point::new(dx, dy),
    ]
}

/// Whether the box lies wholly outside the area `clip`'s path encloses by its fill rule.
///
/// Where no part of the path comes near the box, the box is all in or all out, and one of its corners
/// says which.
fn is_outside(clip: &Clip, quad: &[Point; 4]) -> bool {
    let corner = quad[0];
    let mut winding = Winding::default();
    let (mut start, mut from) = (None, None);
    let to_page = |point: Point| clip.transform.apply(point);
    // A subpath left open is closed for a clip as it is for a fill (section 8.5.3.3.1).
    for command in clip.path.commands().iter().chain([&PathCommand::Close]) {
        match *command {
            PathCommand::MoveTo(point) => {
                if let (Some(from), Some(start)) = (from, start) {
                    if touches(&[from, start], quad) {
                        return false;
                    }
                    winding.crossed(corner, from, start);
                }
                start = Some(to_page(point));
                from = start;
            }
            PathCommand::LineTo(point) => {
                let point = to_page(point);
                // not a repair: a path that begins without `m` has its first point here, and the
                //   segment before it has no start to be drawn from.
                let before = from.unwrap_or(point);
                if touches(&[before, point], quad) {
                    return false;
                }
                winding.crossed(corner, before, point);
                start = start.or(Some(before));
                from = Some(point);
            }
            PathCommand::CurveTo(one, other, point) => {
                let (one, other, point) = (to_page(one), to_page(other), to_page(point));
                // not a repair: as for a line.
                let before = from.unwrap_or(one);
                for [a, b, c, d] in eighths([before, one, other, point]) {
                    if touches(&[a, b, c, d], quad) {
                        return false;
                    }
                    // The curve and its chord lie in the hull of the four, and the corner does not.
                    winding.crossed(corner, a, d);
                }
                start = start.or(Some(before));
                from = Some(point);
            }
            PathCommand::Close => {
                if let (Some(before), Some(start)) = (from, start) {
                    if touches(&[before, start], quad) {
                        return false;
                    }
                    winding.crossed(corner, before, start);
                }
                from = start;
            }
        }
    }
    !winding.is_inside(clip.fill_rule)
}

/// How a path winds about a point: the crossings of the ray to its right.
#[derive(Default)]
struct Winding {
    /// Those upwards less those downwards.
    turns: i64,
    /// Whether there are oddly many.
    odd: bool,
}

impl Winding {
    /// Counts the segment `from` to `to` for `point`.
    fn crossed(&mut self, point: Point, from: Point, to: Point) {
        let up = from.y <= point.y && to.y > point.y;
        let down = to.y <= point.y && from.y > point.y;
        if !up && !down {
            return;
        }
        let side = (f64::from(to.x) - f64::from(from.x)) * (f64::from(point.y) - f64::from(from.y))
            - (f64::from(point.x) - f64::from(from.x)) * (f64::from(to.y) - f64::from(from.y));
        if up && side > 0.0 {
            self.turns = self.turns.saturating_add(1);
            self.odd = !self.odd;
        } else if down && side < 0.0 {
            self.turns = self.turns.saturating_sub(1);
            self.odd = !self.odd;
        }
    }

    /// Whether the point is in the area, by section 8.5.3.3's two rules.
    const fn is_inside(&self, rule: FillRule) -> bool {
        match rule {
            FillRule::NonZero => self.turns != 0,
            FillRule::EvenOdd => self.odd,
        }
    }
}

/// `curve` in eight, each a curve of its own.
fn eighths(curve: [Point; 4]) -> [[Point; 4]; 8] {
    let halves = |curve: [Point; 4]| {
        let middle =
            |a: Point, b: Point| Point::new(f32::midpoint(a.x, b.x), f32::midpoint(a.y, b.y));
        let [a, b, c, d] = curve;
        let (ab, bc, cd) = (middle(a, b), middle(b, c), middle(c, d));
        let (first, second) = (middle(ab, bc), middle(bc, cd));
        let on = middle(first, second);
        ([a, ab, first, on], [on, second, cd, d])
    };
    let (first, second) = halves(curve);
    let ((one, two), (three, four)) = (halves(first), halves(second));
    let quarters = [one, two, three, four].map(halves);
    let [(one, two), (three, four), (five, six), (seven, eight)] = quarters;
    [one, two, three, four, five, six, seven, eight]
}

/// Whether the hull of `points` may meet the box: `false` only where a line parts them.
///
/// The lines tried are those along the box's sides, the two axes and the one through the first and
/// the last of `points`, which for a segment and a box is every line that can part the two.
fn touches(points: &[Point], quad: &[Point; 4]) -> bool {
    let [a, b, _, d] = *quad;
    let ends = (points.first(), points.last());
    let across = match ends {
        (Some(from), Some(to)) => Point::new(to.y - from.y, from.x - to.x),
        _ => return false,
    };
    [
        Point::new(1.0, 0.0),
        Point::new(0.0, 1.0),
        Point::new(b.y - a.y, a.x - b.x),
        Point::new(d.y - a.y, a.x - d.x),
        across,
    ]
    .into_iter()
    .all(|axis| {
        let reach = |points: &[Point]| {
            points
                .iter()
                .map(|point| {
                    f64::from(point.x) * f64::from(axis.x) + f64::from(point.y) * f64::from(axis.y)
                })
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
                    (least.min(at), most.max(at))
                })
        };
        let ((least, most), (low, high)) = (reach(points), reach(quad));
        !(most < low || high < least)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_render::{Path, Transform};

    /// An upright box.
    const fn upright(x: f32, y: f32, width: f32, height: f32) -> Quad {
        [x, y, x + width, y, x + width, y + height, x, y + height]
    }

    /// A list with one clip of `commands`, and what it answers for each of `boxes`.
    fn hidden(commands: &[PathCommand], rule: FillRule, boxes: &[Quad]) -> Vec<bool> {
        let mut list = DisplayList::new(pdf_render::Size::new(200.0, 200.0));
        let mut path = Path::new();
        path.extend(commands);
        let clip = list
            .add_clip(Clip {
                path,
                transform: Transform::IDENTITY,
                fill_rule: rule,
                parent: None,
            })
            .expect("an empty table has room");
        let mut steps = MOST_STEPS;
        boxes
            .iter()
            .map(|quad| leaves_nothing_of(&list, (clip, None), quad, &mut steps))
            .collect()
    }

    /// A circle of radius 50 about (100, 100), by the four curves of section 8.5.2.2 every producer
    /// draws one with.
    fn circle() -> Vec<PathCommand> {
        let at = Point::new;
        let k = 27.6;
        vec![
            PathCommand::MoveTo(at(150.0, 100.0)),
            PathCommand::CurveTo(at(150.0, 100.0 + k), at(100.0 + k, 150.0), at(100.0, 150.0)),
            PathCommand::CurveTo(at(100.0 - k, 150.0), at(50.0, 100.0 + k), at(50.0, 100.0)),
            PathCommand::CurveTo(at(50.0, 100.0 - k), at(100.0 - k, 50.0), at(100.0, 50.0)),
            PathCommand::CurveTo(at(100.0 + k, 50.0), at(150.0, 100.0 - k), at(150.0, 100.0)),
        ]
    }

    #[test]
    fn a_box_in_the_corner_of_a_circles_rectangle_is_outside_the_circle() {
        let boxes = [
            // The circle meets the diagonal of its rectangle at (64.6, 64.6).
            upright(51.0, 51.0, 8.0, 8.0),
            upright(96.0, 96.0, 8.0, 8.0),
            // Across the edge, and around the whole of it.
            upright(60.0, 60.0, 10.0, 10.0),
            upright(0.0, 0.0, 200.0, 200.0),
        ];
        assert_eq!(
            hidden(&circle(), FillRule::NonZero, &boxes),
            [true, false, false, false]
        );
    }

    #[test]
    fn a_hole_is_outside_by_the_rule_that_makes_it_one() {
        let at = Point::new;
        let square = |low: f32, high: f32| {
            [
                PathCommand::MoveTo(at(low, low)),
                PathCommand::LineTo(at(high, low)),
                PathCommand::LineTo(at(high, high)),
                // Left open: a clip closes it.
                PathCommand::LineTo(at(low, high)),
            ]
        };
        let frame = [square(10.0, 90.0), square(30.0, 70.0)].concat();
        let boxes = [
            upright(45.0, 45.0, 10.0, 10.0),
            upright(15.0, 45.0, 10.0, 10.0),
        ];
        assert_eq!(hidden(&frame, FillRule::EvenOdd, &boxes), [true, false]);
        assert_eq!(hidden(&frame, FillRule::NonZero, &boxes), [false, false]);
    }

    #[test]
    fn past_its_steps_a_clip_says_nothing() {
        let mut list = DisplayList::new(pdf_render::Size::new(200.0, 200.0));
        let mut path = Path::new();
        path.extend(&circle());
        let clip = list
            .add_clip(Clip {
                path,
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("an empty table has room");
        let corner = upright(51.0, 51.0, 8.0, 8.0);
        // Five commands: the first time is paid for and the second is not.
        let mut steps = 9;
        assert!(leaves_nothing_of(&list, (clip, None), &corner, &mut steps));
        assert!(!leaves_nothing_of(&list, (clip, None), &corner, &mut steps));
    }
}
