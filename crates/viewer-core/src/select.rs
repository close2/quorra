//! Turning points into text positions, and text positions back into shapes.
//!
//! Selection is not in ISO 32000-2. The standard says where a glyph is drawn and what character
//! it stands for; what a person means by dragging across a page is a question about a user
//! interface, and everything here is therefore a *choice*. Each one is written down.
//!
//! What it is built on is not a choice: `Interpretation::text_layer` is one entry per character
//! code with the range of the readback it produced and the quadrilateral it occupies, both
//! derived from §9.4.4's text rendering matrix and Table 120's font metrics (ADR 0118).

use std::collections::BTreeSet;
use std::ops::Range;

use crate::intervals::Intervals;
use pdf_font::shaping;
use pdf_model::content::{Placed, Presence};

/// Whether a pointer, a highlight, a copy, a search or a screen reader's caret may reach this code.
///
/// Only codes ISO 32000-2 §8.11 left on the page. A hidden code is still in the text layer, because
/// a redaction must reach it (ADR 5557), and what a window offers a pointer is this module's choice:
/// what the screen does not show, a drag does not select (ADR 7125). Rendering mode 3's invisible
/// text is shown content and stays reachable.
pub(crate) fn reachable(entry: &Placed) -> bool {
    entry.presence == Presence::Shown
}

/// The text position a point selects.
///
/// The nearest character code, and then its near edge: a point in the left half of a glyph means
/// the position *before* it and one in the right half means *after*. That is what makes a drag
/// across a word select the whole word rather than all but its last letter, and it is what every
/// text interface does.
///
/// `None` for a page with no text at all. A point that is nowhere near any glyph still answers —
/// dragging below the last line selects to the end of it, which is what a person dragging off the
/// bottom of a paragraph means.
pub(crate) fn position_at(placed: &[Placed], point: (f32, f32)) -> Option<usize> {
    let mut best: Option<(f32, usize)> = None;
    for entry in placed.iter().filter(|entry| reachable(entry)) {
        let distance = distance_to(entry, point);
        if best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, position_in(entry, point)));
        }
    }
    best.map(|(_, position)| position)
}

/// Whether a point is inside the box of any glyph.
///
/// Inside rather than nearest, which is the difference from [`position_at`]: a drag that began
/// on text may wander off it and still means the nearest position, but a pointer is *over* text
/// only where a glyph is. The box is [`distance_to`]'s bounding rectangle, so the space between
/// two words of a line is not text while the space inside a word is, which is where a text
/// cursor is wanted. A choice, like everything in this module: ISO 32000-2 says where a glyph is
/// drawn and nothing about a pointer. ADR 2856.
pub(crate) fn over_text(placed: &[Placed], point: (f32, f32)) -> bool {
    placed
        .iter()
        .any(|entry| reachable(entry) && distance_to(entry, point) <= 0.0)
}

/// Which end of this glyph the point is nearer, as a byte offset into the readback.
///
/// Measured along the glyph's own advance rather than along x, so that rotated and mirrored text
/// behave the same way: the point is projected onto the baseline vector, and the halfway mark
/// along it is what decides.
fn position_in(entry: &Placed, point: (f32, f32)) -> usize {
    let (ox, oy) = (entry.quad[0], entry.quad[1]);
    let (dx, dy) = (entry.quad[2] - ox, entry.quad[3] - oy);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return entry.span.start;
    }
    let along = ((point.0 - ox) * dx + (point.1 - oy) * dy) / length;
    if along * 2.0 > length {
        entry.span.end
    } else {
        entry.span.start
    }
}

/// How far a point is from a glyph's box, zero inside it.
///
/// The box is a quadrilateral and this measures against its *bounding* rectangle, which is the
/// same thing for every unrotated page and a slight over-reach for a rotated one. A point is
/// being matched to the nearest glyph, so the over-reach costs nothing a person can see.
fn distance_to(entry: &Placed, point: (f32, f32)) -> f32 {
    let quad = entry.quad;
    let (mut min_x, mut min_y) = (quad[0], quad[1]);
    let (mut max_x, mut max_y) = (quad[0], quad[1]);
    for corner in [(quad[2], quad[3]), (quad[4], quad[5]), (quad[6], quad[7])] {
        min_x = min_x.min(corner.0);
        min_y = min_y.min(corner.1);
        max_x = max_x.max(corner.0);
        max_y = max_y.max(corner.1);
    }
    let dx = (min_x - point.0).max(0.0).max(point.0 - max_x);
    let dy = (min_y - point.1).max(0.0).max(point.1 - max_y);
    dx.hypot(dy)
}

/// The shapes covering a range of the readback, merged along each line.
///
/// One quadrilateral per *run* rather than per glyph, and the merge is the reason: a highlight
/// drawn as three hundred abutting rectangles under one alpha shows a seam at every edge, and a
/// host would have to do the merge itself to avoid it. Two glyphs join when their boxes share
/// both baseline corners' y — which is what "on the same line, at the same size" means — and the
/// second begins no further along than the first ends.
pub(crate) fn quads_for(placed: &[Placed], range: (usize, usize)) -> Vec<[f32; 8]> {
    merged(placed.iter(), range)
}

/// [`quads_for`] over the codes a caller has already found, in the order the page drew them.
fn merged<'p>(entries: impl Iterator<Item = &'p Placed>, range: (usize, usize)) -> Vec<[f32; 8]> {
    let (from, to) = (range.0.min(range.1), range.0.max(range.1));
    let mut runs: Vec<[f32; 8]> = Vec::new();
    for entry in entries.filter(|entry| reachable(entry) && is_asked_for(entry, (from, to))) {
        match runs.last_mut() {
            Some(last) if joins(*last, entry.quad) => {
                last[2] = entry.quad[2];
                last[3] = entry.quad[3];
                last[4] = entry.quad[4];
                last[5] = entry.quad[5];
            }
            _ => runs.push(entry.quad),
        }
    }
    runs
}

/// Whether a code is one of those a range of the readback covers.
///
/// A code whose readback is entirely outside it is not. A code that reads back as *nothing* — a glyph no
/// `/ToUnicode`, glyph name or `cmap` could name — has an empty span, and it is one when the range runs
/// across its position: it is ink a person dragged over, and leaving a hole in the highlight where it
/// sits would be saying something false about what is selected.
pub(crate) fn is_asked_for(entry: &Placed, range: (usize, usize)) -> bool {
    let (from, to) = (range.0.min(range.1), range.0.max(range.1));
    let overlaps = entry.span.start < to && entry.span.end > from;
    let unnameable = entry.span.is_empty() && entry.span.start > from && entry.span.start < to;
    overlaps || unnameable
}

/// A page's character codes, found by the text each reads back as.
///
/// **What it buys**: a page's tree asks for the codes of every content item of every element, and
/// reading the text layer through for each answer cost the page's codes times its items
/// (ADR 9760). **What it costs** is the index, built once a tree and dropped with it; a drag,
/// which asks about one range, still reads the layer through.
#[derive(Debug)]
pub(crate) struct Glyphs<'p> {
    placed: &'p [Placed],
    at: Intervals,
}

impl<'p> Glyphs<'p> {
    /// The index of one page's text layer.
    pub(crate) fn of(placed: &'p [Placed]) -> Self {
        Self {
            placed,
            at: Intervals::of(placed.iter().map(|entry| &entry.span)),
        }
    }

    /// The codes whose text shares a byte with `range`, and those of no text strictly inside it, by
    /// their places in the text layer: the order the page drew them in.
    fn touching(&self, range: (usize, usize)) -> Vec<usize> {
        self.at
            .touching(&(range.0.min(range.1)..range.0.max(range.1)))
    }

    /// [`quads_for`]'s answer.
    pub(crate) fn quads(&self, range: (usize, usize)) -> Vec<[f32; 8]> {
        merged(
            self.touching(range)
                .into_iter()
                .filter_map(|at| self.placed.get(at)),
            range,
        )
    }

    /// The text of `ranges`, **unmerged** and broken into the lines it was drawn on.
    ///
    /// [`quads_for`]'s population, kept one entry per character code instead of one per run, and
    /// grouped by [`continues`] rather than merged by [`joins`]. A highlight wants the merged
    /// shapes; a caret wants the opposite — where each character begins, how wide it is, where one
    /// line ends — which is what AT-SPI's `org.a11y.atspi.Text` and every other platform's text
    /// interface ask for, and what §14.8.2.5's logical order is worth reading in the first place.
    ///
    /// **A code that reads back as nothing is left out**, which is where this and [`quads_for`]
    /// deliberately differ. There it is ink a person dragged across and a hole in the highlight
    /// would be a lie; here it would be a character of zero bytes, and a caret cannot stand on one
    /// — a platform's arrays are indexed by character and a zero-length entry is a position that
    /// can be reached and never left. The glyph is still drawn and is still in the selection; what
    /// it is not is somewhere the caret can be.
    ///
    /// **A code ISO 32000-2 §8.11 hid is left out too**, as [`reachable`] leaves it out of a drag:
    /// a screen reader's caret and the tree's lines read what the screen shows, which §8.11.3.1
    /// permits and §14.9.4's "what a person would see when viewing the content" points to
    /// (ADR 7149).
    ///
    /// Each entry is the code's range of the readback and its quadrilateral in the display list's
    /// own space. **The ranges are read in the order the caller gives them**, which for an element
    /// is the order its `/K` names its content items in: §14.8.2.5.1 defines logical content order
    /// "by a depth-first traversal of the document's logical structure" and not by the page
    /// (ADR 9764). Inside one range the codes are in the order the page drew them, which that
    /// clause makes the logical one — "\[c]ontent within a single marked-content sequence … shall be
    /// in logical content order for that item of content" — so nothing here sorts by position. A
    /// code two ranges share is read once, where the first of them stands.
    ///
    /// **All of the caller's ranges at once, rather than one call each**, and that is not an
    /// optimisation. A structure element's own content items are one range per §14.7.5.2 sequence,
    /// and a producer that opened a new sequence in the middle of a line — which is what a `Span`
    /// inside a paragraph is — would otherwise have that line broken at the sequence boundary, into
    /// as many lines as it has pieces. What decides a line is where the glyphs landed, and that is
    /// a question about the whole element.
    pub(crate) fn lines(&self, ranges: &[(usize, usize)]) -> Vec<Vec<(Range<usize>, [f32; 8])>> {
        let mut lines: Vec<Vec<(Range<usize>, [f32; 8])>> = Vec::new();
        let mut last: Option<&Placed> = None;
        let mut taken = None;
        let mut read = BTreeSet::new();
        let mut asked: Option<(usize, usize)> = None;
        for range in ranges {
            // The codes of one replacement all state its whole range, so a caller naming its codes
            // one by one names that range once for each of them.
            if asked.replace(*range) == Some(*range) {
                continue;
            }
            for at in self.touching(*range) {
                let Some(entry) = self.placed.get(at) else {
                    continue;
                };
                if entry.span.is_empty() || !reachable(entry) || !read.insert(at) {
                    continue;
                }
                match (last, lines.last_mut()) {
                    (Some(previous), Some(line)) if continues(previous, entry, &mut taken) => {
                        line.push((entry.span.clone(), entry.quad));
                    }
                    _ => {
                        lines.push(vec![(entry.span.clone(), entry.quad)]);
                        taken = None;
                    }
                }
                last = Some(entry);
            }
        }
        lines
    }
}

/// Which way along its own page a line of text runs, in the terms of its first glyph's box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Course {
    /// Each glyph past the end of the one before: left to right, whichever way the line is turned.
    Onward,
    /// Each glyph before the start of the one before: right-to-left text in reading order.
    Back,
}

/// A glyph's box measured along its own baseline and square to it.
struct Frame {
    /// The unit vector the glyph advances along.
    along: (f32, f32),
    /// The unit vector its ascent is on the side of, square to [`Self::along`].
    up: (f32, f32),
    /// The box's height, along [`Self::up`].
    height: f32,
}

impl Frame {
    /// The frame of one box.
    ///
    /// The baseline decides, and not the side the box stands up along: a slant puts the ascent
    /// off to one side and leaves the baseline where it was. A box of no width has only its side
    /// to say, and one of neither is read as upright.
    fn of(quad: [f32; 8]) -> Self {
        let unit = |(x, y): (f32, f32)| {
            let length = x.hypot(y);
            (length > f32::EPSILON).then(|| (x / length, y / length))
        };
        let base = (quad[2] - quad[0], quad[3] - quad[1]);
        let side = (quad[6] - quad[0], quad[7] - quad[1]);
        let along = unit(base)
            .or_else(|| unit(side).map(|(x, y)| (y, -x)))
            // not a repair: this reader's own measure of a box with no extent, not a file's value.
            .unwrap_or((1.0, 0.0));
        let square = (-along.1, along.0);
        let height = side.0 * square.0 + side.1 * square.1;
        let up = if height < 0.0 {
            (-square.0, -square.1)
        } else {
            square
        };
        Self {
            along,
            up,
            height: height.abs().max(f32::EPSILON),
        }
    }

