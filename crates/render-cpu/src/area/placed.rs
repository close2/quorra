//! A mark's boundary found once in a band and placed again wherever the band draws the same mark
//! translated: ISO 32000-2 §8.7.3.1 replicates a tiling cell "at fixed horizontal and vertical
//! intervals", so each copy's mark is the first copy's under a matrix that differs only in its
//! translation, and the boundary [`super::union`] finds for one copy is every copy's, displaced
//! (ADRs 7917 and 7949).
//!
//! # What is compared, and what is not
//!
//! A mark is the same mark where its path's points are the same bits and the transform's linear
//! part is the same bits; only the translation may differ. The device coordinates are not
//! compared: each copy's are traced in `f32` under its own translation, so two copies' relative
//! coordinates differ by the tracing's rounding and would almost never agree to the bit.
//!
//! # What a placed boundary differs by
//!
//! A held boundary is moved by the difference between where the two copies' first points are
//! traced, each coordinate summed in `f64` and rounded to `f32` once. Every vertex the boundary
//! shares is moved by the same function of the same bits, so the placed boundary closes to the bit
//! as the found one does. It differs from the boundary the union would find for the copy by the
//! rounding the traced coordinates already carry, about `2^-14` pixel at a coordinate near a
//! thousand: a ten-thousandth of a pixel's area along the boundary, under a level
//! (`a_placed_boundary_measures_what_a_found_one_does`).
//!
//! # What a band that never repeats pays
//!
//! A mark is first looked up by a [`Glance`] that costs a constant to take, and a band holds a
//! boundary only for a mark it has glanced at before, so a mark drawn once costs one small insert
//! and no copy of its path or boundary. The second copy is settled as the first was and kept, and
//! every copy after it is placed. On `issue14415.pdf`, where no mark repeats, ADR 7949 counts what
//! that costs; a key that hashed every point cost 1.2 to 1.9 % of the page.
//!
//! # Bounded, and dropped with the band
//!
//! The boundaries and paths held are bounded by [`HELD_EDGES`], and the marks held under one glance
//! by [`ALIKE`]; past either a mark is settled as one seen once is, which costs time and nothing
//! else. The holder lives in a band's buffers, which a draw
//! makes and drops, so what a page draws never depends on a page drawn before it.

use std::collections::HashMap;

use tiny_skia::{Path, Point, Transform};

/// The most boundary edges a band holds, sixteen bytes each, a held path's points counted with
/// them: a bound on memory and not a condition, since a mark past it is settled as one seen once.
const HELD_EDGES: usize = 1 << 20;

/// The most marks held under one glance. Marks that begin and end alike and differ between are told
/// apart by their points, one held mark after another, so without a bound a page that states many
/// of them pays the square of their number. A tiling's cell is one mark or a few.
const ALIKE: usize = 8;

/// What a mark is found by before its points are compared: its point count, its first and last
/// points and the transform's linear part, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Glance {
    /// How many points the path states.
    points: usize,
    /// Its first point.
    first: [u32; 2],
    /// Its last point.
    last: [u32; 2],
    /// The transform's `sx`, `kx`, `ky` and `sy`.
    linear: [u32; 4],
}

/// The glance's fields folded into one word and handed to the hasher once. A derived `Hash`
/// hands it nine, and on `issue14415.pdf`, where no mark repeats, the hasher's rounds over them
/// were the whole of what the holder cost: 0.4 M instructions over 175 marks, 0.18 % of the page
/// (ADR 7949). Equality still compares every field, so the fold only narrows the search.
impl std::hash::Hash for Glance {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        let words = [
            self.points as u64,
            u64::from(self.first[0]) << 32 | u64::from(self.first[1]),
            u64::from(self.last[0]) << 32 | u64::from(self.last[1]),
            u64::from(self.linear[0]) << 32 | u64::from(self.linear[1]),
            u64::from(self.linear[2]) << 32 | u64::from(self.linear[3]),
        ];
        // An odd multiplier spreads each word's bits upward before the next is folded in.
        let folded = words.into_iter().fold(0_u64, |folded, word| {
            (folded ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        });
        state.write_u64(folded);
    }
}

