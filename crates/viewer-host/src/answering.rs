//! The viewer a window asks, wherever that viewer lives (ADR 5069).
//!
//! A window on this boundary asks two kinds of thing of the viewer holding its document: it sends
//! [`viewer_core::Command`]s, which already travel by value and cross the confined worker's pipe
//! as they are, and it asks [`Query`]s, which [`viewer_core::Viewer::query`] answers by lending
//! from the viewer itself. The second is what tied every window to a viewer in its own process:
//! [`crate::native_window::NativeWindow`] read `WindowState::viewer`, and a window whose document
//! is behind a pipe has no `Viewer` to lend from.
//!
//! [`Answering`] is that question and nothing else, so a window's decisions can be written once
//! against it: the in-process [`viewer_core::Viewer`] answers it directly, and a confined window
//! answers it from what its worker last said. **The second answers late, not wrongly**: it holds
//! the answers that crossed with the last exchange, so a repaint reads the page as the worker
//! last described it, which is the page the window is showing — the frame crossed in the same
//! exchange. A question nobody asked the worker is [`Answer::None`], the answer the in-process
//! viewer gives where it has nothing to say.
//!
//! What is decided against it here, once for every window: the four shapes the chrome layer
//! draws ([`marked`]). The copy's guard is [`crate::copying::copy_command`], the search's
//! sentences are [`crate::finding`], and what is under the pointer is [`crate::Under::at`] and
//! [`crate::form::field_at`], asked about the pointer's point (ADR 5101).

use pdf_model::restriction::Operation;
use pdf_syntax::ObjectId;
use viewer_core::{Answer, Command, Holding, Query, Viewer};
use viewer_seat::Seat;

use crate::keys::{Decided, SELECT_FIRST};

pub use viewer_seat::NotYet;

/// A viewer a window can ask questions of: in this process, or behind a confined worker's pipe.
///
/// [`Self::ask`] is the one a host writes, so a host that does not say what it knows does not compile,
/// and [`Self::query`] says what it says wherever it says something (ADR 10459).
pub trait Answering {
    /// What the viewer answers to `query`: "there is nothing" is an [`Answer::None`], and "nobody has
    /// said yet" is [`NotYet`].
    ///
    /// A viewer in this process always knows. Whoever answers for a viewer behind a pipe never waits
    /// in here for the worker: a window's thread returns from every question at once.
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not been heard on this question since what it is about last
    /// changed.
    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet>;

    /// [`Self::ask`] for an asker to whom a silence and [`Answer::None`] are the same, which is one
    /// that draws the answer and draws it again when it comes.
    ///
    /// A viewer that keeps what it answered last says that, where the window still shows what it was said of
    /// ([`Seat::query`]): a control taken down for a moment has lost the keyboard for good (ADR 11642).
    fn query(&self, query: Query<'_>) -> Answer<'_> {
        self.ask(query).unwrap_or(Answer::None)
    }

    /// Whether [`Self::ask`] would answer `query` now, for an asker that has to wait for the answer
    /// before it begins something and reads it only afterwards.
    ///
    /// A viewer in this process says so without answering, which for a page is the work of reading it.
    fn knows(&self, query: Query<'_>) -> bool {
        self.ask(query).is_ok()
    }

    /// What page `page` of the print that was granted would leave out, said of every page of a job before
    /// its first is drawn ([`Seat::print_losses`]).
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not said, which is not that nothing is left out.
    fn print_losses(&self, page: usize) -> Result<Vec<String>, NotYet> {
        Ok(match self.ask(Query::PrintPage(page))? {
            Answer::PrintPage(printed) => printed.losses(),
            _ => Vec::new(),
        })
    }

    /// Whether the reader's level refuses `operation` outright, on `annotation` where one is named, so
    /// that a menu can leave out what would only be refused ([`Viewer::refuses`]).
    ///
    /// Said of what is **known**: a viewer behind a pipe answers `false`, and the refusal is then said when
    /// the command is chosen, as it is for a key.
    fn refuses(&self, _operation: Operation, _annotation: Option<ObjectId>) -> bool {
        false
    }

    /// Which signature is shown at `holding` ([`Viewer::signature`]); none from a viewer that cannot
    /// say.
    fn signature(&self, _holding: Holding) -> Option<usize> {
        None
    }

    /// The link `holding` names: the one under a point, or this annotation where it is one.
    ///
    /// A viewer behind a pipe says only whether a link is somewhere, so here a point has none that can be
    /// named, and an annotation is one where the middle of the focused rectangle is.
    fn link(&self, holding: Holding) -> Option<ObjectId> {
        let Holding::Object(object) = holding else {
            return None;
        };
        let Answer::Focus {
            object: focused,
            quad,
        } = self.query(Query::Focus)
        else {
            return None;
        };
        let (left, top, wide, tall) = crate::geometry::bounds(quad);
        let middle = (left + wide / 2.0, top + tall / 2.0);
        let over = matches!(self.query(Query::LinkAt(middle)), Answer::Link(true));
        (focused == object && over).then_some(object)
    }
}

/// What a window says of a key, a menu entry or an act that would have been decided out of an answer it
/// does not have yet.
pub const NOT_ANSWERED_YET: &str = "the document is still being read, so nothing was done; \
                                    try this again in a moment";

impl Answering for Seat {
    fn signature(&self, holding: Holding) -> Option<usize> {
        Seat::signature(self, holding)
    }

    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Seat::ask(self, query)
    }

