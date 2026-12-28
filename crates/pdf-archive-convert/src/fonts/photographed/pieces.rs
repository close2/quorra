//! The pieces a photographed page's text is laid in: which there are, and the box of each
//! (ADR 10061).
//!
//! # What is a piece
//!
//! A character code's characters, or the whole of a replacement: ISO 32000-2 section 14.9.4 makes
//! `/ActualText` "a replacement, not a description, for the content", so every glyph under one
//! reads back as all of it. The content may be a drawing, for which the clause names
//! an illuminated character; then no glyph says where the text is, and the marks do.
//!
//! A replacement is read without U+0000, U+FEFF and U+FFFE. No map may state them (ISO 19005-2
//! section 6.2.11.7.2), nobody can see them, and the words beside them are the file's. One that
//! holds nothing else is an empty one (ADR 10219). A code whose own mapping holds one is no
//! replacement, and names no character.
//!
//! # What is none
//!
//! Text the picture does not show: what section 8.11 hides, and what lies wholly off the page or
//! wholly outside the clip it was shown under (section 8.5.4). A reader of the archive would find a
//! word there that nobody can see. What is left out for its place is counted. Text that stands for
//! an image this reader could not draw is laid where the image would be, for the picture lacks that
//! image and the text is what is left of it.
//!
//! # The box of a piece
//!
//! It is the box of its glyph, but in two cases.
//!
//! - **Vertical writing** (section 9.7.4.3): the glyphs of a line stand one under another, and
//!   text laid in upright boxes would be as many lines as it has characters. Each piece is laid as
//!   text that runs down the page, its box turned with it, so that the line is one line.
//! - **A drawing** has the rectangle of its marks, with its foot on the baseline. Where the page's
//!   text goes on from it without a break, it stands on the line of the text beside it and reaches
//!   to it: a reader infers a space from a gap, and the file states there is none. A drawn initial
//!   stands on the line of its word and not on that of the heading before it (ADR 10069).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use pdf_model::content::ledger::{Ledger, Marks, ShownFont};
use pdf_model::content::{Interpretation, Placed, Presence};
use pdf_render::{Point, Size};

use super::text_layer::RAISED;

/// A glyph's box, as `pdf_model::content::Placed::quad` has one.
pub(super) type Quad = [f32; 8];

/// One piece of a page's text.
#[derive(Debug, Clone)]
pub(super) struct Piece<'a> {
    /// Its characters; empty for a code nothing names, which is [`Self::assumed`] too.
    pub(super) text: Cow<'a, str>,
    /// Its box, in the display list's space.
    pub(super) quad: Quad,
    /// The font it is shown in, where its characters are this reader's assumption and not the file's
    /// to state.
    pub(super) assumed: Option<&'a ShownFont>,
    /// Whether they are the ones it counted on to, past the last code a range of the font's
    /// `/ToUnicode` defines.
    pub(super) counted: bool,
    /// Where in the page's text it is.
    span: Range<usize>,
    /// What its box was read from.
    stands: Stands,
}

/// What a piece's box was read from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stands {
    /// A glyph of horizontal writing.
    Along,
    /// Glyphs of vertical writing.
    Down {
        /// How tall one of them is, where the box is as tall as all of them.
        em: f32,
    },
    /// The marks of a replaced section that shows no glyph, or the place of those this reader could
    /// not make.
    Drawn,
}

/// The pieces of a page's text, and how much of it is in none.
#[derive(Debug)]
pub(super) struct Pieces<'a> {
    /// Them, in the order of the text.
    pub(super) shown: Vec<Piece<'a>>,
    /// How many characters lie off the page or are clipped away.
    pub(super) unseen: usize,
    /// How many characters stand for content this reader could not draw, where nothing says where on
    /// the page that content is.
    pub(super) unplaced: usize,
}

/// Whether section 6.2.11.7.2 of ISO 19005-2 lets a map state `character`: not U+0000, U+FEFF or
/// U+FFFE.
pub(super) fn is_usable(character: char) -> bool {
    !matches!(character, '\u{0}' | '\u{feff}' | '\u{fffe}')
}

