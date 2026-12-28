//! The mount's lifetime: which generation is being served, and what the mount has done since it
//! opened.
//!
//! RFC 0003 section 5.4's rule lives in [`Vfs::current`] and every public operation of the other
//! modules begins with it. The counters beside it ([`Vfs::generated`], [`Vfs::questions`],
//! [`Vfs::asked_twice`], [`Vfs::forgotten`]) are the instruments a gate reads to say that
//! something was not done again.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::commit::{OwnKey, Provenance};
use crate::consent::{Consenting, Questions};
use crate::error::VfsError;
use crate::generation::{Generation, Snapshot, Witness};
use crate::worker::{Answer, Query, Worker, WorkerError};
use crate::{Current, Serving, Unopened, Vfs, mismatch};

/// The most pages a worker can honestly count.
///
/// ISO 32000-2 §7.7.3.2's tree is walked by `pdf_model` under its own ceiling of 2^20 nodes
/// visited (`MAX_NODES_VISITED`, private there and restated here as `pdf_transform::update`
/// restates it), so no document read by this build has more pages than that; a worker that says
/// otherwise is not describing a document.
pub(crate) const MAX_PAGES: usize = 1 << 20;

/// How many times an operation is begun again because its worker ended under another question.
///
/// A choice: a face has a handful of threads, and one of them needs this at most once for each
/// question the others are stuck in.
const REASKED: usize = 8;

impl Vfs {
    /// Which generation is being served, building it where nothing has been read yet.
    ///
    /// **This is RFC 0003 section 5.4's rule and every public operation begins with it**: the
    /// backing is asked for its key, and a key that differs from the one being served throws the
    /// generation away — the worker, the inventories and every cached output. A stale answer here
    /// is not a slow answer, it is a wrong one.
    ///
    /// # Errors
    ///
    /// [`VfsError::Backing`] where the file cannot be stat'd or opened, and [`VfsError::Worker`]
    /// where a worker cannot be started or the page count cannot be read.
    pub(crate) fn current(&self) -> Result<Arc<Current>, VfsError> {
        let mut held = self.held();
        self.current_in(&mut held)
    }

    /// The lock over everything a commit changes.
    pub(crate) fn held(&self) -> std::sync::MutexGuard<'_, Serving> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// [`Vfs::current`], with the lock already held — which is what a commit needs, because the
    /// old generation, the write and the new generation are one transaction.
    pub(crate) fn current_in(&self, held: &mut Serving) -> Result<Arc<Current>, VfsError> {
        let generation = self
            .backing
            .generation()
            .map_err(|error| VfsError::Backing {
                document: self.backing.describe(),
                error,
            })?;
        // **Two questions, and both have to be `yes`.** The key is RFC 0003 section 5.4's rule; the
        // second is RFC 0003 section 6's — a confined worker is killable by design, and one the
        // kernel has ended answers `false` for ever after. Asking it again would produce a second,
        // stranger error about a closed descriptor, so the generation is thrown away and the next
        // operation starts a fresh worker over the same file. `InProcess` is always alive, so this
        // costs the unconfined path an atomic load.
        if let Some(current) = held.current.as_ref()
            && current.generation == generation
            && current.worker.is_alive()
        {
            return Ok(Arc::clone(current));
        }
        if let Some(Unopened {
            generation: refused,
            ended,
            after,
            working,
        }) = held.unopened
        {
            if refused == generation && ended.elapsed() < after {
                return Err(WorkerError::Overran { after, working }.into());
            }
            held.unopened = None;
        }
        // The key just read decided that a generation is to be built; the key the generation is
        // *labelled* with is the one read with its bytes, from one open, so that a replacement
        // landing in between cannot label new bytes with the old key (review 2395's F17).
        let Snapshot {
            generation,
            bytes,
            witness,
        } = self.backing.snapshot().map_err(|error| VfsError::Backing {
            document: self.backing.describe(),
            error,
        })?;
        let opened = self
            .workers
            .spawn(
                bytes,
                self.password.as_ref(),
                self.config.policy,
                self.config.budget,
            )
            .map(|worker| Consenting::new(worker, Arc::clone(&self.questions)))
            .and_then(|worker| {
                let counted = worker.ask(&Query::PageCount)?;
                Ok((worker, counted))
            });
        if let Err(WorkerError::Overran { after, working }) = opened {
            held.unopened = Some(Unopened {
                generation,
                ended: Instant::now(),
                after,
                working,
            });
        }
        let (worker, counted) = settled(&witness, generation, opened, || self.backing.describe())?;
        let pages = match counted {
            Answer::Count(pages) => pages,
            other => return Err(VfsError::Worker(mismatch(&other, "count"))),
        };
        // RFC 0003 section 6's worker is hostile by design, and this number sizes every
        // per-page structure the broker builds — the `pages/` binding, a listing's names — so it
        // is bounded here, where it is read, and not where the first of those is built (review
        // 2395's F16).
        if pages > MAX_PAGES {
            return Err(VfsError::Worker(WorkerError::Declined {
                subject: self.backing.describe(),
                detail: format!(
                    "the worker claimed {pages} pages, and no page tree this build reads can \
                     reach more than {MAX_PAGES}"
                ),
            }));
        }
        // Before anything of the new generation is answered, everything of the old one is
        // forgotten. In this order, so that no window exists in which a caller could be handed
        // an entry keyed by a generation the document no longer has.
        self.cache.retain(generation);
        // Whose edit this is. `ours` is set by [`Vfs::flush`] under this same lock, so the only
        // way a generation is `Ours` is that this tree wrote the key that produced it and read it
        // back; a key that arrived any other way is somebody else's, whether or not a write of
        // ours ever happened. After a write of ours whose key could not be read, no key can be
        // told from one another program's edit left after it, and an edit counted as foreign
        // makes a write staged before it `ESTALE` where one counted as ours would rebase that
        // write over it (ADR 6509).
        let provenance = match std::mem::take(&mut held.ours) {
            OwnKey::Absent if held.current.is_none() => Provenance::Opened,
            OwnKey::Read(ours) if ours == generation => Provenance::Ours,
            OwnKey::Absent | OwnKey::Read(_) | OwnKey::Unread => {
                held.foreign_edits = held.foreign_edits.saturating_add(1);
                Provenance::Foreign
            }
        };
        let current = Arc::new(Current {
            generation,
            witness,
            document: self.backing.describe(),
            worker,
            pages,
            attachments: Mutex::new(None),
            metadata: Mutex::new(None),
            provenance,
            max_entries: self.config.max_entries,
        });
        held.current = Some(Arc::clone(&current));
        Ok(current)
    }

