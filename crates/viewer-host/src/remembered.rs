//! The files a person opened, and the page they stopped at in each, where they want them remembered
//! (ADR 11402).
//!
//! # What is written, where and when
//!
//! One small file in this person's own state on this machine ([`place`]), readable by them alone:
//! where a document lies, the page, the time, and a sum over its identifiers, by which it is known
//! again under another name. Nothing that stands in a document is in it. **It is not written before the
//! person said yes** ([`Remember::On`]), and a private window neither reads nor writes it.
//!
//! **Page one does not wait for it.** The file is not opened, nor its directory asked for, before the
//! first page of the document in front is up; the writing is a thread's.
//!
//! # What issuers answered
//!
//! Beside the list, and under the same rule, lie the answers of those who issued the certificates of the
//! documents ([`Files::answer_from`], ADR 11523): they name no document, and yet whoever reads them learns
//! whose signatures were looked at here. They go with the list, and when a file is forgotten, since which
//! of them were that file's is written nowhere.
//!
//! # What has no file
//!
//! The tabs closed in this window ([`Files::reopen`]) are known for as long as it lives, whatever the
//! person said about remembering, and are written nowhere.
//!
//! A window hands in what it knows and says what it gets back: the windows on
//! [`crate::native_window::NativeWindow`] and the one that draws itself use the same calls.

mod answers;
pub mod pictures;
mod store;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::Digest as _;
use viewer_core::DocumentId;
use viewer_seat::Seat;

use crate::list_dialogue::{ListAsked, ListRow, Role};
use crate::step_pictures::Small;
pub(crate) use answers::LONGEST as LONGEST_ANSWER;
use pictures::Painter;
use store::{Change, WindowName};
pub use store::{MOST, Sum};

/// How long the thread waits for a further page after one: somebody who leafs through a document is
/// written down now and then, and a window the system ends loses no more of the place than this.
const GATHERED_FOR: Duration = Duration::from_secs(5);

/// How many closed tabs a window can bring back.
const CLOSED_TABS: usize = 20;

/// What the dialogue is called, and what is said where the list is empty.
const TITLE: &str = "Open Recent";

/// Why a command about the list can do nothing in a window that has none, or that is not to have one.
pub const NOT_REMEMBERED: &str = "This window remembers no files.";

/// Why no tab can be opened again.
pub const NO_CLOSED_TAB: &str = "You have closed no tab in this window.";

/// What is said where the list is empty.
pub const NOTHING_LISTED: &str = "No file is remembered.";

/// What is said where the document in front has no place of its own that could be forgotten.
pub const NO_FILE: &str = "This document is no file of its own, so nothing is remembered of it.";

/// What is said where nothing was open the last time.
pub const NOTHING_WAS_OPEN: &str = "There is no earlier window whose files could be opened again.";

/// What a private window's title says beside the document's name.
pub const PRIVATE_TITLE: &str = "private window";

/// Whether the files a person opens are remembered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Remember {
    /// Nobody has said yet: nothing is written, and a window asks once.
    #[default]
    Ask,
    /// They are.
    On,
    /// They are not.
    Off,
}

/// What a person can do about the files that are remembered: the commands of the *File* menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wants {
    /// *Open Recent…*: the list.
    List,
    /// *Reopen Closed Tab*.
    ReopenTab,
    /// *Open What Was Open Last Time*.
    LastTime,
    /// *Remember Files*, the switch.
    Remember,
    /// *Forget This File*.
    ForgetThis,
    /// *Forget All Files*.
    ForgetAll,
}

/// Where the list lies: `files.txt` in this program's own state; `None` where the system names no place.
#[must_use]
pub fn place() -> Option<PathBuf> {
    Some(crate::left_unsaved::state_directory()?.join("files.txt"))
}

/// The sum by which a document is known again: over the two strings of its file identifier, "to
/// identify the PDF document" (ISO 32000-2 §14.4). `None` for a document that states none, and for
/// one whose strings are empty, which every such document would share.
#[must_use]
pub fn sum(identifier: &[Vec<u8>; 2]) -> Option<Sum> {
    if identifier.iter().all(Vec::is_empty) {
        return None;
    }
    let mut hasher = sha2::Sha256::new();
    for part in identifier {
        // The length first: two pairs that join into one text are two documents.
        hasher.update(u64::try_from(part.len()).ok()?.to_le_bytes());
        hasher.update(part);
    }
    let whole = hasher.finalize();
    let mut sum = Sum::default();
    for (to, from) in sum.iter_mut().zip(whole.iter()) {
        *to = *from;
    }
    Some(sum)
}

