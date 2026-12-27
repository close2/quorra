//! The writes that land as §7.5.6's incremental update: a POSIX write's `create`, `write_at`,
//! `flush` and `release`, and the whole-file `write`, `remove`, `create_directory` and `rename`.
//!
//! The transaction's state is [`crate::commit`]'s; what is here is each verb's path through the
//! layout, and [`Vfs::flush`], which holds the mount's one lock across reading the generation,
//! computing the update, replacing the file and building the next generation. It lets go of it for
//! one thing, another program's lock on the document, and then asks again what it had read
//! (ADR 10484).

use std::sync::{Arc, MutexGuard};
use std::time::Instant;

use crate::commit::{Abandoned, Committed, Landed, OwnKey, Pending, Staged, StagedId};
use crate::consent::Consenting;
use crate::error::{Refused, VfsError};
use crate::generation::CommitError;
use crate::inventory::{attachments, locate_in, safe_name, spells};
use crate::layout::{Reason, Route, Write};
use crate::path;
use crate::worker::{Answer, Query, Worker, WorkerError};
use crate::{Current, Handle, Serving, Verb, Vfs, canonical_path, mismatch, refusal_for};

impl Vfs {
    /// Copying a file into the tree, whole, in one call.
    ///
    /// The transaction of [`Vfs::create`], [`Vfs::write_at`] and [`Vfs::flush`] with nothing
    /// between them — what a KIO `put` is, because "KIO's verb is already transactional"
    /// (RFC 0003 section 5.4), and what a test writes.
    ///
    /// # Errors
    ///
    /// As [`Vfs::create`] and [`Vfs::flush`].
    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<Committed, VfsError> {
        let id = self.create(path)?;
        let staged = self.write_at(id, 0, bytes);
        let committed = staged.and_then(|_| self.flush(id));
        self.release(id);
        committed
    }

    /// Begins a write to `path`, and hands back the token the rest of it is addressed by.
    ///
    /// **Everything that can be decided before the bytes arrive is decided here**, because a
    /// `create` is where a file manager's error message comes from: the layout's refusals, the
    /// names this directory can file, and the position a page may be inserted at. What is left
    /// for [`Vfs::flush`] is what needs the bytes — whether they are a document — and the
    /// document's own assertions over its reader, which are asked once at the transform seam.
    ///
    /// # Errors
    ///
    /// [`VfsError::Refused`] where the layout refuses the destination by design or declares a
    /// meaning nothing implements, [`VfsError::NoSuchPath`] for a path the layout does not name,
    /// [`VfsError::Unnameable`] for a name this directory cannot file, [`VfsError::AlreadyFiled`]
    /// for an embedded file whose name §7.7.4's tree already holds, and the backing's or the
    /// worker's own.
    pub fn create(&self, path: &str) -> Result<StagedId, VfsError> {
        Self::asked(|| self.created(path))
    }

    /// [`Vfs::create`], once.
    fn created(&self, path: &str) -> Result<StagedId, VfsError> {
        let mut held = self.held();
        let current = self.current_in(&mut held)?;
        let canonical = canonical_path(path)?;
        let (route, captures) = Self::locate_for_create(&held, &current, &canonical)?;
        Ok(Self::stage(
            &mut held,
            &current,
            canonical,
            captures,
            route.write.on_write,
        ))
    }

    /// Begins a write to `path` from a caller who asked to **replace** what the name holds: KIO's
    /// `Overwrite` flag, and the FUSE face's open for writing of a name that exists, which is what
    /// `cp` onto it issues.
    ///
    /// RFC 0003 section 5.2 as A1532 amended it: an overwrite of an existing `pages/NNNN.pdf`
    /// replaces that page with the copied document's pages, [`Write::ReplacePage`] (ADR 4231).
    /// The name is read through the last listing's binding, exactly as a deletion's is (A1404),
    /// because the page being replaced is the one the person saw under it, and a name this mount
    /// deleted since is no page. **Every other path means what [`Vfs::create`] makes it mean** —
    /// a tombstone is [`VfsError::NoSuchPath`] there too, the name after the listing's last, where
    /// there is no page to replace, is an append, and `meta/info.json` is a replacement by nature.
    ///
    /// # Errors
    ///
    /// As [`Vfs::create`].
    pub fn create_replacing(&self, path: &str) -> Result<StagedId, VfsError> {
        Self::asked(|| self.created_replacing(path))
    }

    /// [`Vfs::create_replacing`], once.
    fn created_replacing(&self, path: &str) -> Result<StagedId, VfsError> {
        let mut held = self.held();
        let current = self.current_in(&mut held)?;
        let Some((canonical, captures)) = Self::replacement(&held, &current, path)? else {
            drop(held);
            return self.created(path);
        };
        Ok(Self::stage(
            &mut held,
            &current,
            canonical,
            captures,
            Write::ReplacePage,
        ))
    }

    /// What a write to `path` from a caller who asked to replace it would mean now: the meaning
    /// [`Vfs::create_replacing`] would stage, without staging anything.
    ///
    /// [`Vfs::write_meaning`] is the layout's answer and holds for every document; this one is
    /// the moment's, because whether a page name holds a page to replace is a fact about the
    /// document and the last listing rather than about the row (ADR 4241). A face asks it before
    /// it offers a replacement, so that what it says it will do and what the write then does are
    /// one decision.
    ///
    /// # Errors
    ///
    /// As [`Vfs::create_replacing`]: what it would refuse the write with is what this answers.
    pub fn overwrite_meaning(&self, path: &str) -> Result<Write, VfsError> {
        Self::asked(|| self.meaning_over(path))
    }

