//! What a person changed and has not saved, kept so that it is there after a crash (ADR 10983).
//!
//! # What is written, where and when
//!
//! A few seconds after a change the list of a document's changes is written into this person's own
//! state on this machine ([`Shelf`]), readable by them alone and **never beside the document**. It is
//! commands and no copy of the document ([`crate::kept_edits::List`]), beside the sum of the bytes
//! they were made in. The writing is a thread's, so no key waits for a disk. **The host writes it, and
//! never the renderer**, which has no file system.
//!
//! It goes as soon as nothing in the document is unsaved, and when the person closes the document
//! without saving. What ends the program in any other way leaves it.
//!
//! # What becomes of it
//!
//! Once the first page is up a window asks whether such a list is there, which is a question of a few
//! names; only where one is does a thread read it and the document. The person is then offered to put
//! the changes back, to look at what they are, or to throw them away. **They are put back only into the
//! bytes they were made in**: an edit names a place, a field or an annotation's number, and each of
//! those may be another in another file.
//!
//! A document opened with a password has no list unless the person agrees to one, since what they
//! typed would lie there without it (ADR 11292).
//!
//! A list whose document is not opened again stands until the person says otherwise, who is asked after
//! a while (`elsewhere`, ADR 11364).

mod by_question;
mod elsewhere;
mod file;
pub(crate) mod slot;
mod words;

#[cfg(test)]
mod tests;

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use pdf_syntax::FileBytes;
use sha2::Digest as _;
use viewer_core::Prefix;

pub use crate::kept_edits::{Codec, List};
use crate::kept_edits::{KeptEdits, Unlisted};
use crate::message_line::{Saying, about};
use crate::saving::AsSaved;
pub use by_question::{Answered, Asks, ByQuestion, Told, WRITTEN_DOWN};
use file::About;
pub(crate) use file::put;
pub use file::{FORMAT, Unreadable};
use slot::Slot;

/// How long after a change the list is written. The first change of several starts the wait, so
/// somebody who never stops typing is written down too.
pub const SOON: Duration = Duration::from_secs(3);

/// How often a window looks whether a thread here has something for it.
pub const LOOK: Duration = Duration::from_millis(100);

/// What the terminal says once changes were put back.
pub const ARE_BACK: &str =
    "the changes that were not saved are made again; undo takes them out, and nothing is saved yet";

/// Where the lists lie, and how a command becomes bytes.
///
/// A window that has none keeps nothing: one in a test, one as delivered, and one of a caller that
/// has not said where.
#[derive(Debug, Clone)]
pub struct Shelf {
    /// The directory, which is made at the first writing.
    pub directory: PathBuf,
    /// The encoding.
    pub codec: Codec,
}

impl Shelf {
    /// This person's own, in this system's place for a program's state: `$XDG_STATE_HOME` or
    /// `~/.local/state`, `%LOCALAPPDATA%`, `~/Library/Application Support`. `None` where the system
    /// names none.
    #[must_use]
    pub fn of_this_person(codec: Codec) -> Option<Self> {
        Some(Self {
            directory: state_directory()?.join("unsaved"),
            codec,
        })
    }
}

/// This program's directory in the place this system has for a program's state, made by whoever writes
/// into it first; `None` where the system names none.
pub(crate) fn state_directory() -> Option<PathBuf> {
    let named = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let state = if cfg!(windows) {
        named("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        named("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        named("XDG_STATE_HOME").or_else(|| named("HOME").map(|home| home.join(".local/state")))
    };
    Some(state?.join("quorra"))
}

/// The document a list is about, as a window has it.
#[derive(Debug, Clone)]
pub struct Source {
    /// Where it is.
    pub path: PathBuf,
    /// The bytes it was opened as, the window's own handle on them.
    pub file: FileBytes,
    /// What this program last wrote into it, where it did.
    pub stands: Option<AsSaved>,
    /// Whether it was opened with a password.
    pub locked: bool,
}

/// How a list fits the document that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fits {
    /// The document is the one the changes were made in.
    AsOpened,
    /// It is that one with the update this program had saved into it: the changes are put back into
    /// the bytes before that update, which it begins with.
    AsSaved(AsSaved),
    /// It is another by now.
    Changed,
}