/// A document and the page to show of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Where the document lies.
    pub path: PathBuf,
    /// The page, from zero.
    pub page: usize,
}

impl Place {
    /// It as a command line names it: a page that is not the first by Annex O's `page=N`, counted from one.
    #[must_use]
    pub fn named(self) -> crate::Named {
        let fragment = (self.page > 0).then(|| format!("page={}", self.page.saturating_add(1)));
        crate::Named {
            path: self.path,
            fragment,
        }
    }
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// Where the document lies, or lay.
    pub path: PathBuf,
    /// When it was opened last, in seconds since 1970.
    pub at: u64,
    /// Whether nothing is there any more.
    pub gone: bool,
}

/// What a window has to say once a document's first page is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seen {
    /// Whether to ask if files are to be remembered.
    pub asks: bool,
    /// The page the person stopped at the last time, from zero, where that is not the first.
    pub stopped: Option<usize>,
}

/// A document that is open here.
#[derive(Debug)]
struct Known {
    path: PathBuf,
    sum: Option<Sum>,
    /// The page that was up first, once one was.
    first: Option<usize>,
    /// The page the person went to. While they stay where the document opened there is none, and what
    /// is remembered of an earlier sitting stands: a short look loses no place.
    page: Option<usize>,
    /// Whether the page of an earlier sitting is offered.
    offered: bool,
    /// Whether its small picture was asked for.
    pictured: bool,
}

impl Known {
    /// Where the person is in it, for the list.
    fn at(&self) -> Option<Change> {
        Some(Change::At {
            path: self.path.clone(),
            page: self.page?,
        })
    }
}

/// The thread that writes.
#[derive(Debug)]
struct Writer {
    changes: Sender<Vec<Change>>,
    wrong: Receiver<String>,
    thread: JoinHandle<()>,
}

/// What one window remembers.
#[derive(Debug, Default)]
pub struct Files {
    /// Where the list lies; `None` in a window that neither reads nor writes one.
    at: Option<PathBuf>,
    /// Whether the person started a private window.
    private: bool,
    /// This window's name, once it has written.
    name: Option<WindowName>,
    /// The documents open in it.
    known: BTreeMap<DocumentId, Known>,
    /// The tabs closed in it, the last one last.
    closed: Vec<Place>,
    /// Whether the question was put.
    asked: bool,
    writer: Option<Writer>,
    painter: Option<Painter>,
    /// What went wrong and was not said yet.
    wrong: Option<String>,
    /// Whether anything was said to have gone wrong.
    said: bool,
}

impl Files {
    /// Those of a window whose list lies at `at`, `private` where the person started it so.
    #[must_use]
    pub fn kept_at(at: Option<PathBuf>, private: bool) -> Self {
        Self {
            at,
            private,
            ..Self::default()
        }
    }

    /// Whether this is a private window.
    #[must_use]
    pub const fn is_private(&self) -> bool {
        self.private
    }

    /// Whether this window has a list, so that whether to remember is a question here.
    #[must_use]
    pub const fn has_a_list(&self) -> bool {
        self.at.is_some()
    }

    /// Whether the list is read and written here.
    #[must_use]
    pub const fn writes(&self, remember: Remember) -> bool {
        self.at.is_some() && matches!(remember, Remember::On)
    }

    /// A place called `name` beside the list, for what else is kept by the same word; `None` in a window that
    /// has no list.
    #[must_use]
    pub fn beside_the_list(&self, name: &str) -> Option<PathBuf> {
        Some(self.at.as_deref()?.with_file_name(name))
    }

    /// Whether the first page of a document was up in this window: nothing here is looked at before.
    #[must_use]
    pub fn is_begun(&self) -> bool {
        !self.known.is_empty()
    }

    /// Whether `document` was met here.
    #[must_use]
    pub fn knows(&self, document: DocumentId) -> bool {
        self.known.contains_key(&document)
    }

