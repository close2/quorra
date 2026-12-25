//! The file, as this reader holds it — whole in memory, or open on disk and read where the
//! file's own offsets point.
//!
//! A PDF is addressed by byte offset from its first byte: ISO 32000-2 §7.5.4 makes each
//! cross-reference entry "a 10-digit byte offset in the decoded stream … giving the number of
//! bytes from the beginning of the PDF file to the beginning of the object", §7.5.8.3's Table 18
//! does the same for a cross-reference stream's type 1 entries, and §7.5.5's `startxref` is one
//! more offset. So a reader that has the offsets has no need of the bytes between them, and how
//! it holds the file decides what a large file costs. §C.4 says what "large" can be (the `10 10`
//! is the conversion's rendering of 10¹⁰):
//!
//! > A PDF cross-reference table (see 7.5.4, "Cross-reference table") allocates ten digits to
//! > represent byte offsets, which limits the size of a PDF file to 10 10 bytes (approximately
//! > 10 gigabytes). However cross-reference streams (see 7.5.8, "Cross-reference streams") allow
//! > PDF files to be even larger.
//!
//! Three things follow, and all are this module's:
//!
//! - **The bytes a host read are the bytes the document holds** (ADR 0795). [`Document`] used to
//!   keep an `Arc<[u8]>`, and `Arc<[u8]>: From<Vec<u8>>` *copies* — an `Arc` needs a header the
//!   `Vec` has no room for — so every open cost the file's length twice. [`FileBytes`] holds a
//!   `Vec<u8>` as it was given, behind an `Arc` so that a document can still be shared across
//!   threads, and copies only what arrived as a borrowed slice.
//! - **The room is asked for before the first byte is read** (ADR 0795). [`read_file`] reserves
//!   the file's whole length with `try_reserve_exact` and answers [`NoRoom`] — the length, by
//!   name — where the process cannot hold it. There is deliberately **no number here**:
//!   `doc/todo/10`'s brief is that a bound on an honest document is not this program's to set.
//!   What refuses is the process's own limit, asked once, and the answer is typed rather than an
//!   abort.
//! - **A file on disk is read where its offsets point, and nowhere else** (ADR 0809).
//!   [`FileBytes::on_disk`] opens the file and holds the handle; every reader in this crate then
//!   asks for the bytes *from an offset* through `FileBytes::parse_from`, which hands a parser
//!   a window that grows until the parse depended on nothing at its end. `CLAUDE.md`'s startup
//!   rule — "\[o]pening a document reads the trailer and the objects page one needs — not the
//!   whole file" — was true of the *parsing* and false of the *bytes* until this: a 6 GB document
//!   (`batch5/poppler`'s `poppler-44085-1.xz-0.pdf`, 2000 pages, `doc/todo/03` section 41) cost
//!   5.6 GiB of resident memory and half a second to over a second of reading before its trailer
//!   was looked at, and costs the trailer, the table and page one's objects now.
//!
//! **The interpretation is a function of the bytes alone, whichever way they are held.** That is
//! the oracle's premise (`CLAUDE.md` on the immutable `Document`), and it is kept by construction
//! rather than by care: a parser given a window is given the *same slice* it would see from the
//! offset in a whole file, and a window is accepted only where the parse examined nothing at its
//! end — the window's last byte is either the file's last byte or a byte the outcome did not
//! depend on. Where a reader needs the file whole — a scan for object headers, a `startxref`
//! that is not in the last two kilobytes — it asks [`FileBytes::whole`], which reads it once and
//! keeps it, or refuses by name where the process cannot hold it. So a damaged file costs on disk
//! what it costs in memory, and an intact one costs what it names.
//!
//! [`Document`]: crate::Document

use std::borrow::Cow;
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use crate::shared_bytes::SharedBytes;

/// The bytes a document was opened from: held once in memory, or open on disk.
///
/// Built from whatever a caller has — a `Vec<u8>` a host read, an `Arc<[u8]>` two readers
/// share, a borrowed slice in a test, or a path through [`FileBytes::on_disk`] — and a `Vec` is
/// *taken* rather than copied: see the module comment for why that is the whole point.
///
/// Clones are cheap and name the same bytes, which [`FileBytes::same`] tests; a cache that keys
/// on a document holds a clone so that the identity it compares cannot be reused underneath it.
///
/// A file on disk is read through [`Self::read`], `Self::parse_from` and [`Self::whole`];
/// there is no `Deref` to a slice, because a slice of the whole file is exactly the thing a
/// reader of a large file must not need.
#[derive(Clone)]
pub struct FileBytes(Held);

/// How the bytes are held.
#[derive(Clone)]
enum Held {
    /// A `Vec<u8>` taken as it was given — no copy, one small allocation for the `Arc`.
    Owned(Arc<Vec<u8>>),
    /// A slice that was already reference-counted when it arrived.
    Shared(Arc<[u8]>),
    /// A file open on disk, read where the document's offsets point, and **how much of it this
    /// handle is**.
    ///
    /// The second field is what makes [`FileBytes::prefix`] cost nothing on disk: an earlier
    /// revision of a document is a prefix of the same open file (§7.5.6), so a handle on it is
    /// this same descriptor under a shorter length. It is never greater than [`OnDisk::length`].
    OnDisk(Arc<OnDisk>, usize),
}

/// A file open on disk, and what has been read of it.
struct OnDisk {
    file: File,
    /// The file's length when it was opened. A file that grows afterwards is read to this
    /// length; one that shrinks reads as though it ended where it now does. Both are outside
    /// the contract — a document is a function of its bytes, and bytes that change are another
    /// document — and neither is a panic or an abort.
    length: usize,
    /// The whole file, once something needed it whole. See [`FileBytes::whole`]. Behind an `Arc`
    /// so that a stream read from it is a view of it (ADR 4593).
    whole: OnceLock<Arc<Vec<u8>>>,
    /// How many bytes of stream data have been copied out of windows of this file, which is what
    /// [`FileBytes::charge_copied`] counts against the file's length.
    copied: AtomicUsize,
    /// The first read that did not deliver what was asked for, kept so a host can ask.
    failure: Mutex<Option<ReadFailure>>,
    /// What the file system said of the file when this program opened it, or `None` for a handle
    /// somebody else opened. See [`FileBytes::standing`].
    opened: Option<Opened>,
    /// Serialises reads on a platform whose positional read moves the file's cursor.
    #[cfg(not(unix))]
    cursor: Mutex<()>,
}

/// What tells whether an open file has been written to since: its length, and when it was last
/// written.
#[derive(Clone, Copy)]
struct Opened {
    length: u64,
    /// `None` where the file system keeps no such time.
    modified: Option<SystemTime>,
}

