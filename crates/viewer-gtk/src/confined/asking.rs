//! A restriction's *ask* in the confined window: the in-process window's question, put for what the
//! worker's viewer holds (ADR 5446).
//!
//! `CLAUDE.md`'s *ask* level makes the viewer hold an operation a document restricts — §12.11.6's
//! processing, Table 22's printing, assembling or copying, §12.8.2.2's changes — and raise
//! `Event::Asking`; the held operation is the worker's viewer's, and `Command::Answer` releases or
//! forgets it there. So this side does what `viewer_host::native_window` does for every in-process
//! window: the question in [`viewer_host::asked`]'s words, titled by what it is about, and the
//! answer sent, with a `no` said because the viewer says nothing on one (ADR 0814). What a `yes`
//! releases — a print's grant, an archive's, a document opened — comes back as the event this window
//! already serves.
//!
//! **One dialogue stands at a time**, whichever of the window's documents raised it ([`Questions`]),
//! as in the in-process windows (ADR 9741): a person answers the words in front of them. A script's
//! `app.alert` and §7.6.4.1's prompt wait with the rest, because they stand over the same window:
//! the worker takes its script's question back when it likes, and a press aimed at that dialogue
//! would land on the one beneath it (ADR 10445). Each question says
//! which file raised it: a yes about one that has gone since — a link's file opened in its place, or the worker started
//! afresh — is said and carried out nowhere ([`ConfinedWindow::still_asks`], ADR 9837).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;

use viewer_core::{
    Command, DocumentId, Event, Purpose, QuestionNumber, ScriptAnswer, ScriptQuestion,
};
use viewer_host::asker::{ASKER_GONE, Asker, Whereabouts};
use viewer_host::question_queue::{
    BEHIND, IN_A_ROW_TITLE, Kind, MOST_WAITING, NOW_STOPPED, STOPPED, TOO_MANY, Turn, in_sight,
    may_go_on,
};

use super::ConfinedWindow;
use super::tabs::Strip;

/// The dialogues of one toplevel: whether one is on the screen, and those behind it.
#[derive(Default)]
pub(super) struct Questions {
    /// Whether a dialogue is up and not answered.
    pub(super) standing: Cell<bool>,
    /// The ones waiting, at most [`MOST_WAITING`], in the order they were raised.
    waiting: RefCell<VecDeque<Waiting>>,
}

/// A dialogue raised and not yet put up.
struct Waiting {
    /// The document that raised it.
    window: Weak<RefCell<ConfinedWindow>>,
    /// The file that document held then, which it goes with.
    asker: Asker,
    /// Which dialogue it is.
    dialogue: Dialogue,
}

/// One of the three dialogues a document raises.
pub(super) enum Dialogue {
    /// A question of this program's, answered with yes or no.
    Question {
        /// The dialogue's title.
        title: String,
        /// What it says.
        words: viewer_host::Question,
        /// What its two buttons say.
        answers: viewer_host::restriction::Answers,
        /// What to do with the answer.
        answer: Rc<dyn Fn(bool)>,
    },
    /// A script's `app.alert` or `app.response`.
    Script {
        /// The document whose script asks.
        document: DocumentId,
        /// What it asks.
        question: ScriptQuestion,
        /// Which of the viewer's questions it is.
        number: QuestionNumber,
    },
    /// §7.6.4.1's prompt.
    Password {
        /// Which attempt it is.
        attempt: u32,
        /// Of how many.
        of: u32,
    },
}

impl Dialogue {
    /// Which of the three it is.
    const fn kind(&self) -> Kind {
        match self {
            Self::Question { .. } => Kind::Question,
            Self::Script { .. } => Kind::Script,
            Self::Password { .. } => Kind::Password,
        }
    }
}

/// The dialogue on the screen has gone: the next goes up from an idle, once what this one's answer
/// calls for has been carried out, so that a question the answer itself raises stands before it.
pub(super) fn the_dialogue_has_gone(strip: &Rc<Strip>) {
    strip.questions.standing.set(false);
    let strip = Rc::downgrade(strip);
    glib::idle_add_local_once(move || {
        if let Some(strip) = strip.upgrade() {
            put_the_next(&strip);
        }
    });
}

