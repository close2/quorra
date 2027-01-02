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

use crate::plain::plain;
use std::borrow::Cow;
use std::collections::VecDeque;

use viewer_core::{Command, Committing, DocumentId, Edit, PointerAction};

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
pub const QUESTION_WAITS: &str = "a question waits until the presentation ends";
/// What a reader is told while a script's `app.alert` or `app.response` waits for the presentation
/// to end.
pub const SCRIPT_WAITS: &str = "a script's question waits until the presentation ends";
/// What a reader is told while §7.6.4.1's password prompt waits for the presentation to end.
pub const PASSWORD_WAITS: &str = "the password prompt waits until the presentation ends";
/// What a reader is told while a dialogue waits for the one on the screen: a question held unseen
/// is one they never knew was waiting.
pub const BEHIND: &str = "another question waits until the one on the screen is answered";

/// How many questions wait behind the one on the screen: what a confined worker raises is no document's
/// necessarily, and a person faced with a flood of questions reads none of them. A choice, past what a
/// chain of actions asks.
pub const MOST_WAITING: usize = 16;
/// What a reader is told where a question found that many waiting.
pub const TOO_MANY: &str = "a question was answered no, because too many were waiting already";
/// The longest question a window puts, in bytes of what it says. One that is longer is put all the same,
/// its middle left out and said to be ([`in_sight`]): a length is no answer (ADR 10555). A choice: twice
/// what the longest path and a long address take together.
pub const LONGEST_ASKED: usize = 16 * 1024;
/// How many dialogues one document puts, each after the answer to the one before, until the window asks
/// whether it may go on ([`InARow`]). A choice: a chain of actions that asks about a link, a form and a
/// file fits in it, and a person who has met three knows whether they want a fourth.
pub const MOST_IN_A_ROW: usize = 3;
/// The title of the window that question is put in.
pub(crate) const IN_A_ROW_TITLE: &str = "This document keeps asking";
/// What a reader is told of a dialogue that came after they had the document's stopped.
pub const STOPPED: &str =
    "a question was answered no, because you stopped this document's questions";
/// What a reader is told as they stop them.
pub const NOW_STOPPED: &str = "this document's questions are stopped: its scripts' until its tab is closed, \
                               the others until you next do something in it";
/// What a reader is told where one more question came to a window that keeps none waiting, or a
/// script's while another script's is on the screen.
pub const ALREADY_ASKED: &str = "another question is already on the window";

/// `text` as a dialogue shows it: whole where it is at most `most` bytes, and otherwise its two ends with
/// a line between them that says how much is left out. The larger part of the room is the beginning's,
/// where a question says what it is about and whose address it names.
#[must_use]
pub fn readable(text: &str, most: usize) -> Cow<'_, str> {
    /// Room for the line that says so.
    const SAID: usize = 160;
    if text.len() <= most {
        return Cow::Borrowed(text);
    }
    let end = most.saturating_sub(SAID) / 3;
    let head = &text[..text.floor_char_boundary(end.saturating_mul(2))];
    let from = text.ceil_char_boundary(text.len().saturating_sub(end));
    let (middle, tail) = (&text[head.len()..from], &text[from..]);
    // A document's string stands in an isolate (`crate::policy::shown_in_a_question`), which the line
    // is not part of.
    let (isolates, ends_it) = ('\u{2068}', '\u{2069}');
    let more = |text: &str, one: char, other: char| {
        text.matches(one).count() > text.matches(other).count()
    };
    let closed = if more(head, isolates, ends_it) {
        "\u{2069}"
    } else {
        ""
    };
    let opened = if more(tail, ends_it, isolates) {
        "\u{2068}"
    } else {
        ""
    };
    Cow::Owned(format!(
        "{head}{closed}\n… {} characters are left out here, because the whole is too long to read …\n\
         {opened}{tail}",
        middle.chars().count()
    ))
}

/// `words` as a window puts them ([`crate::plain`]): this program's own whole, and what the document wants [`readable`] in
/// what [`LONGEST_ASKED`] leaves.
#[must_use]
pub fn in_sight(words: &crate::Question) -> crate::Question {
    let choice = plain(&words.choice).into_owned();
    let room = LONGEST_ASKED.saturating_sub(choice.len());
    crate::Question {
        reasons: readable(&plain(&words.reasons), room).into_owned(),
        choice,
    }
}

