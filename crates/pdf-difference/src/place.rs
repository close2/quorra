//! A place on a page, and how several become one.

use pdf_render::Rect;
use pdf_syntax::ObjectId;

use crate::words::Word;

/// How far apart, in points, two places on a line may stand and still be one.
///
/// Two changed words side by side are one change to a person. A space is about a quarter of the
/// size its text is set in — 0.278 of it in Helvetica, the metrics of ISO 32000-2 §9.6.2.2's
/// standard font — which is 3.3 points at 12.
const ON_A_LINE: f32 = 3.5;

/// How far apart, in points, two places one above the other may stand and still be one.
///
/// Less than what separates two lines of text, so that a change in one line does not take in the
/// line below it.
const ABOVE: f32 = 1.0;

/// Most places kept apart on one page. A page with more is another page, and what a person can use
/// of it is where it differs at all.
const MOST_PLACES: usize = 256;

/// Most words quoted for a place in one version.
pub(crate) const MOST_WORDS: usize = 64;

/// What a place belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    /// The page's own content.
    ThePage,
    /// An annotation that lies over the page, a comment or a field's box or a signature's.
    AnAnnotation {
        /// The annotation, where it is an object and one was found that holds the place.
        object: Option<ObjectId>,
        /// Whether it is the box of a signature field (ISO 32000-2 §12.7.5.5).
        signature: bool,
        /// Whether that field held a signature in the earlier version already, so that what is another in
        /// its box is not that somebody signed there.
        was_signed: bool,
        /// Whether it is the box of another field of a form (§12.7).
        field: bool,
        /// The words the earlier version's page holds beneath it, in the order the page reads.
        ///
        /// By their boxes, so also a word nobody could see and one that shows through.
        covers_words: Vec<String>,
        /// Whether something the earlier version's page shows there, a word, a drawing or a
        /// picture, looks another way because of it.
        ///
        /// By the drawn page, so a box in the empty part of a scan covers nothing, and one that
        /// shows a line of the page through covers nothing of it but what its own strokes cross.
        covers_drawing: bool,
    },
}

/// Which of the three things that are compared differ at a place (ADR 11103, point 3).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FoundBy {
    /// The marks: the shapes the renderer is told to draw, their colour or their order.
    pub marks: bool,
    /// The words.
    pub words: bool,
    /// The page as it is drawn.
    ///
    /// Where it does not differ, nobody sees the difference: words in the colour of the paper, or a
    /// change beneath something that lies over it.
    pub dots: bool,
}

/// A place where a page is another than it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// Where, in the page's own space as [`pdf_render::DisplayList`] has it: points, from the lower
    /// left corner of what is shown of the page.
    pub area: Rect,
    /// The words that stood there, in the order the page reads.
    pub was: Vec<String>,
    /// The words that stand there.
    pub is: Vec<String>,
    /// What it belongs to.
    pub on: On,
    /// What finds it.
    pub by: FoundBy,
    /// Whether a picture shows another thing there.
    pub picture: bool,
}

impl Place {
    /// Takes in that `other`'s version had a signature in this box already, where it had: that box, and
    /// not the empty paper before anybody signed there, is what it is held to.
    pub(crate) fn was_signed_in(&mut self, other: &Self) {
        if let (
            On::AnAnnotation { was_signed, .. },
            On::AnAnnotation {
                was_signed: there, ..
            },
        ) = (&mut self.on, &other.on)
            && *there
            && !*was_signed
        {
            *was_signed = true;
            self.area = other.area;
            self.was.clone_from(&other.was);
            self.is.clone_from(&other.is);
        }
    }
}

/// What a comparison found before places are joined.
#[derive(Debug, Clone)]
pub(crate) struct Finding {
    pub(crate) area: Rect,
    pub(crate) by_words: bool,
    pub(crate) picture: bool,
}

impl Finding {
    /// Takes `other` in.
    fn take(&mut self, other: &Self) {
        self.area = self.area.union(other.area);
        self.by_marks_and(other);
    }

    fn by_marks_and(&mut self, other: &Self) {
        self.by_words |= other.by_words;
        self.picture |= other.picture;
    }
}

/// Whether two rectangles share a point with some area to it.
pub(crate) fn overlap(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
}

/// Whether two places are one to a person.
fn touch(a: Rect, b: Rect) -> bool {
    a.min.x < b.max.x + ON_A_LINE
        && b.min.x < a.max.x + ON_A_LINE
        && a.min.y < b.max.y + ABOVE
        && b.min.y < a.max.y + ABOVE
}

/// The places `marks` and `words` come to, each grown to the whole words it touches in either
/// version. Whether they are to be seen is asked afterwards.
pub(crate) fn places(
    marks: Vec<Finding>,
    words: Vec<Finding>,
    was: &[Word],
    is: &[Word],
    on: &On,
) -> Vec<Place> {
    let by_words: Vec<Rect> = words.iter().map(|word| word.area).collect();
    let by_marks: Vec<Rect> = marks.iter().map(|mark| mark.area).collect();
    let mut found = marks;
    found.extend(words);
    let mut joined = join(found);
    for place in &mut joined {
        let changed = place.area;
        for word in was.iter().chain(is) {
            if overlap(changed, word.area) {
                place.area = place.area.union(word.area);
            }
        }
    }
    join(joined)
        .into_iter()
        .map(|found| Place {
            was: quoted(was, found.area),
            is: quoted(is, found.area),
            on: on.clone(),
            by: FoundBy {
                marks: by_marks.iter().any(|&mark| within(mark, found.area)),
                words: by_words.iter().any(|&word| within(word, found.area)),
                dots: false,
            },
            picture: found.picture,
            area: found.area,
        })
        .collect()
}

