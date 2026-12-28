//! RFC 0003's **Windows face**: Windows' Projected File System, answered from `pdf-vfs`
//! (ADR 5477).
//!
//! The FUSE face maps a kernel's file verbs onto [`pdf_vfs::Vfs`]; this one maps a projection's
//! questions onto it, and holds as little: no path pattern, no directory name, no generator. What
//! it adds is what Windows needs and a core does not — names resolved without regard to case,
//! paths with `\` between names, a size for every file before its first read, and a list of
//! every name Windows was told about, so that a document that changed can be forgotten name by
//! name ([`Projected::forget_all`]).
//!
//! # What a projection keeps, and why the face forgets it
//!
//! Windows writes each answer into the root as a placeholder, and a file's bytes as a hydrated
//! file, and serves them again without asking. RFC 0003 section 5.4 makes a generation served
//! after the document changed a wrong answer given silently, so the binary watches the document's
//! generation, as the FUSE face's invalidation thread does, and has Windows forget every name it
//! was told when the generation moves ([`Projected::catch_up`]). A name Windows would not forget,
//! because a program has the file open, is said once and asked for again until it goes (ADR 10483).
//!
//! # A file's size is generated when it is opened, and not to list its folder
//!
//! The core's `stat` states a file's true size, which means generating it (RFC 0003 section 5.5:
//! "the kernel clamps reads at the stated size"). A placeholder needs exactly that — Windows holds
//! its size as the file's length and cuts every read to it — so the first open of a name stats
//! it. A listing does not: Windows asks for a size beside every name, and a stat per entry would
//! generate every page of `pages/` to list it, so a listing states zero for a file and the
//! placeholder states the truth (ADR 5477).
//!
//! # Writes
//!
//! Four of RFC 0003 section 5.2's writes reach the document, through the verbs the FUSE face
//! reaches, so the tombstones and the ordinal binding of A1404 are the core's and hold per mount
//! as they do there (ADR 6749):
//!
//! - **A delete** is asked before Windows acts, and is [`pdf_vfs::Vfs::remove`]: the page the
//!   last listing showed under the name goes, and the answer is the delete's own.
//! - **A copy under a new name** is a new file Windows reports once it exists and a close after
//!   its bytes are written. The first is asked of [`pdf_vfs::Vfs::create`] and released, so a
//!   name the core would refuse is refused in the core's words at once; the second streams the
//!   file through [`pdf_vfs::Vfs::create`], [`pdf_vfs::Vfs::write_at`] and
//!   [`pdf_vfs::Vfs::flush`]. A committed copy is the document's, and the next
//!   [`Projected::forget_all`] discards it from the root so the name is answered from the core.
//! - **A write into a projected file** is how Windows asks a copy onto a name that exists, and is
//!   asked before Windows converts the placeholder. It is [`pdf_vfs::Vfs::create_replacing`],
//!   the verb the FUSE face's open for writing reaches (ADR 4232), staged then and written when
//!   the file is closed: onto `pages/NNNN.pdf` it replaces the page the last listing showed under
//!   the name with the copied document's pages (A1532), and onto `meta/info.json` it sets the
//!   §14.3.3 entries the file states (ADR 6781).
//!
//! A copy's answer cannot reach the program that copied: Windows reports it after the fact. So
//! what the core refuses is written to the face's log with its sentence, and a new name's file
//! stays in the folder as the person's — never written into the document, deletable again, and
//! removed by [`Projected::clear`] when the projection stops. A write into a projected file is
//! asked first, so a name the core would not replace is refused to the program that writes; a
//! replacement the core refuses only at its close is discarded from the folder at once, so the
//! name reads the document's page again rather than the file it did not take (ADR 6829).
//!
//! **A file is closed as often as it is opened, and every close that wrote is answered.** The file a
//! copy or a replacement left in the folder is a full file until the next
//! [`Projected::catch_up`] discards it, and Windows asks nothing before a second write into it. So
//! the write it was stays with it ([`pdf_vfs::Vfs::rest`]), and a second close replaces what the
//! first one put into the document, or is refused in a sentence. A close of a file the face knows
//! nothing of is a sentence too (ADR 10482).
//!
//! Every other operation Windows asks about is refused before it happens, with a sentence: a
//! rename or a link by RFC 0003 section 5.3, and a write into any projected file but a page and
//! the information dictionary — an embedded file's name among them, which no verb replaces.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use pdf_vfs::generation::Generation;
use pdf_vfs::layout::{Kind, Write};
use pdf_vfs::{Committed, Errno, Handle, StagedId, Vfs, VfsError, untrusted};
use windows_projection::{
    Entry, Listing, Operation, Projection, ProjectionError, Provider, Refusal, Unwritten,
};