    /// The list, where it is to be read and written.
    fn list(&self, remember: Remember) -> Option<&Path> {
        self.at.as_deref().filter(|_| remember == Remember::On)
    }

    /// The first page of `document`, a file at `path`, is up, and `page` is the one that is shown.
    /// What comes back is for the document's line, once for each document opened.
    pub fn seen(
        &mut self,
        document: DocumentId,
        path: &Path,
        page: usize,
        remember: Remember,
        sum: impl FnOnce() -> Option<Sum>,
    ) -> Seen {
        let mut seen = Seen::default();
        let before = self.known.get(&document).filter(|known| known.path == path);
        if before.is_some_and(|known| known.first.is_some()) || !store::can_be_written(path) {
            return seen;
        }
        let sum = before.map_or_else(sum, |known| known.sum);
        if let Some(at) = self.list(remember) {
            let (list, wrong) = store::read(at);
            self.went_wrong(wrong);
            seen.stopped = list
                .find(path, sum)
                .and_then(|row| list.0.get(row))
                .map(|entry| entry.page)
                .filter(|page| *page > 0);
        } else if remember == Remember::Ask && self.at.is_some() && !self.asked {
            self.asked = true;
            seen.asks = true;
        }
        self.arrived(document, path, remember, sum);
        if let Some(known) = self.known.get_mut(&document) {
            known.first = Some(page);
            known.offered = seen.stopped.is_some();
        }
        seen
    }

    /// `document`, a file at `path`, opened and may stay behind another: it is in the list from here on.
    pub fn arrived(
        &mut self,
        document: DocumentId,
        path: &Path,
        remember: Remember,
        sum: Option<Sum>,
    ) {
        let met = self
            .known
            .get(&document)
            .is_some_and(|known| known.path == path);
        if met || !store::can_be_written(path) {
            return;
        }
        let known = Known {
            path: path.to_owned(),
            sum,
            first: None,
            page: None,
            offered: false,
            pictured: false,
        };
        if self.writes(remember) {
            let opened = self.opened(&known);
            self.write(vec![opened]);
        }
        self.known.insert(document, known);
    }

    /// That `known` was opened here, now.
    fn opened(&mut self, known: &Known) -> Change {
        Change::Opened {
            path: known.path.clone(),
            sum: known.sum,
            at: now(),
            window: self.name(),
        }
    }

    fn name(&mut self) -> WindowName {
        *self.name.get_or_insert_with(|| WindowName {
            begun: now(),
            process: std::process::id(),
        })
    }

    /// `document` shows `page`, from zero. Whether an offer to go where the person stopped has had its
    /// time with that.
    pub fn turned(&mut self, document: DocumentId, page: usize, remember: Remember) -> bool {
        let writes = self.writes(remember);
        let Some(known) = self.known.get_mut(&document) else {
            return false;
        };
        if known.first.is_none() || (known.page.is_none() && known.first == Some(page)) {
            return false;
        }
        known.page = Some(page);
        let offered = std::mem::take(&mut known.offered);
        if writes && let Some(at) = known.at() {
            self.write(vec![at]);
        }
        offered
    }

    /// The tab of `document` closed.
    pub fn tab_closed(&mut self, document: DocumentId, remember: Remember) {
        let Some(Known {
            path, page, first, ..
        }) = self.known.remove(&document)
        else {
            return;
        };
        self.closed.push(Place {
            path: path.clone(),
            page: page.or(first).unwrap_or(0),
        });
        if self.closed.len() > CLOSED_TABS {
            self.closed.remove(0);
        }
        if self.writes(remember) {
            let at = page.map(|page| Change::At {
                path: path.clone(),
                page,
            });
            self.write(at.into_iter().chain([Change::Closed { path }]).collect());
        }
    }

