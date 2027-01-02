//! *Find a Command…* in the confined window, which has no menus: its list is them (ADR 11166).
//!
//! The list and its card are the ones `quorra` has. This window shows no words marked, no panel and no
//! second document, so what needs them stands in the list with that reason: a person who looks for
//! *Copy* learns where it is, and not that the program has none.
//!
//! **What *Undo* would take back is the worker's to say**, for the log of what was done is in it. It is
//! asked while the list is up and at no other time, and the list does not wait: until the answer is in, the
//! two stand there with their own names (ADR 11283).

use std::time::Instant;

use viewer_confined::ConfinedError;
use viewer_core::{Command, Query, Selection};
use viewer_host::command_search::Line;
use viewer_host::menu::{Does, Entry, Needs, decided};
use viewer_host::past::Steps;
use viewer_host::signature_strip::NOT_IN_THIS_WINDOW;
use viewer_host::{Decided, Mode, WindowAct};
use viewer_ui::chrome::{Chrome, CommandPress};
use viewer_ui::winit_input::SYSTEM;
use winit::event::MouseScrollDelta;
use winit::keyboard::Key;

use crate::exchange::{Answer, Held};
use crate::{DOCUMENT, Host};

/// Why a command this window has no place for does nothing.
const ELSEWHERE: &str =
    "Not in this locked-down window. Open the document in Quorra's usual window.";

/// Why every command does nothing once the document has gone.
const STOPPED: &str = "This document is no longer being read. Open it again.";

/// A window that knows of no words marked, which is what a mark over them would ask it.
struct NothingMarked;

impl viewer_host::answering::Answering for NothingMarked {
    fn ask(&self, _: Query<'_>) -> Result<viewer_core::Answer<'_>, viewer_host::answering::NotYet> {
        Ok(viewer_core::Answer::None)
    }
}

/// What `entry` means here.
fn meant(entry: &Entry) -> Decided {
    decided(SYSTEM, &NothingMarked, Mode::Reading, entry)
}

/// Whether this window has what `act` opens or changes: the acts `Host::window_act` carries out.
const fn has(act: WindowAct) -> bool {
    match act {
        WindowAct::ScrollBy(_)
        | WindowAct::Print
        | WindowAct::Archive
        | WindowAct::ChooseArchive
        | WindowAct::StopArchive
        | WindowAct::Measure
        | WindowAct::Restrictions
        | WindowAct::Preferences
        | WindowAct::AbortDrawing
        | WindowAct::FindCommand => true,
        WindowAct::Copy
        | WindowAct::Find
        | WindowAct::FindAgain { .. }
        | WindowAct::Panel
        | WindowAct::ShowPanel(_)
        | WindowAct::ShowChanges
        | WindowAct::Notices
        | WindowAct::GoToPage
        | WindowAct::Present
        | WindowAct::LeaveFullScreen
        | WindowAct::NextLayout
        | WindowAct::Layout(_)
        | WindowAct::FitControls
        | WindowAct::FreeText
        | WindowAct::Arrange
        | WindowAct::DeleteHeld
        | WindowAct::Note
        | WindowAct::InTheBox(_)
        | WindowAct::Decide(_)
        | WindowAct::BlackOut(_)
        | WindowAct::SignatureLayer
        | WindowAct::IsThisSigned
        | WindowAct::AsSigned(_)
        | WindowAct::ChangedPlace { .. }
        | WindowAct::NextDocument
        | WindowAct::CloseDocument
        | WindowAct::OpenDocument
        | WindowAct::Separations
        | WindowAct::Guidelines
        | WindowAct::TrustedLists
        | WindowAct::FetchRevocation
        | WindowAct::SaveRevocation
        | WindowAct::SaveCopy
        | WindowAct::MakeSmaller
        | WindowAct::CleanCopy
        | WindowAct::LockedCopy
        | WindowAct::CopyForPeople
        | WindowAct::UnlockedCopy
        | WindowAct::EarlierStates
        | WindowAct::Remembered(_)
        | WindowAct::ChoosePages(_)
        | WindowAct::AllPages
        | WindowAct::SignedRevision
        | WindowAct::Files(_) => false,
    }
}

impl Host {
    /// A key as the list has it, or the key that puts the list up. Whether it was one of them.
    ///
    /// Taken at once however busy the worker is, for the list waits for no answer of it.
    pub(crate) fn commands_key(&mut self, key: &Key) -> bool {
        let key = key.as_ref();
        if let Some(viewer_host::Meaning::Window(WindowAct::FindCommand)) = self.meaning(&key) {
            self.find_a_command();
            return true;
        }
        if !self.commands.search.shown {
            return false;
        }
        let held = viewer_ui::winit_input::held(self.modifiers);
        let lines = self.command_lines();
        let did = self.commands.key(&key, !held.ctrl && !held.alt, &lines);
        self.command_pressed(did);
        true
    }

    /// Puts the list up, or takes it away.
    pub(crate) fn find_a_command(&mut self) {
        if !self.can_draw_a_card() {
            return;
        }
        self.settings.hide();
        self.commands.search.toggle();
        self.steps = None;
        self.owe_the_steps();
        self.card_changed();
    }

    /// Owes the list what *Undo* and *Redo* would do now, where the list is up. Asked once the worker is
    /// free, behind all that was done before.
    pub(crate) fn owe_the_steps(&mut self) {
        if self.commands.search.shown && !self.held.iter().any(|held| matches!(held, Held::Steps)) {
            self.hold(Held::Steps);
        }
    }

    /// Asks the worker what *Undo* and *Redo* would do, where the list that says it is still up.
    pub(crate) fn ask_the_steps(&mut self) {
        if self.commands.search.shown && self.confined.is_some() {
            self.start(|confined| Answer::Steps(confined.undo_and_redo(DOCUMENT)));
        }
    }

