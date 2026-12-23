//! The connection a job goes to a printer over: TCP whose writes are waited for a moment at a time,
//! so that a printer that has stopped reading can be given up, by the person or by a limit.
//!
//! `ureq`'s own connection hands a write to the system and is back when the last byte is taken, or
//! when the limit of the whole upload has passed. A printer that is out of paper takes nothing for
//! as long as nobody fills it, and a stop pressed meanwhile would wait with it (ADR 9868).

use std::fmt;
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ureq::Error;
use ureq::unversioned::transport::{
    Buffers, ConnectProxyConnector, ConnectionDetails, Connector, Either, LazyBuffers, NextTimeout,
    RustlsConnector, Transport,
};

/// What ends a request while it is being sent, and how far it came: shared by the exchange, which
/// reads the request's bytes, and the connection, which sends them.
#[derive(Debug)]
pub(super) struct Watch {
    /// Raised where the request is no longer wanted.
    recalled: Arc<AtomicBool>,
    /// How long the printer may take nothing.
    stall: Duration,
    /// Whether the end of the request's bytes has been read.
    read_out: AtomicBool,
    /// Whether an answer is being waited for, so that the printer has the whole request.
    answering: AtomicBool,
    /// Whether the request was given up with bytes of it unsent.
    cut: AtomicBool,
}

impl Watch {
    /// A request not begun, given up once `recalled` is raised or nothing is taken for `stall`.
    pub(super) fn new(recalled: Arc<AtomicBool>, stall: Duration) -> Self {
        Self {
            recalled,
            stall,
            read_out: AtomicBool::new(false),
            answering: AtomicBool::new(false),
            cut: AtomicBool::new(false),
        }
    }

    /// The end of the request's bytes has been read.
    pub(super) fn read_out(&self) {
        self.read_out.store(true, Ordering::Relaxed);
    }

    /// Whether the printer may have the whole request.
    pub(super) fn may_be_whole(&self) -> bool {
        self.read_out.load(Ordering::Relaxed) && !self.cut.load(Ordering::Relaxed)
    }
}

/// The connections of one exchange: through the environment's proxy where it names one, then TCP
/// under `watch`, then TLS for an `ipps` printer.
pub(super) fn connector(watch: Arc<Watch>) -> impl Connector {
    ().chain(ConnectProxyConnector::default())
        .chain(WatchedConnector(watch))
        .chain(RustlsConnector::default())
}

/// Opens a [`WatchedTcp`].
#[derive(Debug)]
struct WatchedConnector(Arc<Watch>);

impl<In: Transport> Connector<In> for WatchedConnector {
    type Out = Either<In, WatchedTcp>;

    fn connect(
        &self,
        details: &ConnectionDetails,
        chained: Option<In>,
    ) -> Result<Option<Self::Out>, Error> {
        // A proxy's tunnel, whose own connection was opened here.
        if let Some(tunnel) = chained {
            return Ok(Some(Either::A(tunnel)));
        }
        let stream = connected(details)?;
        stream.set_nodelay(details.config.no_delay())?;
        Ok(Some(Either::B(WatchedTcp {
            stream,
            buffers: LazyBuffers::new(
                details.config.input_buffer_size(),
                details.config.output_buffer_size(),
            ),
            watch: Arc::clone(&self.0),
        })))
    }
}

/// The first of the printer's addresses that answers. Each address has an equal part of the time
/// that is left, so one that does not answer leaves some for the next.
fn connected(details: &ConnectionDetails) -> Result<TcpStream, Error> {
    let started = Instant::now();
    let limit = details.timeout.not_zero().map(|limit| *limit);
    let mut last = None;
    for (at, address) in details.addrs.iter().enumerate() {
        let tried = match limit {
            None => TcpStream::connect(address),
            Some(limit) => {
                let after = u32::try_from(details.addrs.len().saturating_sub(at))
                    .unwrap_or(u32::MAX)
                    .max(1);
                let left = limit.saturating_sub(started.elapsed()).checked_div(after);
                // `connect_timeout` refuses a limit of nothing.
                let left = left.unwrap_or_default().max(Duration::from_millis(1));
                TcpStream::connect_timeout(address, left)
            }
        };
        match tried {
            Ok(stream) => return Ok(stream),
            Err(error) => last = Some(error),
        }
    }
    Err(last.map_or(Error::HostNotFound, Error::Io))
}

/// A TCP connection to a printer.
struct WatchedTcp {
    /// The socket, blocking except while something is sent.
    stream: TcpStream,
    /// What is about to be sent, and what has arrived.
    buffers: LazyBuffers,
    /// What ends the sending.
    watch: Arc<Watch>,
}