    /// Has the small picture drawn of each of `documents` that is in the list and has none of this sitting,
    /// for [`crate::start`]. An encrypted one has none, and loses one it had.
    pub fn picture(
        &mut self,
        viewer: &Seat,
        documents: impl IntoIterator<Item = DocumentId>,
        remember: Remember,
    ) {
        let Some(at) = self.list(remember).map(Path::to_owned) else {
            return;
        };
        for document in documents {
            let Some(known) = self
                .known
                .get_mut(&document)
                .filter(|known| !known.pictured)
            else {
                continue;
            };
            known.pictured = true;
            let path = known.path.clone();
            let Some(page) = viewer.first_page_of(document) else {
                if let Err(error) = pictures::forget(&at, &path) {
                    self.went_wrong(Some(format!(
                        "the small picture of {} is still there: {error}",
                        path.display()
                    )));
                }
                continue;
            };
            if self.painter.is_none() {
                match Painter::start(at.clone()) {
                    Ok(painter) => self.painter = Some(painter),
                    Err(error) => {
                        self.went_wrong(Some(format!("no small picture is drawn: {error}")));
                    }
                }
            }
            if let Some(painter) = &mut self.painter {
                painter.draw(path, page);
            }
        }
    }

    /// The person wants no files remembered: the list stays until they have it forgotten, and shows
    /// nowhere; the pictures and what issuers answered go now.
    pub fn ends(&mut self) {
        self.painter = None;
        for known in self.known.values_mut() {
            known.pictured = false;
        }
        let pictures = self.at.as_deref().map_or(Ok(()), store::no_pictures);
        let wrong: Vec<String> = [
            ("the small pictures of the files you opened are", pictures),
            ("what issuers answered is", self.forget_the_answers()),
        ]
        .into_iter()
        .filter_map(|(what, gone)| {
            let error = gone.err()?;
            Some(format!("{what} still kept on this computer: {error}"))
        })
        .collect();
        self.went_wrong((!wrong.is_empty()).then(|| wrong.join(", and ")));
    }

    /// The small picture of the document at `path`, where one is kept.
    #[must_use]
    pub fn picture_of(&self, path: &Path) -> Option<Small> {
        pictures::read(self.at.as_deref()?, path)
    }

    /// The window closes: where each of its documents stands is on the disk when this returns.
    pub fn window_closed(&mut self) {
        self.painter = None;
        self.settle();
    }

    /// The person wants files remembered from now on: those that are open are the first, and are what
    /// comes back.
    pub fn begins(&mut self) -> Vec<PathBuf> {
        if self.at.is_none() {
            return Vec::new();
        }
        let known = std::mem::take(&mut self.known);
        let changes: Vec<Change> = known
            .values()
            .flat_map(|known| [Some(self.opened(known)), known.at()])
            .flatten()
            .collect();
        if !changes.is_empty() {
            self.write(changes);
        }
        let open = known.values().map(|known| known.path.clone()).collect();
        self.known = known;
        open
    }

    /// Whether a tab was closed here that can be opened again.
    #[must_use]
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    /// The tab closed last, which is no closed one any more.
    pub fn reopen(&mut self) -> Option<Place> {
        self.closed.pop()
    }

    /// The list, the last document opened first, as it stands on the disk now.
    pub fn listed(&mut self, remember: Remember) -> Vec<Listed> {
        let listed: Vec<Listed> = self
            .stands(remember)
            .0
            .into_iter()
            .map(|entry| Listed {
                gone: std::fs::metadata(&entry.path).is_err(),
                path: entry.path,
                at: entry.at,
            })
            .collect();
        // A document that was thrown away leaves no picture of itself.
        for row in listed.iter().filter(|row| row.gone) {
            if let Some(at) = &self.at
                && let Err(error) = pictures::forget(at, &row.path)
            {
                self.went_wrong(Some(format!(
                    "the small picture of {} is still there: {error}",
                    row.path.display()
                )));
            }
        }
        listed
    }

    /// The documents of the window before this one that are not open here, with the page of each. Those
    /// that are gone are left out.
    pub fn last_time(&mut self, remember: Remember) -> Vec<Place> {
        let name = self.name();
        let stands = self.stands(remember);
        stands
            .last_time(name)
            .into_iter()
            .filter(|entry| self.known.values().all(|known| known.path != entry.path))
            .filter(|entry| entry.path.is_file())
            .map(|entry| Place {
                path: entry.path.clone(),
                page: entry.page,
            })
            .collect()
    }

    fn stands(&mut self, remember: Remember) -> store::List {
        self.settle();
        let Some(at) = self.list(remember) else {
            return store::List::default();
        };
        let (list, wrong) = store::read(at);
        self.went_wrong(wrong);
        list
    }