    /// Where a box begins and ends along the baseline.
    fn across(&self, quad: [f32; 8]) -> (f32, f32) {
        let at = |x: f32, y: f32| x * self.along.0 + y * self.along.1;
        let (start, end) = (at(quad[0], quad[1]), at(quad[2], quad[3]));
        (start.min(end), start.max(end))
    }

    /// Where a glyph's baseline is, square to this one's ([`Placed::baseline`]).
    fn baseline(&self, glyph: &Placed) -> f32 {
        let (quad, share) = (glyph.quad, glyph.baseline);
        let at = |x: f32, y: f32| x * self.up.0 + y * self.up.1;
        let foot = at(quad[0], quad[1]);
        foot + share * (at(quad[6], quad[7]) - foot)
    }
}

/// What share of the larger box's height a box is at most, to be set smaller than it: letters of
/// one size stand on one baseline or on two lines, and only a smaller one is a raised or lowered
/// mark. A choice, as two fonts of one size differ in reach by about a tenth (ADR 11418).
const SET_SMALLER: f32 = 0.9;

/// Whether a glyph continues the *line* the one before it is on, and which way that line runs.
///
/// [`joins`]'s question with the tolerances a **line** needs rather than the ones a highlight
/// needs, and the difference was measured rather than assumed. Under `joins`, ISO 32000-2's cover
/// answers `In`, `terna`, `tiona`, `l `, `Sta`, `nda`, `rd ` where the page says *International
/// Standard*: its display face is tracked, so glyph boxes overlap their neighbours by a fraction
/// of an em, and `joins` ends a run at the first overlap over a hundredth of a unit. A highlight
/// does not care — the two rectangles abut and a person sees one band — and a caret does: those
/// are seven lines to move through where a person sees one.
///
/// So the conditions are stated against the glyph's own height, which is the only length
/// available that scales with the text, and **along the glyph's own baseline**, because a line
/// turned on the page is one line (ADR 9764):
///
/// - **the same baseline** within a twentieth of the height, rather than exactly. The baseline and
///   not the foot of the box: the foot is as far down as the font reaches, so a word in another
///   font or another size stands on the line with its foot off it (ADR 11418).
/// - **or a mark raised or lowered beside it**: one of the two set smaller ([`SET_SMALLER`]), no
///   further off the baseline than half the larger one's height, and not over it. A footnote's
///   number, an exponent and an index are read where they stand. Half is the measure the readback's
///   own line break takes for such a mark (ADR 9482), and what stands over a letter, a limit or
///   the line above, is not beside it.
/// - **no further apart than one height, and no further overlapped than half of one.** A gap of a
///   height is the widest inter-word space that is still a space; an overlap of half a glyph is
///   more than tracking and more than kerning, and is text drawn over text.
///
/// **Which side the gap is measured on is the line's own course**, which `taken` carries: the
/// first step that leaves the glyph before it decides it, and the rest of the line keeps to it —
/// except that a right-to-left line may step onward too, because the numbers in it are written
/// left to right. A mark placed over its letter leaves nothing and decides nothing.
///
/// **Vertical writing runs down the page** ([`Placed::vertical`], §9.7.4.3), so there the glyphs
/// are centred on one another and each stands below the one before. How far below is measured from
/// baseline to baseline and not between the boxes: a glyph's box is as high as its font's ascent and
/// descent, the step is what the font's vertical metrics state, and neither is the other's.
///
/// It is deliberately not [`joins`] with looser numbers: a selection's merge is a statement about
/// what a person dragged over, and this is a statement about where a caret may stop. Changing the
/// first to suit the second would move a feature nobody was measuring.
fn continues(previous: &Placed, entry: &Placed, taken: &mut Option<Course>) -> bool {
    let frame = Frame::of(previous.quad);
    let height = frame.height;
    let (start, end) = frame.across(previous.quad);
    let (next_start, next_end) = frame.across(entry.quad);
    let centre = f32::midpoint(next_start, next_end);
    let below = frame.baseline(previous) - frame.baseline(entry);
    if previous.vertical && entry.vertical {
        let centred = (centre - f32::midpoint(start, end)).abs() <= height / 4.0;
        return centred && below > height / 20.0 && below < height * 2.0;
    }
    let over = (start..=end).contains(&centre);
    if below.abs() > height / 20.0 {
        let other = Frame::of(entry.quad).height;
        let (small, large) = (height.min(other), height.max(other));
        if over || small > large * SET_SMALLER || below.abs() > large / 2.0 {
            return false;
        }
    }
    let near = |gap: f32| gap > -height / 2.0 && gap < height;
    let (onward, back) = (next_start - end, start - next_end);
    match *taken {
        Some(Course::Onward) => near(onward),
        Some(Course::Back) => near(back) || near(onward),
        None => {
            if near(onward) && (over || onward.abs() <= back.abs()) {
                *taken = (!over).then_some(Course::Onward);
                true
            } else if near(back) && !over {
                *taken = Some(Course::Back);
                true
            } else {
                false
            }
        }
    }
}

/// Whether a glyph's box continues the run that ends with `run`.
fn joins(run: [f32; 8], quad: [f32; 8]) -> bool {
    let same_line = (run[1] - quad[1]).abs() < 0.01 && (run[7] - quad[7]).abs() < 0.01;
    // No further along than the run already reaches, plus the width of one space: a run that
    // skips a gap is one a person dragged across, and breaking it there would leave the space
    // between two words unhighlighted.
    let gap = quad[0] - run[2];
    let line = (run[7] - run[1]).abs();
    same_line && gap >= -0.01 && gap < line
}

/// A copy of a selection in §14.8.2.5's logical content order: the structure's pieces of the
/// readback, joined by what the structure says lies between them.
///
/// The pieces are `pdf_model::structure::Tree::logical_range`'s, which has already left out what
/// the producer declared an artifact, and which keeps a `Private` element's content with no
/// boundary inside it, because a copy is not the export ISO 32000-1 Table 333 withholds that
/// element from (ADR 2042). What stands for each boundary is this function's choice and is written
/// down here, because no clause states what a clipboard holds (ADR 1948):
///
/// - **a block's end is one line break**, which is what §14.8.3.3's stacking of block-level
///   elements "in block-progression order" looks like as plain text;
/// - **a table cell's end is a tab**, and the row's end a line break, which is the form every
///   spreadsheet and word processor pastes as a table;
/// - **inside a block, the readback's own separators stand**, so a `Span` or an `/ActualText`
///   divides no word the page's spacing did not divide.
///
/// Whitespace either side of a boundary is the readback's separator for a neighbour the logical
/// order no longer puts there — inferred from where the glyphs landed in the order they were
/// drawn — so it gives way to the boundary's own, and the copy neither starts nor ends on it.
///
/// A word a line division split is rejoined by [`rejoined`], within a piece and across two a
/// boundary does not divide; a block's or a cell's end stands, because the structure stated it.
pub(crate) fn logical_copy(text: &str, pieces: &[pdf_model::structure::LogicalPiece]) -> String {
    use pdf_model::structure::Boundary;

    let mut out = String::new();
    for piece in pieces {
        let rejoined_piece = rejoined(text.get(piece.range.clone()).unwrap_or_default());
        let mut own: &str = &rejoined_piece;
        let between = match piece.after {
            _ if out.is_empty() => None,
            Boundary::Flow => None,
            Boundary::Cell => Some('\t'),
            Boundary::Block => Some('\n'),
        };
        if out.is_empty() || between.is_some() || out.ends_with(SOFT_HYPHEN) {
            own = own.trim_start();
        }
        if let Some(between) = between {
            out.truncate(out.trim_end().len());
            out.push(between);
        }
        out.push_str(own);
    }
    out.truncate(out.trim_end().len());
    out
}

/// The longest a title taken from the page is, in characters: a page that is one paragraph has no line
/// that is its title.
const LONGEST_TITLE: usize = 200;

