//! Which commands are there while no document is open.
//!
//! **A window may stand without a document**: a program started from its icon has none, and its
//! *Open…* is how it gets one. The table answers for a window with one, so what is left without it
//! is said here ([`Entry::without_a_document`]).

use super::Entry;
use crate::keys::{System, WindowAct};

/// Why a command that is about a document can do nothing while none is open.
pub const NO_DOCUMENT: &str = "No document is open. Open… in the File menu opens one.";

impl Entry {
    /// What a window on `system` that has no document does for the entry: opening one, looking
    /// for a command, the settings, and showing what the program is made of.
    ///
    /// # Errors
    ///
    /// [`NO_DOCUMENT`] for every other entry, which is the sentence that says why.
    pub fn without_a_document(&self, system: System) -> Result<WindowAct, &'static str> {
        match self.acts(system) {
            Some(
                act @ (WindowAct::OpenDocument
                | WindowAct::FindCommand
                | WindowAct::Preferences
                | WindowAct::Notices),
            ) => Ok(act),
            _ => Err(NO_DOCUMENT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::ENTRIES;

    /// *Save a Copy…* stands beneath *Save*, where every program with both has it.
    #[test]
    fn a_copy_stands_beneath_save() {
        let copy = ENTRIES
            .iter()
            .position(|entry| entry.label == "Save a Copy…")
            .expect("the copy is there");
        assert_eq!(ENTRIES[copy - 1].label, "Save");
        assert!(crate::picture::picture(ENTRIES[copy].label).is_some());
    }

    /// A window without a document opens one, finds a command or shows the settings or the notices, and
    /// says why it does no more.
    #[test]
    fn four_commands_need_no_document() {
        let usable: Vec<_> = ENTRIES
            .iter()
            .filter(|entry| entry.without_a_document(System::Windows).is_ok())
            .map(|entry| entry.label)
            .collect();
        assert_eq!(
            usable,
            [
                "Open…",
                "Settings…",
                "Find a Command…",
                "Third-Party Notices"
            ]
        );
    }
}