/// A list left behind.
#[derive(Debug)]
pub struct Found {
    /// The changes, or why they cannot be read.
    pub list: Result<List, Unreadable>,
    /// How they fit.
    pub fits: Fits,
    /// When the last of them was made.
    at: SystemTime,
    /// Its place, held.
    slot: Slot,
}

/// Whether a list may be kept of a document with a password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Consent {
    /// Nobody was asked.
    #[default]
    Unasked,
    /// The person was told that nothing is kept.
    Asked,
    /// The person wants it kept.
    Given,
}

/// The list of one document in one tab: when it is written, and whether another sitting left one.
#[derive(Debug, Default)]
pub struct Keeper {
    /// The list as it was when it was last looked at ([`KeptEdits::revision`]).
    revision: u64,
    /// When it is to be written.
    due: Option<Instant>,
    /// The thread that writes, once something was written.
    writer: Option<Writer>,
    /// The sum of the document as it was opened, once it was made: a large file is read once.
    sum: Arc<OnceLock<Prefix>>,
    /// The place the list lies in, once it has one.
    place: Arc<Mutex<Option<Slot>>>,
    /// Whether the person agreed, where that has to be asked.
    consent: Consent,
    /// Whether it was said that nothing is kept.
    said: bool,
    /// Whether it was asked if another sitting left a list.
    looked: bool,
    /// The thread reading what was left.
    looking: Option<Receiver<Found>>,
    /// What was left, while it is offered.
    found: Option<Found>,
    /// Whether this sitting asked if a list waits for another document.
    asked_elsewhere: bool,
    /// The thread looking for one.
    seeking: Option<Receiver<elsewhere::Waiting>>,
    /// That list, while the person is asked about it.
    waiting: Option<elsewhere::Waiting>,
}

impl Keeper {
    /// `edits` may have changed. A document with nothing unsaved in it has no list from here on.
    pub fn changed(&mut self, edits: &KeptEdits, now: Instant) {
        if edits.revision() == self.revision {
            return;
        }
        self.revision = edits.revision();
        if !edits.a_change_is_unwritten() {
            self.forget();
        } else if self.due.is_none() && !self.said {
            self.due = now.checked_add(SOON);
        }
    }

    /// When a window looks here again, or `None` where nothing is owed.
    #[must_use]
    pub fn interval(&self, now: Instant) -> Option<Duration> {
        let looks = self.looking.is_some() || self.writer.is_some() || self.seeking.is_some();
        let looking = looks.then_some(LOOK);
        let due = self.due.map(|due| due.saturating_duration_since(now));
        looking.into_iter().chain(due).min()
    }

