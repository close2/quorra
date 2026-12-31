//! What a window holds of one document so that what a person did to it comes onto the disk: which
//! file its own name leads to since the last save (ADR 11289), and the list of changes that is there
//! after a crash (ADR 11291).

use pdf_model::view::QualifiedName;
use viewer_core::{
    Answer, Command, DocumentId, Edit, Event, PointerAction, Purpose, Query, RestrictionPolicy,
    Viewer,
};

use crate::kept_edits::{KeptEdits, may_leave_a_field};
use crate::left_unsaved::{Fits, Keeper, List, Shelf, Source};
use crate::message_line::Saying;
use crate::saving::{AsSaved, SaveTo};

/// It, for one document in one tab of a window that reads its documents itself.
#[derive(Debug, Default)]
pub struct Keeping {
    /// What this program last wrote into the document's own file, where it has.
    pub stands: Option<AsSaved>,
    /// The person's changes as commands, recorded where the window has somewhere to keep them.
    edits: KeptEdits,
    /// The list of them on the disk.
    list: Keeper,
    /// Whether changes of an earlier sitting are being made again.
    again: bool,
    /// Whether the person wants them put back and a page is still being read.
    wanted_back: bool,
}

/// A command on its way through the viewer, of which [`Keeping::came`] is told what came of it.
#[derive(Debug)]
pub struct OnItsWay {
    /// Whether it may take the keyboard out of a field.
    leaves: bool,
    /// The field it fills in.
    fills: Option<QualifiedName>,
}

impl Keeping {
    /// `command` goes to the viewer, about this document, which is in front. `None` where nothing
    /// is recorded of it.
    pub fn goes(
        &mut self,
        command: &Command,
        viewer: &Viewer,
        window: Option<&crate::loading::Window>,
        levels: RestrictionPolicy,
    ) -> Option<OnItsWay> {
        if self.again || !is_recorded(command) {
            return None;
        }
        if let Command::Written { save, .. } = command {
            self.edits.saved(*save);
            self.list.changed(&self.edits, std::time::Instant::now());
            return None;
        }
        self.stands_in(viewer, window, levels);
        if let Command::Answer { proceed, .. } = command {
            self.edits.answering(*proceed);
        }
        self.edits.sending(std::slice::from_ref(command));
        Some(OnItsWay {
            leaves: may_leave_a_field(command),
            fills: match command.bare() {
                Command::Edit(Edit::SetField { field, .. }) => Some(field.clone()),
                _ => None,
            },
        })
    }

    /// The viewer answered that command with `events`.
    pub fn came(&mut self, went: &OnItsWay, events: &[Event], viewer: &Viewer) {
        if let Some(field) = &went.fills {
            self.edits.hides(field, hides(viewer, field));
        }
        let focus = went.leaves.then(|| match viewer.query(Query::Focus) {
            Answer::Focus { object, .. } => Some(object),
            _ => None,
        });
        // What ends the keeping is said by the list, once there is something to lose.
        let _ = self.edits.answered(events, focus.flatten());
        self.list.changed(&self.edits, std::time::Instant::now());
    }

    /// Another file stands in the tab from here on.
    pub fn another_file(&mut self) {
        if !self.again {
            *self = Self::default();
        }
    }

    /// Whether changes of an earlier sitting are being made again: each command is then carried out
    /// whole before the next, so that no page read beside it moves the view between two of them.
    #[must_use]
    pub const fn is_putting_back(&self) -> bool {
        self.again
    }

    /// Whether `event` is passed over, because it answers what was done in an earlier sitting.
    #[must_use]
    pub const fn passes_over(&self, event: &Event) -> bool {
        self.again && self.edits.passes_over(event)
    }

    /// When a window looks here again.
    #[must_use]
    pub fn interval(&self) -> Option<std::time::Duration> {
        let waits = self.wanted_back.then_some(crate::left_unsaved::LOOK);
        let list = self.list.interval(std::time::Instant::now());
        list.into_iter().chain(waits).min()
    }

    /// The look itself: what is due is written, and what there is to say is answered.
    pub fn look(
        &mut self,
        lists: &Shelf,
        source: impl FnOnce(Option<AsSaved>) -> Option<Source>,
    ) -> Option<Saying> {
        let stands = self.stands.clone();
        let now = std::time::Instant::now();
        self.list.look(lists, &self.edits, || source(stands), now)
    }

    /// The document's first page is up: whether an earlier sitting left a list is asked.
    pub fn first_page_is_up(&mut self, lists: &Shelf, source: impl FnOnce() -> Option<Source>) {
        self.list.first_page_is_up(lists, source);
    }

    /// The person wants what they change written down although the document has a password.
    pub fn keep_anyway(&mut self) {
        self.list.keep_anyway(std::time::Instant::now());
    }

    /// The person wants none of what an earlier sitting left.
    pub fn throw_away(&mut self) {
        self.wanted_back = false;
        self.list.throw_away();
    }

    /// The document closes, and the person was asked where something in it is not saved.
    pub fn closes(&mut self) {
        self.list.forget();
    }

    /// Whether the person wants the changes of an earlier sitting put back, and has not had them yet.
    #[must_use]
    pub const fn is_wanted_back(&self) -> bool {
        self.wanted_back
    }

    /// The person wants them put back, as soon as no page is being read.
    pub const fn wants_them_back(&mut self) {
        self.wanted_back = self.list.offers();
    }

