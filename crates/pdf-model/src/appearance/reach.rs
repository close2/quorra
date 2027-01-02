//! How far the marks of a construction reach (ISO 32000-2 §12.5.5, ADR 11696).
//!
//! A line, a drawing by hand or a mark on words states its geometry in the page's own space
//! ([`super::bounded_by_rect`]), and a file's `/Rect` need not hold it. A viewer draws such a mark where its
//! clause puts it. A form `XObject` cannot: §8.10.2 clips it to its `/BBox`. So the box that is written has to
//! hold the marks, and this is the box they need.

/// The line width a content stream has before it states one, ISO 32000-2 §8.4.1's Table 51.
const FIRST_WIDTH: f32 = 1.0;

/// The miter limit it has, of the same table. No construction states another.
const MITER_LIMIT: f32 = 10.0;

/// The box that holds every path `content` paints, `None` where it paints none.
///
/// `content` is one this program constructed: numbers, operators, and text between `BT` and `ET`, which is laid
/// out inside `/Rect` and not read here. A curve counts with its control points, which hold it.
pub(super) fn of(content: &[u8]) -> Option<[f32; 4]> {
    let mut marks = Marks::default();
    let mut operands: Vec<f32> = Vec::new();
    let mut in_text = false;
    for token in tokens(content) {
        if let Some(number) = std::str::from_utf8(token)
            // not a repair: what is no number is an operator.
            .ok()
            .and_then(|it| it.parse().ok())
        {
            operands.push(number);
            continue;
        }
        match token {
            b"BT" => in_text = true,
            b"ET" => in_text = false,
            _ if !in_text => marks.operator(token, &operands),
            _ => {}
        }
        operands.clear();
    }
    marks.reached
}

/// What stands between white space, without the strings, in which anything can stand.
fn tokens(content: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = content;
    std::iter::from_fn(move || {
        loop {
            let begins = rest.iter().position(|byte| !byte.is_ascii_whitespace())?;
            rest = rest.get(begins..)?;
            if rest.first() == Some(&b'(') {
                rest = rest.get(string_length(rest)..)?;
                continue;
            }
            let ends = rest
                .iter()
                .position(|byte| byte.is_ascii_whitespace() || *byte == b'(')
                // not a repair: what ends with the content is its last token.
                .unwrap_or(rest.len());
            let (token, after) = rest.split_at_checked(ends)?;
            rest = after;
            return Some(token);
        }
    })
}

/// How long the string is that `rest` begins with, §7.3.4.2: its parentheses are in pairs, and one after a
/// backslash is none.
fn string_length(rest: &[u8]) -> usize {
    let (mut deep, mut escaped) = (0_usize, false);
    for (at, byte) in rest.iter().enumerate() {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'(' => deep = deep.saturating_add(1),
            b')' => {
                deep = deep.saturating_sub(1);
                if deep == 0 {
                    return at.saturating_add(1);
                }
            }
            _ => {}
        }
    }
    rest.len()
}

/// The path that is being built, and what the painted ones reached.
struct Marks {
    width: f32,
    subpaths: Vec<Vec<(f32, f32)>>,
    reached: Option<[f32; 4]>,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            width: FIRST_WIDTH,
            subpaths: Vec::new(),
            reached: None,
        }
    }
}

impl Marks {
    fn operator(&mut self, operator: &[u8], operands: &[f32]) {
        match (operator, operands) {
            (b"w", [width]) => self.width = width.abs(),
            (b"m", [x, y]) => self.subpaths.push(vec![(*x, *y)]),
            (b"re", [x, y, wide, high]) => self.subpaths.push(vec![
                (*x, *y),
                (x + wide, *y),
                (x + wide, y + high),
                (*x, y + high),
                (*x, *y),
            ]),
            (b"l" | b"c" | b"v" | b"y", points) => {
                if let Some(subpath) = self.subpaths.last_mut() {
                    let (pairs, _) = points.as_chunks::<2>();
                    subpath.extend(pairs.iter().map(|[x, y]| (*x, *y)));
                }
            }
            (b"h", _) => self.close(),
            (b"s" | b"b" | b"b*", _) => {
                self.close();
                self.paint(true);
            }
            (b"S" | b"B" | b"B*", _) => self.paint(true),
            (b"f" | b"F" | b"f*", _) => self.paint(false),
            (b"n", _) => self.subpaths.clear(),
            _ => {}
        }
    }

    fn close(&mut self) {
        if let Some(subpath) = self.subpaths.last_mut()
            && let Some(first) = subpath.first().copied()
        {
            subpath.push(first);
        }
    }

