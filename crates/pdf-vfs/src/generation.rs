//! The generation key, and the backing file it is asked of.
//!
//! RFC 0003 section 5.4 states the rule this module exists for: "\[t]he backing file is the single
//! source of truth, and it can change three ways: our own committed write, another program's
//! incremental update, or a full rewrite", so "\[e]very operation validates the key before
//! answering; a changed key rebuilds the virtual tree". That is a **correctness** requirement
//! rather than a nicety — a generation served after the document changed is a wrong answer, and
//! it is wrong silently, which is the worst shape a wrong answer takes.
//!
//! # The three components, and why the third one is there
//!
//! Modification time and size are the cheap two and they are not enough on their own: a file
//! system's timestamp granularity is coarser than a program's edit, and an incremental update
//! that replaces one object with another of the same length changes neither number. The third is
//! ISO 32000-2 §7.5.5's own offset:
//!
//! > The two preceding lines shall contain, one per line and in order, the keyword startxref and
//! > the byte offset in the decoded stream from the beginning of the PDF file to the beginning of
//! > the xref keyword in the last cross-reference section.
//!
//! §7.5.6 makes every update append "a cross-reference section" and a trailer of its own, so the
//! offset the last `startxref` names is different after every update this program or any other
//! makes. Reading it is a **bounded scan of the file's tail for a keyword** and not a parse: the
//! clause puts the line second from the end, this reads [`TAIL`] bytes and takes the last
//! occurrence, and a file that does not state one answers `None` — which is itself a stable
//! component, since a rebuilt document does not acquire one by being read again.
//!
//! # Where this sits in RFC 0003 section 6's posture
//!
//! On the **broker's** side. The frontends and the core "never parse PDF bytes", and this does
//! not: it stats a file and looks for an ASCII keyword in a fixed-size window. Everything that
//! reads the document as a document is behind [`crate::worker::Worker`].

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pdf_syntax::FileBytes;

use crate::replace;
pub use crate::replace::Unkept;

/// How many bytes of the file's end are searched for the last `startxref`.
///
/// ISO 32000-2 §7.5.5 puts the keyword two lines from the end, so a well-formed file needs a few
/// dozen. The window is larger because a real file may carry trailing white space, a second
/// `%%EOF`, or a producer's comment after it; it is *fixed* because this is a key and not a
/// recovery — a document whose `startxref` is further back than this answers `None` and is then
/// keyed on its other two components, which is a weaker key and never a wrong one.
pub const TAIL: u64 = 4096;

/// What a document is, for the purpose of deciding whether it is still the same document.
///
/// `Eq` is the whole point: [`crate::Vfs`] compares the key it holds with the key the backing
/// answers now, and rebuilds on any difference. There is no ordering and no "close enough".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    /// The modification time in nanoseconds since the Unix epoch, where the file system states
    /// one. `None` for a backing that has no such notion, which is not a failure: the other two
    /// components still key it.
    pub modified_nanos: Option<i128>,
    /// The file's length in bytes.
    pub size: u64,
    /// The offset ISO 32000-2 §7.5.5's last `startxref` line states, where the tail states one.
    pub startxref: Option<u64>,
}

/// What a generation is built from: one document's key and bytes, and how to tell later
/// whether the bytes are still that document.
#[derive(Debug)]
pub struct Snapshot {
    /// The key the bytes were read under.
    pub generation: Generation,
    /// The bytes, which a worker reads as it needs them.
    pub bytes: FileBytes,
    /// What says whether [`Snapshot::bytes`] still holds the document [`Snapshot::generation`]
    /// keys.
    pub witness: Witness,
}