/// The characters of a replacement that a map can state.
fn usable(replacement: &str) -> Cow<'_, str> {
    if replacement.chars().all(is_usable) {
        Cow::Borrowed(replacement)
    } else {
        Cow::Owned(replacement.chars().filter(|c| is_usable(*c)).collect())
    }
}

/// Where in the page's text something is, as a key: from which byte to which.
type Span = (usize, usize);

/// What became of the glyphs under one span of the text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Glyphs {
    /// They are a piece.
    Laid,
    /// The page shows none of them, being off it or clipped away.
    Unseen,
    /// Section 8.11 hides them.
    Hidden,
}

/// The pieces of the page `read` shows, in the order of its text, and what is in none.
///
/// A page may state as many replacements as it has glyphs, and both counts are the file's to choose,
/// so each glyph and each replacement is looked at once and found by its place in the text (ADR
/// 10068).
pub(super) fn of_page<'a>(read: &'a Interpretation, ledger: &'a Ledger) -> Pieces<'a> {
    let (mut pieces, mut spans) = of_glyphs(read, ledger);
    let mut unplaced: BTreeSet<Span> = BTreeSet::new();
    for replaced in ledger.replaced() {
        #[cfg(test)]
        tests::look();
        let key = (replaced.span.start, replaced.span.end);
        let under = spans.get(&key).copied();
        if under == Some(Glyphs::Laid) {
            continue;
        }
        let piece = match replaced.marks {
            // A picture lacks what was refused, and the text that stands for it is all that is left
            // of it, so it is laid where the content would be.
            Marks::Within(place) | Marks::Refused(Some(place)) => {
                drawing(read, replaced.span.clone(), place)
            }
            Marks::Refused(None) if under.is_none() => {
                unplaced.insert(key);
                continue;
            }
            Marks::Nothing | Marks::Refused(None) => continue,
            Marks::ClippedAway => None,
        };
        if let Some(piece) = piece {
            spans.insert(key, Glyphs::Laid);
            pieces.push(piece);
        } else if under.is_none() {
            spans.insert(key, Glyphs::Unseen);
        }
    }
    pieces.sort_by_key(|piece| piece.span.start);
    joined(&read.text, &mut pieces);
    let characters = |spans: &mut dyn Iterator<Item = Span>| {
        spans
            .filter_map(|(start, end)| read.text.get(start..end))
            .map(characters)
            .fold(0, usize::saturating_add)
    };
    Pieces {
        shown: pieces,
        unseen: characters(
            &mut spans
                .iter()
                .filter(|(_, glyphs)| **glyphs == Glyphs::Unseen)
                .map(|(span, _)| *span),
        ),
        unplaced: characters(&mut unplaced.into_iter()),
    }
}

/// How many characters `text` has that a page can show.
pub(super) fn characters(text: &str) -> usize {
    text.chars()
        .filter(|c| !c.is_whitespace() && is_usable(*c))
        .count()
}