    fn paint(&mut self, stroked: bool) {
        for subpath in std::mem::take(&mut self.subpaths) {
            // A projecting cap's corner is the furthest an end or a round join goes.
            let about = if stroked {
                self.width * std::f32::consts::FRAC_1_SQRT_2
            } else {
                0.0
            };
            for (x, y) in &subpath {
                self.reach((*x, *y), about);
            }
            // A closed path's ends meet in a corner too.
            let closed = subpath.len() > 2 && subpath.first() == subpath.last();
            let around = closed.then(|| subpath.get(1).copied()).flatten();
            let corners: Vec<(f32, f32)> = subpath.into_iter().chain(around).collect();
            for corner in corners.windows(3) {
                if let ([before, at, after], true) = (corner, stroked) {
                    self.reach(*at, self.width / 2.0 * miter(*before, *at, *after));
                }
            }
        }
    }

    fn reach(&mut self, (x, y): (f32, f32), about: f32) {
        if !(x.is_finite() && y.is_finite() && about.is_finite()) {
            return;
        }
        let here = [x - about, y - about, x + about, y + about];
        self.reached = Some(self.reached.map_or(here, |reached| union(reached, here)));
    }
}

/// How many half widths the corner at `at` reaches, §8.4.3.5: one over the sine of half the angle between its
/// lines, and nothing more than the width where that is past the limit.
fn miter(before: (f32, f32), at: (f32, f32), after: (f32, f32)) -> f32 {
    let to = |other: (f32, f32)| {
        let (x, y) = (other.0 - at.0, other.1 - at.1);
        let length = x.hypot(y);
        (length > 0.0).then(|| (x / length, y / length))
    };
    let (Some(one), Some(other)) = (to(before), to(after)) else {
        return 1.0;
    };
    // not a repair: rounding can take the cosine of two directions past one.
    let cosine = one.0.mul_add(other.0, one.1 * other.1).clamp(-1.0, 1.0);
    let long = 1.0 / ((1.0 - cosine) / 2.0).sqrt();
    if long <= MITER_LIMIT { long } else { 1.0 }
}

/// The box that holds both.
pub(super) fn union(one: [f32; 4], other: [f32; 4]) -> [f32; 4] {
    [
        one[0].min(other[0]),
        one[1].min(other[1]),
        one[2].max(other[2]),
        one[3].max(other[3]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn reaches(content: &[u8], expected: [f32; 4]) {
        let found = of(content).expect("it paints");
        for (found, expected) in found.into_iter().zip(expected) {
            assert!((found - expected).abs() < 0.01, "{found} for {expected}");
        }
    }

    /// §8.5.3.3: a fill is what is inside its path, and a curve is inside its control points.
    #[test]
    fn a_fill_reaches_as_far_as_its_path() {
        reaches(
            b"1 0 0 rg 10 20 m 30 20 l 30 50 l h f",
            [10.0, 20.0, 30.0, 50.0],
        );
        reaches(b"0 0 m 1 2 3 4 5 6 c f", [0.0, 0.0, 5.0, 6.0]);
    }

    /// §8.4.3.2: a line of width 4 goes two to each side, and the corner of a projecting cap 2√2.
    #[test]
    fn a_line_is_as_wide_as_it_is() {
        let corner = 2.0 * std::f32::consts::SQRT_2;
        reaches(
            b"4 w 10 10 m 50 10 l S",
            [10.0 - corner, 10.0 - corner, 50.0 + corner, 10.0 + corner],
        );
    }

    /// §8.4.3.5: the two lines of a point of sixty degrees meet two half widths out; those of one sharper
    /// than the limit are cut off.
    #[test]
    fn a_point_reaches_further_than_its_line() {
        let high = 100.0 * 3.0_f32.sqrt() / 2.0;
        let point = format!("2 w 0 0 m 50 {high} l 100 0 l S");
        let found = of(point.as_bytes()).expect("it paints");
        assert!((found[3] - (high + 2.0)).abs() < 0.01, "{found:?}");
        let needle = of(b"2 w 0 0 m 1 100 l 2 0 l S").expect("it paints");
        assert!(needle[3] < 102.0, "{needle:?}");
    }

    /// Text is laid out in the rectangle, a string holds anything, and a path that is not painted is no mark.
    #[test]
    fn what_is_no_path_is_not_counted() {
        assert_eq!(
            of(b"BT 900 900 Td (9 9 m \\) 8 8 l S) Tj ET 0 0 m 5 5 l n"),
            None
        );
        reaches(b"BT (a ET (b) c) Tj ET 1 1 2 2 re f", [1.0, 1.0, 3.0, 3.0]);
    }
}
