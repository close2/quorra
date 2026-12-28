//! The confined side's input: where frames come from, and what can arrive beside them.
//!
//! A worker's standard input is a socket when a [`crate::Host`] started it — one end of a pair the
//! host made — and a document open on disk arrives as its descriptor beside the frame's header,
//! sent with `SCM_RIGHTS` (ADR 0812). `read` cannot see ancillary data, so a frame is read with
//! `recvmsg`, and every descriptor that arrives is collected beside the bytes it came with. A test
//! hands over a slice, which carries none.

use std::io::Read as _;

/// A descriptor as the receiver holds it: the kernel's duplicate, owned.
#[cfg(unix)]
pub type ReceivedDescriptor = std::os::fd::OwnedFd;

/// A descriptor as the receiver holds it, on a platform that passes none: a type nothing can
/// construct, so that the receiving code reads the same on both and compiles on both.
#[cfg(not(unix))]
#[derive(Debug)]
pub struct ReceivedDescriptor(std::convert::Infallible);

/// Where a confined worker reads its frames.
pub trait Source {
    /// Fills `buffer` entirely, adding whatever descriptors arrived beside its bytes.
    ///
    /// # Errors
    ///
    /// [`std::io::ErrorKind::UnexpectedEof`] where the input ended first, as `read_exact` reports
    /// it; and the platform's own errors.
    fn fill(
        &mut self,
        buffer: &mut [u8],
        descriptors: &mut Vec<ReceivedDescriptor>,
    ) -> Result<(), std::io::Error>;

    /// Reads and throws away `bytes` bytes, closing any descriptor that arrives with them.
    ///
    /// The refusal path: a frame the budget will not admit has been written already, and a reader
    /// that left it in the socket would read the next frame out of the middle of this one. A
    /// descriptor beside a refused frame is nobody's and is closed here.
    ///
    /// # Errors
    ///
    /// As [`Source::fill`].
    fn skip(&mut self, mut bytes: usize) -> Result<(), std::io::Error> {
        /// Enough to empty a socket quickly and small enough to be nobody's memory problem.
        const SCRATCH: usize = 64 * 1024;

        let mut scratch = vec![0u8; SCRATCH.min(bytes.max(1))];
        let mut unclaimed = Vec::new();
        while bytes > 0 {
            let take = bytes.min(scratch.len());
            let Some(slice) = scratch.get_mut(..take) else {
                break;
            };
            self.fill(slice, &mut unclaimed)?;
            unclaimed.clear();
            bytes = bytes.saturating_sub(take);
        }
        Ok(())
    }
}

/// A slice as a source: what a test hands over. Nothing arrives beside it.
impl Source for &[u8] {
    fn fill(
        &mut self,
        buffer: &mut [u8],
        _descriptors: &mut Vec<ReceivedDescriptor>,
    ) -> Result<(), std::io::Error> {
        self.read_exact(buffer)
    }
}

/// The worker's standard input.
///
/// Read with `recvmsg` while it is a socket, so that a descriptor sent beside a frame's header
/// comes through with the header; and with `read` once it has turned out not to be one —
/// `recvmsg` on a pipe is `ENOTSOCK`, which is what a worker run by hand gets, and it is an answer
/// rather than a kill because `recvmsg` is on the allow-list.
#[derive(Debug)]
pub struct Link {
    /// The process's own standard input.
    stdin: std::io::Stdin,
    /// What the worker calls itself, for the one line it may have to print.
    ///
    /// `#[cfg(unix)]` for the same reason `not_a_socket` below carries it, and it is a
    /// cross-target lint rather than a style choice: the only line that reads this is the
    /// `MSG_CTRUNC` message in this file's `#[cfg(unix)] impl Source`, so on a target with no
    /// such `impl` the field is dead, and the workspace's lint levels are errors in CI. It
    /// failed the Windows job on `main` (`doc/verify.md`'s cross-target checks are what see
    /// it; `doc/todo/02` §2's own sequence cannot).
    #[cfg(unix)]
    program: &'static str,
    /// Whether `recvmsg` has been refused on this input, after which it is a plain reader.
    #[cfg(unix)]
    not_a_socket: bool,
    /// Whether this reader takes the frames held ahead first: the worker's own reader does, and
    /// the port's, which reads the answers those frames were written ahead of, does not (ADR
    /// 5486).
    reads_ahead: bool,
}

