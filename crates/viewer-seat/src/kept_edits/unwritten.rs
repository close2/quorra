//! Whether what a person did to a confined document is in no file, counted on this side alone.
//!
//! The worker says whether its document holds unsaved work ([`viewer_core::Event::Dirty`]), and a
//! worker a document has taken over can say that it does not. What the person did went through this
//! process first, so the close asks this count as well and believes neither alone (ADR 11196).
//!
//! **It may say one sentence too many and never one too few.** The worker compares states, so a
//! value typed and typed back is clean there and is a change here. An edit the worker says it
//! refused, put to a question or passed over is not counted: each of those words is itself shown to
//! the person. What a button or a script of the document did is the worker's to tell, because
//! nothing on this side knows of it.

use pdf_model::view::QualifiedName;
use viewer_core::SaveNumber;

/// One state of the document, by the step that made it: `None` as it was opened.
///
/// A number is given once, over the state beneath it, so it names the whole log and not its last
/// step alone.
type State = Option<u64>;

/// The person's steps, and which state of them is on the disk.
#[derive(Debug, Default)]
pub(super) struct Unwritten {
    /// The steps done, each by its number.
    done: Vec<u64>,
    /// The steps undone, the next to be done again last.
    undone: Vec<u64>,
    /// The field being typed into, and how many steps were done before the typing. Each value typed is
    /// a step to an undo until the typing is committed, and all of them are one from then on (ADR 7933).
    typing: Option<(QualifiedName, usize)>,
    /// Whether the document went over several steps at once. A moment is counted in edits and not
    /// in these steps, so which of them it stands at is not known, and an undo or a redo from there
    /// leads to a state no number here names.
    leapt: bool,
    /// The last number given.
    last: u64,
    /// The state each save wrote whose bytes are not known to be on the disk, oldest first.
    saves: Vec<(SaveNumber, State)>,
    /// The state that is on the disk.
    written: State,
}

impl Unwritten {
    /// The document as the person's steps leave it.
    fn state(&self) -> State {
        self.done.last().copied()
    }

    /// Whether the person did something no file holds.
    pub(super) fn any(&self) -> bool {
        self.state() != self.written
    }

    /// The document as it stands is on the disk.
    pub(super) fn is_on_the_disk(&mut self) {
        self.typing = None;
        self.written = self.state();
    }

    /// How many steps are done since the state that is on the disk; all of them where that state was
    /// taken back.
    pub(super) fn steps(&self) -> usize {
        let written = self
            .written
            .and_then(|written| self.done.iter().position(|step| *step == written));
        let before = written.map_or(0, |at| at.saturating_add(1));
        self.done.len().saturating_sub(before)
    }

    /// A step that is not a field's typing.
    pub(super) fn changed(&mut self) {
        self.typing = None;
        self.last = self.last.saturating_add(1);
        self.done.push(self.last);
        self.undone.clear();
    }

    /// `field` was typed into.
    pub(super) fn typed(&mut self, field: &QualifiedName) {
        let typing = self
            .typing
            .take_if(|(typed, _)| typed == field)
            .unwrap_or_else(|| (field.clone(), self.done.len()));
        self.changed();
        self.typing = Some(typing);
    }

    /// `field` was committed, which ends its typing and changes nothing by itself.
    pub(super) fn committed(&mut self, field: &QualifiedName) {
        if let Some((_, before)) = self.typing.take_if(|(typed, _)| typed == field)
            && self.done.len() > before
        {
            // The last value is the one the typing came to.
            self.done.drain(before..self.done.len().saturating_sub(1));
        }
    }

    /// `field`'s typing was given up.
    pub(super) fn cancelled(&mut self, field: &QualifiedName) {
        if let Some((_, before)) = self.typing.take_if(|(typed, _)| typed == field) {
            self.done.truncate(before);
        }
    }

    /// The last step was taken back.
    pub(super) fn undo(&mut self) {
        if self.leapt {
            return self.changed();
        }
        self.undone.extend(self.done.pop());
        self.typing
            .take_if(|(_, before)| self.done.len() <= *before);
    }

    /// The last step taken back was given back.
    pub(super) fn redo(&mut self) {
        if self.leapt {
            return self.changed();
        }
        self.done.extend(self.undone.pop());
    }

    /// The document went back to one of its moments, or on to one: a state no file is known to hold.
    pub(super) fn went_back(&mut self) {
        self.leapt = true;
        self.changed();
    }

    /// The document as it stands went into the bytes of `save`. A number that has a state keeps it,
    /// and past `most` waiting the oldest is let go, so that its edits count as in no file.
    pub(super) fn saving(&mut self, save: SaveNumber, most: usize) {
        // A save commits what was typed, so what is typed after it is another step.
        self.typing = None;
        if self.saves.iter().any(|(known, _)| *known == save) {
            return;
        }
        if self.saves.len() >= most {
            self.saves.remove(0);
        }
        self.saves.push((save, self.state()));
    }

    /// The bytes of `save` are on the disk, and those of the saves before it are of no account.
    pub(super) fn saved(&mut self, save: SaveNumber) {
        if let Some(at) = self.saves.iter().position(|(known, _)| *known == save)
            && let Some((_, state)) = self.saves.drain(..=at).next_back()
        {
            self.written = state;
        }
    }

    /// The worker that was to number the saves is gone, and another numbers from the beginning.
    pub(super) fn worker_died(&mut self) {
        self.saves.clear();
    }
}