    /// Writes what is due and takes in what a thread has found. What it answers is for the line.
    pub fn look(
        &mut self,
        lists: &Shelf,
        edits: &KeptEdits,
        source: impl FnOnce() -> Option<Source>,
        now: Instant,
    ) -> Option<Saying> {
        if let Some(looking) = &self.looking {
            match looking.try_recv() {
                Ok(found) => {
                    self.looking = None;
                    let saying = words::offered(&found, SystemTime::now());
                    self.found = Some(found);
                    return Some(saying);
                }
                Err(TryRecvError::Disconnected) => self.looking = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(seeking) = &self.seeking {
            match seeking.try_recv() {
                Ok(waiting) => {
                    self.seeking = None;
                    let saying = words::still_waiting(&waiting);
                    self.waiting = Some(waiting);
                    return Some(saying);
                }
                Err(TryRecvError::Disconnected) => self.seeking = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Asked in this order, because a failure is told before the work counts as done.
        let done = self.writer.as_ref().is_some_and(Writer::is_done);
        if let Some(failed) = self.writer.as_ref().and_then(Writer::failed) {
            self.forget();
            return self.no_list(&failed);
        }
        // It waits for nothing more, so the window need not look for it.
        if done {
            self.rest();
        }
        self.due.filter(|due| *due <= now)?;
        self.due = None;
        let source = source()?;
        if source.locked && self.consent != Consent::Given {
            return (std::mem::replace(&mut self.consent, Consent::Asked) == Consent::Unasked)
                .then(about::not_kept);
        }
        match edits.listed(lists.codec, file::MOST) {
            Ok(list) => {
                self.write(lists, source, list);
                self.asks_elsewhere(lists);
                None
            }
            Err(why) => {
                self.forget();
                self.no_list(match why {
                    Unlisted::Stopped(stopped) => stopped.unlisted(),
                    Unlisted::TooLong => "there are more of them than are written down",
                })
            }
        }
    }

    /// Whether a list waits for a document that is not opened again, which a thread finds out. Once in
    /// a sitting, and never beside the offer of this document's own.
    fn asks_elsewhere(&mut self, lists: &Shelf) {
        if self.found.is_some() || std::mem::replace(&mut self.asked_elsewhere, true) {
            return;
        }
        let (told, seeking) = channel();
        let lists = lists.clone();
        let started = std::thread::Builder::new()
            .name("left-elsewhere".to_owned())
            .spawn(move || {
                if let Some(waiting) = elsewhere::longest_waiting(&lists, SystemTime::now()) {
                    // The window may have closed meanwhile, and the list then stays where it is.
                    let _ = told.send(waiting);
                }
            });
        if started.is_ok() {
            self.seeking = Some(seeking);
        }
    }

    /// That nothing is written down of this document any more, said once.
    fn no_list(&mut self, why: &str) -> Option<Saying> {
        (!std::mem::replace(&mut self.said, true)).then(|| about::no_longer_kept(why))
    }

    /// Hands `list` to the thread that writes.
    fn write(&mut self, lists: &Shelf, source: Source, list: Vec<u8>) {
        let writer = self.writer.get_or_insert_with(|| {
            Writer::start(
                lists.directory.clone(),
                Arc::clone(&self.sum),
                Arc::clone(&self.place),
            )
        });
        writer.write(Job {
            source,
            list,
            at: SystemTime::now(),
        });
    }

    /// The thread's work is done and it ends; the list and its place stay.
    fn rest(&mut self) {
        self.writer = None;
    }

    /// Takes the list away: everything is saved or taken back, or the person wants none of it.
    pub fn forget(&mut self) {
        self.due = None;
        if let Some(writer) = self.writer.take() {
            writer.stop();
        }
        if let Some(slot) = held(&self.place).take() {
            let _ = slot.empty();
        }
    }

    /// The person wants what they change in a document with a password written down all the same.
    pub fn keep_anyway(&mut self, now: Instant) {
        self.consent = Consent::Given;
        self.due = Some(now);
    }

    /// The first page is up: whether another sitting left a list for the document, which a thread
    /// then reads.
    pub fn first_page_is_up(&mut self, lists: &Shelf, source: impl FnOnce() -> Option<Source>) {
        if std::mem::replace(&mut self.looked, true) {
            return;
        }
        let Some(source) = source() else { return };
        let Ok(path) = source.path.canonicalize() else {
            return;
        };
        if !slot::any(&lists.directory, &path) {
            return;
        }
        let (told, looking) = channel();
        let (lists, sum) = (lists.clone(), Arc::clone(&self.sum));
        let started = std::thread::Builder::new()
            .name("left-unsaved".to_owned())
            .spawn(move || {
                if let Some(found) = found(&lists, &path, &source.file, &sum) {
                    // The window may have closed meanwhile, and the list then stays where it is.
                    let _ = told.send(found);
                }
            });
        if started.is_ok() {
            self.looking = Some(looking);
        }
    }

    /// What is offered, for the window to put back: its place is this document's own from here on, so the
    /// list lies there until the changes are saved. `None` where nothing is offered that fits.
    pub fn take_back(&mut self) -> Option<(List, Fits)> {
        let found = self
            .found
            .take_if(|found| found.list.is_ok() && found.fits != Fits::Changed)?;
        *held(&self.place) = Some(found.slot);
        // The loaded list is what lies there, and what comes of putting it back is written anew.
        Some((found.list.ok()?, found.fits))
    }

    /// Whether something another sitting left is offered.
    #[must_use]
    pub const fn offers(&self) -> bool {
        self.found.is_some()
    }

    /// The person wants none of what is offered.
    pub fn throw_away(&mut self) {
        if let Some(found) = self.found.take() {
            let _ = found.slot.empty();
        } else if let Some(waiting) = self.waiting.take() {
            waiting.throw_away();
        }
    }
}

impl Keeper {
    /// Writes what is not written yet and waits until it is, for a window that closes over it unasked.
    /// Answers whether a list lies there now.
    fn finishes(&mut self, lists: &Shelf, edits: &KeptEdits, source: Option<Source>) -> bool {
        if !edits.a_change_is_unwritten() {
            return false;
        }
        let now = Instant::now();
        if self.due.is_some() {
            self.due = Some(now);
        }
        // What cannot be written down is said to be lost, by the window.
        let _ = self.look(lists, edits, || source, now);
        self.rest();
        // Let go of, so that the document can be opened again in this process and find it.
        let lies_there = held(&self.place).take().is_some();
        lies_there && !self.said
    }
}

impl Drop for Keeper {
    /// Waits for a list on its way to the disk. It stays there: whoever closes without saving has
    /// said so, and [`Self::forget`] was called.
    fn drop(&mut self) {
        self.rest();
    }
}

/// What a mutex guards, whatever became of another thread that held it: a place is a name and a lock.
fn held(place: &Mutex<Option<Slot>>) -> std::sync::MutexGuard<'_, Option<Slot>> {
    place.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One list to be written.
struct Job {
    /// The document.
    source: Source,
    /// The list.
    list: Vec<u8>,
    /// When its last change was made.
    at: SystemTime,
}

/// The thread that writes one document's lists.
struct Writer {
    /// Where it is handed them.
    jobs: Option<Sender<Job>>,
    /// Why one could not be written.
    failures: Receiver<String>,
    /// How many it was handed and has not written.
    waiting: Arc<std::sync::atomic::AtomicUsize>,
    /// Whether what it does is no longer wanted.
    stopped: Arc<AtomicBool>,
    /// The thread.
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Writer")
    }
}

impl Writer {
    /// A thread that writes into `directory`, at `place` once it has one.
    fn start(
        directory: PathBuf,
        sum: Arc<OnceLock<Prefix>>,
        place: Arc<Mutex<Option<Slot>>>,
    ) -> Self {
        let (jobs, handed) = channel::<Job>();
        let (told, failures) = channel();
        let waiting = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let stopped = Arc::new(AtomicBool::new(false));
        let (still_waiting, given_up) = (Arc::clone(&waiting), Arc::clone(&stopped));
        let refused = told.clone();
        let thread = std::thread::Builder::new()
            .name("unsaved-changes".to_owned())
            .spawn(move || {
                for job in handed {
                    if let Err(why) = write(&directory, &job, &sum, &place, &given_up) {
                        // The window may be gone, and nobody is left to be told.
                        let _ = told.send(why);
                    }
                    still_waiting.fetch_sub(1, Ordering::Release);
                }
            })
            .map_err(|error| refused.send(error.to_string()))
            .ok();
        Self {
            jobs: Some(jobs),
            failures,
            waiting,
            stopped,
            thread,
        }
    }

    /// Writes `job`, once those before it are.
    fn write(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            self.waiting.fetch_add(1, Ordering::Release);
            // Where the thread was not started its failure is told.
            let _ = jobs.send(job);
        }
    }

    /// Why it wrote nothing, where that is so.
    fn failed(&self) -> Option<String> {
        self.failures.try_recv().ok()
    }

    /// Whether everything it was handed is written.
    fn is_done(&self) -> bool {
        self.waiting.load(Ordering::Acquire) == 0
    }

    /// Ends it without what is still to be written.
    fn stop(self) {
        self.stopped.store(true, Ordering::Release);
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Writes one list, on the writer's thread.
fn write(
    directory: &Path,
    job: &Job,
    sum: &OnceLock<Prefix>,
    place: &Mutex<Option<Slot>>,
    stopped: &AtomicBool,
) -> Result<(), String> {
    let said = |error: std::io::Error| error.to_string();
    let opened = match (sum.get(), &job.source.stands) {
        (Some(sum), _) => *sum,
        // The save summed them already.
        (None, Some(saved)) => saved.parts()[0],
        (None, None) => match summed(&job.source.file, stopped) {
            Some(opened) => *sum.get_or_init(|| opened),
            None if stopped.load(Ordering::Acquire) => return Ok(()),
            None => return Err("the document could not be read to its end".to_owned()),
        },
    };
    let about = About {
        opened,
        saved: job.source.stands.as_ref().map(|saved| saved.parts()[1]),
        at: job.at,
    };
    let mut place = held(place);
    if stopped.load(Ordering::Acquire) {
        return Ok(());
    }
    if place.is_none() {
        let path = job.source.path.canonicalize().map_err(said)?;
        *place = slot::free(directory, &path).map_err(said)?;
        if let Some(slot) = place.as_ref() {
            slot.is_for(&path).map_err(said)?;
        }
    }
    let Some(slot) = place.as_ref() else {
        return Err(
            "changes of earlier sittings lie there for this document, each waiting to be put back or \
             thrown away"
                .to_owned(),
        );
    };
    put(&slot.list, &file::written(&about, &job.list)).map_err(said)
}

/// How long `file` is and its sum; `None` where it cannot be read to its end or nobody wants to know
/// any more.
fn summed(file: &FileBytes, stopped: &AtomicBool) -> Option<Prefix> {
    let mut sum = sha2::Sha256::new();
    let read = file
        .in_windows(|window| {
            sum.update(window);
            if stopped.load(Ordering::Acquire) {
                Err(())
            } else {
                Ok(())
            }
        })
        .ok()?;
    (read == file.len()).then(|| Prefix {
        length: read,
        digest: sum.finalize().into(),
    })
}

/// The newest list left for the document at `path`, whose bytes are `document`; read whole, on a
/// thread of its own.
fn found(
    lists: &Shelf,
    path: &Path,
    document: &FileBytes,
    sum: &OnceLock<Prefix>,
) -> Option<Found> {
    let slots = slot::left(&lists.directory, path).ok()?;
    let mut newest: Option<Found> = None;
    for slot in slots {
        let Some(found) = read(lists, slot, document, sum) else {
            continue;
        };
        if newest.as_ref().is_none_or(|newest| newest.at < found.at) {
            newest = Some(found);
        }
    }
    newest
}

/// What lies at `list`, as far as a list may be long.
fn bytes_of(list: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let most = u64::try_from(file::MOST_READ).unwrap_or(u64::MAX);
    let opened = std::fs::File::open(list).ok()?;
    opened.take(most).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The list in `slot`, and how it fits `document`.
fn read(lists: &Shelf, slot: Slot, document: &FileBytes, sum: &OnceLock<Prefix>) -> Option<Found> {
    let written = slot.written().ok()?;
    let bytes = bytes_of(&slot.list)?;
    let read = file::read(&bytes).and_then(|(about, list)| {
        let list = List::read(list, lists.codec).ok_or(Unreadable::Damaged)?;
        Ok((about, list))
    });
    let (about, list) = match read {
        Ok(read) => read,
        Err(why) => {
            return Some(Found {
                list: Err(why),
                fits: Fits::Changed,
                at: written,
                slot,
            });
        }
    };
    let as_opened = || {
        document.len() == about.opened.length
            && sum.get().copied().or_else(|| {
                let opened = summed(document, &AtomicBool::new(false))?;
                Some(*sum.get_or_init(|| opened))
            }) == Some(about.opened)
    };
    let fits = if as_opened() {
        Fits::AsOpened
    } else {
        about
            .saved
            .and_then(|saved| AsSaved::of(document, [about.opened, saved]))
            .map_or(Fits::Changed, Fits::AsSaved)
    };
    Some(Found {
        list: Ok(list),
        fits,
        at: about.at,
        slot,
    })
}