    /// Takes in what they would do.
    pub(crate) fn take_the_steps(&mut self, steps: Result<viewer_confined::Steps, ConfinedError>) {
        match steps {
            Ok(steps) => {
                self.steps = Some(Steps::made_of(steps.undo.as_ref(), steps.redo.as_ref()));
            }
            Err(problem) => {
                self.died(&problem);
                return;
            }
        }
        if self.commands.search.shown {
            self.card_changed();
        }
    }

    /// Whether the interface's own faces are there, loaded the first time a card needs them; said where
    /// a build's faces will not parse.
    pub(crate) fn can_draw_a_card(&mut self) -> bool {
        if self.chrome.is_none() {
            match Chrome::new() {
                Ok(chrome) => self.chrome = Some(chrome),
                Err(said) => {
                    viewer_host::say!("note: this build cannot draw the card ({said})");
                    return false;
                }
            }
        }
        true
    }

    /// A press while the list is up.
    pub(crate) fn pressed_the_commands(&mut self) {
        let Some(extent) = self.window.as_ref().map(|window| window.inner_size()) else {
            return;
        };
        let window = (extent.width, extent.height, self.scale());
        let lines = self.command_lines();
        let did = self.commands.press(self.cursor, window, &lines);
        self.command_pressed(did);
    }

    /// The wheel while the list is up.
    pub(crate) fn wheel_the_commands(&mut self, delta: MouseScrollDelta) {
        let (_, by) = viewer_ui::winit_input::wheel_travel(delta, self.scale()).distance();
        let lines = self.command_lines().len();
        self.commands
            .search
            .step(if by < 0.0 { 1 } else { -1 }, lines);
        self.card_changed();
    }

    /// What a key or a press did to the list. What the chosen command asks of a busy worker waits as its
    /// key would.
    fn command_pressed(&mut self, did: CommandPress) {
        match did {
            CommandPress::Nothing => {}
            CommandPress::Changed => self.card_changed(),
            CommandPress::Chose(entry) => {
                self.card_changed();
                let at_once = matches!(
                    meant(entry),
                    Decided::Window(
                        WindowAct::AbortDrawing
                            | WindowAct::StopArchive
                            | WindowAct::Restrictions
                            | WindowAct::Preferences
                    )
                );
                if self.must_hold() && !at_once {
                    self.hold(Held::Chosen {
                        entry,
                        at: Instant::now(),
                    });
                } else {
                    self.do_the_command(entry);
                }
            }
        }
    }

    /// Carries `entry` out.
    pub(crate) fn do_the_command(&mut self, entry: &Entry) {
        if let Does::SavesTo(to) = entry.does {
            self.save_goes(to);
            return;
        }
        match meant(entry) {
            Decided::Send(Command::Save) => self.ask_to_save(),
            Decided::Send(command) => self.dispatch(command),
            Decided::Window(act) => self.window_act(act),
            // Said by nothing else here: a mark needs words marked, and a dimmed line is not chosen.
            _ => viewer_host::say!("note: {ELSEWHERE}"),
        }
    }

    /// Saves go to `to` from now on.
    pub(crate) fn save_goes(&mut self, to: viewer_host::saving::SaveTo) {
        self.reader.look.save = to;
        self.keep(viewer_host::kept_settings::Value::Save(to));
    }

    /// The lines of the list now. With nothing typed, what this window has comes before what it has not,
    /// or a person would leaf through the reasons.
    pub(crate) fn command_lines(&self) -> Vec<Line> {
        let mut lines = self
            .commands
            .search
            .lines(SYSTEM, &|entry| self.command_dimmed(entry));
        if let Some(steps) = &self.steps {
            steps.beneath(&mut lines);
        }
        if self.commands.search.typed().is_empty() {
            lines.sort_by_key(|line| line.dimmed == Some(ELSEWHERE));
        }
        lines
    }

    /// Why `entry` can do nothing in this window now.
    fn command_dimmed(&self, entry: &Entry) -> Option<&'static str> {
        if self.stopped.is_some() {
            return Some(STOPPED);
        }
        if matches!(
            entry.does,
            Does::SignatureLayer | Does::AsSigned | Does::IsThisSigned
        ) || matches!(
            meant(entry),
            Decided::Window(WindowAct::ChangedPlace { .. })
        ) {
            return Some(NOT_IN_THIS_WINDOW);
        }
        let here = !matches!(
            entry.does,
            Does::ToolBar | Does::Tools(_) | Does::FoldTools | Does::NullFontSubstitute
        ) && match meant(entry) {
            Decided::Send(Command::Select(Selection::All | Selection::None)) => false,
            Decided::Send(_) => true,
            Decided::Window(act) => has(act),
            _ => matches!(entry.does, Does::SavesTo(_)),
        };
        if !here {
            return Some(ELSEWHERE);
        }
        entry.missing(match entry.needs {
            Needs::LongDraw => self.waiting.is_some(),
            Needs::Conversion => self.converter.is_running(),
            // Not dimmed before the worker has said it: an undo that finds nothing does nothing.
            Needs::ToUndo => self.steps.as_ref().is_none_or(|steps| steps.undo.is_some()),
            Needs::ToRedo => self.steps.as_ref().is_none_or(|steps| steps.redo.is_some()),
            Needs::Nothing
            | Needs::Changes
            | Needs::EarlierStates
            | Needs::ClosedTab
            | Needs::ListOfFiles
            | Needs::RememberedFiles
            | Needs::Password
            | Needs::MarkedWords
            | Needs::HeldThing
            | Needs::OpenBox
            | Needs::AnotherDocument
            | Needs::AWord
            | Needs::Marks
            | Needs::AnyMark
            | Needs::LargeTools => true,
        })
    }
}