    /// [`Vfs::overwrite_meaning`], once.
    fn meaning_over(&self, path: &str) -> Result<Write, VfsError> {
        let mut held = self.held();
        let current = self.current_in(&mut held)?;
        if Self::replacement(&held, &current, path)?.is_some() {
            return Ok(Write::ReplacePage);
        }
        let canonical = canonical_path(path)?;
        Self::locate_for_create(&held, &current, &canonical).map(|(route, _)| route.write.on_write)
    }

    /// The page an overwrite of `path` replaces, as the path and captures to stage it under, or
    /// `None` where the write is not a replacement and means what [`Vfs::create`] makes it mean.
    ///
    /// The name is read through the last listing's binding, as a deletion's is (A1404), and only
    /// a name that answers a page that exists is a replacement. A tombstone and a name past the
    /// binding's answer nothing here, and [`Vfs::create`] reads them in the listing's names too
    /// (ADR 4240), so both routes give one answer for each.
    fn replacement(
        held: &Serving,
        current: &Current,
        path: &str,
    ) -> Result<Option<(String, path::Captures)>, VfsError> {
        let canonical = canonical_path(path)?;
        let Some((route, captures)) = path::resolve(&canonical) else {
            return Ok(None);
        };
        if captures.page.is_none() || route.write.on_write != Write::InsertPages {
            return Ok(None);
        }
        let Ok(positional) = Self::as_listed(held, current, &canonical) else {
            return Ok(None);
        };
        let held_page = path::resolve(&positional)
            .and_then(|(_, at)| at.page)
            .filter(|page| {
                (1..=current.pages).contains(page) && spells(current, &positional, *page)
            });
        Ok(held_page.map(|page| {
            (
                canonical,
                path::Captures {
                    page: Some(page),
                    ..captures
                },
            )
        }))
    }

    /// A write staged under the next token, empty, against `current`.
    fn stage(
        held: &mut Serving,
        current: &Current,
        path: String,
        captures: path::Captures,
        meaning: Write,
    ) -> StagedId {
        let token = held.next_token;
        held.next_token = held.next_token.saturating_add(1);
        let foreign_edits = held.foreign_edits;
        held.staged.insert(
            token,
            Staged {
                path,
                meaning,
                captures,
                generation: current.generation,
                foreign_edits,
                bytes: Vec::new(),
                touched: false,
                committed: false,
                filed: false,
                landed: None,
                revision: 0,
            },
        );
        StagedId(token)
    }

    /// Writes into a staged file at an offset, as `pwrite(2)` does.
    ///
    /// A gap is filled with zero bytes, which is what a sparse write to a real file produces; a
    /// caller that seeks past the end and writes has made a file that long.
    ///
    /// # Errors
    ///
    /// [`VfsError::NoSuchWrite`] for a token nothing answers to, [`VfsError::TooLarge`] past
    /// [`crate::Config::max_staged_bytes`], and [`VfsError::InFlightFull`] past
    /// [`crate::Config::max_staged_total`].
    pub fn write_at(&self, id: StagedId, offset: u64, bytes: &[u8]) -> Result<usize, VfsError> {
        let mut held = self.held();
        let serving = &mut *held;
        let ceiling = self.config.max_staged_bytes;
        let staged = serving
            .staged
            .get_mut(&id.0)
            .ok_or(VfsError::NoSuchWrite(id.0))?;
        // Past a `usize`'s width is the one refusal, and such an offset is past every ceiling.
        let from = usize::try_from(offset).map_err(|_| VfsError::TooLarge {
            path: staged.path.clone(),
            reached: usize::MAX,
            ceiling,
        })?;
        let end = from.saturating_add(bytes.len());
        if end > ceiling {
            return Err(VfsError::TooLarge {
                path: staged.path.clone(),
                reached: end,
                ceiling,
            });
        }
        let in_flight = Self::in_flight_after(
            &self.config,
            serving.staged_bytes,
            staged,
            end.max(staged.bytes.len()),
        )?;
        staged.touched = true;
        if staged.bytes.len() < end {
            staged.bytes.resize(end, 0);
        }
        staged
            .bytes
            .get_mut(from..end)
            .ok_or(VfsError::NoSuchWrite(id.0))?
            .copy_from_slice(bytes);
        staged.committed = false;
        staged.revision = staged.revision.saturating_add(1);
        serving.staged_bytes = in_flight;
        Ok(bytes.len())
    }

