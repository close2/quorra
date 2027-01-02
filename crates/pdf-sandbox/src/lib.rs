//! Process isolation for untrusted image decoding.
//!
//! Confines the code that decodes JBIG2, JPEG 2000, CCITT fax and JPEG to an unprivileged process
//! with no filesystem and no network, using seccomp-BPF to restrict system calls and Landlock to
//! restrict filesystem reachability. The privileged process holds the document; the worker
//! receives one image's bytes at a time over a pipe and returns samples over another. It
//! never learns which document they came from, and it cannot ask.
//!
//! **Those two mechanisms are Linux's, and this crate builds everywhere.** macOS has its own: a
//! Seatbelt profile that denies every operation, entered by the worker as Linux's filter is, and
//! the memory ceiling held by the process that started it ([`watch`], ADR 4521). Windows' are laid on
//! by the process that starts the worker: a job object's memory ceiling, win32k's system calls
//! refused, a restricted token, and an `AppContainer` where the worker's folder grants one (ADR
//! 5285). A worker that any layer did not hold says which, in
//! [`lockdown::Confinement::shortfall`], because the thing that must not happen is a caller
//! believing itself confined when it is not. The decision and its argument are ADR 0194.
//!
//! # Why this is not redundant with Rust
//!
//! It would be, if memory corruption were the only thing that goes wrong. The decoders this
//! isolates are written here, in Rust, with `#![forbid(unsafe_code)]`, so the class of bug
//! that made JBIG2 famous — FORCEDENTRY was an integer overflow into a heap write — cannot
//! occur in them. Three things remain, and each is a reason the boundary exists:
//!
//! - **Resource exhaustion.** Rust does not bound memory or time. A JBIG2 symbol dictionary
//!   can name a hundred thousand symbols in a few hundred bytes, and a JPEG 2000 codestream
//!   can declare a tile grid whose product overflows any sane working set. Refusing those by
//!   hand at every allocation site is a discipline; an address-space limit on a separate
//!   process is a fact.
//! - **Panics.** This workspace builds release binaries with `panic = "abort"`. A slice
//!   index this crate's authors got wrong on one malformed file would take the viewer down
//!   with the document open. In a worker it takes the worker down, and the image reports as
//!   undecodable while the rest of the page draws.
//! - **What comes later.** If a codec this project cannot reasonably write in Rust ever has
//!   to be linked — JPEG 2000's more exotic extensions, a future format — the boundary that
//!   contains it has to already exist, with the protocol already narrow. A sandbox retrofitted
//!   around a C library is a sandbox designed by that library's needs.
//!
//! # The shape of it
//!
//! [`Sandbox::shared`] hands out a lazily-started worker: nothing is spawned until the first
//! image that needs one, because startup latency is a first-class requirement and most
//! documents contain neither codec. The worker is a separate program, [`WORKER_PROGRAM`],
//! found next to the running executable. It applies [`lockdown::apply`] before reading a
//! single byte of anything, and answers requests until its input closes.
//!
//! A worker that dies — killed by its own seccomp filter, by the address-space limit, or by
//! a panic — is *reported*, not retried in-process. Falling back to decoding in the parent
//! "just this once" would defeat the whole arrangement, so there is no code path that does
//! it. The next request starts a fresh worker.
//!
//! # The isolation is a choice, and its default is the safe one
//!
//! [`set_isolation`] turns the worker off, and [`Isolation::Sandboxed`] is what you get if
//! nobody calls it. A reader whose documents are their own — a scanner's output, a build
//! system's invoices — is paying a process spawn and a pipe round trip for a threat they do
//! not have, and it is not this crate's place to insist. What is this crate's place is to
//! make the choice explicit, default it to confinement, and write down what turning it off
//! costs:
//!
//! - a decoder panic aborts the viewer with the document open, rather than costing one image;
//! - the address-space limit is gone, so a decompression bomb is bounded only by the
//!   machine;
//! - the deadline bounds the caller's wait and not the work: a decode that overruns it is
//!   abandoned on its own thread rather than killed, and may never finish ([`in_process`]);
//! - the no-filesystem, no-network property is gone with it.
//!
//! What it does not cost is memory safety in the JBIG2, JPEG 2000 and fax decoders: each is
//! `#![forbid(unsafe_code)]` with no unsafe dependency, in process or out of it. That is why this
//! can be a flag at all. **Two codecs are the exception the flag also moves**, and it is said here
//! rather than left to be found: `mozjpeg-rs` forbids `unsafe` in its own source and its SIMD
//! dependencies carry it (ADR 2138), and `zune-jpeg`, which decodes `DCTDecode`, carries `unsafe`
//! of its own — so a process that turns the worker off runs that code over a document's bytes in
//! itself. `pdf-model` sends its `DCTDecode` frames here like any other codec's: the worker decodes in
//! bands on threads straight into a region it keeps across requests (ADRs 4303, 4304, 4321, 4503,
//! 4561, 4673 to 4675), and the shared sandbox runs a small pool of workers, started as a page's
//! frames ask for them, so that those frames decode beside each other as they would in place (ADRs
//! 4909, 4910). [`jpeg::decode_in_place`] is the same decode in this process, for a caller that has
//! measured a reason to take it.
//!
//! # The one encoder
//!
//! [`Request::Dct`] is the one request that is not a decode: samples in, ISO 32000-2 §7.4.8's
//! baseline JPEG out ([`encode_dct`]), for the transform suite's `optimize --images` and `render
//! --format jpeg` and for nothing a document can ask for. It is here because the samples it is
//! handed were decoded from an untrusted file and the encoder's dependencies carry `unsafe`, so the
//! worker's filter, its Landlock ruleset and its gigabyte are where the two meet; the system-call
//! set is the decoders', unchanged, since an encode asks the kernel for nothing a decode does not
//! (ADR 2138).

#![forbid(unsafe_code)]
// `landlock`, `seccompiler` and `rustix` each wrap the raw system calls in safe interfaces,
// and `libc` is used here only for its system-call *numbers*, which are constants. So the
// crate that exists to touch the most dangerous interfaces in the tree needs no `unsafe` of
// its own, and says so in the same way every other crate here does — **and that is the
// constraint a Windows or macOS confinement would have to meet too**, which is why the
// platform without one gets no confinement rather than an `unsafe` block (ADR 0194).

pub mod beside;
mod clock;
mod decode;
mod encode;
pub mod in_process;
pub mod jpeg;
pub mod last_words;
pub mod lockdown;
#[cfg(target_os = "linux")]
mod lockdown_linux;
#[cfg(target_os = "macos")]
mod lockdown_macos;
#[cfg(windows)]
mod lockdown_windows;
#[cfg(any(windows, test))]
mod piped;
mod protocol;
#[cfg(target_os = "linux")]
mod region;
pub mod untrusted;
pub mod watch;
#[cfg(windows)]
mod windows_start;
mod worker;

/// Ceiling on an interpreter's address space, in bytes.
///
/// Four times the decoder's, and the multiplier is derived rather than chosen. A rasteriser is
/// asked for a whole page at a whole magnification, and `viewer_core`'s own `MAX_PIXELS` bounds
/// one at 2²⁸ pixels — which is the decoder's ceiling exactly, in RGBA, for the raster alone.
/// Beside it live the document's bytes, the display list, the glyph outlines and a rasteriser's
/// scratch sheet on every core, so a ceiling equal to the pixel budget would refuse pages the
/// viewer permits. Four gibibytes leaves room for all of that and is still a bound: a document
/// that reaches it has asked for more than any page needs.
///
/// Public because what runs under it divides it: `pdf_model`'s resident account takes its total
/// from this figure less a stated headroom (ADR 4485), so that a page the worker cannot hold is
/// refused by name before the kernel ends the worker. Installed on Linux only; elsewhere it is the
/// figure the account is derived from all the same.
pub const INTERPRETER_ADDRESS_SPACE_LIMIT: u64 = 4 << 30;

// The processor-time allowance a host waits for a confined worker's answer under (ADR 3133), public
// because `pdf-media-worker`'s host waits for its worker the way this crate waits for its own.
pub use clock::{Allowance, Ended};
pub use in_process::{MEANWHILE_SLICE, decode_here, decode_here_within, run_here_within};
pub use protocol::{
    Bilevel, CcittParameters, Colour, DctComponents, DctParameters, Jpeg, JpegOutput,
    MAX_PRECISION, Raster, Request, Rows, Window,
};
pub use worker::serve;

use std::collections::HashMap;
#[cfg(unix)]
use std::io::Read as _;
#[cfg(unix)]
use std::io::Write as _;
use std::path::{Path, PathBuf};
#[cfg(all(unix, not(target_os = "linux")))]
use std::process::ChildStdin;
use std::process::Command;
#[cfg(unix)]
use std::process::{Child, ChildStdout, Stdio};
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use lockdown::Confinement;

/// Where image decoding happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Isolation {
    /// In a confined worker process. The default.
    #[default]
    Sandboxed,
    /// In this process, with no confinement, no memory bound but the machine's, and a deadline
    /// on the caller's wait rather than on the decode ([`in_process`]).
    ///
    /// Faster by a process spawn and a pipe round trip, and appropriate for documents whose
    /// origin the reader trusts. See the crate documentation for what it gives up.
    InProcess,
}

