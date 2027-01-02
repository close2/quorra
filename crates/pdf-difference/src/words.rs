//! The words of a page with their boxes, and which of them another version does not have.

use std::collections::HashMap;

use pdf_model::content::{Placed, Presence};
use pdf_render::{Point, Rect};

use crate::budget::Budget;
use crate::place::Finding;

/// How far a word may have moved, in points, and still be the same word in the same place.
///
/// The hundredth of a point the marks are allowed ([`crate::marks`]) is too strict for a box, which
/// is made of a font's stated ascent and an advance summed over the word. A tenth of a point is a
/// seven-hundredth of an inch and no eye finds it; what the marks say of it still counts.
const TOLERANCE: f32 = 0.1;

/// One word and its box.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) area: Rect,
}

/// The words `placed` spells in `text`: what stands between two spaces, or between two codes that
/// do not follow each other in the text.
pub(crate) fn words(text: &str, placed: &[Placed]) -> Vec<Word> {
    let mut order: Vec<&Placed> = placed
        .iter()
        .filter(|one| one.presence == Presence::Shown)
        .collect();
    order.sort_by_key(|one| one.span.start);
    let mut words: Vec<Word> = Vec::new();
    let mut ends = None;
    for one in order {
        let spelt = text.get(one.span.clone()).unwrap_or_default();
        if spelt.trim().is_empty() {
            ends = None;
            continue;
        }
        let area = bounds(&one.quad);
        match words.last_mut() {
            Some(word) if ends == Some(one.span.start) => {
                word.text.push_str(spelt);
                word.area = word.area.union(area);
            }
            _ => words.push(Word {
                text: spelt.to_owned(),
                area,
            }),
        }
        ends = Some(one.span.end);
    }
    words
}

/// The upright rectangle around a glyph's four corners.
pub(crate) fn bounds(quad: &[f32; 8]) -> Rect {
    let [ax, ay, bx, by, cx, cy, dx, dy] = *quad;
    Rect {
        min: Point::new(ax.min(bx).min(cx).min(dx), ay.min(by).min(cy).min(dy)),
        max: Point::new(ax.max(bx).max(cx).max(dx), ay.max(by).max(cy).max(dy)),
    }
}

/// Whether two words stand in the same place.
fn same_place(a: Rect, b: Rect) -> bool {
    (a.min.x - b.min.x).abs() <= TOLERANCE
        && (a.min.y - b.min.y).abs() <= TOLERANCE
        && (a.max.x - b.max.x).abs() <= TOLERANCE
        && (a.max.y - b.max.y).abs() <= TOLERANCE
}

/// The words one version has where the other does not, whatever the order either writes them in.
/// `None` where the budget ended first.
pub(crate) fn differences(was: &[Word], is: &[Word], budget: &Budget) -> Option<Vec<Finding>> {
    let mut stood: HashMap<&str, Vec<Rect>> = HashMap::new();
    // Backwards, so that the next one of a repeated word is at the end of its list.
    for word in was.iter().rev() {
        stood.entry(&word.text).or_default().push(word.area);
    }
    let finding = |area| Finding {
        area,
        by_words: true,
        picture: false,
    };
    let mut found = Vec::new();
    for word in is {
        let mut matched = None;
        let places = stood.entry(&word.text).or_default();
        for (at, &area) in places.iter().enumerate().rev() {
            if !budget.step() {
                return None;
            }
            if same_place(area, word.area) {
                matched = Some(at);
                break;
            }
        }
        match matched {
            Some(at) => {
                places.remove(at);
            }
            None => found.push(finding(word.area)),
        }
    }
    found.extend(stood.into_values().flatten().map(finding));
    Some(found)
}

#[cfg(test)]
mod tests {
    use pdf_render::{Point, Rect};

    use super::{Word, differences};
    use crate::budget::Budget;

    fn word(text: &str, x: f32) -> Word {
        Word {
            text: text.to_owned(),
            area: Rect::from_corners(Point::new(x, 0.0), Point::new(x + 10.0, 10.0)),
        }
    }

    /// A page that writes its words in another order says the same; one that lost the second of two
    /// equal words does not.
    #[test]
    fn the_order_words_are_written_in_is_no_difference() {
        let was = [word("a", 0.0), word("b", 20.0), word("a", 40.0)];
        let is = [word("a", 40.0), word("a", 0.0), word("b", 20.05)];
        let budget = Budget::default();
        assert!(differences(&was, &is, &budget).is_some_and(|found| found.is_empty()));
        let found = differences(&was, &is[1..], &budget).unwrap_or_default();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].area, was[2].area);
    }

    /// A spent budget is no answer rather than no difference.
    #[test]
    fn a_spent_budget_says_nothing() {
        let was = [word("a", 0.0)];
        assert!(differences(&was, &was, &Budget::new(0, None)).is_none());
    }
}