/// Puts up the dialogue that has waited longest, once none stands. One whose file has gone since is
/// taken out and said withdrawn (ADR 9837); the prompt is about a file that has not opened, and
/// goes with its worker instead ([`ConfinedWindow::withdraw_the_prompt`]).
fn put_the_next(strip: &Rc<Strip>) {
    while !strip.questions.standing.get() && !strip.closed.get() {
        let Some(next) = strip.questions.waiting.borrow_mut().pop_front() else {
            return;
        };
        let Some(window) = next.window.upgrade() else {
            continue;
        };
        let mut window = window.borrow_mut();
        if matches!(next.dialogue, Dialogue::Password { .. })
            || window.files.whereabouts(next.asker) == Whereabouts::Here
        {
            window.take_its_turn(next.dialogue);
        } else {
            window.say(&viewer_host::asker::withdrawn(1));
        }
    }
}

impl ConfinedWindow {
    /// Puts the question `words` to the person, or behind the dialogue on the screen; `answer` is
    /// given what they pressed, once, and never while this window is borrowed for asking it.
    pub(super) fn put_the_question(
        &mut self,
        title: &str,
        words: &viewer_host::Question,
        answer: Rc<dyn Fn(bool)>,
    ) {
        let answers = viewer_host::restriction::Answers::GO_AHEAD_OR_NOT;
        self.put_the_question_of(title, words, answers, answer);
    }

    /// [`Self::put_the_question`], where the two buttons say `answers`.
    pub(super) fn put_the_question_of(
        &mut self,
        title: &str,
        words: &viewer_host::Question,
        answers: viewer_host::restriction::Answers,
        answer: Rc<dyn Fn(bool)>,
    ) {
        self.raise(Dialogue::Question {
            title: title.to_owned(),
            words: in_sight(words),
            answers,
            answer,
        });
    }

    /// Puts `dialogue` on the screen where none is, or behind the ones raised before it.
    pub(super) fn raise(&mut self, dialogue: Dialogue) {
        let questions = &self.strip.questions;
        let waiting = questions.waiting.borrow().len();
        if waiting >= MOST_WAITING {
            self.never_put(dialogue, TOO_MANY);
        } else if waiting > 0 || questions.standing.get() {
            questions.waiting.borrow_mut().push_back(Waiting {
                window: self.me.clone(),
                asker: self.asker(),
                dialogue,
            });
            self.say(BEHIND);
        } else {
            self.take_its_turn(dialogue);
        }
    }

    /// The screen is free and `dialogue` is next: put up, unless the document has put too many in a
    /// row. Then the person is asked first whether it may go on, and `dialogue` waits at the head of the
    /// queue, where a script's question can still be withdrawn and a tab that closes takes it along.
    ///
    /// The tabs share one screen and a dialogue is modal over it, so a worker that met each answer with
    /// the next question would keep Save and Ctrl+W of every tab out of reach (ADR 10445).
    fn take_its_turn(&mut self, dialogue: Dialogue) {
        // A wrong password asked for again is the answer to the person, and has an end of its own.
        if matches!(dialogue, Dialogue::Password { attempt, .. } if attempt > 1) {
            self.put_up(dialogue);
            return;
        }
        match self.in_a_row.next(dialogue.kind()) {
            Turn::Put => self.put_up(dialogue),
            Turn::Stopped => self.never_put(dialogue, STOPPED),
            Turn::AskFirst => {
                self.strip
                    .questions
                    .waiting
                    .borrow_mut()
                    .push_front(Waiting {
                        window: self.me.clone(),
                        asker: self.asker(),
                        dialogue,
                    });
                let me = self.me.clone();
                self.put_up(Dialogue::Question {
                    title: IN_A_ROW_TITLE.to_owned(),
                    words: may_go_on(self.file.name()),
                    answers: viewer_host::restriction::Answers::GO_AHEAD_OR_NOT,
                    answer: Rc::new(move |go_on| {
                        if let Some(this) = me.upgrade() {
                            this.borrow_mut().may_it_go_on(go_on);
                        }
                    }),
                });
            }
        }
    }

    /// The person said whether the document may go on asking. A no answers everything of its that waits.
    fn may_it_go_on(&mut self, go_on: bool) {
        self.in_a_row.answered(go_on);
        if go_on {
            return;
        }
        let (stopped, others): (VecDeque<Waiting>, VecDeque<Waiting>) = self
            .strip
            .questions
            .waiting
            .take()
            .into_iter()
            .partition(|held| held.window.ptr_eq(&self.me));
        self.strip.questions.waiting.replace(others);
        for held in stopped {
            self.never_put(held.dialogue, STOPPED);
        }
        self.say(NOW_STOPPED);
    }