/// Where a refusal's sentence goes. Every line it is handed is safe to print and at most
/// [`untrusted::SENTENCE_BYTES`] long: the provider sees to both.
pub type Sink = Box<dyn Fn(&str) + Send + Sync>;

/// A document's tree, as a projection's provider.
pub struct Projected {
    vfs: Vfs,
    sink: Sink,
    /// Every name Windows was told about, in the core's form (`/pages/0001.pdf`), with the
    /// document's key when it was asked, which is the oldest the answer can be.
    told: Mutex<BTreeMap<String, Option<Generation>>>,
    /// The names whose answers are out of date and that Windows still holds, each with whether
    /// that has been said.
    owed: Mutex<BTreeMap<String, bool>>,
    /// The last file opened under each name, which the reads after a placeholder are served
    /// from while its generation is the document's and no listing has renumbered the names.
    open: Mutex<HashMap<String, Handle>>,
    /// Files a person made in the root, in the projection's form: Windows reports a new file
    /// after creating it, so it cannot be refused, and [`Projected::clear`] removes it.
    created: Mutex<BTreeSet<String>>,
    /// Files in the root that hold what a program wrote and whose names are the document's to
    /// answer, in the projection's form, which [`Projected::forget_all`] discards from the root.
    written: Mutex<HashMap<String, Written>>,
    /// Held over the whole of one close, so that two programs closing one file are answered one
    /// after the other and the second finds what the first filed.
    closing: Mutex<()>,
    /// Projected files a program was allowed to write into, in the projection's form, each with
    /// the replacement the core staged when Windows asked, which their close writes.
    replacing: Mutex<HashMap<String, StagedId>>,
}

/// A file that is still in the root after its close, though its name is the document's.
#[derive(Debug, Clone, Copy)]
struct Written {
    /// The write it was, which another close of the file goes on with ([`Vfs::rest`]).
    id: StagedId,
    /// Whether the document took what a close brought, so that a later close is a second write.
    taken: bool,
    /// Which close this was, so that a discard that ended while another close was answered does
    /// not strike the newer one out.
    close: u64,
    /// Whether another close of it is being answered now, whose bytes are still in the file.
    filling: bool,
    /// Whether it has been said that Windows would not let the file go.
    said: bool,
}

/// What Windows holds and can be told to let go of: the running [`Projection`].
///
/// A trait so that a Windows that refuses can be stood in for on every platform.
pub trait Placeholders {
    /// [`Projection::forget`].
    ///
    /// # Errors
    ///
    /// As there.
    fn forget(&self, path: &str) -> Result<(), ProjectionError>;

    /// [`Projection::discard`].
    ///
    /// # Errors
    ///
    /// As there.
    fn discard(&self, path: &str) -> Result<(), ProjectionError>;
}

impl Placeholders for Projection {
    fn forget(&self, path: &str) -> Result<(), ProjectionError> {
        Projection::forget(self, path)
    }

    fn discard(&self, path: &str) -> Result<(), ProjectionError> {
        Projection::discard(self, path)
    }
}

impl std::fmt::Debug for Projected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Projected")
            .field("vfs", &self.vfs)
            .finish_non_exhaustive()
    }
}

impl Projected {
    /// A provider over `vfs`, whose refusals are logged to `sink`.
    #[must_use]
    pub fn new(vfs: Vfs, sink: Sink) -> Self {
        Self {
            vfs,
            // Every line is escaped and bounded here, whatever it was made of — a caller's path, a
            // document's name, a worker's sentence — so no caller of the sink has to remember to
            // (ADR 10413).
            sink: Box::new(move |line: &str| {
                sink(&untrusted::said(line, untrusted::SENTENCE_BYTES));
            }),
            told: Mutex::new(BTreeMap::new()),
            owed: Mutex::new(BTreeMap::new()),
            open: Mutex::new(HashMap::new()),
            created: Mutex::new(BTreeSet::new()),
            written: Mutex::new(HashMap::new()),
            closing: Mutex::new(()),
            replacing: Mutex::new(HashMap::new()),
        }
    }

