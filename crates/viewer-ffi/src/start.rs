//! `quorra_start`: what a caller's window shows while it has no document, and what was chosen there
//! (ADR 11443).
//!
//! The words, the last files and what each press means are [`viewer_host::start::Start`]'s, as in the
//! other windows. Those start their program again with what was chosen; a caller here has its window
//! already, so what was chosen is opened by [`Starting::open_file`] and [`Starting::open_last_time`],
//! which answer what `quorra_window_open_under` does.

use viewer_host::start::{self, Start};

use crate::answers::Miniature;
use crate::settings::Stated;
use crate::status::Status;
use crate::window::Window;

/// What is read of it: `QUORRA_START_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum StartTextKind {
    /// What the large button says.
    Open = 0,
    /// What stands beneath it.
    DropHere = 1,
    /// What a private window says of itself; empty in any other.
    Says = 2,
    /// The heading over the last files; empty without one.
    LastFiles = 3,
    /// The button for every document of the window before this one; empty where none is there.
    LastTime = 4,
    /// What takes one file out of the list.
    ForgetOne = 5,
    /// What takes the list away; empty without one.
    ForgetAll = 6,
    /// A file's name.
    Row = 7,
    /// When it was opened, or that it is gone, and its folder.
    RowSentence = 8,
    /// Its whole path.
    RowPlace = 9,
    /// What was said of the last thing forgotten.
    Said = 10,
    /// What ends the remembering; empty where that is not the person's to do, or done.
    DoNotRemember = 11,
    /// The button for a file that is gone.
    LookForIt = 12,
    /// What a chooser that looks for the file of a row is called; empty where that is not gone.
    LookTitle = 13,
    /// The folder it begins in, by the same rule.
    LookFolder = 14,
    /// What stands in the line that searches the list; empty where the list is short.
    Search = 15,
    /// What stands in the list's place while a search finds none.
    NoneFound = 16,
}

impl StartTextKind {
    /// The kind for a number, or `None` for one this build does not define.
    #[must_use]
    pub const fn from_code(code: u32) -> Option<Self> {
        Some(match code {
            0 => Self::Open,
            1 => Self::DropHere,
            2 => Self::Says,
            3 => Self::LastFiles,
            4 => Self::LastTime,
            5 => Self::ForgetOne,
            6 => Self::ForgetAll,
            7 => Self::Row,
            8 => Self::RowSentence,
            9 => Self::RowPlace,
            10 => Self::Said,
            11 => Self::DoNotRemember,
            12 => Self::LookForIt,
            13 => Self::LookTitle,
            14 => Self::LookFolder,
            15 => Self::Search,
            16 => Self::NoneFound,
            _ => return None,
        })
    }
}

/// A window without a document.
#[derive(Debug)]
pub struct Starting {
    start: Start,
    said: String,
    /// Whether there is anything to forget, listed or not.
    kept: bool,
}

impl Starting {
    /// Of `start`, for [`Stated::starting`].
    pub(crate) fn of(mut start: Start) -> Self {
        Self {
            kept: start.has_a_list(),
            start,
            said: String::new(),
        }
    }

    /// How many files are listed.
    #[must_use]
    pub fn len(&self) -> usize {
        self.start.listed().len()
    }