/// The pieces the page's glyphs make, and what became of the glyphs of each span of its text.
fn of_glyphs<'a>(
    read: &'a Interpretation,
    ledger: &'a Ledger,
) -> (Vec<Piece<'a>>, BTreeMap<Span, Glyphs>) {
    let size = read.display_list.page_size;
    let mut pieces: Vec<Piece<'a>> = Vec::new();
    let mut spans: BTreeMap<Span, Glyphs> = BTreeMap::new();
    let replaced: BTreeSet<Span> = ledger
        .replaced()
        .iter()
        .map(|replaced| (replaced.span.start, replaced.span.end))
        .collect();
    let mut at = 0_usize;
    while let Some(first) = read.text_layer.get(at) {
        let text = read.text.get(first.span.clone()).unwrap_or_default();
        // The glyphs under one replacement all read back as all of it. Codes nothing names have empty
        // entries, which side by side share a span and are a code each.
        let alike = read.text_layer.get(at..).unwrap_or_default();
        let count = if text.is_empty() {
            1
        } else {
            alike
                .iter()
                .take_while(|one| one.span == first.span)
                .count()
                .max(1)
        };
        #[cfg(test)]
        (0..count).for_each(|_| tests::look());
        let group: Vec<(usize, &Placed)> = (at..).zip(alike.iter().take(count)).collect();
        at = at.saturating_add(count);
        // What has no text and was not found to lack it reads back as nothing, by a replacement.
        let assumed = group
            .first()
            .and_then(|(at, _)| ledger.assumed_text().get(at))
            .map(Arc::as_ref);
        let counted = group
            .first()
            .is_some_and(|(at, _)| ledger.counted_text().contains(at));
        if text.is_empty() && assumed.is_none() {
            continue;
        }
        // A code its font's map gives a placeholder reads back as it, and the file may name the
        // character elsewhere. A replacement is no code's, and the ledger has nothing beside it.
        let text = group
            .first()
            .and_then(|(at, _)| ledger.stated_text(*at))
            .unwrap_or(text);
        let key = (first.span.start, first.span.end);
        let text = if !text.is_empty() && replaced.contains(&key) {
            let words = usable(text);
            if words.is_empty() {
                continue;
            }
            words
        } else {
            Cow::Borrowed(text)
        };
        let mut shown = group
            .iter()
            .filter(|(_, one)| one.presence == Presence::Shown)
            .peekable();
        if shown.peek().is_none() {
            spans.entry(key).or_insert(Glyphs::Hidden);
            continue;
        }
        let seen: Vec<&(usize, &Placed)> = shown
            .filter(|(at, one)| {
                !ledger.clipped_away().contains(at) && is_on_the_page(&one.quad, size)
            })
            .collect();
        let Some((_, one)) = seen.first() else {
            spans.insert(key, Glyphs::Unseen);
            continue;
        };
        spans.insert(key, Glyphs::Laid);
        let quads = seen.iter().map(|(_, one)| one.quad);
        let (quad, stands) = if one.vertical {
            down_one_column(one.quad, quads)
        } else {
            (over_one_line(one.quad, quads), Stands::Along)
        };
        pieces.push(Piece {
            text,
            quad,
            assumed,
            counted,
            span: first.span.clone(),
            stands,
        });
    }
    (pieces, spans)
}

/// The piece of a replaced section whose content is a drawing the page shows at `place`.
fn drawing(read: &Interpretation, span: Range<usize>, place: [f32; 4]) -> Option<Piece<'_>> {
    let text = usable(read.text.get(span.clone())?);
    let [left, low, right, high] = place;
    // The foot of the marks is the baseline, and a quarter of the em is under it.
    let under = low - (high - low) * RAISED / (1.0 - RAISED);
    let quad = [left, under, right, under, right, high, left, high];
    (!text.trim().is_empty() && is_on_the_page(&quad, read.display_list.page_size)).then_some(
        Piece {
            text,
            quad,
            assumed: None,
            counted: false,
            span,
            stands: Stands::Drawn,
        },
    )
}

/// Whether any of a box is on a page of `size`.
fn is_on_the_page(quad: &Quad, size: Size) -> bool {
    let sides = |along: usize| quad.iter().skip(along).step_by(2).copied();
    let within = |along: usize, most: f32| {
        sides(along).fold(f32::INFINITY, f32::min) < most
            && sides(along).fold(f32::NEG_INFINITY, f32::max) > 0.0
    };
    within(0, size.width) && within(1, size.height)
}

