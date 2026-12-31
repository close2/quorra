//! The numbers of one path written with fewer digits (ISO 32000-2 §8.5.2, §7.3.3; ADR 11561).
//!
//! A path is a list of points. A program that wrote `104.38271604` said where a point is to a
//! millionth of the width of a hair, and each digit takes room. Here a number loses digits as long
//! as no point of the path moves further on the finished page than [`MOST_MOVE`]:
//!
//! - **the matrix decides how many** ([`tolerance`]): under a `cm` that enlarges a hundred times,
//!   two digits more stay. A point may be off along both axes at once and the matrix may be a skew,
//!   so what is bounded is the worst corner of the box the point can lie in;
//! - **each axis by itself**: how a coordinate is written depends on its value and the matrix, and
//!   on nothing beside it. So a line that is upright stays so, and what met still meets;
//! - **errors do not add up.** Every operand of `m`, `l`, `c`, `v` and `y` is a place and no step
//!   from the last one. `re` is the one with a sum in it: its far corner is `x + width`, so the
//!   width is written as the way from the corner *as it now stands* to the far corner;
//! - **what had an extent keeps one.** A subpath whose points are all one is painted by a rule of its
//!   own, or not at all (§8.5.3.2, §8.5.3.3), so none is made one, and a filled shape is not made a
//!   line. One that was one stays one, since equal numbers are written equally.

use pdf_syntax::{Lexer, Token};

use super::programs::Matrix;

/// How far a point may move on the finished page, in points (`doc/questions/A2952`): less than
/// two thousandths of a millimetre.
pub const MOST_MOVE: f64 = 0.005;

/// The part of a bound that is used, so that the rounding of a double's last digits, a thousand
/// millionth of it, cannot carry a point over.
const USED: f64 = 1.0 - 1e-6;

/// The powers of ten a number is rounded at, one for each count of digits after the point.
/// A number with more places than this that needs them all keeps them.
const POWERS: [f64; 13] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12,
];

/// The shares of the tolerance that are tried in turn where a path would lose its extent.
const SHARES: [f64; 4] = [1.0, 0.1, 0.01, 0.0];

/// How far a number of a path may be off, along each axis, in the units of its content stream, for
/// no point to move more than `most` where `matrix` leads; `None` where the matrix leads nowhere.
///
/// A point off by (±x, ±y) lands off by ±x·(a, b) ± y·(c, d) (§8.3.4). Each axis is given the same
/// share of the way, and the longer of the two diagonals is what may not pass `most`.
pub(super) fn tolerance(matrix: Matrix, most: f64) -> Option<[f64; 2]> {
    let [a, b, c, d, ..] = matrix;
    let (along, up) = (a.hypot(b), c.hypot(d));
    if !(along.is_finite() && up.is_finite() && along > 0.0 && up > 0.0 && most.is_finite()) {
        return None;
    }
    let (ax, ay, bx, by) = (a / along, b / along, c / up, d / up);
    let diagonal = (ax + bx).hypot(ay + by).max((ax - bx).hypot(ay - by));
    let share = most * USED / diagonal;
    let both = [share / along, share / up];
    both.iter()
        .all(|within| within.is_finite() && *within > 0.0)
        .then_some(both)
}

/// The most a matrix lengthens any line: its larger singular value.
pub(super) fn lengthens(matrix: Matrix) -> f64 {
    let [a, b, c, d, ..] = matrix;
    let squares = a.mul_add(a, b * b) + c.mul_add(c, d * d);
    let determinant = a.mul_add(d, -(b * c));
    let apart = squares
        .mul_add(squares, -(4.0 * determinant * determinant))
        .max(0.0)
        .sqrt();
    f64::midpoint(squares, apart).sqrt()
}

/// One number of a path as its producer wrote it.
#[derive(Debug, Clone, Copy)]
struct Written<'a> {
    /// Where it is in the content.
    start: usize,
    /// Its characters.
    text: &'a [u8],
    /// What it says.
    value: f64,
}