    fn query(&self, query: Query<'_>) -> Answer<'_> {
        Seat::query(self, query)
    }

    fn knows(&self, query: Query<'_>) -> bool {
        Seat::knows(self, query)
    }

    fn print_losses(&self, page: usize) -> Result<Vec<String>, NotYet> {
        Seat::print_losses(self, page)
    }

    fn refuses(&self, operation: Operation, annotation: Option<ObjectId>) -> bool {
        Seat::refuses(self, operation, annotation)
    }

    fn link(&self, holding: Holding) -> Option<ObjectId> {
        Seat::link(self, holding)
    }
}

impl Answering for Viewer {
    fn signature(&self, holding: Holding) -> Option<usize> {
        Viewer::signature(self, holding)
    }

    fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        Ok(Viewer::query(self, query))
    }

    fn knows(&self, _: Query<'_>) -> bool {
        true
    }

    fn refuses(&self, operation: Operation, annotation: Option<ObjectId>) -> bool {
        Viewer::refuses(self, operation, annotation)
    }

    fn link(&self, holding: Holding) -> Option<ObjectId> {
        Viewer::link(self, holding)
    }
}

/// What a window does with `markup`, one of §12.5.6.10's, which mark up a selection: sends it where
/// something is selected, and says so where nothing is. [`Decided::NotYet`] where nobody has said which.
pub(crate) fn mark_up(viewer: &dyn Answering, markup: Command) -> Decided {
    match viewer.ask(Query::Selection) {
        Ok(Answer::Selected(selection)) if !selection.quads.is_empty() => Decided::Send(markup),
        Ok(_) => Decided::Say(SELECT_FIRST.to_owned()),
        Err(NotYet) => Decided::NotYet,
    }
}

/// The shapes a window draws over the page as chrome, each in device pixels of the viewport.
///
/// Geometry rather than pixels, because a selection is drawn in the platform's colour
/// (`doc/ui-boundary.md`, ADR 0244); the colours and the order of drawing are each window's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Marked {
    /// What is selected ([`Query::Selection`]).
    pub selection: Vec<[f32; 8]>,
    /// Every occurrence of the find bar's needle on the page shown ([`Query::Find`]), flattened.
    pub matches: Vec<[f32; 8]>,
    /// Annex O's highlighted rectangles ([`Query::Highlight`]).
    pub highlights: Vec<[f32; 8]>,
    /// The focused annotation's rectangle ([`Query::Focus`]).
    pub focus: Option<[f32; 8]>,
}

/// The four questions the chrome layer is drawn from, asked of `viewer`.
///
/// `needle` is what the find bar holds; an empty one asks nothing, because `Query::Find` of the
/// empty string is every position on the page.
#[must_use]
pub fn marked(viewer: &dyn Answering, needle: &str) -> Marked {
    let selection = match viewer.query(Query::Selection) {
        Answer::Selected(selected) => selected.quads,
        _ => Vec::new(),
    };
    let focus = match viewer.query(Query::Focus) {
        Answer::Focus { quad, .. } => Some(quad),
        _ => None,
    };
    // Asked on every repaint because it is a query over a readback that already exists —
    // `Query::Find` is this page and `Command::Find` is the document, and only the second one
    // costs anything.
    let matches = if needle.is_empty() {
        Vec::new()
    } else {
        match viewer.query(Query::Find(needle)) {
            Answer::Found(occurrences) => occurrences.into_iter().flatten().collect(),
            _ => Vec::new(),
        }
    };
    let highlights = match viewer.query(Query::Highlight) {
        Answer::Highlighted(quads) => quads,
        _ => Vec::new(),
    };
    Marked {
        selection,
        matches,
        highlights,
        focus,
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use viewer_core::{Answer, Query, Selected};

    use super::{Answering, Marked, NotYet, marked};

    const QUAD: [f32; 8] = [0.0, 0.0, 4.0, 0.0, 4.0, 2.0, 0.0, 2.0];

    /// A viewer that answers only what a test hands it, as a confined window's held answers do.
    struct Held {
        selected: bool,
        found: bool,
    }

    impl Answering for Held {
        fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
            Ok(match query {
                Query::Selection if self.selected => Answer::Selected(Selected {
                    text: Cow::Borrowed("held"),
                    quads: vec![QUAD],
                }),
                Query::Find(needle) if self.found && needle == "held" => {
                    Answer::Found(vec![vec![QUAD], vec![QUAD, QUAD]])
                }
                _ => Answer::None,
            })
        }
    }

    /// Every occurrence's shapes are drawn alike, so the occurrences are flattened; a question the
    /// viewer has no answer to draws nothing rather than failing.
    #[test]
    fn the_chrome_is_drawn_from_whatever_the_viewer_answers() {
        let held = Held {
            selected: true,
            found: true,
        };
        let shown = marked(&held, "held");
        assert_eq!(shown.selection, vec![QUAD]);
        assert_eq!(shown.matches.len(), 3);
        assert!(shown.highlights.is_empty() && shown.focus.is_none());
        assert_eq!(
            marked(
                &Held {
                    selected: false,
                    found: true
                },
                ""
            ),
            Marked::default(),
            "an empty needle asks nothing"
        );
    }
}
