//! What the menus of the window behind the C interface hold beside the shared table: *Save a
//! Copy…*, and which commands are there while no document is open.
//!
//! **The row stands beside [`super::ENTRIES`] and not in it.** It asks the person where the copy
//! goes, which takes a dialogue of the window's own, and the table's rows are offered by every
//! window. It moves into the table with the first other window that has the dialogue.
//!
//! **A window may stand without a document**: a program started from its icon has none, and its
//! *Open…* is how it gets one. The table answers for a window with one, so what is left without it
//! is said here ([`Entry::without_a_document`]).

use super::{Chords, Does, ENTRIES, Entry, Heading, Needs, Picture, Task, Weight};
use crate::keys::{Key, Modifiers, System, WindowAct};

/// Why a command that is about a document can do nothing while none is open.
pub const NO_DOCUMENT: &str = "No document is open. Open… in the File menu opens one.";

/// The chord of [`SAVE_A_COPY`], on every system (ADR 10842).
const CTRL_SHIFT_S: Chords = Chords {
    windows: Some((Key::S, Modifiers::CTRL_SHIFT)),
    gnome: Some((Key::S, Modifiers::CTRL_SHIFT)),
    kde: Some((Key::S, Modifiers::CTRL_SHIFT)),
};

/// The document with what the person added, under a name they choose (ADR 10842 point 2).
///
/// What it [`Does`] is what its chord means to a window without the dialogue, which is a save: a
/// window with one looks for this row, and for its chord, before it asks the table.
pub static SAVE_A_COPY: Entry = Entry {
    heading: Heading::File,
    within: None,
    line: false,
    label: "Save a Copy…",
    tip: "Writes the document with what you added as another file, where you say.",
    does: Does::Chord {
        waiting: crate::keys::Waiting::Nothing,
    },
    chords: CTRL_SHIFT_S,
    task: Task::File,
    group: "",
    weight: Weight::Menu,
    row: None,
    picture: Picture::Family("Save Copy"),
    also: &["save as", "duplicate", "export"],
    needs: Needs::Nothing,
};

/// The entries of a window that has the dialogue [`SAVE_A_COPY`] needs, heading by heading in the
/// order its menus show them.
pub fn with_a_copy() -> impl Iterator<Item = &'static Entry> {
    Heading::shown().flat_map(|heading| {
        heading.entries().flat_map(|(_, entry)| {
            let copy = (entry.label == "Save").then_some(&SAVE_A_COPY);
            std::iter::once(entry).chain(copy)
        })
    })
}

/// The row of a window's menus that shows the entry of [`ENTRIES`] at `index`, counted as
/// [`with_a_copy`] counts them. Known by its name, which stands once.
#[must_use]
pub fn row_of(index: usize) -> Option<usize> {
    let wanted = ENTRIES.get(index)?;
    with_a_copy().position(|entry| entry.label == wanted.label)
}

impl Entry {
    /// Whether this is [`SAVE_A_COPY`], known by its name, which stands once.
    #[must_use]
    pub fn is_the_copy(&self) -> bool {
        self.label == SAVE_A_COPY.label
    }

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

    /// Every entry of the table is there once and in its heading, and the copy stands beneath
    /// *Save*, where every program with both has it.
    #[test]
    fn the_copy_is_the_one_row_more_and_stands_beneath_save() {
        let rows: Vec<_> = with_a_copy().collect();
        assert_eq!(rows.len(), ENTRIES.len() + 1);
        let at = rows
            .iter()
            .position(|entry| entry.is_the_copy())
            .expect("the copy is there");
        assert_eq!(rows[at - 1].label, "Save");
        for (index, entry) in ENTRIES.iter().enumerate() {
            let row = row_of(index).expect("a row for each entry");
            assert_eq!(rows[row], entry);
        }
        assert_eq!(row_of(ENTRIES.len()), None);
    }

    /// No entry of the table shows the copy's chord, and a picture is drawn for its name.
    #[test]
    fn the_copy_has_a_chord_and_a_picture_of_its_own() {
        for system in [System::Windows, System::Gnome, System::Kde, System::Plain] {
            let chord = SAVE_A_COPY.chord(system);
            assert!(chord.is_some());
            assert!(ENTRIES.iter().all(|entry| entry.chord(system) != chord));
        }
        assert!(crate::picture::picture(SAVE_A_COPY.label).is_some());
    }

    /// A window without a document opens one, finds a command or shows the notices, and says why it
    /// does no more.
    #[test]
    fn three_commands_need_no_document() {
        let usable: Vec<_> = with_a_copy()
            .filter(|entry| entry.without_a_document(System::Windows).is_ok())
            .map(|entry| entry.label)
            .collect();
        assert_eq!(usable, ["Open…", "Find a Command…", "Third-Party Notices"]);
    }
}