/// The line of a page's `text` set in the largest letters, with those that go on with it in the same
/// size, on one line: `None` where the page shows no letters, or where what is largest is longer than a
/// title is.
pub(crate) fn largest_line(text: &str, placed: &[Placed]) -> Option<String> {
    // A letter's height is the side of its box that goes up it, so that turned text is measured too.
    let height = |quad: &[f32; 8]| (quad[6] - quad[0]).hypot(quad[7] - quad[1]);
    let mut lines: Vec<(f32, String)> = Vec::new();
    let mut start: usize = 0;
    for line in text.split_inclusive('\n') {
        let range = start..start.saturating_add(line.len());
        start = range.end;
        let words = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !words.chars().any(char::is_alphabetic) {
            continue;
        }
        let size = placed
            .iter()
            .filter(|glyph| range.contains(&glyph.span.start) && !glyph.span.is_empty())
            .map(|glyph| height(&glyph.quad))
            .fold(0.0, f32::max);
        lines.push((size, words));
    }
    let largest = lines.iter().map(|(size, _)| *size).fold(0.0, f32::max);
    // Within a twentieth is the same size: two lines of one title may be scaled apart by a rounding.
    let title = lines
        .iter()
        .skip_while(|(size, _)| *size < largest * 0.95)
        .take_while(|(size, _)| *size >= largest * 0.95)
        .map(|(_, words)| words.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    (largest > 0.0 && title.chars().count() <= LONGEST_TITLE).then_some(title)
}

/// A copy's text with §14.8.2.3's incidental divisions undone: the whitespace after each soft
/// hyphen taken out, and the soft hyphen kept.
///
/// > In tagged PDF, the visible hyphen that is introduced through the incidental division of a
/// > word at the end of a line but which would not be present otherwise, may be represented as a
/// > soft hyphen , mapped to the Unicode value U+00AD
///
/// The clause says what the character marks and nothing about what a processor does with it, so
/// this is a choice (ADR 1971), and it is the one [`find`] already makes: the break after the
/// character is the division, not the text, so the copy and the search see one word. **The
/// character itself is kept**, because it is what §9.10.2's mapping produced and the Unicode
/// Standard says what it means wherever it is pasted: U+00AD is a format character (`Cf` in
/// `UnicodeData.txt`) and a line-break opportunity (`BA` in UAX #14), shown as a hyphen only where a
/// line does break there. So the pasted word reads whole, and a program that reflows it may divide
/// it again at the place the producer marked. NOTE 1's hard hyphen U+002D is untouched.
pub(crate) fn rejoined(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains(SOFT_HYPHEN) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut after_soft_hyphen = false;
    for character in text.chars() {
        if after_soft_hyphen && character.is_whitespace() {
            continue;
        }
        after_soft_hyphen = character == SOFT_HYPHEN;
        out.push(character);
    }
    std::borrow::Cow::Owned(out)
}

/// `text` with each Latin ligature of Unicode's Alphabetic Presentation Forms, U+FB00 to U+FB06,
/// spelled as the letters `UnicodeData.txt` decomposes it to: what a copy pastes.
///
/// §9.10.2 hands a `/ToUnicode` that names `ﬁ` through as stated, and the readback keeps it. A
/// person pasting the word means the word, and another program's search or spelling check does
/// not read U+FB01 as `fi`; [`find`] already compares it as those letters, so the copy spells it
/// as the search reads it. A choice, since the standard says nothing of what a copy holds
/// (ADR 9485). The Arabic and Hebrew presentation forms are left alone: a copy of them keeps the
/// shapes the page drew, which those scripts' own shaping would choose again.
pub(crate) fn ligatures_spelled(text: &str) -> std::borrow::Cow<'_, str> {
    let latin = |character: char| matches!(character, '\u{fb00}'..='\u{fb06}');
    if !text.chars().any(latin) {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match shaping::fold(character).filter(|_| latin(character)) {
            Some(letters) => out.extend(letters),
            None => out.push(character),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Where a string occurs in the page's readback, as ranges of it.
///
/// **Case-insensitively, and with presentation forms read as their letters.** A person searching
/// for "the" means "The" as well, which every search interface in existence agrees about.
/// `char::to_lowercase` is Unicode's own simple mapping and is what "the same letter" means here.
/// A presentation form — an Arabic letter's initial, medial, final or isolated form, a lam-alef
/// or Latin `ﬁ` ligature — is compared as the characters `UnicodeData.txt` decomposes it to
/// ([`pdf_font::shaping::fold`]), because §9.10.2 hands a `/ToUnicode` that names the forms
/// through as stated and nobody types them (ADR 1465). Every character is compared as its
/// canonical decomposition ([`pdf_font::shaping::decompose`]), so `é` and `e` with U+0301 are the
/// one text the Unicode Standard says they are.
///
/// **A mark the needle leaves off is not asked for; a mark it states is**, which is the fifth
/// judgement and one rule for every script: "كتب" finds "كَتَبَ", "שלום" finds "שָׁלוֹם" and "cafe"
/// finds "café", while "كَتَبَ" does not find "كتب" and "café" does not find "cafe". A mark is a
/// nonspacing mark with a canonical combining class ([`pdf_font::shaping::mark_class`]); harakat
/// and points are what a writer of Arabic and Hebrew leaves off, and a search that required them
/// would find nothing a person types. Beyond that — the Unicode collation algorithm's tailorings,
/// a language's own equivalences — is a decision about a language rather than about a page, and
/// the readback is what §9.10.2's methods produced rather than normalised text (ADR 1477).
///
/// **A right-to-left word is looked for in the order the page stored it**, which is the fourth
/// judgement and the subject of [`Order`] and [`spellings`]: the needle is typed in reading order,
/// and a page that shows Arabic with show strings "whose character codes are given in reverse
/// order" (§14.8.2.5.3 NOTE 1) stored the word in display order. So the needle is also spelled
/// as Unicode Standard Annex #9 displays it, and each spelling is admitted only over the runs the
/// glyphs' positions say were stored that way.
///
/// Overlapping matches are not reported: after a match the scan continues past it, so "aa" in
/// "aaa" is one match rather than two. That is what a person pressing *next* expects.
///
/// **A space in the needle matches whatever separated the words on the page**, which is the
/// second judgement and the one with a derivation rather than a convention behind it. A word
/// break reaches the readback by one of two quite different routes, and only one of them is in
/// the file: §9.3.3's single-byte code 32, which the clause names "the ASCII SPACE character
/// (20h)" and which `content.rs`'s `Font::text` reads as one; or `separate_text`'s *inference*
/// from where §9.4.4's text rendering matrix put the next glyph — "\[a] content stream has no
/// notion of words or lines; it has positions". A line break is always the second. So a phrase
/// matched against a literal `' '` would sometimes be matched against this crate's own inference,
/// and "transparency group" broken across a line would not be found on a page that plainly says
/// it. One or more whitespace characters therefore satisfy one or more spaces in the needle. A single word is unaffected, which is why the case-folding test
/// below still reads the same.
///
/// **A word inside another is found unless [`Matching::whole_words`] asks otherwise**: "the" finds the
/// one inside "theme". A content stream records no words, so where two are apart is this tree's own
/// inference wherever the page wrote no space, and a person who asks for whole words gets that
/// inference ([`alone`], ADR 11479).
///
/// The ranges index [`pdf_model::Interpretation::text`], so [`quads_for`] turns each into the
/// shapes to draw over it — which is why search cost nothing beyond this function.
pub(crate) fn find(
    text: &str,
    needle: &str,
    matching: Matching,
    order: &Order,
) -> Vec<(usize, usize)> {
    // Folded once, and the *byte offsets* of the folded text are not the original's: one
    // character may lower or decompose to several, and a naive search over a folded string would
    // report ranges that do not exist in the readback. So the scan walks the original's character
    // boundaries and compares from each.
    let mut out = Vec::new();
    let mut scratch = Scratch::default();
    for spelling in spellings(needle, matching) {
        let mut from = 0;
        while from < text.len() {
            let Some(rest) = text.get(from..) else {
                // Not a character boundary: step to the next one.
                from = from.saturating_add(1);
                continue;
            };
            // A match begins on a character the page shows; the cursor skips the hidden ones
            // inside it (ADR 7125).
            if order.hidden.hides(from) {
                from = from.saturating_add(rest.chars().next().map_or(1, char::len_utf8));
                continue;
            }
            let found = matches_at(rest, from, &spelling, order, &mut scratch).filter(|length| {
                let range = from..from.saturating_add(*length);
                spelling.admitted(text, range.clone(), order)
                    && (!matching.whole_words || alone(text, range, order))
            });
            match found {
                Some(length) => {
                    out.push((from, from.saturating_add(length)));
                    from = from.saturating_add(length.max(1));
                }
                None => from = from.saturating_add(rest.chars().next().map_or(1, char::len_utf8)),
            }
        }
    }
    // Two spellings may find the same characters — a word of one letter reads the same both ways
    // — and a person pressing *next* expects each place once. Earliest first, and of two that
    // start together the longer.
    out.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut kept: Vec<(usize, usize)> = Vec::with_capacity(out.len());
    for found in out {
        if kept.last().is_none_or(|last| found.0 >= last.1) {
            kept.push(found);
        }
    }
    kept
}

/// How strictly a search reads its words ([`crate::Viewer::match_as`], ADR 11479). Both are off until a
/// person asks: a search then finds the words in any capitals and inside longer words too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Matching {
    /// Only where the words are not part of longer ones.
    pub whole_words: bool,
    /// Only in the capitals and small letters that were typed.
    pub same_capitals: bool,
}

/// Whether what stands at `range` is no part of a longer word: neither the character before it and its
/// own first, nor its own last and the one after it, belong to one word.
///
/// ISO 32000-2 §14.8.2.6.2 leaves what a word is to each reader, "defined by script and context", so this
/// is a choice (ADR 11479). Letters, digits, marks and the low line make a word, and everything else ends
/// one: an apostrophe and a hyphen too, so that Miller is found in Miller's and eau in l'eau. What §8.11
/// hid is not there, and a word divided at a line's end is one word, as it is for [`find`]. The scripts
/// written without spaces between words ([`is_written_unspaced`]) say nowhere where a word ends, so in
/// them every find counts.
fn alone(text: &str, range: Range<usize>, order: &Order) -> bool {
    let shown = |from: usize, to: usize| {
        text.get(from..to)
            .unwrap_or_default()
            .char_indices()
            .filter(move |(at, _)| !order.hidden.hides(from.saturating_add(*at)))
            .map(|(_, character)| character)
    };
    let own = || shown(range.start, range.end);
    let (Some(mut first), Some(last)) = (own().next(), own().next_back()) else {
        return true;
    };
    // The second half of a divided word is found together with its division.
    if first == SOFT_HYPHEN
        && let Some(letter) = own().find(|own| *own != SOFT_HYPHEN && !own.is_whitespace())
    {
        first = letter;
    }
    !one_word(
        before(shown(0, range.start), first, order.tagged),
        Some(first),
    ) && !one_word(
        Some(last),
        after(shown(range.end, text.len()), last, order.tagged),
    )
}

/// The last of `characters`, or the one before the division of a word that ends there and goes on with
/// `first`: a soft hyphen (§14.8.2.3), or a hard one on a page that is not tagged, with a line's end.
fn before(
    mut characters: impl DoubleEndedIterator<Item = char>,
    first: char,
    tagged: bool,
) -> Option<char> {
    let mut last = characters.next_back()?;
    let mut line_break = false;
    let was = last;
    while last.is_whitespace() {
        line_break |= last == '\n';
        let Some(earlier) = characters.next_back() else {
            return Some(was);
        };
        last = earlier;
    }
    match last {
        SOFT_HYPHEN => characters.next_back(),
        HARD_HYPHEN if !tagged && line_break && first.is_lowercase() => characters.next_back(),
        _ => Some(was),
    }
}

/// The first of `characters`, or the one a word divided there goes on with: [`before`] the other way.
fn after(mut characters: impl Iterator<Item = char>, last: char, tagged: bool) -> Option<char> {
    let first = characters.next()?;
    if first != SOFT_HYPHEN && (first != HARD_HYPHEN || tagged || !last.is_alphabetic()) {
        return Some(first);
    }
    let mut line_break = false;
    let next = characters.find(|character| {
        line_break |= *character == '\n';
        !character.is_whitespace()
    });
    if first == SOFT_HYPHEN || (line_break && next.is_some_and(char::is_lowercase)) {
        next
    } else {
        Some(first)
    }
}

/// Whether two characters side by side are of one word.
fn one_word(left: Option<char>, right: Option<char>) -> bool {
    let of_a_word = |character: Option<char>| {
        character.is_some_and(|character| {
            (character.is_alphanumeric()
                || character == '_'
                || shaping::mark_class(character).is_some())
                && !is_written_unspaced(character)
        })
    };
    of_a_word(left) && of_a_word(right)
}

/// Whether a character is of a script that sets no space between its words: Han, Hiragana, Katakana,
/// Thai, Lao, Myanmar and Khmer, by the blocks of the Unicode Standard.
const fn is_written_unspaced(character: char) -> bool {
    matches!(character,
        '\u{0e00}'..='\u{0eff}'
        | '\u{1000}'..='\u{109f}'
        | '\u{1780}'..='\u{17ff}'
        | '\u{3040}'..='\u{30ff}'
        | '\u{31f0}'..='\u{31ff}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}'
        | '\u{ff66}'..='\u{ff9f}'
        | '\u{20000}'..='\u{3ffff}')
}

/// `find` over a readback with no glyph positions: every right-to-left run admits either stored
/// order, as a run the positions could not decide does.
///
/// The seam the `find` fuzz target reads (ADR 1495). The text is a page's readback, which is the
/// document's to state, so the folding, decomposition and mark ordering `find` compares by run
/// over whatever a producer's `/ToUnicode` maps to; the ranges this answers index that text.
#[must_use]
pub fn find_in_text(text: &str, needle: &str, matching: Matching) -> Vec<(usize, usize)> {
    find(text, needle, matching, &Order::of(text, &[], false))
}

/// One order of a needle's characters, and which stored orders it may be matched against.
#[derive(Debug, PartialEq, Eq)]
struct Spelling {
    /// The needle, folded, and lowered where its capitals are not asked for, in this order.
    characters: Vec<char>,
    /// Whether the page's capitals must be the needle's.
    capitals: bool,
    /// Whether a right-to-left run the page stored in reading order may hold it.
    reading: bool,
    /// Whether a run the page stored in display order, left to right, may hold it.
    display: bool,
}

impl Spelling {
    /// Whether a match of this spelling over `range` sits where the page stored its order.
    ///
    /// Only the right-to-left characters are asked: a digit or a Latin word inside an Arabic line
    /// is stored left to right in both orders, which is Unicode Standard Annex #9's rule L2 and
    /// why the display spelling leaves them as they were typed. A run the positions could not
    /// decide — one glyph, or glyphs on top of each other — admits either.
    fn admitted(&self, text: &str, range: Range<usize>, order: &Order) -> bool {
        let start = range.start;
        text.get(range)
            .unwrap_or_default()
            .char_indices()
            .filter(|(_, character)| shaping::right_to_left(*character))
            .all(|(at, _)| match order.stored(start.saturating_add(at)) {
                Some(Stored::Display) => self.display,
                Some(Stored::Reading) => self.reading,
                None => true,
            })
    }
}

/// The orders a needle is looked for in: as typed, and as Unicode Standard Annex #9 displays it.
///
/// A needle is typed in reading order. A page whose producer laid Arabic out itself stored it in
/// the order it is *displayed*, left to right, and that is the order its readback is in — so the
/// needle is spelled the same way, by the annex's rule L2 over the levels its resolution gives,
/// which reverses the right-to-left letters and leaves an embedded number or Latin word reading
/// left to right inside them. **Under both paragraph directions**, because the direction of the
/// line a word sat in is a fact about the page the needle cannot know: "عربي PDF" displays as
/// `PDF يبرع` in a right-to-left paragraph and as `يبرع PDF` in a left-to-right one, and an
/// untagged page states neither. A needle with no right-to-left character has one spelling.
///
/// Folded first — a presentation form typed into the bar is its letters, as on the page, and a
/// precomposed letter its canonical decomposition — and lowered, which is [`find`]'s first
/// judgement, unless its capitals are asked for.
fn spellings(needle: &str, matching: Matching) -> Vec<Spelling> {
    let capitals = matching.same_capitals;
    let mut letters = Vec::new();
    let mut spare = Vec::new();
    for character in needle.chars() {
        compared_as(character, false, capitals, &mut spare, &mut letters);
    }
    let folded: String = letters.into_iter().collect();
    if folded.is_empty() {
        return Vec::new();
    }
    let typed: Vec<char> = folded.chars().collect();
    let right_to_left = typed.iter().copied().any(shaping::right_to_left);
    let mut out = vec![Spelling {
        characters: typed.clone(),
        capitals,
        reading: true,
        display: !right_to_left,
    }];
    if !right_to_left {
        return out;
    }
    for paragraph in [false, true] {
        let Some(paragraphs) = shaping::Paragraphs::with_direction(&folded, Some(paragraph)) else {
            continue;
        };
        let levels = paragraphs.line_levels(0..folded.len());
        let by_character: Vec<u8> = folded
            .char_indices()
            .map(|(at, _)| levels.get(at).copied().unwrap_or(0))
            .collect();
        let characters: Vec<char> = shaping::visual_order(&by_character)
            .into_iter()
            .filter_map(|index| typed.get(index).copied())
            .collect();
        match out
            .iter_mut()
            .find(|spelling| spelling.characters == characters)
        {
            Some(same) => same.display = true,
            None => out.push(Spelling {
                characters,
                capitals,
                reading: false,
                display: true,
            }),
        }
    }
    out
}

/// How a page stored one run of right-to-left characters, as the positions of its glyphs say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stored {
    /// In reading order: each glyph placed to the left of the one before it, or §14.8.2.5.3's
    /// `ReversedChars` read back the right way round.
    Reading,
    /// In display order: each glyph to the right of the one before it, which is the show strings
    /// "whose character codes are given in reverse order" of §14.8.2.5.3 NOTE 1.
    Display,
}

/// Which order the page stored each right-to-left run of its readback in.
///
/// **This is the page's own evidence and nothing else.** §14.8.2.5.1 defines page content order
/// as "the sequencing of graphics objects within a page's content stream", and the readback is
/// in that order; logical content order is the structure tree's, so an untagged page states none.
/// What the page does state is where each glyph landed, and a run of right-to-left letters whose
/// glyphs advance rightwards in the order they were shown was shown in display order. The
/// direction is read off each glyph's own box ([`axes`]) — its ascent side is *up*, and *right*
/// is the quarter turn from it on the side the glyph's own horizontal axis points — so a rotated
/// page, a flipped `cm` and a mirroring text matrix all read as the producer wrote them.
///
/// A run is the right-to-left glyphs of one line, with whatever sits between them; each pair of
/// neighbours votes and the majority decides. A run with no vote is not recorded, and every
/// spelling is admitted over it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Order {
    /// Ranges of the readback, sorted by where they start, and how each was stored.
    runs: Vec<(Range<usize>, Stored)>,
    /// The bytes §8.11 hid, which a search compares past rather than against (ADR 7125). Carried
    /// here because this is the page's evidence a cached readback keeps beside its text.
    pub(crate) hidden: Hidden,
    /// Whether the document claims §14.8.1's conventions, which is what decides what a hard
    /// hyphen at a line's end is (ADR 7825).
    tagged: bool,
}