/// One construction operator with its operands.
struct Step {
    /// The first of its numbers.
    first: usize,
    /// How many it has.
    count: usize,
    /// Which it is.
    kind: Construction,
}

/// What a construction operator is to the numbers before it (Table 58).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Construction {
    /// `m`: a new subpath begins.
    Move,
    /// `l`, `c`, `v`, `y`: places.
    Places,
    /// `re`: a corner, a width and a height.
    Rectangle,
}

/// The numbers of one path, written shorter.
pub(super) struct Shorter {
    /// For each number that changes: where it was, how long it was, and what is written instead.
    pub(super) numbers: Vec<(usize, usize, String)>,
    /// How many numbers the path has.
    pub(super) of: usize,
}

/// Writes the numbers of the path that is `content[start..end]` with fewer digits, no coordinate
/// off by more than `within` along its axis; `None` for a path that is not written as §8.5.2 has it,
/// which stays as it is.
pub(super) fn shorter(
    content: &[u8],
    (start, end): (usize, usize),
    within: [f64; 2],
) -> Option<Shorter> {
    let (numbers, steps, fills) = read(content.get(start..end)?, start)?;
    let texts = SHARES
        .iter()
        .find_map(|share| written(&numbers, &steps, within.map(|one| one * share), fills))?;
    let of = numbers.len();
    let numbers = numbers
        .iter()
        .zip(texts)
        .filter(|(was, now)| now.len() < was.text.len())
        .map(|(was, now)| (was.start, was.text.len(), now))
        .collect();
    Some(Shorter { numbers, of })
}

/// Reads one path: its numbers, its operators, and whether it is filled. `offset` is where it
/// begins in the content.
fn read(path: &[u8], offset: usize) -> Option<(Vec<Written<'_>>, Vec<Step>, bool)> {
    let mut numbers: Vec<Written<'_>> = Vec::new();
    let mut steps: Vec<Step> = Vec::new();
    let mut lexer = Lexer::new(path);
    let mut used = 0usize;
    loop {
        lexer.skip_whitespace();
        let at = lexer.position();
        let token = lexer.next_token()?;
        let stated = match &token {
            #[expect(
                clippy::cast_precision_loss,
                reason = "compared below with the same digits read as a double"
            )]
            Token::Integer(value) => Some(*value as f64),
            Token::Real(value) => Some(*value),
            _ => None,
        };
        if let Some(stated) = stated {
            let text = path.get(at..lexer.position())?;
            // What this reader takes for a number and the standard does not is left as it is.
            let value = plain(text)?;
            if (value - stated).abs() > f64::EPSILON * value.abs() {
                return None;
            }
            numbers.push(Written {
                start: offset.saturating_add(at),
                text,
                value,
            });
            continue;
        }
        let Token::Keyword(word) = token else {
            return None;
        };
        let count = numbers.len().saturating_sub(used);
        let (kind, takes) = match word {
            b"m" => (Construction::Move, 2),
            b"l" => (Construction::Places, 2),
            b"c" => (Construction::Places, 6),
            b"v" | b"y" => (Construction::Places, 4),
            b"re" => (Construction::Rectangle, 4),
            b"h" if count == 0 => continue,
            b"S" | b"s" | b"n" => return (count == 0).then_some((numbers, steps, false)),
            b"f" | b"F" | b"f*" | b"B" | b"B*" | b"b" | b"b*" => {
                return (count == 0).then_some((numbers, steps, true));
            }
            _ => return None,
        };
        if count != takes {
            return None;
        }
        steps.push(Step {
            first: used,
            count,
            kind,
        });
        used = numbers.len();
    }
}

/// The value of a number written as §7.3.3 has it: digits with at most one sign before them and
/// one point among them.
fn plain(text: &[u8]) -> Option<f64> {
    let digits = text
        .strip_prefix(b"+")
        .or_else(|| text.strip_prefix(b"-"))
        .unwrap_or(text);
    let digits = std::str::from_utf8(digits).ok()?;
    let (before, after) = digits.split_once('.').unwrap_or((digits, ""));
    let are_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    let is_number =
        are_digits(before) && are_digits(after) && !(before.is_empty() && after.is_empty());
    is_number
        .then(|| std::str::from_utf8(text).ok()?.parse().ok())
        .flatten()
}