/// How many dialogues one document has put since the person last did something in it, for a window whose
/// tabs share one row of them: a worker that meets each answer with the next question would otherwise keep
/// every tab's Save out of reach (ADR 10445).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InARow {
    /// The dialogues put.
    put: usize,
    /// Whether the person had them stopped.
    stopped: bool,
    /// Whether they had a script's stopped, which nothing they do in the document starts again: what a
    /// script asks is the document's act and not an answer to theirs.
    scripts_stopped: bool,
}

/// What becomes of a dialogue that is next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// It is put.
    Put,
    /// It waits, and the person is asked first whether the document may go on ([`may_go_on`]).
    AskFirst,
    /// It is answered no, as the person said.
    Stopped,
}

impl InARow {
    /// A dialogue of `kind` is next.
    pub const fn next(&mut self, kind: Kind) -> Turn {
        if self.stopped || (self.scripts_stopped && matches!(kind, Kind::Script)) {
            return Turn::Stopped;
        }
        if self.put >= MOST_IN_A_ROW {
            return Turn::AskFirst;
        }
        self.put = self.put.saturating_add(1);
        Turn::Put
    }

    /// The person did something in the document: what it asks now may be about that.
    pub const fn acted(&mut self) {
        self.put = 0;
        self.stopped = false;
    }

    /// The person was asked whether the document may go on, and said so or not.
    pub const fn answered(&mut self, go_on: bool) {
        self.put = 0;
        if !go_on {
            self.stopped = true;
            self.scripts_stopped = true;
        }
    }
}

/// Whether `command` is something a person does by hand and nothing else causes: a press on the page,
/// words typed, Enter in a field, a row of the side panel. The keys a window reads are its own to count
/// ([`InARow::acted`]).
///
/// **A field left is none.** A control says that it lost the keyboard, and a dialogue takes the keyboard
/// from it, so each dialogue would give the next its turn (ADR 10654). The file chosen for a field is
/// read as the field is left, and is none for the same reason; the path typed before it was one.
#[must_use]
pub const fn is_the_persons(command: &Command) -> bool {
    match command {
        Command::Pointer { action, .. } => matches!(action, PointerAction::Pressed),
        Command::Edit(edit) => !matches!(edit, Edit::ChooseFile { .. }),
        Command::CommitField { by, .. } => matches!(by, Committing::Enter),
        Command::Activate(_)
        | Command::SetGroup { .. }
        | Command::DrawPale(_)
        | Command::GoTo(_)
        | Command::ShowChange(_)
        | Command::ShowComment { .. }
        | Command::BackTo(_)
        | Command::TakeOut(_)
        | Command::Extract { .. } => true,
        _ => false,
    }
}

