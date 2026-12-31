//! Two acts a document asks of this machine on its own initiative, each at `CLAUDE.md` principle
//! 3's four levels (`doc/questions/A1157`, ADR 3991): §12.7.6.4's import of a file beside the
//! document into its form, and Table 29's `/PageMode /FullScreen`.
//!
//! **Why these two have levels and three neighbours do not.** Both are the document acting on the
//! reader's files and the reader's screen, which is what the four levels exist for, and both are
//! acts a reader may reasonably want to be asked about first — the owner's answer, `ask` by
//! default. A launch action naming a program (ADR 1358) and a link whose scheme is not `http`,
//! `https` or `mailto` (ADR 1155) stay refused at every level: they are the sandbox's boundary,
//! which principle 3 says is not negotiable, and a level would make it one. A script's
//! `this.print()` stays outside RFC 0008's tier under `doc/questions/A193`.
//!
//! **The policy is asked once, here**, and a window carries out the verdict: [`importing`] and
//! [`entering_full_screen`] are the whole of the decision, so the four windows cannot come to
//! answer one level two ways.

/// The word a person types to say what this reader does when a form's import-data action names a
/// file beside the document.
///
/// [`super::LAUNCHED_DOCUMENTS`]' four-word shape, for the act [`ImportedData`] governs.
pub const IMPORT_DATA: &str = "--import-data=";

/// The word a person types to say what this reader does when a document asks to open full
/// screen.
pub const FULL_SCREEN: &str = "--full-screen=";

/// What this reader does when §12.7.6.4's import-data action names a file beside the document.
///
/// What the file may be is still [`super::read_import`]'s one rule — a relative path in or below
/// the open document's directory — at every level: the level decides whether the act happens, and
/// never widens which files it may reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImportedData {
    /// Read nothing, and say which file the document named.
    Refuse,
    /// Put the file to the person first, and read it on a `yes` — the owner's default
    /// (`doc/questions/A1157`).
    #[default]
    Ask,
    /// Read it, and say that it was read without asking.
    Warn,
    /// Read it.
    Read,
}

impl ImportedData {
    /// All four, in the order a person reads them: least permissive to most.
    pub const ALL: [Self; 4] = [Self::Refuse, Self::Ask, Self::Warn, Self::Read];

    /// The word [`IMPORT_DATA`] takes for this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Ask => "ask",
            Self::Warn => "warn",
            Self::Read => "read",
        }
    }

    /// The level a word names, or `None` for a word that names none.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == word)
    }
}

/// What this reader does when Table 29's `/PageMode` asks for `FullScreen`.
///
/// Escape leaves full screen at every level, and the reader's own key enters it at every level:
/// this decides only whether the *document's* request is obeyed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FullScreen {
    /// Open in the window, and say that the document asked for the whole screen.
    Refuse,
    /// Open in the window and put the request to the person; a `yes` takes the whole screen — the
    /// owner's default (`doc/questions/A1157`).
    #[default]
    Ask,
    /// Take the whole screen, and say that it was taken without asking.
    Warn,
    /// Take the whole screen.
    Enter,
}

impl FullScreen {
    /// All four, in the order a person reads them: least permissive to most.
    pub const ALL: [Self; 4] = [Self::Refuse, Self::Ask, Self::Warn, Self::Enter];

    /// The word [`FULL_SCREEN`] takes for this level.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Ask => "ask",
            Self::Warn => "warn",
            Self::Enter => "enter",
        }
    }

    /// The level a word names, or `None` for a word that names none.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.as_str() == word)
    }
}

/// Reads [`IMPORT_DATA`]'s word onto a level, or says what is wrong with it.
///
/// # Errors
///
/// The sentence to print, naming every word this option takes.
pub fn imported_data(word: &str) -> Result<ImportedData, super::SettingError> {
    ImportedData::parse(word).ok_or_else(|| super::SettingError::NoSuchWord {
        setting: super::Setting::ImportData,
        word: word.to_owned(),
    })
}