impl Link {
    /// This process's standard input, under the name the program answers to.
    #[must_use]
    pub fn stdin(program: &'static str) -> Self {
        // Nothing off Unix has a `Source` to print the name from, and the parameter stays in the
        // signature so that a caller does not have to know which target it is being built for.
        #[cfg(not(unix))]
        let _ = program;
        Self {
            stdin: std::io::stdin(),
            #[cfg(unix)]
            program,
            #[cfg(unix)]
            not_a_socket: false,
            reads_ahead: true,
        }
    }

    /// This process's standard input as the port reads it: straight from the socket, past the
    /// frames held ahead, which came before the answer it waits for (ADR 5486).
    fn answers(program: &'static str) -> Self {
        Self {
            reads_ahead: false,
            ..Self::stdin(program)
        }
    }
}

/// **The frames the host wrote ahead of an answer this process was waiting for** (ADR 5486).
///
/// A host may send several frames before it reads the answer to the first — a batch is one wait
/// instead of one per command (ADR 4301) — and the work of the first may ask the host something of
/// its own and wait for the answer on the same socket. That answer arrives behind the frames
/// already sent, so the port reads those frames whole, holds them here in order with whatever
/// descriptor came beside each, and the worker's own reader takes them before the socket's next
/// byte: the stream it reads is the stream the host wrote, with the answer lifted out of it.
mod ahead {
    use std::collections::VecDeque;
    use std::sync::{Mutex, PoisonError};

    use super::ReceivedDescriptor;

    /// The most bytes held ahead at once. A host writes ahead only frames whose answers are small
    /// (`viewer_confined::Confined::handle_all`), so this is a bound on a host with a defect, not
    /// on any batch a host sends; past it the port's exchange fails, by name.
    pub(super) const MOST: usize = 64 << 20;

    /// The frames held, oldest first, and their bytes in total.
    struct Held {
        frames: VecDeque<Frame>,
        bytes: usize,
    }

    /// One frame held whole: its header and payload, how much of them has been read back, and the
    /// descriptors that arrived beside it, handed over with its first byte.
    struct Frame {
        bytes: Vec<u8>,
        read: usize,
        descriptors: Vec<ReceivedDescriptor>,
    }

    static HELD: Mutex<Held> = Mutex::new(Held {
        frames: VecDeque::new(),
        bytes: 0,
    });

    fn held() -> std::sync::MutexGuard<'static, Held> {
        // A thread that panicked while holding this left whole frames or none: what it guards is
        // never half-written, so the guard is taken back rather than the process stopped.
        HELD.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds one whole frame behind those held already.
    ///
    /// # Errors
    ///
    /// [`std::io::ErrorKind::OutOfMemory`] where it would hold more than [`MOST`].
    pub(super) fn hold(
        bytes: Vec<u8>,
        descriptors: Vec<ReceivedDescriptor>,
    ) -> Result<(), std::io::Error> {
        let mut held = held();
        let total = held.bytes.saturating_add(bytes.len());
        if total > MOST {
            return Err(too_much(total));
        }
        held.bytes = total;
        held.frames.push_back(Frame {
            bytes,
            read: 0,
            descriptors,
        });
        Ok(())
    }

    /// The error for a host that wrote `bytes` ahead of an answer, more than this process holds.
    pub(super) fn too_much(bytes: usize) -> std::io::Error {
        std::io::Error::new(
            std::io::ErrorKind::OutOfMemory,
            format!(
                "the host wrote {bytes} bytes ahead of the answer this process waits for, more \
                 than the {MOST} it holds"
            ),
        )
    }

