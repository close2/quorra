//! The line that ties a frame on the page to its plate, led round the frames of the others (ADR 11504).
//!
//! Two signatures stand side by side on most agreements. A straight line from the left one runs through the
//! box and the words of the right one, and seems to belong to both.

/// How far beside another frame a line passes, in logical pixels.
const BESIDE: f32 = 4.0;
/// How high a frame round some words is at most, in logical pixels.
const LOW: f32 = 32.0;
/// How far before the plates a line leaves the height it ran at, in logical pixels.
const BEND: f32 = 24.0;

/// A frame's left, top, right and bottom, in device pixels of the viewport.
pub(super) type Box4 = [f32; 4];

/// A frame of another plate, and at which height that plate stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Other {
    pub(super) frame: Box4,
    pub(super) plate: f32,
}

/// The line from the frame `own` to its plate, which stands at height `at` beside the page's `edge`, passing
/// beside every one of `others` it would run through, where `scale` device pixels make a logical one.
///
/// From a frame no higher than a line or two of text it runs beneath that line, for through the middle of
/// the words behind the frame it would strike them out.
///
/// It goes above a frame whose plate stands lower than its own, and below one whose plate stands higher, so
/// that the lines of two that stand beside each other do not cross.
pub(super) fn led(own: Box4, at: f32, edge: f32, others: &[Other], scale: f32) -> Vec<(f32, f32)> {
    let gap = BESIDE * scale;
    let [left, top, right, bottom] = own;
    let level = (top..=bottom).contains(&at);
    let mut line = if level && bottom - top < LOW * scale {
        let bend = (edge - BEND * scale).max(right);
        vec![(right, bottom), (bend, bottom), (edge, at)]
    } else {
        vec![(right, at.clamp(top, bottom)), (edge, at)]
    };
    // One that lies over the own frame cannot be passed beside.
    let mut ahead: Vec<Other> = others
        .iter()
        .copied()
        .filter(|other| !meet(own, other.frame))
        .collect();
    let mut passed: Vec<Other> = Vec::new();
    // Each turn passes one more of them at least, so it ends.
    loop {
        let (hit, clear): (Vec<Other>, Vec<Other>) = ahead
            .into_iter()
            .partition(|other| runs_through(&line, other.frame));
        if hit.is_empty() {
            return line;
        }
        passed.extend(hit);
        ahead = clear;
        let above = passed.first().is_some_and(|first| at <= first.plate);
        let over = |pick: fn(f32, f32) -> f32, of: fn(&Box4) -> f32, from: f32| {
            passed.iter().map(|one| of(&one.frame)).fold(from, pick)
        };
        let height = if above {
            over(f32::min, |frame| frame[1], f32::INFINITY) - gap
        } else {
            over(f32::max, |frame| frame[3], f32::NEG_INFINITY) + gap
        };
        let past = (over(f32::max, |frame| frame[2], right) + gap).min(edge);
        line = if (top..=bottom).contains(&height) {
            vec![(right, height), (past, height), (edge, at)]
        } else {
            let from = (right - gap).max(f32::midpoint(left, right));
            let side = if height < top { top } else { bottom };
            vec![(from, side), (from, height), (past, height), (edge, at)]
        };
    }
}

/// Whether two frames share a point.
fn meet(one: Box4, other: Box4) -> bool {
    one[0] <= other[2] && other[0] <= one[2] && one[1] <= other[3] && other[1] <= one[3]
}

/// Whether a piece of `line` lies inside `frame`.
fn runs_through(line: &[(f32, f32)], frame: Box4) -> bool {
    line.windows(2).any(|piece| match piece {
        [from, to] => crosses(*from, *to, frame),
        _ => false,
    })
}

/// Whether the piece between two points lies inside `frame` anywhere: what is left of it after each side
/// has cut off its part.
fn crosses(from: (f32, f32), to: (f32, f32), [left, top, right, bottom]: Box4) -> bool {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (mut begins, mut ends) = (0.0_f32, 1.0_f32);
    for (along, inside) in [
        (-dx, from.0 - left),
        (dx, right - from.0),
        (-dy, from.1 - top),
        (dy, bottom - from.1),
    ] {
        if along == 0.0 {
            if inside < 0.0 {
                return false;
            }
        } else if along < 0.0 {
            begins = begins.max(inside / along);
        } else {
            ends = ends.min(inside / along);
        }
    }
    begins < ends
}

#[cfg(test)]
mod tests {
    use super::{Box4, Other, led, runs_through};

    const LEFT: Box4 = [70.0, 300.0, 280.0, 360.0];
    const RIGHT: Box4 = [310.0, 300.0, 520.0, 360.0];
    const EDGE: f32 = 700.0;

    fn other(frame: Box4, plate: f32) -> Other {
        Other { frame, plate }
    }

    /// Nothing between a frame and its plate: the shortest line there is.
    #[test]
    fn a_free_line_is_straight() {
        let line = led(RIGHT, 330.0, EDGE, &[other(LEFT, 400.0)], 1.0);
        assert_eq!(line, [(520.0, 330.0), (EDGE, 330.0)]);
    }

    /// The words behind a changed one stay readable: the line runs beneath them, and up only at the plate.
    #[test]
    fn a_line_from_a_word_runs_beneath_its_line_of_text() {
        let word = [310.0, 80.0, 340.0, 100.0];
        let line = led(word, 90.0, EDGE, &[], 1.0);
        assert_eq!(line, [(340.0, 100.0), (EDGE - 24.0, 100.0), (EDGE, 90.0)]);
    }

    /// Two boxes side by side: the left one's line passes the right box on the side of its own plate, and
    /// the two lines do not cross.
    #[test]
    fn a_line_goes_round_the_box_beside_it() {
        for (own, others, height) in [(330.0, 392.0, 296.0), (345.0, 320.0, 364.0)] {
            let line = led(LEFT, own, EDGE, &[other(RIGHT, others)], 1.0);
            assert!(!runs_through(&line, RIGHT), "{line:?}");
            assert_eq!(line.last(), Some(&(EDGE, own)));
            assert!(
                line[1..3].iter().all(|at| (at.1 - height).abs() < 0.01),
                "{line:?}"
            );
            let straight = led(RIGHT, others, EDGE, &[other(LEFT, own)], 1.0);
            assert!(!runs_through(&straight, LEFT));
        }
    }

    /// A second box in the way of the way round is passed too.
    #[test]
    fn a_line_passes_all_that_stand_in_its_way() {
        let higher = [400.0, 280.0, 600.0, 298.0];
        let others = [other(RIGHT, 392.0), other(higher, 454.0)];
        let line = led(LEFT, 330.0, EDGE, &others, 1.0);
        for frame in [RIGHT, higher] {
            assert!(!runs_through(&line, frame), "{line:?}");
        }
    }

    /// What lies over the own frame, as a whole page does, is no obstacle.
    #[test]
    fn a_frame_over_the_own_one_is_not_gone_round() {
        let page = [0.0, 0.0, 595.0, 842.0];
        let line = led(LEFT, 330.0, EDGE, &[other(page, 20.0)], 1.0);
        assert_eq!(line.len(), 2);
    }
}
