//! A content stream that invokes itself: which round of it is the one before over again, which is
//! another, and how many rounds a page may ask for.
//!
//! # What the standard says of one
//!
//! ISO 32000-2 §8.10.1 says what a form is each time it is painted:
//!
//! > A form XObject may be painted multiple times -either on several pages or at several locations
//! > on the same page -and produces the same results each time, subject only to the graphics state
//! > at the time it is invoked.
//!
//! So a form invoked inside itself in the graphics state it was begun in would have to hold its own
//! results as a part of themselves: the description never ends, and the clause gives it no picture.
//! Such a round is not entered. One invoked inside itself in *another* state is another picture, and
//! the clause gives it: smaller, further along, in another colour, or ended by the clip its own
//! `/BBox` makes narrower each time. No clause forbids it, and every round is drawn (ADR 0793).
//!
//! # What is compared
//!
//! Every parameter of the state that a mark or an invocation can read, the matrix and the clip among
//! them ([`Interpreter::begins_alike`]), with whether §8.6.8 has colour operators ignored and whether
//! optional content hides the stream. **What cannot be told alike is taken for another state**: a
//! wrong "alike" loses marks the page asks for, and a wrong "another" costs one more round of a
//! number that is bounded below. Everything a stream *names* is found in its own resources or the
//! page's, which the stream decides ([`NestedContent::identity`]).
//!
//! A tiling pattern's cell is compared as what it is, a figure that §8.7.3.1 has at every site of a
//! lattice: begun at another site of the same one it is the same figure, and what the painted area
//! leaves of either is no part of it ([`Comparison::cells`]).
//!
//! # What ends the rest
//!
//! A stream that comes back in ever new states has as many rounds as its author likes: two
//! invocations in one form are two to the power of the depth. [`Rounds`] counts them for the page.
//! Annex C's Table C.1 leaves nested objects to the processor ("PDF processors may implement
//! recursive algorithms which may cause issues for excessively nested constructs"). A chain that
//! never forks is bounded by `MAX_FORM_DEPTH` alone and is never counted out.
//!
//! Either way the round not entered is named, as `Unsupported::NestingCycle` (ADR 10506).

use std::rc::Rc;
use std::sync::Arc;

use pdf_render::{Clip, ClipId, DisplayList, Rect, SoftMaskId, Transform};

use super::colour::SolidSource;
use super::pattern::{PatternPaint, TintSource};
use super::reader::NestedContent;
use super::{GraphicsState, Interpreter, MAX_FORM_DEPTH};

/// How many rounds a page may ask for beyond the ones its chains have by [`MAX_FORM_DEPTH`].
///
/// Reading that many small forms takes well under a second. The files that asked for more forked at
/// every round, which has no end to wait for.
const FORKED_ROUNDS: u64 = 8_192;

/// How many clips and patterns one comparison of two states looks at. Two states that need more to
/// be told alike count as two.
const MOST_COMPARED: usize = 512;

/// How many commands a soft mask may hold and still be compared with another.
const MOST_MASK_COMMANDS: usize = 1_024;

/// One content stream being run, as [`Interpreter::chain`] keeps it.
#[derive(Debug, Clone)]
pub(super) struct Running {
    /// Which stream it is, where it is one of the document's ([`NestedContent::identity`]).
    pub(super) stream: Option<usize>,
    /// The graphics state it was begun in, shared with the patterns it selects (§8.7.3.1).
    state: Rc<GraphicsState>,
    /// What it was begun under besides.
    circumstance: Circumstance,
}

/// What decides a stream's marks and is no parameter of the graphics state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Circumstance {
    /// Whether §8.6.8 has the colour operators ignored, by either of its two circumstances.
    uncoloured: (bool, bool),
    /// Whether optional content hides the stream (§8.11).
    hidden: bool,
    /// The steps of the lattice it is a cell of, where the stream is a tiling pattern's.
    lattice: Option<(f32, f32)>,
}

/// The rounds a page has asked for: streams run inside themselves, each in another state.
///
/// Every stream begun outside any round brings a whole chain's worth of them, so a page that places
/// a self-invoking form ten thousand times has every round of every one, however many the page
/// holds. Only a chain that forks round by round asks for more than its streams bring, and
/// [`FORKED_ROUNDS`] is what those have between them.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Rounds {
    /// How many rounds are being run now, one inside the other.
    open: usize,
    /// How many streams were begun with no round open.
    outside: u64,
    /// How many rounds were begun.
    begun: u64,
}

