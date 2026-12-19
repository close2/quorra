//! The window's commands as menu entries, stated once from the key table.
//!
//! # Why a menu at all
//!
//! [`crate::keys`] binds some forty commands, and a window that offers them by key alone has two
//! gaps a reader falls into (review 2392-Q10). A person who does not know the key cannot find the
//! command, since nothing on the screen names it; and a keyboard whose layout writes another
//! script reports another letter, so the binding is not there at all. A menu entry names the
//! command and works without a keyboard.
//!
//! # Why the entries are chords and not commands
//!
//! **An entry is the key table's own row, named by its chord**, and choosing it asks
//! [`crate::meaning`] what that chord means, exactly as a press does. So a menu and the keys
//! cannot disagree. A row moved to another key moves its entry's shortcut with it, and a command
//! the table gains without an entry here fails
//! `tests::every_command_the_key_table_states_has_an_entry`, which walks every key under every
//! modifier and asks that each meaning has an entry (ADR 4140).
//!
//! Three things are not a chord, and each is stated as such:
//!
//! - [`Does::NullFontSubstitute`], A738's reader setting, which no key states. The table's free
//!   letters would need a fourth host's translation (`viewer-ui`'s) to bind one, and a setting a
//!   reader turns on once does not need a key (ADR 4141).
//! - [`Does::Files`], §7.11.4's three file commands: attaching a file to the document or to a
//!   page, and removing one. Each begins with a dialogue that is the toolkit's, a chooser or a list
//!   of names, so the entry asks for the dialogue rather than meaning a key's command (review
//!   2392-Q08, ADR 4147). Each has a chord as well, shown beside it — Control with `d`, Control and
//!   Shift with `d`, Control with Delete — which is how `quorra`, with no menu, reaches the three:
//!   its dialogue is a typed line, a path for the two that attach and a name for the one that
//!   removes (ADRs 8662 and 8887, `doc/questions/A2558`).
//! - The condition a chord is read under. Escape means "stop the draw" only while the window has
//!   warned about one ([`Waiting::Warned`]), so that entry names the condition it is read under,
//!   rather than meaning whatever Escape means at the moment it is chosen.
//!
//! # What is not here
//!
//! **A presentation's rows.** Table 29's `FullScreen` shows "no menu bar, window controls, or any
//! other window visible", so no menu is on the screen while one runs. The arrows' presentation
//! meaning and Escape's leaving full screen stay with the keys.
//! **The restriction levels**, which are menus of their own ([`crate::Restrictions`]) and are
//! built from a policy rather than from this table.

use viewer_core::{Command, Edit, Viewer};

use crate::attaching::Files;
use crate::keys::{Decided, Key, Meaning, Mode, Modifiers, SELECT_FIRST, Waiting, meaning};
use crate::native_window::WindowState;

/// A heading of the window's menu bar, in the order the bar shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading {
    /// Opening, closing, saving, printing and archiving a document, and what it is signed with.
    Document,
    /// Changing what the reader has done to the document, and the text it shows.
    Edit,
    /// How the page is shown.
    View,
    /// Moving between pages, places and fields.
    Go,
}

impl Heading {
    /// Every heading, in the bar's order.
    pub const ALL: [Self; 4] = [Self::Document, Self::Edit, Self::View, Self::Go];

    /// What the bar says.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Document => "Document",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Go => "Go",
        }
    }
}

/// What choosing an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    /// What the key table says this chord means while the window is in `waiting`.
    Key {
        /// The key.
        key: Key,
        /// What is held with it.
        held: Modifiers,
        /// The condition the chord is read under: [`Waiting::Nothing`] except for the one row
        /// whose meaning depends on it.
        waiting: Waiting,
    },
    /// A738's reader setting: text under a null `/Font` entry drawn in the substitute, or not.
    /// A toggle, so a host shows it with a check mark ([`Entry::checked`]).
    NullFontSubstitute,
    /// One of §7.11.4's file commands, whose dialogue the window puts up ([`Chosen::files`]).
    Files(Files),
}

/// One entry of the window's menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// The heading it is under.
    pub heading: Heading,
    /// What it says.
    pub label: &'static str,
    /// What choosing it does.
    pub does: Does,
}

