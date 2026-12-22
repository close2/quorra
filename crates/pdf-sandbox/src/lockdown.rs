//! Confining the calling process, irreversibly — and saying so where a platform cannot.
//!
//! Three platforms have a mechanism. Linux's lives in `crate::lockdown_linux`: resource limits, a
//! Landlock domain that permits nothing, and a seccomp-BPF allow-list. macOS's lives in
//! `crate::lockdown_macos`: a Seatbelt profile that denies every operation it does not name, the
//! filesystem and the network included, with the memory ceiling held from outside by the process
//! that started the worker (`crate::watch`, ADR 4521). Windows' is laid on by the process that
//! starts the worker, at creation — a job object's committed-memory ceiling, win32k's system calls
//! refused, an `AppContainer` with no capability and a restricted token, `windows-sandbox`'s calls
//! (ADR 5285) — and `crate::lockdown_windows` reads each back from inside. This module is the front
//! door: the vocabulary for *what was achieved*, and [`apply`], which on any other platform
//! installs nothing and returns a [`Confinement`] that says so.
//!
//! # Why a platform without a filter still gets a worker
//!
//! Decided by the project owner (ADR 0194), and it is a narrowing of principle 3 rather than an
//! abandonment of it; since ADR 5285 it describes a Windows worker whose layers did not hold — one
//! whose program its container may not run, or one started by a host that laid none on. The crate's own
//! documentation
//! lists three reasons the boundary exists, and only the first two are about the isolation
//! being *enforced by the kernel*:
//!
//! - **Resource exhaustion** — `RLIMIT_AS` is Linux's here, and macOS's is the starting
//!   process's watch. Where neither exists the ceiling is gone, and
//!   what is left of it is `crate::decode`'s hand-placed `MAX_PIXELS` and `MAX_SAMPLES`, which
//!   are a discipline rather than a fact.
//! - **Panics** — this survives untouched, and it is a *process* property rather than a kernel
//!   one. Release builds abort on panic; a decoder that panics in a worker costs one image and
//!   the page draws around it, on every platform equally.
//! - **What comes later** — the protocol stays narrow everywhere, which is the half of that
//!   argument a platform cannot take away.
//!
//! **The thing that must not happen is a sandbox that silently does nothing**, which is what
//! the `compile_error!` this module replaced was defending against. So the level reached is
//! carried in the worker's handshake, [`Confinement::is_enforced`] answers it in one call, and
//! `viewer-ui` prints what it did not get. A caller that believed itself confined and was not
//! is the failure this design exists to prevent; a caller that is told, in the same sentence
//! every other refusal in this program uses, is not that failure.

