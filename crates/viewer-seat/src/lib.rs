//! The viewer a window holds, wherever that viewer lives.
//!
//! A window sends its viewer [`Command`]s and asks it [`Query`]s, and has always done both of a
//! [`Viewer`] in its own process. A [`Seat`] stands where that viewer stood: the window asks the
//! seat, and only the seat knows which side the document is read on (ADR 11565). Every window of
//! this project — GTK's, Qt's, `quorra`'s and the C interface's — holds one.
//!
//! There is one side, [`Seat::Here`]. A second, whose document is read by a confined worker, is
//! another variant beside it, and the methods here are shaped so that it can answer them without a
//! window being written again:
//!
//! - what a command caused comes back as a `Vec`, which either side can make;
//! - [`Seat::ask`] can say [`NotYet`], and a window that decides something out of an answer asks
//!   there; so can [`Seat::allowed`] and [`Seat::marked_pages`], out of which a deed is refused, begun
//!   or done;
//! - everything else is said of what is **known**. Where a viewer has not been heard on it, the
//!   answer is the nothing of its type — `None`, `false`, nought, an empty list — which is also what
//!   a viewer with no document says, so a window that draws the answer draws it again when it comes.
//!
//! No method waits. A window's thread returns from every one of them once this process has done its
//! own part of the work.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod documents;
mod done;
mod reading;
mod said;
#[cfg(any(test, feature = "unheard"))]
pub mod unheard;

use viewer_core::{Answer, Command, Event, Query, Viewer};

/// The viewer has not answered this question yet, which says nothing of what the answer is.
///
/// Not a failure: the window asks again when the viewer has been heard from, as it does after every
/// command, and until then does nothing on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotYet;

/// The viewer of one window, and which side of a process boundary it is on.
///
/// An enum and not a trait object: the sides are counted, and a method that a new one does not answer
/// is a method that does not compile.
#[derive(Debug)]
pub enum Seat {
    /// The document is read in this process, by this viewer.
    Here(Viewer),
}

impl Seat {
    /// A seat in this process with nothing open, looking at a viewport of `width` by `height` device
    /// pixels at `scale` ([`Viewer::new`]).
    #[must_use]
    pub fn here(width: u32, height: u32, scale: f32) -> Self {
        Self::Here(Viewer::new(width, height, scale))
    }

    /// Performs one command and returns everything it caused ([`Viewer::handle`]).
    pub fn handle(&mut self, command: Command) -> Vec<Event> {
        let Self::Here(viewer) = self;
        viewer.handle(command).collect()
    }

    /// What the viewer answers to `query`: "there is nothing" is an [`Answer::None`], and "nobody has
    /// said yet" is [`NotYet`].
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not been heard on this question since what it is about last
    /// changed. A viewer in this process always has been.
    pub fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        let Self::Here(viewer) = self;
        #[cfg(any(test, feature = "unheard"))]
        if unheard::is(unheard::Asked::Query(&query)) {
            return Err(NotYet);
        }
        Ok(viewer.query(query))
    }

    /// [`Self::ask`] for an asker to whom a silence and [`Answer::None`] are the same, which is one
    /// that draws the answer and draws it again when it comes.
    #[must_use]
    pub fn query(&self, query: Query<'_>) -> Answer<'_> {
        self.ask(query).unwrap_or(Answer::None)
    }

    /// Whether [`Self::ask`] would answer `query` now, said without answering it, which for a page is
    /// the work of reading it.
    #[must_use]
    pub fn knows(&self, query: Query<'_>) -> bool {
        let Self::Here(_) = self;
        #[cfg(any(test, feature = "unheard"))]
        if unheard::is(unheard::Asked::Query(&query)) {
            return false;
        }
        let _ = query;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{NotYet, Seat, unheard};
    use viewer_core::{Answer, Query};

    /// A question that goes unanswered is told apart from "there is nothing" where it is asked, and is
    /// the same to an asker that only draws; the rest are answered meanwhile, and the end of the silence
    /// is the answer.
    #[test]
    fn a_question_nobody_answered_yet_is_not_nothing() {
        let seat = Seat::here(100, 100, 1.0);
        let focus =
            |asked: unheard::Asked<'_>| matches!(asked, unheard::Asked::Query(Query::Focus));
        let silence = unheard::for_the_next(3, focus);
        assert!(matches!(seat.ask(Query::Focus), Err(NotYet)));
        assert!(!seat.knows(Query::Focus));
        assert!(seat.knows(Query::Selection));
        assert_eq!(silence.left(), 1);
        assert!(matches!(seat.query(Query::Focus), Answer::None));
        assert!(matches!(seat.ask(Query::Focus), Ok(Answer::None)));
        drop(silence);
        drop(unheard::for_the_next(usize::MAX, focus));
        assert!(seat.knows(Query::Focus));
    }
}