/// Runs of a readback that read from right to left, each with whether it is stored the way it is displayed.
type Runs = Vec<(Range<usize>, bool)>;

impl Order {
    /// What [`Self::from_parts`] makes this of again: the runs, each with whether it is stored the way
    /// it is displayed, what is hidden, and whether the document is tagged.
    pub(crate) fn parts(&self) -> (Runs, Vec<Range<usize>>, bool) {
        let runs = self
            .runs
            .iter()
            .map(|(run, stored)| (run.clone(), *stored == Stored::Display))
            .collect();
        (runs, self.hidden.ranges.clone(), self.tagged)
    }

    /// [`Self::parts`] put together: `runs` in order, and `hidden` in order and apart.
    pub(crate) fn from_parts(runs: Runs, hidden: Vec<Range<usize>>, tagged: bool) -> Self {
        let stored = |display| {
            if display {
                Stored::Display
            } else {
                Stored::Reading
            }
        };
        Self {
            runs: runs
                .into_iter()
                .map(|(run, display)| (run, stored(display)))
                .collect(),
            hidden: Hidden { ranges: hidden },
            tagged,
        }
    }

    /// The stored order of every right-to-left run `placed` shows of `text`, on a page of a
    /// document that does or does not claim §14.8.1's conventions (`tagged`).
    pub(crate) fn of(text: &str, placed: &[Placed], tagged: bool) -> Self {
        /// One run being gathered: its range, its last glyph's box and its running vote.
        struct Run {
            span: Range<usize>,
            last: [f32; 8],
            votes: i64,
        }
        // Every page is asked this as it is drawn, and almost every page is all Latin: a strongly
        // right-to-left character is at or above U+0590, so its UTF-8 lead byte is at or above
        // 0xD6, and a readback with no such byte has no run to find. One pass over the bytes,
        // which the compiler vectorises, keeps the walk below off the launch path (ADR 1465).
        let hidden = Hidden::of(text, placed);
        if !text.bytes().any(|byte| byte >= 0xd6) {
            return Self {
                runs: Vec::new(),
                hidden,
                tagged,
            };
        }
        let mut runs = Vec::new();
        let finish = |run: Run, runs: &mut Vec<(Range<usize>, Stored)>| match run.votes.signum() {
            1 => runs.push((run.span, Stored::Display)),
            -1 => runs.push((run.span, Stored::Reading)),
            _ => {}
        };
        let mut current: Option<Run> = None;
        for entry in placed {
            let right_to_left = text
                .get(entry.span.clone())
                .is_some_and(|piece| piece.chars().any(shaping::right_to_left));
            if !right_to_left {
                continue;
            }
            match current.as_mut() {
                Some(run) if on_one_line(run.last, entry.quad) => {
                    run.votes = run.votes.saturating_add(vote(run.last, entry.quad));
                    run.span.start = run.span.start.min(entry.span.start);
                    run.span.end = run.span.end.max(entry.span.end);
                    run.last = entry.quad;
                }
                _ => {
                    if let Some(run) = current.take() {
                        finish(run, &mut runs);
                    }
                    current = Some(Run {
                        span: entry.span.clone(),
                        last: entry.quad,
                        votes: 0,
                    });
                }
            }
        }
        if let Some(run) = current {
            finish(run, &mut runs);
        }
        runs.sort_by_key(|(span, _)| span.start);
        Self {
            runs,
            hidden,
            tagged,
        }
    }

    /// `text`'s bytes `range` as a copy takes them: without what §8.11 hid, and with each run the
    /// page stored in display order put back in reading order (ADR 7824).
    ///
    /// [`find`] matches the needle against the stored order and never rewrites the readback,
    /// because a match is a range of it (ADR 1465). A copy is a new string, so it can be what the
    /// search matched: a word found as typed pastes as typed. Each run is reordered by Unicode
    /// Standard Annex #9's rule L2 over the levels a right-to-left paragraph resolves for it —
    /// the rule [`spellings`] applies to the needle, applied back — so digits and a Latin word
    /// inside it keep reading left to right. What lies outside a run — a number or a Latin word
    /// before its first right-to-left glyph or after its last — keeps its stored place: where it
    /// belongs is the line's paragraph direction, which an untagged page does not state, and
    /// [`find`] admits both for the same reason. The units reordered are the page's codes (`placed`'s
    /// spans), not characters: a code whose `/ToUnicode` names a lam and an alef names them in
    /// the order they are read, as §14.8.2.5.3 reverses "the characters as found in the show
    /// string operator" per code and not inside one. The standard states nothing about a copy of
    /// text an untagged page stored in display order, so this is a choice.
    pub(crate) fn reading_text<'t>(
        &self,
        text: &'t str,
        placed: &[Placed],
        range: Range<usize>,
    ) -> std::borrow::Cow<'t, str> {
        let displayed: Vec<Range<usize>> = self
            .runs
            .iter()
            .filter(|(_, stored)| *stored == Stored::Display)
            .map(|(span, _)| span.start.max(range.start)..span.end.min(range.end))
            .filter(|run| run.start < run.end)
            .collect();
        if displayed.is_empty() {
            return self.hidden.text(text, range);
        }
        let mut out = String::with_capacity(range.len());
        let mut at = range.start;
        for run in displayed {
            out.push_str(&self.hidden.text(text, at..run.start));
            for unit in units_in_reading_order(text, placed, run.clone()) {
                out.push_str(&self.hidden.text(text, unit));
            }
            at = run.end;
        }
        out.push_str(&self.hidden.text(text, at..range.end));
        std::borrow::Cow::Owned(out)
    }

    /// How the run holding byte `at` was stored, where a run holds it and its glyphs decided.
    fn stored(&self, at: usize) -> Option<Stored> {
        let after = self.runs.partition_point(|(span, _)| span.start <= at);
        let (span, stored) = self.runs.get(after.checked_sub(1)?)?;
        span.contains(&at).then_some(*stored)
    }

    /// The run holding byte `at`, where the page stored it the way it is displayed.
    pub(crate) fn displayed(&self, at: usize) -> Option<Range<usize>> {
        self.runs
            .iter()
            .find(|(span, stored)| span.contains(&at) && *stored == Stored::Display)
            .map(|(span, _)| span.clone())
    }

    /// The bytes this holds beyond its own size, for a cache that counts what it keeps.
    pub(crate) fn heap_bytes(&self) -> usize {
        self.runs
            .len()
            .saturating_mul(size_of::<(Range<usize>, Stored)>())
            .saturating_add(self.hidden.heap_bytes())
    }
}

/// The units of `run` — each code's text, and each character between codes — in the order a run
/// stored in display order is read: Unicode Standard Annex #9's rule L2 over the levels a
/// right-to-left paragraph gives the run, each unit at the level of its first byte. Rule L2
/// reverses runs of levels, and the same levels reversed again come back, so the rule that spells
/// a typed needle in display order reads a displayed run back in reading order.
fn units_in_reading_order(text: &str, placed: &[Placed], run: Range<usize>) -> Vec<Range<usize>> {
    let piece = text.get(run.clone()).unwrap_or_default();
    // A boundary inside a code's own text is not a place to cut: the code is one unit.
    let inside = |at: usize| {
        placed
            .iter()
            .any(|entry| entry.span.start < at && at < entry.span.end)
    };
    let mut units: Vec<Range<usize>> = Vec::new();
    for (offset, character) in piece.char_indices() {
        let at = run.start.saturating_add(offset);
        let end = at.saturating_add(character.len_utf8());
        match units.last_mut() {
            Some(unit) if inside(at) => unit.end = end,
            _ => units.push(at..end),
        }
    }
    let Some(paragraphs) = shaping::Paragraphs::with_direction(piece, Some(true)) else {
        return units;
    };
    let levels = paragraphs.line_levels(0..piece.len());
    let by_unit: Vec<u8> = units
        .iter()
        .map(|unit| {
            levels
                .get(unit.start.saturating_sub(run.start))
                .copied()
                .unwrap_or(1)
        })
        .collect();
    shaping::visual_order(&by_unit)
        .into_iter()
        .filter_map(|index| units.get(index).cloned())
        .collect()
}

/// The bytes of a readback whose codes ISO 32000-2 §8.11 hid: what a copy leaves out and a search
/// compares past, as [`reachable`] is what a pointer and a highlight leave out (ADR 7125).
///
/// Each range is a run of hidden codes and the whitespace before it, back to the code before the
/// run. That whitespace is the separator `separate_text` wrote *for* the run's first show string,
/// so a page reading `before`, a hidden section and `after` copies as `before after`, with the
/// separator the shown `after` brought, rather than with two. Text between codes that is not
/// whitespace — a replacement `/ActualText` wrote — is never taken in.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Hidden {
    /// Sorted, disjoint and not touching.
    ranges: Vec<Range<usize>>,
}

impl Hidden {
    /// The hidden bytes of `text`, whose text layer is `placed`.
    pub(crate) fn of(text: &str, placed: &[Placed]) -> Self {
        // Almost every page has no hidden code, and this is asked as every page is drawn.
        if placed.iter().all(reachable) {
            return Self::default();
        }
        // Sorted by where each code's readback begins: §14.8.2.5.3's reversal appends a show
        // string's codes in the opposite order to their places.
        let mut codes: Vec<(Range<usize>, bool)> = placed
            .iter()
            .map(|entry| (entry.span.clone(), !reachable(entry)))
            .collect();
        codes.sort_by_key(|(span, _)| span.start);
        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut previous_end = 0;
        for (span, hidden) in codes {
            if hidden {
                let separated = previous_end <= span.start
                    && text
                        .get(previous_end..span.start)
                        .is_some_and(|gap| gap.chars().all(char::is_whitespace));
                let start = if separated { previous_end } else { span.start };
                match ranges.last_mut() {
                    Some(last) if last.end >= start => last.end = last.end.max(span.end),
                    _ => ranges.push(start..span.end),
                }
            }
            previous_end = previous_end.max(span.end);
        }
        ranges.retain(|range| !range.is_empty());
        Self { ranges }
    }

