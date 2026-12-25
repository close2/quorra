//! The state a nested content stream begins in, as far as its walk reads it: what tells a walk
//! already made from one still owed (ISO 32000-2 §8.10.1, ADR 9584).
//!
//! §8.10.1 starts a form `XObject` in the graphics state in force at its `Do`, so one form invoked
//! twice may use two fonts, two rendering modes or two blending spaces without an operator of its
//! own. Every part of [`State`] a requirement's record is made from is therefore part of the key.
//!
//! **The text half is asked only of a stream that shows text.** A page invoking one icon under a
//! hundred marked-content identifiers begins it in a hundred states that differ in nothing the icon
//! reads, and walking it a hundred times would find what the first walk found.
//!
//! Two parts of [`State`] are left out, each because it changes no record inside the stream: the
//! transparency conditions, which mark the page at the `Do` itself, and the text leading, which
//! `Walk::clear_leading` follows on its own (ADR 3893).

use std::collections::BTreeMap;

use pdf_syntax::ObjectId;

use super::{
    Cmyk, Mark, MarkedIdentifier, Overprint, Selected, SpaceKind, State, Within, WrittenBy,
};

/// One nested stream on one page, begun in one painting state.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Visit {
    /// The zero-based index of the page, because a form placed on two pages puts its colours and
    /// its transparency on both.
    page: usize,
    /// The stream object.
    stream: ObjectId,
    /// Whether it was reached inside a soft mask's group, whose findings are taken back from the
    /// page (ADR 2994, ADR 3790).
    within: Within,
    /// Who wrote it (ADR 6686).
    written_by: WrittenBy,
    /// Whether its colour operators are ignored (§8.6.8).
    uncoloured: bool,
    /// The stroking and non-stroking component counts of the spaces it begins in, which its
    /// colour operators are judged against (ADR 4111).
    components: (Option<usize>, Option<usize>),
    /// What kind of space each side paints in, stroking first.
    selected: (Selected, Selected),
    /// Which CMYK space each side is, stroking first.
    cmyk: (Cmyk, Cmyk),
    /// §8.6.7's overprint parameters.
    overprint: Overprint,
    /// §11.3.4's blending space: its kind, and its profile's object.
    blending: (Option<SpaceKind>, Option<ObjectId>),
}

impl Visit {
    /// The key of `stream` begun on `page` in `state`.
    pub(super) fn of(page: usize, stream: ObjectId, state: &State) -> Self {
        Self {
            page,
            stream,
            within: state.within,
            written_by: state.written_by,
            uncoloured: state.uncoloured,
            components: (state.spaces.stroke, state.spaces.fill),
            selected: (state.stroke, state.fill),
            cmyk: (state.stroke_cmyk, state.fill_cmyk),
            overprint: state.overprint,
            blending: (
                state.blending.kind,
                state
                    .blending
                    .profile
                    .as_ref()
                    .and_then(|profile| profile.id),
            ),
        }
    }
}

/// The part of a starting state only a text-showing operator reads.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TextStart {
    /// The font resource's name.
    font: Option<Vec<u8>>,
    /// The font a `gs` set, by its object and the graphics state's name.
    font_set_by_gs: Option<(Option<ObjectId>, Vec<u8>)>,
    /// §9.3.6's text rendering mode.
    mode: i64,
    /// Whether a character spacing and a word spacing are in force.
    spaced: (bool, bool),
    /// Whether an open marked-content sequence settles §14.9.4's question for what it encloses.
    settled: bool,
    /// Whether one of them was read to state the replacement text.
    replaced: bool,
    /// The marked-content identifiers open, outermost first.
    enclosing: Vec<MarkedIdentifier>,
}

impl TextStart {
    /// The text half of `state`, under the marked-content sequences open at the invocation.
    pub(super) fn of(state: &State, marks: &[Mark]) -> Self {
        Self {
            font: state.font.clone(),
            font_set_by_gs: state
                .font_set_by_gs
                .as_ref()
                .map(|(_, id, name)| (*id, name.clone())),
            mode: state.mode,
            spaced: (state.char_spaced, state.word_spaced),
            settled: marks.iter().any(|mark| mark.settles),
            replaced: marks.iter().any(|mark| mark.replaces),
            enclosing: marks.iter().filter_map(|mark| mark.identifier).collect(),
        }
    }
}

/// What the walks of one [`Visit`] found out about it.
pub(super) struct Visited {
    /// Whether the stream, or one it invokes, shows text. True while its first walk stands, since
    /// a stream that invokes itself is asked before the answer is known.
    pub(super) shows_text: bool,
    /// Each text state it was begun in, with its record in `Survey::streams` where one was kept.
    pub(super) begun: BTreeMap<TextStart, Option<usize>>,
}

/// Whether an earlier walk of a stream found what one begun in another state would.
pub(super) enum Answer {
    /// It did, and this is its record in `Survey::streams`, where it kept one.
    Walked(Option<usize>),
    /// None did: the stream is owed a walk in this state.
    Owed,
}

impl Visited {
    /// Whether one of these walks answers for a start in `state` under `marks`.
    pub(super) fn answers(&self, state: &State, marks: &[Mark]) -> Answer {
        let record = if self.shows_text {
            self.begun.get(&TextStart::of(state, marks))
        } else {
            self.begun.values().next()
        };
        record.map_or(Answer::Owed, |record| Answer::Walked(*record))
    }
}
