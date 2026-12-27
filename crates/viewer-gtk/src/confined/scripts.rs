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
//! `app.alert` or `app.response` by [`crate::host::script_window`]; each answer is a command, as in
//! process, and a question its runner withdrew comes down.
//!
//! **And so are its beep and its console** (ADR 5445). A run's `app.beep` and `console.show`,
//! `hide` and `clear` come back in the outcome the window's runner answered with, so the worker's
//! viewer raises `Event::Beep` and `Event::Console` after the command as it does in process, and
//! this window sounds the display's one system sound and says each line by the in-process
//! window's functions. A line a script logs is the run's report, printed as every report is.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use viewer_core::{Command, DocumentId, QuestionNumber, ScriptAnswer, ScriptQuestion};
use viewer_host::script_asks;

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
            } => self.ask_for_a_script(document, &question, number),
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
        question: &ScriptQuestion,
        number: QuestionNumber,
    ) {
        // An honest worker's viewer waits for one answer before its script asks again.
        if self.script_dialogue.is_some() {
            self.say(viewer_host::question_queue::ALREADY_ASKED);
            let answer = Command::AnswerScript {
                document,
                answer: ScriptAnswer::dismissed(question),
            };
            self.dispatch(answer.in_answer_to(number));
            return;
        }
        self.say(&script_asks::put(self.file.name(), question));
        let password = matches!(question, ScriptQuestion::Response { password: true, .. });
        let me = self.me.clone();
        let (dialog, answered) = crate::host::script_window(
            &self.window,
            self.file.name(),
            question,
            Rc::new(move |answer: ScriptAnswer| {
                if let Some(this) = me.upgrade() {
                    let mut this = this.borrow_mut();
                    this.script_dialogue = None;
                    this.say(&script_asks::answered(&answer, password));
                    this.dispatch(Command::AnswerScript { document, answer }.in_answer_to(number));
                }
            }),
        );
        // A tick of no time when the wait runs out is the command after which the worker's viewer
        // asks whether the question was withdrawn, as the in-process window ticks (ADR 1643).
        let me = self.me.clone();
        glib::timeout_add_local_once(script_asks::wake_after(), move || {
            if let Some(this) = me.upgrade() {
                let mut this = this.borrow_mut();
                if this.script_dialogue.is_some() {
                    this.dispatch(Command::Tick { millis: 0 });
                }
            }
        });
        self.script_dialogue = Some((dialog, answered));
    }

    /// The runner withdrew the question its script asked: its dialogue comes down, marked
    /// answered first so that closing it does not answer the script again (ADR 1643).
    pub(super) fn withdraw_script_question(&mut self) {
        if let Some((dialogue, answered)) = self.script_dialogue.take() {
            answered.set(true);
            dialogue.close();
        }
        self.say(&script_asks::withdrawn(self.file.name()));
    }
}