    /// `dialogue` is not put, and `why`: answered as if the person had closed it, and said.
    fn never_put(&mut self, dialogue: Dialogue, why: &str) {
        match dialogue {
            Dialogue::Question { answer, .. } => {
                self.say(why);
                glib::idle_add_local_once(move || answer(false));
            }
            Dialogue::Script {
                document,
                question,
                number,
            } => {
                self.say(why);
                self.dismiss_the_script(document, &question, number);
            }
            Dialogue::Password { .. } => self.password_declined(why),
        }
    }

    /// Answers a script's question that is not put as its dialogue closed would have.
    pub(super) fn dismiss_the_script(
        &mut self,
        document: DocumentId,
        question: &ScriptQuestion,
        number: QuestionNumber,
    ) {
        let answer = Command::AnswerScript {
            document,
            answer: ScriptAnswer::dismissed(question),
        };
        self.dispatch(answer.in_answer_to(number));
    }

    /// Puts a dialogue on the screen, which is free.
    fn put_up(&mut self, dialogue: Dialogue) {
        self.strip.questions.standing.set(true);
        let strip = Rc::downgrade(&self.strip);
        let gone = move || {
            if let Some(strip) = strip.upgrade() {
                the_dialogue_has_gone(&strip);
            }
        };
        match dialogue {
            Dialogue::Question {
                title,
                words,
                answers,
                answer,
            } => crate::host::question_window(
                &self.window,
                &title,
                &words,
                answers,
                Rc::new(move |proceed| {
                    gone();
                    answer(proceed);
                }),
            ),
            Dialogue::Script {
                document,
                question,
                number,
            } => {
                let me = self.me.clone();
                let password = matches!(question, ScriptQuestion::Response { password: true, .. });
                self.script_dialogue = Some(crate::host::script_window(
                    &self.window,
                    self.file.name(),
                    &question,
                    Rc::new(move |answer| {
                        gone();
                        if let Some(this) = me.upgrade() {
                            this.borrow_mut()
                                .script_answered(document, answer, password, number);
                        }
                    }),
                ));
            }
            Dialogue::Password { attempt, of } => {
                let me = self.me.clone();
                self.prompt = Some(crate::host::password_window(
                    &self.window,
                    self.file.prompted_for(),
                    attempt,
                    of,
                    Rc::new(move |typed| {
                        gone();
                        if let Some(this) = me.upgrade() {
                            this.borrow_mut().password_supplied(typed);
                        }
                    }),
                ));
            }
        }
    }

    /// Whether a dialogue of this tab's that `is_one` picks waits behind the one on the screen.
    fn one_waits(&self, is_one: impl Fn(&Dialogue) -> bool) -> bool {
        let waiting = self.strip.questions.waiting.borrow();
        waiting
            .iter()
            .any(|held| held.window.ptr_eq(&self.me) && is_one(&held.dialogue))
    }

    /// Takes this tab's dialogues that `gone` picks out of those waiting, answering whether there
    /// was one.
    fn take_out(&self, gone: impl Fn(&Dialogue) -> bool) -> bool {
        let mut waiting = self.strip.questions.waiting.borrow_mut();
        let before = waiting.len();
        waiting.retain(|held| !(held.window.ptr_eq(&self.me) && gone(&held.dialogue)));
        waiting.len() != before
    }

    /// Whether a script of this tab's has a question up or waiting.
    pub(super) fn a_script_asks(&self) -> bool {
        self.script_dialogue.is_some()
            || self.one_waits(|held| matches!(held, Dialogue::Script { .. }))
    }

    /// Takes the script's question down, or out of those waiting, unanswered: marked answered
    /// first, so that closing it does not answer the script again (ADR 1643). Answers whether there
    /// was one.
    pub(super) fn take_down_the_script(&mut self) -> bool {
        let waited = self.take_out(|held| matches!(held, Dialogue::Script { .. }));
        let Some((dialogue, answered)) = self.script_dialogue.take() else {
            return waited;
        };
        answered.set(true);
        dialogue.close();
        the_dialogue_has_gone(&self.strip);
        true
    }

    /// Whether §7.6.4.1's prompt is up or waiting for this tab.
    fn a_password_is_asked(&self) -> bool {
        self.prompt.is_some() || self.one_waits(|held| matches!(held, Dialogue::Password { .. }))
    }