    /// Fills as much of `buffer` as the held frames cover, oldest first, and answers how much.
    pub(super) fn take(buffer: &mut [u8], descriptors: &mut Vec<ReceivedDescriptor>) -> usize {
        let mut held = held();
        let mut filled = 0usize;
        while let Some(frame) = held.frames.front_mut() {
            let (Some(room), Some(rest)) =
                (buffer.get_mut(filled..), frame.bytes.get(frame.read..))
            else {
                break;
            };
            if room.is_empty() {
                break;
            }
            if frame.read == 0 {
                descriptors.append(&mut frame.descriptors);
            }
            let count = room.len().min(rest.len());
            if let (Some(to), Some(from)) = (room.get_mut(..count), rest.get(..count)) {
                to.copy_from_slice(from);
            }
            frame.read = frame.read.saturating_add(count);
            filled = filled.saturating_add(count);
            if frame.read >= frame.bytes.len() {
                let length = frame.bytes.len();
                held.frames.pop_front();
                held.bytes = held.bytes.saturating_sub(length);
            }
        }
        filled
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// **Held frames come back as the bytes they were, in the order they were held**, split
        /// across reads however the reader asks for them: a header, then its payload, then the
        /// next frame's header; and a frame that would take what is held past [`MOST`] is refused
        /// with nothing held. One test, because the frames held are the process's own.
        #[test]
        fn held_frames_read_back_in_order_across_any_split() {
            let error = hold(vec![0; MOST.saturating_add(1)], Vec::new()).expect_err("past it");
            assert_eq!(error.kind(), std::io::ErrorKind::OutOfMemory);
            hold(b"one-frame".to_vec(), Vec::new()).expect("within the bound");
            hold(b"two".to_vec(), Vec::new()).expect("within the bound");
            let mut descriptors = Vec::new();
            let mut header = [0u8; 4];
            assert_eq!(take(&mut header, &mut descriptors), 4);
            assert_eq!(&header, b"one-");
            let mut rest = [0u8; 8];
            assert_eq!(take(&mut rest, &mut descriptors), 8);
            assert_eq!(&rest, b"frametwo");
            assert_eq!(take(&mut rest, &mut descriptors), 0, "nothing is held now");
            assert!(descriptors.is_empty());
        }
    }
}

#[cfg(unix)]
impl Source for Link {
    fn fill(
        &mut self,
        buffer: &mut [u8],
        descriptors: &mut Vec<ReceivedDescriptor>,
    ) -> Result<(), std::io::Error> {
        use std::os::fd::AsFd as _;

        use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags};

        let mut filled = if self.reads_ahead {
            ahead::take(buffer, descriptors)
        } else {
            0
        };
        if self.not_a_socket {
            return self
                .stdin
                .lock()
                .read_exact(buffer.get_mut(filled..).unwrap_or_default());
        }
        // Room for one descriptor per call, which is what a frame carries: a host sends the
        // document's descriptor beside the header and nothing beside the payload.
        let mut space = [std::mem::MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
        while filled < buffer.len() {
            let Some(rest) = buffer.get_mut(filled..) else {
                break;
            };
            let mut ancillary = RecvAncillaryBuffer::new(&mut space);
            let received = match rustix::net::recvmsg(
                self.stdin.as_fd(),
                &mut [std::io::IoSliceMut::new(rest)],
                &mut ancillary,
                RecvFlags::empty(),
            ) {
                Ok(received) => received,
                Err(rustix::io::Errno::NOTSOCK) => {
                    self.not_a_socket = true;
                    return self.stdin.lock().read_exact(rest);
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(errno) => return Err(errno.into()),
            };
            for message in ancillary.drain() {
                if let RecvAncillaryMessage::ScmRights(arrived) = message {
                    descriptors.extend(arrived);
                }
            }
            // `MSG_CTRUNC` is the kernel saying it had a descriptor for this process and no slot
            // to put it in — `RLIMIT_NOFILE` is eight here — so it closed it. Nothing is read as
            // though it had arrived; the frame goes on to be decoded without it, and the decoder
            // refuses a document that needed one, by name.
            if received.flags.contains(ReturnFlags::CTRUNC) {
                eprintln!(
                    "{}: a descriptor sent with a frame was dropped by the kernel because this \
                     process has no free descriptor slot",
                    self.program
                );
            }
            if received.bytes == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            filled = filled.saturating_add(received.bytes);
        }
        Ok(())
    }
}

#[cfg(not(unix))]
impl Source for Link {
    fn fill(
        &mut self,
        buffer: &mut [u8],
        descriptors: &mut Vec<ReceivedDescriptor>,
    ) -> Result<(), std::io::Error> {
        // The frames held ahead first, as on Unix (ADR 5486): the port's exchange holds them on
        // Windows too, since the resource port runs there (ADR 5389).
        let filled = if self.reads_ahead {
            ahead::take(buffer, descriptors)
        } else {
            0
        };
        self.stdin
            .lock()
            .read_exact(buffer.get_mut(filled..).unwrap_or_default())
    }
}

/// A confined worker's side of the resource port: how it asks its host for a file it cannot open.
///
/// One request out, one answer back, on the socket and the pipe the worker already speaks — see
/// [`crate::frame::RESOURCE_REQUEST`] for why that pair is the transport's own rather than either
/// protocol's, and [`crate::frame::RESOURCE_ANSWER`] for why the resource crosses as bytes.
///
/// # Why it does not use the worker's own reader or `std::io::stdout`
///
/// Both workers in this tree hold a [`std::io::StdoutLock`] for the whole of their serve loop and
/// are *inside* an answer when a font is wanted, so a second `stdout().lock()` from the rasterising
/// thread would wait for a lock the answering thread does not release until the answer is written.
/// The request is therefore written with `write` on the descriptor itself, which takes no lock of
/// the standard library's, and serialised by `resources::ASKING` instead — a request is a whole exchange
/// and two of them may not interleave on one socket. On Windows the descriptor is standard
/// output's handle, duplicated when the port is armed, and the socket is the pipe the starter made
/// (ADR 5389).
#[cfg(any(unix, windows))]
mod resources {
    use std::sync::{Condvar, Mutex, MutexGuard};