/// What the confined process is going to do, which is what decides the allow-list.
///
/// **A profile rather than a set of options.** Which system calls a program needs is not a
/// preference a caller should be able to widen a little at a time; it is a property of the work,
/// found by running that work under `strace` and reading what appeared. So there are three, each
/// named for a program in this workspace, and the third was measured as the first two were (ADR
/// 1608).
///
/// **The difference between the first two is more than threads and address space** (ADR 0218):
/// ADR 0812 adds `recvmsg` and `pread64`, which are neither, and ADR 0888 the interpreter's one
/// argument-narrowed rule. What they have in common is the honest
/// heading and is why the profile is not a set of options: every one of them follows from the
/// second profile being handed **a descriptor** and being asked to draw a page with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Profile {
    /// One image at a time, a `DCTDecode` frame in bands on threads: `pdf-sandbox-worker`.
    ///
    /// The narrower of the two profiles that decode or draw — [`Profile::Script`] is narrower
    /// still, sized against the one engine it confines — and the default because a caller who has
    /// not thought about it should get the list that permits less. It starts threads and no
    /// process, by the interpreter's `clone` rule, and receives on standard input the region a
    /// raster goes back in (`doc/questions/A1609`, ADRs 4303 and 4304).
    #[default]
    Decoder,
    /// A document, its interpretation and its rasterisation: `pdf-view-worker`.
    ///
    /// Wider in two ways, both measured rather than assumed (ADR 0218):
    ///
    /// - **Threads.** `render-cpu` draws a page on every core, so `clone3`, `rseq`,
    ///   `set_robust_list` and `sched_getaffinity` are on the list. A thread is not a new
    ///   program: `execve`, `execveat`, `fork` and `vfork` stay off, so what this permits is
    ///   another thread of the code that is already confined and nothing else.
    /// - **Address space.** A rasteriser holds a page's pixels, and `viewer_core`'s own budget
    ///   for one is 2²⁸ pixels — a gibibyte of RGBA before the document, the display list or a
    ///   glyph cache is counted.
    /// - **The document's descriptor**, which ADR 0812 hands across: `recvmsg` is how it arrives
    ///   and `pread64` is how it is read, and since ADR 0888 `fcntl` **narrowed by argument to
    ///   `F_GETFD`** is how it is given back — the standard library asks that question inside
    ///   `OwnedFd::drop`, so a worker forbidden it can be handed a descriptor and can never
    ///   close one. It is the only conditional rule of its list, and
    ///   `lockdown_linux::PERMITTED_INTERPRETER_NARROWED` is what it costs and what it does not.
    Interpreter,
    /// A document's scripts, run by an ECMAScript engine on one thread: `pdf-script-worker`.
    ///
    /// The narrowest of the three, because what it runs is the most programmable input this tree
    /// reads and it needs the least to run it (ADR 1608). **No thread**: `clone`, `clone3` and the
    /// per-thread registrations are absent. **No descriptor**: it reads its frames with `read`, so
    /// a descriptor sent beside one is closed by the kernel rather than received — `recvmsg`,
    /// `pread64`, `fcntl` and even `close` are absent — and `RLIMIT_NOFILE` is zero, so none can be
    /// made either. **No executable memory**: `mmap` is admitted only where the protection it asks
    /// for leaves out `PROT_EXEC`, and `mprotect` not at all, so the heap grows and nothing in it can
    /// be run. And an address-space ceiling in the tens of megabytes, sized against the engine's own
    /// construction and the budgets one run is held to (ADR 1609).
    Script,
    /// One clip's samples or frames decoded on one thread: `pdf-media-worker`.
    ///
    /// [`Profile::Script`]'s list — one thread, no executable memory — because a sample format
    /// decoder needs less than an engine and nothing the engine does not (ADR 3297), with an
    /// address-space ceiling sized against one request of the media wire and its decoded copy.
    /// **And one descriptor, the ring's** (RFC 0015 section 4.3, ADR 3514): `recvmsg` on standard
    /// input only, a descriptor ceiling that leaves exactly one slot, and `mmap` of that slot's
    /// descriptor shared, read-write and never executable — beside the allocator's `mmap`, which
    /// is narrowed to private anonymous mappings. No `close`, `fcntl` or `fstat`: the ring's
    /// descriptor is kept, and the slot it fills refuses any second.
    Media,
}

/// Ceiling on a decoder's address space, in bytes.
///
/// A bilevel page at 600 dpi is 35 megabytes as one byte per pixel and the decoders hold a
/// handful of such planes at once, so a gigabyte is roughly thirty times the largest
/// legitimate working set. It is a bound against a hostile file, not a budget anyone should
/// ever reach: crossing it aborts the worker, which the parent reports as an undecodable
/// image.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const ADDRESS_SPACE_LIMIT: u64 = 1 << 30;

/// Ceiling on a script worker's address space, in bytes.
///
/// Sized from measurements rather than chosen (ADR 1609). What the worker may hold whatever it runs
/// comes to about 43 MiB in a debug build: its image at start (17.6 MiB; 12.4 in release) and the
/// engine one run constructs (0.4), as measured, and three bounds of the worker's own — the frames
/// of one run and their decoded copies (8), the scripts it holds (8) and a main-thread stack grown
/// to its 8 MiB. Beside that sits what a script makes:
/// the largest allocation `pdf_script::Budget` admits at face value, a 16 MiB `ArrayBuffer`, and
/// as much again for the script's own objects. Ninety-six mebibytes holds both. A call whose
/// transient cost is many times the size its budget names — `padStart` at the string budget peaked
/// 96 MiB above start, `join` at the element budget 150 — and growth through an operator, which no
/// per-call budget sees, meet it here instead, and the worker aborts with the allocator's sentence
/// on the pipe its host reads.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const SCRIPT_ADDRESS_SPACE_LIMIT: u64 = 96 << 20;