/// Whether the bytes a generation is served from are still the bytes its key describes.
///
/// **This is the question a rename cannot raise and a write in place can.** A program that
/// replaces the document by renaming a new file over it leaves the file a generation holds open
/// exactly as it was, so the generation stays a true answer about the document it was built
/// from — and the key the path answers next tells every later operation to build a new one. A
/// program that writes *into* the same file changes the bytes under the open descriptor, and a
/// worker reads lazily, so an answer read across that write may be neither document (review
/// 2395's F17). RFC 0003 section 5.4's "\[n]o reader ever receives a splice of two generations"
/// then rests on this: [`crate::Vfs`] asks the witness after every answer the worker gives, and an
/// answer given while the bytes moved is not served ([`crate::VfsError::Rewritten`], `ESTALE`).
///
/// What it cannot see is what the key cannot see: a rewrite that keeps the length and the last
/// `startxref` and lands inside one tick of the file system's clock, which on Linux 6.12 is a
/// scheduler tick for a file system without fine-grained timestamps.
#[derive(Debug)]
pub enum Witness {
    /// The bytes are a copy the backing handed over, which nothing can write into.
    Unwatched,
    /// The bytes are read from this open file, and its own key, read through this descriptor,
    /// is the answer.
    Open(std::fs::File),
}

impl Witness {
    /// Whether the bytes are still those of `generation`.
    ///
    /// # Errors
    ///
    /// The file system's, for a descriptor that can no longer be stat'd or read.
    pub fn still(&self, generation: &Generation) -> io::Result<bool> {
        match self {
            Self::Unwatched => Ok(true),
            #[cfg(unix)]
            Self::Open(file) => Ok(FileBacking::key_of(file)? == *generation),
            // Without a positional read, reading the tail would move the cursor the bytes are
            // read through on another thread; the length and the time are what is compared.
            #[cfg(not(unix))]
            Self::Open(file) => {
                let metadata = file.metadata()?;
                Ok(metadata.len() == generation.size
                    && modified_nanos(&metadata) == generation.modified_nanos)
            }
        }
    }
}

/// How many times [`Backing::snapshot`]'s default reads a document that keeps moving before it
/// says so. A stated choice: a replacement is a rename, so two in a row inside one reading is
/// already a program rewriting the file in a loop, and four readings serve every other case.
pub const SNAPSHOT_ATTEMPTS: usize = 4;

/// The file behind the mount, and the two questions this crate asks of it.
///
/// A trait rather than a path, for two reasons that are the same reason twice. RFC 0003
/// section 6 puts file I/O in the **frontends**, so the concrete answer belongs to whoever opened
/// the file — a FUSE daemon with a path, or a broker holding a descriptor it will pass on with
/// `SCM_RIGHTS` (ADR 0812, `pdf_syntax::FileBytes::from_handle`). And a test that must change
/// the document under the mount needs a backing it can change, which is what
/// [`crate::MemoryBacking`] is.
pub trait Backing: Send + Sync + std::fmt::Debug {
    /// The document's generation key, as it is right now.
    ///
    /// # Errors
    ///
    /// The file system's, for a file that cannot be stat'd or read.
    fn generation(&self) -> io::Result<Generation>;

    /// The bytes, for a reader.
    ///
    /// Called once per generation: [`crate::Vfs`] hands the result to a worker and keeps the
    /// worker until the key changes, which is the same shape as passing a descriptor across a
    /// boundary once.
    ///
    /// # Errors
    ///
    /// The file system's.
    fn bytes(&self) -> io::Result<FileBytes>;