/// Whether an open file is still the file its document was opened from ([`FileBytes::standing`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Held in memory, or on disk and not written to since it was opened.
    AsOpened,
    /// Longer than it was.
    Longer,
    /// Shorter than it was.
    Shorter,
    /// As long as it was, and written to since.
    Rewritten,
    /// Nothing tells: the handle came from somebody else ([`FileBytes::from_handle`]), or the file
    /// system keeps no time of writing.
    Unknown,
}

/// A read of the file on disk that did not deliver what was asked for.
///
/// Kept by the file and answered by [`FileBytes::read_failure`]. A short read is treated as
/// the end of the file — the bytes that arrived are the file's own and the parse goes on over
/// them — so this is the record of *why* the file ended early, for a host that asks.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("reading {wanted} bytes at offset {at} of the file on disk failed: {message}")]
pub struct ReadFailure {
    /// The offset the read began at.
    pub at: usize,
    /// How many bytes were asked for.
    pub wanted: usize,
    /// The operating system's own sentence, or the allocation refusal's.
    pub message: String,
}

/// How many bytes [`FileBytes::in_windows`] reads of a file on disk at a time.
const COPY_WINDOW: usize = 64 * 1024;

/// How many bytes a window starts with where the caller gave no better estimate.
///
/// Four kibibytes is one page of memory and holds every object in this tree's corpus that is
/// not a stream; a window grows by doubling, and by the parser's own statement of what it
/// needed where it made one, so the constant decides the first read and not the last.
pub(crate) const FIRST_WINDOW: usize = 4096;

/// How many bytes a run of white space is read in, where a window found nothing else
/// ([`FileBytes::parse_from`]).
///
/// The run is read and dropped a stride at a time, so this is the memory a run of any length
/// costs; 64 KiB is sixteen pages, which keeps the system calls a gigabyte run makes to some
/// sixteen thousand without holding more than a signature range's own window (ADR 0812).
const WHITE_SPACE_STRIDE: usize = 64 * 1024;

impl FileBytes {
    /// Opens a file on disk, to be read where the document's offsets point.
    ///
    /// Nothing is read here but the file's length. A directory is refused rather than read as
    /// an empty file, so that a host's own sentence about a path it cannot open stays true.
    ///
    /// # Errors
    ///
    /// The file system's, for a path that cannot be opened; and [`NoRoom`] under
    /// [`io::ErrorKind::OutOfMemory`] for a length this reader cannot address at all.
    pub fn on_disk(path: &Path) -> io::Result<Self> {
        let file = File::open(path)?;
        let metadata = file.metadata()?;
        if metadata.is_dir() {
            return Err(io::Error::from(io::ErrorKind::IsADirectory));
        }
        let opened = Opened {
            length: metadata.len(),
            // not a repair: what the file system says of its own record; without it the standing
            // is `Unknown`, which is said and never taken for `AsOpened`.
            modified: metadata.modified().ok(),
        };
        Self::held(file, metadata.len(), Some(opened))
    }

    /// Holds a file somebody else opened, at the length they measured it.
    ///
    /// The route for a process that holds a descriptor and cannot ask the file system about
    /// it: the confined viewer's worker receives the document as a descriptor beside
    /// `Command::Open` (ADR 0812) under a filter that admits `pread64` on it and nothing
    /// else — not `fstat`, which takes a path and would be a question about the file system —
    /// so the length crosses with the descriptor, as the host read it when it opened the
    /// file. Nothing is read here. A length the file does not have reads as [`Self::on_disk`]
    /// says a file that shrank or grew does: to the shorter of the two.
    ///
    /// # Errors
    ///
    /// [`NoRoom`] under [`io::ErrorKind::OutOfMemory`] for a length this reader cannot
    /// address at all.
    pub fn from_handle(file: File, length: u64) -> io::Result<Self> {
        Self::held(file, length, None)
    }