/// Turns the pieces of vertical writing to run down their column, and lays each drawing on the line
/// the page's `text` goes on from or to, and to the piece beside it where there is no break.
fn joined(text: &str, pieces: &mut [Piece<'_>]) {
    for at in 0..pieces.len() {
        let before = at.checked_sub(1).and_then(|before| pieces.get(before));
        let next = at.checked_add(1).and_then(|next| pieces.get(next));
        let Some(piece) = pieces.get(at) else { return };
        let before = before.filter(|before| before.span.end == piece.span.start);
        let follows = next.is_some_and(|next| next.span.start == piece.span.end);
        let quad = match piece.stands {
            Stands::Along => continue,
            Stands::Down { em } => down_the_page(
                piece.quad,
                em,
                next.filter(|next| follows && matches!(next.stands, Stands::Down { .. }))
                    .map(|next| next.quad),
            ),
            Stands::Drawn => {
                let along = |one: Option<&Piece<'_>>| {
                    one.filter(|one| one.stands == Stands::Along)
                        .map(|one| one.quad)
                };
                let after = if follows {
                    along(next).map(|quad| After { quad, within: None })
                } else {
                    along(next.filter(|next| is_an_initial(text, piece, next))).map(|quad| After {
                        quad,
                        within: Some(FARTHEST_INITIAL),
                    })
                };
                beside(piece.quad, along(before), after)
            }
        };
        if let Some(piece) = pieces.get_mut(at) {
            piece.quad = quad;
        }
    }
}

/// How far from its word a drawn initial stands at most, in ems of the word: half of one, as wide
/// as the widest space a justified line has.
const FARTHEST_INITIAL: f32 = 0.5;

/// Whether `drawn` is one letter and `next` goes on in small letters with nothing but a break
/// between them: the "letters in an illuminated manuscript" of ISO 32000-2 section 14.9.4's note.
///
/// The break is this reader's and not the file's. It is inferred from where the glyph before the
/// drawing stood, a drawing having no glyph, so after a heading there always is one.
fn is_an_initial(text: &str, drawn: &Piece<'_>, next: &Piece<'_>) -> bool {
    let mut letters = drawn.text.chars();
    let is_one_letter = letters.next().is_some_and(char::is_alphabetic) && letters.next().is_none();
    is_one_letter
        && next.text.starts_with(char::is_lowercase)
        && text
            .get(drawn.span.end..next.span.start)
            .is_some_and(|between| between.chars().all(char::is_whitespace))
}

/// The corners of a box: under its start, under its end, over its end and over its start.
fn corners(quad: Quad) -> [Point; 4] {
    [
        Point::new(quad[0], quad[1]),
        Point::new(quad[2], quad[3]),
        Point::new(quad[4], quad[5]),
        Point::new(quad[6], quad[7]),
    ]
}

/// The box of these corners.
fn boxed([a, b, c, d]: [Point; 4]) -> Quad {
    [a.x, a.y, b.x, b.y, c.x, c.y, d.x, d.y]
}

/// `from` moved by `by` times `along`.
fn moved(from: Point, along: Point, by: f32) -> Point {
    Point::new(from.x + along.x * by, from.y + along.y * by)
}

/// How far `to` is from `from` along the direction `along`, whose length is one.
fn along(from: Point, to: Point, along: Point) -> f32 {
    (to.x - from.x) * along.x + (to.y - from.y) * along.y
}

/// The direction from `from` to `to`, its length one, and the distance; `None` where they are one
/// point.
fn direction(from: Point, to: Point) -> Option<(Point, f32)> {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = x.hypot(y);
    (length > 0.0 && length.is_finite()).then(|| (Point::new(x / length, y / length), length))
}

/// The box of the glyphs of one piece of vertical writing, whose em is `em`, for text that runs down
/// the page: from the upper edge of the first to the lower one of the last, or to the `next` glyph
/// where that is further down in the same column, and an em to either side together, with what was
/// the glyphs' right side up.
fn down_the_page(quad: Quad, em: f32, next: Option<Quad>) -> Quad {
    let [low, low_end, high_end, high] = corners(quad);
    let Some((down, length)) = direction(high, low) else {
        return quad;
    };
    // A glyph as wide as nothing still has a side the next column is on.
    let right = direction(low, low_end).map_or(Point::new(-down.y, down.x), |(right, _)| right);
    let middle = |one: Point, other: Point| {
        Point::new(f32::midpoint(one.x, other.x), f32::midpoint(one.y, other.y))
    };
    let top = middle(high, high_end);
    let reach = next.map_or(length, |next| {
        let [_, _, next_end, next_high] = corners(next);
        let next_top = middle(next_high, next_end);
        let aside = along(top, next_top, right).abs();
        let below = along(top, next_top, down);
        // Past two ems it is a tabulation rather than spacing.
        if aside <= em * 0.5 && below > length && below <= em.mul_add(2.0, length) {
            below
        } else {
            length
        }
    });
    let start = moved(top, right, -em / 2.0);
    let end = moved(start, down, reach);
    boxed([start, end, moved(end, right, em), moved(start, right, em)])
}

