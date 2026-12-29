//! The privileged side of the boundary: start a worker, exchange frames with it, end it.

use std::io::{PipeReader, Read as _, Write as _};
use std::path::Path;
use std::process::{Command as OsCommand, Stdio};

use pdf_sandbox::lockdown::{Confinement, Profile};

use std::num::NonZeroU32;

use crate::ring::{HostRing, RING, RingError, Shape};
use crate::stream::{Budget, Stream, StreamError};
use crate::supervision::Canceller;
use crate::traffic::Traffic;
use crate::{Channel, SentDescriptor, frame, greeting};

/// A frame read inside a limit: its kind and payload, or its kind and length where it was longer
/// than the limit and was read past.
#[derive(Debug)]
pub(crate) enum Framed {
    /// A frame the limit admitted.
    Frame(u8, Vec<u8>),
    /// A frame longer than the limit, read past so that the next starts where it should.
    Discarded {
        /// Its kind.
        kind: u8,
        /// The length its header claimed.
        length: usize,
    },
}

/// Why an exchange with a confined worker could not happen.
///
/// Every variant is a *refusal*, and none of them is a reason to carry on as though the work had
/// happened somewhere else. There is deliberately no path in this crate that does the work in the
/// calling process when a worker cannot be started, which is the same rule `pdf-sandbox` states
/// and for the same reason.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum TransportError {
    /// The worker program could not be started.
    #[error("starting the confined worker failed: {0}")]
    Spawn(#[source] std::io::Error),
    /// The worker stopped before answering.
    #[error("the confined worker stopped without answering ({detail})")]
    WorkerDied {
        /// How it stopped, as far as the host can tell.
        detail: String,
    },
    /// The socket to the worker, or the pipe from it, failed.
    #[error("the connection to the confined worker failed: {0}")]
    Connection(#[source] std::io::Error),
    /// The worker sent a frame whose header this build cannot read.
    #[error("the confined worker sent a frame whose header this build cannot read")]
    UnrecognisedFrame,
    /// The worker speaks this protocol from other sources: a stale binary beside a newer host,
    /// or the reverse (ADR 4123). It was ended before anything was asked of it.
    #[error(
        "the confined worker was built from other sources (build {theirs:016x}, where this host \
         is {ours:016x}); build the worker and its host together"
    )]
    OtherBuild {
        /// This host's build stamp.
        ours: u64,
        /// The worker's.
        theirs: u64,
    },
    /// The worker sent a message this process could not find room for.
    ///
    /// **The mirror of the worker's own refusal, and it is here because the worker is the
    /// untrusted side of this boundary**: a length it states is a claim, and a host that believed
    /// a two-gibibyte claim would abort on the allocation instead of refusing it. The frame's
    /// bytes are read and thrown away, so the worker and whatever it holds survive the refusal.
    #[error("the confined worker sent {bytes} bytes and this process could not find room for them")]
    NoRoom {
        /// What the frame header claimed.
        bytes: usize,
    },
    /// A [`Canceller`] ended the worker, so there is nothing left to ask.
    ///
    /// Distinct from [`Self::WorkerDied`] on purpose: a worker that died is a fault to report, and
    /// a worker the host itself ended is not.
    #[error("the confined worker was cancelled, and it ended with it")]
    Cancelled,
}

/// A resource a host hands a confined worker: what identifies it, and what is in it.
///
/// **The broker opens the file; the worker never does and never could.** That is the whole of the
/// port's security property, and it is unchanged by the bytes crossing rather than a descriptor —
/// see [`frame::RESOURCE_ANSWER`] for why they do. The identity is whatever the asking protocol
/// wants to call the thing; this crate does not read it.
#[derive(Debug)]
pub struct Provided {
    /// What identifies the resource, in the asking protocol's own words.
    pub identity: Vec<u8>,
    /// The resource itself.
    pub content: Vec<u8>,
}

/// What a host answers a confined worker's resource requests with.
///
/// **The default is `None` and that is the whole of `doc/todo/59`'s "`can`, not `must`"**: a host
/// that never calls [`Host::offer`] answers every request with *nothing offered*, and its worker
/// carries on exactly as it did before this layer existed. Registering one is a deliberate act by
/// a host that has decided its user's own files may be read on its user's behalf.
///
/// It is called on the host's thread, inside the exchange the worker is blocked on, so it must
/// not itself talk to that worker.
pub type Broker = Box<dyn Fn(&[u8]) -> Option<Provided> + Send + Sync>;