    /// The file held at `length`, with what the file system said of it where this program asked.
    fn held(file: File, length: u64, opened: Option<Opened>) -> io::Result<Self> {
        // A width: a length past `usize` is the only refusal, and `NoRoom` holds it.
        let length = usize::try_from(length)
            .map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, NoRoom { length }))?;
        Ok(Self(Held::OnDisk(
            Arc::new(OnDisk {
                file,
                length,
                whole: OnceLock::new(),
                copied: AtomicUsize::new(0),
                failure: Mutex::new(None),
                opened,
                #[cfg(not(unix))]
                cursor: Mutex::new(()),
            }),
            length,
        )))
    }

    /// What the file system says now of the open file, or `None` for bytes held in memory.
    ///
    /// Of the file this handle has open, whatever stands at its path since. It is a system call the
    /// confined worker's filter does not admit, and for a host alone: one that opens a path a
    /// second time asks it of both handles to tell whether the file is the one it was.
    ///
    /// # Errors
    ///
    /// The file system's.
    pub fn metadata(&self) -> io::Result<Option<std::fs::Metadata>> {
        match &self.0 {
            Held::OnDisk(on_disk, _) => on_disk.file.metadata().map(Some),
            Held::Owned(_) | Held::Shared(_) => Ok(None),
        }
    }

    /// Whether the open file is still the one the document was opened from, by the file system's
    /// own word: the length it had, and the time it was last written.
    ///
    /// For a host about to copy the file under an update ([`crate::write::Prefix::copy`]), and for
    /// a host alone, as [`Self::metadata`] is. A file renamed over the path does not change the
    /// answer, because the handle is on the file and not on the name. **The limit of the answer**:
    /// a program that writes in place and then puts the old time back is not seen here, and neither
    /// is one that writes inside the same tick of the file system's clock as the opening.
    ///
    /// # Errors
    ///
    /// The file system's.
    pub fn standing(&self) -> io::Result<Standing> {
        let Held::OnDisk(disk, _) = &self.0 else {
            return Ok(Standing::AsOpened);
        };
        let Some(opened) = disk.opened else {
            return Ok(Standing::Unknown);
        };
        let now = disk.file.metadata()?;
        // not a repair: the file system's word again; without it the answer is `Unknown`.
        let modified = now.modified().ok();
        Ok(match now.len().cmp(&opened.length) {
            std::cmp::Ordering::Greater => Standing::Longer,
            std::cmp::Ordering::Less => Standing::Shorter,
            std::cmp::Ordering::Equal => match (opened.modified, modified) {
                (Some(then), Some(now)) if then == now => Standing::AsOpened,
                (Some(_), Some(_)) => Standing::Rewritten,
                _ => Standing::Unknown,
            },
        })
    }

    /// Hands `visit` every byte of this file in order, and answers how many there were: the slice
    /// it is held as where it is in memory, and 64 KiB at a time where it is on disk, so that a
    /// file of any length costs one window (ADR 10158).
    ///
    /// Fewer than [`Self::len`] where a read of the disk failed or the file has shrunk, and
    /// [`Self::read_failure`] says why where it failed: the caller compares.
    ///
    /// # Errors
    ///
    /// `visit`'s, which ends the walk.
    pub fn in_windows<E>(&self, mut visit: impl FnMut(&[u8]) -> Result<(), E>) -> Result<usize, E> {
        let (disk, length) = match &self.0 {
            Held::Owned(bytes) => return visit(bytes).map(|()| bytes.len()),
            Held::Shared(bytes) => return visit(bytes).map(|()| bytes.len()),
            Held::OnDisk(disk, length) => (disk, *length),
        };
        let mut window = vec![0; COPY_WINDOW.min(length)];
        let mut at = 0_usize;
        while at < length {
            let want = window.len().min(length.saturating_sub(at));
            // `want` is no more than the window's own length.
            let Some(room) = window.get_mut(..want) else {
                break;
            };
            match disk.read_at(as_u64(at), room) {
                Ok(0) => break,
                Ok(read) => {
                    visit(clipped(room, 0..read))?;
                    at = at.saturating_add(read);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    disk.record(at, want, error.to_string());
                    break;
                }
            }
        }
        Ok(at)
    }

    /// The first `length` bytes of this file, held as a file of their own.
    ///
    /// **§7.5.6 is what makes this meaningful rather than a slice:**
    ///
    /// > When updating a PDF file incrementally, changes shall be appended to the end of the
    /// > file, leaving its original contents intact.
    ///
    /// and each update ends where the clause says it ends — "\[e]ach trailer shall be terminated
    /// by its own end-of-file (%%EOF) marker". So an earlier revision of a document *is* a
    /// prefix of the file it now stands in. A caller with such an offset can open that revision
    /// as a second [`crate::Document`] over this same file and compare two states of it with
    /// neither document mutating; §12.8.2.2.2's comparison of "the signed and current versions
    /// of the document" is the caller this exists for.
    ///
    /// **On disk this costs neither a descriptor nor a byte.** The prefix is the same open file
    /// under a shorter length — one reference count and one number — and it is read where its own
    /// offsets point exactly as the whole file is. In memory it costs one allocation of `length`
    /// bytes, asked for with `try_reserve_exact` as [`read_file`] asks, because neither
    /// `Arc<Vec<u8>>` nor `Arc<[u8]>` can be sub-sliced without a copy — a deliberate cost, paid
    /// only by a caller that asked for a second view of a file already resident.
    ///
    /// **Sharing the descriptor is a requirement rather than an economy**, and the confined viewer
    /// is what makes it one. Duplicating a handle is `fcntl(fd, F_DUPFD_CLOEXEC)`, and
    /// `pdf_sandbox`'s filter admits `fcntl(fd, F_GETFD)` and nothing else that call can do — a
    /// worker that asked is killed with `SIGSYS` rather than given an error, so the careful
    /// `Err` branch below could never have run there (`doc/traps/instruments-and-reports.md`'s
    /// trap 31). The worker's `DESCRIPTOR_LIMIT` of 8 is the second reason: a prefix per signed
    /// document would have spent the budget a reader's open documents need.
    ///
    /// A `length` past the end of the file gives the file. The result is a different file from
    /// this one and [`Self::same`] says so, which is what a cache keyed on a document needs.
    ///
    /// # Errors
    ///
    /// [`NoRoom`] under [`io::ErrorKind::OutOfMemory`] where a prefix of a file held *in memory*
    /// cannot be held. The file on disk cannot fail.
    pub fn prefix(&self, length: usize) -> io::Result<Self> {
        let length = length.min(self.len());
        match &self.0 {
            Held::OnDisk(disk, _) => Ok(Self(Held::OnDisk(Arc::clone(disk), length))),
            Held::Owned(_) | Held::Shared(_) => {
                let mut held = Vec::new();
                // `TryReserveError` tells a capacity overflow from an allocator's refusal; both
                // mean this process cannot hold `length` bytes, which `NoRoom` says, and `NoRoom`
                // stays `Copy` so a host can read the length back out of the `io::Error`.
                held.try_reserve_exact(length).map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::OutOfMemory,
                        NoRoom {
                            length: as_u64(length),
                        },
                    )
                })?;
                held.extend_from_slice(&self.read(0..length));
                Ok(Self(Held::Owned(Arc::new(held))))
            }
        }
    }

    /// The open file's descriptor, where the file is on disk.
    ///
    /// What a host hands across a process boundary in place of the bytes: the confined
    /// viewer sends it beside `Command::Open` with `SCM_RIGHTS`, and the worker holds the same
    /// open file through [`Self::from_handle`] (ADR 0812). Borrowed, because the file stays
    /// this handle's; the kernel duplicates it for the receiver.
    #[cfg(unix)]
    #[must_use]
    pub fn descriptor(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        use std::os::fd::AsFd as _;
        match &self.0 {
            Held::OnDisk(disk, _) => Some(disk.file.as_fd()),
            Held::Owned(_) | Held::Shared(_) => None,
        }
    }

    /// The file's length in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        match &self.0 {
            Held::Owned(bytes) => bytes.len(),
            Held::Shared(bytes) => bytes.len(),
            Held::OnDisk(_, length) => *length,
        }
    }

    /// Whether there are no bytes at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether the file is open on disk rather than held in memory.
    #[must_use]
    pub fn is_on_disk(&self) -> bool {
        matches!(self.0, Held::OnDisk(..))
    }

    /// Whether the two handles name the same bytes.
    ///
    /// In memory that is the same allocation; on disk it is the same open file. An address is a
    /// name only while something holds it; a caller comparing one keeps a clone of what it
    /// compares against, as `pdf_model`'s font cache does.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Held::Owned(this), Held::Owned(that)) => Arc::ptr_eq(this, that),
            (Held::Shared(this), Held::Shared(that)) => Arc::ptr_eq(this, that),
            // The same open file **and** the same length: a prefix shares the descriptor with
            // the file it is a prefix of, and it is a different document.
            (Held::OnDisk(this, here), Held::OnDisk(that, there)) => {
                Arc::ptr_eq(this, that) && here == there
            }
            _ => false,
        }
    }

    /// The bytes in `range`, clipped to the file: borrowed where the file is in memory and
    /// read where it is on disk.
    ///
    /// A range past the end comes back short, as a slice's `get` would — the caller checks the
    /// length where the length is the question. On disk a read that fails comes back short too,
    /// and [`Self::read_failure`] says why.
    #[must_use]
    pub fn read(&self, range: Range<usize>) -> Cow<'_, [u8]> {
        match &self.0 {
            Held::Owned(bytes) => Cow::Borrowed(clipped(bytes, range)),
            Held::Shared(bytes) => Cow::Borrowed(clipped(bytes, range)),
            Held::OnDisk(disk, length) => {
                Cow::Owned(disk.window(range.start, range.end.saturating_sub(range.start), *length))
            }
        }
    }

    /// The whole file, read once and kept where it is on disk.
    ///
    /// This is what a *scan* asks for — a rebuild of the cross-reference table, a search for a
    /// `startxref` the last two kilobytes do not carry, a look for every damaged dictionary —
    /// because a scan reads every byte and a window at a time would read them all twice over.
    /// An intact document never asks; a damaged one costs on disk what it costs in memory.
    ///
    /// # Errors
    ///
    /// [`NoRoom`] where the process cannot hold the file, asked with `try_reserve_exact`
    /// before a byte is read, exactly as [`read_file`] asks.
    pub fn whole(&self) -> Result<&[u8], NoRoom> {
        match &self.0 {
            Held::Owned(bytes) => Ok(bytes),
            Held::Shared(bytes) => Ok(bytes),
            // The cache is the *underlying* file's, so a prefix of a file something already read
            // whole costs nothing, and a prefix read whole on its own reads the file it is a
            // prefix of. Slicing is what makes the answer this handle's.
            Held::OnDisk(disk, length) => disk
                .whole()
                // not a repair: the held length clipped to the bytes read, this reader's own bound,
                // not a value the file states.
                .map(|bytes| bytes.get(..(*length).min(bytes.len())).unwrap_or(bytes)),
        }
    }

    /// The bytes from `offset` to this handle's end as a view of the buffer that holds them —
    /// the same memory [`Self::parse_from`] hands a reader from that offset — or `None` for a
    /// file on disk that nothing has read whole, whose readers are given windows instead.
    ///
    /// What a parser is given through [`crate::Parser::sharing`], so that a stream's data is a
    /// range of the file rather than a copy of it (ISO 32000-2 §7.3.8.1; ADR 4593).
    pub(crate) fn shared_from(&self, offset: usize) -> Option<SharedBytes> {
        match &self.0 {
            Held::Owned(bytes) => Some(SharedBytes::of_vector(
                Arc::clone(bytes),
                offset..bytes.len(),
            )),
            Held::Shared(bytes) => Some(SharedBytes::of_slice(
                Arc::clone(bytes),
                offset..bytes.len(),
            )),
            Held::OnDisk(disk, length) => disk
                .whole
                .get()
                .map(|whole| SharedBytes::of_vector(Arc::clone(whole), offset..*length)),
        }
    }

    /// Counts `bytes` of stream data copied out of a window of a file on disk, and reads the
    /// file whole once the copies come to more than its length (ADR 4593).
    ///
    /// **The file's length is the bound, and no valid file reaches it.** §7.3.8.1 places each
    /// stream's data between its own keywords, so the streams of a valid file are disjoint and
    /// their copies sum to less than the file; only extents that overlap — k objects placed
    /// inside one payload, each running to the same end (review 2490's N12) — sum past it. Past
    /// it, one copy of the whole file is what every later stream views, so what a hostile file
    /// can make this reader hold is about twice its length plus the copies under the bound,
    /// rather than its length k times. A file held in memory is viewed from the start and is
    /// never charged. Where the process cannot hold the file whole, [`Self::whole`]'s refusal
    /// leaves the copies as they were, which are still the file's bytes.
    pub(crate) fn charge_copied(&self, bytes: usize) {
        let Held::OnDisk(disk, _) = &self.0 else {
            return;
        };
        if disk.whole.get().is_some() {
            return;
        }
        let copied = disk
            .copied
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes);
        if copied > disk.length {
            // The refusal is `NoRoom`, already the answer `whole` gives every reader that asks;
            // nothing here depends on the copy, so a refusal changes only what is held.
            let _ = disk.whole();
        }
    }

    /// The first read of the file on disk that did not deliver what was asked for, if any.
    ///
    /// Always `None` for a file held in memory. A host that wants to know whether a document
    /// read short because of the disk rather than because of the file asks here after the
    /// fact; nothing in this crate stops on a failed read, because the bytes that did arrive
    /// are the file's own and are read as the prefix they are.
    #[must_use]
    pub fn read_failure(&self) -> Option<ReadFailure> {
        match &self.0 {
            // not a repair: a poisoned lock of this reader's own cache, not a value the file
            // states.
            Held::OnDisk(disk, _) => disk.failure.lock().ok().and_then(|held| held.clone()),
            Held::Owned(_) | Held::Shared(_) => None,
        }
    }

    /// Runs `read` over the bytes from `offset`, on a slice that reads the same whether the file
    /// is in memory or on disk.
    ///
    /// `read` is given the bytes, the offset in the file they start at, and whether they stop
    /// short of the file's end, and answers
    /// its value beside **how many bytes of the slice the value depended on** — the parser's own
    /// count, [`crate::Parser::examined`]. In memory the slice is the rest of the file and `read`
    /// runs once. On disk it is a window of `first` bytes, which grows — doubling, and to at
    /// least what `read` said it needed — until either the window reaches the file's end or the
    /// value depended on nothing at the window's end; only then is the value taken. So a value
    /// read through a window is the value the whole file would have given, because every byte it
    /// depended on was the same byte.
    ///
    /// **A window of nothing but white space does not grow; it moves.** A parse that examined
    /// every byte of a window holding only §7.2.3's white space would have the window double
    /// over the whole run, and a table offset that lands in a run of zeros — NUL is white space
    /// — would hold the rest of a multi-gigabyte file before the parse failed. §7.2.3 is what
    /// makes the run no part of the answer:
    ///
    /// > PDF syntax treats any sequence of consecutive white-space characters, not inside of a
    /// > string or stream, as one character.
    ///
    /// and every reader here starts between tokens, never inside a string or a stream's data.
    /// So the run's end is found a [`WHITE_SPACE_STRIDE`] at a time, and `read` is given the
    /// slice from the run's **last** white-space byte — the one character §7.2.3 reads the run
    /// as — with that byte's offset, which is where every position it hands out is counted
    /// from. Nothing is cut short: a token after the run is found, a run to the end of the file
    /// is the end of the file, and a window holds the run's last byte and what follows it
    /// rather than the run (ADR 8037). A file in memory is read as it is, because its slice
    /// costs nothing; the two routes then differ only by the run, which §7.2.3 says is one
    /// character either way.
    ///
    /// An offset at or past the end is an empty slice that is not short of the end, which is what
    /// a slice's `get(offset..)` would give a whole file's reader: §7.5.4's offset pointing past
    /// the file is a common corruption and the caller recovers by scanning.
    pub(crate) fn parse_from<T>(
        &self,
        offset: usize,
        first: usize,
        mut read: impl FnMut(&[u8], usize, bool) -> (T, usize),
    ) -> T {
        let (disk, held) = match &self.0 {
            // not a repair: an offset past the end of the bytes reads as no bytes, the end of the
            // file, not a value the file states.
            Held::Owned(bytes) => {
                return read(bytes.get(offset..).unwrap_or_default(), offset, false).0;
            }
            Held::Shared(bytes) => {
                return read(bytes.get(offset..).unwrap_or_default(), offset, false).0;
            }
            Held::OnDisk(disk, length) => (disk, *length),
        };
        // A file something already read whole is read from that copy, and never a window again:
        // the bytes are the same, and a stream read from them is then a view (ADR 4593).
        if let Some(whole) = disk.whole.get() {
            // not a repair: the handle's length and the offset clipped to the bytes read, as a
            // whole file's reader clips them, not a value the file states.
            let held = whole.get(..held.min(whole.len())).unwrap_or_default();
            return read(held.get(offset..).unwrap_or_default(), offset, false).0;
        }
        let mut at = offset;
        let Some(mut remaining) = held.checked_sub(at).filter(|rest| *rest > 0) else {
            return read(&[], offset, false).0;
        };
        // not a repair: a window size bounded by this reader's own read plan, not a value the file
        // states.
        let mut want = first.clamp(1, remaining);
        loop {
            let window = disk.window(at, want, held);
            // A window that stops short of what was asked for is the file's end as far as this
            // reader can see it — a read that failed is recorded, and the bytes that arrived are
            // read as the prefix they are.
            let at_end = window.len() < want || want == remaining;
            let (value, examined) = read(&window, at, !at_end);
            if at_end || examined < window.len() {
                return value;
            }
            if window.iter().all(|&byte| crate::lexer::is_whitespace(byte)) {
                // The run's last byte. A run that ends where this window does — a one-byte
                // window, or a read that failed at its end — moves nowhere, and the window grows
                // as any other would.
                let last = disk
                    .end_of_white_space(at.saturating_add(window.len()), held)
                    .saturating_sub(1);
                if last > at {
                    at = last;
                    remaining = held.saturating_sub(at);
                    // not a repair: the first window again, from the run's last byte, bounded by
                    // this reader's own read plan, not a value the file states.
                    want = first.clamp(1, remaining);
                    continue;
                }
            }
            want = want
                .saturating_mul(2)
                .max(examined.saturating_add(1))
                .min(remaining);
        }
    }
}