/// Reads [`FULL_SCREEN`]'s word onto a level, or says what is wrong with it.
///
/// # Errors
///
/// The sentence to print, naming every word this option takes.
pub fn full_screen(word: &str) -> Result<FullScreen, super::SettingError> {
    FullScreen::parse(word).ok_or_else(|| super::SettingError::NoSuchWord {
        setting: super::Setting::FullScreen,
        word: word.to_owned(),
    })
}

/// What a window does with §12.7.6.4's import at the level it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Importing {
    /// Read the file under [`super::read_import`]'s rule, and say this first where it is `Some`.
    Read(Option<String>),
    /// Put this question to the person, and read the file on a `yes`.
    Ask(crate::restriction::Question),
    /// Read nothing. The sentence says what the document named and why it was not read.
    Refuse(String),
}

/// The file `purpose` names, `name`, at the import level `level`.
///
/// The level governs §12.7.6.4's act only, reading another file's values into the form, so only
/// [`viewer_core::Purpose::ImportData`] meets it. [`viewer_core::Purpose::TargetRoot`] is
/// §12.6.4.4's root document of an embedded go-to: it reads nothing into a form, and asking a
/// reader about an import there would misname the act. It is read under [`super::read_import`]'s
/// rule alone, where ADRs 1227 and 1239 left it, and this one function is where every window
/// learns so (ADR 8182). The purposes [`super::under_remote_documents`] routes never reach it.
#[must_use]
pub fn importing(purpose: viewer_core::Purpose, name: &str, level: ImportedData) -> Importing {
    if purpose != viewer_core::Purpose::ImportData {
        return Importing::Read(None);
    }
    let named = super::quoted(name);
    match level {
        ImportedData::Refuse => Importing::Refuse(format!(
            "ImportData: this document asks to read {named} into its form (ISO 32000-2 \
             §12.7.6.4); not read, because this reader is set so ({IMPORT_DATA}{}). The settings, \
                     under What a Document May Do, change that ({IMPORT_DATA}{} asks first)",
            ImportedData::Refuse.as_str(),
            ImportedData::Ask.as_str()
        )),
        ImportedData::Ask => Importing::Ask(asked_to_import(name)),
        ImportedData::Warn => Importing::Read(Some(format!(
            "ImportData: this document read {named} into its form without asking (ISO 32000-2 \
             §12.7.6.4), because this reader is set so ({IMPORT_DATA}{})",
            ImportedData::Warn.as_str()
        ))),
        ImportedData::Read => Importing::Read(None),
    }
}

/// What a window puts in front of a person at [`ImportedData::Ask`].
#[must_use]
pub fn asked_to_import(name: &str) -> crate::restriction::Question {
    crate::restriction::Question {
        reasons: format!(
            "This document asks to read the file {}, beside it on this machine, into its form \
             (ISO 32000-2 §12.7.6.4's import-data action). Only a file in or below the \
             document's own directory can be read.",
            super::shown_in_a_question(name)
        ),
        choice: format!(
            "You have set this reader to ask before a document reads a file into its form \
             ({IMPORT_DATA}{}). \"{}\" reads this one and leaves the level where it is; \"{}\" \
             reads nothing. The settings, under What a Document May Do, change that \
             ({IMPORT_DATA}{} stops the question being asked, and {IMPORT_DATA}{} stops such a \
             file being read at all).",
            ImportedData::Ask.as_str(),
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT,
            ImportedData::Read.as_str(),
            ImportedData::Refuse.as_str()
        ),
    }
}

/// What a window says after a person declined an import.
#[must_use]
pub fn import_declined(name: &str) -> String {
    format!(
        "ImportData: {} was not read into the form — you answered \"{}\"",
        super::quoted(name),
        crate::restriction::DO_NOT
    )
}

/// What a window says after a yes to reading the file `name` for a document that closed while the
/// question waited: there is no form left to fill and no link left to follow (ADR 9742).
#[must_use]
pub fn asker_closed(name: &str) -> String {
    format!(
        "{} was not read: the document that asked for it was closed before you answered",
        super::quoted(name)
    )
}