    /// Cuts a staged file to `length`, as `ftruncate(2)` does.
    ///
    /// # Errors
    ///
    /// [`VfsError::NoSuchWrite`], [`VfsError::TooLarge`] for a length past the ceiling, and
    /// [`VfsError::InFlightFull`] for one past what the mount may stage.
    pub fn truncate(&self, id: StagedId, length: u64) -> Result<(), VfsError> {
        let mut held = self.held();
        let serving = &mut *held;
        let ceiling = self.config.max_staged_bytes;
        let staged = serving
            .staged
            .get_mut(&id.0)
            .ok_or(VfsError::NoSuchWrite(id.0))?;
        let to = usize::try_from(length)
            .ok()
            .filter(|to| *to <= ceiling)
            .ok_or_else(|| VfsError::TooLarge {
                path: staged.path.clone(),
                reached: usize::try_from(length).unwrap_or(usize::MAX),
                ceiling,
            })?;
        let in_flight = Self::in_flight_after(&self.config, serving.staged_bytes, staged, to)?;
        staged.bytes.resize(to, 0);
        staged.touched = true;
        staged.committed = false;
        staged.revision = staged.revision.saturating_add(1);
        serving.staged_bytes = in_flight;
        Ok(())
    }

    /// What every write in flight would hold together once `staged` holds `length` bytes, or
    /// the refusal where that is past [`crate::Config::max_staged_total`] (review 2395's F18).
    fn in_flight_after(
        config: &crate::Config,
        in_flight: usize,
        staged: &Staged,
        length: usize,
    ) -> Result<usize, VfsError> {
        let reached = in_flight
            .saturating_sub(staged.bytes.len())
            .saturating_add(length);
        if reached > config.max_staged_total && length > staged.bytes.len() {
            return Err(VfsError::InFlightFull {
                path: staged.path.clone(),
                reached,
                ceiling: config.max_staged_total,
            });
        }
        Ok(reached)
    }

    /// Commits a staged write, which is the moment RFC 0003 section 5.4 names: a FUSE write
    /// buffers, and validation and commit happen on `flush`, whose error return reaches the
    /// application's `close()` — `release` reaches nobody, which is why it is only cleanup.
    ///
    /// A second `flush` with nothing written since the first does nothing and says so with the
    /// same answer, because the kernel issues one per `close(2)` and a file opened twice is
    /// closed twice. **A second `flush` with bytes written since the first replaces what the
    /// first filed** (ADR 4136): a descriptor's duplicate that closes before the writer has
    /// finished commits the file as it stood, and the writer's own `close` is where the whole
    /// file arrives — so an embedded file is filed again in one update that removes the copy
    /// this handle filed and files the whole one, and a description is set again. Pages are not
    /// inserted twice: that is refused by name.
    ///
    /// # Errors
    ///
    /// [`VfsError::NoSuchWrite`], [`VfsError::Changed`] where the document moved under the write,
    /// [`VfsError::InsertedAlready`] for pages a duplicate's `close` inserted already, and the
    /// worker's own — including [`crate::worker::WorkerError::Restricted`] and
    /// [`crate::worker::WorkerError::Unanswerable`], which are `CLAUDE.md` principle 3's two
    /// levels that do not proceed.
    pub fn flush(&self, id: StagedId) -> Result<Committed, VfsError> {
        let mut held = self.held();
        let mut until = None;
        loop {
            let update = match Self::asked(|| self.prepared(&mut held, id))? {
                Prepared::Nothing(committed) => return Ok(committed),
                Prepared::Update(update) => update,
            };
            let landed;
            (held, landed) = self.land(held, &update, &mut until);
            match landed {
                Landing::Done(committed) => {
                    if let Some(staged) = held.staged.get_mut(&id.0) {
                        // Bytes written while the commit waited for the document's lock are not in
                        // what it wrote, and the close that follows them files them.
                        staged.committed = staged.revision == update.revision;
                        staged.filed = true;
                        staged.landed = update.landed(&committed);
                    }
                    return Ok(committed);
                }
                // The document moved while the lock was waited for, and whose edit it was decides
                // what this write now means. That is what `prepared` asks of any write, so it is
                // asked again — and where another close of this handle committed it meanwhile, there
                // is nothing left to do.
                Landing::Moved { waited: true } => {}
                Landing::Moved { waited: false } => {
                    return Err(VfsError::Changed { path: update.path });
                }
                Landing::Failed(error) => return Err(error),
            }
        }
    }