    use super::{Link, ReceivedDescriptor, Source as _, ahead};
    use crate::frame;

    /// Reads the header of the frame that answers this process, and answers its kind and length:
    /// the first frame of a kind `answers` admits. **Every whole frame before it is held for the
    /// worker's own reader** (ADR 5486) — the host wrote it ahead, it is the host's next command,
    /// and read here as an answer it would put the conversation out of step for good.
    ///
    /// The answer's descriptors are added to `descriptors`; a held frame keeps its own.
    fn answer_header(
        link: &mut Link,
        answers: impl Fn(u8) -> bool,
        descriptors: &mut Vec<ReceivedDescriptor>,
    ) -> std::io::Result<(u8, usize)> {
        loop {
            let mut header = [0u8; frame::HEADER_LEN];
            let mut arrived = Vec::new();
            link.fill(&mut header, &mut arrived)?;
            let (kind, length) = frame::parse_header(header).ok_or_else(|| {
                std::io::Error::other(
                    "the host sent a frame whose length this build does not define",
                )
            })?;
            if answers(kind) {
                descriptors.append(&mut arrived);
                return Ok((kind, length));
            }
            let total = frame::HEADER_LEN.saturating_add(length);
            let mut whole = Vec::new();
            if total > ahead::MOST || whole.try_reserve_exact(total).is_err() {
                return Err(ahead::too_much(total));
            }
            whole.extend_from_slice(&header);
            whole.resize(total, 0);
            link.fill(
                whole.get_mut(frame::HEADER_LEN..).unwrap_or_default(),
                &mut arrived,
            )?;
            ahead::hold(whole, arrived)?;
        }
    }

    /// The link a resource request is asked over, once a worker has armed one, and whether the
    /// host is waiting on an answer.
    ///
    /// The link is `None` until [`requests_go_to_the_host`] is called, which is what makes this
    /// port something a worker opts into rather than something the transport does behind it.
    static ASKING: Mutex<Port> = Mutex::new(Port {
        link: None,
        out: None,
        exchange: Exchange::Unmarked,
        at_the_gate: 0,
    });

    /// Wakes a thread waiting for an exchange to open, and an exchange waiting to close until the
    /// threads that were waiting for it have asked.
    static GATE: Condvar = Condvar::new();

