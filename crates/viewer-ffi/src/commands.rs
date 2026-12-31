//! *Find a Command…* crossed to C: what a person typed, and the commands it may mean (ADR 11205).
//!
//! `viewer_host::command_search` is the whole of the search, as in the Qt and the GTK window (ADR
//! 11166). It looks through the rows a C caller's menus have ([`crate::menu::rows`]), so that *Save
//! a Copy…* is found too, and answers with a row for each line: its name, its key and its picture
//! are read as a menu's are.

use viewer_host::command_search::{KEYS, Line, PROMPT, Recent, found, nothing_found};

use crate::keyboard::SYSTEM;
use crate::{Status, Window, menu};

/// What is read of the list in words: `QUORRA_COMMANDS_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CommandsTextKind {
    /// What stands beneath a line's name: the way to it, or why it can do nothing now.
    Beneath = 0,
    /// What the list says where it is empty.
    Nothing = 1,
    /// What stands in the empty field.
    Prompt = 2,
    /// What the keys do while the list is up.
    Keys = 3,
}

impl CommandsTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Beneath,
            1 => Self::Nothing,
            2 => Self::Prompt,
            3 => Self::Keys,
            _ => return None,
        })
    }
}

/// The commands something typed may mean, the likeliest first.
#[derive(Debug)]
pub struct FoundCommands {
    typed: String,
    lines: Vec<Line>,
}

impl FoundCommands {
    /// What `typed` finds in `window`, or in one that has no document yet.
    #[must_use]
    pub fn look(window: Option<&Window>, typed: String) -> Self {
        let none = Recent::default();
        let recent = window.map_or(&none, |window| &window.state.recent_commands);
        let mut lines = found(SYSTEM, &typed, recent, &|entry| menu::reason(window, entry));
        if let Some(window) = window {
            window.steps().beneath(&mut lines);
        }
        Self { typed, lines }
    }

    /// How many there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// Whether nothing was found.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// The row of the menus the line at `index` is about, and whether it can do nothing now.
    #[must_use]
    pub fn row(&self, index: usize) -> Option<(usize, bool)> {
        let line = self.lines.get(index)?;
        Some((line.entry, line.dimmed.is_some()))
    }

    /// The words of `part`, `index` the line, which [`CommandsTextKind::Beneath`] alone reads.
    #[must_use]
    pub fn text(&self, part: CommandsTextKind, index: usize) -> Option<String> {
        Some(match part {
            CommandsTextKind::Beneath => self.lines.get(index)?.beneath(),
            CommandsTextKind::Nothing => nothing_found(&self.typed),
            CommandsTextKind::Prompt => PROMPT.to_owned(),
            CommandsTextKind::Keys => KEYS.to_owned(),
        })
    }
}

impl Window {
    /// The command of the row at `index` was chosen from the list, whose head it stands at from now
    /// on while nothing is typed.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] where the menus have no such row.
    pub fn command_used(&mut self, index: usize) -> Result<(), Status> {
        if index >= menu::rows().len() {
            return Err(Status::OutOfRange);
        }
        self.state.recent_commands.used(index);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(found: &FoundCommands) -> Vec<&'static str> {
        (0..found.len())
            .filter_map(|index| found.row(index))
            .map(|(row, _)| menu::rows()[row].label)
            .collect()
    }

    /// Without a document every command is listed, what opens one can be used, and each other says
    /// why not in place of the way to it.
    #[test]
    fn the_list_is_there_without_a_document() {
        let all = FoundCommands::look(None, String::new());
        assert_eq!(all.len(), menu::rows().len() - 1, "all but the search");
        let usable: Vec<_> = (0..all.len())
            .filter_map(|index| all.row(index))
            .filter(|(_, dimmed)| !dimmed)
            .map(|(row, _)| menu::rows()[row].label)
            .collect();
        assert_eq!(usable, ["Open…", "Settings…", "Third-Party Notices"]);
        let print = FoundCommands::look(None, "print".to_owned());
        let beneath = print.text(CommandsTextKind::Beneath, 0).expect("a line");
        assert!(beneath.contains("No document is open"), "{beneath}");
    }

    /// The row that stands beside the shared table is found by its name and by other programs' word
    /// for it, and a word nothing has is said back.
    #[test]
    fn the_copy_is_found_and_nothing_is_said_plainly() {
        for typed in ["save a copy", "save as"] {
            let found = FoundCommands::look(None, typed.to_owned());
            assert_eq!(labels(&found).first(), Some(&"Save a Copy…"), "{typed}");
        }
        let none = FoundCommands::look(None, "xyzzy".to_owned());
        assert!(none.is_empty());
        let said = none.text(CommandsTextKind::Nothing, 0).expect("a sentence");
        assert!(said.contains("xyzzy"), "{said}");
        assert_eq!(none.text(CommandsTextKind::Beneath, 0), None);
    }
}
