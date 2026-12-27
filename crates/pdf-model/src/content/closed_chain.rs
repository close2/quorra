//! A content stream that invokes itself: what "itself" is, so that the chain is cut where it
//! closes and no other nesting is touched.
//!
//! # What the standard says of one
//!
//! ISO 32000-2 §8.10.1 says what a form is each time it is painted:
//!
//! > A form XObject may be painted multiple times -either on several pages or at several locations
//! > on the same page -and produces the same results each time, subject only to the graphics state
//! > at the time it is invoked.
//!
//! So a form invoked inside itself, in the graphics state it was begun in, would have to hold its
//! own results as a part of themselves: the description never ends, and the clause gives it no
//! picture. Annex C's Table C.1 leaves nested objects to the processor ("PDF processors may
//! implement recursive algorithms which may cause issues for excessively nested constructs"), and
//! §9.6.4 says the same of a glyph description that reaches itself. This reader draws what the
//! stream paints outside itself, leaves the invocation that closes the chain undrawn, and says so
//! by name (`Unsupported::NestingCycle`, ADR 10506).
//!
//! # Why the state is asked, and which of it
//!
//! A stream met again further down is not always itself. A form filling with the colour in force,
//! under a tiling pattern whose cell invokes that form in black, is on the chain twice and ends
//! (ADR 0793): the second time it fills with black, and nothing invokes it a third. What decides
//! whether a chain ends is which streams each stream goes on to invoke, and that is a function of
//! the stream and of the part of the graphics state that can name another stream or silence one:
//!
//! - the tiling patterns selected as the colours, whose cells a mark runs (§8.7.3.1), with the
//!   colours those cells begin in;
//! - the Type 3 font selected, whose descriptions a show runs (§9.6.4), and whether the text state
//!   shows anything;
//! - whether §8.6.8 has the colour operators ignored, and whether optional content hides the
//!   stream.
//!
//! Everything a stream *names* is found in its own resources or the page's, which the stream
//! decides ([`NestedContent::identity`]). The rest of the state — the CTM, the clip, a colour, a
//! width — changes what a mark looks like and never which stream runs next, so a chain that closes
//! with those moved is as endless as one that closes with them still. A form drawing a smaller copy
//! of itself is one: it is drawn once.
//!
//! # What it buys
//!
//! A form placing itself twice was read to `MAX_FORM_DEPTH` along every path, 2^64 readings of a
//! file of 700 bytes. Cut where it closes, it is read once.

use std::sync::Arc;

use super::font::Font;
use super::pattern::PatternPaint;
use super::reader::NestedContent;
use super::{GraphicsState, Interpreter};

/// One content stream being run, as [`Interpreter::chain`] keeps it.
#[derive(Debug, Clone)]
pub(super) struct Running {
    /// Which stream it is, where it is one of the document's ([`NestedContent::identity`]).
    pub(super) stream: Option<usize>,
    /// What it was begun under.
    begun: Begun,
}

/// The part of the graphics state that decides which streams a content stream goes on to invoke.
#[derive(Debug, Clone)]
pub(super) struct Begun {
    /// The non-stroking colour's pattern.
    fill: Selected,
    /// The stroking colour's.
    stroke: Selected,
    /// The Type 3 font in force. Another font's glyphs are no content streams.
    glyphs: Option<Arc<crate::type3::Type3Font>>,
    /// Whether text shown paints: a size of zero and rendering modes 3 and 7 paint no glyph.
    shows: bool,
    /// Whether §8.6.8 has the colour operators ignored, by either of its two circumstances.
    uncoloured: (bool, bool),
    /// Whether optional content hides the stream (§8.11).
    hidden: bool,
}

/// What a current colour runs when a mark is painted in it.
#[derive(Debug, Clone, Copy)]
enum Selected {
    /// No content stream: a colour, or a shading pattern.
    Nothing,
    /// A tiling pattern's cell, and the cells of the patterns that cell begins with as its own two
    /// colours. **Two levels and no more**: each `scn` in a stream begun under a pattern makes a
    /// pattern that remembers that one, so a chain that closes can still grow this memory for ever,
    /// and a question that followed it down would never find the chain closed.
    Cell {
        /// The cell's content stream.
        stream: Option<usize>,
        /// The content streams of the patterns the cell begins with.
        begins_with: [Option<usize>; 2],
    },
}

impl Selected {
    /// What `pattern` runs.
    fn of(pattern: Option<&PatternPaint>) -> Self {
        let Some(PatternPaint::Tiling(tiling)) = pattern else {
            return Self::Nothing;
        };
        let begins = &tiling.starts_from;
        let stream = |pattern: &Option<PatternPaint>| match pattern {
            Some(PatternPaint::Tiling(inner)) => inner.content.identity(),
            _ => None,
        };
        Self::Cell {
            stream: tiling.content.identity(),
            begins_with: [stream(&begins.fill_pattern), stream(&begins.stroke_pattern)],
        }
    }

    /// Whether the two run the same streams. A cell that is no stream of the document's is like
    /// none, itself included: it cannot be told from another.
    fn is_like(self, other: Self) -> bool {
        match (self, other) {
            (Self::Nothing, Self::Nothing) => true,
            (
                Self::Cell {
                    stream: Some(one),
                    begins_with: under_one,
                },
                Self::Cell {
                    stream: Some(two),
                    begins_with: under_two,
                },
            ) => one == two && under_one == under_two,
            _ => false,
        }
    }
}

impl Begun {
    /// Whether a stream begun under each goes on to invoke the same streams.
    pub(super) fn is_like(&self, other: &Self) -> bool {
        self.fill.is_like(other.fill)
            && self.stroke.is_like(other.stroke)
            && self.shows == other.shows
            && self.uncoloured == other.uncoloured
            && self.hidden == other.hidden
            && match (&self.glyphs, &other.glyphs) {
                (None, None) => true,
                (Some(one), Some(two)) => Arc::ptr_eq(one, two) || one.has_the_glyphs_of(two),
                _ => false,
            }
    }
}

impl Running {
    /// `content` about to be run under `begun`.
    pub(super) fn new(content: &NestedContent, begun: Begun) -> Self {
        Self {
            stream: content.identity(),
            begun,
        }
    }

    /// Whether this is `stream`, begun as `begun` begins it.
    pub(super) fn is(&self, stream: usize, begun: &Begun) -> bool {
        self.stream == Some(stream) && self.begun.is_like(begun)
    }
}

impl Interpreter<'_> {
    /// What a stream started in `state` now is begun under.
    pub(super) fn begun(&self, state: &GraphicsState) -> Begun {
        Begun {
            fill: Selected::of(state.fill_pattern.as_ref()),
            stroke: Selected::of(state.stroke_pattern.as_ref()),
            glyphs: match &state.text.font {
                Some(Font::Type3(font)) => Some(Arc::clone(font)),
                _ => None,
            },
            shows: state.text.size != 0.0 && !matches!(state.text.render_mode, 3 | 7),
            uncoloured: (self.uncoloured, self.shape_only_glyph),
            hidden: self.is_hidden(),
        }
    }

    /// Whether running `content` under `begun` would close a chain on itself.
    pub(super) fn closes_a_chain(&self, content: &NestedContent, begun: &Begun) -> bool {
        content
            .identity()
            .is_some_and(|stream| self.is_running(stream, begun))
    }

    /// Whether `stream` is being run already, and was begun as `begun` begins it.
    pub(super) fn is_running(&self, stream: usize, begun: &Begun) -> bool {
        self.chain.iter().any(|running| running.is(stream, begun))
    }
}