    /// Where the answers of issuers lie, in a window that has a list.
    fn answers(&self) -> Option<PathBuf> {
        self.beside_the_list("issuers")
    }

    /// What was answered at `url` when somebody asked there whether a certificate was withdrawn, where it is
    /// kept and in force at `now`, in seconds since 1970. Nothing in a window that remembers no files.
    #[must_use]
    pub fn answer_from(&self, url: &str, remember: Remember, now: i64) -> Option<Vec<u8>> {
        self.list(remember)?;
        answers::find(&self.answers()?, url, now)
    }

    /// Keeps what was answered at `url` for as long as it is in force by its own word, which it is to be at
    /// `now`. Whether it is kept.
    pub fn keep_answer_from(
        &mut self,
        url: &str,
        octets: &[u8],
        remember: Remember,
        now: i64,
    ) -> bool {
        let Some(directory) = self.answers().filter(|_| self.writes(remember)) else {
            return false;
        };
        answers::keep(&directory, url, octets, now).unwrap_or_else(|error| {
            self.went_wrong(Some(format!(
                "what the issuer answered is not kept on this computer: {error}"
            )));
            false
        })
    }

    fn forget_the_answers(&self) -> std::io::Result<()> {
        self.answers()
            .map_or(Ok(()), |directory| answers::forget(&directory))
    }

    /// Forgets the document at `path`: the sentence for the person.
    pub fn forget(&mut self, path: &Path) -> String {
        self.closed.retain(|place| place.path != path);
        let name = name_of(path);
        self.settle();
        let path = path.to_owned();
        match self.at.as_deref() {
            None => Ok(()),
            Some(at) => store::change(at, vec![Change::Forgotten { path }]),
        }
        .and_then(|()| self.forget_the_answers())
        .map_or_else(
            |error| format!("{name} is not forgotten: {error}."),
            |()| format!("{name} is forgotten."),
        )
    }

    /// Takes the whole list away, file and all, and the people copies were made for with it
    /// ([`crate::for_people`]): the sentence for the person.
    pub fn forget_all(&mut self) -> String {
        self.closed.clear();
        self.settle();
        let people = self.beside_the_list("people").map_or(Ok(()), |folder| {
            crate::for_people::kept::forget_all(&folder)
        });
        let list = self.at.as_deref().map_or(Ok(()), store::remove);
        // Each goes whatever becomes of the others.
        match list.and(people).and(self.forget_the_answers()) {
            Ok(()) => "All files are forgotten.".to_owned(),
            Err(error) => format!("The files are not forgotten: {error}."),
        }
    }

    /// Every place the list names, for what was given to the system's own list of files.
    #[must_use]
    pub fn every_place(&mut self) -> Vec<PathBuf> {
        self.stands(Remember::On)
            .0
            .into_iter()
            .map(|entry| entry.path)
            .collect()
    }

    /// What went wrong with the list, once in a window's life: it is worth no second line.
    pub fn trouble(&mut self) -> Option<String> {
        if let Some(writer) = &self.writer
            && let Ok(wrong) = writer.wrong.try_recv()
        {
            self.went_wrong(Some(wrong));
        }
        self.wrong.take()
    }

    fn went_wrong(&mut self, wrong: Option<String>) {
        if !self.said && wrong.is_some() {
            self.said = true;
            self.wrong = wrong;
        }
    }

    /// Hands `changes` to the thread.
    fn write(&mut self, changes: Vec<Change>) {
        let Some(at) = self.at.clone() else { return };
        if self.writer.is_none() {
            match Writer::start(at) {
                Ok(writer) => self.writer = Some(writer),
                Err(error) => {
                    self.went_wrong(Some(format!(
                        "the files you open are not remembered: {error}"
                    )));
                }
            }
        }
        // It ends only where its sender does.
        if let Some(writer) = &self.writer {
            let _ = writer.changes.send(changes);
        }
    }

    /// Waits until all that was handed to the thread is written.
    fn settle(&mut self) {
        let Some(Writer {
            changes,
            wrong,
            thread,
        }) = self.writer.take()
        else {
            return;
        };
        drop(changes);
        if thread.join().is_err() {
            self.went_wrong(Some(
                "the list of the files you opened was not written".to_owned(),
            ));
        }
        self.went_wrong(wrong.try_recv().ok());
    }
}