    /// Whether byte `at` of the readback is hidden.
    pub(crate) fn hides(&self, at: usize) -> bool {
        let after = self.ranges.partition_point(|range| range.start <= at);
        after
            .checked_sub(1)
            .and_then(|index| self.ranges.get(index))
            .is_some_and(|range| range.contains(&at))
    }

    /// The hidden ranges that share a byte with `range`, in order: found by a search, because a
    /// page's tree asks this of every content item it speaks.
    fn within(&self, range: &Range<usize>) -> impl Iterator<Item = &Range<usize>> {
        let first = self
            .ranges
            .partition_point(|hidden| hidden.end <= range.start);
        let end = range.end;
        self.ranges
            .iter()
            .skip(first)
            .take_while(move |hidden| hidden.start < end)
    }

    /// The pieces of `range` that are not hidden, in order; empty ones left out.
    pub(crate) fn shown(&self, range: Range<usize>) -> Vec<Range<usize>> {
        let mut pieces = Vec::new();
        let mut from = range.start;
        for hidden in self.within(&range) {
            if hidden.start > from {
                pieces.push(from..hidden.start);
            }
            from = from.max(hidden.end);
        }
        if from < range.end {
            pieces.push(from..range.end);
        }
        pieces
    }

    /// How many of `range`'s bytes before `at` are not hidden: where byte `at` of the readback lands
    /// in [`Self::text`]'s answer for `range`.
    pub(crate) fn shown_before(&self, range: Range<usize>, at: usize) -> usize {
        let end = at.clamp(range.start, range.end);
        self.shown(range.start..end)
            .iter()
            .map(ExactSizeIterator::len)
            .sum()
    }

    /// `text`'s bytes `range` without the hidden ones: borrowed where nothing in it is hidden,
    /// which is every selection on a page with no hidden code.
    pub(crate) fn text<'t>(&self, text: &'t str, range: Range<usize>) -> std::borrow::Cow<'t, str> {
        if self.within(&range).next().is_none() {
            return std::borrow::Cow::Borrowed(text.get(range).unwrap_or_default());
        }
        std::borrow::Cow::Owned(
            self.shown(range)
                .into_iter()
                .filter_map(|piece| text.get(piece))
                .collect(),
        )
    }

    /// The bytes this holds beyond its own size.
    fn heap_bytes(&self) -> usize {
        self.ranges.len().saturating_mul(size_of::<Range<usize>>())
    }
}

/// A glyph's *up* and *right*, from its box: the ascent side, and the quarter turn of it that
/// text space's horizontal axis points along.
///
/// §9.4.4's text rendering matrix carries the glyph's box from text space, where a glyph extends
/// from its origin along +x and its ascent is along +y, into the display list's space. Under a
/// matrix of positive determinant the picture keeps its handedness and +x is the same quarter turn
/// from +y it is on an upright page; under a negative one — `Tm`, `Tz` or `cm` with one axis
/// negated — the picture is a mirror image, the glyphs advance the other way across the display,
/// and +x is the opposite quarter turn. The box's own corners say which: *right* is the quarter
/// turn of *up* on the side its base (origin to advance corner) points to, which is the sign of
/// the matrix's determinant read off the box, and holds whatever the handedness of the space the
/// box is in. A box of no width says nothing, and is read as unmirrored.
fn axes(quad: [f32; 8]) -> ((f32, f32), (f32, f32)) {
    let up = (quad[6] - quad[0], quad[7] - quad[1]);
    let base = (quad[2] - quad[0], quad[3] - quad[1]);
    let clockwise = (up.1, -up.0);
    if base.0 * clockwise.0 + base.1 * clockwise.1 < 0.0 {
        (up, (-up.1, up.0))
    } else {
        (up, clockwise)
    }
}

/// Whether `quad` stands on the line `previous` stands on: its foot no further off that baseline
/// than a twentieth of the line's height, which is [`continues`]'s tolerance.
fn on_one_line(previous: [f32; 8], quad: [f32; 8]) -> bool {
    let (up, _) = axes(previous);
    let height = up.0.hypot(up.1).max(f32::EPSILON);
    let off = ((quad[0] - previous[0]) * up.0 + (quad[1] - previous[1]) * up.1) / height;
    off.abs() <= height / 20.0
}

/// `1` where `quad` was placed to the right of `previous`, `-1` to its left, `0` on top of it.
///
/// A glyph within a hundredth of the line's height of the one before casts no vote: a mark
/// placed over its letter is neither order.
fn vote(previous: [f32; 8], quad: [f32; 8]) -> i64 {
    let (up, right) = axes(previous);
    let height = up.0.hypot(up.1).max(f32::EPSILON);
    let along = ((quad[0] - previous[0]) * right.0 + (quad[1] - previous[1]) * right.1) / height;
    if along > height / 100.0 {
        1
    } else if along < -height / 100.0 {
        -1
    } else {
        0
    }
}

/// ISO 32000-2 §14.8.2.3's soft hyphen, U+00AD.
///
/// > In tagged PDF, the visible hyphen that is introduced through the incidental division of a
/// > word at the end of a line but which would not be present otherwise, may be represented as a
/// > soft hyphen , mapped to the Unicode value U+00AD
const SOFT_HYPHEN: char = '\u{00ad}';

/// §14.8.2.3 NOTE 1's hard hyphen, U+002D HYPHEN-MINUS.
const HARD_HYPHEN: char = '-';

/// The byte length of a case-insensitive match at the start of `text`, if there is one.
///
/// Whitespace is the one place the two sides are not compared unit for unit: a run of it in the
/// needle stands for a run of it in the text, for the reason [`find`] states.
///
/// # §14.8.2.3's rejoining, which is the third judgement
///
/// A soft hyphen in the *text* is skipped, together with the line break after it, so that a word
/// an incidental line division split is found by its own spelling. The clause states the
/// distinction and its purpose — a writer "shall distinguish explicitly between soft and hard
/// hyphens so that a PDF processor can unambiguously determine which type a given character
/// represents" — and states nothing at all about what the processor then does with the
/// determination, which §14.8.2.2.1 NOTE 3 says outright is not tagged PDF's business: its purpose
/// "is not to prescribe what the PDF processor does". So this is a documented choice and not a
/// clause obeyed, and ADR 1100 is the argument. What makes it *this* choice: the character's whole
/// reason for existing is to say the hyphen "would not be present otherwise", and a find bar that
/// cannot find "transparency" on the page that plainly says it has ignored the one thing the
/// producer went to the trouble of stating.
///
/// **The readback keeps the character.** Nothing here rewrites `Interpretation::text`; the fold is
/// the searcher's, and a copy of the same range takes out the same break and keeps the character
/// ([`rejoined`], ADR 1971), so what is pasted and what is found are one word.
///
/// **The needle is not folded**, which is what lets a person who types a soft hyphen still mean
/// one: the skip below is declined whenever the needle wants that character next.
///
/// **A hard hyphen is untouched.** NOTE 1 makes U+002D a different character, and a reader that
/// folded it would join two words the page keeps apart.
///
/// # Marks, which are the fifth judgement
///
/// Wherever either side has a run of marks ([`shaping::mark_class`]), the two runs are sorted by
/// canonical combining class and the needle's must be found, in order, inside the page's: a mark
/// the needle leaves off is not asked for, and one it states must be there. A match never starts
/// on a mark the needle does not state, and it takes in the marks after its last letter, so the
/// highlight covers the whole of what was printed (ADR 1477).
fn matches_at(
    text: &str,
    offset: usize,
    spelling: &Spelling,
    order: &Order,
    scratch: &mut Scratch,
) -> Option<usize> {
    let mut wanted = spelling.characters.iter().copied().peekable();
    let mut page = Cursor::new(text, offset, spelling.capitals, order, scratch);
    let mut started = false;
    let mut after_letter = false;
    loop {
        // A hard hyphen dividing a word at a line's end, on a page whose document does not claim
        // §14.8.1: skipped with the break after it, as the soft hyphen below is (ADR 7825).
        if !order.tagged
            && after_letter
            && page.peek() == Some(HARD_HYPHEN)
            && wanted.peek() != Some(&HARD_HYPHEN)
            && page.divides_a_line()
        {
            page.next();
            while page.peek().is_some_and(char::is_whitespace) {
                page.next();
            }
            continue;
        }
        // §14.8.2.3, before either branch: the character and the break it introduced are not part
        // of the word, so neither side of the comparison should see them.
        if page.peek() == Some(SOFT_HYPHEN) && wanted.peek() != Some(&SOFT_HYPHEN) {
            page.next();
            while page.peek().is_some_and(char::is_whitespace) {
                page.next();
            }
            continue;
        }
        if wanted.peek().is_some_and(|want| want.is_whitespace()) {
            let mut separated = false;
            while page.peek().is_some_and(char::is_whitespace) {
                page.next();
                separated = true;
            }
            if !separated {
                return None;
            }
            while wanted.peek().is_some_and(|want| want.is_whitespace()) {
                wanted.next();
            }
            if wanted.peek().is_none() {
                return page.finished();
            }
            continue;
        }
        let page_mark = page.peek().and_then(shaping::mark_class).is_some();
        let wanted_mark = wanted
            .peek()
            .copied()
            .and_then(shaping::mark_class)
            .is_some();
        if page_mark || wanted_mark {
            if !started && !wanted_mark {
                return None;
            }
            if !page.marks_hold(&mut wanted) {
                return None;
            }
        } else {
            let have = page.next()?;
            wanted.next_if_eq(&have)?;
            after_letter = have.is_alphabetic();
            // A soft hyphen the needle states — pasted from a copy, which keeps it — is still
            // followed on the page by the break its division introduced, which [`rejoined`] took
            // out of the copy; so it is skipped here too, unless the needle asks for a separator
            // or has ended (ADR 1971).
            if have == SOFT_HYPHEN && wanted.peek().is_some_and(|want| !want.is_whitespace()) {
                while page.peek().is_some_and(char::is_whitespace) {
                    page.next();
                }
            }
        }
        started = true;
        if wanted.peek().is_none() {
            return page.finished();
        }
    }
}

/// The buffers one [`find`] lends every comparison it starts, so that comparing a page character
/// allocates nothing: a search over a cached readback is a few milliseconds for a whole document
/// (ADR 0256), and an allocation per character compared would be most of it.
#[derive(Debug, Default)]
struct Scratch {
    /// What the page character being compared is compared as.
    units: Vec<char>,
    /// One character's canonical decomposition, before it is lowered.
    spare: Vec<char>,
    /// A run of the page's marks, with their classes.
    have: Vec<(u8, char)>,
    /// A run of the needle's marks, with their classes.
    want: Vec<(u8, char)>,
}

/// The page's side of one comparison: its characters as the units they are compared as, and how
/// many bytes of it the units taken so far wholly cover.
struct Cursor<'t, 'o, 's> {
    characters: std::str::CharIndices<'t>,
    /// Where `characters` starts in the readback, which is what [`Order`] is indexed by.
    offset: usize,
    /// Whether capitals are compared as they are.
    capitals: bool,
    order: &'o Order,
    scratch: &'s mut Scratch,
    /// How many of `scratch.units` have been taken.
    taken: usize,
    /// The byte, relative to the start, where the character `scratch.units` came from ends.
    end: usize,
    /// The bytes of the characters whose every unit has been taken.
    consumed: usize,
}

impl<'t, 'o, 's> Cursor<'t, 'o, 's> {
    fn new(
        text: &'t str,
        offset: usize,
        capitals: bool,
        order: &'o Order,
        scratch: &'s mut Scratch,
    ) -> Self {
        scratch.units.clear();
        Self {
            characters: text.char_indices(),
            offset,
            capitals,
            order,
            scratch,
            taken: 0,
            end: 0,
            consumed: 0,
        }
    }

    /// The next unit, reading the next character when this one's are all taken.
    fn peek(&mut self) -> Option<char> {
        if self.taken == self.scratch.units.len() {
            // A hidden character is compared past, as though the page did not hold it, so a
            // phrase the screen shows whole is found across a hidden section (ADR 7125).
            let (at, character) = loop {
                let (at, character) = self.characters.next()?;
                if !self.order.hidden.hides(self.offset.saturating_add(at)) {
                    break (at, character);
                }
            };
            self.scratch.units.clear();
            self.taken = 0;
            self.end = at.saturating_add(character.len_utf8());
            let displayed = shaping::right_to_left(character)
                && self.order.stored(self.offset.saturating_add(at)) == Some(Stored::Display);
            compared_as(
                character,
                displayed,
                self.capitals,
                &mut self.scratch.spare,
                &mut self.scratch.units,
            );
        }
        self.scratch.units.get(self.taken).copied()
    }