    /// Takes the prompt down, or out of those waiting: the worker that asked has gone. Destroyed
    /// rather than closed, because a close is the reader's decline.
    pub(super) fn withdraw_the_prompt(&mut self) {
        self.take_out(|held| matches!(held, Dialogue::Password { .. }));
        if let Some(prompt) = self.prompt.take() {
            prompt.destroy();
            the_dialogue_has_gone(&self.strip);
        }
    }

    /// The tab closes: nothing of its that waits is put up, and nothing of its script's or its
    /// prompt's stays on the screen.
    pub(super) fn withdraw_every_dialogue(&mut self) {
        self.take_out(|_| true);
        self.take_down_the_script();
        self.withdraw_the_prompt();
    }

    /// §7.6.4.1: the file last sent is encrypted and the worker's viewer could not open it with
    /// what it was given — the tab's own, or one a link named, which the prompt then names. The
    /// prompt goes up while attempts are left, and the attempts' end is said and leaves the window
    /// open — [`viewer_host::password`]'s rules, every window's (ADR 5103).
    pub(super) fn password_required(&mut self) {
        // The prompt that was asked for first is answered first, and stays about its own file; a
        // file that comes to be locked meanwhile is not opened, and the worker holding it is told.
        if self.a_password_is_asked() {
            self.say(viewer_host::password::ALREADY_ASKED);
            if let Some(purpose) = self.file.locked_behind_the_prompt() {
                self.not_supplied(purpose);
            }
            return;
        }
        self.file.locked();
        match self.asking.required() {
            viewer_host::password::Ask::Prompt { attempt, of } => {
                self.raise(Dialogue::Password { attempt, of });
            }
            viewer_host::password::Ask::Exhausted => {
                self.password_declined(viewer_host::password::EXHAUSTED);
            }
        }
    }

    /// Tells the worker that holds a file for `purpose` that no password comes for it (ADR 1345).
    pub(super) fn not_supplied(&mut self, purpose: Purpose) {
        self.dispatch(Command::Supply {
            purpose,
            bytes: None,
        });
    }

    /// The file in this tab now, as the one that asks.
    pub(super) fn asker(&self) -> Asker {
        self.files.asker(super::DOCUMENT)
    }

    /// Whether the file that asked is still the one in this tab, saying so where it is not.
    pub(super) fn still_asks(&mut self, asker: Asker) -> bool {
        let here = self.files.whereabouts(asker) == Whereabouts::Here;
        if !here {
            self.say(ASKER_GONE);
        }
        here
    }

    /// Follows `event`: where the file in this tab has gone, what is fetched for it answers nobody
    /// here, and its script's dialogue comes down with the script that waited.
    pub(super) fn follow_the_file(&mut self, event: &Event) {
        let Some(document) = self.files.follow(event) else {
            return;
        };
        if let Some(fetches) = self.fetches.as_mut() {
            fetches.file_gone(document);
        }
        if self.take_down_the_script() {
            self.say(&viewer_host::asker::withdrawn(1));
        }
    }

    /// `Event::Asking`: `operation` restricted by the document, held by the worker's viewer until
    /// the person answers the in-process window's question.
    pub(super) fn ask_whether_to_proceed(
        &mut self,
        document: DocumentId,
        operation: pdf_model::restriction::Operation,
        notes: &[String],
        number: QuestionNumber,
    ) {
        // §12.11.6's processing is about a file that has not opened, whatever stands in this tab,
        // and that file is the worker's that holds it.
        let worker = self.workers;
        let asker = (operation != pdf_model::restriction::Operation::Process).then(|| self.asker());
        let me = self.me.clone();
        let words = viewer_host::asked(operation, notes);
        self.put_the_question(
            viewer_host::Subject::Restricted.title(),
            &words,
            Rc::new(move |proceed| {
                if let Some(this) = me.upgrade() {
                    let mut this = this.borrow_mut();
                    if this.workers != worker {
                        this.say(ASKER_GONE);
                    } else if !proceed || asker.is_none_or(|asker| this.still_asks(asker)) {
                        this.answered(document, operation, proceed, number);
                    }
                }
            }),
        );
    }

    /// The person's answer, as `viewer_host::native_window` gives it: a `no` said by name, then the
    /// answer sent to the viewer that holds the operation.
    fn answered(
        &mut self,
        document: DocumentId,
        operation: pdf_model::restriction::Operation,
        proceed: bool,
        number: QuestionNumber,
    ) {
        self.say(&if proceed {
            viewer_host::went_ahead(operation)
        } else {
            viewer_host::declined(operation)
        });
        self.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
    }
}