/// What a window says after a yes to presenting a document that closed while the question waited.
pub const PRESENTED_DOCUMENT_CLOSED: &str =
    "nothing is presented full screen: the document that asked was closed before you answered";

/// What a window does with Table 29's `/PageMode /FullScreen` at the level it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entering {
    /// Take the whole screen, and say this where it is `Some`.
    Enter(Option<String>),
    /// Open in the window and put this question to the person; a `yes` takes the whole screen.
    Ask(crate::restriction::Question),
    /// Open in the window. The sentence says the document asked and why it was not obeyed.
    Stay(String),
}

/// Table 29's `FullScreen` at `level`.
#[must_use]
pub fn entering_full_screen(level: FullScreen, signed: impl Fn() -> bool) -> Entering {
    match level {
        FullScreen::Warn | FullScreen::Enter if signed() => Entering::Stay(
            "this document asks to open full screen (ISO 32000-2 Table 29's /PageMode \
             FullScreen); it opens in the window, because it is signed and full screen hides the \
             line that says whether the signature can be relied on — p presents full screen when \
             you choose"
                .to_owned(),
        ),
        FullScreen::Refuse => Entering::Stay(format!(
            "this document asks to open full screen (ISO 32000-2 Table 29's /PageMode \
             FullScreen); it opens in the window, because this reader is set so \
             ({FULL_SCREEN}{}) — p presents full screen when you choose",
            FullScreen::Refuse.as_str()
        )),
        FullScreen::Ask => Entering::Ask(asked_to_enter_full_screen()),
        FullScreen::Warn => Entering::Enter(Some(format!(
            "this document took the whole screen without asking (ISO 32000-2 Table 29's /PageMode \
             FullScreen), because this reader is set so ({FULL_SCREEN}{}) — Escape comes back",
            FullScreen::Warn.as_str()
        ))),
        FullScreen::Enter => Entering::Enter(None),
    }
}

/// What a window puts in front of a person at [`FullScreen::Ask`].
#[must_use]
pub fn asked_to_enter_full_screen() -> crate::restriction::Question {
    crate::restriction::Question {
        reasons: "This document asks to open full screen, with no menu bar, window controls or \
                  any other window visible (ISO 32000-2 Table 29's /PageMode FullScreen). Escape \
                  leaves full screen."
            .to_owned(),
        choice: format!(
            "You have set this reader to ask before a document takes the whole screen \
             ({FULL_SCREEN}{}). \"{}\" presents it full screen and leaves the level where it is; \
             \"{}\" keeps it in the window. The settings, under What a Document May Do, change that \
             ({FULL_SCREEN}{} stops the question being asked, and {FULL_SCREEN}{} keeps every \
             such document in the window).",
            FullScreen::Ask.as_str(),
            crate::restriction::GO_AHEAD,
            crate::restriction::DO_NOT,
            FullScreen::Enter.as_str(),
            FullScreen::Refuse.as_str()
        ),
    }
}

/// What a window says after a person kept a document out of full screen.
#[must_use]
pub fn full_screen_declined() -> String {
    format!(
        "the document stays in the window — you answered \"{}\"; p presents full screen when you \
         choose",
        crate::restriction::DO_NOT
    )
}

#[cfg(test)]
mod tests {
    use super::{
        Entering, FullScreen, ImportedData, Importing, entering_full_screen, full_screen,
        imported_data, importing,
    };

    /// The owner's default for both is `ask` (`doc/questions/A1157`).
    #[test]
    fn both_acts_ask_by_default() {
        assert_eq!(ImportedData::default(), ImportedData::Ask);
        assert_eq!(FullScreen::default(), FullScreen::Ask);
    }