    /// The update a `flush` of `id` is about to write, computed; or what it answers where there
    /// is nothing to write.
    fn prepared(&self, held: &mut Serving, id: StagedId) -> Result<Prepared, VfsError> {
        let (path, mut meaning, mut captures, generation, foreign_edits, touched, committed, filed) = {
            let staged = held.staged.get(&id.0).ok_or(VfsError::NoSuchWrite(id.0))?;
            (
                staged.path.clone(),
                staged.meaning,
                staged.captures.clone(),
                staged.generation,
                staged.foreign_edits,
                staged.touched,
                staged.committed,
                staged.filed,
            )
        };
        let mut current = self.current_in(held)?;
        // Nothing to do, twice over. `committed` is the second `close(2)` of a file the kernel
        // opened twice; `!touched` is a handle opened for writing that nobody wrote to or
        // truncated, which [`Staged::touched`] says is not a write at all. Both mark the write
        // done so that [`Vfs::release`] does not then announce an abandonment.
        if committed || !touched {
            if let Some(staged) = held.staged.get_mut(&id.0) {
                staged.committed = true;
            }
            return Ok(Prepared::Nothing(Committed {
                path,
                meaning,
                from: current.generation,
                to: current.generation,
                pages: current.pages,
                warnings: Vec::new(),
                unserved: None,
            }));
        }
        // A replacement filed once has put its pages where the page was, so filing again would
        // replace the first of them: the same double filing, for the same reason.
        if filed && matches!(meaning, Write::InsertPages | Write::ReplacePage) {
            return Err(VfsError::InsertedAlready { path });
        }
        // The file this handle filed at an earlier `flush`, which this one replaces.
        let mut supersedes = None;
        if current.generation != generation {
            // **Whose edit moved it decides, and so does what the name means.**
            //
            // A *foreign* edit is `ESTALE` without exception: RFC 0003 section 5.4 makes the
            // backing file the single source of truth, and committing over somebody else's
            // update could discard it. [`Staged::foreign_edits`] is how that question is asked
            // exactly, across any number of transitions.
            //
            // Our own commit is a different thing (ADR 0864): two writes in flight at once in a
            // single mount, or this handle's own earlier `flush`. What decides there is whether
            // the *name* still means what it meant. An embedded file's name and the information
            // dictionary are identities, so they still do. An insertion's ordinal is a
            // **position** — RFC 0003 section 5.2 keeps insertion positional (A1404) — so an
            // insertion staged before a commit that moved pages would land somewhere nobody asked
            // for, and it stays `ESTALE`.
            let rebasable = foreign_edits == held.foreign_edits
                && matches!(meaning, Write::EmbedFile | Write::SetInformation);
            if !rebasable {
                return Err(VfsError::Changed { path });
            }
            if filed && meaning == Write::EmbedFile {
                let name = captures
                    .name
                    .clone()
                    .ok_or_else(|| VfsError::NoSuchPath(path.clone()))?;
                supersedes = attachments(&current)?
                    .iter()
                    .find(|embedded| embedded.file_name == name)
                    .map(|embedded| embedded.ordinal);
            }
            // Re-asked rather than reused, so that every check `create` made — the name §7.7.4's
            // tree already holds above all — is made again against the generation this is about
            // to be committed to. Not for the file this handle filed itself, whose name is filed
            // because this handle filed it.
            if supersedes.is_none() {
                let (fresh_route, fresh_captures) = Self::locate_for_write(&current, &path)?;
                meaning = fresh_route.write.on_write;
                captures = fresh_captures;
            }
            if let Some(staged) = held.staged.get_mut(&id.0) {
                staged.meaning = meaning;
                staged.captures = captures.clone();
                staged.generation = current.generation;
            }
        }
        let missing = || VfsError::NoSuchPath(path.clone());
        let target = match meaning {
            Write::InsertPages => Target::Pages(captures.page.ok_or_else(missing)?),
            Write::ReplacePage => Target::Replaced(captures.page.ok_or_else(missing)?),
            Write::EmbedFile => Target::File(captures.name.clone().ok_or_else(missing)?),
            Write::SetInformation => Target::Information,
            // `create` refused every other mapping before a byte was accepted, so this is a row
            // that changed under a staged write rather than a caller's mistake.
            Write::DeletePage | Write::RemoveAttachment | Write::Refused(_) => {
                return Err(refusal_for(&path, Verb::Write)?.into());
            }
        };
        // The bytes are moved into the question and back out of it, not copied: a staged write
        // may hold [`crate::Config::max_staged_bytes`], and a copy would hold it twice at the
        // moment the worker holds it a third time (review 2395's F18). They go back whatever
        // the outcome, because a refused `flush` leaves the write in flight for the next.
        let bytes = held
            .staged
            .get_mut(&id.0)
            .map_or_default(|staged| std::mem::take(&mut staged.bytes));
        let mut steps = Vec::with_capacity(2);
        if let Some(ordinal) = supersedes {
            steps.push(Query::Detach { ordinal });
        }
        steps.push(target.query(bytes, self.config.language.clone()));
        let moves = target_moves(&steps);
        let computed = self.computed(held, &mut current, &steps);
        let bytes = steps.pop().map_or_default(Target::bytes_of);
        let revision = held.staged.get_mut(&id.0).map_or_default(|staged| {
            staged.bytes = bytes;
            staged.revision
        });
        let (bytes, warnings) = computed?;
        Ok(Prepared::Update(Update {
            current,
            path,
            meaning,
            moves,
            bytes,
            warnings,
            revision,
        }))
    }

    /// Drops a staged write.
    ///
    /// `Some` where it was never committed, which is a write that did not happen: the document
    /// is byte for byte what it was, and [`Abandoned::sentence`] is what a face logs so that the
    /// name its listing showed is explained rather than discovered.
    pub fn release(&self, id: StagedId) -> Option<Abandoned> {
        let mut held = self.held();
        let staged = held.staged.remove(&id.0)?;
        held.staged_bytes = held.staged_bytes.saturating_sub(staged.bytes.len());
        (!staged.committed).then(|| Abandoned {
            path: staged.path,
            size: u64::try_from(staged.bytes.len()).unwrap_or(u64::MAX),
            meaning: staged.meaning,
            filed: staged.filed || staged.landed.is_some(),
        })
    }

