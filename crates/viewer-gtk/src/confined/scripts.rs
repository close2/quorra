//! A document's scripts in the confined window: run by the window's own runner, asked from inside
//! the worker's command, and their questions put in the in-process window's dialogues (ADRs 5382,
//! 5397, 5398).
//!
//! **The runner is the in-process window's.** The opening sends the reader's level as
//! `Command::Scripts(viewer_host::scripting(level))`, and `viewer_confined::Confined` keeps the
//! runner maker that value holds: the level crosses, and the worker's viewer is handed a relay per
//! document whose every run is a call the courier answers with that maker's runner while it waits
//! on the command. So `off`, the default, starts nothing and relays nothing, and `on`, `warn` and an
//! answered `ask` run each script in `pdf-script-worker`'s confinement under the in-process
//! window's deadline, respawn and death bound.
//!
//! **The questions are the in-process window's too.** *Ask*'s one question per document is put by
//! [`ConfinedWindow::put_the_question`] in the in-process window's words, and a script's own
//! `app.alert` or `app.response` by [`crate::host::script_window`], one dialogue at a time with the
//! window's others; each answer is a command, as in process, and a question its runner withdrew
//! comes down.
//!
//! **And so are its beep and its console** (ADR 5445). A run's `app.beep` and `console.show`,
//! `hide` and `clear` come back in the outcome the window's runner answered with, so the worker's
//! viewer raises `Event::Beep` and `Event::Console` after the command as it does in process, and
//! this window sounds the display's one system sound and says each line by the in-process
//! window's functions. A line a script logs is the run's report, printed as every report is.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib;
use viewer_core::{Command, DocumentId, QuestionNumber, ScriptAnswer, ScriptQuestion};
use viewer_host::script_asks;

use super::asking::Dialogue;
use super::{ConfinedWindow, Event};

/// The dialogue of the question a script is waiting on, and whether it has been answered.
pub(super) type ScriptDialogue = Option<(gtk4::Window, Rc<Cell<bool>>)>;

impl ConfinedWindow {
    /// What the worker's viewer asked about a document's scripts: *ask*'s question, a script's own,
    /// the withdrawal of one, a beep or a console request. Any other event is the media's or
    /// unserved, and goes there.
    pub(super) fn scripts_asked(&mut self, event: Event) {
        match event {
            Event::AskingToRunScripts {
                document,
                script,
                first_line,
                number,
            } => self.ask_to_run_scripts(document, &script, &first_line, number),
            Event::ScriptAsking {
                document,
                question,
                number,
            } => self.ask_for_a_script(document, question, number),
            Event::ScriptQuestionWithdrawn { .. } => self.withdraw_script_question(),
            // `app.beep` and `console.show`, `hide` and `clear`, which the worker's viewer raised
            // after the run the window's runner answered: sounded and said as in process (ADR 5445).
            Event::Beep { sound, .. } => {
                let said = crate::host::beep(self.file.name(), sound);
                self.say(&said);
            }
            Event::Console { request, .. } => {
                let said = viewer_host::script_timers::console(self.file.name(), request);
                self.say(&said);
            }
            other => self.media_or_unserved(other),
        }
    }

    /// RFC 0008 section 6.3's one question per document before its scripts run, at *ask*: the
    /// in-process window's words and dialogue, the answer said and sent to the worker's viewer,
    /// which holds the document's scripts (ADR 1616).
    fn ask_to_run_scripts(
        &mut self,
        document: DocumentId,
        script: &str,
        first_line: &str,
        number: QuestionNumber,
    ) {
        // Asked again by a worker that replaced a dead one, over the file it was answered about.
        if let Some(answer) = self.kept.scripts_answered_again(document) {
            self.dispatch(answer.in_answer_to(number));
            return;
        }
        let asker = self.asker();
        let me = self.me.clone();
        let words = viewer_host::asked_to_run_scripts(script, first_line);
        self.put_the_question(
            viewer_host::Subject::Scripts.title(),
            &words,
            Rc::new(move |proceed| {
                if let Some(this) = me.upgrade() {
                    let mut this = this.borrow_mut();
                    // A no as much as a yes: the question of the worker started since bears the
                    // same number, and is about scripts the person has not answered for (ADR 9826).
                    if !this.still_asks(asker) {
                        return;
                    }
                    this.kept.scripts_answered(proceed);
                    this.say(&viewer_host::scripts_answered(proceed));
                    let answer = Command::AnswerScripts { document, proceed };
                    this.dispatch(answer.in_answer_to(number));
                }
            }),
        );
    }

    /// RFC 0008 section 4.2's `app.alert` and `app.response`, put by the in-process window's
    /// dialogue; the script waits in its worker, on this side, while the person reads it (ADR 1628).
    fn ask_for_a_script(
        &mut self,
        document: DocumentId,
        question: ScriptQuestion,
        number: QuestionNumber,
    ) {
        // An honest worker's viewer waits for one answer before its script asks again.
        if self.a_script_asks() {
            self.say(viewer_host::question_queue::ALREADY_ASKED);
            self.dismiss_the_script(document, &question, number);
            return;
        }
        self.say(&script_asks::put(self.file.name(), &question));
        self.raise(Dialogue::Script {
            document,
            question,
            number,
        });
        // A tick of no time when the wait runs out is the command after which the worker's viewer
        // asks whether the question was withdrawn, as the in-process window ticks (ADR 1643): it
        // runs out behind another dialogue as it does on the screen.
        let me = self.me.clone();
        glib::timeout_add_local_once(script_asks::wake_after(), move || {
            look_for_the_withdrawal(me);
        });
    }

    /// The person answered the script's dialogue.
    pub(super) fn script_answered(
        &mut self,
        document: DocumentId,
        answer: ScriptAnswer,
        password: bool,
        number: QuestionNumber,
    ) {
        self.script_dialogue = None;
        self.say(&script_asks::answered(&answer, password));
        self.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
    }

    /// The runner withdrew the question its script asked: its dialogue comes down, or leaves those
    /// waiting, and the person is told. One nobody was asked is no news.
    pub(super) fn withdraw_script_question(&mut self) {
        if self.take_down_the_script() {
            self.say(&script_asks::withdrawn(self.file.name()));
        }
    }
}

/// Sends the tick of no time after which the worker's viewer asks whether the script's question was
/// withdrawn, and again a while later for as long as one stands: the runner may be late (ADR 11124).
fn look_for_the_withdrawal(me: std::rc::Weak<std::cell::RefCell<ConfinedWindow>>) {
    let stands = me.upgrade().is_some_and(|this| {
        let mut this = this.borrow_mut();
        let stands = this.a_script_asks();
        if stands {
            this.dispatch(Command::Tick { millis: 0 });
        }
        stands
    });
    if stands {
        glib::timeout_add_local_once(script_asks::LOOK_AGAIN, move || look_for_the_withdrawal(me));
    }
}
