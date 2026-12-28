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
//! was told when the generation moves.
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
//! Every other operation Windows asks about is refused before it happens, with a sentence: a
//! rename or a link by RFC 0003 section 5.3, and a write into any projected file but a page and
//! the information dictionary — an embedded file's name among them, which no verb replaces.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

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
    /// Every name Windows was told about, in the core's form (`/pages/0001.pdf`).
    told: Mutex<BTreeSet<String>>,
    /// The last file opened under each name, which the reads after a placeholder are served
    /// from while its generation is the document's and no listing has renumbered the names.
    open: Mutex<HashMap<String, Handle>>,
    /// Files a person made in the root, in the projection's form: Windows reports a new file
    /// after creating it, so it cannot be refused, and [`Projected::clear`] removes it.
    created: Mutex<BTreeSet<String>>,
    /// Files a person copied in whose bytes the document has taken, in the projection's form,
    /// which [`Projected::forget_all`] discards from the root.
    committed: Mutex<BTreeSet<String>>,
    /// Projected files a program was allowed to write into, in the projection's form, each with
    /// the replacement the core staged when Windows asked, which their close writes.
    replacing: Mutex<HashMap<String, StagedId>>,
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
            told: Mutex::new(BTreeSet::new()),
            open: Mutex::new(HashMap::new()),
            created: Mutex::new(BTreeSet::new()),
            committed: Mutex::new(BTreeSet::new()),
            replacing: Mutex::new(HashMap::new()),
        }
    }

    /// The core this face asks.
    #[must_use]
    pub fn vfs(&self) -> &Vfs {
        &self.vfs
    }

    /// The document's generation, or `None` where it cannot be read.
    #[must_use]
    pub fn generation(&self) -> Option<Generation> {
        self.vfs.generation().ok()
    }

    /// Has `projection` forget every name it was told about, the deepest first, and forgets the
    /// open files: what the next question asks is answered from the document as it is now.
    ///
    /// A file a person copied in whose bytes the document took is discarded first, since its name
    /// is now the core's to answer; a directory holding a file a person made is kept, and so is
    /// the file.
    ///
    /// # Errors
    ///
    /// The first name Windows refused to forget; the rest are still tried.
    pub fn forget_all(&self, projection: &Projection) -> Result<(), ProjectionError> {
        let committed = std::mem::take(
            &mut *self
                .committed
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        let told = std::mem::take(&mut *self.told.lock().unwrap_or_else(PoisonError::into_inner));
        self.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let mut first = None;
        for name in committed {
            if let Err(error) = projection.discard(&name) {
                first.get_or_insert(error);
            }
        }
        let mut names: Vec<String> = told.into_iter().collect();
        names.sort_by_key(|name| std::cmp::Reverse(name.matches('/').count()));
        for name in names {
            if let Err(error) = projection.forget(&windows_path(&name)) {
                first.get_or_insert(error);
            }
        }
        first.map_or(Ok(()), Err)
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
        projection: &Projection,
    ) -> Result<(), ProjectionError> {
        // A write allowed and never closed stages nothing further: its replacement is released.
        let replacing = std::mem::take(
            &mut *self
                .replacing
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for id in replacing.into_values() {
            drop(self.vfs.release(id));
        }
        let created =
            std::mem::take(&mut *self.created.lock().unwrap_or_else(PoisonError::into_inner));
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
        self.forget_all(projection)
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
        if let Some(handle) = self
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            .filter(|handle| Some(handle.generation()) == now)
        {
            return Ok(handle.clone());
        }
        let handle = self
            .vfs
            .open(path)
            .map_err(|error| self.refusal(path, &error))?;
        self.open
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_owned(), handle.clone());
        Ok(handle)
    }

    /// Notes that Windows was told about the core's `path`.
    fn told(&self, path: &str) {
        if path != "/" {
            self.told
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(path.to_owned());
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
        let directory = self.resolve(path)?;
        let listed = match listing {
            // A listing of `pages/` renumbers its names without moving the generation (A1404),
            // so a file opened under a name before it may be another page's now: what is read
            // next is opened again.
            Listing::Whole => {
                let listed = self.vfs.list(&directory);
                self.open
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
                listed
            }
            // A lookup of one name is not a listing anybody saw, and renumbers nothing.
            Listing::OneName => self.vfs.names(&directory),
        }
        .map_err(|error| self.refusal(&directory, &error))?;
        listed
            .into_iter()
            .map(|entry| {
                self.told(&join(&directory, &entry.name));
                Ok(Entry {
                    directory: entry.kind == Kind::Directory,
                    name: entry.name,
                    size: 0,
                })
            })
            .collect()
    }

    fn entry(&self, path: &str) -> Result<Entry, Refusal> {
        let resolved = self.resolve(path)?;
        let name = resolved.rsplit('/').next().unwrap_or_default().to_owned();
        let entry = self.entry_at(&resolved, &name)?;
        self.told(&resolved);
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
        if let Some((name, id)) = self.take_replacing(path) {
            return self.replaced(&name, id, file).map_err(Unwritten::Discarded);
        }
        self.copied(path, file).map_err(Unwritten::Kept)
    }
}

impl Projected {
    /// The close of a file a person made: its bytes copied into the document, and the name then
    /// the core's to answer once [`Projected::forget_all`] discards the file. A refusal leaves it
    /// the person's, removed by [`Projected::clear`].
    fn copied(&self, path: &str, file: &std::path::Path) -> Result<(), Refusal> {
        let made = self
            .created
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|name| windows_projection::same_name(name, path))
            .cloned();
        // A projected file is written in only where its first write was allowed above, and a
        // file neither made nor allowed was never open for writing.
        let Some(name) = made else {
            return Ok(());
        };
        let core = core_path(&name);
        let committed = self.copy_in(&core, file)?;
        for warning in &committed.warnings {
            (self.sink)(&format!("{core}: {warning}"));
        }
        self.created
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&name);
        self.committed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name);
        Ok(())
    }
}