/// The question whether a document may go on asking ([`Turn::AskFirst`]).
#[must_use]
pub fn may_go_on(document: &str) -> crate::Question {
    crate::Question {
        reasons: format!(
            "{} has put {MOST_IN_A_ROW} questions one after another, and has another. May it go on?",
            crate::policy::named_in_a_question(document)
        ),
        choice: format!(
            "\"{}\" shows you the next one. \"{}\" answers it and those behind it no: you hear nothing more \
             from the document's scripts until you close its tab, and no other question of its until you \
             next do something in it. Nothing you have typed is lost either way.",
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT
        ),
    }
}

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
    /// queue whether the dialogue waited or not. A question comes out as it is put ([`in_sight`]).
    pub fn raise(
        &mut self,
        dialogue: Held<A>,
        presenting: bool,
        standing: impl Fn(Kind) -> bool,
    ) -> Option<&'static str> {
        let dialogue = match dialogue {
            Held::Question { about, words } => Held::Question {
                about,
                words: in_sight(&words),
            },
            other => other,
        };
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
        self.take_next_but(presenting, |held| standing(held.kind()))
    }

    /// [`Self::take_next`], the dialogues `may_not` picks out waiting on: another of their kind is up, or
    /// the person is being asked whether their document may go on ([`Turn::AskFirst`]).
    pub fn take_next_but(
        &mut self,
        presenting: bool,
        may_not: impl Fn(&Held<A>) -> bool,
    ) -> Option<Held<A>> {
        if presenting {
            return None;
        }
        let index = self.waiting.iter().position(|held| !may_not(held))?;
        self.waiting.remove(index)
    }

    /// Puts `dialogue`, which was next, back to where it is next again.
    pub fn put_back(&mut self, dialogue: Held<A>) {
        self.waiting.push_front(dialogue);
    }

    /// Takes out every dialogue `picked` picks, in the order they were raised.
    pub fn take_all(&mut self, picked: impl Fn(&Held<A>) -> bool) -> Vec<Held<A>> {
        let (taken, left) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(picked);
        self.waiting = left;
        Vec::from(taken)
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
    use super::{
        BEHIND, Held, InARow, Kind, LONGEST_ASKED, MOST_IN_A_ROW, QUESTION_WAITS, QuestionQueue,
        Turn, in_sight, is_the_persons, readable,
    };
    use viewer_core::{Command, Committing, DocumentId, Edit, PageTarget, PointerAction};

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

    /// Finding 3404-C01: a question of any length is put, its two ends and its own words whole, and what is
    /// left out of it is said. The line that says so stands outside the document's string.
    #[test]
    fn a_long_question_is_cut_and_said_to_be() {
        let words = |reasons: String| crate::Question {
            reasons,
            choice: "yes or no".to_owned(),
        };
        let short = words("short".to_owned());
        assert_eq!(in_sight(&short), short);
        let long = words(format!(
            "The head \u{2068}https://a.example/{}/the-end\u{2069} the tail",
            "é".repeat(100_000)
        ));
        let mut queue = QuestionQueue::default();
        let _ = queue.raise(
            Held::Question {
                about: "it",
                words: long,
            },
            false,
            |_| false,
        );
        let Some(Held::Question { words, .. }) = queue.take_next(false, |_| false) else {
            panic!("it is put");
        };
        assert!(words.reasons.len() + words.choice.len() <= LONGEST_ASKED);
        assert!(
            words
                .reasons
                .starts_with("The head \u{2068}https://a.example/é")
        );
        assert!(words.reasons.ends_with("é/the-end\u{2069} the tail"));
        assert_eq!(words.choice, "yes or no");
        let line = words
            .reasons
            .lines()
            .find(|line| line.starts_with('…'))
            .expect("the cut is said");
        let kept = words.reasons.matches('é').count();
        assert!(line.contains(&(100_000 - kept).to_string()), "{line}");
        assert!(words.reasons.contains("é\u{2069}\n…") && words.reasons.contains("…\n\u{2068}é"));
        assert_eq!(readable("as it is", 8), "as it is");
    }

    /// Finding 3404-C04: after three in a row the person is asked first. A yes gives the document three
    /// more; a no stops them until the person does something in it, and a script's for good.
    #[test]
    fn a_document_that_keeps_asking_is_asked_about() {
        let mut row = InARow::default();
        for _ in 0..MOST_IN_A_ROW {
            assert_eq!(row.next(Kind::Question), Turn::Put);
        }
        assert_eq!(row.next(Kind::Password), Turn::AskFirst);
        row.answered(true);
        for _ in 0..MOST_IN_A_ROW {
            assert_eq!(row.next(Kind::Script), Turn::Put);
        }
        assert_eq!(row.next(Kind::Script), Turn::AskFirst);
        row.answered(false);
        assert_eq!(row.next(Kind::Script), Turn::Stopped);
        assert_eq!(row.next(Kind::Question), Turn::Stopped);
        row.acted();
        assert_eq!(
            row.next(Kind::Question),
            Turn::Put,
            "it may be about the act"
        );
        assert_eq!(row.next(Kind::Script), Turn::Stopped);
    }

    /// Findings 3423-C01 and C05: what a dialogue, a worker or a timer causes is no act of the person's,
    /// and a click in the side panel is one.
    #[test]
    fn an_act_is_what_only_a_person_causes() {
        let object = pdf_syntax::ObjectId {
            number: 4,
            generation: 0,
        };
        let pointer = |action| Command::Pointer {
            at: (1.0, 1.0),
            action,
        };
        let commit = |by| Command::CommitField {
            field: "A".into(),
            by,
        };
        for act in [
            pointer(PointerAction::Pressed),
            commit(Committing::Enter),
            Command::Edit(Edit::SetField {
                field: "A".into(),
                value: viewer_core::Entered::Text("1".to_owned()),
            }),
            Command::Activate(object),
            Command::SetGroup {
                group: object,
                on: true,
            },
            Command::GoTo(PageTarget::Next),
            Command::Extract {
                name: "a.txt".to_owned(),
            },
        ] {
            assert!(is_the_persons(&act), "{act:?}");
        }
        for caused in [
            commit(Committing::Unstated),
            Command::Edit(Edit::ChooseFile {
                field: "A".into(),
                pathname: "a.txt".to_owned(),
                bytes: Vec::<u8>::new().into(),
                mime: None,
            }),
            pointer(PointerAction::Moved),
            pointer(PointerAction::Released),
            Command::Tick { millis: 0 },
            Command::Presented,
            Command::Answer {
                document: DocumentId(1),
                proceed: true,
            },
        ] {
            assert!(!is_the_persons(&caused), "{caused:?}");
        }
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