/// The process-wide isolation policy.
///
/// A `static` because this is a property of the *process*, decided once by whoever started
/// it, in the same category as a umask — not a property of a document, a page or an image.
/// Threading it through `Document`, `Page` and the content interpreter to reach the one
/// function that reads it would put a security posture in four API signatures that have no
/// opinion about security, which is a worse arrangement than this one, not a better one.
static ISOLATION: AtomicU8 = AtomicU8::new(SANDBOXED);

/// [`Isolation::Sandboxed`] as stored in [`ISOLATION`].
const SANDBOXED: u8 = 0;
/// [`Isolation::InProcess`] as stored in [`ISOLATION`].
const IN_PROCESS: u8 = 1;

/// Sets where image decoding happens, for this process.
///
/// Call it from `main`, before a document is opened. Calling it later is not an error and
/// not a race — each decode reads the current value — but it means two images in one
/// document were decoded under different rules, which is a thing nobody wants to debug.
pub fn set_isolation(isolation: Isolation) {
    let value = match isolation {
        Isolation::Sandboxed => SANDBOXED,
        Isolation::InProcess => IN_PROCESS,
    };
    ISOLATION.store(value, Ordering::Relaxed);
}

/// Returns where image decoding happens.
#[must_use]
pub fn isolation() -> Isolation {
    match ISOLATION.load(Ordering::Relaxed) {
        IN_PROCESS => Isolation::InProcess,
        // Anything else is the default, and the default is the confined one. A policy byte
        // that has somehow become a value this build does not know must not read as
        // "unconfined".
        _ => Isolation::Sandboxed,
    }
}

/// How many decodes in this process the wall clock has refused: [`SandboxError::Stalled`],
/// [`SandboxError::Overran`] and [`SandboxError::TooManyOverran`], each counted once as it is
/// returned.
///
/// **What a caller that must be a function of the bytes reads before it records anything.** Each
/// of the three leaves an image undrawn for a reason the machine's load decided, so a run that
/// counts one has measured the machine as well as the document: the golden refuses to record such
/// a run (ADR 3133), and the oracle and the corpus walks refuse to judge one (ADR 3149). A count
/// rather than a flag on the page's report, because the report is the document's and its words
/// are what the golden digests.
#[must_use]
pub fn wall_clock_refusals() -> u64 {
    WALL_CLOCK_REFUSALS.load(Ordering::Relaxed)
}

/// [`wall_clock_refusals`]'s count.
static WALL_CLOCK_REFUSALS: AtomicU64 = AtomicU64::new(0);

/// Counts `outcome` in [`wall_clock_refusals`] when the wall clock decided it, and returns it.
fn counted<T>(outcome: Result<T, SandboxError>) -> Result<T, SandboxError> {
    if outcome.as_ref().is_err_and(SandboxError::is_the_machines) {
        WALL_CLOCK_REFUSALS.fetch_add(1, Ordering::Relaxed);
    }
    outcome
}

/// Decodes an image under the process's isolation policy.
///
/// This is what callers should use. [`Sandbox::shared`] is the confined path named
/// explicitly, which is what the tests of the confinement itself want.
///
/// # Errors
///
/// See [`SandboxError`]. Every variant is reportable as "this image could not be drawn";
/// none is a reason to stop rendering the page.
pub fn decode(request: &Request<'_>) -> Result<Decoded, SandboxError> {
    decode_keeping(request, None)
}

/// [`decode()`], keeping of a [`Request::Jpeg`]'s frame only the samples in `window` where the
/// frame holds it ([`Jpeg::window`] says whether it did); any other request's answer is whole.
///
/// **Through a worker the whole frame never reaches this process's heap** (ADR 6941): the copy out
/// of the worker's region reads the window's rows and columns and no others, and a region made
/// for this answer alone is mapped without populating it, so the pages the window does not cross
/// are never this process's either. Decoded in this process, or framed on the pipe, the whole
/// frame exists already and the window is copied from it.
///
/// # Errors
///
/// As [`decode()`]'s.
pub fn decode_keeping(
    request: &Request<'_>,
    window: Option<Window>,
) -> Result<Decoded, SandboxError> {
    let here = |decoded: Result<Decoded, SandboxError>| match (decoded, window) {
        (Ok(Decoded::Jpeg(jpeg)), Some(window)) => Ok(Decoded::Jpeg(jpeg.kept(window))),
        (decoded, _) => decoded,
    };
    match (isolation(), request) {
        // A full-resolution decode the ordinary worker's ceiling cannot hold goes to a worker
        // started for it; one that fits is the ordinary worker's to answer (ADR 1333).
        (Isolation::Sandboxed, Request::JpxWhole { samples, .. })
            if *samples > decode::MAX_SAMPLES =>
        {
            Sandbox::whole(*samples).decode(request)
        }
        // A frame the ordinary worker's ceiling cannot hold goes to a worker sized for it, as a
        // full-resolution JPEG 2000 does (ADR 4283).
        (Isolation::Sandboxed, Request::Jpeg { data, .. }) => match jpeg::worker_samples(data) {
            Some(samples) => Sandbox::whole(samples).decode_keeping(request, window),
            None => Sandbox::shared().decode_keeping(request, window),
        },
        (Isolation::Sandboxed, _) => Sandbox::shared().decode(request),
        // A process behind its own filter decodes on its own thread: starting the kept thread
        // asks for `prctl` (the thread's name), and a thread's first allocation may ask glibc's
        // arena question of the kernel — both killed by the filter. Its time is bounded from
        // outside instead, by whoever holds its `Canceller` (ADR 1447).
        (Isolation::InProcess, _) if lockdown::is_confined() => here(decode_here(request)),
        (Isolation::InProcess, _) => here(decode_here_within(request, REQUEST_TIMEOUT)),
    }
}

/// The name of the worker program, **without the platform's executable suffix**.
///
/// It is a separate executable rather than this one re-invoked with a flag. Both work; this
/// way round means the decoding path cannot be reached in-process by accident, because the
/// only code that calls it lives in a program whose whole `main` is to confine itself
/// first.
///
/// Windows spells the same program `pdf-sandbox-worker.exe`, which is [`worker_file_name`]'s
/// subject: this is the name Cargo is given, and the file on disk is that name plus
/// `std::env::consts::EXE_SUFFIX`.
pub const WORKER_PROGRAM: &str = "pdf-sandbox-worker";

/// The worker's file name on this platform: [`WORKER_PROGRAM`] plus the executable suffix.
///
/// **A separate function because the search below tests `is_file`**, and a path missing the
/// `.exe` a Windows filesystem requires is not a file — so a viewer looking beside itself would
/// have concluded the worker was absent and refused every JBIG2 and JPEG 2000 image, which is a
/// quietly reduced program of exactly the kind the release notes warn about.
#[must_use]
pub fn worker_file_name() -> String {
    format!("{WORKER_PROGRAM}{}", std::env::consts::EXE_SUFFIX)
}

/// Environment variable naming the worker program explicitly.
///
/// Set it when the executable is not installed alongside its worker and is not in a Cargo
/// build directory that [`beside::program`] recognises.
pub const WORKER_PATH_VARIABLE: &str = "PDF_SANDBOX_WORKER";

/// The most samples the ordinary worker decodes a JPEG 2000 image to at full resolution: the
/// budget [`Request::Jpx`] steps down to, and the one a [`Request::JpxWhole`] stating no more
/// than it is answered within, by the ordinary worker (ADR 1333).
pub const ORDINARY_SAMPLES: u64 = decode::MAX_SAMPLES;

/// The largest bilevel grid, in the filter's own pixels, that a `CCITTFaxDecode` or `JBIG2Decode`
/// request asking for a reduction above 1 is decoded at (ADR 6669); past it the request is
/// refused by name.
pub const REDUCED_BILEVEL_PIXELS: u64 = decode::MAX_REDUCED_PIXELS;

/// The most samples a reduced bilevel decode delivers, one byte each (ADR 6669): a caller picks
/// the reduction that brings the grid within it.
pub const REDUCED_BILEVEL_SAMPLES: u64 = decode::MAX_REDUCED_SAMPLES;

/// How much processor time a single decode may spend before the worker is killed.
///
/// The worker's processor time **on this request**, read and enforced by the parent: the worker
/// cannot be trusted to time itself, and a cumulative limit would eventually kill a healthy
/// long-lived worker for the crime of having decoded a lot of images. Processor time rather than
/// wall clock because what a decode returns is part of the page, and the page must be a function
/// of its bytes, not of the machine's load; the wall clock stays behind it as a ceiling of
/// ten times this, refused as [`SandboxError::Stalled`] (ADR 3133). Thirty
/// seconds is the same budget the corpus gate gives an entire document to a reference renderer,
/// so an image that spends it is not slow, it is not returning.
///
/// The in-process path ([`decode_here_within`]) holds its decoding thread to the same length of
/// that thread's processor time and the same ceiling, abandoning rather than killing, because a
/// thread it cannot stop is all it has to bound ([`in_process`], ADR 3150), and so does
/// [`run_here_within`] for `pdf-model`'s `DCTDecode` (ADR 3289).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Largest response this will accept from a worker, in bytes.
///
/// The worker is the untrusted side of this boundary. Its answers are bounded and checked
/// here for the same reason the document's own numbers are: a length is a claim, and a
/// claim from a process that may have been subverted is worth less than one from a file.
const MAX_RESPONSE: usize = 1 << 28;

