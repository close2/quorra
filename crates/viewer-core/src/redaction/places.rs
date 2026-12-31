//! The boxes a mark over words has: those that ask for the marked letters and for no other
//! (ADR 11449).
//!
//! The removal takes a letter whose box, the font's whole reach, meets the marked region at all
//! (ISO 32000-2 §12.5.6.23, `pdf-transform`'s `redact`), and it takes the letter whole. Between lines
//! set closely those boxes overlap, so a mark as tall as its line would ask for letters of the lines
//! above and below; between two letters moved together it would ask for the next one. A mark's edge
//! therefore gives way to a letter that was not marked, as long as the middle of every letter that was
//! stays inside: then all of those go, and only those.

use pdf_model::Page;
use pdf_model::content::Placed;
use pdf_render::{Point, Transform};

use crate::select::{is_asked_for, reachable};

/// An upright box: left, bottom, right, top.
type Upright = [f32; 4];

/// How far a mark stays from a letter it does not ask for, in parts of the marked letter's size: more
/// than a coordinate loses on its way into a file and back.
const CLEAR: f32 = 0.01;

/// The same in parts of a coordinate itself, for a small letter far from the page's corner: eight steps
/// of an `f32`.
const STEPS: f32 = 8.0 * f32::EPSILON;

/// How much of a letter of text that paints nothing a mark may leave out: what [`CLEAR`] takes twice over
/// and no more. Such text stands on a picture of the words, and what a mark leaves out stays in the
/// picture.
const OF_A_PICTURE: f32 = 0.03;

/// One letter in default user space.
#[derive(Debug, Clone, Copy)]
struct Letter {
    quad: [f32; 8],
    bounds: Upright,
    unpainted: bool,
}

impl Letter {
    fn of(placed: &Placed, back: Transform) -> Self {
        let mut quad = [0.0; 8];
        for (from, to) in placed
            .quad
            .as_chunks::<2>()
            .0
            .iter()
            .zip(quad.as_chunks_mut::<2>().0)
        {
            let point = back.apply(Point {
                x: from[0],
                y: from[1],
            });
            *to = [point.x, point.y];
        }
        Self {
            quad,
            bounds: around(&quad),
            unpainted: placed.unpainted,
        }
    }

    fn middle(&self) -> [f32; 2] {
        let [left, bottom, right, top] = self.bounds;
        [f32::midpoint(left, right), f32::midpoint(bottom, top)]
    }

    /// Whether its sides are the page's: a slanted letter's are not.
    fn is_upright(&self) -> bool {
        let [x0, y0, x1, y1, ..] = self.quad;
        let [left, bottom, right, top] = self.bounds;
        let near = CLEAR * (right - left).max(top - bottom);
        (x1 - x0).abs() <= near || (y1 - y0).abs() <= near
    }
}

/// Letters of one line beside each other, under one box.
#[derive(Debug)]
struct Run {
    letters: Vec<Letter>,
    bounds: Upright,
}

/// The two edges of a box along one axis.
const fn along(bounds: Upright, axis: usize) -> (f32, f32) {
    (bounds[axis], bounds[axis.saturating_add(2)])
}

/// How far a mark stays from what stands beside a letter `size` long at `edge`.
fn clear(size: f32, edge: f32) -> f32 {
    (CLEAR * size).max(STEPS * edge.abs())
}

impl Run {
    /// Whether `next` stands on this run's line and goes on where it ends, whichever way the line runs.
    fn goes_on(&self, next: &Letter) -> bool {
        let Some(last) = self.letters.last() else {
            return true;
        };
        if !last.is_upright() || !next.is_upright() {
            return false;
        }
        (0..2).any(|axis| {
            let across = usize::from(axis == 0);
            let ((low, high), (from, to)) =
                (along(last.bounds, across), along(next.bounds, across));
            let height = high - low;
            let near = clear(height, high);
            let (start, end) = along(last.bounds, axis);
            let (first, second) = along(next.bounds, axis);
            let gap = (first - end).max(start - second);
            (low - from).abs() <= near
                && (high - to).abs() <= near
                && gap < height
                // Two letters moved together are still two: one over the other is not beside it.
                && -gap < 0.5 * (end - start).min(second - first) + near
        })
    }

