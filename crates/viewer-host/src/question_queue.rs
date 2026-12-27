//! The dialogues a document raises, one after another: what may go up now, what waits, and for
//! which (ADR 9741).
//!
//! A person answers the question in front of them, so a window with one dialogue may not put a
//! second question where the first stands: the yes given to the words on the screen would be spent
//! on an act those words never named — `CLAUDE.md`'s *ask* level, *A document's restrictions are
//! the reader's to set*. One press reaches it, because ISO 32000-2 §12.6.2's `/Next` is a sequence
//! of actions and each may ask: a link followed and a form sent are two questions raised inside one
//! command.
//!
//! So every dialogue is raised into one [`QuestionQueue`], and a window takes the next one from it
//! whenever the dialogue it would stand in is free. Two things keep a dialogue waiting: the window
//! presents full screen, where Table 29 shows no other window (ADR 2309), or a dialogue of the same
//! [`Kind`] is still up. Which kinds share a dialogue is the window's to say — GTK gives each
//! question a window of its own, Qt and the C interface keep one per kind, and `quorra` draws one
//! card for all three.
//!
//! **A dialogue goes with the file that raised it** ([`QuestionQueue::withdraw`], ADR 9837): a
//! file replaced in its tab, or closed, takes its waiting questions with it, and each window says
//! so. A password prompt is the exception, because the file it is about has not opened.
//!
//! **Generic over what the question is about**, because `quorra` is no
//! [`crate::native_window::NativeWindow`] and names its subjects itself; the rule is one either
//! way.

use std::collections::VecDeque;

use viewer_core::DocumentId;

use crate::native_window::Asked;

/// A dialogue a document raised, waiting to be put up or about to be.
#[derive(Debug)]
pub enum Held<A = Asked> {
    /// A question at `CLAUDE.md`'s *ask* level
    /// ([`crate::native_window::NativeWindow::put_the_question`]).
    Question {
        /// What it is about, carried back with the answer.
        about: A,
        /// What it says.
        words: crate::Question,
    },
    /// RFC 0008 section 4.2's `app.alert` or `app.response`
    /// ([`crate::native_window::NativeWindow::ask_for_a_script`]).
    Script {
        /// The document whose script asks.
        document: DocumentId,
        /// What it asks.
        question: viewer_core::ScriptQuestion,
        /// Which of the viewer's questions it is, which the answer names (ADR 9837).
        number: viewer_core::QuestionNumber,
    },
    /// §7.6.4.1's prompt ([`crate::native_window::NativeWindow::password_required`]).
    Password {
        /// The document the prompt is about.
        document: DocumentId,
    },
}

/// Which of the three dialogues a [`Held`] one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// [`Held::Question`].
    Question,
    /// [`Held::Script`].
    Script,
    /// [`Held::Password`].
    Password,
}

/// What a reader is told while a question at the *ask* level waits for the presentation to end — in
/// every window, `quorra`'s cards among them (ADR 2329).
pub const QUESTION_WAITS: &str = "a question waits until the presentation ends: Table 29's full \
                                  screen shows no other window";
/// What a reader is told while a script's `app.alert` or `app.response` waits for the presentation
/// to end.
pub const SCRIPT_WAITS: &str = "a script's question waits until the presentation ends: Table 29's \
                                full screen shows no other window";
/// What a reader is told while §7.6.4.1's password prompt waits for the presentation to end.
pub const PASSWORD_WAITS: &str = "the password prompt waits until the presentation ends: Table \
                                  29's full screen shows no other window";
/// What a reader is told while a dialogue waits for the one on the screen: a question held unseen
/// is one they never knew was waiting.
pub const BEHIND: &str = "another question waits until the one on the screen is answered";

/// How many questions wait behind the one on the screen, for a window whose documents are read by a
/// confined worker: what it raises is no document's necessarily, and a person faced with a flood of
/// questions reads none of them. A choice, past what a chain of actions asks.
pub const MOST_WAITING: usize = 16;
/// What a reader is told where a question found that many waiting.
pub const TOO_MANY: &str = "a question was answered no, because too many were waiting already";
/// The longest question a window of a confined worker puts, in bytes of what it says. The strings a
/// document chose are shown in one whole or not at all ([`crate::policy::shown_in_a_question`]), so
/// one longer than a person reads is answered no rather than cut. A choice: twice what the longest
/// path and a long address take together.
pub const LONGEST_ASKED: usize = 16 * 1024;
/// What a reader is told of a question longer than [`LONGEST_ASKED`].
pub const TOO_LONG: &str = "a question was answered no, because what it names is too long to read";
/// What a reader is told where one more question came to a window that keeps none waiting, or a
/// script's while another script's is on the screen.
pub const ALREADY_ASKED: &str = "another question is already on the window";

impl<A> Held<A> {
    /// Which dialogue it is.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Question { .. } => Kind::Question,
            Self::Script { .. } => Kind::Script,
            Self::Password { .. } => Kind::Password,
        }
    }
}

impl Kind {
    /// What a reader is told while one waits for the presentation to end.
    const fn waiting(self) -> &'static str {
        match self {
            Self::Question => QUESTION_WAITS,
            Self::Script => SCRIPT_WAITS,
            Self::Password => PASSWORD_WAITS,
        }
    }
}

/// The dialogues raised and not yet put up, in the order they were raised; one per window.
#[derive(Debug)]
pub struct QuestionQueue<A = Asked> {
    /// The dialogues.
    waiting: VecDeque<Held<A>>,
}

/// Written out because a derived one would ask it of the subject, which has none.
impl<A> Default for QuestionQueue<A> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
        }
    }
}