impl Entry {
    /// The chord a host shows beside the label, or nothing for an entry no key states.
    #[must_use]
    pub const fn chord(&self) -> Option<(Key, Modifiers)> {
        match self.does {
            Does::Key { key, held, .. } => Some((key, held)),
            Does::Files(files) => Some(files_chord(files)),
            Does::NullFontSubstitute => None,
        }
    }

    /// Whether a host shows the entry ticked: `Some` for a toggle, with its state in `window`.
    #[must_use]
    pub const fn checked(&self, window: &WindowState) -> Option<bool> {
        match self.does {
            Does::Key { .. } | Does::Files(_) => None,
            Does::NullFontSubstitute => Some(window.null_font_substitute),
        }
    }
}

/// An entry for the chord `key` with nothing held.
const fn key(heading: Heading, label: &'static str, key: Key) -> Entry {
    held(heading, label, key, Modifiers::NONE)
}

/// An entry for the chord `key` with `held` held.
const fn held(heading: Heading, label: &'static str, key: Key, held: Modifiers) -> Entry {
    Entry {
        heading,
        label,
        does: Does::Key {
            key,
            held,
            waiting: Waiting::Nothing,
        },
    }
}

/// An entry for one of §7.11.4's file commands.
const fn files(heading: Heading, label: &'static str, files: Files) -> Entry {
    Entry {
        heading,
        label,
        does: Does::Files(files),
    }
}

/// The chord [`crate::ctrl_meaning`] gives each of §7.11.4's file commands (ADR 8887).
///
/// The entry stays a [`Does::Files`] rather than a [`Does::Key`], because choosing it asks for the
/// dialogue and not for whatever its chord means at that moment; the chord is shown beside it,
/// and `every_file_command_is_an_entry` holds the two tables to one another.
const fn files_chord(files: Files) -> (Key, Modifiers) {
    match files {
        Files::AttachToDocument => (Key::D, Modifiers::CTRL),
        Files::AttachToPage => (Key::D, CTRL_SHIFT),
        Files::Detach => (Key::Delete, Modifiers::CTRL),
    }
}

/// Control and Shift together, which one row of [`crate::ctrl_meaning`] reads.
const CTRL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ctrl: true,
};