/// Every number of a path as it is written within a tolerance; `None` where something of the path
/// would lose the extent it has.
fn written(
    numbers: &[Written<'_>],
    steps: &[Step],
    within: [f64; 2],
    fills: bool,
) -> Option<Vec<String>> {
    let mut texts: Vec<String> = Vec::with_capacity(numbers.len());
    let mut extent = Extent::default();
    for step in steps {
        let operands = numbers.get(step.first..step.first.saturating_add(step.count))?;
        if let (Construction::Rectangle, [x, y, width, height]) = (step.kind, operands) {
            let (x, width) = side(x, width, within[0])?;
            let (y, height) = side(y, height, within[1])?;
            texts.extend([x, y, width, height]);
            continue;
        }
        if step.kind == Construction::Move {
            if extent.is_lost(fills) {
                return None;
            }
            extent = Extent::default();
        }
        for (at, number) in operands.iter().enumerate() {
            let axis = at % 2;
            let (value, text) = fewer_digits(number, *within.get(axis)?);
            extent.reaches(axis, number.value, value);
            texts.push(text);
        }
    }
    (!extent.is_lost(fills)).then_some(texts)
}

/// How far a subpath reaches along each axis, before and after.
#[derive(Default)]
struct Extent {
    /// For each axis, the first coordinate as it was and as it is, whether another differs from it
    /// as it was, and whether one does as it is.
    axes: [Option<(f64, f64, bool, bool)>; 2],
}

impl Extent {
    /// Takes one coordinate.
    fn reaches(&mut self, axis: usize, was: f64, now: f64) {
        if let Some(held) = self.axes.get_mut(axis) {
            let (first_was, first_now, wide_was, wide_now) =
                held.get_or_insert((was, now, false, false));
            *wide_was |= differ(*first_was, was);
            *wide_now |= differ(*first_now, now);
        }
    }

    /// Whether the subpath became a point that was none, or, where it is filled, a line.
    fn is_lost(&self, fills: bool) -> bool {
        let lost = self
            .axes
            .iter()
            .flatten()
            .filter(|(_, _, was, now)| *was && !*now)
            .count();
        let is_wide = self.axes.iter().flatten().any(|(_, _, _, now)| *now);
        lost > 0 && (fills || !is_wide)
    }
}

/// Whether two numbers are different ones. Both were read from digits, so equal digits are equal
/// here and nothing was worked out.
#[expect(clippy::float_cmp, reason = "the same digits give the same double")]
fn differ(one: f64, other: f64) -> bool {
    one != other
}

/// A number with the fewest digits after the point that keep it within `within`, and its value.
fn fewer_digits(number: &Written<'_>, within: f64) -> (f64, String) {
    let exact = tidy(number.text);
    let places = places_of(&exact);
    match rounded(number.value, within, places) {
        Some((value, places)) => (value, text(value, places)),
        None => (number.value, exact),
    }
}

/// `value` at the fewest places under `places` that keep it within `within`.
fn rounded(value: f64, within: f64, places: usize) -> Option<(f64, usize)> {
    POWERS
        .iter()
        .take(places)
        .enumerate()
        .map(|(places, power)| ((value * power).round() / power, places))
        .find(|(rounded, _)| (rounded - value).abs() <= within)
}

/// A corner and the side that goes from it, along one axis: §8.5.2's `re` paints to
/// `corner + side`, so the far edge is written like any coordinate and the side is what lies
/// between. Two rectangles that share an edge then share it still. `None` where a side that had a
/// length, or a direction, would lose it.
fn side(corner: &Written<'_>, side: &Written<'_>, within: f64) -> Option<(String, String)> {
    let (exact_corner, exact_side) = (tidy(corner.text), tidy(side.text));
    let as_it_was = |corner: String, side: String| Some((corner, side));
    if within <= 0.0 {
        return as_it_was(exact_corner, exact_side);
    }
    let most = places_of(&exact_corner).max(places_of(&exact_side));
    let Some(power) = POWERS.get(most) else {
        return as_it_was(exact_corner, exact_side);
    };
    let far = ((corner.value + side.value) * power).round() / power;
    let near = rounded(corner.value, within, places_of(&exact_corner))
        .unwrap_or((corner.value, places_of(&exact_corner)));
    let far = rounded(far, within, most).unwrap_or((far, most));
    let places = near.1.max(far.1);
    let power = POWERS.get(places)?;
    let between = ((far.0 - near.0) * power).round() / power;
    if side.value != 0.0 && between * side.value <= 0.0 {
        return None;
    }
    let (near, between) = (text(near.0, near.1), text(between, places));
    let is_shorter = near.len().saturating_add(between.len())
        < exact_corner.len().saturating_add(exact_side.len());
    if is_shorter {
        Some((near, between))
    } else {
        as_it_was(exact_corner, exact_side)
    }
}

/// A number with `places` digits after the point, less those that say nothing. Never an exponent,
/// which §7.3.3 does not have.
fn text(value: f64, places: usize) -> String {
    tidy(format!("{value:.places$}").as_bytes())
}

/// The digits of a number without those that say nothing: a plus, zeros before the first digit and
/// after the last one behind the point, and the sign of nothing.
fn tidy(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", text.strip_prefix('+').unwrap_or(&text)),
    };
    let digits = digits.trim_start_matches('0');
    let digits = if digits.contains('.') {
        digits.trim_end_matches('0').trim_end_matches('.')
    } else {
        digits
    };
    if digits.is_empty() {
        "0".to_owned()
    } else {
        format!("{sign}{digits}")
    }
}