/// What a host hands a confined worker's notices to ([`frame::NOTICE`]).
///
/// Called on the host's thread, inside the exchange the worker is working on, with the notice's
/// payload; it answers nothing and must not itself talk to that worker. The default is none, and a
/// host with none throws every notice away, which is what a worker that sends them is written to
/// expect.
pub type Listener = Box<dyn Fn(&[u8]) + Send + Sync>;

/// A running confined worker, and the frames a host exchanges with it.
///
/// **Every call here blocks for as long as the work takes**, and that is deliberate — see
/// [`Canceller`] for why the work has no deadline and what a host holds instead.
pub struct Host {
    /// The cancel flag and the child.
    canceller: Canceller,
    /// The worker's standard input: a socket where a descriptor can cross.
    to_worker: Channel,
    /// The worker's standard output: bytes only.
    from_worker: PipeReader,
    /// What the worker reported it reached.
    confinement: Confinement,
    /// What this host answers a resource request with, if it answers one at all.
    resources: Option<Broker>,
    /// What this host hands a notice to, if it listens at all.
    notices: Option<Listener>,
    /// The ring the worker holds, once one is attached (ADR 3513).
    ring: Option<HostRing>,
    /// How many resource requests this worker has sent in its whole life, counted against
    /// [`frame::MAX_RESOURCE_REQUESTS`] (ADR 4088).
    requests_brokered: usize,
    /// What has crossed since the greeting ([`Self::traffic`]).
    traffic: Traffic,
    /// The worker's memory ceiling, held by this process where the worker cannot hold it on
    /// itself — macOS (`pdf_sandbox::watch`, ADR 4521); `None` everywhere else.
    watch: Option<pdf_sandbox::watch::Watch>,
}

/// Written by hand because a [`Broker`] and a [`Listener`] are closures and have nothing to print.
impl std::fmt::Debug for Host {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Host")
            .field("canceller", &self.canceller)
            .field("to_worker", &self.to_worker)
            .field("from_worker", &self.from_worker)
            .field("confinement", &self.confinement)
            .field("resources", &self.resources.as_ref().map(|_| "a broker"))
            .field("notices", &self.notices.as_ref().map(|_| "a listener"))
            .field("ring", &self.ring)
            .field("requests_brokered", &self.requests_brokered)
            .field("traffic", &self.traffic)
            .field("watch", &self.watch)
            .finish()
    }
}

impl Host {
    /// Starts `program` as a confined worker and reads its greeting as `identity`.
    ///
    /// The greeting is what the worker reached, not what it asked for: a kernel can refuse what a
    /// build offers, so [`Self::confinement`] is a report rather than a promise.
    ///
    /// The canceller is armed before the worker is spawned, which closes the one gap a handle
    /// obtained afterwards cannot: this call blocks reading the greeting, and a handle taken from
    /// its result does not exist while it is blocked.
    ///
    /// On Windows, where only the starter can lay a worker's layers on, a worker started here has
    /// none and its greeting says so; [`Self::start_under`] is the start that gives them.
    ///
    /// # Errors
    ///
    /// See [`TransportError`]. A worker that cannot confine itself never sends a greeting, so it
    /// arrives here as [`TransportError::WorkerDied`] — never as a worker that quietly runs
    /// unconfined.
    pub fn start(
        program: &Path,
        identity: &greeting::Identity,
        canceller: &Canceller,
    ) -> Result<Self, TransportError> {
        Self::started(program, *identity, None, canceller)
    }

    /// Starts `program` as [`Self::start`] does, the worker confined for `profile`'s work.
    ///
    /// On Linux and macOS the worker confines itself, and `profile` is the one its program applies
    /// before it greets. **On Windows the layers are the starter's to lay on** (ADR 5285), so the
    /// worker is created suspended under `pdf-sandbox`'s: win32k refused, a restricted token,
    /// `profile`'s own `AppContainer` where the program's folder grants it, and a job object at
    /// `profile`'s ceiling, held before its first instruction runs (ADR 5309). What held is read
    /// back by the worker and is in its greeting either way.
    ///
    /// # Errors
    ///
    /// As [`Self::start`].
    pub fn start_under(
        program: &Path,
        identity: &greeting::Identity,
        profile: Profile,
        canceller: &Canceller,
    ) -> Result<Self, TransportError> {
        Self::started(program, *identity, Some(profile), canceller)
    }