/// Ceiling on a media worker's address space, in bytes.
///
/// Sized from measurements rather than chosen (ADRs 3297, 3528). A sound's worst request — a frame of
/// at most `pdf_media_worker::wire::MAX_REQUEST_BYTES` decoded at thirty-two bytes out for each byte
/// in, or an MP4 movie of 8 MiB and its access-unit table — peaked at 20.3 MiB and 36 MiB over the
/// 4.1 MiB the worker greets at. A video track's worst is larger, and it is what this is set from:
/// a 1920 by 1088 clip whose sequence keeps sixteen reference frames — the most any level of ITU-T
/// H.264's Annex A allows — with sixteen more pictures held for output order and the ring of four
/// 1080-line slots mapped, peaked at 129.6 MiB (`VmPeak`, debug build, `tests/video.rs`'s
/// measurement). Two hundred and fifty-six mebibytes is twice that peak — room for the allocator's
/// slack, for what that clip does not exercise (B pictures, many slices) and a stack grown to its
/// 8 MiB — and RFC 0015 section 4.1's gibibyte estimate is not taken, because nothing measured needs
/// it. A track that declares a picture past 1080 lines is refused by name
/// (`pdf_media_worker::video::MAX_PICTURE_PIXELS`), and so is a sequence parameter set that states
/// a larger frame or more than sixteen reference frames, before the decoder reads it — so the
/// sixteen this is sized against is a bound the worker holds every stream to, not one it assumes
/// (ADR 8717).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
const MEDIA_ADDRESS_SPACE_LIMIT: u64 = 256 << 20;

/// The ceiling a profile's process is held to, in bytes: the profile's own, or `wider` where a
/// caller sized one for a stated budget and it is the larger (`apply_for_decoder_within`).
///
/// One function for every platform, because the number is a property of the *work* and not of the
/// mechanism that holds a process to it: Linux installs it as `RLIMIT_AS` inside the worker, macOS
/// has no ceiling a process can set on itself and is held to it by the process that started it
/// (`crate::watch`, ADR 4521), and Windows gives it to the job object the worker is created in as
/// its committed-memory ceiling (ADR 5285).
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(crate) fn ceiling(profile: Profile, wider: Option<u64>) -> u64 {
    let own = match profile {
        Profile::Decoder => ADDRESS_SPACE_LIMIT,
        Profile::Interpreter => crate::INTERPRETER_ADDRESS_SPACE_LIMIT,
        Profile::Script => SCRIPT_ADDRESS_SPACE_LIMIT,
        Profile::Media => MEDIA_ADDRESS_SPACE_LIMIT,
    };
    wider.map_or(own, |wider| wider.max(own))
}

/// How thoroughly Landlock could be applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandlockLevel {
    /// Every access right this build knows about is denied by the kernel.
    Enforced,
    /// The kernel supports Landlock but not every right this build asked for.
    ///
    /// The rights it does support are denied. The rest are abilities the kernel gives every
    /// process and has no way of taking back, so each is held by the system-call filter or not at
    /// all. The newest rights asked for are the two scopes, over signals and over abstract Unix
    /// sockets, so a kernel at this level always lacks those: the filter admits no call that makes
    /// a socket, and a signal only to the worker itself (ADR 9737).
    Partial,
    /// The kernel does not support Landlock, it is not enabled, or this platform has no
    /// such interface at all.
    Unavailable,
}