impl Rounds {
    /// Whether the page has had every round it may ask for.
    pub(super) const fn are_spent(self) -> bool {
        let brought = self.outside.saturating_mul(MAX_FORM_DEPTH as u64);
        self.begun >= FORKED_ROUNDS.saturating_add(brought)
    }

    /// Whether a page read in pieces, each counting for itself, may have had a round that the page
    /// read whole would not have (`super::divide`).
    pub(super) const fn may_differ_when_divided(self) -> bool {
        self.begun >= FORKED_ROUNDS
    }

    /// The count of this piece of a page and the next.
    pub(super) const fn joined(self, next: Self) -> Self {
        Self {
            open: self.open,
            outside: self.outside.saturating_add(next.outside),
            begun: self.begun.saturating_add(next.begun),
        }
    }

    /// Counts a stream about to be run, `again` where it is a round.
    pub(super) const fn enter(&mut self, again: bool) {
        if again {
            self.begun = self.begun.saturating_add(1);
            self.open = self.open.saturating_add(1);
        } else if self.open == 0 {
            self.outside = self.outside.saturating_add(1);
        }
    }

    /// The stream [`Self::enter`] counted has ended.
    pub(super) const fn leave(&mut self, again: bool) {
        if again {
            self.open = self.open.saturating_sub(1);
        }
    }
}

impl Running {
    /// `content` about to be run from `state` under `circumstance`.
    pub(super) fn new(
        content: &NestedContent,
        state: Rc<GraphicsState>,
        circumstance: Circumstance,
    ) -> Self {
        Self {
            stream: content.identity(),
            state,
            circumstance,
        }
    }
}

impl Interpreter<'_> {
    /// What a stream started now is begun under besides its graphics state, `lattice` being the
    /// steps of the tiling it is the cell of, if it is one.
    pub(super) fn circumstance(&self, lattice: Option<(f32, f32)>) -> Circumstance {
        Circumstance {
            uncoloured: (self.uncoloured, self.shape_only_glyph),
            hidden: self.is_hidden(),
            lattice,
        }
    }

    /// Whether `stream` is being run already, however it was begun.
    pub(super) fn is_inside(&self, stream: usize) -> bool {
        self.chain
            .iter()
            .any(|running| running.stream == Some(stream))
    }

    /// Whether `stream` is being run already and was begun in `state` under `circumstance`, so that
    /// running it again would close a chain on itself.
    pub(super) fn closes_a_chain(
        &self,
        stream: usize,
        state: &GraphicsState,
        circumstance: Circumstance,
    ) -> bool {
        // From the innermost out: where a chain closes, it is most often on the round before.
        self.chain.iter().rev().any(|running| {
            running.stream == Some(stream) && self.begins_alike(running, state, circumstance)
        })
    }

    /// Whether `running` was begun as a stream started in `state` under `circumstance` is begun.
    pub(super) fn begins_alike(
        &self,
        running: &Running,
        state: &GraphicsState,
        circumstance: Circumstance,
    ) -> bool {
        let mut comparison = Comparison {
            list: &self.list,
            left: MOST_COMPARED,
        };
        running.circumstance == circumstance
            && match circumstance.lattice {
                Some(steps) => comparison.cells(&running.state, state, steps),
                None => comparison.states(&running.state, state),
            }
    }

    /// Whether the clip of `state` admits nothing, so that no mark made from it lands (§8.5.4).
    ///
    /// Inside a tiling cell only the clips the cell itself made are asked. The one interpretation a
    /// cell gets is at one site of §8.7.3.1's lattice and is copied to the others (ADR 0430), and
    /// what the painted area leaves of that site says nothing about them. The cell's own clips are
    /// displaced with its marks, so where those meet nowhere nothing lands at any site.
    pub(super) fn is_clipped_away(&mut self, state: &GraphicsState) -> bool {
        let Some(clip) = state.clip else {
            return false;
        };
        if self.tiling_cells_running == 0 {
            return self.clip_extent(clip).is_none();
        }
        let mut region: Option<Rect> = None;
        let mut at = Some(clip);
        while at != self.cell_region {
            let Some(stated) = at.and_then(|id| self.list.clip(id)) else {
                return false;
            };
            let bounds = stated
                .path
                .hull()
                .map(|hull| hull.mapped(stated.transform))
                .and_then(|bounds| match region {
                    None => Some(bounds),
                    Some(region) => region.intersection(bounds),
                });
            if bounds.is_none() {
                return true;
            }
            region = bounds;
            at = stated.parent;
        }
        false
    }
}