impl Projected {
    /// A delete Windows is about to make: a file a person made goes without a question, and a
    /// projected name is the core's [`Vfs::remove`], which reads it through the last listing.
    fn delete(&self, path: &str) -> Result<(), Refusal> {
        {
            // A file a person made is not the document's, and deleting it changes nothing the
            // core serves.
            let mut created = self.created.lock().unwrap_or_else(PoisonError::into_inner);
            let made = created
                .iter()
                .find(|name| windows_projection::same_name(name, path))
                .cloned();
            if let Some(name) = made {
                created.remove(&name);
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
        Ok(())
    }

    /// A new file Windows has made: kept as the person's, and asked of the core's
    /// [`Vfs::create`] so that a name it would refuse is refused now, in its words, rather than
    /// after the bytes are written.
    fn create(&self, path: &str) {
        self.created
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_owned());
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
        let earlier = self
            .replacing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_owned(), id);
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
        let mut replacing = self
            .replacing
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let name = replacing
            .keys()
            .find(|name| windows_projection::same_name(name, path))
            .cloned()?;
        replacing.remove(&name).map(|id| (name, id))
    }

    /// The close of a projected file whose write was allowed: its bytes into the replacement
    /// staged for it, committed, and the file discarded by the next [`Projected::forget_all`].
    ///
    /// A refusal is discarded at once by the projection, whose caller this answer reaches as
    /// [`Unwritten::Discarded`]: the name held the document's page before the write, and a file
    /// the document did not take would otherwise be served in that page's place until the
    /// projection stops. The core's sentence is in the log, and the bytes are still wherever the
    /// person copied them from (ADR 6829).
    fn replaced(&self, name: &str, id: StagedId, file: &std::path::Path) -> Result<(), Refusal> {
        let core = core_path(name);
        let committed = self.write_staged(id, &core, file, Fate::Discarded);
        drop(self.vfs.release(id));
        let committed = committed?;
        self.committed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_owned());
        for warning in &committed.warnings {
            (self.sink)(&format!("{core}: {warning}"));
        }
        Ok(())
    }

    /// The bytes of the file at `file`, written to the core's `path` as one transaction: the
    /// FUSE face's `create`, `write`, `flush` and `release`, in that order.
    fn copy_in(&self, path: &str, file: &std::path::Path) -> Result<Committed, Refusal> {
        let id = self
            .vfs
            .create(path)
            .map_err(|error| self.refused_copy(path, &error, Fate::Kept))?;
        let committed = self.write_staged(id, path, file, Fate::Kept);
        // `None` is the ordinary case, a commit; a refusal above has already said why.
        drop(self.vfs.release(id));
        committed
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
        let after = match fate {
            Fate::Kept => {
                "the file is in the projection's folder only, and is removed when the projection \
                 stops"
            }
            Fate::Discarded => {
                "the file is removed from the projection's folder, and the name reads what the \
                 document holds"
            }
        };
        (self.sink)(&format!(
            "{path}: the copy was not written into the document — {error}; {after}"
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