/// Whether `inner` lies in `outer`, its edges included.
fn within(inner: Rect, outer: Rect) -> bool {
    inner.min.x >= outer.min.x
        && inner.max.x <= outer.max.x
        && inner.min.y >= outer.min.y
        && inner.max.y <= outer.max.y
}

/// The words of `words` that lie in `area`, by their middles: a grown place touches the edge of the
/// word beside it.
fn quoted(words: &[Word], area: Rect) -> Vec<String> {
    words
        .iter()
        .filter(|word| {
            let x = f32::midpoint(word.area.min.x, word.area.max.x);
            let y = f32::midpoint(word.area.min.y, word.area.max.y);
            x >= area.min.x && x <= area.max.x && y >= area.min.y && y <= area.max.y
        })
        .take(MOST_WORDS)
        .map(|word| word.text.clone())
        .collect()
}

/// Findings that touch become one, until none touch.
///
/// Sorted from the left and swept, so a page of many places apart costs little more than sorting
/// them. A page with more than [`MOST_PLACES`] left is one place.
fn join(mut found: Vec<Finding>) -> Vec<Finding> {
    loop {
        let before = found.len();
        found.sort_by(|a, b| a.area.min.x.total_cmp(&b.area.min.x));
        let mut joined: Vec<Finding> = Vec::new();
        for finding in found {
            // The last few alone: past them a sweep of a page of dust is every pair of it, and
            // the bound below takes such a page as one place.
            let near = joined
                .iter_mut()
                .rev()
                .take(MOST_PLACES)
                .find(|held| touch(held.area, finding.area));
            match near {
                Some(held) => held.take(&finding),
                None => joined.push(finding),
            }
        }
        if joined.len() == before {
            return if joined.len() > MOST_PLACES {
                all_in_one(joined)
            } else {
                joined
            };
        }
        found = joined;
    }
}

fn all_in_one(found: Vec<Finding>) -> Vec<Finding> {
    found
        .into_iter()
        .reduce(|mut all, next| {
            all.take(&next);
            all
        })
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use pdf_render::{Point, Rect};

    use super::{Finding, MOST_PLACES, On, places};
    use crate::words::Word;

    fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect::from_corners(Point::new(x, y), Point::new(x + width, y + height))
    }

    fn mark(area: Rect) -> Finding {
        Finding {
            area,
            by_words: false,
            picture: false,
        }
    }

    /// ADR 11103 point 3: a changed digit is shown as the whole number, and its neighbour on the
    /// line, a space away, is part of the same place while the next column is not.
    #[test]
    fn a_place_is_the_whole_word_and_takes_in_its_neighbour() {
        let word = |text: &str, area| Word {
            text: text.to_owned(),
            area,
        };
        let was = [
            word("100", rect(100.0, 10.0, 18.0, 11.0)),
            word("euro", rect(121.0, 10.0, 22.0, 11.0)),
            word("45", rect(300.0, 10.0, 12.0, 11.0)),
        ];
        let found = places(
            vec![mark(rect(100.0, 12.0, 6.0, 8.0))],
            Vec::new(),
            &was,
            &[],
            &On::ThePage,
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].area, rect(100.0, 10.0, 18.0, 11.0));
        assert_eq!(found[0].was, ["100"]);

        let found = places(
            vec![
                mark(rect(300.0, 12.0, 6.0, 8.0)),
                mark(rect(121.0, 12.0, 6.0, 8.0)),
                mark(rect(100.0, 12.0, 6.0, 8.0)),
            ],
            Vec::new(),
            &was,
            &[],
            &On::ThePage,
        );
        let quoted: Vec<_> = found.iter().map(|place| place.was.join(" ")).collect();
        assert_eq!(quoted, ["100 euro", "45"]);
    }

    /// A change in one line leaves the line below, two points away, out of it.
    #[test]
    fn a_place_stays_on_its_line() {
        let found = places(
            vec![
                mark(rect(10.0, 20.0, 50.0, 10.0)),
                mark(rect(10.0, 8.0, 50.0, 10.0)),
            ],
            Vec::new(),
            &[],
            &[],
            &On::ThePage,
        );
        assert_eq!(found.len(), 2);
    }

    /// A page of more places than anybody can go through is one.
    #[test]
    fn too_many_places_are_one() {
        let dust = (0..=MOST_PLACES)
            .map(|n| {
                let n = f32::from(u16::try_from(n).unwrap_or(u16::MAX));
                mark(rect(n * 10.0, 0.0, 1.0, 1.0))
            })
            .collect();
        assert_eq!(places(dust, Vec::new(), &[], &[], &On::ThePage).len(), 1);
    }
}