impl Glance {
    /// The glance of `path` under `at`; `None` for a path with no point.
    fn of(path: &Path, at: Transform) -> Option<Self> {
        let points = path.points();
        let (first, last) = (points.first()?, points.last()?);
        Some(Self {
            points: points.len(),
            first: [first.x.to_bits(), first.y.to_bits()],
            last: [last.x.to_bits(), last.y.to_bits()],
            linear: [at.sx, at.kx, at.ky, at.sy].map(f32::to_bits),
        })
    }
}

/// One boundary held: the mark it was found for and where that mark's first point was traced.
#[derive(Debug)]
struct Held {
    /// The mark's path.
    path: Path,
    /// Its first point on the device when the boundary was found.
    origin: Point,
    /// The boundary found, as directed device-space edges.
    boundary: Vec<[Point; 2]>,
}

impl Held {
    /// Whether `path` is this boundary's mark: the same verbs and the same points, as bits.
    fn is(&self, path: &Path) -> bool {
        self.path.verbs() == path.verbs()
            && self.path.points().len() == path.points().len()
            && self
                .path
                .points()
                .iter()
                .zip(path.points())
                .all(|(held, asked)| {
                    held.x.to_bits() == asked.x.to_bits() && held.y.to_bits() == asked.y.to_bits()
                })
    }
}

/// The boundaries a band has found, by the marks they were found for.
#[derive(Debug, Default)]
pub(super) struct Placed {
    /// By glance: empty after the first sighting, which holds nothing.
    marks: HashMap<Glance, Vec<Held>>,
    /// The edges held, against [`HELD_EDGES`].
    held: usize,
}