    /// The core this face asks.
    #[must_use]
    pub fn vfs(&self) -> &Vfs {
        &self.vfs
    }

    /// The document's generation as its file states it now, or `None` where it cannot be read.
    ///
    /// Asked of the file alone, so that it is answered while a question to the worker or a commit
    /// is under way ([`Vfs::key`]).
    #[must_use]
    pub fn generation(&self) -> Option<Generation> {
        self.vfs.key().ok()
    }

    /// Has Windows let go of every answer that is not the document's any more, and of every file
    /// whose bytes a close has brought: what a watcher calls each time it looks.
    ///
    /// **Nothing is marked as done before it is.** A name is owed from the moment the document
    /// has moved past the answer Windows holds until Windows has let it go, however many calls
    /// that takes, and the first refusal of each is said (review 3208's B12).
    pub fn catch_up(&self, windows: &dyn Placeholders) {
        let now = self.generation();
        let told = std::mem::take(&mut *lock(&self.told));
        let (current, stale): (BTreeMap<_, _>, BTreeMap<_, _>) =
            told.into_iter().partition(|(_, asked)| *asked == now);
        {
            // What was told while the two were sorted stays as it was told.
            let mut told = lock(&self.told);
            for (name, asked) in current {
                told.entry(name).or_insert(asked);
            }
        }
        if !stale.is_empty() {
            lock(&self.open).retain(|_, handle| Some(handle.generation()) == now);
        }
        self.owe(stale.into_keys());
        // Every refusal is said where it is met.
        drop(self.let_go(windows));
    }

    /// Has Windows forget every name it was told about, the deepest first, and forgets the open
    /// files: what the next question asks is answered from the document as it is now.
    ///
    /// A file a person copied in whose bytes the document took is discarded first, since its name
    /// is now the core's to answer; a directory holding a file a person made is kept, and so is
    /// the file.
    ///
    /// # Errors
    ///
    /// The first name Windows refused to forget; the rest are still tried, and each that was
    /// refused is tried again by the next call.
    pub fn forget_all(&self, windows: &dyn Placeholders) -> Result<(), ProjectionError> {
        let told = std::mem::take(&mut *lock(&self.told));
        lock(&self.open).clear();
        self.owe(told.into_keys());
        self.let_go(windows)
    }

    /// Notes that Windows is to forget `names`.
    fn owe(&self, names: impl Iterator<Item = String>) {
        let mut owed = lock(&self.owed);
        for name in names {
            owed.entry(name).or_insert(false);
        }
    }