    /// Lets go of a write's bytes and keeps its token, for a face whose file outlives its close:
    /// what is written to the token after this replaces what the write filed.
    ///
    /// A kernel's file handle is gone with its last close. Windows' projection keeps the file, and
    /// a program that opens it again and writes is writing the same file, whose first close is in
    /// the document already. So the write stays in the mount, holding nothing, shown by no listing
    /// and abandoned by no [`Vfs::release`], until it is written to again (ADR 10482):
    ///
    /// - an embedded file and the information dictionary are filed again, as after a duplicate's
    ///   close (ADR 4136);
    /// - a page is replaced where this write put it, bound to that position in the generation it
    ///   left, so a document anybody has changed since is [`VfsError::Changed`];
    /// - several pages stay refused as [`VfsError::InsertedAlready`]: no verb replaces a run of
    ///   them;
    /// - a write that was refused is written as if for the first time.
    ///
    /// # Errors
    ///
    /// [`VfsError::NoSuchWrite`].
    pub fn rest(&self, id: StagedId) -> Result<(), VfsError> {
        let mut held = self.held();
        let serving = &mut *held;
        let staged = serving
            .staged
            .get_mut(&id.0)
            .ok_or(VfsError::NoSuchWrite(id.0))?;
        serving.staged_bytes = serving.staged_bytes.saturating_sub(staged.bytes.len());
        staged.bytes = Vec::new();
        staged.touched = false;
        staged.committed = true;
        staged.revision = staged.revision.saturating_add(1);
        if let Some(Landed { at, count: 1, to }) = staged.landed {
            staged.meaning = Write::ReplacePage;
            staged.captures.page = Some(at);
            staged.generation = to;
            staged.filed = false;
        }
        Ok(())
    }

    /// A handle onto a write in flight at this path, where there is one.
    ///
    /// The generation is the one the write was created against, which is what makes the property
    /// RFC 0003 section 5.4 states hold for a staged file too: what a reader is handed is one
    /// generation's worth of bytes and never a splice.
    pub(crate) fn staged_at(&self, path: &str) -> Option<Handle> {
        let canonical = canonical_path(path).ok()?;
        let held = self.held();
        let staged = held
            .staged
            .values()
            .find(|staged| !staged.committed && staged.path == canonical)?;
        Some(Handle {
            path: canonical,
            generation: staged.generation,
            bytes: Arc::from(staged.bytes.as_slice()),
        })
    }

    /// The writes in flight, as a listing shows them.
    #[must_use]
    pub fn pending(&self) -> Vec<Pending> {
        self.held()
            .staged
            .iter()
            .filter(|(_, staged)| !staged.committed)
            .map(|(token, staged)| Pending {
                id: StagedId(*token),
                path: staged.path.clone(),
                size: u64::try_from(staged.bytes.len()).unwrap_or(u64::MAX),
                meaning: staged.meaning,
            })
            .collect()
    }

    /// Deleting a path.
    ///
    /// **Not staged, because a deletion has no bytes**: `unlink(2)` is one call and this is one
    /// transaction, so it validates and commits together and its error is the caller's own.
    ///
    /// # Errors
    ///
    /// [`VfsError::Refused`] where the layout refuses the deletion, [`VfsError::NoSuchPath`],
    /// and the worker's own.
    pub fn remove(&self, path: &str) -> Result<Committed, VfsError> {
        let mut held = self.held();
        // Asked again, where it must be, without letting go of the mount: a listing in between
        // would renumber the names, and the page deleted would be another one.
        let update = Self::asked(|| self.removal(&mut held, path))?;
        let (held, landed) = self.land(held, &update, &mut None);
        drop(held);
        match landed {
            Landing::Done(committed) => Ok(committed),
            // Never computed again after a wait, for the same reason: the page was decided when it
            // was asked for.
            Landing::Moved { .. } => Err(VfsError::Changed { path: update.path }),
            Landing::Failed(error) => Err(error),
        }
    }

    /// The update a deletion of `path` is about to write, computed.
    fn removal(&self, held: &mut Serving, path: &str) -> Result<Update, VfsError> {
        let mut current = self.current_in(held)?;
        // A name under `pages/` is the page the last listing showed under it (A1404), so a
        // selection deleted one name at a time deletes the pages that were selected.
        let canonical = Self::as_listed(held, &current, &canonical_path(path)?)?;
        let (route, captures) =
            locate_in(&current, &canonical, &self.config.resolutions, &self.cache)?;
        let query = match route.write.on_delete {
            Write::DeletePage => Query::DeletePage {
                page: captures
                    .page
                    .ok_or_else(|| VfsError::NoSuchPath(canonical.clone()))?,
            },
            // The file's place in the worker's inventory, which is the identity the listed name
            // was made from: the document's own name may be shared by two files, and a removal
            // asked by it would take out whichever the tree files first (review 2395's F01).
            Write::RemoveAttachment => {
                let listed = captures
                    .name
                    .clone()
                    .ok_or_else(|| VfsError::NoSuchPath(canonical.clone()))?;
                Query::Detach {
                    ordinal: attachments(&current)?
                        .iter()
                        .find(|embedded| embedded.file_name == listed)
                        .map(|embedded| embedded.ordinal)
                        .ok_or_else(|| VfsError::NoSuchPath(canonical.clone()))?,
                }
            }
            Write::InsertPages
            | Write::ReplacePage
            | Write::EmbedFile
            | Write::SetInformation
            | Write::Refused(_) => {
                return Err(refusal_for(&canonical, Verb::Delete)?.into());
            }
        };
        let steps = [query];
        let moves = target_moves(&steps);
        let (bytes, warnings) = self.computed(held, &mut current, &steps)?;
        Ok(Update {
            current,
            path: canonical,
            meaning: route.write.on_delete,
            moves,
            bytes,
            warnings,
            revision: 0,
        })
    }

