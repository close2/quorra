//! What a person changed and did not save, kept over a crash (ADR 10983), on this window's card.

use viewer_host::left_unsaved::{Answered, Asks, Told};

use crate::Host;
use crate::asking::Asked;

/// How a command becomes bytes in the list: as it crosses to the worker (ADR 11291).
pub(crate) const CODEC: viewer_host::left_unsaved::Codec = viewer_host::left_unsaved::Codec {
    encode: viewer_confined::wire::encode_command,
    decode: viewer_confined::wire::decode_command,
};

impl Host {
    /// Writes the list where it is due, tells what was found, and puts it back where it is wanted and
    /// the worker is free to be let go.
    pub(crate) fn look_at_the_list(&mut self) {
        match self.left.look(&self.kept, &self.file) {
            Some(Told::Said(said)) => viewer_host::say!("note: {said}"),
            Some(Told::Asks(asks, words, answers)) => {
                self.put_the_question(Asked::LeftUnsaved(asks, answers), &words);
                self.redraw();
            }
            None => {}
        }
        if self.left.is_wanted_back() && !self.must_hold() && self.confined.is_some() {
            self.put_the_changes_back();
        }
    }

    /// The person answered `asks`.
    pub(crate) fn left_unsaved_answered(&mut self, asks: Asks, yes: bool) {
        if let Answered::Next(asks, words, answers) = self.left.answered(asks, yes) {
            self.put_the_question(Asked::LeftUnsaved(asks, answers), &words);
        }
    }

    /// The changes put back: this worker is let go, and another is started as after a death, with the
    /// reader on the page they are at.
    fn put_the_changes_back(&mut self) {
        if let Err(why) = self.left.put_back(&mut self.kept, &mut self.file) {
            viewer_host::say!("note: {why}");
            return;
        }
        self.confined = None;
        self.the_worker_is_gone();
        self.carried_departures = Some(self.departures);
        let reopen = self.resuming.by_choice();
        self.reopen(reopen);
    }
}