    /// The document's generation key as the file states it now, for a face that watches for a
    /// change.
    ///
    /// It asks the file and nothing else: no worker is started and the mount's lock is not taken,
    /// so a watcher sees a change while a commit or a slow question is under way, and never makes
    /// anybody wait. [`Vfs::generation`] is the one being served.
    ///
    /// # Errors
    ///
    /// [`VfsError::Backing`] where the file cannot be stat'd or read.
    pub fn key(&self) -> Result<Generation, VfsError> {
        self.backing
            .generation()
            .map_err(|error| VfsError::Backing {
                document: self.backing.describe(),
                error,
            })
    }

    /// `operation`, done again where a question of it was never asked because the worker ended
    /// under another one ([`WorkerError::NotAsked`]).
    ///
    /// The operation begins again at [`Vfs::current`], which starts a new worker. As many times
    /// as [`REASKED`] and then the refusal is the answer: each time some other question has had
    /// all its time in between.
    pub(crate) fn asked<T>(
        mut operation: impl FnMut() -> Result<T, VfsError>,
    ) -> Result<T, VfsError> {
        for _ in 0..REASKED {
            match operation() {
                Err(VfsError::Worker(WorkerError::NotAsked)) => {}
                answered => return answered,
            }
        }
        operation()
    }

    /// How many virtual files this tree has produced the bytes of, since it opened.
    ///
    /// Monotonic, and the counterpart to what the cache holds: see [`Vfs::generated`]'s field.
    #[must_use]
    pub fn generated(&self) -> u64 {
        self.generated.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// What this mount has asked its workers, over every generation it has served.
    ///
    /// **The cost instrument**, and [`Questions::repeated`] is the number a floor is made of.
    /// It asks nothing of any worker and builds no generation: a mount that has answered nothing
    /// yet has asked nothing, and says so.
    #[must_use]
    pub fn questions(&self) -> Questions {
        self.questions.questions()
    }

    /// Which subjects the worker was asked about twice after answering, each named once.
    ///
    /// What [`Questions::repeated`] counts, said rather than totalled — so a gate that fails on
    /// the count can name the generator that ran twice instead of leaving the next round to find
    /// it. Bounded by the layout, like the map behind it.
    #[must_use]
    pub fn asked_twice(&self) -> Vec<String> {
        self.questions
            .twice
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// How many generated outputs the cache has stopped holding within a generation.
    ///
    /// The ceiling [`Questions::repeated`] is honestly allowed: `Cache`'s own field says why, and
    /// `doc/todo/58` §5 is where the floor built on the pair is recorded.
    #[must_use]
    pub fn forgotten(&self) -> u64 {
        self.cache.forgotten()
    }

    /// Whose edit produced the generation being served.
    ///
    /// # Errors
    ///
    /// As [`Vfs::list`].
    pub fn provenance(&self) -> Result<Provenance, VfsError> {
        Ok(self.current()?.provenance)
    }

    /// The generation being served right now, for a face that wants to report it.
    ///
    /// # Errors
    ///
    /// As [`Vfs::list`].
    pub fn generation(&self) -> Result<Generation, VfsError> {
        Ok(self.current()?.generation)
    }

    /// How many pages the document has.
    ///
    /// # Errors
    ///
    /// As [`Vfs::list`].
    pub fn pages(&self) -> Result<usize, VfsError> {
        Ok(self.current()?.pages)
    }
}

impl Current {
    /// The worker's answer to `query`, **served only where the bytes it was read from are still
    /// this generation's** (review 2395's F17, [`Witness`]).
    ///
    /// Every question this crate asks a generation's worker goes through here, so no call site
    /// can forget the check. It costs one `fstat(2)` and one read of the file's last
    /// [`crate::generation::TAIL`] bytes per question, against a question that crosses a process
    /// boundary and parses the document.
    ///
    /// # Errors
    ///
    /// The worker's, and [`VfsError::Rewritten`] where the document was written into while the
    /// worker read it.
    pub(crate) fn ask(&self, query: &Query) -> Result<Answer, VfsError> {
        settled(
            &self.witness,
            self.generation,
            self.worker.ask(query),
            || self.document.clone(),
        )
    }
}

/// `answer`, unless `witness` says the bytes moved while it was read.
///
/// Asked whether the answer is an error or not: a worker that failed because the bytes changed
/// under it has failed *because of* the rewrite, and the rewrite is the true answer.
fn settled<T>(
    witness: &Witness,
    generation: Generation,
    answer: Result<T, WorkerError>,
    document: impl FnOnce() -> String,
) -> Result<T, VfsError> {
    match witness.still(&generation) {
        Ok(true) => Ok(answer?),
        Ok(false) => Err(VfsError::Rewritten {
            document: document(),
        }),
        Err(error) => Err(VfsError::Backing {
            document: document(),
            error,
        }),
    }
}