    /// Puts `update` over the document: checks §7.5.6's property, replaces the file, and steps
    /// the generation on, under the lock the caller hands over and gets back.
    ///
    /// **The lock is let go for one thing: while another program holds the document's own**
    /// ([`Backing::until_free`](crate::generation::Backing::until_free)). Nothing has been written
    /// then, and the update is still an update of the generation it was computed from or it is
    /// not written at all, so a listing or a read in between sees the document as it is. `until`
    /// is when the waiting ends, set by the first wait and shared by every one after it.
    fn land<'mount>(
        &'mount self,
        mut held: MutexGuard<'mount, Serving>,
        update: &Update,
        until: &mut Option<Instant>,
    ) -> (MutexGuard<'mount, Serving>, Landing) {
        let mut waited = false;
        loop {
            // The generation the worker computed from is the one the file must still be, checked
            // under whatever exclusion the backing holds across the replacement (review 2395's
            // F02).
            let refused = match self.backing.commit_over(
                &update.current.generation,
                &update.bytes,
                &|original| check_appended(original, &update.bytes),
            ) {
                Ok(()) => {
                    let committed = self.landed(&mut held, update);
                    return (held, Landing::Done(committed));
                }
                Err(refused) => refused,
            };
            let error = match refused {
                CommitError::Held => {
                    let until = *until.get_or_insert_with(|| {
                        let now = Instant::now();
                        now.checked_add(self.config.lock_wait).unwrap_or(now)
                    });
                    drop(held);
                    let free = self.backing.until_free(until);
                    held = self.held();
                    waited = true;
                    match free {
                        Ok(true) if Instant::now() < until => continue,
                        Ok(_) => VfsError::Held {
                            path: update.path.clone(),
                            waited: self.config.lock_wait,
                        },
                        Err(error) => self.backing_refused(error),
                    }
                }
                CommitError::Moved => return (held, Landing::Moved { waited }),
                CommitError::Refused(sentence) => VfsError::Worker(WorkerError::Refused(sentence)),
                CommitError::Unkept(unkept) => VfsError::Unkept(unkept),
                CommitError::Io(error) => self.backing_refused(error),
            };
            return (held, Landing::Failed(error));
        }
    }

    /// The file system's `error`, with the document it is about.
    fn backing_refused(&self, error: std::io::Error) -> VfsError {
        VfsError::Backing {
            document: self.backing.describe(),
            error,
        }
    }

    /// What follows a replacement that has happened: the next generation, and the names that
    /// moved.
    fn landed(&self, held: &mut Serving, update: &Update) -> Committed {
        let Update {
            current,
            path,
            meaning,
            moves,
            ..
        } = update;
        let mut warnings = update.warnings.clone();
        let from = current.generation;
        let foreign_before = held.foreign_edits;
        // The old generation goes now and the new one is built before the lock is let go, so no
        // operation can see a tree that belongs to neither — and `ours` is what makes the next
        // one `Provenance::Ours` rather than looking like somebody else's edit.
        held.current = None;
        let (to, next) = match self.backing.generation() {
            Ok(written) => {
                held.ours = OwnKey::Read(written);
                (written, self.current_in(held))
            }
            // The key is the first thing read back, and its error is reported like any other
            // failure to read the new file: `ours` then records that no key is known to be this
            // tree's (ADR 6509).
            Err(error) => {
                held.ours = OwnKey::Unread;
                (from, Err(self.backing_refused(error)))
            }
        };
        let next = match next {
            Ok(next) => next,
            // **The document has changed, and that is what is reported** (review 2395's F13):
            // the replacement above is the commit, so an error from here on would tell
            // `close(2)` that a write which landed did not, and a second `flush` would apply it
            // again. What failed is reading the new file back — its key, a worker that could not
            // be started, a count that could not be read — and `ours` stays as the commit left
            // it, so the next operation knows the key read back for this tree's own, and says
            // so where none could be read.
            Err(error) => {
                let counted = if held.ours == OwnKey::Unread {
                    ", as another program's edit, because the key this write left could not be \
                     read"
                } else {
                    ""
                };
                let sentence = format!(
                    "the update was written to the document, and reading the document back \
                     failed: {error}; the next operation reads it again{counted}"
                );
                if held.foreign_edits == foreign_before {
                    match moves {
                        Moves::Deleted(page) => held.page_deleted(current, *page),
                        // How many pages arrived is what the unread file would say, so the names
                        // under `pages/` become positions now rather than follow a guess.
                        Moves::Inserted(_) | Moves::Replaced(_) => held.renumbered(),
                        Moves::Nothing => {}
                    }
                }
                warnings.push(sentence.clone());
                return Committed {
                    path: path.clone(),
                    meaning: *meaning,
                    from,
                    to,
                    pages: current.pages,
                    warnings,
                    unserved: Some(sentence),
                };
            }
        };
        // The names under `pages/` follow the pages this edit moved, until the next listing
        // (A1404). A generation that arrived as somebody else's has ended the binding already.
        if held.foreign_edits == foreign_before {
            match moves {
                Moves::Deleted(page) => held.page_deleted(current, *page),
                Moves::Inserted(at) => {
                    held.pages_inserted(current, *at, next.pages.saturating_sub(current.pages));
                }
                // The first carried page takes the replaced page's name and position, and the
                // rest push everything after it on by one each.
                Moves::Replaced(page) => held.pages_inserted(
                    current,
                    page.saturating_add(1),
                    next.pages
                        .saturating_sub(current.pages.saturating_sub(1))
                        .saturating_sub(1),
                ),
                Moves::Nothing => {}
            }
        }
        Committed {
            path: path.clone(),
            meaning: *meaning,
            from,
            to: next.generation,
            pages: next.pages,
            warnings,
            unserved: None,
        }
    }

    /// The updated document `steps` make, each step computed over the one before.
    ///
    /// One step is the common case and is asked of the generation's own worker. A second step
    /// is computed over the first's output, which no generation holds and nothing serves, so it
    /// is asked of a worker of its own over those bytes, for that one question — and the result
    /// is still one update of the document as it is on disk, appended after it, which is what
    /// [`check_appended`] holds the commit to.
    ///
    /// Where the generation's worker ended under a reader's question before this one reached it,
    /// `current` becomes the same generation with a new worker and the step is asked of that:
    /// under the lock the caller holds, so that nothing the update was decided from has moved.
    fn computed(
        &self,
        held: &mut Serving,
        current: &mut Arc<Current>,
        steps: &[Query],
    ) -> Result<(Vec<u8>, Vec<String>), VfsError> {
        let mut warnings = Vec::new();
        let mut written: Option<Vec<u8>> = None;
        for step in steps {
            let answer = match written.take() {
                None => Self::asked(|| {
                    let asked = current.ask(step);
                    if matches!(asked, Err(VfsError::Worker(WorkerError::NotAsked))) {
                        let again = self.current_in(held)?;
                        if again.generation != current.generation {
                            return Err(VfsError::Rewritten {
                                document: self.backing.describe(),
                            });
                        }
                        *current = again;
                    }
                    asked
                })?,
                Some(previous) => Consenting::new(
                    self.workers.spawn(
                        pdf_syntax::FileBytes::from(previous),
                        self.password.as_ref(),
                        self.config.policy,
                        self.config.budget,
                    )?,
                    Arc::clone(&self.questions),
                )
                .ask(step)?,
            };
            let Answer::Written {
                bytes,
                warnings: said,
            } = answer
            else {
                return Err(VfsError::Worker(mismatch(&answer, "an updated document")));
            };
            warnings.extend(said);
            written = Some(bytes);
        }
        let bytes = written
            .ok_or_else(|| VfsError::Worker(mismatch(&Answer::Absent, "an updated document")))?;
        Ok((bytes, warnings))
    }

    /// The row a path names, for a **write** — which admits two paths a read does not.
    ///
    /// A `pages/NNNN.pdf` one past the last page, because RFC 0003 section 5.2 makes an ordinal a
    /// position and appending is inserting at the position after the end; and an
    /// `attachments/NAME` the document does not file, because that is what embedding a file *is*.
    /// Everything else is the read's own answer.
    pub(crate) fn locate_for_write(
        current: &Current,
        path: &str,
    ) -> Result<(&'static Route, path::Captures), VfsError> {
        let missing = || VfsError::NoSuchPath(path.to_owned());
        let (route, captures) = path::resolve(path).ok_or_else(missing)?;
        match route.write.on_write {
            Write::InsertPages => {
                let page = captures.page.ok_or_else(missing)?;
                // One past the end appends; nothing further out is a position, and a listing
                // never showed it.
                if page == 0 || page > current.pages.saturating_add(1) {
                    return Err(missing());
                }
                if !spells(current, path, page) {
                    return Err(missing());
                }
            }
            Write::EmbedFile => {
                let name = captures.name.clone().ok_or_else(missing)?;
                // The tree lists an embedded file under a name a directory can hold, and a read
                // is looked up by that name; a file filed under a name the listing would show
                // differently is a file `ls` could not name. So the two have to agree, and a
                // name that would be changed is refused rather than quietly renamed.
                if safe_name(&name) != name {
                    return Err(VfsError::Unnameable {
                        path: path.to_owned(),
                        detail: format!(
                            "§7.7.4's tree would file this as {:?}, which is not the name asked \
                             for; a directory cannot hold every byte a name tree can",
                            safe_name(&name)
                        ),
                    });
                }
                if attachments(current)?
                    .iter()
                    .any(|embedded| embedded.file_name == name)
                {
                    return Err(VfsError::AlreadyFiled {
                        path: path.to_owned(),
                    });
                }
            }
            Write::SetInformation => {}
            Write::DeletePage
            | Write::ReplacePage
            | Write::RemoveAttachment
            | Write::Refused(_) => {
                return Err(refusal_for(path, Verb::Write)?.into());
            }
        }
        Ok((route, captures))
    }

    /// Creating a directory.
    ///
    /// # Errors
    ///
    /// As [`Vfs::write`]; every directory in this tree is the document's own shape.
    pub fn create_directory(&self, path: &str) -> Result<(), VfsError> {
        let _ = canonical_path(path)?;
        Err(Refused::ByDesign {
            path: path.to_owned(),
            reason: Reason::LayoutIsNotWritable,
        }
        .into())
    }

    /// Renaming within the tree.
    ///
    /// **Refused outright and not merely unbuilt**, which is RFC 0003 section 5.3's first
    /// refusal: "\[r]ename semantics under position-names are ambiguous (is `mv 0007 0002` 'before
    /// old 0002' or 'become new 0002'?), and a file manager's drag-reorder emits rename storms
    /// this tree cannot make atomic."
    ///
    /// # Errors
    ///
    /// Always [`Refused::ByDesign`] with [`Reason::ReorderIsAmbiguous`].
    pub fn rename(&self, from: &str, to: &str) -> Result<(), VfsError> {
        Err(Refused::ByDesign {
            path: format!("{from} -> {to}"),
            reason: Reason::ReorderIsAmbiguous,
        }
        .into())
    }
}