    /// What [`ASKING`] guards.
    struct Port {
        /// The link, once armed.
        link: Option<Link>,
        /// Where its frames are written, armed with it.
        out: Option<Out>,
        /// Whether the host is waiting on this process.
        exchange: Exchange,
        /// How many threads are waiting for an exchange to open.
        at_the_gate: usize,
    }

    /// Whether the host is waiting on an answer from this process.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Exchange {
        /// This process does not mark its exchanges ([`while_the_host_waits`] was never called):
        /// every request it writes is one its host is waiting for, because every thread that
        /// asks runs inside an answer.
        Unmarked,
        /// The host has sent a frame and waits for its answer, so a request is read and answered.
        Open,
        /// The host waits on nothing: a request written now would reach a host that reads
        /// nothing, and its answer would race the next frame for the socket.
        Closed,
    }

    /// [`ASKING`], once the host is waiting on this process.
    ///
    /// **A thread that asks while the host waits on nothing waits for the next exchange** (review
    /// 2466 B01, ADR 4300). A worker that marks its exchanges ([`while_the_host_waits`]) can run
    /// threads past the end of one — a page read ahead while the host rests — and such a thread
    /// that wanted a face would otherwise write a request no host reads, then read the socket
    /// beside the thread that serves the next frame. Waiting puts the question inside the next
    /// exchange, where the host answers it as it answers every other, and the face is not
    /// answered *nothing* in the meantime: a font loaded without it would be kept in the
    /// document's caches and shown by the turn onto its page.
    fn held() -> Option<MutexGuard<'static, Port>> {
        let mut held = ASKING.lock().ok()?;
        if held.exchange == Exchange::Closed {
            held.at_the_gate = held.at_the_gate.saturating_add(1);
            held = GATE
                .wait_while(held, |port| port.exchange == Exchange::Closed)
                .ok()?;
            held.at_the_gate = held.at_the_gate.saturating_sub(1);
            // The exchange that let this thread through may be waiting to close until it has.
            GATE.notify_all();
        }
        Some(held)
    }

    /// Runs `answer` — the work of one frame, from its reading to the write of its answer — as
    /// an exchange the host is waiting on: a resource request from any thread of this process is
    /// asked only while one is open (ADR 4300).
    ///
    /// The exchange closes only once every thread that was waiting for it has asked, and once no
    /// request is in flight — a request holds the port's lock for the whole of its own exchange — so
    /// the answer `answer` returns is written after every request the host is to read before it.
    /// Calling this at all is what makes a process's exchanges marked; a worker that never does
    /// asks whenever it asks, as before.
    pub fn while_the_host_waits<T>(answer: impl FnOnce() -> T) -> T {
        if let Ok(mut held) = ASKING.lock() {
            held.exchange = Exchange::Open;
            GATE.notify_all();
        }
        let answered = answer();
        if let Ok(held) = ASKING.lock()
            && let Ok(mut held) = GATE.wait_while(held, |port| port.at_the_gate > 0)
        {
            held.exchange = Exchange::Closed;
        }
        answered
    }

    /// How many threads of this process are waiting for the next exchange to open now.
    ///
    /// The gate's own state, read under its lock: what a test waits on to know that a thread has
    /// reached the gate, rather than a sleep it hopes was long enough (review 2488's X01, ADR 4387).
    #[must_use]
    pub fn waiting_for_an_exchange() -> usize {
        ASKING.lock().map_or(0, |held| held.at_the_gate)
    }

    /// Arms this process to ask its host for resources it cannot open itself.
    ///
    /// Called before the confinement, in the paragraph that already states what the process
    /// cannot reach. Arming twice keeps the first arming.
    pub fn requests_go_to_the_host(program: &'static str) {
        if let Ok(mut held) = ASKING.lock()
            && held.link.is_none()
            && let Some(out) = Out::arm()
        {
            held.link = Some(Link::answers(program));
            held.out = Some(out);
        }
    }

    /// Asks the host for a resource, and answers with what identifies it and its bytes.
    ///
    /// `None` where nothing is armed, where the host offered nothing, or where the answer was not
    /// one — each of which a caller reads the same way: this resource is not available, carry on
    /// without it. **Nothing here can fail in a way that stops the work**, which is the floor
    /// `doc/todo/59` states: a worker whose host provides nothing still renders.
    ///
    /// The signature is bytes in, bytes out, because this crate has no opinion about what a
    /// resource is. `pdf_font::provider` writes the description and reads the identity.
    #[must_use]
    pub fn ask_the_host(request: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        let mut held = held()?;
        let Port { link, out, .. } = &mut *held;
        let (link, out) = (link.as_mut()?, out.as_mut()?);
        if request.len() > frame::MAX_RESOURCE_REQUEST {
            return None;
        }

        // `write` on the descriptor rather than through `std::io::Stdout`: see the module's own
        // comment. `write` is on the confinement's allow-list and so is the `recvmsg` the answer
        // arrives by — **the port adds no system call at all**, which is what makes it a port and
        // not a permission.
        out.write_all(&frame::header(frame::RESOURCE_REQUEST, request.len()))
            .ok()?;
        out.write_all(request).ok()?;

        let mut descriptors = Vec::new();
        let (_, length) = answer_header(
            link,
            |kind| kind == frame::RESOURCE_ANSWER,
            &mut descriptors,
        )
        .ok()?;
        // The host is the *privileged* side here, so its length is not a claim in the sense the
        // worker's is — but it is still a number this process would allocate from, and a bound
        // that exists at both ends is the one that survives a host with a defect.
        if length > frame::MAX_RESOURCE {
            return None;
        }
        // Nothing offered: an empty answer, which is what a host with no broker gives and what
        // this whole layer defaults to.
        if length == 0 {
            return None;
        }
        let mut payload = Vec::new();
        payload.try_reserve_exact(length).ok()?;
        payload.resize(length, 0);
        link.fill(&mut payload, &mut descriptors).ok()?;

        // A resource answer carries no descriptor, and one that arrived would be a host with a
        // defect — but **dropping it here would kill this process**, because `OwnedFd::drop` asks
        // `fcntl(F_GETFD)` first and `fcntl` is off the allow-list (trap 32, ADR 0880). Leaking a
        // descriptor a host should never have sent is the lesser of the two, and it is bounded by
        // `RLIMIT_NOFILE` refusing the next one rather than by anything this process does. Off
        // Unix nothing can arrive, and the vector is empty by construction.
        #[cfg(unix)]
        for arrived in descriptors.drain(..) {
            std::mem::forget(arrived);
        }

        let named = usize::try_from(u32::from_be_bytes(payload.get(..4)?.try_into().ok()?)).ok()?;
        let identity = payload.get(4..4usize.checked_add(named)?)?.to_vec();
        let content = payload.get(4usize.checked_add(named)?..)?.to_vec();
        if content.is_empty() {
            return None;
        }
        Some((identity, content))
    }

    /// Sends one frame to the host, under the lock every other message of this process takes.
    ///
    /// **For a worker that leads the conversation** — one that runs a program and asks its host
    /// for the world as it goes (ADR 2140) — rather than one that answers questions. Its frames
    /// and a font request from a drawing thread go out on one socket, so they take one lock:
    /// `ASKING`, which [`ask_the_host`] holds for the whole of its exchange. Nothing is armed
    /// until [`requests_go_to_the_host`] was called, and then this refuses rather than writing a
    /// frame no lock serialises.
    ///
    /// # Errors
    ///
    /// Where nothing is armed, or the write failed.
    pub fn send_to_the_host(kind: u8, payload: &[u8]) -> std::io::Result<()> {
        let mut held =
            held().ok_or_else(|| std::io::Error::other("the link to the host was poisoned"))?;
        let Port {
            link: Some(_),
            out: Some(out),
            ..
        } = &mut *held
        else {
            return Err(std::io::Error::other(
                "this process has not armed its link to the host",
            ));
        };
        out.write_all(&frame::header(kind, payload.len()))?;
        out.write_all(payload)?;
        Ok(())
    }

    /// Sends one frame and reads the host's answer whole, with any descriptor that came beside
    /// it, under the same lock as [`send_to_the_host`].
    ///
    /// `most` is the largest answer this process will hold, in bytes; a longer one is read past
    /// and refused by name, so the next frame still begins where the host thinks it does.
    ///
    /// # Errors
    ///
    /// Where nothing is armed, the socket failed, or the answer was longer than `most`.
    pub fn exchange_with_the_host(
        kind: u8,
        payload: &[u8],
        most: usize,
    ) -> std::io::Result<(u8, Vec<u8>, Vec<ReceivedDescriptor>)> {
        exchange(kind, payload, most, |_| true)
    }

    /// [`exchange_with_the_host`] for a worker whose host may write its next frames before it
    /// reads this request: the answer is the first frame of a kind in `answered_by`, and every
    /// frame of another kind before it is held for the worker's own reader (ADR 5486).
    ///
    /// # Errors
    ///
    /// As [`exchange_with_the_host`]; and where the frames written ahead pass what this process
    /// holds.
    pub fn exchange_with_the_host_holding(
        kind: u8,
        payload: &[u8],
        most: usize,
        answered_by: &[u8],
    ) -> std::io::Result<(u8, Vec<u8>, Vec<ReceivedDescriptor>)> {
        exchange(kind, payload, most, |answer| answered_by.contains(&answer))
    }

    /// One frame out and its answer whole, the answer being the first frame `answers` admits.
    fn exchange(
        kind: u8,
        payload: &[u8],
        most: usize,
        answers: impl Fn(u8) -> bool,
    ) -> std::io::Result<(u8, Vec<u8>, Vec<ReceivedDescriptor>)> {
        let mut held =
            held().ok_or_else(|| std::io::Error::other("the link to the host was poisoned"))?;
        let Port {
            link: Some(link),
            out: Some(out),
            ..
        } = &mut *held
        else {
            return Err(std::io::Error::other(
                "this process has not armed its link to the host",
            ));
        };
        out.write_all(&frame::header(kind, payload.len()))?;
        out.write_all(payload)?;

        let mut descriptors = Vec::new();
        let (answer, length) = answer_header(link, answers, &mut descriptors)?;
        let mut bytes = Vec::new();
        if length > most || bytes.try_reserve_exact(length).is_err() {
            link.skip(length)?;
            return Err(std::io::Error::new(
                std::io::ErrorKind::OutOfMemory,
                format!("the host answered with {length} bytes, more than this process will hold"),
            ));
        }
        bytes.resize(length, 0);
        link.fill(&mut bytes, &mut descriptors)?;
        Ok((answer, bytes, descriptors))
    }

    /// Tells the host something it does not answer ([`frame::NOTICE`]), and answers whether the
    /// notice was written.
    ///
    /// **Over the port [`ask_the_host`] armed, and under its lock**, so that a notice never lands
    /// inside a request's bytes; written with `write` on the descriptor for the same reason, so it
    /// adds no system call to the allow-list. Nothing is read back, which is the difference from a
    /// request: the work that sent it goes on at once. `false` where nothing is armed, where the
    /// notice is longer than a host will read, or where the write failed — and a caller treats all
    /// three the same way, as a figure nobody saw.
    #[must_use]
    pub fn tell_the_host(notice: &[u8]) -> bool {
        held().is_some_and(|mut held| write_notice(&mut held, notice))
    }

    /// [`tell_the_host`] where the host is waiting on this process, and `false` at once where it is
    /// not: for a figure of work that goes on between two exchanges, which is not to stop for the next
    /// one to tell it (ADR 10620).
    #[must_use]
    pub fn tell_a_waiting_host(notice: &[u8]) -> bool {
        ASKING.lock().is_ok_and(|mut held| {
            held.exchange != Exchange::Closed && write_notice(&mut held, notice)
        })
    }

    /// Writes one notice, and answers whether it was written.
    fn write_notice(port: &mut Port, notice: &[u8]) -> bool {
        let Port {
            link: Some(_),
            out: Some(out),
            ..
        } = port
        else {
            return false;
        };
        notice.len() <= frame::MAX_NOTICE
            && out
                .write_all(&frame::header(frame::NOTICE, notice.len()))
                .is_ok()
            && out.write_all(notice).is_ok()
    }

    /// Where this process's frames to its host are written: standard output, without the
    /// standard library's lock on it (the module's comment says why).
    #[cfg(unix)]
    struct Out;

    #[cfg(unix)]
    impl Out {
        /// Standard output is the descriptor itself, so there is nothing to make.
        #[expect(
            clippy::unnecessary_wraps,
            reason = "Windows' arming can fail, and both are one signature"
        )]
        fn arm() -> Option<Self> {
            Some(Self)
        }

        /// Writes a whole buffer with `write` on the descriptor, retrying a short write: `write` is
        /// on every confinement's allow-list, so the port adds no system call.
        #[expect(
            clippy::unused_self,
            reason = "Windows' writes through the handle it holds, and both are one signature"
        )]
        fn write_all(&mut self, mut bytes: &[u8]) -> std::io::Result<()> {
            use std::os::fd::AsFd as _;
            let stdout = std::io::stdout();
            while !bytes.is_empty() {
                match rustix::io::write(stdout.as_fd(), bytes) {
                    Ok(0) => return Err(rustix::io::Errno::IO.into()),
                    Ok(written) => bytes = bytes.get(written..).unwrap_or_default(),
                    Err(rustix::io::Errno::INTR) => {}
                    Err(errno) => return Err(errno.into()),
                }
            }
            Ok(())
        }
    }

    /// Standard output's handle, duplicated into a file of its own: a `File`'s write is
    /// `WriteFile` on the handle and takes none of the standard library's locks (ADR 5389).
    #[cfg(windows)]
    struct Out(std::fs::File);

    #[cfg(windows)]
    impl Out {
        /// `None` where standard output's handle cannot be duplicated, which leaves the port
        /// unarmed and says so to the first frame sent.
        fn arm() -> Option<Self> {
            use std::os::windows::io::AsHandle as _;
            let handle = std::io::stdout().as_handle().try_clone_to_owned().ok()?;
            Some(Self(std::fs::File::from(handle)))
        }

        fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
            std::io::Write::write_all(&mut self.0, bytes)
        }
    }
}