/// Every entry of the window's menus, heading by heading.
///
/// Where the table gives a command two chords, the entry shows the conventional one: Control with
/// a letter for copying, saving, printing and finding, which a person already knows from other
/// programs.
pub const ENTRIES: &[Entry] = &[
    held(Heading::Document, "Open…", Key::O, Modifiers::CTRL),
    held(
        Heading::Document,
        "Next document",
        Key::Tab,
        Modifiers::CTRL,
    ),
    held(Heading::Document, "Close document", Key::W, Modifiers::CTRL),
    held(Heading::Document, "Save", Key::S, Modifiers::CTRL),
    held(Heading::Document, "Print…", Key::P, Modifiers::CTRL),
    held(Heading::Document, "Archive…", Key::A, Modifiers::SHIFT),
    held(
        Heading::Document,
        "Choose the archive conversion…",
        Key::A,
        CTRL_SHIFT,
    ),
    held(
        Heading::Document,
        "Stop the conversion",
        Key::Escape,
        Modifiers::SHIFT,
    ),
    held(Heading::Document, "Preferences…", Key::P, CTRL_SHIFT),
    held(
        Heading::Document,
        "Signed revision",
        Key::O,
        Modifiers::SHIFT,
    ),
    held(
        Heading::Document,
        "Fetch the trusted lists",
        Key::T,
        Modifiers::SHIFT,
    ),
    held(
        Heading::Document,
        "Fetch the revocation status",
        Key::R,
        Modifiers::SHIFT,
    ),
    held(
        Heading::Document,
        "Save the fetched revocation material",
        Key::R,
        CTRL_SHIFT,
    ),
    key(Heading::Document, "Restriction levels", Key::R),
    key(Heading::Document, "Notices", Key::Question),
    key(Heading::Edit, "Undo", Key::Z),
    key(Heading::Edit, "Redo", Key::Y),
    held(Heading::Edit, "Copy", Key::C, Modifiers::CTRL),
    key(Heading::Edit, "Select all", Key::A),
    key(Heading::Edit, "Clear the selection", Key::Escape),
    held(Heading::Edit, "Find", Key::F, Modifiers::CTRL),
    key(Heading::Edit, "Highlight the selection", Key::H),
    key(Heading::Edit, "Strike out the selection", Key::K),
    key(Heading::Edit, "Free text annotation", Key::T),
    key(Heading::Edit, "Hold an annotation", Key::E),
    key(Heading::Edit, "Delete the held annotation", Key::Delete),
    files(
        Heading::Edit,
        "Attach a file to the document…",
        Files::AttachToDocument,
    ),
    files(
        Heading::Edit,
        "Attach a file to a page…",
        Files::AttachToPage,
    ),
    files(Heading::Edit, "Remove an attached file…", Files::Detach),
    key(Heading::View, "Zoom in", Key::Plus),
    key(Heading::View, "Zoom out", Key::Minus),
    key(Heading::View, "Fit the page", Key::Zero),
    key(Heading::View, "Fit the form's fields", Key::W),
    key(Heading::View, "Next page layout", Key::L),
    key(Heading::View, "Pages panel", Key::O),
    key(Heading::View, "Present", Key::P),
    key(Heading::View, "Scroll up", Key::Up),
    key(Heading::View, "Scroll down", Key::Down),
    key(Heading::View, "Measure", Key::M),
    held(
        Heading::View,
        "Simulate the separations",
        Key::S,
        Modifiers::SHIFT,
    ),
    key(Heading::View, "Page boundary guidelines", Key::B),
    Entry {
        heading: Heading::View,
        label: "Draw text with no font in a substitute",
        does: Does::NullFontSubstitute,
    },
    Entry {
        heading: Heading::View,
        label: "Stop the draw",
        does: Does::Key {
            key: Key::Escape,
            held: Modifiers::NONE,
            waiting: Waiting::Warned,
        },
    },
    key(Heading::Go, "Next page", Key::Right),
    key(Heading::Go, "Previous page", Key::Left),
    key(Heading::Go, "First page", Key::Home),
    key(Heading::Go, "Last page", Key::End),
    held(Heading::Go, "Back", Key::Left, Modifiers::SHIFT),
    held(Heading::Go, "Forward", Key::Right, Modifiers::SHIFT),
    key(Heading::Go, "Next field", Key::Tab),
    held(Heading::Go, "Previous field", Key::Tab, Modifiers::SHIFT),
];

/// What choosing an entry decided, and the sentence a toggle says about itself.
#[derive(Debug)]
pub struct Chosen {
    /// What the window does: the same answer a key press gets from [`crate::decide`].
    pub decided: Decided,
    /// The sentence the window says, for an entry whose state changed and no message reports.
    pub said: Option<String>,
    /// The file dialogue the window puts up, for a [`Does::Files`] entry.
    pub files: Option<Files>,
}

/// The window chose `entry` from its menus.
///
/// A chord's entry is the chord's meaning in this window's mode, with the one check
/// [`crate::decide`] makes before sending a markup: §12.5.6.10's markups mark up a selection,
/// and with none the window says so. A §12.5.1 push-button with the keyboard does not take it,
/// as it takes Space and Enter from a press: a menu entry is addressed to the window, not to the
/// focused field. The toggle is moved here, in `window`, which is the record of what was last sent
/// (ADR 4141).
pub fn chosen(window: &mut WindowState, entry: &Entry) -> Chosen {
    match entry.does {
        Does::Key { key, held, waiting } => {
            let mode = Mode::of(&window.presenting);
            let decided = match meaning(key, held, mode, waiting) {
                None => Decided::Nothing,
                Some(Meaning::Window(act)) => Decided::Window(act),
                Some(Meaning::Send(Command::Edit(Edit::Markup { .. })))
                    if !selected(&window.viewer) =>
                {
                    Decided::Say(SELECT_FIRST.to_owned())
                }
                Some(Meaning::Send(command)) => Decided::Send(command),
            };
            Chosen {
                decided,
                said: None,
                files: None,
            }
        }
        Does::NullFontSubstitute => {
            window.null_font_substitute = !window.null_font_substitute;
            Chosen {
                decided: Decided::Send(Command::NullFontSubstitute(window.null_font_substitute)),
                said: Some(null_font_note(window.null_font_substitute)),
                files: None,
            }
        }
        Does::Files(files) => Chosen {
            decided: Decided::Nothing,
            said: None,
            files: Some(files),
        },
    }
}