/// How many digits a tidy number has after the point.
fn places_of(text: &str) -> usize {
    text.split_once('.').map_or(0, |(_, after)| after.len())
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::indexing_slicing,
        reason = "test code: a fixture that cannot exercise the rule must fail loudly"
    )]

    use super::super::programs::{IDENTITY, then};
    use super::*;

    /// The path written within what `matrix` allows.
    fn shortened(path: &str, matrix: Matrix) -> String {
        let within = tolerance(matrix, MOST_MOVE).expect("a matrix that leads somewhere");
        at(path, within)
    }

    /// The path written within a tolerance.
    fn at(path: &str, within: [f64; 2]) -> String {
        let shorter = shorter(path.as_bytes(), (0, path.len()), within).expect("a path");
        let mut out = String::new();
        let mut copied = 0;
        for (start, length, text) in shorter.numbers {
            out.push_str(&path[copied..start]);
            out.push_str(&text);
            copied = start.saturating_add(length);
        }
        out + &path[copied..]
    }

    /// The numbers of a path.
    fn numbers(path: &str) -> Vec<f64> {
        path.split_whitespace()
            .filter_map(|word| word.parse().ok())
            .collect()
    }

    /// Where a point of the content is on the page.
    fn on_the_page(matrix: Matrix, x: f64, y: f64) -> (f64, f64) {
        let place = then([1.0, 0.0, 0.0, 1.0, x, y], matrix);
        (place[4], place[5])
    }

    /// How far the furthest point of a path of places moved on the page.
    fn furthest(before: &str, after: &str, matrix: Matrix) -> f64 {
        let (before, after) = (numbers(before), numbers(after));
        assert_eq!(before.len(), after.len());
        before
            .chunks(2)
            .zip(after.chunks(2))
            .map(|(was, is)| {
                let was = on_the_page(matrix, was[0], was[1]);
                let is = on_the_page(matrix, is[0], is[1]);
                (was.0 - is.0).hypot(was.1 - is.1)
            })
            .fold(0.0, f64::max)
    }

    /// Points of much disorder, the same on every run.
    fn places(count: u32) -> String {
        let mut state = 7u32;
        let mut next = || {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            f64::from(state >> 4) / 1_000_000.0 - 130.0
        };
        let mut out = format!("{:.9} {:.9} m ", next(), next());
        for _ in 0..count {
            use std::fmt::Write as _;
            write!(out, "{:.9} {:.9} l ", next(), next()).expect("a string");
        }
        out + "S"
    }

    /// §8.3.4: a point is where the product of all matrices puts it, so the bound of A2952 is asked
    /// of that point, under a scale up and down, a turn, a skew whose axes nearly meet, a mirror and
    /// two axes of very different scale. And the bound is used, but where a whole number is near enough
    /// already: the furthest of three thousand points goes more than four fifths of it.
    #[test]
    fn no_point_moves_further_than_the_bound_whatever_the_matrix() {
        let path = places(3000);
        for matrix in [
            IDENTITY,
            [100.0, 0.0, 0.0, 100.0, 5.0, 7.0],
            [0.001, 0.0, 0.0, 0.001, 0.0, 0.0],
            [0.6, 0.8, -0.8, 0.6, 0.0, 0.0],
            [3.0, 1.0, 2.9, 1.1, 0.0, 0.0],
            [1.0, 0.0, 0.999, 0.02, 0.0, 0.0],
            [-2.0, 0.0, 0.0, 40.0, 0.0, 0.0],
            then(
                [12.0, 0.0, 3.0, 9.0, 1.0, 1.0],
                [0.0, 7.5, -7.5, 0.0, 0.0, 0.0],
            ),
        ] {
            let written = shortened(&path, matrix);
            assert!(written.len() < path.len());
            let moved = furthest(&path, &written, matrix);
            assert!(moved <= MOST_MOVE, "{matrix:?}: {moved}");
            let is_whole = !written.contains('.');
            assert!(moved > MOST_MOVE * 0.8 || is_whole, "{matrix:?}: {moved}");
        }
    }

    /// The larger singular value: what a line of length one becomes at most, for a turn, a scale, a
    /// skew (worked out from the unit circle itself) and nothing.
    #[test]
    fn a_matrix_lengthens_by_its_largest_stretch() {
        for matrix in [
            IDENTITY,
            [0.6, 0.8, -0.8, 0.6, 9.0, 9.0],
            [2.0, 0.0, 0.0, 5.0, 0.0, 0.0],
            [1.0, 0.0, 3.0, 1.0, 0.0, 0.0],
            [0.0; 6],
        ] {
            let longest = (0..100_000)
                .map(|step| f64::from(step) * std::f64::consts::PI / 100_000.0)
                .map(|angle| {
                    let from = on_the_page(matrix, 0.0, 0.0);
                    let to = on_the_page(matrix, angle.cos(), angle.sin());
                    (to.0 - from.0).hypot(to.1 - from.1)
                })
                .fold(0.0, f64::max);
            assert!(
                (lengthens(matrix) - longest).abs() < 1e-6,
                "{matrix:?}: {} and {longest}",
                lengthens(matrix)
            );
        }
    }

    /// §8.5.2's `re` paints to `x + width`: over disordered rectangles all four corners stay within
    /// the bound, and one that ends where the next begins still does.
    #[test]
    fn a_rectangle_s_far_corner_does_not_take_two_errors() {
        let within = tolerance(IDENTITY, MOST_MOVE).expect("a tolerance");
        let coordinates = numbers(&places(2000));
        for [x, y, width, height] in coordinates.as_chunks::<4>().0 {
            let path = format!("{x:.6} {y:.6} {width:.6} {height:.6} re f");
            let (was, is) = (numbers(&path), numbers(&at(&path, within)));
            for across in [0.0, 1.0] {
                for up in [0.0, 1.0] {
                    let corner = |of: &[f64]| (of[0] + across * of[2], of[1] + up * of[3]);
                    let (was, is) = (corner(&was), corner(&is));
                    let moved = (was.0 - is.0).hypot(was.1 - is.1);
                    assert!(moved <= MOST_MOVE, "{path}: {moved}");
                }
            }
        }
        assert_eq!(
            shortened("1.23456 0 2.34567 5 re 3.58023 0 4.11711 5 re f", IDENTITY),
            "1.235 0 2.345 5 re 3.58 0 4.12 5 re f"
        );
    }

    /// §7.3.3: no exponent, however small or large the number; no sign before nothing; and no digit
    /// that says nothing.
    #[test]
    fn a_number_is_written_as_the_standard_has_it() {
        for (was, is) in [
            ("-0.0012 5 m 9 9 l S", "0 5 m 9 9 l S"),
            ("-0.0 +5.10 m 9.000 09 l S", "0 5.1 m 9 9 l S"),
            ("0.000000123 5 m 9 9 l S", "0 5 m 9 9 l S"),
            ("-0.25 0.5 m 9 9 l S", "-.25 .5 m 9 9 l S"),
            (
                "123456789012.123456 5 m 9 9 l S",
                "123456789012.12 5 m 9 9 l S",
            ),
            ("9.9999 -9.9999 m 1 1 l S", "10 -10 m 1 1 l S"),
        ] {
            assert_eq!(shortened(was, IDENTITY), is);
        }
        // Under a matrix that enlarges ten thousand times, a millionth is a hundredth.
        assert_eq!(
            shortened(
                "0.0000123 0.5 m 9 9 l S",
                [10_000.0, 0.0, 0.0, 10_000.0, 0.0, 0.0]
            ),
            ".000012 .5 m 9 9 l S"
        );
    }

    /// §8.5.3.2: a subpath of one point is painted as a dot or not at all, so it stays one point,
    /// however its two places are written; and one of two points close together stays two.
    #[test]
    fn a_point_stays_a_point_and_a_line_a_line() {
        assert_eq!(
            shortened("1.23456 2 m 1.234560 2.0 l S", IDENTITY),
            "1.235 2 m 1.235 2 l S"
        );
        assert_eq!(
            shortened("1.2311 2 m 1.2312 2 l S", IDENTITY),
            "1.2311 2 m 1.2312 2 l S"
        );
        // Filled, a shape that has a width keeps one; of a stroke along it nobody sees that.
        assert_eq!(
            shortened("1.2311 2 m 1.2312 2 l 1.2312 9.1111 l f", IDENTITY),
            "1.2311 2 m 1.2312 2 l 1.2312 9.1111 l f"
        );
        assert_eq!(
            shortened("1.2311 2 m 1.2312 2 l 1.2312 9.1111 l S", IDENTITY),
            "1.23 2 m 1.23 2 l 1.23 9.11 l S"
        );
        assert_eq!(
            shortened("5.5555 1 0.0004 7.7777 re f", IDENTITY),
            "5.5555 1 .0004 7.778 re f"
        );
        assert_eq!(
            shortened("5.5555 1 0 7.7777 re f", IDENTITY),
            "5.556 1 0 7.78 re f"
        );
    }

    /// What is not written as §8.5.2 and §7.3.3 have it is read by this program's own kindness, and
    /// another reader's may differ, so nothing of it is touched; nor is anything under a matrix that
    /// leads nowhere.
    #[test]
    fn what_is_not_a_plain_path_stays() {
        for path in [
            "1.23456 m 5 5 l S",
            "9 1.23456 5 m 5 5 l S",
            "1.23456 --5 m 5 5 l S",
            "1.23456 5 m 0.5 w 5 5 l S",
            "1.23456 5 m (a) 5 5 l S",
            "1.23456 5 m 5 5 l",
        ] {
            assert!(
                shorter(path.as_bytes(), (0, path.len()), [0.01; 2]).is_none(),
                "{path}"
            );
        }
        assert_eq!(tolerance([1.0, 0.0, 0.0, 0.0, 0.0, 0.0], MOST_MOVE), None);
        assert_eq!(tolerance([f64::NAN; 6], MOST_MOVE), None);
        assert_eq!(tolerance(IDENTITY, f64::INFINITY), None);
    }
}