/// The port where there is no channel to ask over: armed by nobody, offering nothing.
///
/// The two functions exist so that a worker's confinement paragraph reads the same everywhere and
/// compiles everywhere; what they answer is the default this whole layer has — nothing.
#[cfg(not(any(unix, windows)))]
mod resources {
    /// Arms nothing, because there is nothing to arm.
    pub fn requests_go_to_the_host(_program: &'static str) {}

    /// Offers nothing, always.
    #[must_use]
    pub fn ask_the_host(_request: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        None
    }

    /// Tells nobody, always.
    #[must_use]
    pub fn tell_the_host(_notice: &[u8]) -> bool {
        false
    }

    /// Tells nobody, always.
    #[must_use]
    pub fn tell_a_waiting_host(_notice: &[u8]) -> bool {
        false
    }

    /// Nothing waits for an exchange where no exchange is ever closed.
    #[must_use]
    pub fn waiting_for_an_exchange() -> usize {
        0
    }

    /// Runs `answer`: with no link there is no request to keep inside an exchange.
    pub fn while_the_host_waits<T>(answer: impl FnOnce() -> T) -> T {
        answer()
    }

    /// Off Unix there is no link to the host to send on.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn send_to_the_host(_kind: u8, _payload: &[u8]) -> std::io::Result<()> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }

    /// Off Unix there is no link to the host to ask on.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn exchange_with_the_host(
        _kind: u8,
        _payload: &[u8],
        _most: usize,
    ) -> std::io::Result<(u8, Vec<u8>, Vec<super::ReceivedDescriptor>)> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }

    /// Off Unix there is no link to the host to ask on.
    ///
    /// # Errors
    ///
    /// Always.
    pub fn exchange_with_the_host_holding(
        _kind: u8,
        _payload: &[u8],
        _most: usize,
        _answered_by: &[u8],
    ) -> std::io::Result<(u8, Vec<u8>, Vec<super::ReceivedDescriptor>)> {
        Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
    }
}

pub use resources::{
    ask_the_host, exchange_with_the_host, exchange_with_the_host_holding, requests_go_to_the_host,
    send_to_the_host, tell_a_waiting_host, tell_the_host, waiting_for_an_exchange,
    while_the_host_waits,
};