    /// Whether the character just peeked ends a line in the middle of a word: what follows it is
    /// whitespace holding a line break, then a lowercase letter, which continues a word rather than
    /// starting a sentence or a list item (ADR 7825). Read off the stored text as it stands; a
    /// hidden character inside the whitespace is whitespace like any other.
    fn divides_a_line(&self) -> bool {
        let mut line_break = false;
        for (_, character) in self.characters.clone() {
            if character == '\n' {
                line_break = true;
            } else if !character.is_whitespace() {
                return line_break && character.is_lowercase();
            }
        }
        false
    }

    fn next(&mut self) -> Option<char> {
        let unit = self.peek()?;
        self.taken = self.taken.saturating_add(1);
        if self.taken == self.scratch.units.len() {
            self.consumed = self.end;
        }
        Some(unit)
    }

    /// Takes the page's run of marks here and the needle's, and says whether the needle's sorted
    /// run is found in order inside the page's sorted one.
    fn marks_hold(&mut self, wanted: &mut std::iter::Peekable<impl Iterator<Item = char>>) -> bool {
        self.scratch.have.clear();
        while let Some(unit) = self.peek() {
            let Some(class) = shaping::mark_class(unit) else {
                break;
            };
            self.scratch.have.push((class, unit));
            self.next();
        }
        let want = &mut self.scratch.want;
        want.clear();
        while let Some(class) = wanted.peek().copied().and_then(shaping::mark_class) {
            want.extend(wanted.next().map(|mark| (class, mark)));
        }
        // Stable, so marks of one class keep the order they were stored in: canonical ordering
        // reorders only across classes.
        self.scratch.have.sort_by_key(|(class, _)| *class);
        want.sort_by_key(|(class, _)| *class);
        let mut have = self.scratch.have.iter();
        want.iter().all(|mark| have.any(|held| held == mark))
    }

    /// The match's length, once the needle is spent: the marks after its last letter taken in,
    /// and refused where a character was compared only in part — a ligature whose second letter
    /// the needle did not want.
    fn finished(&mut self) -> Option<usize> {
        while self.peek().and_then(shaping::mark_class).is_some() {
            self.next();
        }
        (self.taken == 0 || self.taken == self.scratch.units.len()).then_some(self.consumed)
    }
}

/// Pushes onto `into` the units one character is compared as: a presentation form's letters
/// (§9.10.2 hands the forms through and nobody types them) in the order its run was stored — in a
/// run stored in display order a lam-alef's alef is on the left, so it comes first — and each
/// letter's canonical decomposition, lowered ([`find`]'s first judgement) where `capitals` are not
/// compared.
fn compared_as(
    character: char,
    displayed: bool,
    capitals: bool,
    spare: &mut Vec<char>,
    into: &mut Vec<char>,
) {
    if character.is_ascii() {
        into.push(if capitals {
            character
        } else {
            character.to_ascii_lowercase()
        });
        return;
    }
    let compared = |letter: char| {
        if capitals {
            shaping::decompose(letter, into);
        } else {
            lowered(letter, spare, into);
        }
    };
    match shaping::fold(character) {
        Some(letters) if displayed => letters.iter().rev().copied().for_each(compared),
        Some(letters) => letters.iter().copied().for_each(compared),
        None => std::iter::once(character).for_each(compared),
    }
}