    /// The key and the bytes **of one and the same document**, which is what a generation is
    /// built from, and the [`Witness`] that says, later, whether those bytes are still that
    /// document.
    ///
    /// Two calls, [`Backing::generation`] and then [`Backing::bytes`], are two looks at the file,
    /// and a replacement landing between them labels the new bytes with the old key — RFC 0003
    /// section 5.4's "\[n]o reader ever receives a splice of two generations", broken by the
    /// broker before any reader asked (review 2395's F17). A backing that can answer both from
    /// one open overrides this, as [`FileBacking`] and [`MemoryBacking`] do. The default is for
    /// one that cannot: the key is read on both sides of the bytes, and a key that moved
    /// between the two readings is a replacement that landed between them, so the pair is read
    /// again — a bounded number of times, after which the document is changing faster than it
    /// can be read and that is said rather than served.
    ///
    /// # Errors
    ///
    /// The file system's, and [`io::ErrorKind::Interrupted`] for a document that never held
    /// still across [`SNAPSHOT_ATTEMPTS`] readings.
    fn snapshot(&self) -> io::Result<Snapshot> {
        for _ in 0..SNAPSHOT_ATTEMPTS {
            let before = self.generation()?;
            let bytes = self.bytes()?;
            if self.generation()? == before {
                return Ok(Snapshot {
                    generation: before,
                    bytes,
                    witness: Witness::Unwatched,
                });
            }
        }
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            format!(
                "{}: the document was replaced during each of {SNAPSHOT_ATTEMPTS} readings",
                self.describe()
            ),
        ))
    }

    /// What a face calls the document, for a message.
    fn describe(&self) -> String;

    /// Replaces the document with `bytes`, **atomically**.
    ///
    /// Atomic is the requirement and not a quality: a reader that opened the file before this
    /// returns shall see all of the old document, and one that opens it after shall see all of
    /// the new one, and no reader shall ever see a file that is neither. `crate::commit` has the
    /// argument for why this is a replacement rather than the bare append §7.5.6 describes —
    /// the short version is that a `write(2)` can be cut short inside `startxref` and a rename
    /// cannot be cut short at all.
    ///
    /// The caller has already checked that `bytes` begins with this document's own bytes, so
    /// what an implementation owes is durability and atomicity, not validity.
    ///
    /// # Errors
    ///
    /// The file system's.
    fn commit(&self, bytes: &[u8]) -> io::Result<()>;

    /// [`Backing::commit`], **only if the document is still generation `from`**, and only once
    /// `check` has accepted the document's bytes as they are at that moment.
    ///
    /// This is the commit's transaction: `from` is the generation the update was computed from,
    /// and between that reading and the replacement another mount, or another program, may have
    /// committed an update of its own — replacing the file then would discard it, and so would a
    /// replacement over a file somebody truncated back to an earlier revision, which still begins
    /// with the bytes it began with (review 2395's F02). So the key is read again, the bytes are
    /// checked, and the file is replaced, with nothing that honours the same exclusion able to
    /// fall between the three.
    ///
    /// The default is the three steps in order, which is a transaction against every other
    /// operation of *this* mount — [`crate::Vfs`] calls it under the mount's own lock — and
    /// nothing more. A backing another mount or another process can reach overrides it, as
    /// [`FileBacking`] does with an exclusive lock on the file.
    ///
    /// # Errors
    ///
    /// [`CommitError::Moved`] where the key is no longer `from`, [`CommitError::Held`] where
    /// another program holds the document, [`CommitError::Refused`] with `check`'s sentence, and [`CommitError::Io`] with the file system's.
    fn commit_over(
        &self,
        from: &Generation,
        bytes: &[u8],
        check: &dyn Fn(&FileBytes) -> Result<(), String>,
    ) -> Result<(), CommitError> {
        if self.generation()? != *from {
            return Err(CommitError::Moved);
        }
        check(&self.bytes()?).map_err(CommitError::Refused)?;
        Ok(self.commit(bytes)?)
    }

    /// Waits until what made [`Backing::commit_over`] answer [`CommitError::Held`] is let go, and
    /// answers whether it was before `until`.
    ///
    /// **Called with nothing of the mount held**, which is why it is not a part of `commit_over`:
    /// any program that may read the document may hold its lock for as long as it likes, and the
    /// one thing that has to wait for that is the write that needs the lock. It answers what it
    /// saw and takes nothing, so `commit_over` may find the lock held again.
    ///
    /// The default is for a backing nobody else can hold.
    ///
    /// # Errors
    ///
    /// The file system's.
    fn until_free(&self, until: Instant) -> io::Result<bool> {
        let _ = until;
        Ok(true)
    }
}