/// A write computed and not yet written.
struct Update {
    /// The generation it was computed from, which the document must still be.
    current: Arc<Current>,
    /// The path that was written or deleted.
    path: String,
    /// What the write means.
    meaning: Write,
    /// Which pages it moves.
    moves: Moves,
    /// The whole updated document.
    bytes: Vec<u8>,
    /// What the worker said on the way.
    warnings: Vec<String>,
    /// [`Staged::revision`] of the bytes it was computed from.
    revision: u64,
}

impl Update {
    /// The pages this update put into the document, where it put any and the document it made
    /// could be read back.
    fn landed(&self, committed: &Committed) -> Option<Landed> {
        let (at, had) = match self.moves {
            Moves::Inserted(at) => (at, self.current.pages),
            Moves::Replaced(page) => (page, self.current.pages.saturating_sub(1)),
            Moves::Deleted(_) | Moves::Nothing => return None,
        };
        committed.unserved.is_none().then(|| Landed {
            at,
            count: committed.pages.saturating_sub(had),
            to: committed.to,
        })
    }
}

/// Which pages an update moves, for the names under `pages/`.
#[derive(Debug, Clone, Copy)]
enum Moves {
    /// This page is gone.
    Deleted(usize),
    /// Pages arrived at this position.
    Inserted(usize),
    /// Pages arrived in place of this one.
    Replaced(usize),
    /// None.
    Nothing,
}