/// The glyph a page's text goes on to from a drawing.
#[derive(Clone, Copy)]
struct After {
    /// Its box.
    quad: Quad,
    /// The most ems from the drawing to it for the drawing to reach it; `None` where the text has no
    /// break between them, and then it does however far that is.
    within: Option<f32>,
}

/// A line of text, as one glyph on it gives it.
#[derive(Clone, Copy)]
struct Line {
    /// The lower corner at the start of the glyph's box.
    from: Point,
    /// The direction the line runs in, of length one.
    ahead: Point,
    /// The direction up from it, of length one.
    up: Point,
    /// The height of the glyph's box.
    em: f32,
}

impl Line {
    /// The line of the glyph whose box is `quad`; `None` for a box of no height.
    fn of(quad: Quad) -> Option<Self> {
        let [low, low_end, _, high] = corners(quad);
        let (up, em) = direction(low, high)?;
        let ahead = direction(low, low_end).map_or(Point::new(up.y, -up.x), |(ahead, _)| ahead);
        Some(Self {
            from: low,
            ahead,
            up,
            em,
        })
    }

    /// From where to where `drawn` reaches along `direction`, from the line's own origin.
    fn extent(&self, drawn: &[Point; 4], direction: Point) -> (f32, f32) {
        let every = drawn.map(|corner| along(self.from, corner, direction));
        (
            every.into_iter().fold(f32::INFINITY, f32::min),
            every.into_iter().fold(f32::NEG_INFINITY, f32::max),
        )
    }

    /// How much of the line's height `drawn` covers; `None` where it lies above or below the line.
    fn covered(&self, drawn: &[Point; 4]) -> Option<f32> {
        let (foot, head) = self.extent(drawn, self.up);
        (foot <= self.em && head >= 0.0).then(|| head.min(self.em) - foot.max(0.0))
    }

    /// Whether `point` stands on the line.
    fn holds(&self, point: Point) -> bool {
        along(self.from, point, self.up).abs() <= self.em * 0.5
    }
}

/// The box of a drawing that stands for characters, with the glyph the page's text goes on from
/// without a break and the one it goes on to.
///
/// On the line of one of them, from the end of the one `before` to the start of the one after it,
/// where each is on that line. Of two lines that meet the drawing it is on the one it covers more
/// of: a letter three lines tall reaches a little into the line above its first. Where neither meets
/// it, the box is its own.
fn beside(quad: Quad, before: Option<Quad>, after: Option<After>) -> Quad {
    let drawn = corners(quad);
    let meets = |glyph: Option<Quad>| {
        let line = glyph.and_then(Line::of)?;
        Some((line, line.covered(&drawn)?))
    };
    let line = match (meets(before), meets(after.map(|after| after.quad))) {
        (Some((_, less)), Some((line, more))) if more > less => line,
        (Some((line, _)), _) | (None, Some((line, _))) => line,
        (None, None) => return quad,
    };
    let (mut start, mut end) = line.extent(&drawn, line.ahead);
    if let Some(before) = before.map(corners)
        && line.holds(before[0])
    {
        start = along(line.from, before[1], line.ahead);
    }
    if let Some(after) = after {
        let next = corners(after.quad)[0];
        let to = along(line.from, next, line.ahead);
        if line.holds(next) && after.within.is_none_or(|most| to - end <= most * line.em) {
            end = to;
        }
    }
    let low = moved(line.from, line.ahead, start);
    let low_end = moved(line.from, line.ahead, end.max(start));
    boxed([
        low,
        low_end,
        moved(low_end, line.up, line.em),
        moved(low, line.up, line.em),
    ])
}