/// Why [`Backing::commit_over`] did not replace the document.
#[derive(Debug, thiserror::Error)]
pub enum CommitError {
    /// The document is no longer the generation the update was computed from: somebody else's
    /// edit arrived first, and this one would discard it.
    #[error("the document changed after this update was computed from it")]
    Moved,
    /// Another program holds what this backing excludes others by; the document was not touched,
    /// and [`Backing::until_free`] waits for it.
    #[error("another program holds the lock on the document")]
    Held,
    /// The check refused the document's bytes, in its own words.
    #[error("{0}")]
    Refused(String),
    /// An attribute the document carries that its replacement could not be given (review 2395's
    /// F07); the document was not touched.
    #[error(transparent)]
    Unkept(#[from] Unkept),
    /// The file system's.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// A backing that is a file on this file system.
#[derive(Debug)]
pub struct FileBacking {
    /// Where it is.
    path: PathBuf,
}

impl FileBacking {
    /// The file at `path`. Nothing is opened here.
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl FileBacking {
    /// The key of the file `file` is open on, read through that descriptor: `fstat(2)` and a
    /// read of the tail, and no second look at the path.
    ///
    /// The tail is read at its offset without moving the descriptor's cursor, because the same
    /// open file is shared with the [`FileBytes`] a generation reads from and with its
    /// [`Witness`], and on Unix neither of those moves it either.
    fn key_of(file: &std::fs::File) -> io::Result<Generation> {
        let metadata = file.metadata()?;
        if metadata.is_dir() {
            return Err(io::Error::from(io::ErrorKind::IsADirectory));
        }
        let size = metadata.len();
        let mut tail = vec![0_u8; usize::try_from(TAIL.min(size)).unwrap_or(0)];
        if !tail.is_empty() {
            read_tail(file, size.saturating_sub(TAIL), &mut tail)?;
        }
        Ok(Generation {
            modified_nanos: modified_nanos(&metadata),
            size,
            startxref: startxref_in(&tail),
        })
    }
}

/// The modification time `metadata` states, in nanoseconds since the Unix epoch.
fn modified_nanos(metadata: &std::fs::Metadata) -> Option<i128> {
    metadata
        .modified()
        .ok()
        .map(|time| match time.duration_since(std::time::UNIX_EPOCH) {
            Ok(since) => i128::try_from(since.as_nanos()).unwrap_or(i128::MAX),
            // A timestamp before the epoch is a file system's business and not a reason to
            // fail; it is still a *key*, and negating it keeps the two sides distinct.
            Err(before) => {
                i128::try_from(before.duration().as_nanos()).map_or(i128::MIN, i128::saturating_neg)
            }
        })
}

/// `buffer.len()` bytes of `file` from `at`, by a positional read.
#[cfg(unix)]
fn read_tail(file: &std::fs::File, at: u64, buffer: &mut [u8]) -> io::Result<()> {
    use std::os::unix::fs::FileExt as _;
    file.read_exact_at(buffer, at)
}

/// `buffer.len()` bytes of `file` from `at`, through the cursor: only ever called on a
/// descriptor nothing else reads yet, which is why [`Witness::still`] does not call it here.
#[cfg(not(unix))]
fn read_tail(file: &std::fs::File, at: u64, buffer: &mut [u8]) -> io::Result<()> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let mut file = file;
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(buffer)
}

impl Backing for FileBacking {
    fn generation(&self) -> io::Result<Generation> {
        Self::key_of(&std::fs::File::open(&self.path)?)
    }

    fn bytes(&self) -> io::Result<FileBytes> {
        FileBytes::on_disk(&self.path)
    }

    /// One open: the key from the descriptor, the same descriptor handed on as the bytes at the
    /// length the key states, and a duplicate of it kept as the [`Witness`]. A rename that lands
    /// after the open gives the path a new file and leaves this one as it was, so the key and
    /// the bytes are one document's; a write *into* this file is what the witness is for.
    fn snapshot(&self) -> io::Result<Snapshot> {
        let file = std::fs::File::open(&self.path)?;
        let generation = Self::key_of(&file)?;
        let witness = Witness::Open(file.try_clone()?);
        let bytes = FileBytes::from_handle(file, generation.size)?;
        Ok(Snapshot {
            generation,
            bytes,
            witness,
        })
    }

    fn describe(&self) -> String {
        self.path.display().to_string()
    }

    /// The replacement under the same lock [`Backing::commit_over`] takes, without its check. A
    /// lock another program holds is [`io::ErrorKind::ResourceBusy`].
    fn commit(&self, bytes: &[u8]) -> io::Result<()> {
        let target = std::fs::canonicalize(&self.path)?;
        let held = std::fs::File::open(&target)?;
        if !locked(&held)? {
            return Err(io::Error::from(io::ErrorKind::ResourceBusy));
        }
        if still_named(&held, &target)? {
            replace::sweep(&target);
        }
        replace::replace(&target, &held, bytes).map_err(|failed| match failed {
            replace::Failed::Unkept(unkept) => io::Error::other(unkept),
            replace::Failed::Io(error) => error,
        })
    }

    /// The transaction, held by an exclusive `flock(2)` on the document from the key's second
    /// reading to the rename.
    ///
    /// Every mount of this document takes the same lock before it reads the key, so two mounts —
    /// two KIO workers side by side, or this tree and a FUSE daemon — commit one after the other,
    /// and the second finds the key the first left and is [`CommitError::Moved`]. A lock that is held
    /// is [`CommitError::Held`] at once, never a wait: this is called under the mount's own lock,
    /// which every listing and read of the mount takes (review 3208's B15). **The lock is on
    /// the file the path named when it was opened**, and the first commit's rename gives the path
    /// a new file: so a mount that took the old one's lock compares the file
    /// it locked with the one the path names now and is `Moved` if they differ, before any key is
    /// read. A program that takes no lock is not held off, and what holds it is the key read
    /// again: a foreign revert to an earlier revision changes the length, and so the key.
    ///
    /// The key and the bytes the check reads are the locked descriptor's own, so both describe
    /// the file that is locked and about to be replaced, whatever the path names by then; and the
    /// temporary names a dead commit left are swept here, where the lock makes every one of them
    /// a leftover (ADR 4207).
    fn commit_over(
        &self,
        from: &Generation,
        bytes: &[u8],
        check: &dyn Fn(&FileBytes) -> Result<(), String>,
    ) -> Result<(), CommitError> {
        // Through a symbolic link to the file it names, so that the update reaches the document
        // and the link stays a link (review 2395's F07).
        let target = std::fs::canonicalize(&self.path)?;
        let held = std::fs::File::open(&target)?;
        if !locked(&held)? {
            return Err(CommitError::Held);
        }
        if !still_named(&held, &target)? {
            return Err(CommitError::Moved);
        }
        let now = Self::key_of(&held)?;
        if now != *from {
            return Err(CommitError::Moved);
        }
        replace::sweep(&target);
        check(&FileBytes::from_handle(held.try_clone()?, now.size)?)
            .map_err(CommitError::Refused)?;
        replace::replace(&target, &held, bytes).map_err(|failed| match failed {
            replace::Failed::Unkept(unkept) => CommitError::Unkept(unkept),
            replace::Failed::Io(error) => CommitError::Io(error),
        })?;
        // The lock goes with the descriptor, after the rename: the next mount's wait ends on a
        // file that is no longer the document, which `still_named` is what tells it.
        drop(held);
        Ok(())
    }

    /// Asks for the lock every `LOCK_POLL` and lets it go again at once.
    ///
    /// Asked for rather than waited in: `flock(2)` has no form that ends by the clock. The path is
    /// opened anew each time, because the program that held the lock may have been another mount,
    /// whose commit gave the path a new file.
    fn until_free(&self, until: Instant) -> io::Result<bool> {
        loop {
            if locked(&std::fs::File::open(&self.path)?)? {
                return Ok(true);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            std::thread::sleep(left.min(LOCK_POLL));
        }
    }
}

/// How often a held lock is asked for again. Another mount's commit holds it for milliseconds.
const LOCK_POLL: Duration = Duration::from_millis(20);

/// Takes the exclusive lock on `file`, which goes with it, or answers that somebody else holds it.
fn locked(file: &std::fs::File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

/// Whether `path` still names the file `held` has open.
#[cfg(unix)]
fn still_named(held: &std::fs::File, path: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt as _;
    let locked = held.metadata()?;
    let named = std::fs::metadata(path)?;
    Ok(locked.dev() == named.dev() && locked.ino() == named.ino())
}

/// Whether `path` still names the file `held` has open, where the standard library states no
/// file identity: the length, modification time and creation time of the file the path names
/// now against those of the held one.
///
/// The held key alone cannot answer it. Windows lets a rename replace a file another handle has
/// open, and the replaced file keeps the key it had, so a mount that waited on the lock of the
/// file a first commit replaced reads that file's key, finds it equal to the generation it
/// computed from, and would rename its own update over the first one (ADR 6813). Every update
/// this program commits appends a §7.5.6 section and so changes the length, which makes the two
/// differ for every commit of its own; a foreign replacement of the same length and the same
/// times is the key's stated limit.
///
/// Attributes rather than a second key, because `LockFileEx`'s lock belongs to the handle that
/// took it: a read of the locked file's tail through a handle the path opens fresh is refused
/// with a lock violation, and a query of its attributes is not.
#[cfg(not(unix))]
fn still_named(held: &std::fs::File, path: &Path) -> io::Result<bool> {
    let marks = |metadata: &std::fs::Metadata| {
        (
            metadata.len(),
            modified_nanos(metadata),
            metadata.created().ok(),
        )
    };
    Ok(marks(&held.metadata()?) == marks(&std::fs::metadata(path)?))
}

/// The offset the last `startxref` in `tail` states.
///
/// ISO 32000-2 §7.5.5's line is `startxref`, a line break, and a decimal offset. Nothing here
/// validates the offset against the file — that is the reader's job and this is a key — but a
/// value larger than an offset can be is not one, and answers `None`.
fn startxref_in(tail: &[u8]) -> Option<u64> {
    const KEYWORD: &[u8] = b"startxref";
    let at = tail
        .windows(KEYWORD.len())
        .rposition(|window| window == KEYWORD)?;
    let after = tail.get(at.saturating_add(KEYWORD.len())..)?;
    let digits: Vec<u8> = after
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take_while(u8::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        return None;
    }
    std::str::from_utf8(&digits).ok()?.parse().ok()
}

/// A backing whose bytes a test holds and can replace, so that "the file changed under the
/// mount" is a thing a test can *do* rather than a thing it simulates.
#[derive(Debug)]
pub struct MemoryBacking {
    /// The bytes, and the modification time a change bumps.
    state: Mutex<(Vec<u8>, i128)>,
    /// What it is called.
    name: String,
}

impl MemoryBacking {
    /// A backing holding these bytes.
    #[must_use]
    pub fn new(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            state: Mutex::new((bytes, 0)),
            name: name.into(),
        }
    }

    /// The key of the bytes and the time held.
    fn key(state: &(Vec<u8>, i128)) -> Generation {
        let size = u64::try_from(state.0.len()).unwrap_or(u64::MAX);
        let from = usize::try_from(size.saturating_sub(TAIL)).unwrap_or(0);
        let tail = state.0.get(from..).unwrap_or(&[]);
        Generation {
            modified_nanos: Some(state.1),
            size,
            startxref: startxref_in(tail),
        }
    }

    /// Replaces the document, as another program's rewrite would.
    ///
    /// The modification time is advanced as well as the bytes, because a file system would
    /// advance it and a key that only ever changed because the content did would not be
    /// exercising the key.
    pub fn replace(&self, bytes: Vec<u8>) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.0 = bytes;
        state.1 = state.1.saturating_add(1);
    }
}

impl Backing for MemoryBacking {
    fn generation(&self) -> io::Result<Generation> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(Self::key(&state))
    }

    fn bytes(&self) -> io::Result<FileBytes> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(FileBytes::from(state.0.clone()))
    }