    /// Takes what is offered to put it back: the changes, and how they fit the file.
    pub fn take_back(&mut self) -> Option<(List, Fits)> {
        self.wanted_back = false;
        self.list.take_back()
    }

    /// Begins to put `list` back into the document as `viewer` has it, `saved` saying whether its
    /// file holds what was saved of it. The commands are run in order, and
    /// [`Self::is_put_back`] is told once they are.
    pub fn puts_back(
        &mut self,
        list: List,
        saved: bool,
        document: DocumentId,
        around: (&Viewer, Option<&crate::loading::Window>, RestrictionPolicy),
    ) -> std::collections::VecDeque<Command> {
        let (viewer, window, levels) = around;
        self.stands_in(viewer, window, levels);
        self.edits.put_back(list, saved);
        self.again = true;
        let mut commands = std::collections::VecDeque::new();
        while let Some(next) = self.edits.next_to_put_back(document) {
            commands.extend(next);
        }
        commands
    }

    /// The document is opened again as it was before a save into its file, to put changes back into
    /// it: what comes of the opening is no other file.
    pub const fn opens_again(&mut self) {
        self.again = true;
    }

    /// Everything was put back.
    pub fn is_put_back(&mut self) {
        self.again = false;
        self.edits.is_put_back();
        self.list.changed(&self.edits, std::time::Instant::now());
    }

    /// What a point of the window means now, for the command that goes next.
    fn stands_in(
        &mut self,
        viewer: &Viewer,
        window: Option<&crate::loading::Window>,
        levels: RestrictionPolicy,
    ) {
        let extent = window.map(|window| {
            let (width, height) = window.viewport();
            (width, height, window.scale)
        });
        let view = match viewer.query(Query::View) {
            Answer::View(view) => Some(view),
            _ => None,
        };
        self.edits
            .stands_in(extent, view, (levels, viewer.departures()));
    }
}

/// Whether the document holds something a person did to it since it was opened, saved or not.
#[must_use]
pub fn is_changed(viewer: &Viewer, document: DocumentId) -> bool {
    viewer.past(document).iter().any(|entry| !entry.taken_back)
}

/// Whether anything of `command` is recorded: a change, what a change is measured against, or a save.
fn is_recorded(command: &Command) -> bool {
    match command.bare() {
        Command::Edit(_)
        | Command::CommitField { .. }
        | Command::CancelField { .. }
        | Command::Undo
        | Command::Redo
        | Command::BackTo(_)
        | Command::TakeOut(_)
        | Command::Save
        | Command::SaveFreshCopy { .. }
        | Command::SaveRevocation
        | Command::Written { .. }
        | Command::Print(_)
        | Command::Focused(_)
        | Command::Resize { .. }
        | Command::Select(_)
        | Command::Find(_)
        | Command::Answer { .. }
        | Command::Respond { .. } => true,
        Command::Pointer { action, .. } => *action != PointerAction::Moved,
        Command::Supply { purpose, .. } | Command::SupplyFor { purpose, .. } => {
            *purpose == Purpose::ImportData
        }
        _ => false,
    }
}

/// Whether `field` hides what is typed into it (Table 231 bit 14). Where the page in front does not say,
/// it is taken to: words left out are typed again, and words written down cannot be taken back.
fn hides(viewer: &Viewer, field: &QualifiedName) -> bool {
    let Answer::Fields(fields) = viewer.query(Query::Fields) else {
        return true;
    };
    fields
        .iter()
        .find(|shown| shown.name.qualified == *field)
        .is_none_or(|shown| shown.value.as_ref().is_some_and(|value| value.obscured))
}

/// Whether a save has to wait because nobody has said yet where saves go (ADR 11288).
///
/// `file` is what the document is read from. One that is on no disk has no file of its own to be
/// written into, and a document nothing was done to is not worth a question.
#[must_use]
pub fn asks_where(to: SaveTo, changed: bool, file: Option<&pdf_syntax::FileBytes>) -> bool {
    to == SaveTo::Ask && changed && file.is_some_and(is_on_disk)
}

/// The title of [`question`].
pub const QUESTION_TITLE: &str = "Where Save Writes";

/// That question for a window that has a yes and a no for it and no line: a yes is *into this
/// file*.
#[must_use]
pub fn question() -> crate::Question {
    crate::Question {
        reasons:
            "Nothing is saved yet: choose whether Save writes into this file or beside it. You are \
                  asked once."
                .to_owned(),
        choice: "Into this file: it holds your changes afterwards, behind everything that was in it. \
                 Beside it: the file stays as it is, and another one with your changes is written next to \
                 it."
        .to_owned(),
    }
}

/// What its two answers are called, as the line of the other windows calls them.
pub const ANSWERS: crate::restriction::Answers = crate::restriction::Answers {
    yes: "Into This File",
    no: "Beside It",
    instead: None,
};

/// Where saves go for that answer.
#[must_use]
pub const fn answered(into: bool) -> SaveTo {
    if into {
        SaveTo::IntoTheFile
    } else {
        SaveTo::Beside
    }
}

/// Whether `file` is one on disk rather than bytes a window was given.
fn is_on_disk(file: &pdf_syntax::FileBytes) -> bool {
    file.metadata().is_ok_and(|found| found.is_some())
}