impl Writer {
    fn start(at: PathBuf) -> std::io::Result<Self> {
        let (changes, handed) = channel::<Vec<Change>>();
        let (say, wrong) = channel();
        let thread = std::thread::Builder::new()
            .name("quorra-files".to_owned())
            .spawn(move || {
                while let Some(changes) = gathered(&handed) {
                    if let Err(error) = store::change(&at, changes) {
                        // A window that is gone is told nothing.
                        let _ = say.send(format!(
                            "the list of the files you opened, {}, was not written: {error}",
                            at.display()
                        ));
                    }
                }
            })?;
        Ok(Self {
            changes,
            wrong,
            thread,
        })
    }
}

/// The next changes to write; `None` once the window wants no more written. Pages alone wait a little for
/// the next ones, and are written at once where the window closes.
fn gathered(handed: &Receiver<Vec<Change>>) -> Option<Vec<Change>> {
    let only_pages = |changes: &[Change]| {
        changes
            .iter()
            .all(|change| matches!(change, Change::At { .. }))
    };
    let mut changes = handed.recv().ok()?;
    let began = Instant::now();
    while only_pages(&changes)
        && let Some(left) = GATHERED_FOR.checked_sub(began.elapsed())
        && let Ok(more) = handed.recv_timeout(left)
    {
        changes.extend(more);
    }
    Some(changes)
}

/// Now, in seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Now, in seconds since 1970 as an issuer's answer counts them.
#[must_use]
pub fn seconds() -> i64 {
    i64::try_from(now()).unwrap_or(i64::MAX)
}

/// When something was, as a list says it. The last week is said by how long ago it was, which is the
/// same in every zone; this program does not know the one the person is in, and a day read from the
/// clock of Greenwich would call yesterday evening today (ADR 11404).
fn how_long_ago(at: u64, now: u64) -> String {
    const HOUR: u64 = 60 * 60;
    let hours = now.saturating_sub(at) / HOUR;
    match (hours, hours / 24) {
        (0, _) => "Less than an hour ago".to_owned(),
        (1, _) => "An hour ago".to_owned(),
        (hours, 0) => format!("{hours} hours ago"),
        (_, 1) => "A day ago".to_owned(),
        (_, days @ 2..=7) => format!("{days} days ago"),
        _ => i64::try_from(at)
            .ok()
            .and_then(crate::modification::at_unix_seconds)
            .and_then(crate::message_line::told::on_the_day)
            .unwrap_or_else(|| "A long time ago".to_owned()),
    }
}

/// The name of the file at `path`, as a sentence and a row may say it.
fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    crate::untrusted::said(&name.to_string_lossy(), crate::untrusted::SENTENCE_BYTES)
}

/// The folder of `path` as a person writes it: from their home on, where it is in it and their system
/// has a short name for that, which Windows has not.
fn folder(path: &Path) -> String {
    let folder = path.parent().unwrap_or(path);
    let home = (!cfg!(windows)).then(|| std::env::var_os("HOME").map(PathBuf::from));
    let shown = match home
        .flatten()
        .and_then(|home| folder.strip_prefix(home).ok())
    {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => folder.display().to_string(),
    };
    crate::untrusted::said(&shown, crate::untrusted::SENTENCE_BYTES)
}

/// `row` as two lines of a list: the document's name, and its folder and when it was opened.
#[must_use]
pub fn lines(row: &Listed) -> [String; 2] {
    let when = if row.gone {
        "It is not there any more".to_owned()
    } else {
        how_long_ago(row.at, now())
    };
    [
        name_of(&row.path),
        format!("{when}, in {}", folder(&row.path)),
    ]
}

/// *Open Recent* as the dialogue it is.
#[must_use]
pub fn asked(listed: &[Listed]) -> ListAsked {
    ListAsked {
        title: TITLE.to_owned(),
        about: Vec::new(),
        rows: listed
            .iter()
            .map(|row| {
                let [title, sentence] = lines(row);
                ListRow {
                    title,
                    sentence,
                    role: if row.gone { Role::Gone } else { Role::Choice },
                    further: false,
                }
            })
            .collect(),
        go: "Open".to_owned(),
        other: Some("Forget This File".to_owned()),
        people: None,
        pages: None,
    }
}