    /// Asks Windows to let go of everything owed, and keeps what it refuses.
    ///
    /// No lock is held across a call to Windows, which waits for its own threads and they for
    /// this face's answers.
    fn let_go(&self, windows: &dyn Placeholders) -> Result<(), ProjectionError> {
        let mut first = None;
        let written: Vec<(String, u64)> = lock(&self.written)
            .iter()
            .filter(|(_, written)| !written.filling)
            .map(|(name, written)| (name.clone(), written.close))
            .collect();
        for (name, close) in written {
            // Struck out after the file is gone and not before: a program that has it open closes
            // it whenever it likes, and that close is answered by what is noted here.
            let discarded = windows.discard(&name);
            let mut noted = lock(&self.written);
            let Some(found) = noted
                .get_mut(&name)
                .filter(|found| found.close == close && !found.filling)
            else {
                continue;
            };
            match discarded {
                Ok(()) => {
                    let id = found.id;
                    noted.remove(&name);
                    drop(noted);
                    // Nothing is in flight under it, so there is nothing to say.
                    drop(self.vfs.release(id));
                }
                Err(error) => {
                    let unsaid = !std::mem::replace(&mut found.said, true);
                    drop(noted);
                    if unsaid {
                        self.not_let_go(&core_path(&name), &error);
                    }
                    first.get_or_insert(error);
                }
            }
        }
        let mut names: Vec<(String, bool)> =
            std::mem::take(&mut *lock(&self.owed)).into_iter().collect();
        names.sort_by_key(|(name, _)| std::cmp::Reverse(name.matches('/').count()));
        // A folder that still holds a refused name cannot go before it, and Windows calls such a
        // folder kept rather than refused.
        let mut held: BTreeSet<String> = BTreeSet::new();
        for (name, said) in names {
            if held.contains(&name) {
                lock(&self.owed).insert(name.clone(), true);
            }
            if let Err(error) = windows.forget(&windows_path(&name)) {
                if !said {
                    self.not_let_go(&name, &error);
                }
                held.extend(
                    name.match_indices('/')
                        .filter_map(|(at, _)| name.get(..at))
                        .map(str::to_owned),
                );
                lock(&self.owed).insert(name, true);
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
    }

    /// Says that Windows keeps an answer the document has moved past.
    fn not_let_go(&self, path: &str, error: &ProjectionError) {
        (self.sink)(&format!(
            "{path}: Windows still holds this file as it was before the document changed, and \
             would not let it go — {error}; it is asked again until it does"
        ));
    }

    /// Empties the projection under `root` while it runs: the files a person made, then every
    /// name Windows was told about. Windows deletes a placeholder only while its provider runs
    /// ("the provider is temporarily unavailable" afterwards), so this comes before the
    /// projection stops, and the root is then an empty directory.
    ///
    /// # Errors
    ///
    /// A file that could not be removed, or the first name Windows refused to forget.
    pub fn clear(
        &self,
        root: &std::path::Path,
        windows: &dyn Placeholders,
    ) -> Result<(), ProjectionError> {
        // A write allowed and never closed stages nothing further: its replacement is released.
        let replacing = std::mem::take(&mut *lock(&self.replacing));
        for id in replacing.into_values() {
            drop(self.vfs.release(id));
        }
        let created = std::mem::take(&mut *lock(&self.created));
        for name in created {
            // This process's own delete: Windows asks the provider nothing about it.
            match std::fs::remove_file(root.join(&name)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(ProjectionError::Root {
                        root: root.join(&name).display().to_string(),
                        error,
                    });
                }
            }
        }
        let let_go = self.forget_all(windows);
        // A file that would not go is the root's now; the write it was is nobody's.
        for (_, written) in std::mem::take(&mut *lock(&self.written)) {
            drop(self.vfs.release(written.id));
        }
        let_go
    }

    /// The core's path for a projection's, resolving each name without regard to case.
    fn resolve(&self, path: &str) -> Result<String, Refusal> {
        let exact = core_path(path);
        match self.vfs.stat(&exact) {
            Ok(_) => return Ok(exact),
            Err(VfsError::NoSuchPath(_)) => {}
            Err(error) => return Err(self.refusal(&exact, &error)),
        }
        let mut resolved = String::from("/");
        for name in path.split('\\').filter(|name| !name.is_empty()) {
            // Read for the spelling alone: a listing would renumber `pages/` under the name
            // being looked up (A1404), and a tombstone would answer to the page after it.
            let listed = self
                .vfs
                .names(&resolved)
                .map_err(|error| self.refusal(&resolved, &error))?;
            let found = listed
                .into_iter()
                .find(|entry| windows_projection::same_name(&entry.name, name))
                .ok_or(Refusal::NotFound)?;
            resolved = join(&resolved, &found.name);
        }
        Ok(resolved)
    }

    /// The entry at the core's `path`, named `name`, with its true size, which for a file the
    /// core generates to state.
    fn entry_at(&self, path: &str, name: &str) -> Result<Entry, Refusal> {
        let attributes = self
            .vfs
            .stat(path)
            .map_err(|error| self.refusal(path, &error))?;
        Ok(Entry {
            name: name.to_owned(),
            directory: attributes.kind == Kind::Directory,
            size: attributes.size.unwrap_or(0),
        })
    }

    /// The open file at the core's `path`, of the document's current generation.
    fn handle(&self, path: &str) -> Result<Handle, Refusal> {
        let now = self.generation();
        if let Some(handle) = lock(&self.open)
            .get(path)
            .filter(|handle| Some(handle.generation()) == now)
        {
            return Ok(handle.clone());
        }
        let handle = self
            .vfs
            .open(path)
            .map_err(|error| self.refusal(path, &error))?;
        lock(&self.open).insert(path.to_owned(), handle.clone());
        Ok(handle)
    }

    /// Notes that Windows was told about the core's `path`, in an answer asked for when the
    /// document's key was `asked`.
    fn told(&self, path: &str, asked: Option<Generation>) {
        if path != "/" {
            lock(&self.told).insert(path.to_owned(), asked);
        }
    }

    /// The refusal a core error is, with its sentence logged where it is more than "no such
    /// name" — which is every listing's commonest answer and not news.
    fn refusal(&self, path: &str, error: &VfsError) -> Refusal {
        let errno = error.errno();
        if errno != Errno::NoSuchFile {
            (self.sink)(&format!("{path}: {error}"));
        }
        refusal_for(errno)
    }
}

impl Provider for Projected {
    fn list(&self, path: &str, listing: Listing) -> Result<Vec<Entry>, Refusal> {
        // Read before the answer is made, so that a document that changes while it is made leaves
        // an answer that is known to be old.
        let asked = self.generation();
        let directory = self.resolve(path)?;
        let listed = match listing {
            // A listing of `pages/` renumbers its names without moving the generation (A1404),
            // so a file opened under a name before it may be another page's now: what is read
            // next is opened again.
            Listing::Whole => {
                let listed = self.vfs.list(&directory);
                lock(&self.open).clear();
                listed
            }
            // A lookup of one name is not a listing anybody saw, and renumbers nothing.
            Listing::OneName => self.vfs.names(&directory),
        }
        .map_err(|error| self.refusal(&directory, &error))?;
        listed
            .into_iter()
            .map(|entry| {
                self.told(&join(&directory, &entry.name), asked);
                Ok(Entry {
                    directory: entry.kind == Kind::Directory,
                    name: entry.name,
                    size: 0,
                })
            })
            .collect()
    }