/// Whether the worker's system calls are restricted to an allow-list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCalls {
    /// seccomp-BPF is installed: anything outside the allow-list kills the process.
    ///
    /// This is the layer that makes "no filesystem and no network" true irrespective of what
    /// any path or address would have permitted.
    Filtered,
    /// A Seatbelt profile is in force: every operation it does not name is refused by the kernel.
    ///
    /// macOS's mechanism (ADR 4521). It is decided per *operation* — reading a file, opening a
    /// socket, looking up a service — rather than per system-call number, so it says nothing about
    /// threads or executable memory, which seccomp can refuse and a profile cannot; what it carries
    /// is the property this crate exists for, no filesystem and no network, and the kernel answers
    /// a refused operation with `EPERM` rather than killing the process.
    Seatbelt,
    /// Windows' layers, each as the worker read it back from inside (ADR 5285).
    ///
    /// None of them is a system-call allow-list: win32k's refusal takes away the graphical half of
    /// the system calls, and the no-filesystem, no-network property rests on the `AppContainer`,
    /// whose access checks refuse every object that does not grant it — the place Seatbelt's
    /// `(deny default)` stands on macOS.
    Windows(WindowsLayers),
    /// No filter. The worker may call anything the operating system offers it.
    ///
    /// Where no mechanism exists, or a Windows worker's starter laid none on. What remains is the
    /// process boundary itself, which is not nothing — see this module's header — but it is not
    /// this.
    Unfiltered,
}

/// Which of Windows' layers a worker found itself under, read back from inside it (ADR 5285).
///
/// Each is laid on by the process that starts the worker, at creation, through
/// `windows-sandbox`; a layer asked for and not applied reads back `false` here rather than being
/// assumed (ADR 5079). The job object's ceiling is [`Confinement::address_space_limit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one layer's own answer, had or not had apart from the others; no two of \
              them are states of one thing"
)]
pub struct WindowsLayers {
    /// The worker's token is an `AppContainer`'s, with no capability: "Access to files, registry,
    /// and other resources is restricted", and with no capability it has no network
    /// (<https://learn.microsoft.com/windows/win32/secauthz/appcontainer-isolation>).
    pub app_container: bool,
    /// `DisallowWin32kSystemCalls` reads back set: "the process is not permitted to perform GUI
    /// system calls".
    pub win32k_refused: bool,
    /// The worker's token holds no privilege but `SeChangeNotifyPrivilege` and holds
    /// `BUILTIN\Administrators` for deny only (ADR 5221).
    pub restricted_token: bool,
    /// The worker's job object admits one process, so it can start no other and its memory ceiling
    /// is the whole of what it has (ADR 9739).
    pub sole_process: bool,
}

impl SystemCalls {
    /// The byte a worker's greeting carries for this answer: the decoder's greeting and
    /// `confined-transport`'s carry the same one, so that a reading is spelled once.
    #[must_use]
    pub fn wire_byte(self) -> u8 {
        match self {
            Self::Unfiltered => 0,
            Self::Filtered => 1,
            Self::Seatbelt => 2,
            Self::Windows(WindowsLayers {
                app_container,
                win32k_refused,
                restricted_token,
                sole_process,
            }) => {
                3 | (u8::from(app_container) << 2)
                    | (u8::from(win32k_refused) << 3)
                    | (u8::from(restricted_token) << 4)
                    | (u8::from(sole_process) << 5)
            }
        }
    }

    /// The answer [`Self::wire_byte`] carried, or `None` for a byte no answer is.
    #[must_use]
    pub fn from_wire_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Unfiltered),
            1 => Some(Self::Filtered),
            2 => Some(Self::Seatbelt),
            _ if byte & 0b1100_0011 == 3 => Some(Self::Windows(WindowsLayers {
                app_container: byte & (1 << 2) != 0,
                win32k_refused: byte & (1 << 3) != 0,
                restricted_token: byte & (1 << 4) != 0,
                sole_process: byte & (1 << 5) != 0,
            })),
            _ => None,
        }
    }
}

/// What confinement was achieved.
///
/// Reported rather than assumed: the parent process logs it, and a test asserts the
/// strongest level on a kernel that can provide it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Confinement {
    /// How thoroughly Landlock could be applied.
    pub landlock: LandlockLevel,
    /// The memory ceiling the worker is held to, in bytes, or 0 where there is none.
    ///
    /// On Linux the kernel holds it inside the worker as `RLIMIT_AS`, and an allocation past it
    /// fails. On macOS no process can set one on itself, so the process that started the worker
    /// samples its physical footprint and kills it past this number (`crate::watch`, ADR 4521):
    /// the same bound, held from outside and a sampling interval late.
    pub address_space_limit: u64,
    /// Whether the system-call allow-list is in force.
    pub system_calls: SystemCalls,
}

