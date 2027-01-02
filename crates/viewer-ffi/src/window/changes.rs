//! *What I Changed* in a C caller's window, and what undo and redo say they will do (ADRs 11280 and
//! 11322). The sentences, what is held and why are `viewer_host::past`'s; here is what of them crosses.
//!
//! **The caller says whether the list is in sight, and is told only then.** While nobody looks, nothing
//! is built and nothing is owed, whatever is edited.

use std::borrow::Cow;
use std::time::Duration;

use viewer_core::{Command, Moment};
use viewer_host::Tab;
use viewer_host::native_window::NativeWindow as _;
use viewer_host::past::Steps;
use viewer_host::step_pictures;

use super::Window;
use crate::Status;
use crate::answers::Miniature;
use crate::kinds::RowKind;
use crate::menu::{self, MenuTextKind};

impl Window {
    /// The panel that holds the list is on the caller's screen and turned to, or is no longer: where it
    /// is, and the list is another one than it was built with, the panel is owed.
    pub fn changes_in_sight(&mut self, in_sight: bool) {
        self.shown.changes = in_sight;
        if !in_sight {
            self.state.showing.steps.leave();
        }
        self.owe_the_panels();
        self.settle();
    }

    /// The caller sees the lines `in_sight`, from the top, on a screen of `scale` pixels to a logical one:
    /// whether another picture is there than was, and after how long the caller is to say so again though
    /// nothing moved (ADR 11535).
    pub fn steps_in_sight(
        &mut self,
        in_sight: Vec<Moment>,
        scale: f32,
    ) -> (bool, Option<Duration>) {
        let changed = self.shown.changes && step_pictures::attend_in(self, in_sight, scale);
        let again = self.state.showing.steps.wants_a_look();
        (changed, again.then_some(step_pictures::LOOK))
    }

    /// The small picture beside the line `at`.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] while there is none, and where there will be none.
    pub fn step_picture(&self, at: Moment) -> Result<Miniature, Status> {
        let picture = self
            .state
            .showing
            .steps
            .picture(at)
            .ok_or(Status::NoAnswer)?;
        Ok(Miniature::of(picture.image()))
    }

    /// Has [`Self::owe_the_panels`] name the panel of the list where it is in sight and has moved.
    pub(super) fn owe_the_list_of_changes(&mut self) {
        self.state.owe_the_changes(self.shown.changes);
    }

    /// The caller is told of `owed` and builds it now: which list of changes that will be.
    pub(super) fn told_of_the_changes(&mut self, owed: &[Tab]) {
        if owed.contains(&Tab::Document) {
            let document = self.state.documents.focused();
            self.state.changes_shown = self
                .shown
                .changes
                .then(|| self.state.viewer.past_count(document));
        }
    }

    /// A row of the list was acted on: `kind` one of its four, `at` what the row is about.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for a row of another list.
    pub fn act_on_a_change(&mut self, kind: RowKind, at: Moment) -> Result<(), Status> {
        let command = match kind {
            RowKind::ShowChange => Some(Command::ShowChange(at)),
            RowKind::BackTo => Some(Command::BackTo(at)),
            RowKind::TakeOut => Some(Command::TakeOut(at)),
            RowKind::CopyChanges => None,
            RowKind::Activate
            | RowKind::Toggle
            | RowKind::Extract
            | RowKind::Inert
            | RowKind::Type
            | RowKind::Say
            | RowKind::SaveKnown => {
                return Err(Status::WrongKind);
            }
        };
        match command {
            Some(command) if self.a_row_may_act() => self.dispatch(command),
            Some(_) => {}
            None => self.copy_the_changes(),
        }
        self.settle();
        Ok(())
    }

    /// The words `part` of the row at `index` of the menus as they are now: *Undo* and *Redo* say what
    /// they would do, the commands about pages for how many they are, and every other row its own.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the menus have no such row.
    pub fn menu_text(&self, index: usize, part: MenuTextKind) -> Result<Cow<'static, str>, Status> {
        let entry = menu::rows().get(index).ok_or(Status::OutOfRange)?;
        Ok(match part {
            MenuTextKind::Label => entry.label_with(&self.steps()),
            MenuTextKind::Tip => entry.tip_with(&self.steps()),
            _ => Cow::Owned(part.of(entry)),
        })
    }

    /// What an undo and a redo would do now.
    pub(crate) fn steps(&self) -> Steps {
        Steps::now(&self.state)
    }
}