    fn started(
        program: &Path,
        identity: greeting::Identity,
        profile: Option<Profile>,
        canceller: &Canceller,
    ) -> Result<Self, TransportError> {
        if canceller.is_cancelled() {
            return Err(TransportError::Cancelled);
        }

        let name = program.file_name().map_or_else(
            || String::from("the confined worker"),
            |name| name.to_string_lossy().into_owned(),
        );
        #[cfg(windows)]
        let (to_worker, from_worker, pid) = match profile {
            Some(profile) => Self::create_layered(program, profile, &name, canceller)?,
            None => Self::spawn(program, &name, canceller)?,
        };
        // The worker applies its profile itself, before it greets.
        #[cfg(not(windows))]
        let (to_worker, from_worker, pid) = {
            let _ = profile;
            Self::spawn(program, &name, canceller)?
        };
        // Adopted before the blocking read below, so that a cancel arriving during the greeting
        // has something to signal — and re-checked after adopting, because one arriving between
        // the check above and this line would otherwise have found an empty slot and been lost.
        if canceller.is_cancelled() {
            canceller.kill();
        }

        // Read before anything is constructed, so that the confinement this holds is the one the
        // worker reported rather than a value that stood in for it: until the greeting arrives,
        // nothing is known about the process on the other end — including whether it is the
        // worker at all.
        let mut said = [0u8; greeting::LEN];
        let mut from_worker = from_worker;
        let confinement = match from_worker.read_exact(&mut said) {
            Ok(()) => greeting::parse(&identity, &said),
            Err(_) => Err(greeting::Unlike::NotAGreeting),
        };
        let confinement = match confinement {
            Ok(confinement) => confinement,
            // A worker of this protocol from another tree is alive and would answer; it is ended
            // and named rather than asked anything (review 2385's W05, ADR 4123).
            Err(greeting::Unlike::OtherBuild { theirs }) => {
                canceller.kill();
                let _ = canceller.reap();
                return Err(TransportError::OtherBuild {
                    ours: identity.build,
                    theirs,
                });
            }
            Err(greeting::Unlike::NotAGreeting) => {
                let detail = canceller.reap();
                return Err(if canceller.is_cancelled() {
                    TransportError::Cancelled
                } else {
                    TransportError::WorkerDied { detail }
                });
            }
        };

        // Before the first message, so that nothing the worker is sent is read unwatched: the
        // ceiling is the one it reported once confined, before it had read anything at all.
        let watch = match pdf_sandbox::watch::Watch::start(pid, confinement.address_space_limit) {
            Ok(watch) => watch,
            Err(error) => {
                canceller.kill();
                let _ = canceller.reap();
                return Err(TransportError::Spawn(error));
            }
        };

        Ok(Self {
            canceller: canceller.clone(),
            to_worker,
            from_worker,
            confinement,
            resources: None,
            notices: None,
            ring: None,
            requests_brokered: 0,
            traffic: Traffic::default(),
            watch,
        })
    }

    /// Spawns `program` with the standard library, and hands it to `canceller`.
    fn spawn(
        program: &Path,
        name: &str,
        canceller: &Canceller,
    ) -> Result<(Channel, PipeReader, u32), TransportError> {
        let (to_worker, worker_end) = Channel::pair().map_err(TransportError::Spawn)?;
        let mut child = OsCommand::new(program)
            // **One allocator arena, and it is a finding rather than a tuning knob.** `glibc`
            // creates a per-thread arena at a thread's *first* allocation, and sizes the number
            // of arenas from `__get_nprocs`, which reads `/sys/devices/system/cpu/online` — an
            // `openat` every confined profile here kills the process for. So a worker that
            // dispatches any work onto a second thread dies on that thread's first `malloc`,
            // whatever the work was: `pdf-vfs-worker` extracting the two images on page 60 of
            // `doc/Tagged-PDF-Best-Practice-Guide.pdf` was killed with `SIGSYS`, `syscall=257`
            // in the kernel's own audit line, while every page with one image was fine —
            // `rayon` runs a single item on the calling thread and hands two to the pool
            // (ADR 0865).
            //
            // `MALLOC_ARENA_MAX` is read by `glibc` at start-up, so it has to be set *here*,
            // by whoever spawns: the worker itself is already past it by `main`, and the
            // confinement cannot be moved after the pool because the Landlock domain is
            // per-thread. With the limit set, both workers build a pool as wide as the machine
            // inside their confinement, and no thread of it asks the kernel (ADRs 1554, 1804).
            .env("MALLOC_ARENA_MAX", "1")
            .stdin(worker_end)
            .stdout(Stdio::piped())
            // A pipe rather than the inherited descriptor: `RLIMIT_FSIZE` is 0 in the confinement,
            // so a worker whose standard error is a *file* — every logged deployment — is killed
            // by `SIGXFSZ` the moment it tries to explain itself. It is still written on to this
            // process's standard error, so an operator sees what they saw before.
            .stderr(Stdio::piped())
            .spawn()
            .map_err(TransportError::Spawn)?;

        let (Some(to_worker), Some(from_worker)) =
            (to_worker.attach(&mut child), child.stdout.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(TransportError::Spawn(std::io::Error::other(
                "the worker was started without pipes",
            )));
        };

        let pid = child.id();
        canceller.adopt(name, child);
        // One type of pipe for both starts, the standard library's child's and the layered one's.
        #[cfg(unix)]
        let from_worker = PipeReader::from(std::os::fd::OwnedFd::from(from_worker));
        #[cfg(windows)]
        let from_worker = PipeReader::from(std::os::windows::io::OwnedHandle::from(from_worker));
        Ok((to_worker, from_worker, pid))
    }