impl Confinement {
    /// Whether the kernel is enforcing the properties this crate exists to provide.
    ///
    /// True only where the system-call filter, the Seatbelt profile or the `AppContainer` is in
    /// force, because that is the layer the no-filesystem, no-network property rests on. Landlock,
    /// win32k's refusal and the restricted token are defence in depth, and their absence weakens
    /// rather than removes; a missing filter, profile or container removes.
    #[must_use]
    pub fn is_enforced(&self) -> bool {
        match self.system_calls {
            SystemCalls::Filtered | SystemCalls::Seatbelt => true,
            SystemCalls::Windows(layers) => layers.app_container,
            SystemCalls::Unfiltered => false,
        }
    }

    /// What [`Self::address_space_limit`] bounds, as a sentence about it names it.
    ///
    /// The number is the same on every platform, and what it is held against is not: Linux
    /// installs it as `RLIMIT_AS` and the worker's *address space* meets it, a macOS worker's
    /// starting process kills it once its *physical footprint* passes it (ADR 4521), and a Windows
    /// worker's job object refuses a commit past it (ADR 5285). A refusal that names the ceiling
    /// names the one in force, so that it states no limit the platform never installed.
    #[must_use]
    pub fn ceiling_name(&self) -> &'static str {
        match self.system_calls {
            SystemCalls::Seatbelt => "memory-footprint ceiling",
            SystemCalls::Windows(_) => "committed-memory ceiling",
            SystemCalls::Filtered | SystemCalls::Unfiltered => "address-space ceiling",
        }
    }

    /// One sentence naming what is *not* enforced, or `None` where everything is.
    ///
    /// For a host with somewhere to print it. Written here rather than in the host because
    /// what a weakened confinement gives up is this crate's knowledge, not a window's.
    #[must_use]
    pub fn shortfall(&self) -> Option<String> {
        let mut missing = Vec::new();
        match self.system_calls {
            SystemCalls::Unfiltered => missing.push(
                "no system-call filter, so the worker's filesystem and network are the process's own",
            ),
            SystemCalls::Windows(layers) => {
                if !layers.app_container {
                    missing.push(
                        "no AppContainer, so the worker's filesystem and network are the \
                         process's own",
                    );
                }
                if !layers.win32k_refused {
                    missing.push("win32k's system calls are not refused");
                }
                if !layers.restricted_token {
                    missing.push("no restricted token");
                }
                if !layers.sole_process {
                    missing.push(
                        "no limit on the processes it may start, each with the memory ceiling again",
                    );
                }
            }
            SystemCalls::Filtered | SystemCalls::Seatbelt => {}
        }
        if self.address_space_limit == 0 {
            missing.push(
                "no address-space ceiling, so a decompression bomb is bounded only by this machine",
            );
        }
        // Landlock is a Linux mechanism and a layer *under* the filter: its absence is worth a
        // word where seccomp is the filter, and none where Seatbelt or Windows' layers are, which
        // have no such layer.
        if matches!(
            self.system_calls,
            SystemCalls::Filtered | SystemCalls::Unfiltered
        ) {
            match self.landlock {
                LandlockLevel::Enforced => {}
                LandlockLevel::Partial => missing.push(
                    "a Landlock domain without the rights this kernel lacks, among them the scopes \
                     over signals and abstract sockets",
                ),
                LandlockLevel::Unavailable => missing.push("no Landlock domain"),
            }
        }
        if missing.is_empty() {
            return None;
        }
        let how = if self.is_enforced() {
            "it is confined without"
        } else {
            "it is not confined"
        };
        Some(format!(
            "the image decoder runs in a separate process, which still contains a panic and a \
             crash, but {how}: {}",
            missing.join("; ")
        ))
    }

    /// The confinement of a worker that has not greeted, and of a platform with no mechanism.
    pub(crate) const NONE: Self = Self {
        landlock: LandlockLevel::Unavailable,
        address_space_limit: 0,
        system_calls: SystemCalls::Unfiltered,
    };
}

