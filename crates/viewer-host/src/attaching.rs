//! §7.11.4's embedded files, put into a document and taken out of it by a person at a window.
//!
//! `viewer_core::Edit::Attach` and `viewer_core::Edit::Detach` are the core's, and what a window
//! owes them is the half the core cannot have: the file chooser, the read of the file a person
//! chose, and the list of names a removal is chosen from. Those are here so that the two toolkit
//! windows choose, read and name alike (review 2392-Q08, ADR 4147); each toolkit keeps only its
//! dialogue.
//!
//! ISO 32000-2 §7.11.4.1:
//!
//! > Embedded file streams ( PDF 1.3 ) address this problem by allowing the contents of
//! > referenced files to be embedded directly within the body of the PDF file.
//!
//! **The bytes cross whole and the path never does**, which is `doc/ui-boundary.md`'s rule 2: the
//! host owns the filesystem. The path a person chose is read here, once, and what reaches the core
//! is the file and the name it is filed under.

use std::path::Path;

use viewer_core::{Answer, AttachHome, Command, Edit, Query};

use crate::answering::{Answering, NotYet};

use crate::panel::ListedFile;
use crate::policy::CHOSEN_FILE_LIMIT;

/// Which of the window's three file commands a person chose from its menu.
///
/// Each one begins with a dialogue that is the toolkit's — a file chooser for the first two, a list
/// of names for the third — so choosing the entry asks for the dialogue and the dialogue's answer
/// comes back to [`read_to_attach`] or [`detach`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Files {
    /// A file into §7.7.4's `/EmbeddedFiles` tree: the document as a whole.
    AttachToDocument,
    /// A file in §12.5.6.15's annotation, placed by the next press on the page
    /// ([`crate::Annotating::carry`]).
    AttachToPage,
    /// A file out of the document, by the name it is filed under.
    Detach,
}

impl Files {
    /// The title of the dialogue the entry puts up.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::AttachToDocument => "Attach a file to this document",
            Self::AttachToPage => "Attach a file to a page",
            Self::Detach => "Remove an attached file",
        }
    }
}

/// A file a person chose to attach, read and named, waiting for its home.
#[derive(Clone, PartialEq, Eq)]
pub struct Chosen {
    /// The file, whole.
    pub bytes: Vec<u8>,
    /// What it is filed under: the chosen file's own name, which is Table 43's `/UF` as well.
    pub name: String,
}

impl std::fmt::Debug for Chosen {
    /// The name and the length: a file's bytes are not a debugging line, which is the reason
    /// `viewer_core::Edit::Attach` carries a `Payload` rather than a `Vec`.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Chosen")
            .field("name", &self.name)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

impl Chosen {
    /// The edit that files it in `home`.
    ///
    /// No `/Desc` and no media type: this program knows neither, and guessing a MIME type from a
    /// file name would be writing something into Table 44's `/Subtype` the person did not say.
    #[must_use]
    pub fn into_command(self, home: AttachHome) -> Command {
        Command::Edit(Edit::Attach {
            bytes: self.bytes.into(),
            name: self.name,
            description: None,
            mime: None,
            home,
        })
    }
}

/// The file at `path`, which a **person** chose in the window's chooser, read to be attached.
///
/// The path is taken as given — it is the reader's own, which is `crate::policy::read_chosen`'s
/// rule — with the two bounds that are about this machine rather than about trust: a regular file,
/// and [`CHOSEN_FILE_LIMIT`], because the core holds the whole file until the save writes it.
///
/// # Errors
///
/// The sentence to say to the person: the path names nothing, names something that is not a file
/// or has no name, names a file over the limit, or names one this process may not read.
pub fn read_to_attach(path: &Path) -> Result<Chosen, String> {
    let stated = std::fs::metadata(path)
        .map_err(|error| format!("cannot attach {}: {error}", path.display()))?;
    if !stated.is_file() {
        return Err(format!(
            "{} is not a file, so there is nothing to attach",
            path.display()
        ));
    }
    if stated.len() > CHOSEN_FILE_LIMIT {
        return Err(format!(
            "{} is {} bytes, over this program's {CHOSEN_FILE_LIMIT}-byte limit for a file it \
             attaches",
            path.display(),
            stated.len()
        ));
    }
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("{} names no file to attach", path.display()))?;
    let bytes = std::fs::read(path)
        .map_err(|error| format!("cannot attach {}: {error}", path.display()))?;
    Ok(Chosen { bytes, name })
}

/// The names a removal is chosen from: every file `Query::Attachments` lists, in its order.
///
/// All of them, including one a page's own annotation carries in the file: the core is what knows
/// which of them `Edit::Detach` can reach, and it says so by name for the one it cannot
/// (`viewer_core::Edit::Detach`), which is better than a list that hides a file a person can see in
/// the panel. The list is [`names_of`] over the viewer's answer, as it is over a confined worker's.
///
/// # Errors
///
/// [`NotYet`] where the viewer has not said, which a window says as
/// [`NOT_ANSWERED_YET`](crate::answering::NOT_ANSWERED_YET) and not as [`NOTHING_TO_DETACH`].
pub fn detachable(viewer: &dyn Answering) -> Result<Vec<String>, NotYet> {
    Ok(match viewer.ask(Query::Attachments)? {
        Answer::Attachments(files) => names_of(&files),
        _ => Vec::new(),
    })
}

/// The names a removal is chosen from, out of `files` as some viewer listed them: each file's
/// §7.7.4 tree key, which is what `viewer_core::Edit::Detach` names, in the listed order.
///
/// One construction for every window (ADR 8493): the in-process viewer's `Query::Attachments`
/// answer and a confined worker's carry the same keys in different types, and both are a
/// [`ListedFile`], so the list a person chooses from is built once, here, whatever side of a pipe
/// the document is on.
#[must_use]
pub fn names_of<A: ListedFile>(files: &[A]) -> Vec<String> {
    files.iter().map(|file| file.key().to_owned()).collect()
}

/// What the window says where a person asked to remove a file and the document has none.
pub const NOTHING_TO_DETACH: &str =
    "this document has no attached file to remove (ISO 32000-2 §7.11.4)";

/// Said where a removal is answered after another file took the front: the list was the first
/// file's, and a file of the same name attached to this one was never offered (ADR 9743).
pub const OFFERED_BY_ANOTHER: &str = "nothing was removed: the list was of the files attached \
                                       to a document that is no longer in front";

/// Said where a file to attach is chosen after another file took the front: the person asked to file
/// it in the first, and it goes into no other (ADR 9993).
pub const ASKED_OF_ANOTHER: &str = "nothing was attached: the file was chosen for a document that \
                                     is no longer in front";

/// The edit that takes the file filed under `name` out of the document.
#[must_use]
pub fn detach(name: &str) -> Command {
    Command::Edit(Edit::Detach {
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_file_is_read_whole_and_filed_under_its_own_name() {
        let folder = std::env::temp_dir().join(format!("attaching-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a temporary folder");
        let path = folder.join("notes.txt");
        std::fs::write(&path, b"twelve bytes").expect("the file is written");
        let chosen = read_to_attach(&path).expect("a regular file is read");
        assert_eq!(chosen.name, "notes.txt");
        assert_eq!(chosen.bytes, b"twelve bytes");
        let refused = read_to_attach(&folder).expect_err("a folder is not a file");
        assert!(refused.contains("is not a file"), "{refused}");
        std::fs::remove_dir_all(&folder).expect("the folder is removed");
    }
}
