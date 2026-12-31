//! The viewer a window holds, wherever that viewer lives.
//!
//! A window sends its viewer [`Command`]s and asks it [`Query`]s, and has always done both of a
//! [`Viewer`] in its own process. A [`Seat`] stands where that viewer stood: the window asks the
//! seat, and only the seat knows which side the document is read on (ADR 11565). Every window of
//! this project — GTK's, Qt's, `quorra`'s and the C interface's — holds one.
//!
//! There are two sides. [`Seat::Here`] reads the document in this process, and [`Seat::Confined`] has a
//! confined worker read it (ADR 11568). What a window does is the same over either:
//!
//! - what a command caused comes back as a `Vec`: at once where the viewer is here, and through
//!   [`Seat::hear`] where it is not, which the window calls when it is woken;
//! - [`Seat::ask`] can say [`NotYet`], and a window that decides something out of an answer asks
//!   there; so can [`Seat::allowed`] and [`Seat::marked_pages`], out of which a deed is refused, begun
//!   or done;
//! - everything else is said of what is **known**. Where a viewer has not been heard on it, the
//!   answer is the nothing of its type — `None`, `false`, nought, an empty list — which is also what
//!   a viewer with no document says, so a window that draws the answer draws it again when it comes.
//!
//! No method waits. A window's thread returns from every one of them once this process has done its
//! own part of the work.
//!
//! **A worker that is not there is said, and nothing takes its place.** A seat asked for as confined
//! never reads the document in this process: [`Seat::ended`] names what is missing.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod confined;
mod documents;
mod done;
mod reading;
mod said;
#[cfg(any(test, feature = "unheard"))]
pub mod unheard;

use pdf_sandbox::lockdown::Confinement;
use viewer_confined::{ConfinedError, Traffic};
use viewer_core::{Answer, Command, Event, Query, Viewer};

pub use confined::Across;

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
#[expect(
    clippy::large_enum_variant,
    reason = "a window has one seat, and what every window holds today is asked without a step more"
)]
#[derive(Debug)]
pub enum Seat {
    /// The document is read in this process, by this viewer.
    Here(Viewer),
    /// The document is read by a confined worker, and this is what the window holds of it. Boxed, so
    /// that a window whose document is read here carries none of its size.
    Confined(Box<Across>),
}

impl Seat {
    /// A seat in this process with nothing open, looking at a viewport of `width` by `height` device
    /// pixels at `scale` ([`Viewer::new`]).
    #[must_use]
    pub fn here(width: u32, height: u32, scale: f32) -> Self {
        Self::Here(Viewer::new(width, height, scale))
    }

    /// A seat whose viewer is in a confined worker of its own, with nothing open, looking at a viewport
    /// as [`Self::here`]'s does.
    ///
    /// `wake` is called on another thread whenever there is something to [`Self::hear`]: it asks the
    /// window's own loop to come round, and does nothing else. Returns at once: the worker is started
    /// beside the window, and where it cannot be, [`Self::ended`] says why once that is heard.
    #[must_use]
    pub fn confined(width: u32, height: u32, scale: f32, wake: impl Fn() + Send + 'static) -> Self {
        Self::Confined(Box::new(Across::start(
            (width, height, scale),
            Box::new(wake),
        )))
    }

    /// Performs one command ([`Viewer::handle`]) and returns what it caused as far as that is known now:
    /// everything, of a viewer in this process, and of one in a worker what [`Self::hear`] does not bring.
    pub fn handle(&mut self, command: Command) -> Vec<Event> {
        match self {
            Self::Here(viewer) => viewer.handle(command).collect(),
            Self::Confined(across) => across.handle(command),
        }
    }

    /// Takes in what the viewer has said since the last time, and returns the events, in the order of the
    /// commands that caused them. The answers to a window's questions are new from here on.
    ///
    /// Nothing, of a viewer in this process: it has said everything already.
    pub fn hear(&mut self) -> Vec<Event> {
        match self {
            Self::Here(_) => Vec::new(),
            Self::Confined(across) => across.hear(),
        }
    }

    /// Whether the viewer has yet to be heard on something it was sent, or is reading a page of the
    /// screen: what a window says of a wait, and what [`Self::hear`] ends.
    #[must_use]
    pub fn waits(&self) -> bool {
        match self {
            Self::Here(_) => false,
            Self::Confined(across) => across.waits(),
        }
    }

    /// Ends the worker at whatever it is doing, and the document with it: a page that never ends has no
    /// gentler end that the document could not refuse (ADR 0241). Nothing of a viewer in this process,
    /// whose pages are read by the window and stopped there.
    pub fn stop(&self) {
        match self {
            Self::Here(_) => {}
            Self::Confined(across) => across.stop(),
        }
    }

    /// What this system enforces on whoever reads the document: `None` where that is this process, and
    /// until the worker has said that it runs.
    #[must_use]
    pub fn confinement(&self) -> Option<Confinement> {
        match self {
            Self::Here(_) => None,
            Self::Confined(across) => across.confinement(),
        }
    }

    /// Why this seat will hear nothing more, where the worker is missing, has died or was stopped. Every
    /// question is answered [`NotYet`] from then on, and nothing is read in this process instead.
    #[must_use]
    pub fn ended(&self) -> Option<&ConfinedError> {
        match self {
            Self::Here(_) => None,
            Self::Confined(across) => across.ended(),
        }
    }

    /// What had crossed to the worker and back when it was last heard: what a gate holds a gesture to.
    /// Nothing crosses to a viewer in this process.
    #[must_use]
    pub fn traffic(&self) -> Traffic {
        match self {
            Self::Here(_) => Traffic::default(),
            Self::Confined(across) => across.traffic(),
        }
    }

    /// What the viewer answers to `query`: "there is nothing" is an [`Answer::None`], and "nobody has
    /// said yet" is [`NotYet`].
    ///
    /// # Errors
    ///
    /// [`NotYet`] where the viewer has not been heard on this question since the last command that was
    /// sent, or since a page it is about began to be read. A viewer in this process always has been, and
    /// one in a worker is asked by this: the answer comes with a [`Self::hear`].
    pub fn ask(&self, query: Query<'_>) -> Result<Answer<'_>, NotYet> {
        #[cfg(any(test, feature = "unheard"))]
        if unheard::is(unheard::Asked::Query(&query)) {
            return Err(NotYet);
        }
        match self {
            Self::Here(viewer) => Ok(viewer.query(query)),
            Self::Confined(across) => across.ask(query),
        }
    }

    /// [`Self::ask`] for an asker that only draws the answer and draws it again when another comes: what
    /// was answered last, where something has been sent since, because the picture that stands is of that
    /// state too; and [`Answer::None`] where nothing was.
    #[must_use]
    pub fn query(&self, query: Query<'_>) -> Answer<'_> {
        match self {
            Self::Here(_) => self.ask(query).unwrap_or(Answer::None),
            Self::Confined(across) => across.query(query),
        }
    }

    /// Whether [`Self::ask`] would answer `query` now, said without answering it, which for a page is
    /// the work of reading it. Where it would not, the answer is on its way from here on.
    #[must_use]
    pub fn knows(&self, query: Query<'_>) -> bool {
        #[cfg(any(test, feature = "unheard"))]
        if unheard::is(unheard::Asked::Query(&query)) {
            return false;
        }
        match self {
            Self::Here(_) => true,
            Self::Confined(across) => across.ask(query).is_ok(),
        }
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
