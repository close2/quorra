//! The menu under the pointer of a C caller's window: `viewer_host::context_menu` opened, read as rows
//! of the menus, and a chosen line carried out (ADRs 11212, 11232).
//!
//! The menu that is open is kept here, so that a chosen line is about the thing it was opened at.

use viewer_core::DocumentId;
use viewer_host::WindowAct;
use viewer_host::context_menu::{Asked, CarriedOut, Opened, open, waits};
use viewer_host::menu::{ENTRIES, Entry};
use viewer_host::native_window::NativeWindow as _;

use super::Window;
use crate::keyboard::{ActKind, SYSTEM};
use crate::{Status, menu};

/// How a menu under the pointer is asked for: `QUORRA_ASKED_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum AskedKind {
    /// At a point of the page.
    AtPoint = 0,
    /// With the keyboard, at what has the focus.
    WithTheKeyboard = 1,
    /// At the tab of a document.
    AtTab = 2,
    /// In a field whose control has a menu of its own.
    InAField = 3,
    /// In the list of pages, for the pages chosen there.
    InThePages = 4,
}

impl AskedKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::AtPoint,
            1 => Self::WithTheKeyboard,
            2 => Self::AtTab,
            3 => Self::InAField,
            4 => Self::InThePages,
            _ => return None,
        })
    }

    /// What is asked: `at` in device pixels of the viewport, `tab` a place in the strip, each read by
    /// the kind it is about.
    pub(crate) const fn asked(self, at: (f32, f32), tab: usize) -> Asked {
        match self {
            Self::AtPoint => Asked::At(at),
            Self::WithTheKeyboard => Asked::WithTheKeyboard,
            Self::AtTab => Asked::AtTab(tab),
            Self::InAField => Asked::InAField,
            Self::InThePages => Asked::InThePages,
        }
    }
}

/// Whether a caller's window has `entry`. *Find a Command…* has a field and a menu of its own there.
pub(super) fn has(entry: &Entry) -> bool {
    entry.acts(SYSTEM) != Some(WindowAct::FindCommand)
}

impl Window {
    /// Opens the menu `asked` for, in place of one that is open, and answers how many groups it has and
    /// how many of those, from the first, are one row of small pictures.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] for a tab the strip has not, [`Status::NotYet`] where a worker has
    /// still to say what is there, and [`Status::NoAnswer`] where no menu opens.
    pub fn open_the_menu(&mut self, asked: Asked) -> Result<(usize, usize), Status> {
        self.context_menu = None;
        self.put_the_bar_away();
        if let Asked::AtTab(tab) = asked
            && tab >= self.document_count()
        {
            return Err(Status::OutOfRange);
        }
        // A synchronous sound or movie holds the reader against a menu as against a key (ADR 3343).
        if let Some(held) = self.state.held() {
            self.say(held);
            return Err(Status::NoAnswer);
        }
        if waits(&self.state, asked, &has) {
            return Err(Status::NotYet);
        }
        let opened = open(&self.state, asked, &has).ok_or(Status::NoAnswer)?;
        let extent = (opened.offer.groups.len(), opened.offer.pictured);
        self.context_menu = Some(opened);
        Ok(extent)
    }

    /// The menu that is open.
    pub(crate) fn menu_open(&self) -> Result<&Opened, Status> {
        self.context_menu.as_ref().ok_or(Status::NoAnswer)
    }

    /// The rows of the menus in a group of the menu that is open.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where none is open, and [`Status::OutOfRange`] past its groups.
    pub fn menu_lines(&self, group: usize) -> Result<Vec<usize>, Status> {
        let groups = &self.menu_open()?.offer.groups;
        let lines = groups.get(group).ok_or(Status::OutOfRange)?;
        Ok(lines.clone())
    }

    /// The line of the row at `index` was chosen in the menu that is open, which is over with that. What
    /// is left to the caller comes back as from [`Self::choose`].
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the menus have no such row, and [`Status::NoAnswer`] where no menu is
    /// open or it was about a document that is not in front any more.
    pub fn choose_in_the_menu(&mut self, index: usize) -> Result<(ActKind, f32), Status> {
        let row = menu::rows().get(index).ok_or(Status::OutOfRange)?;
        let opened = self.context_menu.take().ok_or(Status::NoAnswer)?;
        if let Some(held) = self.state.held() {
            self.say(held);
            return Ok((ActKind::Nothing, 0.0));
        }
        let entry = ENTRIES.iter().position(|entry| entry.label == row.label);
        let carried = entry
            .filter(|entry| opened.offer.groups.concat().contains(entry))
            .and_then(|entry| opened.chosen(&self.state, entry))
            .ok_or(Status::NoAnswer)?;
        let nothing = (ActKind::Nothing, 0.0);
        let answer = match carried {
            CarriedOut::AsFromAMenu(_) => return self.choose(index),
            CarriedOut::Send(commands) => {
                for command in commands {
                    self.dispatch(command);
                }
                nothing
            }
            CarriedOut::Hold(annotation) => {
                let said = self.state.showing.annotating.hold(annotation);
                self.say(said);
                self.repaint();
                nothing
            }
            CarriedOut::InTheBoxOf(comment, act) => {
                viewer_host::noting::for_a_note(self, comment, act);
                self.owe_what_moved();
                nothing
            }
            CarriedOut::Find(words) => {
                self.find_words(&words);
                (ActKind::Find, 0.0)
            }
            // The last document of a window goes with the window, which is the caller's to close.
            CarriedOut::Close(tab) if tab == self.focused_document() => {
                (ActKind::CloseDocument, 0.0)
            }
            CarriedOut::Close(tab) => {
                self.close_behind(tab)?;
                nothing
            }
            CarriedOut::ShowSigned(place) => {
                self.show_as_signed(place);
                nothing
            }
        };
        self.settle();
        Ok(answer)
    }

    /// Closes the document of the tab at `index`, which is behind another, and the one in front comes
    /// back.
    fn close_behind(&mut self, index: usize) -> Result<(), Status> {
        let front = self.state.documents.focused();
        let closing = self.state.documents.id_at(index);
        let closing = closing.ok_or(Status::OutOfRange)?;
        self.choose_document(index)?;
        // A print that is running keeps its document in front, and says so.
        if self.state.documents.focused() != closing {
            return Ok(());
        }
        self.close_document();
        // Not while the question about its unsaved work is up, which is about the document in sight.
        let place = |id: DocumentId| self.state.documents.index_of(id);
        if place(closing).is_none()
            && let Some(back) = place(front)
        {
            self.choose_document(back)?;
        }
        Ok(())
    }

    /// The words that are looked for, which the find bar shows when a menu opens it.
    #[must_use]
    pub fn needle(&self) -> &str {
        &self.state.needle
    }
}