    /// Creates `program` under Windows' layers for `profile` (ADR 5309), and hands it to
    /// `canceller`.
    #[cfg(windows)]
    fn create_layered(
        program: &Path,
        profile: Profile,
        name: &str,
        canceller: &Canceller,
    ) -> Result<(Channel, PipeReader, u32), TransportError> {
        let pdf_sandbox::lockdown::Layered {
            process,
            input,
            output,
            errors,
        } = pdf_sandbox::lockdown::start_under(
            profile,
            program,
            &[],
            pdf_sandbox::lockdown::ceiling_of(profile),
        )
        .map_err(|error| TransportError::Spawn(std::io::Error::other(error)))?;
        let pid = process.id();
        canceller.adopt_layered(name, process, errors);
        Ok((Channel::from_pipe(input), output, pid))
    }

    /// States what this host will answer the worker's resource requests with.
    ///
    /// **A port, not a permission.** Nothing about the worker's confinement changes: it still has
    /// no filesystem, no network and the same allow-list, and it still cannot name a path. What it
    /// gains is that a description it sends may come back as an open descriptor, chosen and opened
    /// by *this* process. See `pdf_font::provider` for the one such description this tree has.
    ///
    /// A host that never calls this answers every request with *nothing offered*, which costs one
    /// round trip per distinct description and changes no result.
    pub fn offer(&mut self, broker: Broker) {
        self.resources = Some(broker);
    }

    /// States what this host hands the worker's notices to ([`frame::NOTICE`]).
    ///
    /// Nothing about the worker changes either: it writes its notices whether anybody listens or
    /// not, because it cannot tell, and a host that never calls this reads past every one.
    pub fn listen(&mut self, listener: Listener) {
        self.notices = Some(listener);
    }

    /// What confinement the worker reached.
    ///
    /// [`Confinement::shortfall`] is the sentence to print when it is not everything: a host that
    /// believed itself confined and was not is the failure this whole arrangement exists to
    /// prevent.
    #[must_use]
    pub fn confinement(&self) -> Confinement {
        self.confinement
    }

    /// A handle another thread can end this worker with.
    #[must_use]
    pub fn canceller(&self) -> Canceller {
        self.canceller.clone()
    }

    /// What has crossed between this host and its worker since the greeting, both ways.
    #[must_use]
    pub fn traffic(&self) -> Traffic {
        self.traffic
    }

