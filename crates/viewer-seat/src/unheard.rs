//! A viewer that has not been heard yet, for the tests of what a window does meanwhile.
//!
//! A viewer in this process always answers, so nothing a test can do to a document makes a window
//! wait for one. The windows' waiting is written for a viewer that may answer later, and a test says
//! here that the next questions are asked of such a viewer.

use std::cell::Cell;
use std::marker::PhantomData;

use viewer_core::Query;

/// A question a seat may be asked before its viewer was heard on it.
#[derive(Debug, Clone, Copy)]
pub enum Asked<'a> {
    /// [`Seat::ask`](crate::Seat::ask)'s, [`Seat::query`](crate::Seat::query)'s or
    /// [`Seat::knows`](crate::Seat::knows)'s.
    Query(&'a Query<'a>),
    /// [`Seat::allowed`](crate::Seat::allowed).
    Allowed,
    /// [`Seat::marked_pages`](crate::Seat::marked_pages).
    MarkedPages,
}

/// Which questions go unanswered, and how many more of them.
type Silence = (fn(Asked<'_>) -> bool, usize);

thread_local! {
    /// The silence that holds on this thread. A window asks its viewer on one thread, so a test beside
    /// another in the same process silences its own window only.
    static SILENCE: Cell<Option<Silence>> = const { Cell::new(None) };
}

/// While this lives, a seat asked on this thread has not been heard on some questions ([`for_the_next`]).
#[derive(Debug)]
pub struct Unheard {
    /// Holds this on the thread whose silence it ends.
    _here: PhantomData<*const ()>,
}

/// Has every [`Seat`](crate::Seat) on this thread answer [`NotYet`](crate::NotYet) to the next
/// `times` questions that `about` names, until those have been asked or what this returns is dropped.
#[must_use = "the silence ends when this is dropped"]
pub fn for_the_next(times: usize, about: fn(Asked<'_>) -> bool) -> Unheard {
    SILENCE.set(Some((about, times)));
    Unheard { _here: PhantomData }
}

impl Unheard {
    /// How many questions are still to go unanswered.
    #[must_use]
    pub fn left(&self) -> usize {
        SILENCE.get().map_or(0, |(_, left)| left)
    }
}

impl Drop for Unheard {
    fn drop(&mut self) {
        SILENCE.set(None);
    }
}

/// Whether `asked` goes unanswered, which is then one fewer.
pub(crate) fn is(asked: Asked<'_>) -> bool {
    let Some((about, left)) = SILENCE.get() else {
        return false;
    };
    let Some(fewer) = left.checked_sub(1).filter(|_| about(asked)) else {
        return false;
    };
    SILENCE.set(Some((about, fewer)));
    true
}