/// `first` drawn out along its own baseline to the last of `alike` that stands on it.
fn over_one_line(first: Quad, alike: impl Iterator<Item = Quad>) -> Quad {
    let mut over = first;
    let (up, low) = (
        (first[6] - first[0], first[7] - first[1]),
        (first[0], first[1]),
    );
    let em = up.0.hypot(up.1);
    for one in alike {
        // How far the end of its box is from the first one's lower edge, across the baseline.
        let to = (one[2] - low.0, one[3] - low.1);
        let across = (to.0 * up.0 + to.1 * up.1).abs();
        if !(em > 0.0 && across <= em * em * 0.01) {
            break;
        }
        for (over, one) in over[2..6].iter_mut().zip(&one[2..6]) {
            *over = *one;
        }
    }
    over
}

/// `first`, a glyph of vertical writing, drawn out down its column to the last of `alike` that
/// stands in it, and the em of the glyphs: how tall the first is, whatever the box is.
fn down_one_column(first: Quad, alike: impl Iterator<Item = Quad>) -> (Quad, Stands) {
    let [foot, _, high_end, high] = corners(first);
    let em = direction(high, foot).map_or(0.0, |(_, em)| em);
    let mut over = first;
    if let Some((right, _)) = direction(high, high_end) {
        for one in alike {
            let [low, low_end, ..] = corners(one);
            if along(high, low, right).abs() > em * 0.5 {
                break;
            }
            over = boxed([low, low_end, high_end, high]);
        }
    }
    (over, Stands::Down { em })
}

/// The most units of UTF-16 one code may stand for: ISO 32000-2 section 9.10.3 has the destination
/// of a mapping no longer than 512 bytes, and this reader takes no longer one.
const MOST_OF_ONE_CODE: usize = 256;

/// `piece` in as many parts as its characters need codes, each over its part of the box.
///
/// A part ends after a space where one is near its end, so that no word is in two.
pub(super) fn in_codes<'a>(piece: &'a Piece<'_>) -> Vec<(&'a str, Quad)> {
    if piece.text.encode_utf16().count() <= MOST_OF_ONE_CODE {
        return vec![(&piece.text, piece.quad)];
    }
    let mut parts: Vec<&'a str> = Vec::new();
    let mut left = &*piece.text;
    while !left.is_empty() {
        let mut units = 0_usize;
        let mut fits = left.len();
        let mut after_a_space = None;
        for (at, character) in left.char_indices() {
            units = units.saturating_add(character.len_utf16());
            if units > MOST_OF_ONE_CODE {
                fits = after_a_space.unwrap_or(at);
                break;
            }
            if character.is_whitespace() {
                after_a_space = at.checked_add(character.len_utf8());
            }
        }
        let (part, rest) = left.split_at(fits);
        parts.push(part);
        left = rest;
    }
    let [low, low_end, high_end, high] = corners(piece.quad);
    let whole = parts.len();
    #[expect(
        clippy::cast_precision_loss,
        reason = "a share of a box, of a page's text at most"
    )]
    let share = |part: usize| part as f32 / whole as f32;
    let between = |from: Point, to: Point, share: f32| {
        Point::new(
            from.x + (to.x - from.x) * share,
            from.y + (to.y - from.y) * share,
        )
    };
    parts
        .into_iter()
        .enumerate()
        .map(|(at, part)| {
            let (from, to) = (share(at), share(at.saturating_add(1)));
            let quad = boxed([
                between(low, low_end, from),
                between(low, low_end, to),
                between(high, high_end, to),
                between(high, high_end, from),
            ]);
            (part, quad)
        })
        .collect()
}

#[cfg(test)]
#[path = "pieces_tests.rs"]
mod tests;