/// A length as the `u64` [`NoRoom`] and [`FileBytes::from_handle`] state one in.
///
/// `usize` is 64 bits on every target this builds for and `u64::try_from` is still the honest
/// conversion; saturating is the answer a 128-bit `usize` would get, and a length that large is
/// one nothing could hold anyway.
fn as_u64(length: usize) -> u64 {
    // not a repair: a length of this reader's own, converted to the width the notices state, not a
    // value the file states.
    u64::try_from(length).unwrap_or(u64::MAX)
}

/// `bytes[range]`, with both ends clipped to the slice rather than panicking.
fn clipped(bytes: &[u8], range: Range<usize>) -> &[u8] {
    // not a repair: both ends are clipped to this slice's own bounds, not values the file states.
    let start = range.start.min(bytes.len());
    let end = range.end.clamp(start, bytes.len());
    bytes.get(start..end).unwrap_or_default()
}

impl OnDisk {
    /// Up to `want` bytes from `offset`, fewer at `held`'s end or where a read failed.
    ///
    /// `held` is the asking handle's length rather than the file's, which is what stops a prefix
    /// reading past the revision it is (`Held::OnDisk`'s second field).
    fn window(&self, offset: usize, want: usize, held: usize) -> Vec<u8> {
        let want = want.min(held.min(self.length).saturating_sub(offset));
        let mut bytes = Vec::new();
        if bytes.try_reserve_exact(want).is_err() {
            self.record(
                offset,
                want,
                "this process cannot hold the window".to_owned(),
            );
            return bytes;
        }
        let mut reader = Positional {
            disk: self,
            at: offset,
        };
        if let Err(error) = (&mut reader).take(want as u64).read_to_end(&mut bytes) {
            self.record(offset, want, error.to_string());
        }
        bytes
    }

