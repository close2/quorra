//! *Take Out What Is Marked…* as a window shows it: what will go is said, the new file is made at once and in
//! memory, and under the words stand its pages, each to be looked at before the file is saved (ADRs 11451,
//! 11741).
//!
//! Outside the boxes nothing may have changed, so the worker that compares is told which pages were blacked
//! out and finds the smallest difference beside a box ([`Expected::BlackedOut`]); what it finds is a fault of
//! this program and said as one.

use std::path::{Path, PathBuf};
use std::time::Duration;

use pdf_difference_worker::{Announced, Expected, One};
use pdf_syntax::FileBytes;
use viewer_core::{DocumentId, Secret};

use super::TakingOut;
use crate::archiving::Wake;
use crate::before_and_after::BeforeAndAfter;
use crate::clean::{Cleaner, CopyTo, Copying, Finished};
use crate::errand::ending::Written;
use crate::message_line::Saying;
use crate::smaller::{Did, Id, Kind, Row, Shown};

/// The dialogue that is up, with the file that is made in it.
#[derive(Debug)]
pub struct Making {
    document: DocumentId,
    taking: TakingOut,
    bytes: FileBytes,
    password: Option<Secret>,
    /// The worker that makes the file.
    cleaner: Cleaner,
    /// What it came to. The file itself is in `file`.
    came: Option<Finished>,
    /// The file that was made.
    file: Option<FileBytes>,
    /// Why there was no worker to make it.
    refused: Option<String>,
    beside: Option<BeforeAndAfter>,
    /// A person stopped it, so what was not begun is not.
    stopped: bool,
}

impl Making {
    /// The dialogue for `document`, whose `bytes` are those a save would write, with the marks in them.
    #[must_use]
    pub fn of(
        document: DocumentId,
        taking: TakingOut,
        bytes: FileBytes,
        password: Option<Secret>,
    ) -> Self {
        Self {
            document,
            taking,
            bytes,
            password,
            cleaner: Cleaner::default(),
            came: None,
            file: None,
            refused: None,
            beside: None,
            stopped: false,
        }
    }

    /// The document it is about.
    #[must_use]
    pub const fn document(&self) -> DocumentId {
        self.document
    }

    /// Takes in what a person did.
    pub fn did(&mut self, did: &Did) {
        if let Some(beside) = &mut self.beside {
            beside.did(did);
        }
        if matches!(did, Did::Stopped) {
            self.stopped = true;
            self.cleaner.stop();
            if let Some(beside) = &mut self.beside {
                beside.stop();
            }
        }
    }

    /// Makes the file, then has its pages compared; whether there is something new to show.
    pub fn look(&mut self, wake: impl FnOnce() -> Wake) -> bool {
        if self.wants_the_file() {
            let to = CopyTo {
                document: self.document,
                place: PathBuf::new(),
                copying: Some(Copying::BlackedOut),
            };
            let password = self.password();
            self.refused = (self.cleaner)
                .start(to, self.bytes.clone(), password, wake())
                .err();
            return true;
        }
        if let Some(mut finished) = self.cleaner.collect() {
            if let Ok(Some(made)) = &mut finished.made {
                self.file = Some(std::mem::take(&mut made.bytes).into());
            }
            self.came = Some(finished);
            self.compare(wake());
            return true;
        }
        self.beside.as_mut().is_some_and(BeforeAndAfter::look)
    }

    /// Whether the file was not begun and is to be.
    const fn wants_the_file(&self) -> bool {
        !self.stopped && self.came.is_none() && self.refused.is_none() && !self.cleaner.is_running()
    }

    fn password(&self) -> Option<Secret> {
        self.password.as_ref().map(crate::password::copy)
    }

    fn compare(&mut self, wake: Wake) {
        let Some(file) = self.file.clone() else {
            return;
        };
        let was = One {
            bytes: self.bytes.clone(),
            password: self.password(),
        };
        let is = One {
            bytes: file,
            password: self.password(),
        };
        // Also of a page without a mark: there every dot stays, but for a signature's box (§12.8.1).
        let announced = Announced {
            everywhere: Expected::BlackedOut,
            on: [].into(),
        };
        self.beside = Some(BeforeAndAfter::of(was, is, announced, wake));
    }

    /// Goes back from a page that is looked at to the rows; whether one was.
    pub fn goes_back(&mut self) -> bool {
        (self.beside.as_mut()).is_some_and(BeforeAndAfter::goes_back)
    }

    /// How long to wait before looking again, or `None` where nothing is worked out.
    #[must_use]
    pub fn interval(&self) -> Option<Duration> {
        let works = self.wants_the_file() || self.works();
        works.then_some(crate::submit::LOOK)
    }

    fn works(&self) -> bool {
        self.cleaner.is_running() || (self.beside.as_ref()).is_some_and(BeforeAndAfter::is_at_work)
    }

