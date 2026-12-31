//! The window of `quorra-qt` started without a document (ADR 11405), as `cpp/start.cpp` reads it.
//! What it shows and what each press means is [`viewer_host::start`]'s.

use std::path::PathBuf;

use viewer_host::remembered::pictures;
use viewer_host::start::{self, Start};

/// [`Start`], with what the desktop's own list is to be told of it (ADR 11406).
#[derive(Debug)]
pub struct Starting {
    start: Start,
    forgotten: Vec<PathBuf>,
}

/// Shows the window until a document is chosen in it, or it is closed, and answers `start` with what
/// was. `quit_after` is [`crate::run`]'s.
#[must_use]
pub fn choose(start: Start, quit_after: i32) -> Start {
    let mut starting = Starting {
        start,
        forgotten: Vec::new(),
    };
    crate::bridge::ffi::run_qt_start(&mut starting, quit_after);
    starting.start
}

/// The words that never change, in the order `cpp/start.cpp` names them.
pub(crate) fn start_words() -> Vec<String> {
    [
        start::TITLE,
        start::OPEN,
        start::DROP_HERE,
        start::LAST_FILES,
        start::LAST_TIME,
        start::FORGET_ONE,
        start::FORGET_ALL,
        start::DO_NOT_REMEMBER,
        start::LOOK_FOR_IT,
        start::SEARCH,
        start::NONE_FOUND,
    ]
    .map(str::to_owned)
    .into()
}

impl Starting {
    pub(crate) fn says(&self) -> String {
        self.start.says().to_owned()
    }

    /// Each document as two lines, its name and what is said of it.
    pub(crate) fn rows(&self) -> Vec<String> {
        let rows = self.start.listed().iter();
        rows.flat_map(start::lines).collect()
    }

    pub(crate) fn gone(&self, row: usize) -> bool {
        self.start.listed().get(row).is_none_or(|row| row.gone)
    }

    pub(crate) fn picture(&self, row: usize) -> crate::bridge::ffi::QtPage {
        let picture = self.start.picture(row).map(|small| small.image());
        crate::host::qt_page(String::new(), picture.as_ref())
    }

    #[expect(clippy::unused_self, reason = "the bridge asks what it is given")]
    pub(crate) const fn picture_extent(&self) -> [u32; 2] {
        [pictures::WIDE, pictures::HIGH]
    }

    pub(crate) fn has_a_last_time(&self) -> bool {
        self.start.has_a_last_time()
    }

    pub(crate) fn shows_a_list(&self) -> bool {
        self.start.shows_a_list()
    }

    pub(crate) fn has_a_list(&mut self) -> bool {
        self.start.has_a_list()
    }

    pub(crate) fn is_long(&self) -> bool {
        self.start.is_long()
    }

    pub(crate) fn search(&mut self, typed: &str) {
        self.start.search(typed);
    }

    pub(crate) fn searched(&self) -> String {
        self.start.searched().to_owned()
    }

    pub(crate) fn may_stop_remembering(&self) -> bool {
        self.start.may_stop_remembering()
    }

    pub(crate) fn do_not_remember(&mut self) -> String {
        self.start.do_not_remember()
    }

    /// What the dialogue that looks for the document in `row` is called, and the folder it begins in;
    /// nothing where that is not gone.
    pub(crate) fn sought(&self, row: usize) -> Vec<String> {
        self.start.sought(row).map_or_else(Vec::new, |sought| {
            vec![sought.title, sought.folder.to_string_lossy().into_owned()]
        })
    }

    pub(crate) fn choose(&mut self, row: usize) -> bool {
        self.start.choose(row)
    }

    pub(crate) fn open(&mut self, path: &str) {
        self.start.open(PathBuf::from(path));
    }

    pub(crate) fn dropped(&mut self, named: &str) -> String {
        let named: Vec<String> = named.lines().map(str::to_owned).collect();
        self.start.dropped(&named).err().unwrap_or_default()
    }

    pub(crate) fn open_last_time(&mut self) {
        self.start.open_last_time();
    }

    pub(crate) fn forget(&mut self, row: usize) -> String {
        let listed = self.start.listed().get(row);
        self.forgotten = listed.map(|row| row.path.clone()).into_iter().collect();
        self.start.forget(row)
    }

    pub(crate) fn forget_all(&mut self) -> String {
        self.forgotten = self.start.every_place();
        self.start.forget_all()
    }

    /// What the last press took out of the list, for the desktop's.
    pub(crate) fn take_forgotten(&mut self) -> Vec<String> {
        let gone = std::mem::take(&mut self.forgotten);
        gone.iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }
}