    fn take(&mut self, letter: Letter) {
        self.bounds = [
            self.bounds[0].min(letter.bounds[0]),
            self.bounds[1].min(letter.bounds[1]),
            self.bounds[2].max(letter.bounds[2]),
            self.bounds[3].max(letter.bounds[3]),
        ];
        self.letters.push(letter);
    }

    /// Moves the edge that costs least away from `other`, a letter nobody marked, where the middle of
    /// every marked letter stays inside. Where none can, the two stand on one spot, and what is marked
    /// goes with what is over it.
    fn give_way(&mut self, other: Upright) {
        let mut least: Option<(f32, usize, f32)> = None;
        for axis in 0..2 {
            let (from, to) = along(self.bounds, axis);
            let (first, second) = along(other, axis);
            for (side, edge, beside) in [(axis, from, second), (axis.saturating_add(2), to, first)]
            {
                let is_low = side == axis;
                // The letter that stands at this side, which is the one an edge moved in cuts.
                let Some(size) = self
                    .letters
                    .iter()
                    .min_by(|a, b| {
                        let far = |letter: &Letter| (letter.bounds[side] - edge).abs();
                        far(a).total_cmp(&far(b))
                    })
                    .map(|letter| {
                        let (from, to) = along(letter.bounds, axis);
                        to - from
                    })
                else {
                    return;
                };
                let room = clear(size, edge);
                let (moved, taken_off) = if is_low {
                    (beside + room, beside + room - edge)
                } else {
                    (beside - room, edge - (beside - room))
                };
                if taken_off <= 0.0 {
                    // Clear of it on this side already.
                    return;
                }
                let keeps_all = self.letters.iter().all(|letter| {
                    let middle = letter.middle()[axis];
                    if is_low {
                        moved < middle
                    } else {
                        moved > middle
                    }
                });
                let loss = taken_off / size;
                let is_a_picture = self.letters.iter().any(|letter| letter.unpainted);
                if keeps_all
                    && (!is_a_picture || loss <= OF_A_PICTURE)
                    && least.is_none_or(|(so_far, ..)| loss < so_far)
                {
                    least = Some((loss, side, moved));
                }
            }
        }
        if let Some((_, side, moved)) = least {
            self.bounds[side] = moved;
        }
    }
}

/// The boxes that ask for the letters of `range` on `page`, in its default user space, as the
/// quadrilaterals an annotation states.
///
/// A page's transform is a similarity with a flip and can always be turned round; the `Option` is the
/// type's.
pub(crate) fn over_the_words(
    page: &Page,
    placed: &[Placed],
    range: (usize, usize),
) -> Option<Vec<[f32; 8]>> {
    let back = pdf_model::content::page_transform(page).invert()?;
    let mut runs: Vec<Run> = Vec::new();
    let mut others: Vec<Upright> = Vec::new();
    for entry in placed.iter().filter(|entry| reachable(entry)) {
        let letter = Letter::of(entry, back);
        if !is_asked_for(entry, range) {
            others.push(letter.bounds);
            continue;
        }
        match runs.last_mut().filter(|run| run.goes_on(&letter)) {
            Some(run) => run.take(letter),
            None => runs.push(Run {
                bounds: letter.bounds,
                letters: vec![letter],
            }),
        }
    }
    for run in &mut runs {
        for other in &others {
            run.give_way(*other);
        }
    }
    Some(
        runs.into_iter()
            .map(|run| {
                let [left, bottom, right, top] = run.bounds;
                [left, bottom, right, bottom, right, top, left, top]
            })
            .collect(),
    )
}

/// The box round a quadrilateral.
fn around(quad: &[f32; 8]) -> Upright {
    quad.as_chunks::<2>().0.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |all, [x, y]| {
            [
                all[0].min(*x),
                all[1].min(*y),
                all[2].max(*x),
                all[3].max(*y),
            ]
        },
    )
}