/// `letter`'s canonical decomposition, lowered, and decomposed again where lowering composed.
fn lowered(letter: char, spare: &mut Vec<char>, into: &mut Vec<char>) {
    spare.clear();
    shaping::decompose(letter, spare);
    for part in spare.iter() {
        for lower in part.to_lowercase() {
            shaping::decompose(lower, into);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Glyphs, Hidden, Matching, Order, logical_copy, over_text, position_at, quads_for, rejoined,
    };
    use pdf_model::content::{Placed, Presence};
    use std::ops::Range;

    /// [`super::find`] as it is until a person asks for more.
    fn find_ordered(text: &str, needle: &str, order: &Order) -> Vec<(usize, usize)> {
        super::find(text, needle, Matching::default(), order)
    }

    /// [`super::find`] over a page whose glyph positions decided nothing.
    fn find(text: &str, needle: &str) -> Vec<(usize, usize)> {
        find_ordered(text, needle, &Order::default())
    }

    /// How many places of `text` are found.
    fn found_as(text: &str, needle: &str, whole_words: bool, same_capitals: bool) -> usize {
        let matching = Matching {
            whole_words,
            same_capitals,
        };
        super::find(text, needle, matching, &Order::default()).len()
    }

    /// A word divided at a line's end is one word whichever half is looked for, and an apostrophe ends
    /// one (ADR 11479). No clause says what a word is.
    #[test]
    fn a_whole_word_is_no_part_of_a_longer_one() {
        let whole = |text, needle| found_as(text, needle, true, false);
        assert_eq!(whole("The theme, the end", "the"), 2);
        assert_eq!(whole("the", "the"), 1);
        assert_eq!(whole("Miller's l'eau", "miller"), 1);
        assert_eq!(whole("Miller's l'eau", "eau"), 1);
        assert_eq!(whole("page_1 page 12", "page"), 1);
        assert_eq!(whole("(a) b", "(a)"), 1);
        assert_eq!(
            whole("cafe\u{301} cafes", "cafe"),
            1,
            "the accent is its letter's"
        );
        for divided in [
            "trans-\nparency",
            "trans\u{ad}\nparency",
            "trans\u{ad}parency",
        ] {
            assert_eq!(whole(divided, "trans"), 0, "{divided:?}");
            assert_eq!(whole(divided, "parency"), 0, "{divided:?}");
            assert_eq!(whole(divided, "transparency"), 1, "{divided:?}");
        }
        assert_eq!(whole("well-known", "known"), 1);
        assert_eq!(whole("known -\nnot", "known"), 1);
        assert_eq!(whole("a transparency\n", "transparency"), 1);
        assert_eq!(
            whole("\u{65e5}\u{672c}\u{8a9e}", "\u{65e5}\u{672c}"),
            1,
            "no spaces, no ends"
        );
    }

    /// The capitals typed and no others, and a ligature's letters are small ones.
    #[test]
    fn capitals_are_compared_where_they_are_asked_for() {
        let same = |text, needle| found_as(text, needle, false, true);
        assert_eq!(same("May may MAY", "May"), 1);
        assert_eq!(same("May may MAY", "may"), 1);
        assert_eq!(same("\u{c9}t\u{e9} \u{e9}t\u{e9}", "\u{c9}t"), 1);
        assert_eq!(same("\u{fb01}nd Find", "find"), 1);
        assert_eq!(found_as("May maybe Maybe", "May", true, true), 1);
    }

    /// One line of an OCR layer: six glyph boxes, each `width` wide and `height` tall, abutting.
    fn line(width: f32, height: f32) -> Vec<Placed> {
        (0..6_usize)
            .map(|index| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "test code: six boxes, and the index is exact in f32"
                )]
                let left = index as f32 * width;
                Placed {
                    span: index..index.saturating_add(1),
                    quad: [
                        left,
                        0.0,
                        left + width,
                        0.0,
                        left + width,
                        height,
                        left,
                        height,
                    ],
                    presence: Presence::Shown,
                    vertical: false,
                    baseline: 0.0,
                    unpainted: false,
                }
            })
            .collect()
    }

    /// A run of glyphs on one line becomes one shape, and it needs the boxes to have a height.
    ///
    /// The merge in [`super::joins`] measures the gap it will step over against the *line's own
    /// height*, so a layer whose boxes had no height would come back as one shape per glyph — a
    /// highlight of six abutting rectangles under one alpha, with a seam at every edge, which is
    /// the thing the merge exists to prevent. That makes this a consumer-side witness for
    /// `pdf_font::measured_extent`: the band that keeps a font descriptor from stating a
    /// zero-height line is what keeps this merge working (ADR 0216).
    #[test]
    fn one_line_of_an_ocr_layer_is_one_shape() {
        let merged = quads_for(&line(10.0, 12.0), (0, 6));
        assert_eq!(merged.len(), 1, "one run: {merged:?}");
        assert_eq!(merged[0][0], 0.0, "from the first glyph's left edge");
        assert_eq!(merged[0][2], 60.0, "to the last one's right");
        assert_eq!(merged[0][5], 12.0, "with the line's height");

        let slivers = quads_for(&line(10.0, 0.0), (0, 6));
        assert_eq!(
            slivers.len(),
            6,
            "a zero-height line cannot merge, which is why the extent has a band"
        );
    }

    /// Case folding, overlap and the character-boundary trap in one place.
    ///
    /// The last is the one worth a test: one character may lower to *several*, so a search that
    /// lowered the whole string and reported the lowered string's offsets would hand back ranges
    /// that do not exist in the readback. `İ` (U+0130) lowers to two code points, and a range
    /// taken from the lowered text would be off by one byte for everything after it.
    #[test]
    fn a_match_is_a_range_of_the_text_that_was_searched() {
        assert_eq!(find("The theme", "the"), vec![(0, 3), (4, 7)]);
        assert_eq!(find("aaa", "aa"), vec![(0, 2)], "no overlapping matches");
        assert_eq!(find("abc", ""), vec![]);
        assert_eq!(find("", "a"), vec![]);

        let text = "\u{130}stanbul, then";
        let found = find(text, "then");
        assert_eq!(found.len(), 1);
        let (from, to) = found[0];
        assert_eq!(&text[from..to], "then", "the range indexes the original");
    }

    /// ISO 32000-2 §14.8.2.3's soft hyphen: a word a line division split is found by its spelling.
    ///
    /// The clause's own subject is the character — "the visible hyphen that is introduced through
    /// the incidental division of a word at the end of a line but which would not be present
    /// otherwise, may be represented as a soft hyphen , mapped to the Unicode value U+00AD" — and
    /// the rejoining is this crate's decision rather than a requirement it states (ADR 1100).
    ///
    /// Four cases, and the last three are the calibration (`doc/traps/instruments-and-reports.md`
    /// trap 13): a hard hyphen is **not** folded where the document claims §14.8.1, a needle that
    /// states a soft hyphen still wants one, and a soft hyphen does not turn two separate words
    /// into one match.
    #[test]
    fn a_word_a_soft_hyphen_divided_is_found_whole() {
        assert_eq!(
            find("transparen\u{ad}\ncy group", "transparency"),
            vec![(0, 15)],
            "the character and the break it introduced are not part of the word, and the range \
             still covers both halves so that a highlight shows the whole of what matched"
        );
        let hard = "well\u{2d}\nknown";
        assert_eq!(
            find_ordered(hard, "wellknown", &Order::of(hard, &[], true)),
            vec![],
            "NOTE 1's hard hyphen is a different character, and where the document claims \
             §14.8.1 it stays"
        );
        assert_eq!(
            find("soft\u{ad}ly", "soft\u{ad}ly"),
            vec![(0, 8)],
            "a needle that states the character is compared against it"
        );
        assert_eq!(
            find("red\u{ad}\ngreen", "redgreenblue"),
            vec![],
            "folding joins what the division split, and invents nothing"
        );
        assert_eq!(
            find("transparen\u{ad}\ncy group", "transparen\u{ad}cy"),
            vec![(0, 15)],
            "a word pasted from a copy, which keeps the character and not the break, finds the \
             page it was copied from (ADR 1971)"
        );
        assert_eq!(
            find("soft\u{ad}\nly", "soft\u{ad}"),
            vec![(0, 6)],
            "a needle ending on the character takes no break after it"
        );
    }

    /// §14.8.2.3's division, undone in a copy as [`find`] undoes it in a search: the break after
    /// a soft hyphen goes and the character stays (ADR 1971). The calibration is the hard hyphen,
    /// which keeps its break, and a structure's own block end, which a division does not cross.
    #[test]
    fn a_copy_rejoins_what_a_soft_hyphen_divided() {
        use pdf_model::structure::{Boundary, LogicalPiece};

        assert_eq!(
            rejoined("transparen\u{ad}\ncy group"),
            "transparen\u{ad}cy group"
        );
        assert_eq!(
            rejoined("well-\nknown"),
            "well-\nknown",
            "NOTE 1's hard hyphen"
        );
        assert!(
            matches!(rejoined("no division"), std::borrow::Cow::Borrowed(_)),
            "a text with no soft hyphen is not copied again"
        );
        let text = "Trans\u{ad}\nparency Next";
        let piece = |range: Range<usize>, after| LogicalPiece { range, after };
        let split = text.find("parency").unwrap_or_default();
        let next = text.find("Next").unwrap_or_default();
        assert_eq!(
            logical_copy(
                text,
                &[
                    piece(0..split, Boundary::Flow),
                    piece(split..next, Boundary::Flow)
                ]
            ),
            "Trans\u{ad}parency",
            "a division across two pieces of one block"
        );
        assert_eq!(
            logical_copy(
                text,
                &[
                    piece(0..split, Boundary::Flow),
                    piece(next..text.len(), Boundary::Block)
                ]
            ),
            "Trans\u{ad}\nNext",
            "a block's end stands"
        );
    }

    /// A phrase whose words the page put on two lines is still that phrase.
    ///
    /// The readback's separators are `content.rs`'s *inference* from where §9.4.4's matrix put
    /// the next glyph — a newline across the line and a space along it — so a needle's space has
    /// to stand for either, or a search would be querying this crate's line-breaking rather than
    /// the page. The last case is the guard on the other side: a space in the needle still
    /// requires a separator, so two words run together are not two words.
    #[test]
    fn a_needles_space_matches_whatever_separated_the_words_on_the_page() {
        let text = "the transparency\ngroup and the transparency group";
        let found = find(text, "transparency group");
        assert_eq!(found.len(), 2, "both, one of them across a line: {found:?}");
        assert_eq!(&text[found[0].0..found[0].1], "transparency\ngroup");
        assert_eq!(&text[found[1].0..found[1].1], "transparency group");

        assert_eq!(
            find("a  b", "a b").len(),
            1,
            "a run of spaces is one separator"
        );
        assert_eq!(
            find("ab", "a b"),
            vec![],
            "and a separator is still required"
        );
    }

    /// A page's readback with one glyph per character, ten units wide, on one line: placed left
    /// to right in the order shown when `display` is true, right to left otherwise.
    fn page(text: &str, display: bool) -> (String, Order) {
        let placed = placed_one_per_character(text, display);
        (text.to_owned(), Order::of(text, &placed, false))
    }

    /// [`page`]'s glyph boxes: one per character, ten units wide, on one line.
    fn placed_one_per_character(text: &str, display: bool) -> Vec<Placed> {
        let count = text.chars().count();
        text.char_indices()
            .enumerate()
            .map(|(index, (at, character))| {
                let slot = if display {
                    index
                } else {
                    count.saturating_sub(1).saturating_sub(index)
                };
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "test code: a few dozen glyphs, exact in f32"
                )]
                let left = slot as f32 * 10.0;
                Placed {
                    span: at..at.saturating_add(character.len_utf8()),
                    quad: [left, 0.0, left + 10.0, 0.0, left + 10.0, 12.0, left, 12.0],
                    presence: Presence::Shown,
                    vertical: false,
                    baseline: 0.0,
                    unpainted: false,
                }
            })
            .collect()
    }

    /// `ArabicCIDTrueType.pdf`'s own shape, by hand: "العربية" shown left to right as the
    /// presentation forms its `/ToUnicode` names, so the readback is `ﺔﻴﺑﺮﻌﻟا`.
    ///
    /// Typed in reading order, as nominal letters, it is found, and the range is the whole of the
    /// stored word — which is what the highlight is drawn over. The calibration is the reversed
    /// spelling: typed as the stored order's letters, it is a different word, and the page's
    /// positions say it is not there (ADR 1465).
    #[test]
    fn a_word_shown_in_display_order_as_presentation_forms_is_found_as_typed() {
        let (text, order) = page(
            "\u{fe94}\u{fef4}\u{fe91}\u{feae}\u{fecc}\u{fedf}\u{627}",
            true,
        );
        let typed = "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}";
        assert_eq!(find_ordered(&text, typed, &order), vec![(0, text.len())]);
        let reversed: String = typed.chars().rev().collect();
        assert_eq!(
            find_ordered(&text, &reversed, &order),
            vec![],
            "the stored order typed as though it were the reading order is another word"
        );
        assert_eq!(
            find_ordered(&text, "\u{639}\u{631}\u{628}", &order),
            vec![(6, 15)],
            "part of the word, from inside the stored range"
        );
    }

    /// The same word stored in reading order — glyph by glyph to the left, or §14.8.2.5.3's
    /// `ReversedChars` read back — is found as typed, and its reversal is not.
    #[test]
    fn a_word_stored_in_reading_order_is_found_as_typed_and_not_reversed() {
        let typed = "\u{627}\u{644}\u{639}\u{631}\u{628}\u{64a}\u{629}";
        let (text, order) = page(typed, false);
        assert_eq!(find_ordered(&text, typed, &order), vec![(0, text.len())]);
        let reversed: String = typed.chars().rev().collect();
        assert_eq!(find_ordered(&text, &reversed, &order), vec![]);
        // A page whose positions decided nothing admits both, which is the cost of no evidence.
        assert_eq!(find(&text, &reversed), vec![(0, text.len())]);
    }

    /// A lam-alef ligature stored in display order: its alef is on the left, so it is compared
    /// alef first, and "سلام" shown as `ﻡﻼﺳ` is found.
    #[test]
    fn a_ligature_in_a_display_order_run_is_read_in_that_order() {
        let (text, order) = page("\u{fee1}\u{fefc}\u{feb3}", true);
        assert_eq!(
            find_ordered(&text, "\u{633}\u{644}\u{627}\u{645}", &order),
            vec![(0, text.len())]
        );
        let (text, order) = page("\u{feb3}\u{fefc}\u{fee1}", false);
        assert_eq!(
            find_ordered(&text, "\u{633}\u{644}\u{627}\u{645}", &order),
            vec![(0, text.len())],
            "and in reading order, lam first"
        );
    }

    /// Digits keep reading left to right inside a right-to-left line, which is Unicode Standard
    /// Annex #9's rule L2: "سنة 2024" displays as `2024 ةنس`, and a page that stored that is
    /// found by the reading order typed. A Latin word beside Arabic is found under both paragraph
    /// directions, because an untagged page states neither.
    #[test]
    fn digits_and_latin_inside_a_right_to_left_line_keep_their_own_order() {
        let (text, order) = page("2024 \u{629}\u{646}\u{633}", true);
        assert_eq!(
            find_ordered(&text, "\u{633}\u{646}\u{629} 2024", &order),
            vec![(0, text.len())]
        );
        let (text, order) = page("2024\u{629}\u{646}\u{633}", true);
        assert_eq!(
            find_ordered(&text, "\u{633}\u{646}\u{629}2024", &order),
            vec![(0, text.len())],
            "digits joined to the word are displayed to its left, still left to right"
        );
        let typed = "\u{639}\u{631}\u{628}\u{64a} pdf";
        for shown in [
            "\u{64a}\u{628}\u{631}\u{639} PDF",
            "PDF \u{64a}\u{628}\u{631}\u{639}",
        ] {
            let (text, order) = page(shown, true);
            assert_eq!(
                find_ordered(&text, typed, &order),
                vec![(0, text.len())],
                "{shown}"
            );
        }
    }

    /// A Latin ligature the readback states as one character is found by its two letters, and a
    /// presentation form typed into the bar is its letter.
    #[test]
    fn a_presentation_form_on_either_side_is_its_letters() {
        assert_eq!(find("\u{fb01}nd it", "find"), vec![(0, 5)]);
        let (text, order) = page("\u{629}\u{64a}", true);
        assert_eq!(
            find_ordered(&text, "\u{fef3}\u{fe94}", &order),
            vec![(0, text.len())]
        );
    }

    /// ADR 1477's rule, the same for every script: a mark the needle leaves off is not asked for,
    /// and a mark it states must be on the page.
    ///
    /// "كتب" finds "كَتَبَ" and "שלום" finds "שָׁלוֹם", and the range covers the marks after the last
    /// letter, so a highlight is over everything printed. The calibration is the other direction:
    /// a needle with a fatha does not find the bare word, nor a word whose mark is another.
    #[test]
    fn a_mark_the_needle_leaves_off_is_not_asked_for_and_one_it_states_is() {
        let vowelled = "\u{643}\u{64e}\u{62a}\u{64e}\u{628}\u{64e}";
        let bare = "\u{643}\u{62a}\u{628}";
        assert_eq!(find(vowelled, bare), vec![(0, vowelled.len())]);
        assert_eq!(find(vowelled, vowelled), vec![(0, vowelled.len())]);
        assert_eq!(find(bare, vowelled), vec![], "a stated mark is required");
        assert_eq!(
            find(vowelled, "\u{643}\u{64f}\u{62a}\u{628}"),
            vec![],
            "a damma is not a fatha"
        );
        assert_eq!(
            find(vowelled, "\u{643}\u{64e}\u{62a}\u{628}"),
            vec![(0, vowelled.len())],
            "the marks stated are asked for and the rest are not"
        );

        // Hebrew: shin, shin dot, qamats; lamed; vav, holam; final mem.
        let pointed = "\u{5e9}\u{5c1}\u{5b8}\u{5dc}\u{5d5}\u{5b9}\u{5dd}";
        assert_eq!(
            find(pointed, "\u{5e9}\u{5dc}\u{5d5}\u{5dd}"),
            vec![(0, pointed.len())]
        );

        // Latin by the same rule, and canonical equivalence on either side.
        assert_eq!(find("caf\u{e9}", "cafe"), vec![(0, 5)]);
        assert_eq!(find("cafe", "caf\u{e9}"), vec![]);
        assert_eq!(find("cafe\u{301}", "caf\u{e9}"), vec![(0, 6)]);
        assert_eq!(find("caf\u{e9}", "cafe\u{301}"), vec![(0, 5)]);
        assert_eq!(find("CAF\u{c9} noir", "caf\u{e9}"), vec![(0, 5)]);
    }

    /// Two marks on one letter compare by canonical ordering, not by the order a producer wrote
    /// them: a shadda and a fatha stored either way round are one text, and a needle naming the
    /// fatha alone finds both. A match does not start on a mark the needle does not state.
    #[test]
    fn marks_compare_in_canonical_order_and_a_match_starts_on_a_letter() {
        let fatha_first = "\u{628}\u{64e}\u{651}";
        let shadda_first = "\u{628}\u{651}\u{64e}";
        assert_eq!(find(fatha_first, shadda_first), vec![(0, 6)]);
        assert_eq!(find(shadda_first, fatha_first), vec![(0, 6)]);
        assert_eq!(find(shadda_first, "\u{628}\u{64e}"), vec![(0, 6)]);
        assert_eq!(
            find("\u{301}e", "e"),
            vec![(2, 3)],
            "the stray mark is not part of the match"
        );
    }

    /// A Devanagari vowel sign is a nonspacing mark of combining class zero: it spells the
    /// syllable, so a needle without it is another word (ADR 1477).
    #[test]
    fn a_vowel_sign_that_spells_its_syllable_is_a_letter() {
        // कुल, "total", and कल, "tomorrow".
        assert_eq!(find("\u{915}\u{941}\u{932}", "\u{915}\u{932}"), vec![]);
    }

    /// A line under a text matrix that mirrors it (`-1 0 0 1 x y Tm`): each glyph's box extends
    /// from its origin to the *left*, and a word shown in display order advances leftwards across
    /// the display. Its stored order is the producer's, so it is display order, and the needle is
    /// found as typed; read with a fixed quarter turn it would vote reading order and the reversed
    /// spelling would be found instead.
    #[test]
    fn a_mirrored_line_is_read_in_the_order_its_producer_stored() {
        let stored = "\u{628}\u{631}\u{639}";
        let placed: Vec<Placed> = stored
            .char_indices()
            .enumerate()
            .map(|(index, (at, character))| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "test code: three glyphs, exact in f32"
                )]
                let origin = 100.0 - index as f32 * 10.0;
                Placed {
                    span: at..at.saturating_add(character.len_utf8()),
                    quad: [
                        origin,
                        0.0,
                        origin - 10.0,
                        0.0,
                        origin - 10.0,
                        12.0,
                        origin,
                        12.0,
                    ],
                    presence: Presence::Shown,
                    vertical: false,
                    baseline: 0.0,
                    unpainted: false,
                }
            })
            .collect();
        let order = Order::of(stored, &placed, false);
        let typed = "\u{639}\u{631}\u{628}";
        assert_eq!(find_ordered(stored, typed, &order), vec![(0, stored.len())]);
        assert_eq!(
            find_ordered(stored, stored, &order),
            vec![],
            "the stored order typed as though it were the reading order is another word"
        );
    }

    /// Two right-to-left lines are two runs, each deciding its own order.
    #[test]
    fn each_line_decides_its_own_order() {
        let text = "\u{628}\u{627}\n\u{628}\u{627}";
        let quad = |left: f32, bottom: f32| {
            [
                left,
                bottom,
                left + 10.0,
                bottom,
                left + 10.0,
                bottom + 12.0,
                left,
                bottom + 12.0,
            ]
        };
        let placed = vec![
            Placed {
                span: 0..2,
                quad: quad(0.0, 100.0),
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
            Placed {
                span: 2..4,
                quad: quad(10.0, 100.0),
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
            Placed {
                span: 5..7,
                quad: quad(10.0, 80.0),
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
            Placed {
                span: 7..9,
                quad: quad(0.0, 80.0),
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
        ];
        let order = Order::of(text, &placed, false);
        // Typed "اب": the first line shows it in display order, the second in reading order.
        let typed = "\u{627}\u{628}";
        assert_eq!(find_ordered(text, typed, &order), vec![(0, 4)]);
        let other = "\u{628}\u{627}";
        assert_eq!(find_ordered(text, other, &order), vec![(5, 9)]);
    }

    /// `before hidden after` on one line, one code a character with a box ten units wide, the
    /// middle word on a layer that is off; the separator before it is the one `separate_text`
    /// wrote for it.
    fn hidden_middle() -> (String, Vec<Placed>) {
        let text = "before hidden after".to_owned();
        let placed = text
            .char_indices()
            .filter(|(_, character)| !character.is_whitespace())
            .map(|(at, _)| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "test code: a few dozen glyphs, exact in f32"
                )]
                let left = at as f32 * 10.0;
                Placed {
                    span: at..at.saturating_add(1),
                    quad: [left, 0.0, left + 10.0, 0.0, left + 10.0, 12.0, left, 12.0],
                    presence: if (7..13).contains(&at) {
                        Presence::HiddenByOptionalContent
                    } else {
                        Presence::Shown
                    },
                    vertical: false,
                    baseline: 0.0,
                    unpainted: false,
                }
            })
            .collect();
        (text, placed)
    }

    #[test]
    fn a_hidden_section_is_neither_pointed_at_nor_highlighted_nor_copied() {
        // ADR 7125's choice: what §8.11 hid, a pointer does not reach. The point over the middle
        // of `hidden` (byte 10, x 105) is nearest a shown glyph only at a hidden word's edge, so
        // it lands on the space after `before` or before `after`, never inside the section.
        let (text, placed) = hidden_middle();
        let landed = position_at(&placed, (105.0, 6.0)).expect("the page has shown text");
        assert!(
            !(7..13).contains(&landed),
            "a point over the hidden word lands outside it: {landed}"
        );
        assert!(!over_text(&placed, (105.0, 6.0)), "and it is not over text");
        assert!(over_text(&placed, (25.0, 6.0)), "while `before` is");
        // The whole line dragged: two runs, `before` and `after`, with nothing over the gap.
        let runs = quads_for(&placed, (0, text.len()));
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!(
            runs.iter().all(|run| run[2] <= 60.0 || run[0] >= 140.0),
            "{runs:?}"
        );
        let hidden = Hidden::of(&text, &placed);
        assert_eq!(hidden.text(&text, 0..text.len()), "before after");
        assert_eq!(
            hidden.text(&text, 0..6),
            "before",
            "a shown range is borrowed whole"
        );
        assert!(matches!(
            hidden.text(&text, 0..6),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn a_search_finds_nothing_hidden_and_reads_a_phrase_across_a_hidden_section() {
        let (text, placed) = hidden_middle();
        let order = Order::of(&text, &placed, false);
        assert_eq!(find_ordered(&text, "hidden", &order), Vec::new());
        assert_eq!(find_ordered(&text, "after", &order), vec![(14, 19)]);
        // The screen shows `before after`, and so does the search.
        assert_eq!(find_ordered(&text, "before after", &order), vec![(0, 19)]);
    }

    #[test]
    fn a_screen_reader_s_lines_leave_a_hidden_section_out() {
        // ADR 7149: a caret stands on no code §8.11 hid. The line is `before` and `after`'s
        // glyphs alone, and where the hidden bytes sat in the readback, `shown_before` counts
        // only what is left.
        let (text, placed) = hidden_middle();
        let lines = Glyphs::of(&placed).lines(&[(0, text.len())]);
        let spans: Vec<Range<usize>> = lines
            .iter()
            .flatten()
            .map(|(span, _)| span.clone())
            .collect();
        assert!(
            spans.iter().all(|span| !(7..13).contains(&span.start)),
            "{spans:?}"
        );
        assert_eq!(spans.len(), "beforeafter".len(), "{spans:?}");
        let hidden = Hidden::of(&text, &placed);
        assert_eq!(hidden.shown_before(0..text.len(), 6), 6);
        assert_eq!(hidden.shown_before(0..text.len(), 13), 6);
        assert_eq!(hidden.shown_before(0..text.len(), 14), 7);
        assert_eq!(hidden.shown_before(2..text.len(), 15), 6);
    }

    /// Three codes, `a`, `b` and `c`, each in the box given.
    fn three(quads: [[f32; 8]; 3]) -> Vec<Placed> {
        quads
            .into_iter()
            .enumerate()
            .map(|(at, quad)| Placed {
                span: at..at.saturating_add(1),
                quad,
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            })
            .collect()
    }

    /// An upright box whose lower left corner is at `(x, y)`.
    fn upright(x: f32, y: f32, width: f32, height: f32) -> [f32; 8] {
        [x, y, x + width, y, x + width, y + height, x, y + height]
    }

    /// ADR 9764: a line is one line whichever way it runs, right to left, down a column of
    /// §9.7.4.3's vertical writing, or along a baseline turned on the page. A caret had one line
    /// for every character of each.
    #[test]
    fn a_line_is_one_line_whichever_way_it_runs() {
        let turned = |y: f32| [100.0, y, 100.0, y + 6.0, 90.0, y + 6.0, 90.0, y];
        let halfway = |step: f32| {
            let along = |a: f32, b: f32| ((a - b) * 0.5_f32.sqrt(), (a + b) * 0.5_f32.sqrt());
            let corners = [
                along(step, 0.0),
                along(step + 6.0, 0.0),
                along(step + 6.0, 10.0),
                along(step, 10.0),
            ];
            let mut quad = [0.0; 8];
            for (place, corner) in quad.as_chunks_mut::<2>().0.iter_mut().zip(corners) {
                *place = [corner.0, corner.1];
            }
            quad
        };
        for (way, quads) in [
            (
                "left to right",
                [0.0, 6.0, 12.0].map(|x| upright(x, 0.0, 6.0, 10.0)),
            ),
            (
                "right to left",
                [12.0, 6.0, 0.0].map(|x| upright(x, 0.0, 6.0, 10.0)),
            ),
            (
                "downwards",
                // A box higher than the step, as a font's ascent and descent make it.
                [20.0, 10.0, 0.0].map(|y| upright(0.0, y, 10.0, 14.0)),
            ),
            ("a quarter turn", [0.0, 6.0, 12.0].map(turned)),
            ("an eighth of a turn", [0.0, 6.0, 12.0].map(halfway)),
        ] {
            let mut placed = three(quads);
            for code in &mut placed {
                code.vertical = way == "downwards";
            }
            let lines = Glyphs::of(&placed).lines(&[(0, 3)]);
            assert_eq!(lines.len(), 1, "{way}: {lines:?}");
        }
    }

    /// What is not one line stays apart: single characters of horizontal text under one another,
    /// however tightly they are set, and a line and the one it wraps to (ADR 9764).
    #[test]
    fn characters_a_line_apart_are_lines_of_their_own() {
        let stacked = three([20.0, 10.0, 0.0].map(|y| upright(0.0, y, 6.0, 10.0)));
        assert_eq!(Glyphs::of(&stacked).lines(&[(0, 3)]).len(), 3);
        let wrapped = three([
            upright(0.0, 14.0, 6.0, 10.0),
            upright(6.0, 14.0, 6.0, 10.0),
            upright(0.0, 0.0, 6.0, 10.0),
        ]);
        assert_eq!(Glyphs::of(&wrapped).lines(&[(0, 3)]).len(), 2);
    }

    /// ADR 9764: the ranges are read in the order they are given, and a code two of them share
    /// once.
    #[test]
    fn lines_follow_the_order_their_ranges_are_given_in() {
        let placed = three([0.0, 6.0, 12.0].map(|x| upright(x, 0.0, 6.0, 10.0)));
        let read: Vec<usize> = Glyphs::of(&placed)
            .lines(&[(2, 3), (0, 2), (1, 3)])
            .iter()
            .flatten()
            .map(|(span, _)| span.start)
            .collect();
        assert_eq!(read, [2, 0, 1]);
    }

    #[test]
    fn rendering_mode_three_is_not_hidden() {
        // §9.3.6's invisible text is shown content: its presence is `Shown`, whatever it draws.
        let (text, mut placed) = hidden_middle();
        for entry in &mut placed {
            entry.presence = Presence::Shown;
        }
        assert_eq!(Hidden::of(&text, &placed), Hidden::default());
        assert_eq!(quads_for(&placed, (0, text.len())).len(), 1);
    }

    /// On a page whose document makes no §14.8.1 claim, a hard hyphen at a line's end before a
    /// lowercase letter is a division, and the word is found by its own spelling, its range
    /// covering both halves (ADR 7825). The calibration: the claim keeps the hyphen; a hyphen
    /// inside a line, or before a capital, or a needle that states it, is compared as written;
    /// and a match never starts on the hyphen.
    #[test]
    fn a_hard_hyphen_at_a_line_end_divides_a_word_on_an_untagged_page() {
        let text = "trans-\nparency group";
        let untagged = Order::of(text, &[], false);
        let tagged = Order::of(text, &[], true);
        assert_eq!(find_ordered(text, "transparency", &untagged), vec![(0, 14)]);
        assert_eq!(
            find_ordered(text, "transparency group", &untagged),
            vec![(0, 20)]
        );
        assert_eq!(find_ordered(text, "transparency", &tagged), vec![]);
        assert_eq!(
            find_ordered(text, "trans-", &untagged),
            vec![(0, 6)],
            "a needle that states the hyphen is compared against it"
        );
        assert_eq!(
            find_ordered(text, "parency", &untagged),
            vec![(7, 14)],
            "a match starts on a letter, never on the hyphen before it"
        );
        let one_line = "well-known";
        assert_eq!(
            find_ordered(one_line, "wellknown", &Order::of(one_line, &[], false)),
            vec![],
            "a hyphen inside a line is the word's own"
        );
        let capital = "Hamburg-\nAltona";
        assert_eq!(
            find_ordered(capital, "hamburgaltona", &Order::of(capital, &[], false)),
            vec![],
            "a capital after the break begins a word of its own"
        );
    }

    /// A run stored in display order copies in reading order, with a number inside the run still
    /// reading left to right (Unicode Standard Annex #9's rule L2, applied back); a code whose
    /// text is two letters keeps them in its own order; and a run stored in reading order, or a
    /// page with no right-to-left run, copies as stored (ADR 7824).
    #[test]
    fn a_run_stored_in_display_order_is_copied_in_reading_order() {
        let typed = "\u{633}\u{644}\u{627}\u{645}";
        let displayed: String = typed.chars().rev().collect();
        let (text, order) = page(&displayed, true);
        let placed = placed_one_per_character(&text, true);
        assert_eq!(order.reading_text(&text, &placed, 0..text.len()), typed);

        // "ا 12 ب" displayed in a right-to-left line is `ب 12 ا`: the run is from its first
        // right-to-left glyph to its last, and the number inside it reads left to right.
        let stored = "\u{628} 12 \u{627}";
        let (text, order) = page(stored, true);
        let placed = placed_one_per_character(&text, true);
        assert_eq!(
            order.reading_text(&text, &placed, 0..text.len()),
            "\u{627} 12 \u{628}"
        );

        // One code reading back as lam and alef, shown left of a seen: the pair is one unit.
        let text = "\u{644}\u{627}\u{633}";
        let lam_alef = 0..4;
        let placed = vec![
            Placed {
                span: lam_alef,
                quad: [0.0, 0.0, 10.0, 0.0, 10.0, 12.0, 0.0, 12.0],
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
            Placed {
                span: 4..6,
                quad: [10.0, 0.0, 20.0, 0.0, 20.0, 12.0, 10.0, 12.0],
                presence: Presence::Shown,
                vertical: false,
                baseline: 0.0,
                unpainted: false,
            },
        ];
        let order = Order::of(text, &placed, false);
        assert_eq!(
            order.reading_text(text, &placed, 0..text.len()),
            "\u{633}\u{644}\u{627}"
        );

        let (text, order) = page(typed, false);
        let placed = placed_one_per_character(&text, false);
        assert_eq!(order.reading_text(&text, &placed, 0..text.len()), typed);
        let latin = "plain text";
        assert_eq!(
            Order::of(latin, &[], false).reading_text(latin, &[], 0..latin.len()),
            latin
        );
    }
}