    fn entry(&self, path: &str) -> Result<Entry, Refusal> {
        let asked = self.generation();
        let resolved = self.resolve(path)?;
        let name = resolved.rsplit('/').next().unwrap_or_default().to_owned();
        let entry = self.entry_at(&resolved, &name)?;
        self.told(&resolved, asked);
        Ok(entry)
    }

    fn read(&self, path: &str, offset: u64, length: u32) -> Result<Vec<u8>, Refusal> {
        let resolved = self.resolve(path)?;
        let handle = self.handle(&resolved)?;
        let count = usize::try_from(length).map_err(|_| Refusal::Failed)?;
        let bytes = handle.read(offset, count);
        if bytes.len() == count {
            Ok(bytes.to_vec())
        } else {
            (self.sink)(&format!(
                "{resolved}: {count} bytes were asked for at {offset} and the file holds {} — the \
                 document changed after Windows was told its size",
                handle.len()
            ));
            Err(Refusal::Failed)
        }
    }

    fn allow(&self, path: &str, operation: Operation) -> Result<(), Refusal> {
        match operation {
            Operation::Delete => self.delete(path),
            Operation::Create => {
                self.create(path);
                Ok(())
            }
            Operation::Rename | Operation::HardLink => {
                (self.sink)(&format!(
                    "{}: {} refused — a name under this tree is a position, and RFC 0003 section \
                     5.3 refuses renaming it: reordering is the transform command's",
                    core_path(path),
                    operation.verb()
                ));
                Err(Refusal::Denied)
            }
            Operation::Modify => self.replace(path),
        }
    }

    fn written(&self, path: &str, file: &std::path::Path) -> Result<(), Unwritten> {
        let _one_at_a_time = lock(&self.closing);
        if let Some((name, id)) = self.take_replacing(path) {
            return self
                .filled(&name, id, file, Fate::Discarded)
                .map_err(Unwritten::Discarded);
        }
        if let Some((name, written)) = self.written_as(path) {
            if let Some(noted) = lock(&self.written).get_mut(&name) {
                noted.filling = true;
            }
            let fate = if written.taken {
                Fate::Superseded
            } else {
                Fate::Discarded
            };
            return self
                .filled(&name, written.id, file, fate)
                .map_err(Unwritten::Discarded);
        }
        self.copied(path, file)
    }
}

impl Projected {
    /// The close of a file a person made: its bytes copied into the document, and the name then
    /// the core's to answer once [`Projected::forget_all`] discards the file. A refusal leaves it
    /// the person's, removed by [`Projected::clear`].
    fn copied(&self, path: &str, file: &std::path::Path) -> Result<(), Unwritten> {
        let Some(name) = self.made_as(path) else {
            return Err(self.unasked(path));
        };
        let core = core_path(&name);
        let id = self
            .vfs
            .create(&core)
            .map_err(|error| Unwritten::Kept(self.refused_copy(&core, &error, Fate::Kept)))?;
        let committed = match self.write_staged(id, &core, file, Fate::Kept) {
            Ok(committed) => committed,
            Err(refusal) => {
                // The refusal has already said why nothing was committed.
                drop(self.vfs.release(id));
                return Err(Unwritten::Kept(refusal));
            }
        };
        lock(&self.created).remove(&name);
        self.keep(name, id, true);
        for warning in &committed.warnings {
            (self.sink)(&format!("{core}: {warning}"));
        }
        Ok(())
    }