    /// The offset of the first byte from `from` that is not §7.2.3's white space, or the end of
    /// what `held` reaches where every byte to it is — read a [`WHITE_SPACE_STRIDE`] at a time,
    /// so that the run costs one stride of memory however long it is. A read that delivers
    /// nothing is recorded by [`Self::window`] and ends the run where it stopped.
    fn end_of_white_space(&self, from: usize, held: usize) -> usize {
        let mut at = from;
        loop {
            let stride = self.window(at, WHITE_SPACE_STRIDE, held);
            match stride
                .iter()
                .position(|&byte| !crate::lexer::is_whitespace(byte))
            {
                Some(found) => return at.saturating_add(found),
                None if stride.is_empty() => return at,
                None => at = at.saturating_add(stride.len()),
            }
        }
    }

    /// The whole file, read once. See [`FileBytes::whole`].
    fn whole(&self) -> Result<&[u8], NoRoom> {
        if let Some(bytes) = self.whole.get() {
            return Ok(bytes.as_slice());
        }
        let mut bytes = hold(self.length as u64)?;
        let mut reader = Positional { disk: self, at: 0 };
        if let Err(error) = (&mut reader)
            .take(self.length as u64)
            .read_to_end(&mut bytes)
        {
            self.record(0, self.length, error.to_string());
        }
        // Two threads asking at once each read the file; the first to finish is kept and the
        // other's copy is dropped, which costs one read and never a wrong answer.
        let _ = self.whole.set(Arc::new(bytes));
        self.whole
            .get()
            .map(|bytes| bytes.as_slice())
            .ok_or(NoRoom {
                length: self.length as u64,
            })
    }

    /// Keeps the first failure, which is the one that explains every short read after it.
    fn record(&self, at: usize, wanted: usize, message: String) {
        if let Ok(mut held) = self.failure.lock()
            && held.is_none()
        {
            *held = Some(ReadFailure {
                at,
                wanted,
                message,
            });
        }
    }

    /// One positional read, which does not move any cursor another thread is using.
    #[cfg(unix)]
    fn read_at(&self, at: u64, buffer: &mut [u8]) -> io::Result<usize> {
        use std::os::unix::fs::FileExt as _;
        self.file.read_at(buffer, at)
    }

    /// One positional read, serialised because the platform's moves the file's cursor.
    #[cfg(not(unix))]
    fn read_at(&self, at: u64, buffer: &mut [u8]) -> io::Result<usize> {
        use std::io::{Seek as _, SeekFrom};
        let _held = self
            .cursor
            .lock()
            // `PoisonError` holds the guard, which borrows the lock; its one fact, that a holder
            // panicked, is the sentence.
            .map_err(|_| io::Error::other("the file's cursor lock was poisoned"))?;
        let mut file = &self.file;
        file.seek(SeekFrom::Start(at))?;
        file.read(buffer)
    }
}

/// A cursor over the file on disk, so that `read_to_end` can fill a vector without this crate
/// touching uninitialised memory.
struct Positional<'a> {
    disk: &'a OnDisk,
    at: usize,
}

