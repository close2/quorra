//! What a person changed and did not save, kept over a crash (ADR 10983), in this window's dialogues.

use std::rc::Rc;

use gtk4::glib;
use viewer_core::{Command, Edit};
use viewer_host::kept_edits::KeptEdits;
use viewer_host::left_unsaved::{Answered, Asks, ByQuestion, Told};
use viewer_host::restriction::Answers;

use super::ConfinedWindow;
use super::filling::later;
use super::heard::Heard;
use super::tabs::Strip;

/// Which of the fields `commands` fill in hide what is typed (Table 231 bit 14): their words are in no
/// list. One the page last heard of does not name is taken to.
pub(super) fn hide_what_is_hidden(kept: &mut KeptEdits, heard: &Heard, commands: &[Command]) {
    for command in commands {
        if let Command::Edit(Edit::SetField { field, .. }) = command.bare() {
            let hides = viewer_host::form::fields(heard)
                .iter()
                .find(|shown| shown.name.qualified == *field)
                .is_none_or(|shown| shown.value.as_ref().is_some_and(|value| value.obscured));
            kept.hides(field, hides);
        }
    }
}

/// The list for a document of `strip`, which its keeper has the place of.
pub(super) fn of(strip: &Strip) -> ByQuestion {
    ByQuestion::on(strip.keeper.borrow().shelf(crate::CODEC))
}

impl ConfinedWindow {
    /// The mark on the title, and the list of what is not saved, behind an exchange that
    /// `answers_a_batch` or is a page read on.
    pub(super) fn what_is_not_saved(&mut self, answers_a_batch: bool) {
        if let Some(dirty) = self.kept.moved_mark() {
            self.marked(dirty);
        }
        if answers_a_batch {
            self.left.changed(&self.kept);
            self.keep_looking_at_the_list();
        }
    }

    /// Has the list looked at when it is next due.
    pub(super) fn keep_looking_at_the_list(&mut self) {
        if self.looks_at_the_list.is_some() || self.stopped.is_some() {
            return;
        }
        let Some(after) = self.left.interval() else {
            return;
        };
        let me = self.me.clone();
        self.looks_at_the_list = Some(glib::timeout_add_local(after, move || {
            let Some(this) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let Ok(mut this) = this.try_borrow_mut() else {
                return glib::ControlFlow::Continue;
            };
            this.looks_at_the_list = None;
            this.look_at_the_list();
            glib::ControlFlow::Break
        }));
    }

    /// Writes the list where it is due, tells what was found, and puts it back where it is wanted and
    /// the worker is free to be let go.
    fn look_at_the_list(&mut self) {
        match self.left.look(&self.kept, &self.file) {
            Some(Told::Said(said)) => self.say(&said),
            Some(Told::Asks(asks, words, answers)) => self.ask_of_the_list(asks, &words, answers),
            None => {}
        }
        let free = self.worker.as_ref().is_some_and(|worker| !worker.busy);
        if self.left.is_wanted_back() && free && self.held.is_empty() && !self.kept.is_behind() {
            self.put_the_changes_back();
        }
        self.keep_looking_at_the_list();
    }

    /// Puts the question `words`, whose answer is for the document here now and no other.
    fn ask_of_the_list(&mut self, asks: Asks, words: &viewer_host::Question, answers: Answers) {
        let me = self.me.clone();
        let standing = self.kept.standing();
        let answer = Rc::new(move |yes: bool| {
            later(&me, move |window| {
                if window.kept.standing() != standing {
                    window.say(viewer_host::asker::ASKER_GONE);
                    return;
                }
                if let Answered::Next(asks, words, answers) = window.left.answered(asks, yes) {
                    window.ask_of_the_list(asks, &words, answers);
                }
                window.keep_looking_at_the_list();
            });
        });
        self.put_the_question_of("Changes That Were Not Saved", words, answers, answer);
    }

    /// The changes put back: this worker is let go, and another is started as after a death, with the
    /// reader on the page they are at.
    fn put_the_changes_back(&mut self) {
        if let Err(why) = self.left.put_back(&mut self.kept, &mut self.file) {
            self.say(&why);
            return;
        }
        self.worker_gone();
        self.speaking.forget();
        self.start_worker(Some(self.resuming.by_choice()));
    }
}