/// Why a process could not be confined.
///
/// Every variant is Linux's or macOS's, because those are where the mechanisms are. On Windows
/// [`apply`] installs nothing and cannot fail, which is what an enum with no reachable variants
/// says in the type system rather than in a comment.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LockdownError {
    /// A resource limit could not be installed.
    #[cfg(target_os = "linux")]
    #[error("setting {resource} failed: {source}")]
    Rlimit {
        /// Which limit.
        resource: &'static str,
        /// The system error.
        #[source]
        source: std::io::Error,
    },
    /// The Landlock ruleset could not be built, which is a programming error rather than a
    /// kernel one — an unsupported kernel yields [`LandlockLevel::Unavailable`] instead.
    #[cfg(target_os = "linux")]
    #[error("building the Landlock ruleset failed: {0}")]
    Landlock(#[from] landlock::RulesetError),
    /// This architecture has no seccomp back end in `seccompiler`.
    #[cfg(target_os = "linux")]
    #[error("no seccomp filter can be built for the {0} architecture")]
    UnknownArchitecture(String),
    /// The seccomp filter could not be compiled from the allow-list.
    #[cfg(target_os = "linux")]
    #[error("compiling the seccomp filter failed: {0}")]
    SeccompCompile(#[from] seccompiler::BackendError),
    /// The seccomp filter could not be installed.
    #[cfg(target_os = "linux")]
    #[error("installing the seccomp filter failed: {0}")]
    Seccomp(#[from] seccompiler::Error),
    /// The Seatbelt profile was not accepted.
    #[cfg(target_os = "macos")]
    #[error("entering the Seatbelt profile failed: {0}")]
    Seatbelt(#[from] darwin_sandbox::EnterError),
}

#[cfg(windows)]
pub use crate::windows_start::{
    CONTAINER, Child as LayeredProcess, Layered, ceiling_of, container_for, run_as_a_worker,
    run_under, start_under,
};

/// Whether every worker of this build confines itself, by [`apply_for`].
///
/// A property of the *build* rather than of a worker, and therefore knowable before anything
/// is spawned — which is what a host needs, because `CLAUDE.md`'s startup rules forbid starting
/// a worker to find out. `false` on Windows, where a worker cannot confine itself: its layers are
/// laid on by the process that starts it — this crate's for the decoder (ADR 5285),
/// `confined-transport`'s `Host::start_under` for the others (ADR 5309) — and whether its
/// `AppContainer` holds depends on the program's folder.
///
/// [`Confinement::is_enforced`] is the same question asked of a worker that exists, and is the
/// one to trust: a kernel can refuse what a build offers.
pub const ENFORCED_BY_THIS_BUILD: bool = cfg!(any(target_os = "linux", target_os = "macos"));

/// Confines the calling thread. There is no way to undo this.
///
/// # Errors
///
/// Returns [`LockdownError`] if a limit or the seccomp filter could not be installed. A
/// caller that gets an error must not continue with the work it intended to confine. On a
/// platform with no confinement to install this cannot fail, and answers
/// `Confinement::NONE`.
///
/// `#[must_use]` because on Windows the error type has no reachable variants, so the compiler
/// would let a caller drop the whole answer — including the part that says what was *not*
/// enforced, which is the one thing this crate promises never to lose quietly.
#[must_use = "the confinement reached is what a host has to report"]
pub fn apply() -> Result<Confinement, LockdownError> {
    apply_for(Profile::Decoder)
}

/// Whether this process has installed its system-call filter or entered its Seatbelt profile.
///
/// Set once, by the confinement, and never cleared — neither can be removed. Read by
/// [`crate::decode()`], whose in-process deadline starts a thread: a confined process must not
/// take that path, because the filter kills it (ADR 1447). A Seatbelt profile would let the thread
/// start, and takes the same path anyway, so that a confined process decodes the same way on both
/// platforms and its deadline is the one its starting process holds.
pub(crate) static CONFINED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Whether this process is behind its own system-call filter or Seatbelt profile ([`apply_for`]
/// has succeeded).
#[must_use]
pub fn is_confined() -> bool {
    CONFINED.load(std::sync::atomic::Ordering::Acquire)
}

/// Confines the calling thread for one kind of work. There is no way to undo this.
///
/// [`apply`] is this with [`Profile::Decoder`], which is what `pdf-sandbox-worker` wants and what
/// this crate meant by "confined" before there was a second program to confine.
///
/// # Errors
///
/// Returns [`LockdownError`] if a limit or the seccomp filter could not be installed. A caller
/// that gets an error must not continue with the work it intended to confine. On a platform with
/// no confinement to install this cannot fail, and answers `Confinement::NONE`.
///
/// `#[must_use]` for [`apply`]'s reason: on Windows the error type has no reachable variants, so
/// the compiler would let a caller drop the part of the answer that says what was *not* enforced.
#[must_use = "the confinement reached is what a host has to report"]
pub fn apply_for(profile: Profile) -> Result<Confinement, LockdownError> {
    #[cfg(target_os = "linux")]
    {
        crate::lockdown_linux::apply(profile, None)
    }
    #[cfg(target_os = "macos")]
    {
        crate::lockdown_macos::apply(profile, None)
    }
    #[cfg(windows)]
    {
        let _ = profile;
        Ok(crate::lockdown_windows::read_back())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = profile;
        Ok(Confinement::NONE)
    }
}

/// Confines a decoder whose address-space ceiling is `address_space` bytes rather than the
/// profile's own, never lower than it.
///
/// The one caller is a worker started for a writer's full-resolution decodes
/// ([`crate::Sandbox::whole`]): the ceiling is sized from the sample budget the operator
/// stated, so the bound is still explicit and still the kernel's (ADR 1333). The system-call
/// list is [`Profile::Decoder`]'s unchanged.
///
/// # Errors
///
/// As [`apply_for`].
#[must_use = "the confinement reached is what a host has to report"]
pub(crate) fn apply_for_decoder_within(address_space: u64) -> Result<Confinement, LockdownError> {
    #[cfg(target_os = "linux")]
    {
        crate::lockdown_linux::apply(Profile::Decoder, Some(address_space))
    }
    #[cfg(target_os = "macos")]
    {
        crate::lockdown_macos::apply(Profile::Decoder, Some(address_space))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = address_space;
        apply_for(Profile::Decoder)
    }
}

#[cfg(test)]
mod tests {
    use super::{Confinement, LandlockLevel, SystemCalls, WindowsLayers};

    #[test]
    fn a_confinement_that_enforces_nothing_says_all_three_things() {
        let sentence = Confinement::NONE.shortfall().expect("a shortfall");
        assert!(sentence.contains("system-call filter"), "{sentence}");
        assert!(sentence.contains("address-space"), "{sentence}");
        assert!(sentence.contains("Landlock"), "{sentence}");
        assert!(!Confinement::NONE.is_enforced());
    }

    /// A worker in a Seatbelt profile with its ceiling is enforced and owes no sentence: Landlock
    /// is a layer under seccomp, and a platform with neither has nothing of it to report missing.
    #[test]
    fn seatbelt_with_a_ceiling_is_enforced_and_says_nothing() {
        let seatbelt = Confinement {
            landlock: LandlockLevel::Unavailable,
            address_space_limit: 1 << 30,
            system_calls: SystemCalls::Seatbelt,
        };
        assert!(seatbelt.is_enforced());
        assert_eq!(seatbelt.shortfall(), None);
    }

    /// The ceiling is named by what holds it: an address space where the worker holds it on itself
    /// (`RLIMIT_AS`), a physical footprint where the process that started it does (ADR 4521), so a
    /// sentence about a macOS worker's ceiling does not name a limit macOS never installed.
    #[test]
    fn the_ceiling_is_named_by_what_holds_it() {
        let named = |system_calls| {
            Confinement {
                landlock: LandlockLevel::Unavailable,
                address_space_limit: 1 << 30,
                system_calls,
            }
            .ceiling_name()
        };
        assert_eq!(named(SystemCalls::Filtered), "address-space ceiling");
        assert_eq!(named(SystemCalls::Seatbelt), "memory-footprint ceiling");
        assert_eq!(named(SystemCalls::Unfiltered), "address-space ceiling");
        assert_eq!(
            named(SystemCalls::Windows(WindowsLayers::default())),
            "committed-memory ceiling"
        );
    }

    /// Windows' three layers held and a ceiling read back: enforced, and nothing to say — no
    /// Landlock line, because Windows has no such layer (ADR 5285).
    #[test]
    fn every_windows_layer_with_a_ceiling_is_enforced_and_says_nothing() {
        let held = Confinement {
            landlock: LandlockLevel::Unavailable,
            address_space_limit: 1 << 30,
            system_calls: SystemCalls::Windows(WindowsLayers {
                app_container: true,
                win32k_refused: true,
                restricted_token: true,
                sole_process: true,
            }),
        };
        assert!(held.is_enforced());
        assert_eq!(held.shortfall(), None);
    }

    /// The container is the property and the other two are depth: a worker whose program its
    /// container may not run is not enforced, and each layer missing is named by what it is.
    #[test]
    fn the_container_is_the_property_and_each_missing_layer_is_named() {
        let without = |layers| Confinement {
            landlock: LandlockLevel::Unavailable,
            address_space_limit: 1 << 30,
            system_calls: SystemCalls::Windows(layers),
        };
        let uncontained = without(WindowsLayers {
            app_container: false,
            win32k_refused: true,
            restricted_token: true,
            sole_process: true,
        });
        assert!(!uncontained.is_enforced());
        let sentence = uncontained.shortfall().expect("a shortfall");
        assert!(
            sentence.contains("not confined: no AppContainer"),
            "{sentence}"
        );
        assert!(!sentence.contains("Landlock"), "{sentence}");
        let open = without(WindowsLayers {
            app_container: true,
            win32k_refused: false,
            restricted_token: false,
            sole_process: false,
        });
        assert!(open.is_enforced());
        let sentence = open.shortfall().expect("a shortfall");
        assert!(sentence.contains("confined without: win32k"), "{sentence}");
        assert!(sentence.contains("no restricted token"), "{sentence}");
        assert!(sentence.contains("no limit on the processes"), "{sentence}");
    }

    /// A kernel with some of Landlock's rights is not reported as one with none, and what it lacks
    /// is named.
    #[test]
    fn a_partial_landlock_domain_names_what_it_lacks() {
        let with = |landlock| {
            Confinement {
                landlock,
                address_space_limit: 1,
                system_calls: SystemCalls::Filtered,
            }
            .shortfall()
        };
        assert_eq!(with(LandlockLevel::Enforced), None);
        let partial = with(LandlockLevel::Partial).expect("a shortfall");
        assert!(partial.contains("scopes over signals"), "{partial}");
        assert!(!partial.contains("no Landlock domain"), "{partial}");
        let none = with(LandlockLevel::Unavailable).expect("a shortfall");
        assert!(none.contains("no Landlock domain"), "{none}");
    }

    /// Every answer's byte reads back as that answer, and no other byte reads as one.
    #[test]
    fn each_answer_has_one_byte() {
        let mut answers = 0;
        for byte in 0..=u8::MAX {
            if let Some(answer) = SystemCalls::from_wire_byte(byte) {
                assert_eq!(answer.wire_byte(), byte);
                answers += 1;
            }
        }
        assert_eq!(answers, 3 + 16);
    }

    /// A worker with the filter and the ceiling is enforced whatever Landlock managed.
    ///
    /// The distinction the crate rests on: seccomp carries the no-filesystem, no-network
    /// property on its own, and Landlock is depth. So a kernel without Landlock still
    /// reports an enforced confinement, and still says what it did not get.
    #[test]
    fn landlock_is_depth_and_seccomp_is_the_property() {
        let partial = Confinement {
            landlock: LandlockLevel::Unavailable,
            address_space_limit: 1 << 30,
            system_calls: SystemCalls::Filtered,
        };
        assert!(partial.is_enforced());
        assert!(
            partial
                .shortfall()
                .is_some_and(|sentence| sentence.contains("Landlock"))
        );
    }
}