    /// Whether there is a file to save. The pages need not be compared for it.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.file.is_some()
    }

    /// Writes the file at `place`, and answers what is said of it, and the file where it is written.
    #[must_use]
    pub fn saved(&self, place: &Path) -> (Saying, Option<Written>) {
        let (Some(finished), Some(file)) = (&self.came, &self.file) else {
            let saying = crate::message_line::about::no_copy(
                &Copying::BlackedOut,
                "Nothing was finished to be saved.",
            );
            return (saying, None);
        };
        crate::clean::landed_at(finished, place, file.len(), |place| {
            crate::saving::copied_whole(place, file)
        })
    }

    /// What a window shows now.
    #[must_use]
    pub fn shown(&self) -> Shown {
        let shown = |about, rows, first| Shown {
            title: super::taking_out::TITLE,
            about,
            rows,
            says: String::new(),
            go: crate::clean::GO,
            first,
            good: self.is_ready(),
            works: self.cleaner.is_running()
                || (self.beside.as_ref()).is_some_and(BeforeAndAfter::compares),
        };
        if let Some((rows, first)) = self.beside.as_ref().and_then(BeforeAndAfter::page) {
            return shown(Vec::new(), rows, first);
        }
        let rows = match (&self.beside, &self.came, &self.refused) {
            (Some(beside), ..) => beside.rows(),
            (None, Some(finished), _) => (crate::clean::not_made(finished).into_iter())
                .map(|saying| row(saying.sentence, saying.longer))
                .collect(),
            (None, None, Some(why)) => vec![row("No file was made.", why.clone())],
            (None, None, None) => vec![row(
                "The new file is being made",
                "Nothing is written yet.".to_owned(),
            )],
        };
        let first = (self.beside.as_ref())
            .and_then(BeforeAndAfter::came_from)
            .or_else(|| rows.first().map(|row| row.id))
            .unwrap_or(Id::Losses);
        shown(self.taking.about(), rows, first)
    }
}

fn row(title: impl Into<String>, sentence: String) -> Row {
    Row {
        id: Id::Losses,
        kind: Kind::One,
        title: title.into(),
        value: String::new(),
        sentence,
    }
}

#[cfg(test)]
mod tests {
    use viewer_core::MarkedPage;

    use super::*;
    use crate::clean::runner::tests::marked;
    use crate::locked::Told;

    fn making(more: &str) -> Making {
        let pages = vec![MarkedPage {
            page: 0,
            mine: 0,
            in_file: 1,
        }];
        let told = Told {
            signed: false,
            password: false,
            unwished: false,
        };
        let taking = TakingOut::of(pages, told, Path::new("letter.pdf")).expect("a mark");
        Making::of(DocumentId(1), taking, marked(more).into(), None)
    }

    fn until_done(making: &mut Making) {
        let begun = std::time::Instant::now();
        while making.interval().is_some() {
            assert!(begun.elapsed() < Duration::from_mins(2), "{making:?}");
            let _ = making.look(|| None);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The file is there before its place is asked for, its page can be looked at, and nothing beside the box
    /// is different: what stands outside a region is no part of what §12.5.6.23 removes.
    #[test]
    fn the_new_file_is_made_and_looked_at_before_it_is_saved() {
        let mut making = making("");
        let shown = making.shown();
        assert!(!shown.good && shown.about[0].starts_with("1 place is marked"));
        until_done(&mut making);
        let shown = making.shown();
        assert!(shown.good && !shown.works, "{shown:?}");
        let titles: Vec<&str> = shown.rows.iter().map(|row| row.title.as_str()).collect();
        assert_eq!(titles, ["1 of 1 page looks different", "Page 1"]);
        assert_eq!(shown.rows[1].sentence, "");

        making.did(&Did::Pressed(shown.rows[1].id));
        until_done(&mut making);
        let page = making.shown().rows;
        let drawn = |row: &Row| matches!(&row.kind, Kind::Picture(_));
        assert!(page.iter().any(drawn), "{page:?}");
        assert!(making.goes_back() && !making.goes_back());

        let place = std::env::temp_dir().join(format!("taken-out-{}.pdf", std::process::id()));
        let (saying, written) = making.saved(&place);
        assert!(saying.sentence.starts_with("1 place on 1 page taken out"));
        let bytes = std::fs::read(&place).expect("the new file");
        assert_eq!(written.map(|written| written.bytes), Some(bytes.len()));
        assert!(!bytes.windows(6).any(|part| part == b"Miller"));
        std::fs::remove_file(place).expect("removed");
    }

    /// Text that clips cannot be cut for certain (§9.3.6): the dialogue says so with the page, and there is
    /// nothing to save.
    #[test]
    fn what_cannot_be_taken_out_is_said_where_the_pages_would_stand() {
        let mut making = making("7 Tr");
        until_done(&mut making);
        let shown = making.shown();
        assert!(!shown.good);
        assert!(
            shown.rows[0].title.contains("page 1 cannot be taken out"),
            "{shown:?}"
        );
        assert_eq!(making.saved(Path::new("/nowhere/a.pdf")).1, None);
    }

    /// What a person stopped is not begun again, and is no file.
    #[test]
    fn what_was_stopped_stays_stopped() {
        let mut making = making("");
        assert!(making.look(|| None) && making.shown().works);
        making.did(&Did::Stopped);
        until_done(&mut making);
        assert!(!making.is_ready() && !making.shown().works);
    }
}