/// Which pages the last of `steps` moves.
fn target_moves(steps: &[Query]) -> Moves {
    match steps.last() {
        Some(Query::DeletePage { page }) => Moves::Deleted(*page),
        Some(Query::InsertPages { at, .. }) => Moves::Inserted(*at),
        Some(Query::ReplacePage { page, .. }) => Moves::Replaced(*page),
        _ => Moves::Nothing,
    }
}

/// What a `flush` found to do.
enum Prepared {
    /// Nothing, and this is its answer.
    Nothing(Committed),
    /// This.
    Update(Update),
}

/// What became of an update.
enum Landing {
    /// It is the document.
    Done(Committed),
    /// The document is no longer the one it was computed from; nothing was written.
    Moved {
        /// Whether the mount's lock was let go in between, so that the edit may be this mount's
        /// own.
        waited: bool,
    },
    /// It was not written.
    Failed(VfsError),
}

/// What a staged write files, decided before its bytes are moved into the question.
enum Target {
    /// Pages inserted at this position.
    Pages(usize),
    /// The page at this position replaced by the written document's pages.
    Replaced(usize),
    /// An embedded file under this name.
    File(String),
    /// The information dictionary.
    Information,
}

impl Target {
    /// The question that files `bytes`, typed by a person in `language` where the host states
    /// one.
    fn query(self, bytes: Vec<u8>, language: Option<String>) -> Query {
        match self {
            Self::Pages(at) => Query::InsertPages {
                at,
                document: bytes,
            },
            Self::Replaced(page) => Query::ReplacePage {
                page,
                document: bytes,
            },
            Self::File(name) => Query::Attach { name, bytes },
            Self::Information => Query::SetInformation {
                json: bytes,
                language,
            },
        }
    }

    /// The bytes [`Target::query`] moved into `query`, moved back out.
    fn bytes_of(query: Query) -> Vec<u8> {
        match query {
            Query::InsertPages { document, .. } | Query::ReplacePage { document, .. } => document,
            Query::Attach { bytes, .. } => bytes,
            Query::SetInformation { json, .. } => json,
            _ => Vec::new(),
        }
    }
}

/// ISO 32000-2 §7.5.6, checked against the file rather than trusted:
///
/// > When updating a PDF file incrementally, changes shall be appended to the end of the
/// > file, leaving its original contents intact.
///
/// So the document the worker computed begins with the document on disk, byte for byte, and
/// the broker can say so **without reading either as a PDF** — which is what keeps this on
/// its side of RFC 0003 section 6's line. A worker that answered with anything else has
/// either been compromised or has a defect, and either way its answer is not written. The
/// backing calls it with the document as it is under the commit's exclusion, which is the
/// moment the answer is true at.
fn check_appended(original: &pdf_syntax::FileBytes, bytes: &[u8]) -> Result<(), String> {
    // The one check every host makes of a worker's update (ADR 4039).
    confined_transport::untrusted::appended(original.len(), |range| original.read(range), bytes)
        .map_err(|refusal| format!("{refusal}; nothing was written"))
}