impl io::Read for Positional<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.disk.read_at(self.at as u64, buffer)?;
        self.at = self.at.saturating_add(read);
        Ok(read)
    }
}

impl fmt::Debug for FileBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = match &self.0 {
            Held::Owned(_) | Held::Shared(_) => "in memory",
            Held::OnDisk(..) => "on disk",
        };
        write!(f, "FileBytes({} bytes, {held})", self.len())
    }
}

impl Default for FileBytes {
    /// No bytes at all — what [`crate::Document::empty`] holds.
    fn default() -> Self {
        Self(Held::Owned(Arc::new(Vec::new())))
    }
}

impl From<Vec<u8>> for FileBytes {
    /// Takes the vector as it is: no copy of its bytes.
    fn from(bytes: Vec<u8>) -> Self {
        Self(Held::Owned(Arc::new(bytes)))
    }
}

impl From<Arc<[u8]>> for FileBytes {
    fn from(bytes: Arc<[u8]>) -> Self {
        Self(Held::Shared(bytes))
    }
}

impl From<Box<[u8]>> for FileBytes {
    fn from(bytes: Box<[u8]>) -> Self {
        Self(Held::Owned(Arc::new(bytes.into_vec())))
    }
}

impl From<&[u8]> for FileBytes {
    /// A borrowed slice has to be copied to be held; this is the one route that copies.
    fn from(bytes: &[u8]) -> Self {
        Self(Held::Owned(Arc::new(bytes.to_vec())))
    }
}

impl From<&Vec<u8>> for FileBytes {
    fn from(bytes: &Vec<u8>) -> Self {
        Self::from(bytes.as_slice())
    }
}

impl<const N: usize> From<[u8; N]> for FileBytes {
    fn from(bytes: [u8; N]) -> Self {
        Self::from(bytes.to_vec())
    }
}

impl<const N: usize> From<&[u8; N]> for FileBytes {
    fn from(bytes: &[u8; N]) -> Self {
        Self::from(bytes.as_slice())
    }
}

/// A file this process cannot hold, refused before a byte of it was read.
///
/// Carried inside the [`io::Error`] that [`read_file`] returns, under
/// [`io::ErrorKind::OutOfMemory`], so a host can read the length back out of it; and answered
/// by [`FileBytes::whole`] where a file open on disk is needed whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the file is {length} bytes and this process cannot hold it")]
pub struct NoRoom {
    /// The file's length, as the file system stated it.
    pub length: u64,
}

