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
//! **One question stands at a time**, whichever of the window's documents raised it ([`Questions`]),
//! as in the in-process windows (ADR 9741): a person answers the words in front of them. Each says
//! which file raised it: a yes about one that has gone since — a link's file opened in its place, or the worker started
//! afresh — is said and carried out nowhere ([`ConfinedWindow::still_asks`], ADR 9837).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use gtk4::glib;

use viewer_core::{Command, DocumentId, Event, QuestionNumber};
use viewer_host::asker::{ASKER_GONE, Asker, Whereabouts};
use viewer_host::question_queue::{Held, MOST_WAITING, QuestionQueue, TOO_MANY};

use super::ConfinedWindow;

/// The questions of one toplevel: whether one is on the screen, and those behind it.
#[derive(Default)]
pub(super) struct Questions {
    /// Whether a question is up and not answered.
    standing: Cell<bool>,
    /// The ones waiting, at most [`MOST_WAITING`].
    waiting: RefCell<QuestionQueue<Waiting>>,
}

/// What a waiting question is about.
struct Waiting {
    /// The document that raised it.
    window: Weak<RefCell<ConfinedWindow>>,
    /// The file that document held then, which it goes with.
    asker: Asker,
    /// The dialogue's title.
    title: String,
    /// What to do with the answer.
    answer: Rc<dyn Fn(bool)>,
}

/// Puts up the question that has waited longest, once none stands. One whose file has gone since is
/// taken out and said withdrawn (ADR 9837).
fn put_the_next(strip: &Rc<super::tabs::Strip>) {
    loop {
        let standing = strip.questions.standing.get();
        let next = strip
            .questions
            .waiting
            .borrow_mut()
            .take_next(false, |_| standing);
        let Some(Held::Question { about, words }) = next else {
            return;
        };
        let Some(window) = about.window.upgrade() else {
            continue;
        };
        let mut window = window.borrow_mut();
        if window.files.whereabouts(about.asker) == Whereabouts::Here {
            window.put_up(&about.title, &words, about.answer);
            return;
        }
        window.say(&viewer_host::asker::withdrawn(1));
    }
}

impl ConfinedWindow {
    /// Puts the question `words` to the person, or behind the one on the screen; `answer` is given
    /// what they pressed, once, and never while this window is borrowed for asking it.
    pub(super) fn put_the_question(
        &mut self,
        title: &str,
        words: &viewer_host::Question,
        answer: Rc<dyn Fn(bool)>,
    ) {
        let questions = &self.strip.questions;
        let full = questions.waiting.borrow().len() >= MOST_WAITING;
        if full {
            self.say(TOO_MANY);
            glib::idle_add_local_once(move || answer(false));
            return;
        }
        let standing = questions.standing.get();
        let about = Waiting {
            window: self.me.clone(),
            asker: self.asker(),
            title: title.to_owned(),
            answer,
        };
        let words = words.clone();
        let mut waiting = questions.waiting.borrow_mut();
        let waits = waiting.raise(Held::Question { about, words }, false, |_| standing);
        let now = if waits.is_none() {
            waiting.take_next(false, |_| standing)
        } else {
            None
        };
        drop(waiting);
        if let Some(waits) = waits {
            self.say(waits);
        }
        if let Some(Held::Question { about, words }) = now {
            self.put_up(&about.title, &words, about.answer);
        }
    }

    /// Puts a question on the screen, which is free. The next goes up from an idle once this one's
    /// answer has been carried out, so that a question the answer itself raises stands before it.
    fn put_up(&self, title: &str, words: &viewer_host::Question, answer: Rc<dyn Fn(bool)>) {
        let strip = Rc::downgrade(&self.strip);
        self.strip.questions.standing.set(true);
        crate::host::question_window(
            &self.window,
            title,
            words,
            Rc::new(move |proceed| {
                if let Some(strip) = strip.upgrade() {
                    strip.questions.standing.set(false);
                }
                answer(proceed);
                let strip = strip.clone();
                glib::idle_add_local_once(move || {
                    if let Some(strip) = strip.upgrade() {
                        put_the_next(&strip);
                    }
                });
            }),
        );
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
        if self.script_dialogue.is_some() {
            self.withdraw_script_question();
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
        if !proceed {
            self.say(&viewer_host::declined(operation));
        }
        self.dispatch(Command::Answer { document, proceed }.in_answer_to(number));
    }
}