/// One comparison of two graphics states, with what is left of [`MOST_COMPARED`].
struct Comparison<'a> {
    /// The list whose clips and soft masks the states name.
    list: &'a DisplayList,
    /// How many more clips and patterns are looked at.
    left: usize,
}

impl Comparison<'_> {
    /// Takes one more look, or says there is none left.
    fn look(&mut self) -> bool {
        match self.left.checked_sub(1) {
            Some(left) => {
                self.left = left;
                true
            }
            None => false,
        }
    }

    /// Whether a stream begun in `one` makes the marks it makes begun in `two`.
    #[expect(
        clippy::float_cmp,
        reason = "a parameter set to the same number is the same, and one a rounding apart is another state"
    )]
    fn states(&mut self, one: &GraphicsState, two: &GraphicsState) -> bool {
        one.transform == two.transform
            && one.blend == two.blend
            && one.fill_alpha == two.fill_alpha
            && one.stroke_alpha == two.stroke_alpha
            && self.carried(one, two)
            && self.clips(one.clip, two.clip)
            && self.masks(one.soft_mask, two.soft_mask)
    }

    /// Whether a tiling pattern's cell begun in `one` is the figure it is begun in `two`, on a lattice
    /// of `steps`. The clip is not asked: the painted area cuts the finished tiling (§8.7.3.1) and is
    /// no part of the figure. Nor are the parameters §11.6.7 initialises, alike in every cell.
    fn cells(&mut self, one: &GraphicsState, two: &GraphicsState, steps: (f32, f32)) -> bool {
        are_sites_of_one_lattice(one.transform, two.transform, steps) && self.carried(one, two)
    }

    /// Whether the two agree in what a tiling pattern's cell takes from the state its parent stream
    /// began with: all but the matrix, which the pattern has of its own, the clip and the parameters
    /// §11.6.7 initialises.
    ///
    /// The current colour spaces are asked beside the colours. Selecting one sets the colour
    /// (§8.6.8), but the colour compared is the one it comes to on this device, and two spaces may
    /// begin at one: `sc` then reads its operand in the space, and what is painted into a group of
    /// other components or over another ink is converted from the source.
    fn carried(&mut self, one: &GraphicsState, two: &GraphicsState) -> bool {
        one.fill == two.fill
            && one.stroke_colour == two.stroke_colour
            && one.stroke == two.stroke
            && one.intent == two.intent
            && one.use_black_pt_comp == two.use_black_pt_comp
            && one.smoothness == two.smoothness
            && one.overprint_stroking == two.overprint_stroking
            && one.overprint_filling == two.overprint_filling
            && one.overprint_mode == two.overprint_mode
            && one.alpha_is_shape == two.alpha_is_shape
            && one.transfer.is_that_of(&two.transfer)
            && match (&one.black_generation, &two.black_generation) {
                (None, None) => true,
                (Some(one), Some(two)) => Arc::ptr_eq(one, two),
                _ => false,
            }
            && one.text.sets_as(&two.text)
            && one.fill_tints == two.fill_tints
            && one.stroke_tints == two.stroke_tints
            && sources(one.fill_source.as_ref(), two.fill_source.as_ref())
            && sources(one.stroke_source.as_ref(), two.stroke_source.as_ref())
            && match (&one.pattern_tint, &two.pattern_tint) {
                (None, None) => true,
                (Some(one), Some(two)) => Rc::ptr_eq(one, two) || one.is_that_of(two),
                _ => false,
            }
            && one.fill_space.is_that_of(&two.fill_space)
            && one.stroke_space.is_that_of(&two.stroke_space)
            && self.patterns(one.fill_pattern.as_ref(), two.fill_pattern.as_ref())
            && self.patterns(one.stroke_pattern.as_ref(), two.stroke_pattern.as_ref())
    }

    /// Whether two current colours are one pattern: the same cell, placed alike, poured in the same
    /// tint and begun alike, as deep as patterns were begun under patterns.
    fn patterns(&mut self, one: Option<&PatternPaint>, two: Option<&PatternPaint>) -> bool {
        match (one, two) {
            (None, None) => true,
            (Some(PatternPaint::Shading(one)), Some(PatternPaint::Shading(two))) => {
                Rc::ptr_eq(one, two) || one.is_that_of(two)
            }
            (Some(PatternPaint::Tiling(one)), Some(PatternPaint::Tiling(two))) => {
                Rc::ptr_eq(one, two)
                    || (self.look()
                        && one.content.identity().is_some()
                        && one.content.identity() == two.content.identity()
                        && one.to_page == two.to_page
                        && tints(one.tint.as_deref(), two.tint.as_deref())
                        && (Rc::ptr_eq(&one.starts_from, &two.starts_from)
                            || self.carried(&one.starts_from, &two.starts_from)))
            }
            _ => false,
        }
    }

    /// Whether two clips admit one region, as far as their paths say: a clip is the intersection of
    /// its chain (§8.5.4), so the same paths stated again change nothing.
    ///
    /// A clip is made after the one it is made inside, so the later of two is never above the
    /// earlier, and stepping up from the later until the two meet finds what each has of its own.
    fn clips(&mut self, one: Option<ClipId>, two: Option<ClipId>) -> bool {
        let (mut left, mut right) = (one, two);
        while left != right {
            if !self.look() {
                return false;
            }
            let (later, other) = if left > right {
                (&mut left, two)
            } else {
                (&mut right, one)
            };
            let Some(clip) = later.and_then(|id| self.list.clip(id)) else {
                return false;
            };
            if !self.is_among(clip, other) {
                return false;
            }
            *later = clip.parent;
        }
        true
    }

    /// Whether `clip`'s own path is one of those the chain from `at` intersects.
    fn is_among(&mut self, clip: &Clip, mut at: Option<ClipId>) -> bool {
        while let Some(stated) = at.and_then(|id| self.list.clip(id)) {
            if stated.transform == clip.transform
                && stated.fill_rule == clip.fill_rule
                && stated.path == clip.path
            {
                return true;
            }
            if !self.look() {
                return false;
            }
            at = stated.parent;
        }
        false
    }

    /// Whether two soft masks mask alike. Each `gs` evaluates its mask anew, so a mask stated again
    /// is another entry of the list's table holding the same commands.
    fn masks(&self, one: Option<SoftMaskId>, two: Option<SoftMaskId>) -> bool {
        if one == two {
            return true;
        }
        let mask = |id: Option<SoftMaskId>| id.and_then(|id| self.list.soft_mask(id));
        match (mask(one), mask(two)) {
            (Some(one), Some(two)) => one.commands.len() <= MOST_MASK_COMMANDS && one == two,
            _ => false,
        }
    }
}

