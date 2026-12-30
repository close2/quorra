//! The two dialogues that are a list, for a caller to put up: the ticks of *Save a Clean Copy…* (ADR
//! 11330) and the states of *Earlier States…* (ADR 11332). Their words and what an answer means are
//! `viewer_host::list_dialogue`'s.

use viewer_core::{Answer, Query};
use viewer_host::asker::ASKER_GONE;
use viewer_host::list_dialogue::{ListAnswer, ListAsked, ListOf, ListRow, Role, Typed};
use viewer_host::native_window::{NativeWindow as _, Sitting};

use super::Window;
use crate::Status;
use crate::keyboard::ActKind;

/// What is read of a list or of a row of it: `QUORRA_LIST_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum ListTextKind {
    /// The dialogue's title.
    Title = 0,
    /// The sentences over the list, one on a line.
    About = 1,
    /// What the button says that takes the answer.
    Go = 2,
    /// A row's name.
    Row = 3,
    /// The sentence under it.
    RowSentence = 4,
}

impl ListTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Title,
            1 => Self::About,
            2 => Self::Go,
            3 => Self::Row,
            4 => Self::RowSentence,
            _ => return None,
        })
    }
}

/// A list as it was asked, and the document it was asked of.
#[derive(Debug)]
pub struct AskedList {
    of: ListOf,
    asked: ListAsked,
    sitting: Sitting,
}

impl AskedList {
    /// How many rows it has.
    #[must_use]
    pub fn len(&self) -> usize {
        self.asked.rows.len()
    }

    /// Whether it has none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.asked.rows.is_empty()
    }

    fn row(&self, row: usize) -> Result<&ListRow, Status> {
        self.asked.rows.get(row).ok_or(Status::OutOfRange)
    }

    /// Whether the row is a tick, and whether it is ticked.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn tick(&self, row: usize) -> Result<(bool, bool), Status> {
        Ok(match self.row(row)?.role {
            Role::Tick(ticked) => (true, ticked),
            _ => (false, false),
        })
    }

    /// The words of `part`; `row` is read for the two that are a row's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn text(&self, part: ListTextKind, row: usize) -> Result<String, Status> {
        Ok(match part {
            ListTextKind::Title => self.asked.title.clone(),
            ListTextKind::About => self.asked.about.join("\n"),
            ListTextKind::Go => self.asked.go.clone(),
            ListTextKind::Row => self.row(row)?.title.clone(),
            ListTextKind::RowSentence => self.row(row)?.sentence.clone(),
        })
    }
}

impl Window {
    /// The list that `act` asks for, of the document in front.
    ///
    /// # Errors
    ///
    /// [`Status::WrongKind`] for an act that asks none, and [`Status::NoAnswer`] where no document is
    /// open.
    pub fn list_of(&self, act: ActKind) -> Result<AskedList, Status> {
        let of = match act {
            ActKind::CleanCopy => self.clean_copy_of_the_front(),
            ActKind::EarlierStates => ListOf::EarlierStates,
            _ => return Err(Status::WrongKind),
        };
        if !matches!(
            self.state.viewer.query(Query::CurrentPage),
            Answer::Page { .. }
        ) {
            return Err(Status::NoAnswer);
        }
        Ok(AskedList {
            asked: self.list_asked(&of),
            of,
            sitting: self.state.showing.sitting(),
        })
    }

    /// The list was answered: `ticked` for each row of ticks, `row` in a list of none. The caller does
    /// next what is handed back: [`ActKind::SaveCopy`] for the place of a clean copy, whose
    /// [`Self::copy_name`] is that copy's, and [`Self::save_copy`] writes it.
    ///
    /// Where another document took the front meanwhile nothing is done, which is said (ADR 9993).
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the answer has not a tick for each row of ticks, or names a row
    /// past the list.
    pub fn list_answered(
        &mut self,
        list: &AskedList,
        ticked: Vec<bool>,
        row: usize,
    ) -> Result<ActKind, Status> {
        let answered = if list.asked.is_a_choice() {
            row < list.len()
        } else {
            ticked.len() == list.len()
        };
        if !answered {
            return Err(Status::OutOfRange);
        }
        let mut next = ActKind::Nothing;
        if self.state.showing.sitting() == list.sitting {
            let answer = ListAnswer {
                ticked,
                row,
                typed: Typed::default(),
                // *Forget This File* stands in the list of the last files, which no act here asks.
                other: false,
            };
            if list.of == ListOf::EarlierStates {
                self.earlier_state_chosen(&answer);
            } else if let Some(copying) = list.of.copying(&answer) {
                self.copying = Some(copying);
                next = ActKind::SaveCopy;
            }
        } else {
            self.say(ASKER_GONE);
        }
        self.settle();
        Ok(next)
    }
}