    /// The spelling under which a person made the file at the projection's `path`, if one did.
    fn made_as(&self, path: &str) -> Option<String> {
        lock(&self.created)
            .iter()
            .find(|name| windows_projection::same_name(name, path))
            .cloned()
    }

    /// The close of a file this face was never asked about: written into, and nothing here knows
    /// what it was to become. It is a sentence rather than an `Ok`, because the bytes have reached
    /// nobody. Where the document has the name the file goes, so that it is not read as the
    /// document's; where it has none the file is the person's.
    fn unasked(&self, path: &str) -> Unwritten {
        let core = core_path(path);
        let held = self.vfs.stat(&core).is_ok();
        let after = if held {
            Fate::Discarded
        } else {
            lock(&self.created).insert(path.to_owned());
            Fate::Kept
        };
        (self.sink)(&format!(
            "{core}: what was written was not written into the document — no write of this name \
             was asked for, or its file had been let go; {}",
            after.sentence()
        ));
        if held {
            Unwritten::Discarded(Refusal::Failed)
        } else {
            Unwritten::Kept(Refusal::Failed)
        }
    }
}

impl Projected {
    /// A delete Windows is about to make: a file a person made goes without a question, and a
    /// projected name is the core's [`Vfs::remove`], which reads it through the last listing.
    fn delete(&self, path: &str) -> Result<(), Refusal> {
        {
            // A file a person made is not the document's, and deleting it changes nothing the
            // core serves.
            if let Some(name) = self.made_as(path) {
                lock(&self.created).remove(&name);
                return Ok(());
            }
        }
        // Windows holds the name it asks to delete, so "no such name" is news here: the person
        // is owed the reason the delete failed.
        let resolved = self.resolve(path).inspect_err(|refusal| {
            if *refusal == Refusal::NotFound {
                (self.sink)(&format!(
                    "{}: delete refused — the document has nothing under that name now",
                    core_path(path)
                ));
            }
        })?;
        let committed = self.vfs.remove(&resolved).map_err(|error| {
            let refusal = self.refusal(&resolved, &error);
            // `refusal` does not log "no such name", which is what a tombstone answers.
            if error.errno() == Errno::NoSuchFile {
                (self.sink)(&format!("{resolved}: delete refused — {error}"));
            }
            refusal
        })?;
        for warning in &committed.warnings {
            (self.sink)(&format!("{resolved}: {warning}"));
        }
        // The file goes with the delete. Were it still noted as one to discard, a file made under
        // the name before the next look would be discarded in its place.
        self.let_go_of_written(path);
        Ok(())
    }

    /// A new file Windows has made: kept as the person's, and asked of the core's
    /// [`Vfs::create`] so that a name it would refuse is refused now, in its words, rather than
    /// after the bytes are written.
    fn create(&self, path: &str) {
        self.let_go_of_written(path);
        lock(&self.created).insert(path.to_owned());
        let core = core_path(path);
        match self.vfs.create(&core) {
            // Released unwritten: the write the close brings is staged again then, against the
            // document as it is at that moment.
            Ok(id) => drop(self.vfs.release(id)),
            Err(error) => (self.sink)(&format!(
                "{core}: create refused — {error}; the file is in the projection's folder only, is \
                 not written into the document, and is removed when the projection stops"
            )),
        }
    }