/// What the window says when the reader turns A738's setting on or off.
#[must_use]
pub fn null_font_note(substitute: bool) -> String {
    if substitute {
        "text under a null /Font entry is drawn in the substitute (§9.3.1, A738)".to_owned()
    } else {
        "text under a null /Font entry is not drawn (§7.3.9, A738)".to_owned()
    }
}

/// Whether the viewer has a selection a markup could mark up.
fn selected(viewer: &Viewer) -> bool {
    matches!(viewer.query(viewer_core::Query::Selection),
        viewer_core::Answer::Selected(selection) if !selection.quads.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{Does, ENTRIES, Files, Heading};
    use crate::keys::{Key, Meaning, Mode, Modifiers, Waiting, WindowAct, meaning};

    /// Every chord's meaning, as text: the key table's whole answer in the mode a menu is shown.
    fn stated() -> Vec<String> {
        let mut found = Vec::new();
        for key in Key::ALL {
            for shift in [false, true] {
                for ctrl in [false, true] {
                    for waiting in [Waiting::Nothing, Waiting::Warned] {
                        let held = Modifiers { shift, ctrl };
                        if let Some(meant) = meaning(*key, held, Mode::Reading, waiting) {
                            let text = format!("{meant:?}");
                            if !found.contains(&text) {
                                found.push(text);
                            }
                        }
                    }
                }
            }
        }
        found
    }

    /// What each entry's chord means, as text.
    fn offered() -> Vec<(&'static str, String)> {
        ENTRIES
            .iter()
            .filter_map(|entry| match entry.does {
                Does::Key { key, held, waiting } => meaning(key, held, Mode::Reading, waiting)
                    .map(|meant| (entry.label, format!("{meant:?}"))),
                // What the entry asks for is the act its chord means, which is what
                // `every_file_command_is_an_entry` holds it to.
                Does::Files(files) => Some((
                    entry.label,
                    format!("{:?}", Meaning::Window(WindowAct::Files(files))),
                )),
                Does::NullFontSubstitute => None,
            })
            .collect()
    }

    /// **The instrument that keeps the menu and the keys from drifting** (ADR 4140): every
    /// meaning the table states outside a presentation is some entry's, so a row added to
    /// [`crate::keys`] without an entry fails here.
    #[test]
    fn every_command_the_key_table_states_has_an_entry() {
        let offered = offered();
        for meant in stated() {
            assert!(
                offered.iter().any(|(_, text)| *text == meant),
                "the key table states {meant} and no menu entry offers it"
            );
        }
    }

    /// Every entry's chord means something, and no two entries mean the same thing.
    #[test]
    fn every_entry_is_one_meaning_of_its_own() {
        let chords = ENTRIES
            .iter()
            .filter(|entry| matches!(entry.does, Does::Key { .. } | Does::Files(_)))
            .count();
        let offered = offered();
        assert_eq!(offered.len(), chords, "an entry's chord means nothing");
        for (index, (label, text)) in offered.iter().enumerate() {
            assert!(
                offered[index + 1..].iter().all(|(_, other)| other != text),
                "{label} offers {text}, which another entry already offers"
            );
        }
    }

    /// **The label is pinned to the meaning**: a row moved to another command fails here rather
    /// than leaving a menu entry that says one thing and does another.
    #[test]
    fn each_label_names_what_its_chord_means() {
        let expected = [
            ("Open…", "Window(OpenDocument)"),
            ("Next document", "Window(NextDocument)"),
            ("Close document", "Window(CloseDocument)"),
            ("Save", "Send(Save)"),
            ("Print…", "Window(Print)"),
            ("Archive…", "Window(Archive)"),
            ("Choose the archive conversion…", "Window(ChooseArchive)"),
            ("Stop the conversion", "Window(StopArchive)"),
            ("Preferences…", "Window(Preferences)"),
            ("Signed revision", "Window(SignedRevision)"),
            ("Fetch the trusted lists", "Window(TrustedLists)"),
            ("Fetch the revocation status", "Window(FetchRevocation)"),
            (
                "Save the fetched revocation material",
                "Window(SaveRevocation)",
            ),
            ("Restriction levels", "Window(Restrictions)"),
            ("Notices", "Window(Notices)"),
            ("Undo", "Send(Undo)"),
            ("Redo", "Send(Redo)"),
            ("Copy", "Window(Copy)"),
            ("Select all", "Send(Select(All))"),
            ("Clear the selection", "Send(Select(None))"),
            ("Find", "Window(Find)"),
            ("Highlight the selection", "Highlight"),
            ("Strike out the selection", "StrikeOut"),
            ("Free text annotation", "Window(FreeText)"),
            ("Hold an annotation", "Window(Arrange)"),
            ("Delete the held annotation", "Window(DeleteHeld)"),
            (
                "Attach a file to the document…",
                "Window(Files(AttachToDocument))",
            ),
            ("Attach a file to a page…", "Window(Files(AttachToPage))"),
            ("Remove an attached file…", "Window(Files(Detach))"),
            ("Zoom in", "zoom: In"),
            ("Zoom out", "zoom: Out"),
            ("Fit the page", "zoom: FitPage"),
            ("Fit the form's fields", "Window(FitControls)"),
            ("Next page layout", "Window(NextLayout)"),
            ("Pages panel", "Window(Panel)"),
            ("Present", "Window(Present)"),
            ("Scroll up", "Window(ScrollBy(-"),
            ("Scroll down", "Window(ScrollBy(6"),
            ("Measure", "Window(Measure)"),
            ("Simulate the separations", "Window(Separations)"),
            ("Page boundary guidelines", "Window(Guidelines)"),
            ("Stop the draw", "Window(AbortDrawing)"),
            ("Next page", "Send(GoTo(Next))"),
            ("Previous page", "Send(GoTo(Previous))"),
            ("First page", "Send(GoTo(First))"),
            ("Last page", "Send(GoTo(Last))"),
            ("Back", "Send(History(Back))"),
            ("Forward", "Send(History(Forward))"),
            ("Next field", "Send(Focused(Next))"),
            ("Previous field", "Send(Focused(Previous))"),
        ];
        let offered = offered();
        assert_eq!(offered.len(), expected.len());
        for ((label, text), (wanted, fragment)) in offered.iter().zip(expected) {
            assert_eq!(*label, wanted);
            assert!(text.contains(fragment), "{label} means {text}");
        }
    }

    /// 2392-Q08: each of §7.11.4's three file commands is an entry that asks for its dialogue
    /// (ADR 4147), and the chord shown beside it is the one the key table reads as that same
    /// dialogue (ADR 8887), outside a presentation and nowhere inside one.
    #[test]
    fn every_file_command_is_an_entry() {
        for wanted in [Files::AttachToDocument, Files::AttachToPage, Files::Detach] {
            let entry = ENTRIES
                .iter()
                .find(|entry| entry.does == Does::Files(wanted))
                .unwrap_or_else(|| panic!("no menu entry offers {wanted:?}"));
            assert_eq!(entry.heading, Heading::Edit);
            let (key, held) = entry.chord().expect("a file command has a chord");
            assert!(
                matches!(
                    meaning(key, held, Mode::Reading, Waiting::Nothing),
                    Some(Meaning::Window(WindowAct::Files(chosen))) if chosen == wanted
                ),
                "{wanted:?}'s chord is its dialogue"
            );
            assert!(
                meaning(key, held, Mode::Presenting, Waiting::Nothing).is_none(),
                "and means nothing while a presentation holds the screen"
            );
        }
    }

    /// Every heading holds an entry, and every entry's heading is on the bar.
    #[test]
    fn every_heading_is_on_the_bar_and_used() {
        for heading in Heading::ALL {
            assert!(ENTRIES.iter().any(|entry| entry.heading == heading));
        }
        for entry in ENTRIES {
            assert!(Heading::ALL.contains(&entry.heading));
        }
    }
}