    /// Whether this worker has been cancelled, in which case every call refuses.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.canceller.is_cancelled()
    }

    /// Writes one frame and reads the one that answers it.
    ///
    /// # Errors
    ///
    /// See [`TransportError`].
    pub fn exchange(
        &mut self,
        kind: u8,
        payload: &[u8],
        descriptor: Option<SentDescriptor<'_>>,
    ) -> Result<(u8, Vec<u8>), TransportError> {
        self.still_running()?;
        self.write_frame(kind, payload, descriptor)?;
        self.read_frame()
    }

    /// Writes one frame and reads nothing back, for a conversation the *worker* leads.
    ///
    /// [`Host::exchange`] is a question and its answer, which is the shape of a worker that
    /// answers; a worker that runs a whole program and asks its host for the world as it goes —
    /// `quorra-transform-worker`, ADR 2140 — sends many frames that want no reply, and the host
    /// answers the few that do with this.
    ///
    /// # Errors
    ///
    /// See [`TransportError`].
    pub fn send(
        &mut self,
        kind: u8,
        payload: &[u8],
        descriptor: Option<SentDescriptor<'_>>,
    ) -> Result<(), TransportError> {
        self.still_running()?;
        self.write_frame(kind, payload, descriptor)
    }

    /// Writes a frame of `kind` for each of `payloads`, in one write, and reads nothing back.
    ///
    /// **For questions of a few bytes, where [`Host::send`]'s two writes a frame cost more than the
    /// copy into one buffer**: nine questions behind a command are one system call and not eighteen
    /// (ADR 11197). A payload of any size belongs in [`Host::send`], which never copies it.
    ///
    /// # Errors
    ///
    /// See [`TransportError`].
    pub fn send_together(&mut self, kind: u8, payloads: &[Vec<u8>]) -> Result<(), TransportError> {
        if payloads.is_empty() {
            return Ok(());
        }
        self.still_running()?;
        let bytes = payloads
            .iter()
            .map(|payload| payload.len().saturating_add(frame::HEADER_LEN))
            .sum();
        let mut together = Vec::with_capacity(bytes);
        for payload in payloads {
            together.extend_from_slice(&frame::header(kind, payload.len()));
            together.extend_from_slice(payload);
            self.traffic.sent(payload.len());
        }
        self.to_worker
            .write_all(&together)
            .and_then(|()| self.to_worker.flush())
            .map_err(|error| self.explain(error))
    }

    /// Reads the worker's next frame, answering any resource request or notice that comes first,
    /// exactly as [`Host::exchange`] does after it has written.
    ///
    /// # Errors
    ///
    /// See [`TransportError`].
    pub fn receive(&mut self) -> Result<(u8, Vec<u8>), TransportError> {
        self.still_running()?;
        self.read_frame()
    }

    /// Writes one frame and flushes it.
    ///
    /// **Header and payload in two calls, never concatenated.** A document is 19.2 MB, and putting
    /// nine bytes in front of it by building a third buffer costs a whole pass over it plus the
    /// page faults for a fresh allocation that size. The socket itself moves those bytes in about
    /// 4 ms; everything around it cost ten times that (ADR 0241).
    ///
    /// **A descriptor rides beside the header** (ADR 0812): the nine header bytes go out with
    /// `sendmsg` and the descriptor as `SCM_RIGHTS`, so the worker's `recvmsg` of the header is
    /// what delivers it, and the payload follows as bytes. The kernel duplicates the descriptor
    /// into the worker at that moment; what this side holds stays this side's.
    fn write_frame(
        &mut self,
        kind: u8,
        payload: &[u8],
        descriptor: Option<SentDescriptor<'_>>,
    ) -> Result<(), TransportError> {
        let header = frame::header(kind, payload.len());
        self.traffic.sent(payload.len());
        self.to_worker
            .send_header(&header, descriptor)
            .and_then(|()| self.to_worker.write_all(payload))
            .and_then(|()| self.to_worker.flush())
            .map_err(|error| self.explain(error))
    }

    /// Opens a stream: `request` under the asking protocol's own `kind`, answered by items the
    /// worker sends `window` at a time, within `budget` (ADR 3501; see [`crate::stream`]).
    ///
    /// # Errors
    ///
    /// See [`StreamError`]: a budget of no frames opens nothing, and the open request's write can
    /// fail as an exchange's can.
    pub fn stream(
        &mut self,
        kind: u8,
        request: &[u8],
        window: NonZeroU32,
        budget: Budget,
    ) -> Result<Stream<'_>, StreamError> {
        Stream::open(self, kind, request, window, budget)
    }

    /// Attaches a shared-memory ring of `shape` to the worker, so that its streams' large items
    /// cross in place rather than through the pipe ([`crate::ring`], ADR 3513).
    ///
    /// **Once a worker**: the worker keeps the ring's descriptor in the one slot its confinement
    /// leaves, so a second could not reach it; a stream whose items do not fit asks for a new
    /// worker. **Half the worker's address space at most**, where its greeting reports a ceiling:
    /// the other half is the decoder's.
    ///
    /// # Errors
    ///
    /// See [`RingError`]. A worker that answers the ring with anything but an empty [`RING`] has
    /// broken the contract, and is ended.
    pub fn attach_ring(&mut self, shape: Shape) -> Result<(), RingError> {
        if self.ring.is_some() {
            return Err(RingError::Attached);
        }
        let ceiling = self.confinement.address_space_limit;
        if ceiling != 0 && u64::try_from(shape.total()).unwrap_or(u64::MAX) > ceiling / 2 {
            return Err(RingError::Shape(format!(
                "a ring of {} bytes, past half of the worker's {} of {ceiling}",
                shape.total(),
                self.confinement.ceiling_name(),
            )));
        }
        let ring = HostRing::create(shape)?;
        #[cfg(not(windows))]
        let (kind, answer) =
            self.exchange(RING, &ring.shape().encode(), Some(ring.descriptor()))?;
        // Windows' channel carries no handle: the section is written into the worker's table here,
        // and its value crosses in the payload (ADR 5390).
        #[cfg(windows)]
        let (kind, answer) = {
            let given = self
                .canceller
                .give_section(ring.section())
                .ok_or_else(|| {
                    RingError::System(std::io::Error::other(
                        "the worker's process is not held, so it can be given no section",
                    ))
                })?
                .map_err(|error| RingError::System(std::io::Error::other(error)))?;
            self.exchange(RING, &ring.payload(given), None)?
        };
        if kind != RING || !answer.is_empty() {
            self.canceller.cancel();
            return Err(RingError::Refused {
                kind,
                length: answer.len(),
            });
        }
        self.ring = Some(ring);
        Ok(())
    }

    /// The shape of the ring the worker holds, if one is attached.
    #[must_use]
    pub fn ring_shape(&self) -> Option<Shape> {
        self.ring.as_ref().map(HostRing::shape)
    }

    /// The first `length` bytes of `slot`, copied out of the ring.
    pub(crate) fn copy_from_ring(&self, slot: u32, length: usize) -> Option<Vec<u8>> {
        self.ring.as_ref()?.copy_slot(slot, length)
    }

    /// Refuses a call on a worker the host has already ended: fails with
    /// [`TransportError::Cancelled`] once a canceller has ended it.
    ///
    /// Checked before anything is written, so that a cancel arriving between two exchanges is the
    /// same answer as one arriving during the work rather than a pipe error about a dead process.
    pub(crate) fn still_running(&self) -> Result<(), TransportError> {
        if self.canceller.is_cancelled() {
            return Err(TransportError::Cancelled);
        }
        Ok(())
    }

    /// Writes one frame with no descriptor beside it.
    pub(crate) fn write(&mut self, kind: u8, payload: &[u8]) -> Result<(), TransportError> {
        self.write_frame(kind, payload, None)
    }

    /// Reads the worker's next frame as [`Self::receive`] does, but reads past one longer than
    /// `limit` instead of allocating for it, and says so.
    pub(crate) fn read_frame_within(&mut self, limit: usize) -> Result<Framed, TransportError> {
        let (kind, length) = self.next_header()?;
        if length > limit {
            self.discard(length)?;
            return Ok(Framed::Discarded { kind, length });
        }
        self.read_payload(kind, length)
            .map(|(kind, payload)| Framed::Frame(kind, payload))
    }

    /// Reads one whole frame.
    ///
    /// **The buffer is asked for rather than demanded**, because its size is a number the *worker*
    /// wrote into the header and the worker is the untrusted side here.
    fn read_frame(&mut self) -> Result<(u8, Vec<u8>), TransportError> {
        let (kind, length) = self.next_header()?;
        self.read_payload(kind, length)
    }

    /// The header of the worker's next frame that is the caller's to read, after answering any
    /// resource request or notice that comes first.
    fn next_header(&mut self) -> Result<(u8, usize), TransportError> {
        loop {
            let mut header = [0u8; frame::HEADER_LEN];
            self.read_exactly(&mut header)?;
            let (kind, length) =
                frame::parse_header(header).ok_or(TransportError::UnrecognisedFrame)?;
            let interjects = kind == frame::RESOURCE_REQUEST || kind == frame::NOTICE;
            self.traffic.received(length, interjects);
            // The resource port, and it is answered here rather than handed up because it is not
            // an answer to anything the caller asked. The worker is blocked on this reply, so the
            // loop goes straight back to reading the frame that *is* the answer.
            if kind == frame::RESOURCE_REQUEST {
                // Counted over the worker's life, not per frame waited for, so neither another
                // exchange nor another frame of a stream starts the count again: past the bound a
                // request is still answered, with nothing, and the broker is not called (ADR 4088).
                self.requests_brokered = self.requests_brokered.saturating_add(1);
                let within = self.requests_brokered <= frame::MAX_RESOURCE_REQUESTS;
                self.answer_a_resource_request(length, within)?;
                continue;
            }
            // A notice is not an answer either, and the worker is not waiting for one: it is handed
            // on, or read past, and the loop goes back to reading.
            if kind == frame::NOTICE {
                self.take_a_notice(length)?;
                continue;
            }
            return Ok((kind, length));
        }
    }

    /// Reads what a confined worker asked for, and hands it the resource or nothing.
    ///
    /// Nothing is the answer wherever this host has no [`Broker`], the request is longer than a
    /// description can be, this worker has already sent [`frame::MAX_RESOURCE_REQUESTS`] requests
    /// in its life (`within` is false), or the broker declines — and
    /// none of those is an error, because a worker that is offered nothing draws the page without
    /// it.
    fn answer_a_resource_request(
        &mut self,
        length: usize,
        within: bool,
    ) -> Result<(), TransportError> {
        let mut request = Vec::new();
        // The length is the worker's claim and the worker is the untrusted side here, so it is
        // bounded before it is allocated from — the same rule `read_payload` follows.
        let provided = if !within
            || length > frame::MAX_RESOURCE_REQUEST
            || request.try_reserve_exact(length).is_err()
        {
            self.discard(length)?;
            None
        } else {
            request.resize(length, 0);
            self.read_exactly(&mut request)?;
            self.resources.as_ref().and_then(|broker| broker(&request))
        };

        let Some(provided) = provided else {
            return self.write_frame(frame::RESOURCE_ANSWER, &[], None);
        };
        let identity = u32::try_from(provided.identity.len()).unwrap_or(u32::MAX);
        if provided.content.is_empty() || provided.content.len() > frame::MAX_RESOURCE {
            return self.write_frame(frame::RESOURCE_ANSWER, &[], None);
        }
        let mut payload = identity.to_be_bytes().to_vec();
        payload.extend_from_slice(&provided.identity);
        payload.extend_from_slice(&provided.content);
        self.write_frame(frame::RESOURCE_ANSWER, &payload, None)
    }

    /// Reads a worker's notice, and hands it to the listener where there is one.
    ///
    /// A notice past [`frame::MAX_NOTICE`] is read past rather than allocated for, for
    /// `answer_a_resource_request`'s reason; nothing about it is an error, because a notice is
    /// something the worker said in passing and the exchange it arrived inside goes on.
    fn take_a_notice(&mut self, length: usize) -> Result<(), TransportError> {
        if length > frame::MAX_NOTICE {
            return self.discard(length);
        }
        let mut notice = vec![0u8; length];
        self.read_exactly(&mut notice)?;
        if let Some(listener) = self.notices.as_ref() {
            listener(&notice);
        }
        Ok(())
    }

    /// Reads a frame's payload, once its header has been recognised as a message.
    ///
    /// **The buffer grows as the bytes arrive, never to the length the header claims** (ADR 3931).
    /// The length is the worker's statement, up to [`frame::MAX_MESSAGE`], and a buffer sized and
    /// zero-filled to it before any byte arrived let a worker that wrote nine header bytes and
    /// sixteen more cost its host two gibibytes (review 2307, S02). So each step reserves and fills
    /// at most what has arrived so far, and at least `FIRST_STEP`, 64 KiB: what the host holds is at
    /// most twice what the worker sent, plus one step. The cost is one copy of the buffer at each
    /// doubling, a little under one more pass over a large frame than an exact reservation made.
    fn read_payload(&mut self, kind: u8, length: usize) -> Result<(u8, Vec<u8>), TransportError> {
        /// The first step, and the smallest: a frame shorter than this is read in one.
        const FIRST_STEP: usize = 64 * 1024;

        let mut payload = Vec::new();
        while payload.len() < length {
            let read = payload.len();
            let step = length.saturating_sub(read).min(read.max(FIRST_STEP));
            if payload.try_reserve(step).is_err() {
                // Read past it rather than giving up on the pipe: the worker has written these
                // bytes already, and leaving them there would make the next frame start in the
                // middle of this one. Refusing this way costs the answer and keeps the worker.
                self.discard(length.saturating_sub(read))?;
                return Err(TransportError::NoRoom { bytes: length });
            }
            payload.resize(read.saturating_add(step), 0);
            if let Some(unread) = payload.get_mut(read..) {
                self.read_exactly(unread)?;
            }
        }
        Ok((kind, payload))
    }

    /// Reads and throws away a stated number of bytes, in a buffer whose size is this side's.
    fn discard(&mut self, mut bytes: usize) -> Result<(), TransportError> {
        /// Enough to empty a pipe quickly and small enough to be nobody's memory problem.
        const SCRATCH: usize = 64 * 1024;

        let mut scratch = vec![0u8; SCRATCH.min(bytes.max(1))];
        while bytes > 0 {
            let take = bytes.min(scratch.len());
            let Some(slice) = scratch.get_mut(..take) else {
                break;
            };
            self.read_exactly(slice)?;
            bytes = bytes.saturating_sub(take);
        }
        Ok(())
    }

    /// Fills `buffer` from the worker.
    ///
    /// **There is no deadline here, and that is a decision rather than an omission.** What a
    /// confined worker is asked to do is bounded by the document *and* by what was asked, so a
    /// fixed number would refuse work the caller permits. What a host has instead is a
    /// [`Canceller`], which ends the worker from another thread — and ending it is what makes the
    /// read below return, because the pipe's other end closes with the process.
    fn read_exactly(&mut self, buffer: &mut [u8]) -> Result<(), TransportError> {
        match self.from_worker.read_exact(buffer) {
            Ok(()) => Ok(()),
            // The worker closed its output, which it only does on the way out — so its status is
            // worth waiting for rather than reporting the read.
            Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Err(self.died()),
            Err(error) => Err(self.explain(error)),
        }
    }

    /// Waits for a worker whose output has closed, and says how it ended.
    ///
    /// Blocking, for the reason `pdf_sandbox`'s own version gives: a status sampled the instant a
    /// pipe closes is usually not there yet, and a diagnosis that depends on scheduling is worse
    /// than none because it is believed.
    fn died(&mut self) -> TransportError {
        // The watch ends before the reap, and keeps what it found (`pdf_sandbox::watch`).
        if let Some(watch) = self.watch.as_mut() {
            watch.end();
        }
        let detail = self.canceller.reap();
        if self.canceller.is_cancelled() {
            return TransportError::Cancelled;
        }
        TransportError::WorkerDied {
            detail: self.why_stopped(detail),
        }
    }

    /// `detail`, with the watch's reason in front of it where the watch is what stopped the worker:
    /// a `SIGKILL` alone does not say that the ceiling was the reason.
    fn why_stopped(&self, detail: String) -> String {
        match self
            .watch
            .as_ref()
            .and_then(pdf_sandbox::watch::Watch::sentence)
        {
            Some(sentence) => format!("{sentence}; {detail}"),
            None => detail,
        }
    }

    /// Turns a pipe failure into the reason the worker is gone, when it is.
    ///
    /// **A closed input is waited on as a closed output is** ([`Self::died`]): `EPIPE`, or
    /// `ECONNRESET` where part of a message was left unread, is what a killed worker's socket says
    /// before its exit status is there to be read, and a status only sampled then answers that the
    /// connection failed and the worker lives. A host starts another worker for a death alone, so
    /// that answer cost its reader every unsaved edit (ADR 10114). The wait is short whatever the
    /// worker does, because it is killed before it is waited for.
    ///
    /// Any other failure is the connection's own, unless the worker is seen to have ended.
    fn explain(&mut self, error: std::io::Error) -> TransportError {
        let closed = matches!(
            error.kind(),
            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
        );
        if closed || self.canceller.ended().is_some() {
            return self.died();
        }
        if self.canceller.is_cancelled() {
            return TransportError::Cancelled;
        }
        TransportError::Connection(error)
    }
}

impl Drop for Host {
    /// Ends the worker.
    ///
    /// Killed rather than asked: the worker leaves when its input closes, which dropping the
    /// socket does — but a worker in the middle of the work would not notice for as long as that
    /// takes, and a host that has dropped its handle is not waiting for one.
    fn drop(&mut self) {
        // The watch first, so that it is not reading an identifier the reap below gives back to
        // the system (`pdf_sandbox::watch`).
        self.watch = None;
        self.canceller.kill();
        let _ = self.canceller.reap();
    }
}