/// Whether `one` and `two` place a cell at two sites of the lattice either of them spans with
/// `steps`: they differ by a whole number of steps each way, as closely as the arithmetic that made
/// them can say.
fn are_sites_of_one_lattice(one: Transform, two: Transform, steps: (f32, f32)) -> bool {
    if one == two {
        return true;
    }
    if (one.a, one.b, one.c, one.d) != (two.a, two.b, two.c, two.d) {
        return false;
    }
    let column = (
        f64::from(one.a) * f64::from(steps.0),
        f64::from(one.b) * f64::from(steps.0),
    );
    let row = (
        f64::from(one.c) * f64::from(steps.1),
        f64::from(one.d) * f64::from(steps.1),
    );
    let apart = (
        f64::from(two.e) - f64::from(one.e),
        f64::from(two.f) - f64::from(one.f),
    );
    let area = column.0 * row.1 - column.1 * row.0;
    let columns = ((apart.0 * row.1 - apart.1 * row.0) / area).round();
    let rows = ((column.0 * apart.1 - column.1 * apart.0) / area).round();
    let left = (
        (columns * column.0 + rows * row.0 - apart.0).abs(),
        (columns * column.1 + rows * row.1 - apart.1).abs(),
    );
    // Both translations were composed in single precision, so each is off by a few units in its
    // last place. A singular matrix gives no number here, which is within nothing.
    let within = |left: f64, one: f32, two: f32| {
        left <= f64::from(one.abs().max(two.abs()).max(1.0)) * f64::from(f32::EPSILON) * 8.0
    };
    within(left.0, one.e, two.e) && within(left.1, one.f, two.f)
}

/// Whether two uncoloured patterns are poured in one tint.
fn tints(one: Option<&TintSource>, two: Option<&TintSource>) -> bool {
    match (one, two) {
        (None, None) => true,
        (Some(one), Some(two)) => one.is_that_of(two),
        _ => false,
    }
}

/// Whether two current colours were selected as one colour of one space. One nobody selected is the
/// black of `DeviceGray` a page begins with (§8.4.1's Table 51).
fn sources(one: Option<&SolidSource>, two: Option<&SolidSource>) -> bool {
    match (one, two) {
        (None, None) => true,
        (Some(one), Some(two)) => one.is_that_of(two),
        (None, Some(selected)) | (Some(selected), None) => {
            selected.is_that_of(&SolidSource::Gray(0.0))
        }
    }
}