    /// A first write into a projected file, asked before Windows converts it: the core's
    /// [`Vfs::create_replacing`], staged now, where an overwrite of the name is a replacement.
    ///
    /// Staging at the question binds the name as the FUSE face's open does — to the page the last
    /// listing showed under it (A1404), whatever a listing between this and the close renumbers —
    /// and puts the core's refusal in front of the program that writes, before any byte is.
    fn replace(&self, path: &str) -> Result<(), Refusal> {
        let resolved = self.resolve(path).inspect_err(|refusal| {
            if *refusal == Refusal::NotFound {
                (self.sink)(&format!(
                    "{}: write refused — the document has nothing under that name now",
                    core_path(path)
                ));
            }
        })?;
        let meaning = self
            .vfs
            .overwrite_meaning(&resolved)
            .map_err(|error| self.refused_write(&resolved, &error))?;
        if !matches!(meaning, Write::ReplacePage | Write::SetInformation) {
            (self.sink)(&format!(
                "{resolved}: write refused — writing over this file replaces nothing: an embedded \
                 file is removed and copied in again, and a derived file is the document's to \
                 generate (RFC 0003 section 5.2)"
            ));
            return Err(Refusal::Denied);
        }
        let id = self
            .vfs
            .create_replacing(&resolved)
            .map_err(|error| self.refused_write(&resolved, &error))?;
        // Windows asks this of a placeholder alone, so the file an earlier close left is gone.
        self.let_go_of_written(path);
        let earlier = lock(&self.replacing).insert(path.to_owned(), id);
        // Windows asks once per placeholder; a second question for one spelling replaces the
        // first, whose staging nothing will write.
        if let Some(earlier) = earlier {
            drop(self.vfs.release(earlier));
        }
        Ok(())
    }

    /// The core's refusal of a write into a projected file, logged with its sentence, "no such
    /// name" included: Windows holds the name, so the person is owed the reason.
    fn refused_write(&self, path: &str, error: &VfsError) -> Refusal {
        (self.sink)(&format!("{path}: write refused — {error}"));
        refusal_for(error.errno())
    }

    /// The staged replacement for the projection's `path`, under the spelling it was asked in.
    fn take_replacing(&self, path: &str) -> Option<(String, StagedId)> {
        let mut replacing = lock(&self.replacing);
        let name = replacing
            .keys()
            .find(|name| windows_projection::same_name(name, path))
            .cloned()?;
        replacing.remove(&name).map(|id| (name, id))
    }

    /// What is noted of the file an earlier close left under the projection's `path`, and the
    /// spelling it is noted in.
    fn written_as(&self, path: &str) -> Option<(String, Written)> {
        lock(&self.written)
            .iter()
            .find(|(name, _)| windows_projection::same_name(name, path))
            .map(|(name, written)| (name.clone(), *written))
    }

    /// Strikes out what an earlier close left under the projection's `path`: the file is gone, and
    /// the name belongs to whatever comes next.
    fn let_go_of_written(&self, path: &str) {
        if let Some((name, written)) = self.written_as(path) {
            lock(&self.written).remove(&name);
            // Nothing is in flight under it, so there is nothing to say.
            drop(self.vfs.release(written.id));
        }
    }

    /// Notes that the file at the projection's `name` holds what a close brought, as the write
    /// `id`, until Windows has let it go.
    fn keep(&self, name: String, id: StagedId, taken: bool) {
        // The token is this face's own and is released nowhere before it is struck out.
        if self.vfs.rest(id).is_ok() {
            let mut written = lock(&self.written);
            let close = written
                .get(&name)
                .map_or(0, |earlier| earlier.close.saturating_add(1));
            written.insert(
                name,
                Written {
                    id,
                    taken,
                    close,
                    filling: false,
                    said: false,
                },
            );
        }
    }

    /// The close of a file whose name is the document's: a projected file whose write was allowed,
    /// or one an earlier close brought the bytes of. Its bytes go into the write `id`, which is
    /// committed, and the file is discarded by the next [`Projected::forget_all`].
    ///
    /// A refusal is discarded at once by the projection, whose caller this answer reaches as
    /// [`Unwritten::Discarded`]: the name holds the document's page, and a file the document did
    /// not take would otherwise be served in that page's place until the projection stops. The
    /// core's sentence is in the log, and the bytes are still wherever the person copied them from
    /// (ADR 6829). It is noted all the same, so that a discard Windows refuses is asked for again,
    /// and so that a program that has the file open still can close it with better bytes.
    fn filled(
        &self,
        name: &str,
        id: StagedId,
        file: &std::path::Path,
        fate: Fate,
    ) -> Result<(), Refusal> {
        let core = core_path(name);
        let committed = self.write_staged(id, &core, file, fate);
        let taken = committed.is_ok() || matches!(fate, Fate::Superseded);
        self.keep(name.to_owned(), id, taken);
        for warning in &committed?.warnings {
            (self.sink)(&format!("{core}: {warning}"));
        }
        Ok(())
    }