impl Placed {
    /// Puts into `boundary` the boundary of `path` under `at` where this band has found it for the
    /// same mark under the same linear part, moved to where `at` traces the path's first point;
    /// `false`, leaving `boundary` as it was, where it has not.
    pub(super) fn place(&self, path: &Path, at: Transform, boundary: &mut Vec<[Point; 2]>) -> bool {
        let Some(glance) = Glance::of(path, at) else {
            return false;
        };
        let Some(held) = self
            .marks
            .get(&glance)
            .and_then(|held| held.iter().find(|held| held.is(path)))
        else {
            return false;
        };
        let Some(&first) = path.points().first() else {
            return false;
        };
        let now = super::mapped(first, at);
        let by = (
            f64::from(now.x) - f64::from(held.origin.x),
            f64::from(now.y) - f64::from(held.origin.y),
        );
        // One rounding per coordinate, of a function of that coordinate's bits alone, so that
        // the vertices two edges share are moved to the same bits.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a device coordinate moved by a device distance, rounded to f32 once"
        )]
        let moved = |point: Point| {
            Point::from_xy(
                (f64::from(point.x) + by.0) as f32,
                (f64::from(point.y) + by.1) as f32,
            )
        };
        boundary.clear();
        boundary.extend(
            held.boundary
                .iter()
                .map(|&[from, to]| [moved(from), moved(to)]),
        );
        true
    }

    /// Records that `path` under `at` was settled to `boundary`: the first sighting of its glance
    /// holds nothing, and a later one holds the boundary, within [`HELD_EDGES`].
    pub(super) fn keep(&mut self, path: &Path, at: Transform, boundary: &[[Point; 2]]) {
        let Some(glance) = Glance::of(path, at) else {
            return;
        };
        let Some(&first) = path.points().first() else {
            return;
        };
        let Some(held) = self.marks.get_mut(&glance) else {
            self.marks.insert(glance, Vec::new());
            return;
        };
        let after = self
            .held
            .saturating_add(boundary.len())
            .saturating_add(path.points().len());
        if after > HELD_EDGES || held.len() >= ALIKE {
            return;
        }
        self.held = after;
        held.push(Held {
            path: path.clone(),
            origin: super::mapped(first, at),
            boundary: boundary.to_vec(),
        });
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::{FillRule, Path, PathBuilder, Point, Transform};

    use super::super::{boundary_accumulated, read_off, region, trace, union::Union};
    use super::Placed;

    /// The surface the marks are measured on.
    const SURFACE: (u32, u32) = (1024, 600);

    /// A mark of the kind a folding stroke states (ADR 1348): twenty-four convex quadrilaterals
    /// round a centre, each wider than the ring's radius, so that every one overlaps its
    /// neighbours and the ones beyond them.
    fn ring() -> Path {
        let mut builder = PathBuilder::new();
        let corner = |angle: f32, radius: f32| (radius * angle.cos(), radius * angle.sin());
        for step in 0_u8..24 {
            let (from, to) = (
                f32::from(step) * std::f32::consts::TAU / 24.0,
                f32::from(step.saturating_add(2)) * std::f32::consts::TAU / 24.0,
            );
            let corners = [
                corner(from, 0.3),
                corner(from, 1.9),
                corner(to, 1.9),
                corner(to, 0.3),
            ];
            let [(x, y), rest @ ..] = corners;
            builder.move_to(x, y);
            for (x, y) in rest {
                builder.line_to(x, y);
            }
            builder.close();
        }
        builder.finish().expect("a ring of pieces")
    }

    /// The boundary the union finds for `path` under `at`.
    fn found(path: &Path, at: Transform) -> Vec<[Point; 2]> {
        let mut union = Union::default();
        union.start();
        trace(&mut union, path, at);
        assert_eq!(union.settle(), Ok(()), "the mark is not declined");
        union.boundary
    }

    /// What `boundary` leaves in every pixel of the surface, where `path` under `at` reaches.
    fn levels(boundary: &[[Point; 2]], path: &Path, at: Transform) -> Vec<u8> {
        let reach = region(path, at, SURFACE, (0, 0)).expect("on the surface");
        let mut target = vec![0_u8; (SURFACE.0 as usize).saturating_mul(SURFACE.1 as usize)];
        let (mut cells, mut windows) = (Vec::new(), Vec::new());
        for run in reach.runs() {
            let accumulator = boundary_accumulated((&mut cells, &mut windows), boundary, run)
                .expect("an accumulator");
            assert!(accumulator.every_row_closes());
            read_off(
                &accumulator,
                &mut target,
                (SURFACE.0, run),
                FillRule::Winding,
            );
        }
        target
    }

    /// ADR 7949's exactness: a copy of a mark under a translation into another binade, whose
    /// traced coordinates round differently from the first copy's, is given the first copy's
    /// boundary moved. The two boundaries differ in their bits — the rounding the copy's traced
    /// coordinates carry — and every pixel the placed one leaves is the level the union's own
    /// boundary for that copy leaves, to within ADR 1758's bound for one coverage: a rounding far
    /// below a level crosses at most one rounding step. The placed boundary closes to the bit, as
    /// a found one does.
    #[test]
    fn a_placed_boundary_measures_what_a_found_one_does() {
        let mark = ring();
        let first = Transform::from_row(0.9, 0.0, 0.0, -0.9, 3.37, 4.61);
        let copy = Transform::from_row(0.9, 0.0, 0.0, -0.9, 731.181_9, 517.613_7);
        let mut placed = Placed::default();
        let mut boundary = Vec::new();
        assert!(
            !placed.place(&mark, copy, &mut boundary),
            "nothing held yet"
        );
        placed.keep(&mark, first, &found(&mark, first));
        assert!(
            !placed.place(&mark, copy, &mut boundary),
            "a first sighting holds nothing"
        );
        placed.keep(&mark, first, &found(&mark, first));
        assert!(
            placed.place(&mark, copy, &mut boundary),
            "the second sighting is held"
        );

        let mut balance = std::collections::BTreeMap::<(u32, u32), i32>::new();
        for [from, to] in &boundary {
            *balance
                .entry((from.x.to_bits(), from.y.to_bits()))
                .or_default() += 1;
            *balance.entry((to.x.to_bits(), to.y.to_bits())).or_default() -= 1;
        }
        balance.retain(|_, count| *count != 0);
        assert!(
            balance.is_empty(),
            "the placed boundary is open at {balance:?}"
        );

        let fresh = found(&mark, copy);
        assert_ne!(
            boundary, fresh,
            "the copy's traced coordinates round as the first copy's do, so nothing is measured"
        );
        let (placed_levels, found_levels) =
            (levels(&boundary, &mark, copy), levels(&fresh, &mark, copy));
        let inked = found_levels.iter().filter(|&&level| level != 0).count();
        assert!(inked > 10, "the copy is drawn: {inked} pixels");
        for (at, (&placed, &found)) in placed_levels.iter().zip(&found_levels).enumerate() {
            assert!(
                placed.abs_diff(found) <= 1,
                "pixel {at}: placed {placed}, found {found}"
            );
        }
    }

    /// Marks that glance alike are held up to [`super::ALIKE`] of them, and one past it is not
    /// placed: the search among them stays bounded whatever number a page states.
    #[test]
    fn marks_that_glance_alike_are_held_to_a_bound() {
        let at = Transform::identity();
        let alike = |middle: u8| {
            let mut builder = PathBuilder::new();
            builder.move_to(0.0, 0.0);
            builder.line_to(9.0, f32::from(middle));
            builder.line_to(0.0, 9.0);
            builder.finish().expect("a triangle")
        };
        let edge = [[Point::from_xy(0.0, 0.0), Point::from_xy(1.0, 1.0)]];
        let mut placed = Placed::default();
        let most = u8::try_from(super::ALIKE).expect("a few");
        // The first sighting of the glance holds nothing.
        placed.keep(&alike(0), at, &edge);
        for middle in 0..=most {
            placed.keep(&alike(middle), at, &edge);
        }
        let mut out = Vec::new();
        for middle in 0..most {
            assert!(placed.place(&alike(middle), at, &mut out), "{middle}");
        }
        assert!(!placed.place(&alike(most), at, &mut out));
    }

    /// A mark is placed only for the same points under the same linear part: a copy scaled, or a
    /// mark with one point moved by one unit in the last place, is settled afresh.
    #[test]
    fn only_the_same_mark_under_the_same_linear_part_is_placed() {
        let mark = ring();
        let at = Transform::from_row(0.9, 0.0, 0.0, -0.9, 3.37, 4.61);
        let mut placed = Placed::default();
        let boundary = found(&mark, at);
        placed.keep(&mark, at, &boundary);
        placed.keep(&mark, at, &boundary);
        let mut out = Vec::new();
        assert!(placed.place(&mark, at, &mut out));
        assert_eq!(
            out, boundary,
            "an untranslated copy is the boundary found, to the bit"
        );
        let scaled = Transform::from_row(0.9, 0.0, 0.0, -0.900_000_1, 3.37, 4.61);
        assert!(!placed.place(&mark, scaled, &mut out));
        let mut points = mark.points().to_vec();
        if let Some(point) = points.get_mut(5) {
            point.x = point.x.next_up();
        }
        let mut builder = PathBuilder::new();
        for [first, rest @ ..] in points.as_chunks::<4>().0 {
            builder.move_to(first.x, first.y);
            for point in rest {
                builder.line_to(point.x, point.y);
            }
            builder.close();
        }
        let moved = builder.finish().expect("the ring with one point moved");
        assert!(!placed.place(&moved, at, &mut out));
    }
}