/// Why an image could not be decoded in the sandbox.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SandboxError {
    /// The worker program could not be found.
    #[error(
        "the sandbox worker `{WORKER_PROGRAM}` was not found in the folder of {executable} — build it \
         with `cargo build -p pdf-sandbox --bins`, or name it with ${WORKER_PATH_VARIABLE}"
    )]
    WorkerMissing {
        /// The executable whose directory was searched.
        executable: PathBuf,
    },
    /// The worker program could not be started.
    #[error("starting the sandbox worker failed: {0}")]
    Spawn(#[source] std::io::Error),
    /// The worker speaks this protocol and was built from a different tree.
    ///
    /// **Its own name, because every other outcome of finding one would be a lie.** A worker
    /// from an older build answers every request, correctly for the decoders it has — so its
    /// refusals arrive worded as decoders' refusals and read as the document's defect (ADR
    /// 0458).
    ///
    /// The clause is why that distinction is not a small one. ISO 32000-2 §7.4.7:
    ///
    /// > JBIG2 explicitly defines the requirements of a compliant bitstream, and thus defines
    /// > decoder behaviour.
    ///
    /// A conforming bit stream has one decoding, and ISO/IEC 14492 is where it is defined — so
    /// a refusal with a *number* in it is never something this standard states about the file.
    /// It is a budget belonging to whichever binary answered, and naming that binary is what
    /// makes the sentence true. §7.4.6 and §7.4.9 travel the same pipe and inherit the same
    /// argument.
    ///
    /// Nothing here is a security claim: a subverted worker can send whatever identity it
    /// likes, and what this names is a stale binary.
    #[error(
        "the sandbox worker at {program} was built from a different tree than this program \
         (it says {theirs}, this build is {ours}) — rebuild it with `cargo build -p \
         pdf-sandbox --bins`, and look for a stale copy of `{WORKER_PROGRAM}` beside the \
         running executable, which is searched first"
    )]
    WorkerMismatch {
        /// The worker that was started.
        program: PathBuf,
        /// The identity it sent.
        theirs: String,
        /// This program's own.
        ours: String,
    },
    /// The worker stopped before answering.
    ///
    /// This is the expected outcome for an image that trips a bound: the address-space limit
    /// aborts it, and the seccomp filter kills it outright. Either way the page reports an
    /// undecodable image and the viewer keeps running.
    #[error("the sandbox worker stopped without answering ({detail})")]
    WorkerDied {
        /// How it stopped, as far as the parent can tell.
        detail: String,
    },
    /// The worker spent its processor time without answering: `REQUEST_TIMEOUT`, the longer
    /// budget a worker for full-resolution decodes is given ([`Sandbox::whole`]), or the one a
    /// caller stated ([`Sandbox::with_timeout`]). The worker is killed, and the decode with it.
    ///
    /// The image's own refusal: the same bytes spend the same processor time on any machine.
    #[error("the sandbox worker did not answer within the time it was given")]
    TimedOut,
    /// The worker neither answered nor spent its processor budget before the wall-clock ceiling,
    /// or, where its processor time cannot be read, did not answer within the wall clock that is
    /// then the whole budget. The worker is killed, and the decode with it.
    ///
    /// **The machine's refusal, and its own variant for that reason**: a stopped or starved worker
    /// spends no processor time, so what decided this is the load, and the same bytes decode on a
    /// quieter run. A caller whose output must be a function of the bytes — the golden, the oracle
    /// — counts these with [`wall_clock_refusals`] and refuses to record a run that had one (ADR
    /// 3133).
    #[error(
        "the sandbox worker did not answer within {after:?} of wall-clock time, a bound the \
         machine's load decides as much as the image does, so the image is not known to be at \
         fault (ADR 3133)"
    )]
    Stalled {
        /// The wall-clock length of the wait it outlasted.
        after: Duration,
    },
    /// An in-process decode spent its processor budget without finishing, and was abandoned
    /// rather than stopped: a thread cannot be killed, so it runs on until it ends ([`in_process`]).
    ///
    /// The image's own refusal, as [`SandboxError::TimedOut`] is the worker's: the same bytes
    /// spend the same processor time on any machine (ADR 3150).
    #[error(
        "the decode spent {budget:?} of processor time without finishing and was abandoned on \
         its own thread, where it runs on until it ends: a decode in this process cannot be \
         stopped, only left (ADR 1447, ADR 3150)"
    )]
    Exhausted {
        /// The processor budget it spent.
        budget: Duration,
    },
    /// An in-process decode neither finished nor spent its processor budget before the wall-clock
    /// ceiling, or, where its thread's processor time cannot be read, did not finish within the
    /// wall clock that is then the whole budget; it was abandoned as [`SandboxError::Exhausted`]
    /// is.
    ///
    /// The machine's refusal, as [`SandboxError::Stalled`] is the worker's (ADR 3133, ADR 3150).
    #[error(
        "the decode did not finish within {after:?} of wall-clock time, a bound the machine's \
         load decides as much as the image does, and was abandoned on its own thread, where it \
         runs on until it ends: a decode in this process cannot be stopped, only left (ADR 1447, \
         ADR 3150)"
    )]
    Overran {
        /// The wall-clock length of the wait it outlasted.
        after: Duration,
    },
    /// An in-process decode was not started, because as many abandoned decodes as
    /// [`in_process::MAX_ABANDONED`] admits are still running.
    ///
    /// Counted as the machine's ([`SandboxError::is_the_machines`]) whatever abandoned them:
    /// whether an abandoned decode has ended by the time the next is asked for is a matter of wall
    /// clock (ADR 3150).
    #[error(
        "{running} earlier decodes in this process overran their deadline and are still running, \
         which is as many as it lets run at once, so this image is not decoded; the confined \
         worker, which kills what overruns, has no such limit (ADR 1447)"
    )]
    TooManyOverran {
        /// How many were still running.
        running: usize,
    },
    /// The thread an in-process decode runs on could not be started.
    #[error("starting the thread an in-process decode runs on failed: {0}")]
    Thread(#[source] std::io::Error),
    /// The pipe to or from the worker failed.
    #[error("the sandbox worker connection failed: {0}")]
    Connection(#[source] std::io::Error),
    /// The worker answered with something that is not a well-formed response.
    #[error("the sandbox worker sent a malformed response: {detail}")]
    Malformed {
        /// What was wrong with it.
        detail: String,
    },
    /// The worker decoded nothing and said why.
    ///
    /// This is the ordinary failure: a malformed or unsupported image. It carries the
    /// decoder's own words so that the page can name what it could not draw.
    #[error("{detail}")]
    Undecodable {
        /// The decoder's description of the problem.
        detail: String,
    },
}

impl SandboxError {
    /// Whether the wall clock, and so the machine's load, decided this refusal rather than the
    /// image: [`SandboxError::Stalled`], [`SandboxError::Overran`] and
    /// [`SandboxError::TooManyOverran`] (ADR 3133).
    #[must_use]
    pub fn is_the_machines(&self) -> bool {
        matches!(
            self,
            Self::Stalled { .. } | Self::Overran { .. } | Self::TooManyOverran { .. }
        )
    }
}

/// What a request is written to: on Linux one end of a socket pair, so that a region can be sent
/// beside a request (ADR 4304); elsewhere the worker's standard input as a pipe.
#[cfg(target_os = "linux")]
type ToWorker = std::os::unix::net::UnixStream;
#[cfg(all(unix, not(target_os = "linux")))]
type ToWorker = ChildStdin;
/// On Windows the pipe `windows-sandbox` made for the worker's standard input (ADR 5285), behind the
/// thread that writes it.
#[cfg(windows)]
type ToWorker = piped::Writer;

/// A worker process and the pipes to it.
#[derive(Debug)]
struct Connection {
    #[cfg(unix)]
    child: Child,
    /// The worker's process and the job object that holds it (ADR 5285).
    #[cfg(windows)]
    child: windows_start::Child,
    to_worker: ToWorker,
    /// The size of the worker's pool, which its processor time may be spent on at once (ADR 4303).
    threads: u32,
    /// The worker's output. A pipe on unix, where `poll` bounds a read directly; a channel
    /// fed by a reader thread on Windows, where nothing else can — see `read_exactly`.
    #[cfg(unix)]
    from_worker: ChildStdout,
    #[cfg(not(unix))]
    from_worker: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
    /// Bytes the reader thread delivered and the last read did not want.
    #[cfg(not(unix))]
    pending: Vec<u8>,
    confinement: Confinement,
    /// What the worker says on its standard error, until it is taken for the sentence that reports
    /// the worker's end; `None` where nothing listens.
    last_words: Option<last_words::LastWords>,
    /// The region kept from the last request that had one, sent again beside the next while it is
    /// large enough, so that its pages are allocated once (`region`, ADR 4503).
    #[cfg(target_os = "linux")]
    kept: Option<region::Region>,
    /// The memory ceiling the worker reported, held by this process where the worker cannot hold
    /// it on itself — macOS (`watch`, ADR 4521); `None` everywhere else.
    watch: Option<watch::Watch>,
    /// The worker's processor time as last read for a request's start (`clock::Readings`,
    /// ADR 6318).
    readings: clock::Readings,
}

/// The most decoder workers the shared sandbox runs at once, and never more than the threads of
/// the pool its callers decode on.
///
/// **Derived from what a page decodes at once** (ADR 4909). `pdf-model` decodes a page's images
/// ahead of their `Do` on the interpreter's pool, as many at once as `AHEAD_BUDGET`'s 128 MiB of
/// rasters admits, and an image's §11.6.5.2 soft mask is decoded beside it. The witness the pool
/// exists for, `22060_A1_01_Plans.pdf`, has four 2480 × 2630 photographs of 26.1 MB, each with a
/// `DCTDecode` mask: four admitted at once, eight frames. Eight workers let those decode side by
/// side as they do in place, where fewer queued them (ADR 4563 measured four).
///
/// **And bounded by memory.** A worker idles at about 3 MB resident and keeps one region of up to
/// `region::KEPT` (ADR 4503), sized to the largest frame it has answered. On the witness the eight
/// held 214 MiB resident between them at their peak, what its eight frames cost decoded side by
/// side in place; at worst eight regions are a gigabyte. A worker past the eighth would start only
/// for a ninth frame decoding at once, which no page's ahead budget asks for at that size, and each
/// is a process with its own gigabyte of address space.
const POOL: usize = 8;

/// The workers of one [`Sandbox`].
#[derive(Debug, Default)]
struct Workers {
    /// Started, and serving no request.
    idle: Vec<Connection>,
    /// Started and not yet ended: the idle ones and the ones serving a request.
    live: usize,
}

/// A handle to the sandboxed decoder.
#[derive(Debug)]
pub struct Sandbox {
    /// The workers started and not serving a request, and how many are alive: none until the
    /// first request, and one fewer after a worker dies.
    workers: Mutex<Workers>,
    /// Signalled when a worker is handed back or dies, for a request waiting on a full pool.
    returned: Condvar,
    /// The most workers this sandbox runs at once (ADR 4909): [`POOL`] for the shared sandbox,
    /// whose callers decode a page's images beside each other, and one for a sandbox a caller
    /// made for a budget of its own.
    size: usize,
    /// The samples a full-resolution decode may produce, for a worker started for them
    /// ([`Sandbox::whole`]); `None` for the ordinary worker.
    whole: Option<u64>,
    /// The processor budget a caller stated ([`Sandbox::with_timeout`]); `None` for the one derived
    /// from the worker's kind.
    timeout: Option<Duration>,
}

impl Sandbox {
    /// Returns the process-wide sandbox, without starting anything.
    ///
    /// The worker starts on the first request, not here. Documents needing neither codec are
    /// the common case and must not pay for one.
    #[must_use]
    pub fn shared() -> &'static Self {
        static SHARED: OnceLock<Sandbox> = OnceLock::new();
        SHARED.get_or_init(|| Self {
            workers: Mutex::default(),
            returned: Condvar::new(),
            size: POOL,
            whole: None,
            timeout: None,
        })
    }

    /// Returns a sandbox of its own whose worker is held to `timeout` of processor time for each
    /// request, and to ten times it of wall clock (ADR 3133), without starting anything.
    ///
    /// The ordinary worker's bounds otherwise. For a caller whose own budget is shorter than
    /// thirty seconds — a thumbnail, a test that a budget holds — and which is prepared to start
    /// a worker of its own for it; dropping the sandbox ends that worker.
    #[must_use]
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            workers: Mutex::default(),
            returned: Condvar::new(),
            size: 1,
            whole: None,
            timeout: Some(timeout),
        }
    }

    /// Returns the sandbox whose worker decodes a JPEG 2000 image at full resolution within
    /// `samples`, without starting anything.
    ///
    /// The ordinary worker's bounds are the viewer's: a gigabyte of address space, thirty
    /// seconds of processor time, a quarter-gigabyte answer — sized for [`Request::Jpx`], which steps a codestream
    /// over its budget down to a reduced resolution level as §7.4.9 NOTE 3 permits. A writer
    /// that must carry the image's own grid cannot take that step ([`Request::JpxWhole`]), and a
    /// budget large enough for such a grid is the **operator's** to state, not the reader's. So
    /// this worker is a separate process started with `samples` as its one argument, and every
    /// bound is derived from it before a byte is read: an address-space ceiling of sixteen bytes
    /// a sample (the ordinary worker's own ratio, never below its gigabyte), an answer of two
    /// bytes a sample, and thirty seconds of processor time for each `decode::MAX_SAMPLES` of
    /// them. The confinement is otherwise the ordinary decoder's, system-call list and all (ADR 1333).
    ///
    /// One sandbox per distinct budget, kept for the process: a verb states one budget for its
    /// run, so this is one more worker, not one per image.
    #[must_use]
    pub fn whole(samples: u64) -> Arc<Self> {
        static WHOLE: OnceLock<Mutex<HashMap<u64, Arc<Sandbox>>>> = OnceLock::new();
        let registry = WHOLE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut sandboxes = match registry.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        Arc::clone(sandboxes.entry(samples).or_insert_with(|| {
            Arc::new(Self {
                workers: Mutex::default(),
                returned: Condvar::new(),
                size: 1,
                whole: Some(samples),
                timeout: None,
            })
        }))
    }

    /// The bounds the parent holds this sandbox's worker to.
    fn bounds(&self) -> Bounds {
        let derived = match self.whole {
            None => Bounds {
                response: MAX_RESPONSE,
                processor: REQUEST_TIMEOUT,
            },
            Some(samples) => {
                let response = usize::try_from(samples.saturating_mul(2))
                    .unwrap_or(usize::MAX)
                    .max(MAX_RESPONSE);
                let periods = samples.div_ceil(decode::MAX_SAMPLES).max(1);
                let processor = REQUEST_TIMEOUT
                    .checked_mul(u32::try_from(periods).unwrap_or(u32::MAX))
                    .unwrap_or(Duration::MAX);
                Bounds {
                    response,
                    processor,
                }
            }
        };
        Bounds {
            processor: self.timeout.unwrap_or(derived.processor),
            ..derived
        }
    }

    /// Decodes one image in the worker.
    ///
    /// # Errors
    ///
    /// See [`SandboxError`]. A failure here is always reportable as "this image could not be
    /// drawn"; none of them is a reason to stop rendering the page.
    pub fn decode(&self, request: &Request<'_>) -> Result<Decoded, SandboxError> {
        self.decode_keeping(request, None)
    }

    /// [`Self::decode`], keeping of a [`Request::Jpeg`]'s frame only `window`, as
    /// [`decode_keeping`] says.
    ///
    /// # Errors
    ///
    /// As [`Self::decode`]'s.
    pub fn decode_keeping(
        &self,
        request: &Request<'_>,
        window: Option<Window>,
    ) -> Result<Decoded, SandboxError> {
        let mut connection = self.take()?;
        let outcome = counted(connection.exchange(request, self.bounds(), window));
        // A worker that failed a request is ended rather than handed back: the stream is at an
        // unknown offset even where the worker is alive, and whatever it holds, its region
        // included, dies with it (ADR 4503). Dropping it ends the watch, kills and reaps it.
        self.give_back(outcome.is_ok().then_some(connection));
        outcome
    }

    /// The confinement a worker reports, starting one if none is alive.
    ///
    /// # Errors
    ///
    /// [`SandboxError`] where no worker can be started.
    pub fn confinement(&self) -> Result<Confinement, SandboxError> {
        let connection = self.take()?;
        let confinement = connection.confinement;
        self.give_back(Some(connection));
        Ok(confinement)
    }

    /// An idle worker; else one started, where fewer than the pool's size are alive; else the
    /// first handed back. Started on a request that finds every live worker busy and never before,
    /// so a document whose images decode one at a time starts one worker (`CLAUDE.md`, "Nothing
    /// eager"; ADR 4909).
    fn take(&self) -> Result<Connection, SandboxError> {
        let size = self.size.min(rayon::current_num_threads()).max(1);
        let mut workers = self.workers();
        loop {
            if let Some(connection) = workers.idle.pop() {
                return Ok(connection);
            }
            if workers.live < size {
                workers.live = workers.live.saturating_add(1);
                drop(workers);
                // Started outside the lock, so that a request finding an idle worker does not
                // wait for another's start.
                let started = Connection::start(self.whole);
                if started.is_err() {
                    self.give_back(None);
                }
                return started;
            }
            workers = match self.returned.wait(workers) {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }

    /// Hands a worker back to the pool, or counts one ended where `connection` is `None`.
    fn give_back(&self, connection: Option<Connection>) {
        let mut workers = self.workers();
        match connection {
            Some(connection) => workers.idle.push(connection),
            None => workers.live = workers.live.saturating_sub(1),
        }
        drop(workers);
        self.returned.notify_one();
    }

    /// The pool's lock, whatever a panicking holder left: a worker's state lives in another
    /// process, and every change under the lock is one push, pop or count, so nothing it guards
    /// is half-made.
    fn workers(&self) -> MutexGuard<'_, Workers> {
        match self.workers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// What a worker returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    /// One bit per pixel: JBIG2.
    Bilevel(Bilevel),
    /// Eight bits per component: JPEG 2000.
    Raster(Raster),
    /// The answer to the one request that encodes, [`Request::Dct`]: a baseline JPEG from SOI to
    /// EOI, the data of a §7.4.8 `DCTDecode` stream as it stands.
    Dct(Vec<u8>),
    /// A `DCTDecode` frame's samples, the answer to [`Request::Jpeg`].
    Jpeg(Jpeg),
}

/// Encodes samples as baseline JPEG under the process's isolation policy — [`decode()`]'s route,
/// for the one request that is not a decode (ADR 2138).
///
/// For a caller that was asked for a JPEG, and only for one: the owner's condition on the
/// encoder is that nothing is re-encoded unless a format is explicitly requested
/// (`doc/questions/A01`).
///
/// # Errors
///
/// See [`SandboxError`]; [`SandboxError::Undecodable`] carries the encoder's refusal, worded by it
/// — a grid past its budget, samples that disagree with their grid, a quality outside 1 to 100.
pub fn encode_dct(samples: &[u8], parameters: DctParameters) -> Result<Vec<u8>, SandboxError> {
    match decode(&Request::Dct {
        samples,
        parameters,
    })? {
        Decoded::Dct(jpeg) => Ok(jpeg),
        Decoded::Bilevel(_) | Decoded::Raster(_) | Decoded::Jpeg(_) => {
            Err(SandboxError::Malformed {
                detail: "an encode was answered with a decoded image".to_owned(),
            })
        }
    }
}

/// A dropped connection reaps its worker.
///
/// A child that has exited stays a zombie — a task the cgroup still counts — until its parent
/// waits on it, and `std::process::Child` does not wait on drop. Every path that fails after the
/// worker is spawned, the handshake above all (a hostile decode kills the worker before it can
/// greet), used to drop the connection with the child alive: on 2026-09-15 three crawl censuses
/// leaked ten thousand zombies and the Konsole scope's `pids.max` refused every fork on the
/// machine. `kill` is a no-op for a child already gone and `wait` returns a status already
/// collected, so the explicit reaps elsewhere in this file stay correct beside this one.
impl Drop for Connection {
    fn drop(&mut self) {
        // The watch first, so that it is not reading an identifier the reap below gives back to
        // the system (`watch`).
        self.watch = None;
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Connection {
    /// Starts a worker and reads its handshake: the ordinary one, or one for full-resolution
    /// decodes within `whole` samples ([`Sandbox::whole`]).
    fn start(whole: Option<u64>) -> Result<Self, SandboxError> {
        let program = worker_program()?;
        let mut command = Command::new(&program);
        if let Some(samples) = whole {
            command.arg(worker::WHOLE_ARGUMENT).arg(samples.to_string());
        }
        // The worker decodes a `DCTDecode` frame's bands on as many threads as this process would
        // in place, and cannot ask the machine itself (ADR 4303). One allocator arena, because
        // `glibc` reserves 64 MiB of address space for each further one, and a pool's worth of them
        // would spend the worker's whole ceiling before it allocated a raster.
        let threads = u32::try_from(rayon::current_num_threads())
            .unwrap_or(u32::MAX)
            .max(1);
        command
            .arg(worker::THREADS_ARGUMENT)
            .arg(threads.to_string())
            .env("MALLOC_ARENA_MAX", "1");
        // A socket pair rather than a pipe on Linux, so that a region can travel beside a request
        // (ADR 4304); the worker's end becomes its standard input, and it can make no socket itself.
        #[cfg(target_os = "linux")]
        let (to_worker, worker_input) = {
            use rustix::net::{AddressFamily, SocketFlags, SocketType};
            let (ours, theirs) = rustix::net::socketpair(
                AddressFamily::UNIX,
                SocketType::STREAM,
                SocketFlags::CLOEXEC,
                None,
            )
            .map_err(|error| SandboxError::Spawn(error.into()))?;
            (
                std::os::unix::net::UnixStream::from(ours),
                Stdio::from(theirs),
            )
        };
        #[cfg(all(unix, not(target_os = "linux")))]
        let worker_input = Stdio::piped();
        #[cfg(unix)]
        let mut child = command
            .stdin(worker_input)
            .stdout(Stdio::piped())
            // A pipe and never this process's own descriptor, which a confined worker could read
            // from where it is a terminal and dies writing to where it is a file (`last_words`).
            .stderr(Stdio::piped())
            .spawn()
            .map_err(SandboxError::Spawn)?;

        #[cfg(all(unix, not(target_os = "linux")))]
        let to_worker = child.stdin.take();
        #[cfg(target_os = "linux")]
        let to_worker = Some(to_worker);
        // Windows: the worker is created under its layers rather than spawned (ADR 5285), with the
        // arguments the command above was given and its profile's ceiling for its job object.
        #[cfg(windows)]
        let windows_start::Layered {
            process: child,
            input: to_worker,
            output: from_worker,
            errors,
        } = windows_start::start_worker(&program, &command, whole)?;
        #[cfg(unix)]
        let (Some(to_worker), Some(from_worker)) = (to_worker, child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(SandboxError::Spawn(std::io::Error::other(
                "the worker was started without pipes",
            )));
        };
        #[cfg(unix)]
        let last_words = child
            .stderr
            .take()
            .and_then(|errors| last_words::LastWords::listen(WORKER_PROGRAM, errors));
        #[cfg(windows)]
        let last_words = last_words::LastWords::listen(WORKER_PROGRAM, errors);

        #[cfg(unix)]
        let mut connection = Self {
            readings: clock::Readings::of(child.id()),
            child,
            to_worker,
            threads,
            from_worker,
            confinement: Confinement::NONE,
            last_words,
            #[cfg(target_os = "linux")]
            kept: None,
            watch: None,
        };
        // This end alone: the worker's is another description, and goes on blocking. A write that
        // cannot go on answers so, and the wait for room is then the allowance's (`write_within`).
        #[cfg(unix)]
        rustix::io::ioctl_fionbio(&connection.to_worker, true)
            .map_err(|error| SandboxError::Spawn(error.into()))?;
        // Windows: each pipe moves onto a thread that owns it, because a read and a write have to
        // be interruptible and only a channel's own timeout can interrupt one here (`piped`).
        #[cfg(windows)]
        let mut connection = Self {
            readings: clock::Readings::of(child.id()),
            child,
            to_worker: piped::Writer::start(to_worker)?,
            threads,
            from_worker: piped::read_on_a_thread(from_worker)?,
            pending: Vec::new(),
            confinement: Confinement::NONE,
            last_words,
            watch: None,
        };
        connection.greeted_and_watched(&program)?;
        Ok(connection)
    }

    /// Reads the worker's greeting ([`Self::read_handshake`]), then starts the watch that holds it
    /// to the ceiling it reported where this process is the one that holds it (`watch`, ADR 4521).
    ///
    /// The watch starts before the first request, so that no decode runs unwatched: the ceiling is
    /// the one the worker reported once it was confined, before it had read anything a document
    /// wrote.
    fn greeted_and_watched(&mut self, program: &Path) -> Result<(), SandboxError> {
        self.confinement = self.read_handshake(program)?;
        self.watch = watch::Watch::start(self.child.id(), self.confinement.address_space_limit)
            .map_err(SandboxError::Spawn)?;
        Ok(())
    }

    /// Reads the greeting the worker sends once it is confined.
    ///
    /// Until this arrives, nothing is known about the process on the other end — including
    /// whether it is the worker at all. A program that ignored its arguments and started an
    /// interactive viewer would fail here rather than being fed image data.
    ///
    /// `program` is carried in only so that a disagreement can name the file, which is the
    /// one thing that makes a stale worker findable: it is usually not the path the reader
    /// expects.
    ///
    /// **The magic is read on its own before the rest**, because the greeting's *length* is
    /// part of what a magic bump changes: a worker of an older format sends fewer bytes, and a
    /// parent asking for the whole record at once waits out the request deadline for each
    /// image rather than saying what is wrong. That is a diagnostic turned into a stall, and
    /// it was measured on the very binary this arrangement exists to name.
    fn read_handshake(&mut self, program: &Path) -> Result<Confinement, SandboxError> {
        let mut greeting = [0u8; protocol::HANDSHAKE_LEN];
        let allowance = Allowance::start(self.child.id(), REQUEST_TIMEOUT);
        let (magic, rest) = greeting.split_at_mut(protocol::MAGIC_LEN);
        self.read_exactly(magic, &allowance)?;
        if !protocol::is_our_magic(magic) {
            return Err(SandboxError::Malformed {
                detail: "the greeting was not this protocol's".to_owned(),
            });
        }
        self.read_exactly(rest, &allowance)?;
        protocol::parse_handshake(&greeting).map_err(|stranger| match stranger {
            protocol::Stranger::Protocol => SandboxError::Malformed {
                detail: "the greeting was not this protocol's".to_owned(),
            },
            protocol::Stranger::Build { theirs } => SandboxError::WorkerMismatch {
                program: program.to_path_buf(),
                theirs,
                ours: protocol::build_identity().to_owned(),
            },
        })
    }

    /// Sends one request and reads its response, within `bounds`.
    ///
    /// `window` is what of a `DCTDecode` frame the parent keeps ([`decode_keeping`]); the worker
    /// is asked the same request whatever it is.
    fn exchange(
        &mut self,
        request: &Request<'_>,
        bounds: Bounds,
        window: Option<Window>,
    ) -> Result<Decoded, SandboxError> {
        let expected = JpegAnswer::of(request);
        let window = window.filter(|_| expected.is_some());
        // Started before the write, which is waited for under it, so that a worker that stops
        // reading mid-request is held to the same allowance as one that stops answering.
        let allowance = self.readings.start_on(bounds.processor, self.threads);

        #[cfg(target_os = "linux")]
        let region = self.region_for(request, bounds)?;
        // A region the worker kept a mapping of, at this length, is named rather than sent, so the
        // worker neither maps nor unmaps it again (ADR 4675); one it is to keep is sent so.
        #[cfg(target_os = "linux")]
        let passed = match &region {
            Some((region, asked)) if region.held() == Some(*asked) => protocol::Passed::Held,
            Some((region, _)) if region.is_kept() => protocol::Passed::SentToKeep,
            _ => protocol::Passed::Sent,
        };
        #[cfg(target_os = "linux")]
        let encoded = protocol::encode_request_beside(
            request,
            region
                .as_ref()
                .map_or(0, |(_, asked)| u64::try_from(*asked).unwrap_or(u64::MAX)),
            passed,
        );
        #[cfg(not(target_os = "linux"))]
        let encoded = protocol::encode_request(request);
        #[cfg(target_os = "linux")]
        let sent = self.send(
            &encoded,
            region
                .as_ref()
                .filter(|_| passed != protocol::Passed::Held)
                .map(|(region, _)| region),
            &allowance,
        );
        // A region sent replaces whatever the worker held, and is held afterwards only where it
        // was sent to be kept; the region it replaced, if any, was dropped by `region_for`.
        #[cfg(target_os = "linux")]
        let region = region.map(|(mut region, asked)| {
            if passed != protocol::Passed::Held {
                region.set_held((passed == protocol::Passed::SentToKeep).then_some(asked));
            }
            (region, asked)
        });
        #[cfg(all(unix, not(target_os = "linux")))]
        let sent = self.write_within(&encoded, &allowance);
        #[cfg(windows)]
        let sent = self
            .to_worker
            .write(encoded, &allowance)
            .and_then(|written| written.map_err(|error| self.explain(error)));
        sent?;
        // The raster's destination is faulted in while the worker decodes, which is time this thread
        // would spend waiting for its answer (ADR 4673).
        //
        // Of the window's bytes alone where one is to be kept: a window the frame turns out not to
        // hold is taken whole, and the copy grows the allocation to the answer.
        #[cfg(target_os = "linux")]
        let destination = region.as_ref().map(|(_, asked)| {
            let kept = expected
                .zip(window)
                .map_or(*asked, |(expected, window)| expected.bytes_of(window));
            region::faulted(kept.min(*asked))
        });

        let mut header = [0u8; protocol::RESPONSE_HEADER_LEN];
        self.read_exactly(&mut header, &allowance)?;
        let shape =
            protocol::parse_response_header(header).ok_or_else(|| SandboxError::Malformed {
                detail: "unrecognised response header".to_owned(),
            })?;
        if shape.payload_len > bounds.response {
            return Err(SandboxError::Malformed {
                detail: format!(
                    "a {}-byte response exceeds the {}-byte limit",
                    shape.payload_len, bounds.response
                ),
            });
        }

        let mut payload = vec![0u8; shape.payload_len];
        self.read_exactly(&mut payload, &allowance)?;
        if !shape.in_region {
            // An answer framed on the pipe — a refusal, or a bulk past its region — leaves the
            // region as it was, and it is kept for the next request.
            #[cfg(target_os = "linux")]
            if let Some((region, _)) = region.filter(|(region, _)| region.is_kept()) {
                self.kept = Some(region);
            }
            let decoded = protocol::parse_response(shape, &payload)?;
            if let Some(expected) = expected {
                expected.holds_decoded(&decoded)?;
            }
            return Ok(match (decoded, window) {
                (Decoded::Jpeg(jpeg), Some(window)) => Decoded::Jpeg(jpeg.kept(window)),
                (decoded, _) => decoded,
            });
        }
        #[cfg(target_os = "linux")]
        if let Some((region, asked)) = region {
            return self.read_region(
                (region, asked),
                (shape, &payload),
                (expected, window),
                destination.unwrap_or_default(),
            );
        }
        Err(SandboxError::Malformed {
            detail: "an answer in a region to a request sent with none".to_owned(),
        })
    }

    /// Reads an answer the worker wrote into `region`, of the `asked` bytes the request let it
    /// fill, into `destination`: held to the request before the region is mapped or a byte of it
    /// read, and of a `DCTDecode` frame only `window`'s rows and columns where the frame holds it
    /// ([`decode_keeping`], ADR 6941). The region is kept for the next request where it may be.
    #[cfg(target_os = "linux")]
    fn read_region(
        &mut self,
        (mut region, asked): (region::Region, usize),
        (shape, payload): (protocol::ResponseShape, &[u8]),
        (expected, window): (Option<JpegAnswer>, Option<Window>),
        destination: Vec<u8>,
    ) -> Result<Decoded, SandboxError> {
        let (head, bulk) = protocol::region_length(payload)?;
        let mut kept = None;
        if let Some(expected) = expected {
            let Some((grid, components)) = protocol::jpeg_head(head).filter(|_| shape.is_jpeg())
            else {
                return Err(SandboxError::Malformed {
                    detail: "a DCTDecode request was answered with another kind of image"
                        .to_owned(),
                });
            };
            expected.holds(grid, components, bulk)?;
            // The window is placed in the grid the answer was just held to, on this side.
            kept = window
                .zip(usize::try_from(bulk).ok())
                .and_then(|(window, bulk)| window.within(grid, bulk).map(|rows| (window, rows)));
        }
        let decoded = if let Some((window, rows)) = kept {
            let samples = region.take_rows(asked, bulk, rows, destination)?;
            protocol::parse_kept_jpeg(head, samples, window)
        } else {
            let samples = region.take(asked, bulk, destination)?;
            protocol::parse_response_with(shape, head, Some(samples))
        };
        if region.is_kept() {
            self.kept = Some(region);
        }
        decoded
    }

    /// The region a request's raster goes back in, with the bytes of it the answer may fill, or
    /// `None` where it is answered through the pipe (ADR 4304): a `DCTDecode` frame's, sized from
    /// its header to what the parent will accept, the most a raster of that grid can take. JBIG2
    /// and JPEG 2000 answers stay on the pipe, the measurement having asked nothing of them yet;
    /// the protocol carries the bulk of any answer, so moving one is this function's alone.
    ///
    /// The kept region is taken where it is large enough, and a new one made where it is not,
    /// which replaces it once read (ADR 4503).
    #[cfg(target_os = "linux")]
    fn region_for(
        &mut self,
        request: &Request<'_>,
        bounds: Bounds,
    ) -> Result<Option<(region::Region, usize)>, SandboxError> {
        let Request::Jpeg { data, output, .. } = request else {
            return Ok(None);
        };
        let Some(length) = jpeg::answer_bytes(data, *output)
            .and_then(|bytes| usize::try_from(bytes).ok())
            .map(|bytes| bytes.min(bounds.response))
            .filter(|bytes| *bytes > 0)
        else {
            return Ok(None);
        };
        match self.kept.take() {
            Some(kept) if kept.capacity() >= length => Ok(Some((kept, length))),
            _ => region::Region::create(length).map(|made| Some((made, length))),
        }
    }

    /// Writes a request, the region's descriptor beside its first bytes where there is one, giving
    /// up when `allowance` is spent ([`Self::write_within`]).
    #[cfg(target_os = "linux")]
    fn send(
        &mut self,
        encoded: &[u8],
        region: Option<&region::Region>,
        allowance: &Allowance,
    ) -> Result<(), SandboxError> {
        use rustix::io::Errno;
        use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags};

        let Some(region) = region else {
            return self.write_within(encoded, allowance);
        };
        let rights = [region.descriptor()];
        let mut space = [std::mem::MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
        let mut ancillary = SendAncillaryBuffer::new(&mut space);
        if !ancillary.push(SendAncillaryMessage::ScmRights(&rights)) {
            return Err(SandboxError::Connection(std::io::Error::other(
                "the ancillary buffer for one descriptor would not take one",
            )));
        }
        let sent = loop {
            match rustix::net::sendmsg(
                &self.to_worker,
                &[std::io::IoSlice::new(encoded)],
                &mut ancillary,
                // As the standard library's own socket write: a worker that has closed its input is
                // an error here and never the signal that ends a host with a C `main`.
                SendFlags::NOSIGNAL,
            ) {
                Ok(sent) => break sent,
                Err(Errno::AGAIN) => self.wait_for_room(allowance)?,
                Err(Errno::INTR) => {}
                Err(error) => return Err(self.explain(error.into())),
            }
        };
        self.write_within(encoded.get(sent..).unwrap_or_default(), allowance)
    }

    /// Writes `bytes`, giving up when `allowance` is spent: this end of the worker's input does not
    /// block, so a write the worker has left no room for is a wait bounded as every read's is. A
    /// request that fits is written without asking the clock.
    #[cfg(unix)]
    fn write_within(
        &mut self,
        mut bytes: &[u8],
        allowance: &Allowance,
    ) -> Result<(), SandboxError> {
        while !bytes.is_empty() {
            match self.to_worker.write(bytes) {
                Ok(0) => return Err(self.explain(std::io::ErrorKind::WriteZero.into())),
                Ok(count) => bytes = bytes.get(count..).unwrap_or_default(),
                Err(error) => match error.kind() {
                    std::io::ErrorKind::WouldBlock => self.wait_for_room(allowance)?,
                    std::io::ErrorKind::Interrupted => {}
                    _ => return Err(self.explain(error)),
                },
            }
        }
        Ok(())
    }

    /// Waits until the worker's input takes more, or for as long as `allowance` lets one wait last.
    /// Either way the write is tried again, and the allowance is asked before the next wait.
    #[cfg(unix)]
    fn wait_for_room(&self, allowance: &Allowance) -> Result<(), SandboxError> {
        use rustix::event::{PollFd, PollFlags, poll};

        let timeout = timespec(allowance.next_wait()?);
        let mut fds = [PollFd::new(&self.to_worker, PollFlags::OUT)];
        match poll(&mut fds, Some(&timeout)) {
            Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
            Err(error) => Err(SandboxError::Connection(error.into())),
        }
    }

    /// Fills `buffer`, giving up when `allowance` is spent.
    ///
    /// A blocking read cannot be interrupted, so each read is preceded by a poll bounded by
    /// what the allowance says may pass before it looks again. That is what makes
    /// [`SandboxError::TimedOut`] and [`SandboxError::Stalled`] possible at all: without it, a
    /// worker that stopped answering would hang whatever thread asked.
    #[cfg(unix)]
    fn read_exactly(
        &mut self,
        buffer: &mut [u8],
        allowance: &Allowance,
    ) -> Result<(), SandboxError> {
        use rustix::event::{PollFd, PollFlags, poll};

        let mut filled = 0;
        while filled < buffer.len() {
            let timeout = timespec(allowance.next_wait()?);
            let mut fds = [PollFd::new(&self.from_worker, PollFlags::IN)];
            match poll(&mut fds, Some(&timeout)) {
                // The wait ended with nothing to read, or a signal ended it; either way the
                // allowance decides whether to go on.
                Ok(0) | Err(rustix::io::Errno::INTR) => continue,
                Ok(_) => {}
                Err(error) => return Err(SandboxError::Connection(error.into())),
            }

            let Some(rest) = buffer.get_mut(filled..) else {
                return Err(SandboxError::Malformed {
                    detail: "read past the end of the buffer".to_owned(),
                });
            };
            match self.from_worker.read(rest) {
                // End of file: the worker closed its output, which it only does on the way
                // out. Its status is therefore worth waiting for rather than sampling.
                Ok(0) => return Err(self.died()),
                Ok(count) => filled = filled.saturating_add(count),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(self.explain(error)),
            }
        }
        Ok(())
    }

    /// Fills `buffer`, giving up when `allowance` is spent — the version for a platform with no
    /// `poll`.
    ///
    /// **A thread instead of a system call, and it exists for the deadline rather than for
    /// speed.** `poll` is POSIX and Windows has no equivalent that reaches a `ChildStdout`, so
    /// the only portable way to bound a read is to do it somewhere the timeout can be waited
    /// for: [`Connection::start`] moves the pipe onto a reader thread that pushes chunks down a
    /// channel that holds a few of them, and this waits on the channel with what is left of the
    /// budget (`piped`).
    ///
    /// What that costs is one thread per worker, which is at most the pool's size for a
    /// process ([`POOL`]) — and it ends when the worker's output closes. What it
    /// buys is the property the unix path gets from the kernel: a worker that stops answering
    /// is a refusal rather than a hung viewer, which on a platform with no address-space ceiling
    /// is the *only* bound left on a hostile file's decode.
    #[cfg(not(unix))]
    fn read_exactly(
        &mut self,
        buffer: &mut [u8],
        allowance: &Allowance,
    ) -> Result<(), SandboxError> {
        let mut filled = 0;
        while filled < buffer.len() {
            if !self.pending.is_empty() {
                let Some(rest) = buffer.get_mut(filled..) else {
                    return Err(SandboxError::Malformed {
                        detail: "read past the end of the buffer".to_owned(),
                    });
                };
                let taken = rest.len().min(self.pending.len());
                let Some((head, tail)) = rest
                    .get_mut(..taken)
                    .zip(self.pending.get(..taken))
                    .map(|(head, tail)| (head, tail.to_vec()))
                else {
                    return Err(SandboxError::Malformed {
                        detail: "read past the end of the buffer".to_owned(),
                    });
                };
                head.copy_from_slice(&tail);
                self.pending.drain(..taken);
                filled = filled.saturating_add(taken);
                continue;
            }
            let remaining = allowance.next_wait()?;
            match self.from_worker.recv_timeout(remaining) {
                Ok(Ok(chunk)) if chunk.is_empty() => return Err(self.died()),
                Ok(Ok(chunk)) => self.pending.extend_from_slice(&chunk),
                Ok(Err(error)) => return Err(self.explain(error)),
                // The wait ended with nothing to read; the allowance decides whether to go on.
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                // The reader thread ended, which it only does when the pipe closed.
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(self.died()),
            }
        }
        Ok(())
    }

    /// Ends a worker whose output or input has closed, waits for it and says how it ended.
    ///
    /// **Waited for and not sampled**: a status asked for with `try_wait` the instant the pipe
    /// closes is usually not there yet, so the same failed allocation reported itself as
    /// `SIGABRT` on one run and as an anonymous closed pipe on the next. A diagnosis that
    /// depends on scheduling is worse than no diagnosis, because it is believed.
    ///
    /// **And killed before the wait**, because a closed output is the worker's to choose: one that
    /// closes its standard output and keeps running would hold this wait, and the thread that
    /// asked, for as long as it liked. A worker that closed its output on the way out is already
    /// exiting with a status the kernel keeps, so the kill changes no answer (ADR 3943).
    fn died(&mut self) -> SandboxError {
        // The watch ends before the wait reaps the worker, and keeps what it found (`watch`).
        if let Some(watch) = self.watch.as_mut() {
            watch.end();
        }
        // A worker already gone is the outcome asked for.
        let _ = self.child.kill();
        let detail = match self.child.wait() {
            Ok(status) => describe_exit(status),
            Err(error) => format!("and its status could not be read: {error}"),
        };
        SandboxError::WorkerDied {
            detail: self.why_stopped(detail),
        }
    }

    /// `detail`, with the watch's reason in front of it where the watch is what stopped the worker —
    /// a `SIGKILL` alone does not say that the ceiling was the reason — and the worker's last words
    /// behind it where it said any. For a worker that has been waited for (`last_words`).
    fn why_stopped(&mut self, detail: String) -> String {
        let detail = match self.watch.as_ref().and_then(watch::Watch::sentence) {
            Some(sentence) => format!("{sentence}; {detail}"),
            None => detail,
        };
        match self.last_words.take().and_then(last_words::LastWords::take) {
            Some(said) => format!("{detail}, saying: {said}"),
            None => detail,
        }
    }

    /// Turns a pipe failure into the reason the worker is gone, when it is.
    ///
    /// A closed pipe on its own says nothing useful. The exit status says whether the worker
    /// aborted on a failed allocation, was killed by its own seccomp filter, or simply
    /// exited — three very different events that all arrive here as `EPIPE`, or as `ECONNRESET`
    /// where it left part of a request unread. Its input is as much the worker's to close as its
    /// output is, so it is ended and waited for as [`Self::died`] does: a status only sampled is
    /// usually not there yet for a worker that died while it was being written to.
    fn explain(&mut self, error: std::io::Error) -> SandboxError {
        if matches!(
            error.kind(),
            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
        ) {
            return self.died();
        }
        match self.child.try_wait() {
            Ok(Some(status)) => SandboxError::WorkerDied {
                detail: self.why_stopped(describe_exit(status)),
            },
            // Still running, so the pipe failure is what it says it is.
            Ok(None) => SandboxError::Connection(error),
            Err(wait_error) => SandboxError::WorkerDied {
                detail: format!("and its status could not be read: {wait_error}"),
            },
        }
    }
}

/// What the parent holds one worker's answers to: how long, and how large.
/// What the answer to a `DCTDecode` request must be, from the frame the parent sent (audit 2466
/// B05): the width its header states, and four bytes a pixel for a raster, or one component at one
/// byte a pixel for a luminance plane. The lines are not held: a `DNL` segment defines them, or
/// redefines a placeholder, and reading it is the decoder's work, not the parent's. The parser holds an answer to being *some* answer the worker
/// gives; this holds it to being the answer to *this* request.
#[derive(Debug, Clone, Copy)]
struct JpegAnswer {
    /// `None` where the parent could read no frame header, and the worker refuses the frame.
    width: Option<u32>,
    output: JpegOutput,
}

impl JpegAnswer {
    fn of(request: &Request<'_>) -> Option<Self> {
        let Request::Jpeg { data, output, .. } = request else {
            return None;
        };
        Some(Self {
            width: jpeg::frame_header(data).map(|(width, _)| width),
            output: *output,
        })
    }

    /// Whether an answer of `grid`, `components` and `bytes` of samples is this request's.
    /// The bytes `window` holds of an answer to this request: four a sample of a raster, one of
    /// a luminance plane, as [`Self::holds`] asks of the whole. Sizes the destination of a
    /// region's copy, which only Linux has.
    #[cfg(target_os = "linux")]
    fn bytes_of(self, window: Window) -> usize {
        let per_sample: usize = match self.output {
            JpegOutput::Raster => 4,
            JpegOutput::Luminance => 1,
        };
        usize::try_from(window.width)
            .unwrap_or(usize::MAX)
            .saturating_mul(usize::try_from(window.height).unwrap_or(usize::MAX))
            .saturating_mul(per_sample)
    }

    fn holds(self, grid: (u32, u32), components: usize, bytes: u64) -> Result<(), SandboxError> {
        let pixels = u64::from(grid.0).saturating_mul(u64::from(grid.1));
        let sized = match self.output {
            JpegOutput::Raster => bytes == pixels.saturating_mul(4),
            JpegOutput::Luminance => components == 1 && bytes == pixels,
        };
        if self.width == Some(grid.0) && sized {
            return Ok(());
        }
        Err(SandboxError::Malformed {
            detail: format!(
                "a {:?} answer of {bytes} bytes on a {}x{} grid of {components} components to a \
                 frame stating a width of {:?}",
                self.output, grid.0, grid.1, self.width
            ),
        })
    }

    fn holds_decoded(self, decoded: &Decoded) -> Result<(), SandboxError> {
        match decoded {
            Decoded::Jpeg(jpeg) => self.holds(
                jpeg.grid,
                jpeg.components,
                u64::try_from(jpeg.samples.len()).unwrap_or(u64::MAX),
            ),
            Decoded::Bilevel(_) | Decoded::Raster(_) | Decoded::Dct(_) => {
                Err(SandboxError::Malformed {
                    detail: "a DCTDecode request was answered with another kind of image"
                        .to_owned(),
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// The largest response accepted, in bytes.
    response: usize,
    /// The processor time one request may spend ([`clock`]).
    processor: Duration,
}

/// `wait` as `poll` takes it.
#[cfg(unix)]
fn timespec(wait: Duration) -> rustix::event::Timespec {
    rustix::event::Timespec {
        tv_sec: wait.as_secs().try_into().unwrap_or(i64::MAX),
        tv_nsec: wait.subsec_nanos().into(),
    }
}

/// Describes how a worker ended, naming the signal where the platform has one.
///
/// The signal half is Linux's, and so is the interesting part of it: `SIGSYS` is the seccomp
/// filter firing, which means the worker attempted something no decode needs. A platform with
/// no filter cannot produce that diagnosis and does not pretend to — it reports the exit code,
/// which is what it has.
fn describe_exit(status: std::process::ExitStatus) -> String {
    #[cfg(target_os = "linux")]
    if let Some(signal) = {
        use std::os::unix::process::ExitStatusExt as _;
        status.signal()
    } {
        let name = match signal {
            libc::SIGSYS => " (SIGSYS: a system call the sandbox forbids)",
            libc::SIGABRT => " (SIGABRT: it aborted, typically a failed allocation)",
            libc::SIGKILL => " (SIGKILL)",
            libc::SIGSEGV => " (SIGSEGV)",
            _ => "",
        };
        return format!("killed by signal {signal}{name}");
    }
    // Every other unix still has signals, and a worker killed by one says so with its number.
    #[cfg(all(unix, not(target_os = "linux")))]
    if let Some(signal) = {
        use std::os::unix::process::ExitStatusExt as _;
        status.signal()
    } {
        return format!("killed by signal {signal}");
    }
    match status.code() {
        Some(code) => format!("exited with status {code}"),
        None => "stopped for an unknown reason".to_owned(),
    }
}

/// Finds the worker program.
///
/// The environment variable first, which is what a deployment with a different layout sets; then
/// [`beside::worker`]'s: the folder a host named, and where it named none, beside the running executable, one directory up, and
/// the Cargo profile directory a test executable sits under in either of Cargo's layouts (ADR
/// 2914).
fn worker_program() -> Result<PathBuf, SandboxError> {
    if let Some(named) = std::env::var_os(WORKER_PATH_VARIABLE) {
        return Ok(PathBuf::from(named));
    }

    let executable = std::env::current_exe().map_err(SandboxError::Spawn)?;
    beside::worker(executable, &worker_file_name())
        .map_err(|executable| SandboxError::WorkerMissing { executable })
}

#[cfg(test)]
mod jpeg_answer_tests {
    use super::{Decoded, Jpeg, JpegAnswer, JpegOutput, Request, SandboxError};

    /// A baseline frame header of 4 × 3 and one component, and nothing after it: enough for the
    /// parent's reading of the grid.
    const FOUR_BY_THREE: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x03, 0x00, 0x04, 0x01, 0x01, 0x11, 0x00,
    ];

    fn answer(output: JpegOutput) -> JpegAnswer {
        JpegAnswer::of(&Request::Jpeg {
            data: FOUR_BY_THREE,
            colour_transform: None,
            output,
            alone: true,
        })
        .expect("a DCTDecode request")
    }

    fn jpeg(grid: (u32, u32), components: usize, samples: usize) -> Decoded {
        Decoded::Jpeg(Jpeg {
            samples: vec![0; samples],
            components,
            stated_components: components,
            grid,
            window: None,
        })
    }

    /// Audit 2466 B05: an answer is held to the request it answers — its kind, the grid the frame
    /// states, and the bytes the output asked for — and not only to being an answer the worker
    /// could give.
    #[test]
    fn a_dct_answer_is_held_to_its_request() {
        let raster = answer(JpegOutput::Raster);
        let luminance = answer(JpegOutput::Luminance);
        assert!(raster.holds_decoded(&jpeg((4, 3), 1, 48)).is_ok());
        assert!(luminance.holds_decoded(&jpeg((4, 3), 1, 12)).is_ok());
        for (expected, decoded) in [
            // A luminance plane to a raster request, which the parser alone takes.
            (raster, jpeg((4, 3), 1, 12)),
            // A raster to a luminance request.
            (luminance, jpeg((4, 3), 3, 48)),
            // A width the frame does not state.
            (raster, jpeg((2, 6), 3, 48)),
            // Another kind of image.
            (raster, Decoded::Dct(vec![0xFF, 0xD8, 0xFF, 0xD9])),
        ] {
            assert!(
                matches!(
                    expected.holds_decoded(&decoded),
                    Err(SandboxError::Malformed { .. })
                ),
                "{decoded:?}"
            );
        }
    }
}

#[cfg(test)]
mod pool_tests {
    /// A pool starts a second worker only for a request that finds the first busy, and keeps both
    /// once they are handed back; a worker ended is counted out (ADR 4909).
    #[test]
    fn a_pool_starts_a_worker_only_when_every_live_one_is_busy() {
        let sandbox = super::Sandbox {
            workers: std::sync::Mutex::default(),
            returned: std::sync::Condvar::new(),
            size: 2,
            whole: None,
            timeout: None,
        };
        for _ in 0..3 {
            sandbox.confinement().expect("a worker");
        }
        assert_eq!(
            sandbox.workers().live,
            1,
            "one request at a time needs one worker"
        );
        let first = sandbox.take().expect("the idle worker");
        let second = sandbox
            .take()
            .expect("a second worker, the first being busy");
        assert_ne!(first.child.id(), second.child.id());
        assert_eq!(sandbox.workers().live, 2);
        sandbox.give_back(Some(first));
        drop(second);
        sandbox.give_back(None);
        let workers = sandbox.workers();
        assert_eq!((workers.live, workers.idle.len()), (1, 1));
    }
}