impl fmt::Debug for WatchedTcp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WatchedTcp")
            .field("stream", &self.stream)
            .finish_non_exhaustive()
    }
}

impl Transport for WatchedTcp {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
        let Some(bytes) = self.buffers.output().get(..amount) else {
            return Err(Error::Io(io::ErrorKind::InvalidInput.into()));
        };
        self.stream.set_nonblocking(true)?;
        let sent = send(&mut self.stream, bytes, timeout, &self.watch, &Machine);
        self.stream.set_nonblocking(false)?;
        sent
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
        if self.watch.read_out.load(Ordering::Relaxed) {
            self.watch.answering.store(true, Ordering::Relaxed);
        }
        self.stream
            .set_read_timeout(timeout.not_zero().map(|limit| *limit))?;
        let read = loop {
            match self.stream.read(self.buffers.input_append_buf()) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                // Unix says of a passed limit that the read would block, Windows that it timed out.
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Err(Error::Timeout(timeout.reason));
                }
                read => break read?,
            }
        };
        self.buffers.input_appended(read);
        Ok(read > 0)
    }

    fn is_open(&mut self) -> bool {
        // An exchange has a connection of its own, so none is ever taken up again.
        false
    }
}

/// What the sending measures its waits by; a test has one of its own, so that no test of a limit
/// depends on how busy the machine is.
trait Clock {
    /// This moment.
    fn now(&self) -> Instant;
    /// Lets `wait` pass.
    fn pause(&self, wait: Duration);
}

/// The machine's own clock.
struct Machine;

impl Clock for Machine {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn pause(&self, wait: Duration) {
        std::thread::sleep(wait);
    }
}

/// The first wait for a printer that takes nothing just now, doubled up to [`LONGEST`]: short
/// enough that a printer reading as fast as the network brings it is not held up.
const SHORTEST: Duration = Duration::from_millis(1);

/// The longest wait before a stalled printer is tried again and a stop is looked for: a twentieth
/// of a second is at once to the person who pressed it.
const LONGEST: Duration = Duration::from_millis(50);

/// Writes `bytes` to `wire`, which answers [`io::ErrorKind::WouldBlock`] where it can take none
/// now, and gives up where the request is recalled, the printer has taken nothing for
/// [`Watch::stall`], or `limit` has passed.
///
/// Not a write with a time limit of the system's: on Windows a socket is not to be used after one
/// has passed, and it does not say how much of the write was taken.
fn send(
    wire: &mut impl Write,
    bytes: &[u8],
    limit: NextTimeout,
    watch: &Watch,
    clock: &impl Clock,
) -> Result<(), Error> {
    // What goes out while an answer is read is the connection's own, TLS's; the request is whole,
    // and taking it back is the printer's to do.
    let sending = !watch.answering.load(Ordering::Relaxed);
    let sent = send_all(wire, bytes, limit, watch, sending, clock);
    if sending && sent.is_err() {
        watch.cut.store(true, Ordering::Relaxed);
    }
    sent
}

/// [`send`], without its note of a request that was cut. `recallable` says whether a recall ends
/// it.
fn send_all(
    wire: &mut impl Write,
    bytes: &[u8],
    limit: NextTimeout,
    watch: &Watch,
    recallable: bool,
    clock: &impl Clock,
) -> Result<(), Error> {
    let began = clock.now();
    let mut moved = began;
    let mut wait = SHORTEST;
    let mut rest = bytes;
    while !rest.is_empty() {
        if recallable && watch.recalled.load(Ordering::Relaxed) {
            return Err(Error::Io(io::Error::other(
                "the job was stopped as it was sent",
            )));
        }
        match wire.write(rest) {
            Ok(0) => return Err(Error::Io(io::ErrorKind::WriteZero.into())),
            Ok(taken) => {
                rest = rest.get(taken..).unwrap_or_default();
                moved = clock.now();
                wait = SHORTEST;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                let now = clock.now();
                if now.saturating_duration_since(moved) >= watch.stall {
                    return Err(Error::Io(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!(
                            "the printer has taken nothing for {} seconds",
                            watch.stall.as_secs()
                        ),
                    )));
                }
                if now.saturating_duration_since(began) >= *limit.after {
                    return Err(Error::Timeout(limit.reason));
                }
                clock.pause(wait);
                wait = wait.saturating_mul(2).min(LONGEST);
            }
            Err(error) => return Err(Error::Io(error)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
