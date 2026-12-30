//! What the menus of the window behind the C interface leave out of the shared table, and which
//! commands are there while no document is open.
//!
//! **Its *Save* writes beside the document**, since the way a file is put in place on the system it
//! runs on is not built yet ([`crate::saving::save_update`]), and it has no line to ask on. So the two
//! rows that say where a save goes would switch nothing there, and are not its rows.
//!
//! **A window may stand without a document**: a program started from its icon has none, and its
//! *Open…* is how it gets one. The table answers for a window with one, so what is left without it
//! is said here ([`Entry::without_a_document`]).

use super::{Does, ENTRIES, Entry};
use crate::keys::{System, WindowAct};

/// Why a command that is about a document can do nothing while none is open.
pub const NO_DOCUMENT: &str = "No document is open. Open… in the File menu opens one.";

/// The entries of the window behind the C interface, in the table's order: all but those that say
/// where a save goes.
pub fn rows_of_the_c_interface() -> impl Iterator<Item = &'static Entry> {
    ENTRIES
        .iter()
        .filter(|entry| !matches!(entry.does, Does::SavesTo(_)))
}

/// The row of that window's menus that shows the entry of [`ENTRIES`] at `index`, counted as
/// [`rows_of_the_c_interface`] counts them, or nothing where it has none. Known by its name, which
/// stands once.
#[must_use]
pub fn row_of(index: usize) -> Option<usize> {
    let wanted = ENTRIES.get(index)?;
    rows_of_the_c_interface().position(|entry| entry.label == wanted.label)
}

impl Entry {
    /// What a window on `system` that has no document does for the entry: opening one, looking
    /// for a command, and showing what the program is made of.
    ///
    /// # Errors
    ///
    /// [`NO_DOCUMENT`] for every other entry, which is the sentence that says why.
    pub fn without_a_document(&self, system: System) -> Result<WindowAct, &'static str> {
        match self.acts(system) {
            Some(act @ (WindowAct::OpenDocument | WindowAct::FindCommand | WindowAct::Notices)) => {
                Ok(act)
            }
            _ => Err(NO_DOCUMENT),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry of the table but the two of *Save Goes* is a row, and *Save a Copy…* stands
    /// beneath *Save*, where every program with both has it.
    #[test]
    fn the_rows_are_the_table_without_where_a_save_goes() {
        let rows: Vec<_> = rows_of_the_c_interface().collect();
        assert_eq!(rows.len(), ENTRIES.len() - 2);
        for (index, entry) in ENTRIES.iter().enumerate() {
            let row = row_of(index).map(|row| rows[row]);
            let there = !matches!(entry.does, Does::SavesTo(_));
            assert_eq!(row, there.then_some(entry));
        }
        assert_eq!(row_of(ENTRIES.len()), None);
        let copy = rows
            .iter()
            .position(|entry| entry.label == "Save a Copy…")
            .expect("the copy is there");
        assert_eq!(rows[copy - 1].label, "Save");
        assert!(crate::picture::picture(rows[copy].label).is_some());
    }

    /// A window without a document opens one, finds a command or shows the notices, and says why it
    /// does no more.
    #[test]
    fn three_commands_need_no_document() {
        let usable: Vec<_> = rows_of_the_c_interface()
            .filter(|entry| entry.without_a_document(System::Windows).is_ok())
            .map(|entry| entry.label)
            .collect();
        assert_eq!(usable, ["Open…", "Find a Command…", "Third-Party Notices"]);
    }
}