    /// Each word reads back onto its level, and a word that names none says which ones do.
    #[test]
    fn every_word_reads_back_and_a_wrong_one_names_the_four() {
        for level in ImportedData::ALL {
            assert_eq!(imported_data(level.as_str()), Ok(level));
        }
        for level in FullScreen::ALL {
            assert_eq!(full_screen(level.as_str()), Ok(level));
        }
        let wrong = imported_data("open").unwrap_err().to_string();
        assert!(wrong.contains("refuse, ask, warn, read"), "{wrong}");
        let wrong = full_screen("yes").unwrap_err().to_string();
        assert!(wrong.contains("refuse, ask, warn, enter"), "{wrong}");
    }

    /// The four levels of the import: refuse reads nothing and says so, ask asks, warn reads and
    /// says so, read reads.
    #[test]
    fn the_import_at_each_level() {
        let Importing::Refuse(said) = importing(
            viewer_core::Purpose::ImportData,
            "data.fdf",
            ImportedData::Refuse,
        ) else {
            panic!("refuse reads nothing");
        };
        assert!(
            said.contains("data.fdf") && said.contains("12.7.6.4"),
            "{said}"
        );
        let Importing::Ask(question) = importing(
            viewer_core::Purpose::ImportData,
            "data.fdf",
            ImportedData::Ask,
        ) else {
            panic!("ask asks");
        };
        assert!(question.reasons.contains("data.fdf"), "{question:?}");
        let Importing::Read(Some(said)) = importing(
            viewer_core::Purpose::ImportData,
            "data.fdf",
            ImportedData::Warn,
        ) else {
            panic!("warn reads and says so");
        };
        assert!(said.contains("without asking"), "{said}");
        assert_eq!(
            importing(
                viewer_core::Purpose::ImportData,
                "data.fdf",
                ImportedData::Read
            ),
            Importing::Read(None)
        );
    }

    /// §12.6.4.4's root document is a go-to, not §12.7.6.4's import: no level of the import
    /// asks about it, refuses it or words it as one (2388-Y01, ADR 8182).
    #[test]
    fn a_go_to_embeddeds_root_document_is_not_an_import_at_any_level() {
        for level in [
            ImportedData::Refuse,
            ImportedData::Ask,
            ImportedData::Warn,
            ImportedData::Read,
        ] {
            assert_eq!(
                importing(viewer_core::Purpose::TargetRoot, "root.pdf", level),
                Importing::Read(None),
                "{level:?}"
            );
        }
    }

    /// The four levels of full screen, with the same shape.
    #[test]
    fn full_screen_at_each_level() {
        let Entering::Stay(said) = entering_full_screen(FullScreen::Refuse, || false) else {
            panic!("refuse keeps the window");
        };
        assert!(said.contains("Table 29"), "{said}");
        assert!(matches!(
            entering_full_screen(FullScreen::Ask, || false),
            Entering::Ask(_)
        ));
        let Entering::Enter(Some(said)) = entering_full_screen(FullScreen::Warn, || false) else {
            panic!("warn enters and says so");
        };
        assert!(
            said.contains("without asking") && said.contains("Escape"),
            "{said}"
        );
        assert_eq!(
            entering_full_screen(FullScreen::Enter, || false),
            Entering::Enter(None)
        );
    }
    /// A signed document does not take the screen by its own wish (ADR 11490): the two levels that let
    /// a document in keep it in the window, and a person who is asked still decides.
    #[test]
    fn a_signed_document_stays_in_the_window_unless_a_person_says_otherwise() {
        for level in [FullScreen::Warn, FullScreen::Enter] {
            let Entering::Stay(said) = entering_full_screen(level, || true) else {
                panic!("{level:?} keeps a signed document in the window");
            };
            assert!(said.contains("it is signed"), "{said}");
        }
        assert!(matches!(
            entering_full_screen(FullScreen::Ask, || true),
            Entering::Ask(_)
        ));
    }

    /// Whether a document is signed is not asked where the answer changes nothing.
    #[test]
    fn a_level_that_decides_alone_does_not_ask_whether_the_document_is_signed() {
        for level in [FullScreen::Refuse, FullScreen::Ask] {
            let _ = entering_full_screen(level, || panic!("asked at {level:?}"));
        }
    }
}