    /// The bytes of the file at `file` into the staged write `id` for the core's `path`, then
    /// its commit.
    fn write_staged(
        &self,
        id: StagedId,
        path: &str,
        file: &std::path::Path,
        fate: Fate,
    ) -> Result<Committed, Refusal> {
        let mut source = std::fs::File::open(file).map_err(|error| {
            (self.sink)(&format!(
                "{path}: the copy's bytes could not be read from {}: {error}; nothing was written \
                 into the document",
                file.display()
            ));
            Refusal::Failed
        })?;
        self.stage_copy(id, path, file, &mut source, fate)
    }

    /// The bytes of `source` into the staged write `id`, then its commit.
    fn stage_copy(
        &self,
        id: StagedId,
        path: &str,
        file: &std::path::Path,
        source: &mut std::fs::File,
        fate: Fate,
    ) -> Result<Committed, Refusal> {
        use std::io::Read as _;

        // The file is what the name is to hold, all of it: an empty one is a write too.
        self.vfs
            .truncate(id, 0)
            .map_err(|error| self.refused_copy(path, &error, fate))?;
        let mut chunk = vec![0_u8; COPY_CHUNK];
        let mut offset = 0_u64;
        loop {
            let count = source.read(&mut chunk).map_err(|error| {
                (self.sink)(&format!(
                    "{path}: the copy's bytes could not be read from {}: {error}; nothing was \
                     written into the document",
                    file.display()
                ));
                Refusal::Failed
            })?;
            let Some(bytes) = chunk.get(..count).filter(|bytes| !bytes.is_empty()) else {
                break;
            };
            self.vfs
                .write_at(id, offset, bytes)
                .map_err(|error| self.refused_copy(path, &error, fate))?;
            offset = offset.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        }
        self.vfs
            .flush(id)
            .map_err(|error| self.refused_copy(path, &error, fate))
    }

    /// The refusal a core error is for a copy, whose sentence is always logged: nobody else will
    /// ever see it, because Windows reported the copy after it was made.
    fn refused_copy(&self, path: &str, error: &VfsError, fate: Fate) -> Refusal {
        (self.sink)(&format!(
            "{path}: the copy was not written into the document — {error}; {}",
            fate.sentence()
        ));
        refusal_for(error.errno())
    }
}

/// What becomes of a copied file the document does not take, which its refusal's sentence says.
#[derive(Debug, Clone, Copy)]
enum Fate {
    /// A new name a person made: it stays theirs until the projection stops.
    Kept,
    /// A write into a projected file: removed at once, so the name is the document's again.
    Discarded,
    /// The same, of a file whose earlier write the document did take.
    Superseded,
}

impl Fate {
    /// The end of the refusal's sentence.
    fn sentence(self) -> &'static str {
        match self {
            Self::Kept => {
                "the file is in the projection's folder only, and is removed when the projection \
                 stops"
            }
            Self::Discarded => {
                "the file is removed from the projection's folder, and the name reads what the \
                 document holds"
            }
            Self::Superseded => {
                "the document holds what an earlier write of this file brought, the file is removed \
                 from the projection's folder, and the name reads what the document holds"
            }
        }
    }
}

/// `mutex`'s value, whatever a panic elsewhere left of the lock: every value here is whole between
/// two statements.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What Windows is told for a core refusal's number.
fn refusal_for(errno: Errno) -> Refusal {
    match errno {
        Errno::NoSuchFile | Errno::NotADirectory => Refusal::NotFound,
        // A name already taken is a refusal of the operation, not a failure of the device.
        Errno::OperationNotPermitted
        | Errno::PermissionDenied
        | Errno::ReadOnly
        | Errno::Exists => Refusal::Denied,
        _ => Refusal::Failed,
    }
}

/// How much of a copied file is read and staged at a time.
const COPY_CHUNK: usize = 1 << 20;

/// The core's form of a projection's path: `pages\0001.pdf` is `/pages/0001.pdf`.
#[must_use]
pub fn core_path(path: &str) -> String {
    let mut core = String::from("/");
    core.push_str(&path.replace('\\', "/"));
    core
}

/// A projection's form of the core's path: `/pages/0001.pdf` is `pages\0001.pdf`.
#[must_use]
pub fn windows_path(path: &str) -> String {
    path.trim_start_matches('/').replace('/', "\\")
}

/// `name` under the core's `directory`.
fn join(directory: &str, name: &str) -> String {
    if directory.ends_with('/') {
        format!("{directory}{name}")
    } else {
        format!("{directory}/{name}")
    }
}