/// Reads a whole file, having first asked for the room to hold it.
///
/// The length comes from the file's metadata and the room from `try_reserve_exact`, so the
/// process's own limit answers before the first byte is read; a file it cannot hold comes back
/// as [`io::ErrorKind::OutOfMemory`] carrying a [`NoRoom`] that names the length. Everything
/// else is [`std::fs::read`]'s behaviour, including a file that grew between the two calls,
/// which `read_to_end` follows.
///
/// This is the route for a caller that has to *hold the bytes* — an instrument's whole-file
/// column, a test comparing the two routes. Every window opens the document itself with
/// [`FileBytes::on_disk`] and reads none of the file it does not need, the confined viewer
/// included since ADR 0812: its worker receives the open file's descriptor rather than the bytes.
///
/// # Errors
///
/// The file system's, for a file that cannot be opened or read; and [`NoRoom`] as above.
pub fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let mut bytes =
        hold(length).map_err(|no_room| io::Error::new(io::ErrorKind::OutOfMemory, no_room))?;
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// An empty vector with room for `length` bytes, or the refusal by name.
///
/// Separated from [`read_file`] so that the refusal can be tested without a file that large:
/// a length above what a `Vec` can address is refused by the same path a length the process
/// cannot afford is.
fn hold(length: u64) -> Result<Vec<u8>, NoRoom> {
    let mut bytes = Vec::new();
    match usize::try_from(length) {
        Ok(fits) if bytes.try_reserve_exact(fits).is_ok() => Ok(bytes),
        _ => Err(NoRoom { length }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of this test's own, named after the process so parallel rounds cannot share it.
    ///
    /// **Every test that calls this carries `#[cfg_attr(miri, ignore = …)]`**, and the reason is
    /// the interpreter rather than the code: `cargo +nightly miri test -p pdf-syntax --lib` runs
    /// under isolation, where `mkdir` is *unsupported* rather than failing — "unsupported
    /// operation: `mkdir` not available when isolation is enabled" — so one such test aborts the
    /// whole Miri run and takes the 209 tests that had passed with it. Miri is here for aliasing
    /// and undefined behaviour in the parsers (`doc/verify.md`, ADR 0450); a test whose subject is
    /// the *file system* has nothing for it to check, and skipping it costs that coverage nothing.
    /// Only CI's nightly job runs Miri, so no local gate sees a test that lacks the attribute.
    fn scratch(name: &str) -> std::path::PathBuf {
        let directory =
            std::env::temp_dir().join(format!("pdf-syntax-file-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("a temporary directory");
        directory
    }

    /// The reason this type exists: a `Vec` handed over is held where it was, not copied.
    #[test]
    fn a_vector_is_held_where_it_was() {
        let bytes = b"%PDF-1.7\n".to_vec();
        let address = bytes.as_ptr();
        let held = FileBytes::from(bytes);
        assert!(std::ptr::eq(
            held.whole().expect("in memory").as_ptr(),
            address
        ));
        assert_eq!(held.whole().expect("in memory"), b"%PDF-1.7\n");
    }

    /// A shared slice is shared rather than copied, and a borrowed one has to be copied.
    #[test]
    fn a_shared_slice_is_shared_and_a_borrowed_one_is_copied() {
        let shared: Arc<[u8]> = Arc::from(b"abc".as_slice());
        let held = FileBytes::from(Arc::clone(&shared));
        assert!(std::ptr::eq(
            held.whole().expect("in memory").as_ptr(),
            shared.as_ptr()
        ));

        let borrowed = b"abc".as_slice();
        let held = FileBytes::from(borrowed);
        assert!(!std::ptr::eq(
            held.whole().expect("in memory").as_ptr(),
            borrowed.as_ptr()
        ));
        assert_eq!(held.whole().expect("in memory"), borrowed);
    }

    /// Clones name the same allocation and distinct constructions do not.
    #[test]
    fn same_is_identity_and_not_equality() {
        let one = FileBytes::from(b"abc".to_vec());
        let clone = one.clone();
        let other = FileBytes::from(b"abc".to_vec());
        assert!(one.same(&clone));
        assert!(!one.same(&other));
        assert_eq!(
            one.whole().expect("in memory"),
            other.whole().expect("in memory")
        );
    }

    /// A length no `Vec` can hold is refused by name, with the length in the refusal.
    #[test]
    fn a_length_the_process_cannot_hold_is_refused_by_name() {
        let refused = hold(u64::MAX).expect_err("no process holds 2^64 bytes");
        assert_eq!(refused, NoRoom { length: u64::MAX });
        assert_eq!(
            refused.to_string(),
            "the file is 18446744073709551615 bytes and this process cannot hold it"
        );
        // `isize::MAX` is where `try_reserve_exact` refuses on capacity alone, whatever the
        // machine; the file this module was written for is 6 001 925 614 bytes and was refused
        // by the process's limit through the same arm.
        let too_long = u64::try_from(isize::MAX)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        assert_eq!(hold(too_long), Err(NoRoom { length: too_long }));
        assert!(hold(0).is_ok_and(|bytes| bytes.is_empty()));
    }

    /// The refusal travels inside an `io::Error` of the kind a host tests for.
    #[test]
    fn a_refused_file_is_an_out_of_memory_error_carrying_the_length() {
        let error = io::Error::new(io::ErrorKind::OutOfMemory, NoRoom { length: 7 });
        assert_eq!(error.kind(), io::ErrorKind::OutOfMemory);
        let inner = error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<NoRoom>())
            .copied();
        assert_eq!(inner, Some(NoRoom { length: 7 }));
    }

    /// The document holds the vector a host read, where it was: no second copy of the file.
    ///
    /// Run against `Arc<[u8]>` storage the addresses differ, because `Arc<[u8]>: From<Vec<u8>>`
    /// copies — which is the allocation that took a 5.6 GB document down (ADR 0795).
    #[test]
    fn a_document_holds_the_vector_it_was_opened_from() {
        use std::fmt::Write as _;

        let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                    2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";
        let mut file = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for object in body.split_inclusive("endobj\n") {
            offsets.push(file.len());
            file.push_str(object);
        }
        let xref_at = file.len();
        file.push_str("xref\n0 3\n0000000000 65535 f \n");
        for offset in offsets {
            let _ = writeln!(file, "{offset:010} 00000 n ");
        }
        let _ = write!(
            file,
            "trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let bytes = file.into_bytes();
        let address = bytes.as_ptr();
        let length = bytes.len();
        let document = crate::Document::open(bytes).expect("the fixture opens");
        let held = document.bytes().whole().expect("in memory");
        assert!(std::ptr::eq(held.as_ptr(), address));
        assert_eq!(held.len(), length);
        assert!(document.catalog().is_ok());
    }

    /// An ordinary file reads as `std::fs::read` reads it.
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn an_ordinary_file_is_read_whole() {
        let directory = scratch("whole");
        let path = directory.join("small.pdf");
        std::fs::write(&path, b"%PDF-1.7\n%%EOF\n").expect("a small file");
        let bytes = read_file(&path).expect("a small file is readable");
        assert_eq!(bytes, b"%PDF-1.7\n%%EOF\n");
        assert!(read_file(&directory.join("absent.pdf")).is_err());
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }

    /// A file on disk reads nothing at open, answers its length, and reads ranges clipped to
    /// the file exactly as a slice would.
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn a_file_on_disk_is_read_by_range_and_clipped_at_its_end() {
        let directory = scratch("ranges");
        let path = directory.join("ranged.pdf");
        std::fs::write(&path, b"0123456789").expect("a small file");
        let disk = FileBytes::on_disk(&path).expect("opens");
        let memory = FileBytes::from(b"0123456789".to_vec());
        assert!(disk.is_on_disk() && !memory.is_on_disk());
        assert_eq!(disk.len(), 10);
        let reversed = Range { start: 5, end: 2 };
        for range in [0..0, 0..3, 3..7, 7..10, 8..20, 10..12, 12..14, reversed] {
            assert_eq!(
                disk.read(range.clone()),
                memory.read(range.clone()),
                "{range:?}"
            );
        }
        assert_eq!(disk.whole().expect("small"), b"0123456789");
        assert!(disk.read_failure().is_none());
        assert!(
            FileBytes::on_disk(&directory).is_err(),
            "a directory is refused"
        );
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }

    /// A file handed over as an open handle is read to the length the opener stated, and the
    /// descriptor a host hands on is the file's own.
    ///
    /// The shape the confined worker receives a document in (ADR 0812): a `File` it did not
    /// open and a length it cannot ask the file system for. A stated length shorter than the
    /// file reads as a file of that length; one longer reads to the file's end, as
    /// [`FileBytes::on_disk`] says a file that shrank does.
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn a_handed_file_is_read_to_the_length_its_opener_stated() {
        let directory = scratch("handed");
        let path = directory.join("handed.pdf");
        std::fs::write(&path, b"0123456789").expect("a small file");

        let opened = File::open(&path).expect("opens");
        let exact = FileBytes::from_handle(opened, 10).expect("a handle is held");
        assert!(exact.is_on_disk());
        assert_eq!(exact.len(), 10);
        assert_eq!(
            exact.read(3..7),
            FileBytes::from(b"0123456789".to_vec()).read(3..7)
        );

        let short =
            FileBytes::from_handle(File::open(&path).expect("opens"), 4).expect("a handle is held");
        assert_eq!(short.len(), 4);
        assert_eq!(short.read(0..10).as_ref(), b"0123");
        assert_eq!(short.whole().expect("small"), b"0123");

        let long = FileBytes::from_handle(File::open(&path).expect("opens"), 16)
            .expect("a handle is held");
        assert_eq!(long.len(), 16);
        assert_eq!(long.read(8..16).as_ref(), b"89");
        // A length past what a `usize` addresses is refused by name; on the 64-bit targets this
        // runs on there is no such `u64`, so the refusal is the same arm `hold` is tested through
        // and is not exercised here.

        #[cfg(unix)]
        {
            assert!(
                exact.descriptor().is_some(),
                "a file on disk has a descriptor"
            );
            assert!(
                FileBytes::from(b"abc".to_vec()).descriptor().is_none(),
                "bytes in memory have none"
            );
        }
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }

    /// A prefix reads as a file of its own length, in memory and on disk alike.
    ///
    /// §7.5.6's revision boundary is a byte offset, and what a caller does with one is open the
    /// bytes before it as the document they were. So the two things a prefix owes are that it
    /// *ends* where it was asked to — a read past its end comes back short, exactly as a file's
    /// does — and that it is a different file from the one it came from, which is what keeps a
    /// cache keyed on [`FileBytes::same`] from handing a revision's answers to the whole file.
    ///
    /// **And a third, which is a security property rather than a reading one**: on disk it is the
    /// *same descriptor*. A duplicate would be `fcntl(fd, F_DUPFD_CLOEXEC)`, which `pdf_sandbox`'s
    /// filter kills the process for, and it would spend one of the confined worker's eight
    /// descriptors per prefix. The assertion is the raw number, because that is the thing the
    /// kernel would have changed.
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn a_prefix_is_a_file_of_its_own_length_held_either_way() {
        let directory = scratch("prefix");
        let path = directory.join("prefixed.pdf");
        std::fs::write(&path, b"0123456789").expect("a small file");

        for whole in [
            FileBytes::from(b"0123456789".to_vec()),
            FileBytes::on_disk(&path).expect("opens"),
        ] {
            let head = whole.prefix(4).expect("a prefix of a small file");
            assert_eq!(head.len(), 4);
            assert_eq!(head.read(0..10).as_ref(), b"0123");
            assert_eq!(head.whole().expect("small"), b"0123");
            assert!(
                !head.same(&whole),
                "a prefix is a different file from the one it came from"
            );
            assert_eq!(
                whole.prefix(64).expect("clipped").len(),
                10,
                "a length past the end gives the file"
            );
            assert_eq!(whole.prefix(0).expect("empty").len(), 0);
            assert_eq!(
                head.is_on_disk(),
                whole.is_on_disk(),
                "a prefix is held the way the file it came from is held"
            );
            #[cfg(unix)]
            {
                use std::os::fd::AsRawFd as _;
                assert_eq!(
                    head.descriptor().map(|held| held.as_raw_fd()),
                    whole.descriptor().map(|held| held.as_raw_fd()),
                    "a prefix on disk shares the descriptor rather than duplicating one"
                );
            }
        }
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }

    /// A window grows until the parse examined nothing at its end, and never past the file.
    ///
    /// The reader here counts how far it looked and asks for more whenever the window ended
    /// before the closing `>`, which is the shape every parser in this crate reports through
    /// [`crate::Parser::examined`].
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn a_window_grows_to_what_the_reader_examined_and_stops_at_the_file() {
        let directory = scratch("windows");
        let path = directory.join("windowed.pdf");
        let mut file = b"<".to_vec();
        file.extend(std::iter::repeat_n(b'x', 10_000));
        file.push(b'>');
        file.extend(b"tail");
        std::fs::write(&path, &file).expect("a small file");
        let disk = FileBytes::on_disk(&path).expect("opens");
        let memory = FileBytes::from(file.clone());

        let bracketed = |bytes: &[u8], _at: usize, _short: bool| {
            let close = bytes.iter().position(|byte| *byte == b'>');
            let examined = close.map_or(bytes.len(), |at| at.saturating_add(1));
            (
                close.map(|at| bytes.get(..=at).unwrap_or_default().to_vec()),
                examined,
            )
        };
        let mut attempts = 0usize;
        let from_disk = disk.parse_from(0, 16, |bytes, at, short| {
            attempts = attempts.saturating_add(1);
            bracketed(bytes, at, short)
        });
        let from_memory = memory.parse_from(0, 16, bracketed);
        assert_eq!(from_disk, from_memory);
        assert_eq!(from_disk.map(|found| found.len()), Some(10_002));
        assert!(attempts > 1, "a 16-byte window had to grow");

        // From inside the tail, where nothing closes: both readers examine to the end and both
        // answer `None`, and the window is told it is not short once it reaches the file's end.
        let mut told_short = Vec::new();
        let none = disk.parse_from(10_002, 2, |bytes, at, short| {
            told_short.push(short);
            bracketed(bytes, at, short)
        });
        assert_eq!(none, None);
        assert_eq!(told_short.last(), Some(&false));
        assert_eq!(memory.parse_from(10_002, 2, bracketed), None);

        // Past the end, both hand the reader nothing.
        assert_eq!(disk.parse_from(20_000, 4, bracketed), None);
        assert_eq!(memory.parse_from(20_000, 4, bracketed), None);
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }

    /// A window over nothing but white space moves to the run's last byte rather than growing
    /// over the run, and reads what a whole file's reader reads (ADR 8037, ISO 32000-2 §7.2.3).
    ///
    /// The witness is the shape `doc/todo/10` section 3 found on a 4.6 GB file: an offset in a
    /// run of NUL — white space by §7.2.3's Table 1 — with a token after it, and a run that
    /// reaches the file's end. The reader skips white space and takes one regular token, as the
    /// lexer does, and says it examined everything it skipped. A window that grew over the run would
    /// be the run's length; the budget is the first window from the run's last byte, and the run
    /// is read a stride at a time and dropped.
    #[cfg_attr(
        miri,
        ignore = "reads a real file: Miri runs under isolation and has no file system"
    )]
    #[test]
    fn a_window_of_white_space_moves_past_the_run_instead_of_growing_over_it() {
        const RUN: usize = 24 << 20;
        let directory = scratch("white-space-run");
        let path = directory.join("run.pdf");
        let mut file = b" ".to_vec();
        file.extend(std::iter::repeat_n(0u8, RUN));
        file.extend(b"\r\n\t obj\n");
        file.extend(std::iter::repeat_n(0u8, RUN));
        std::fs::write(&path, &file).expect("a file of two runs");
        let disk = FileBytes::on_disk(&path).expect("opens");
        let memory = FileBytes::from(file.clone());
        let token_at = RUN.saturating_add(5);

        // The token, where it begins in the file, and the widest slice the reader was handed.
        let token = |bytes: &[u8], at: usize, _short: bool| {
            let start = bytes
                .iter()
                .position(|&byte| !crate::lexer::is_whitespace(byte));
            let found = start.map(|start| {
                let rest = bytes.get(start..).unwrap_or_default();
                let length = rest
                    .iter()
                    .position(|&byte| !crate::lexer::is_regular(byte))
                    .unwrap_or(rest.len());
                (
                    rest.get(..length).unwrap_or_default().to_vec(),
                    at.saturating_add(start),
                    start.saturating_add(length),
                )
            });
            let examined = found
                .as_ref()
                .map_or(bytes.len(), |(_, _, end)| end.saturating_add(1));
            (found.map(|(token, place, _)| (token, place)), examined)
        };

        for (offset, expected) in [
            (0, Some((b"obj".to_vec(), token_at))),
            (token_at.saturating_add(4), None),
        ] {
            let mut widest = 0usize;
            let started = std::time::Instant::now();
            let from_disk = disk.parse_from(offset, 16, |bytes, at, short| {
                widest = widest.max(bytes.len());
                token(bytes, at, short)
            });
            let elapsed = started.elapsed();
            assert_eq!(from_disk, expected, "from {offset}");
            assert_eq!(
                memory.parse_from(offset, 16, token),
                expected,
                "from {offset}, in memory"
            );
            // The memory budget: the first window, never the run.
            assert!(widest <= 16, "a {widest}-byte window over a {RUN}-byte run");
            // The time budget: the run is read once, a stride at a time — a few milliseconds a
            // run here, and a bound loose enough for a loaded machine, against the seconds a
            // window doubling to the run would spend.
            assert!(
                elapsed < std::time::Duration::from_secs(5),
                "{elapsed:?} over the run"
            );
        }
        assert_eq!(disk.read_failure(), None);
        std::fs::remove_dir_all(&directory).expect("the temporary directory is removable");
    }
}