    /// Both under the one lock the bytes are held by, and a copy of them, which no later
    /// [`MemoryBacking::replace`] reaches: so nothing is left for a witness to watch.
    fn snapshot(&self) -> io::Result<Snapshot> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(Snapshot {
            generation: Self::key(&state),
            bytes: FileBytes::from(state.0.clone()),
            witness: Witness::Unwatched,
        })
    }

    fn describe(&self) -> String {
        self.name.clone()
    }

    /// The same replacement, which for bytes held under a lock is atomic by holding it.
    fn commit(&self, bytes: &[u8]) -> io::Result<()> {
        self.replace(bytes.to_vec());
        Ok(())
    }

    /// The three steps under the one lock the bytes are held by, so that two mounts over one
    /// backing commit one after the other here as they do over a file.
    fn commit_over(
        &self,
        from: &Generation,
        bytes: &[u8],
        check: &dyn Fn(&FileBytes) -> Result<(), String>,
    ) -> Result<(), CommitError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if Self::key(&state) != *from {
            return Err(CommitError::Moved);
        }
        check(&FileBytes::from(state.0.clone())).map_err(CommitError::Refused)?;
        state.0 = bytes.to_vec();
        state.1 = state.1.saturating_add(1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Backing as _, MemoryBacking, startxref_in, still_named};

    #[test]
    fn the_last_startxref_is_the_one_read() {
        let tail = b"startxref\n11\n%%EOF\nstartxref\n2345\n%%EOF\n";
        assert_eq!(startxref_in(tail), Some(2345));
    }

    #[test]
    fn a_tail_with_no_keyword_states_no_offset() {
        assert_eq!(startxref_in(b"%%EOF\n"), None);
        assert_eq!(startxref_in(b"startxref\n"), None);
    }

    #[test]
    fn replacing_the_bytes_changes_the_key() {
        let backing = MemoryBacking::new("d", b"startxref\n9\n%%EOF\n".to_vec());
        let before = backing.generation().expect("keyed");
        backing.replace(b"startxref\n77\n%%EOF\n".to_vec());
        let after = backing.generation().expect("keyed");
        assert_ne!(before, after);
        assert_eq!(after.startxref, Some(77));
    }

    /// The exclusion a waiting commit rests on: once a rename has given the path an update of the
    /// file a handle holds open, the held file is not the one the path names, on every platform
    /// (ADR 6813).
    #[test]
    fn a_file_renamed_over_the_held_one_is_no_longer_named() {
        let directory =
            std::env::temp_dir().join(format!("pdf-vfs-still-named-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a directory");
        let document = directory.join("held.pdf");
        let revision = b"%PDF-1.7\nstartxref\n9\n%%EOF\n";
        std::fs::write(&document, revision).expect("written");
        let held = std::fs::File::open(&document).expect("opened");
        assert!(still_named(&held, &document).expect("compared"));

        let update = directory.join("update.pdf");
        let mut appended = revision.to_vec();
        appended.extend_from_slice(b"1 0 obj\nnull\nendobj\nstartxref\n31\n%%EOF\n");
        std::fs::write(&update, &appended).expect("written");
        std::fs::rename(&update, &document).expect("renamed over the open file");

        let named = still_named(&held, &document).expect("compared");
        drop(held);
        let _ = std::fs::remove_dir_all(&directory);
        assert!(!named, "the replaced file still counts as the document");
    }
}