    /// Whether none is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the file in `row` is gone.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn is_gone(&self, row: usize) -> Result<bool, Status> {
        self.at(row).map(|row| row.gone)
    }

    fn at(&self, row: usize) -> Result<&viewer_host::remembered::Listed, Status> {
        self.start.listed().get(row).ok_or(Status::OutOfRange)
    }

    /// The small picture of the first page of the file in `row`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, and [`Status::NoAnswer`] where there is none.
    pub fn picture(&self, row: usize) -> Result<Miniature, Status> {
        self.at(row)?;
        let picture = self.start.picture(row).ok_or(Status::NoAnswer)?;
        Ok(Miniature::of(picture.image()))
    }

    fn sought(&self, row: usize) -> Result<Option<start::Sought>, Status> {
        self.at(row)?;
        Ok(self.start.sought(row))
    }

    /// Only the files are listed that have every word of `typed` in their name or folder.
    pub fn search(&mut self, typed: &str) {
        self.start.search(typed);
    }

    /// *Do Not Remember Files*.
    pub fn do_not_remember(&mut self) {
        self.said = self.start.do_not_remember();
        self.kept = self.start.has_a_list();
    }

    /// The words of `part`; `row` is read for those that are a row's.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn text(&self, part: StartTextKind, row: usize) -> Result<String, Status> {
        let where_it = |is: bool, words: &str| {
            if is { words.to_owned() } else { String::new() }
        };
        Ok(match part {
            StartTextKind::Open => start::OPEN.to_owned(),
            StartTextKind::DropHere => start::DROP_HERE.to_owned(),
            StartTextKind::Says => self.start.says().to_owned(),
            StartTextKind::LastFiles => where_it(self.start.shows_a_list(), start::LAST_FILES),
            StartTextKind::LastTime => where_it(self.start.has_a_last_time(), start::LAST_TIME),
            StartTextKind::ForgetOne => start::FORGET_ONE.to_owned(),
            StartTextKind::ForgetAll => where_it(self.kept, start::FORGET_ALL),
            StartTextKind::Row => {
                let [name, _] = start::lines(self.at(row)?);
                name
            }
            StartTextKind::RowSentence => {
                let [_, sentence] = start::lines(self.at(row)?);
                sentence
            }
            StartTextKind::RowPlace => self.at(row)?.path.to_string_lossy().into_owned(),
            StartTextKind::Said => self.said.clone(),
            StartTextKind::DoNotRemember => {
                where_it(self.start.may_stop_remembering(), start::DO_NOT_REMEMBER)
            }
            StartTextKind::LookForIt => start::LOOK_FOR_IT.to_owned(),
            StartTextKind::LookTitle => self.sought(row)?.map_or_default(|sought| sought.title),
            StartTextKind::LookFolder => self
                .sought(row)?
                .map_or_default(|sought| sought.folder.to_string_lossy().into_owned()),
            StartTextKind::Search => where_it(self.start.is_long(), start::SEARCH),
            StartTextKind::NoneFound => start::NONE_FOUND.to_owned(),
        })
    }

    /// *Forget This File*, for the one in `row`.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows.
    pub fn forget(&mut self, row: usize) -> Result<(), Status> {
        self.at(row)?;
        self.said = self.start.forget(row);
        self.kept = self.start.has_a_list();
        Ok(())
    }

    /// *Forget All Files*.
    pub fn forget_all(&mut self) {
        self.said = self.start.forget_all();
        self.kept = self.start.has_a_list();
    }

    /// The file in `row` opened in the caller's window.
    ///
    /// # Errors
    ///
    /// [`Status::OutOfRange`] past the rows, and [`Status::Unreadable`] where it cannot be opened.
    pub fn open_file(&mut self, settings: &Stated, row: usize) -> Result<Window, Status> {
        self.at(row)?;
        if !self.start.choose(row) {
            return Err(Status::Unreadable);
        }
        self.opened(settings)
    }

    /// *Open What Was Open Last Time*: the first in front and each at its page, the others in tabs behind
    /// it from the window's first size on.
    ///
    /// # Errors
    ///
    /// [`Status::NoAnswer`] where nothing was, and [`Status::Unreadable`] where the first cannot be
    /// opened.
    pub fn open_last_time(&mut self, settings: &Stated) -> Result<Window, Status> {
        self.start.open_last_time();
        self.opened(settings)
    }

    fn opened(&self, settings: &Stated) -> Result<Window, Status> {
        let mut chosen = self.start.chosen().iter().cloned();
        let first = chosen.next().ok_or(Status::NoAnswer)?.named();
        let mut window = Window::open_under(&first.path, first.fragment, settings)?;
        window.waits_behind(chosen.map(viewer_host::remembered::Place::named));
        Ok(window)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use viewer_core::DocumentId;
    use viewer_host::remembered::{Files, Remember};

    use super::*;
    use crate::window::OwedKind;

    fn fixture(name: &str) -> PathBuf {
        let at = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc")
            .join(name);
        std::path::absolute(at).expect("a path")
    }

    /// A list of this test's own, in which `opened` were open in one window, at their pages.
    fn list(name: &str, opened: &[(PathBuf, usize)]) -> PathBuf {
        let named = format!("quorra-start-{}-{name}", std::process::id());
        let directory = std::env::temp_dir().join(named);
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).expect("a directory");
        let at = directory.join("files.txt");
        let mut files = Files::kept_at(Some(at.clone()), false);
        for (number, (path, page)) in (1..).zip(opened) {
            let document = DocumentId(number);
            if number == 1 {
                let _ = files.seen(document, path, *page, Remember::On, || None);
            } else {
                files.arrived(document, path, Remember::On, None);
            }
            let _ = files.turned(document, *page, Remember::On);
        }
        files.window_closed();
        drop(files);
        // As of another process, since a window's own files are not those of the last time.
        let written = std::fs::read_to_string(&at).unwrap_or_default(); // not a repair: none was opened.
        let of_another = written.replace(&std::process::id().to_string(), "1");
        std::fs::write(&at, of_another).expect("the list");
        at
    }

    fn starting(at: &Path, private: bool) -> Starting {
        let at = (!private).then(|| at.to_owned());
        Starting::of(Start::of(Files::kept_at(at, private), Remember::On))
    }

    /// The last files stand there with their whole path, one that is gone opens nothing, and forgetting
    /// takes each away and says so.
    #[test]
    fn the_last_files_are_listed_opened_and_forgotten() {
        let there = fixture("PDF20_AN001-BPC.pdf");
        let gone = std::env::temp_dir().join("quorra-start-was-here.pdf");
        let at = list("list", &[(there.clone(), 0), (gone.clone(), 0)]);
        let mut start = starting(&at, false);
        assert_eq!(start.len(), 2);
        let row = (0..2)
            .find(|row| start.is_gone(*row) == Ok(true))
            .expect("the one that is gone");
        let place = |start: &Starting, row| start.text(StartTextKind::RowPlace, row);
        assert_eq!(place(&start, row), Ok(gone.display().to_string()));
        assert_eq!(place(&start, 1 - row), Ok(there.display().to_string()));
        let settings = Stated::default();
        assert_eq!(
            start.open_file(&settings, row).err(),
            Some(Status::Unreadable)
        );
        assert_eq!(
            start.open_file(&settings, 2).err(),
            Some(Status::OutOfRange)
        );
        let window = start.open_file(&settings, 1 - row).expect("it opens");
        assert_eq!(window.document_count(), 1);

        for (row, answer) in [(1 - row, Status::NoAnswer), (2, Status::OutOfRange)] {
            assert_eq!(start.picture(row).err(), Some(answer), "none was drawn");
        }
        let look = start.text(StartTextKind::LookTitle, row);
        assert_eq!(
            look.as_deref(),
            Ok("Where is quorra-start-was-here.pdf now?")
        );
        assert_eq!(
            start.text(StartTextKind::LookTitle, 1 - row),
            Ok(String::new())
        );
        assert_eq!(start.text(StartTextKind::Search, 0), Ok(String::new()));
        start.search("was elsewhere");
        assert_eq!(start.len(), 0);
        assert_ne!(start.text(StartTextKind::LastFiles, 0), Ok(String::new()));
        start.search("was-here");
        assert_eq!(start.len(), 1);
        start.search("");

        assert_eq!(start.forget(row), Ok(()));
        let said = start.text(StartTextKind::Said, 0).expect("a sentence");
        assert!(
            said.contains("quorra-start-was-here.pdf is forgotten"),
            "{said}"
        );
        assert_eq!(start.len(), 1);
        start.forget_all();
        assert!(start.is_empty() && !at.exists());
        for part in [StartTextKind::LastFiles, StartTextKind::ForgetAll] {
            assert_eq!(start.text(part, 0), Ok(String::new()));
        }
        assert_eq!(start.text(StartTextKind::Row, 0), Err(Status::OutOfRange));
    }

    /// What was open the last time opens again: one in front, the other behind it once the window has a
    /// size.
    #[test]
    fn the_last_window_comes_back_with_its_tabs() {
        let both = [
            (fixture("PDF20_AN001-BPC.pdf"), 1),
            (fixture("PDF20_AN002-AF.pdf"), 0),
        ];
        let mut start = starting(&list("again", &both), false);
        assert_eq!(
            start.text(StartTextKind::LastTime, 0).as_deref(),
            Ok("Open What Was Open Last Time")
        );
        let mut window = start.open_last_time(&Stated::default()).expect("they open");
        window.resize(600, 800, 1.0).expect("a size");
        assert_eq!(window.document_count(), 2);
        let owed = window.take_owed();
        assert!((0..owed.len()).any(|at| owed.kind(at) == Some(OwedKind::Title)));

        let mut empty = starting(&list("none", &[]), false);
        assert_eq!(empty.text(StartTextKind::LastTime, 0), Ok(String::new()));
        assert_eq!(
            empty.open_last_time(&Stated::default()).err(),
            Some(Status::NoAnswer)
        );
    }

    /// Of several files named at once the first stays in front, where a file chosen later comes there.
    #[test]
    fn the_later_of_several_files_open_behind() {
        let first = fixture("PDF20_AN001-BPC.pdf");
        let second = fixture("PDF20_AN002-AF.pdf");
        for (behind, front) in [(true, 0), (false, 1)] {
            let settings = Stated::default();
            let mut window = Window::open_under(&first, None, &settings).expect("it opens");
            window.resize(600, 800, 1.0).expect("a size");
            if behind {
                window.open_behind(&second);
            } else {
                window.open_beside(&second);
            }
            assert_eq!(window.document_count(), 2);
            assert_eq!(window.focused_document(), front, "behind: {behind}");
        }
    }

    /// Remembering ends, nothing is listed any more, and what was kept can still be forgotten.
    #[test]
    fn remembering_ends_and_the_list_can_still_be_forgotten() {
        let at = list("stop", &[(fixture("PDF20_AN001-BPC.pdf"), 0)]);
        let mut start = starting(&at, false);
        assert_ne!(
            start.text(StartTextKind::DoNotRemember, 0),
            Ok(String::new())
        );
        start.do_not_remember();
        assert!(start.is_empty() && at.exists());
        assert_eq!(
            start.text(StartTextKind::DoNotRemember, 0),
            Ok(String::new())
        );
        assert_ne!(start.text(StartTextKind::ForgetAll, 0), Ok(String::new()));
        start.forget_all();
        assert_eq!(start.text(StartTextKind::ForgetAll, 0), Ok(String::new()));
        assert!(!at.exists());
    }

    /// A private window lists nothing and says what it is.
    #[test]
    fn a_private_window_says_so() {
        let at = list("private", &[(fixture("PDF20_AN001-BPC.pdf"), 0)]);
        let start = starting(&at, true);
        assert!(start.is_empty());
        let says = start.text(StartTextKind::Says, 0).expect("a sentence");
        assert!(says.contains("private window"), "{says}");
        assert_eq!(
            starting(&at, false).text(StartTextKind::Says, 0),
            Ok(String::new())
        );
    }
}