impl<A> QuestionQueue<A> {
    /// Puts `dialogue` behind the ones already raised, and answers what the reader is told where it
    /// cannot go up now: `presenting` is whether the window is full screen, and `standing` whether
    /// a dialogue of a kind is up that another of it would take the place of.
    ///
    /// The window takes it with [`Self::take_next`] straight after, which is the one way out of the
    /// queue whether the dialogue waited or not.
    pub fn raise(
        &mut self,
        dialogue: Held<A>,
        presenting: bool,
        standing: impl Fn(Kind) -> bool,
    ) -> Option<&'static str> {
        let kind = dialogue.kind();
        let waits = if presenting {
            Some(kind.waiting())
        } else if standing(kind) || self.waiting.iter().any(|held| held.kind() == kind) {
            Some(BEHIND)
        } else {
            None
        };
        self.waiting.push_back(dialogue);
        waits
    }

    /// The dialogue to put up now: the first raised whose own dialogue is free, or `None` while the
    /// window presents or nothing that waits could stand anywhere. One kind waiting for its answer
    /// keeps no other from going up, since a script's question runs out while it waits (ADR 1643).
    pub fn take_next(
        &mut self,
        presenting: bool,
        standing: impl Fn(Kind) -> bool,
    ) -> Option<Held<A>> {
        if presenting {
            return None;
        }
        let index = self
            .waiting
            .iter()
            .position(|held| !standing(held.kind()))?;
        self.waiting.remove(index)
    }

    /// Takes a script question of `document`'s out of the queue, answering whether there was one:
    /// the core withdrew it before anybody saw it.
    pub fn withdraw_script(&mut self, document: DocumentId) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(
            |held| !matches!(held, Held::Script { document: asked, .. } if *asked == document),
        );
        self.waiting.len() != before
    }

    /// Takes every dialogue `gone` picks out of the queue, answering how many there were: the file
    /// that raised them left before anybody saw them.
    pub fn withdraw(&mut self, gone: impl Fn(&Held<A>) -> bool) -> usize {
        let before = self.waiting.len();
        self.waiting.retain(|held| !gone(held));
        before.saturating_sub(self.waiting.len())
    }

    /// How many dialogues wait.
    #[must_use]
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    /// Whether none waits.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{BEHIND, Held, Kind, QUESTION_WAITS, QuestionQueue};
    use viewer_core::DocumentId;

    /// A question about `about`.
    fn question(about: &'static str) -> Held<&'static str> {
        Held::Question {
            about,
            words: crate::Question {
                reasons: about.to_owned(),
                choice: String::new(),
            },
        }
    }

    /// What the question taken is about, or `None` where another dialogue or none was taken.
    fn about(taken: Option<&Held<&'static str>>) -> Option<&'static str> {
        match taken {
            Some(Held::Question { about, .. }) => Some(about),
            _ => None,
        }
    }

    /// Two questions raised in one act go up one after the other, each with its own subject, and
    /// the second is said to wait (ADR 9741).
    #[test]
    fn a_second_question_waits_for_the_answer_to_the_first() {
        let mut queue = QuestionQueue::default();
        assert_eq!(queue.raise(question("the link"), false, |_| false), None);
        assert_eq!(
            about(queue.take_next(false, |_| false).as_ref()),
            Some("the link")
        );
        let standing = |kind: Kind| kind == Kind::Question;
        assert_eq!(
            queue.raise(question("the form"), false, standing),
            Some(BEHIND)
        );
        assert_eq!(
            about(queue.take_next(false, standing).as_ref()),
            None,
            "the first is still up"
        );
        assert_eq!(
            about(queue.take_next(false, |_| false).as_ref()),
            Some("the form")
        );
        assert!(queue.is_empty());
    }

    /// A question raised while an earlier one waits goes behind it, whatever is up.
    #[test]
    fn a_question_raised_while_one_waits_goes_behind_it() {
        let mut queue = QuestionQueue::default();
        assert_eq!(
            queue.raise(question("first"), true, |_| false),
            Some(QUESTION_WAITS)
        );
        assert_eq!(
            about(queue.take_next(true, |_| false).as_ref()),
            None,
            "full screen"
        );
        assert_eq!(
            queue.raise(question("second"), false, |_| false),
            Some(BEHIND)
        );
        assert_eq!(
            about(queue.take_next(false, |_| false).as_ref()),
            Some("first")
        );
        assert_eq!(
            about(queue.take_next(false, |_| false).as_ref()),
            Some("second")
        );
    }

    /// A script's question goes past a question that waits, and leaves the queue when it is
    /// withdrawn.
    #[test]
    fn a_kind_whose_dialogue_is_free_goes_past_one_whose_is_not() {
        let mut queue = QuestionQueue::default();
        let _ = queue.raise(question("waits"), false, |_| true);
        let _ = queue.raise(
            Held::Password {
                document: DocumentId(7),
            },
            false,
            |_| true,
        );
        assert!(!queue.withdraw_script(DocumentId(7)), "no script asks");
        assert!(matches!(
            queue.take_next(false, |kind| kind == Kind::Question),
            Some(Held::Password {
                document: DocumentId(7)
            })
        ));
        assert_eq!(queue.len(), 1);
    }

    /// A file that goes takes its own questions and leaves the rest in their order (ADR 9837).
    #[test]
    fn a_file_that_goes_takes_its_own_questions() {
        let mut queue = QuestionQueue::default();
        for about in ["the first file's", "the other's", "the first file's"] {
            let _ = queue.raise(question(about), true, |_| false);
        }
        let gone = |held: &Held<&'static str>| about(Some(held)) == Some("the first file's");
        assert_eq!(queue.withdraw(gone), 2);
        assert_eq!(
            about(queue.take_next(false, |_| false).as_ref()),
            Some("the other's")
        );
        assert_eq!(queue.withdraw(gone), 0);
    }
}
