//! The confined side of the boundary.
//!
//! The whole of the worker's life: confine itself, build its pool, say so, then answer decode
//! requests until its input closes. It opens nothing, connects to nothing, and forks nothing —
//! after [`crate::lockdown::apply`] it could not do any of those if it tried, which is the
//! point.
//!
//! # Order matters here more than anywhere else in this crate
//!
//! Lockdown comes first, before a single byte of a request is read. A worker that read its
//! first image and *then* confined itself would have handled untrusted input unconfined —
//! which is the entire failure this crate exists to prevent, and it would look exactly like
//! working code.

use std::io::Write as _;

use crate::{Decoded, decode, protocol};

/// Runs the worker to completion.
///
/// Reads requests from standard input and writes responses to standard output, which are
/// the pipes the parent connected. Returns when the parent closes its end.
///
/// # Errors
///
/// Returns an error if the process could not be confined, or if a pipe failed. A confinement
/// failure returns *before* the greeting, so the parent sees a worker that never identified
/// itself rather than one it can trust.
pub fn serve() -> Result<(), std::io::Error> {
    // The arguments are read before lockdown, as everything the parent says at start is: the
    // budget sizes the ceiling the lockdown installs (ADR 1333), and the count sizes the pool.
    let arguments = Arguments::read(std::env::args().skip(1))?;
    let confinement = match arguments.whole {
        Some(samples) => {
            crate::lockdown::apply_for_decoder_within(decode::address_space_for(samples))
        }
        None => crate::lockdown::apply(),
    }
    .map_err(std::io::Error::other)?;
    // After the confinement, so that every thread of the pool is inside its Landlock domain as well
    // as its filter (`lockdown_linux.rs`), and of the size the parent passed: asking the machine
    // would read files the confinement refuses. Unnamed, because naming a thread is `prctl`, which
    // the filter does not admit (ADR 4303).
    rayon::ThreadPoolBuilder::new()
        .num_threads(arguments.threads)
        .build_global()
        .map_err(std::io::Error::other)?;
    let admitted = arguments.whole.unwrap_or(decode::MAX_SAMPLES);

    let stdout = std::io::stdout();
    let mut output = stdout.lock();

    output.write_all(&protocol::encode_handshake(confinement))?;
    output.flush()?;

    #[cfg(target_os = "linux")]
    let mut input = received::Received::default();
    // The mapping of the region a request asked this worker to keep (ADR 4675): one at most, for
    // the parent keeps one region, and replaced by the next region whose descriptor arrives.
    #[cfg(target_os = "linux")]
    let mut held: Option<inherited_descriptors::shared_mapping::Writer> = None;
    #[cfg(not(target_os = "linux"))]
    let stdin = std::io::stdin();
    #[cfg(not(target_os = "linux"))]
    let mut input = stdin.lock();

    while let Some(wire) = protocol::read_request(&mut input)? {
        #[cfg(target_os = "linux")]
        let response = {
            use std::os::fd::AsRawFd as _;

            let passed = wire.passed();
            let region = input.region(if passed == protocol::Passed::Held {
                0
            } else {
                wire.region
            })?;
            let mut mapping = if passed == protocol::Passed::Held {
                // Only a mapping of exactly the stated length answers, so no answer is written
                // past what the request let it fill.
                held.take().filter(|mapping| {
                    u64::try_from(mapping.len()).is_ok_and(|length| length == wire.region)
                })
            } else {
                region.as_ref().and_then(|(object, length)| {
                    // A region whose descriptor arrived replaces the one kept, which the parent
                    // has stopped sending.
                    held = None;
                    inherited_descriptors::shared_mapping::Writer::map_populated(
                        object.as_raw_fd(),
                        *length,
                    )
                    .ok()
                })
            };
            let response = match protocol::typed_request(&wire) {
                Some(_) if passed == protocol::Passed::Held && mapping.is_none() => {
                    protocol::encode_error("the request names a region this worker does not hold")
                }
                Some(request) => answer_into(&request, admitted, mapping.as_mut()),
                None => {
                    protocol::encode_error(&format!("request kind {} is not defined", wire.kind))
                }
            };
            if passed != protocol::Passed::Sent {
                held = mapping.take();
            }
            drop(mapping);
            // Given back before the answer, so that no descriptor of this process is left on the
            // region the parent reads and keeps (`crate::region`); a mapping kept is the one way
            // this worker reaches it afterwards (ADR 4675).
            if let Some((object, _)) = region {
                inherited_descriptors::give_back(object)?;
            }
            response
        };
        #[cfg(not(target_os = "linux"))]
        let response = match protocol::typed_request(&wire) {
            Some(request) => match answer(&request, admitted) {
                Ok(decoded) => protocol::encode_response(&decoded),
                Err(detail) => protocol::encode_error(&detail),
            },
            None => protocol::encode_error(&format!("request kind {} is not defined", wire.kind)),
        };
        output.write_all(&response)?;
        output.flush()?;
    }
    Ok(())
}

/// [`answer`], with its bulk written into `mapping`, the request's region where it has one (ADR
/// 4304), which the caller unmaps or keeps (ADR 4675).
///
/// The region is mapped before the decode rather than after it, so that a `DCTDecode` raster is
/// decoded straight into it and never copied there (ADR 4561); every other answer, and a raster
/// the region cannot hold, is copied in by [`protocol::encode_response_into`].
#[cfg(target_os = "linux")]
fn answer_into(
    request: &protocol::Request<'_>,
    admitted: u64,
    mut mapping: Option<&mut inherited_descriptors::shared_mapping::Writer>,
) -> Vec<u8> {
    let decoded = match request {
        protocol::Request::Jpeg {
            data,
            colour_transform,
            output,
            alone: _,
        } => {
            let into = mapping
                .as_deref_mut()
                .and_then(|mapping| mapping.region_mut(0, mapping.len()))
                .map_or(
                    crate::jpeg::Destination::Made,
                    crate::jpeg::Destination::Given,
                );
            // In bands, as [`answer`] decodes it (ADRs 4303, 4321).
            match crate::jpeg::answer_to(
                data,
                *colour_transform,
                *output,
                (crate::jpeg::Bands::AtRestartsOrRows, admitted),
                into,
            ) {
                Ok(crate::jpeg::Delivered::Given { frame, length }) => {
                    return protocol::encode_written(&Decoded::Jpeg(frame), length);
                }
                Ok(crate::jpeg::Delivered::Owned(frame)) => Ok(Decoded::Jpeg(frame)),
                Err(detail) => Err(detail),
            }
        }
        _ => answer(request, admitted),
    };
    match decoded {
        Ok(decoded) => protocol::encode_response_into(&decoded, mapping),
        Err(detail) => protocol::encode_error(&detail),
    }
}

/// Decodes one request, or says why not.
fn answer(request: &protocol::Request<'_>, admitted: u64) -> Result<Decoded, String> {
    match request {
        protocol::Request::Jbig2 {
            data,
            globals,
            reduction,
        } => decode::jbig2(data, globals, *reduction).map(Decoded::Bilevel),
        protocol::Request::Jpx { data, indices } => {
            decode::jpx(data, *indices).map(Decoded::Raster)
        }
        protocol::Request::JpxCoarser { data } => decode::jpx_coarser(data).map(Decoded::Raster),
        protocol::Request::JpxWhole {
            data,
            indices,
            samples,
        } => decode::jpx_whole(data, *indices, (*samples).min(admitted)).map(Decoded::Raster),
        protocol::Request::Ccitt { data, parameters } => {
            decode::ccitt(data, *parameters).map(Decoded::Bilevel)
        }
        protocol::Request::Dct {
            samples,
            parameters,
        } => crate::encode::dct(samples, *parameters).map(Decoded::Dct),
        // In bands on the pool, at restart intervals and, where a frame has none, at the rows an
        // entropy pass finds (ADRs 1433, 1481, 4303). Every frame here is decoded alone, whatever
        // the request says of the page: the pool is this worker's and serves one request at a
        // time, so no other image of the page is decoding on it (ADR 4321). The frame is held to
        // the working set this worker's ceiling was sized for (ADRs 4283, 4319).
        protocol::Request::Jpeg {
            data,
            colour_transform,
            output,
            alone: _,
        } => crate::jpeg::answer(
            data,
            *colour_transform,
            *output,
            crate::jpeg::Bands::AtRestartsOrRows,
            admitted,
        )
        .map(Decoded::Jpeg),
    }
}

/// What a worker is started with: `--whole <samples>` for full-resolution decodes
/// ([`crate::Sandbox::whole`], ADR 1333), and `--threads <count>` for its pool (ADR 4303), each at
/// most once, in either order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Arguments {
    whole: Option<u64>,
    threads: usize,
}

impl Arguments {
    /// Reads the arguments.
    ///
    /// # Errors
    ///
    /// An argument this program does not take, one given twice, or a count that is not a number:
    /// a worker started wrongly stops before confining itself, so the parent sees one that never
    /// greeted it.
    fn read(mut arguments: impl Iterator<Item = String>) -> std::io::Result<Self> {
        let mut read = Self {
            whole: None,
            threads: 1,
        };
        let mut threads_given = false;
        while let Some(flag) = arguments.next() {
            let count = arguments
                .next()
                .ok_or_else(|| std::io::Error::other(format!("{flag}: no count follows")))?;
            let not_a_count = || std::io::Error::other(format!("{flag} {count}: not a count"));
            match flag.as_str() {
                WHOLE_ARGUMENT if read.whole.is_none() => {
                    read.whole = Some(count.parse().map_err(|_| not_a_count())?);
                }
                THREADS_ARGUMENT if !threads_given => {
                    threads_given = true;
                    read.threads = count
                        .parse()
                        .ok()
                        .filter(|threads| *threads > 0)
                        .ok_or_else(not_a_count)?;
                }
                _ => {
                    return Err(std::io::Error::other(format!(
                        "the worker takes no argument but {WHOLE_ARGUMENT} <samples> and \
                         {THREADS_ARGUMENT} <count>"
                    )));
                }
            }
        }
        Ok(read)
    }
}

/// The flag of a worker's full-resolution budget, which [`crate::Sandbox::whole`] passes.
pub(crate) const WHOLE_ARGUMENT: &str = "--whole";

/// The flag of a worker's pool size, which every parent passes (ADR 4303).
pub(crate) const THREADS_ARGUMENT: &str = "--threads";

/// Standard input read with `recvmsg`, so that the region a request is sent beside arrives with it
/// (ADR 4304).
#[cfg(target_os = "linux")]
mod received {
    use std::os::fd::{AsFd as _, OwnedFd};

    use rustix::net::{RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags};

    /// The descriptors that arrived beside the bytes read so far.
    #[derive(Debug, Default)]
    pub(super) struct Received {
        descriptors: Vec<OwnedFd>,
    }

    impl Received {
        /// The region a request of `length` stated region bytes was sent beside, or `None` where
        /// it stated none or none arrived; every other descriptor that arrived is given back.
        ///
        /// # Errors
        ///
        /// The kernel's, where a descriptor given back is refused.
        pub(super) fn region(&mut self, length: u64) -> std::io::Result<Option<(OwnedFd, usize)>> {
            let mut arrived = std::mem::take(&mut self.descriptors).into_iter();
            let region = usize::try_from(length)
                .ok()
                .filter(|length| *length > 0)
                .and_then(|length| arrived.next().map(|object| (object, length)));
            if let Err(refused) = give_back_every(arrived, inherited_descriptors::give_back) {
                // The region is given back too: a descriptor this worker returns early with is one
                // `OwnedFd`'s drop would close, and its `fcntl` is the filter's kill (audit 2485 O08).
                give_back_every(
                    region.map(|(object, _)| object),
                    inherited_descriptors::give_back,
                )?;
                return Err(refused);
            }
            Ok(region)
        }
    }

    /// Gives back every one of `objects`, whatever `give_back` answers for one of them, and then
    /// answers the first refusal: an early return would leave the rest to their drop (audit 2485
    /// O08).
    ///
    /// # Errors
    ///
    /// The first error `give_back` returned.
    pub(super) fn give_back_every<T>(
        objects: impl IntoIterator<Item = T>,
        mut give_back: impl FnMut(T) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let mut first = Ok(());
        for object in objects {
            let given = give_back(object);
            if first.is_ok() {
                first = given;
            }
        }
        first
    }

    impl std::io::Read for Received {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            let stdin = std::io::stdin();
            let mut space =
                [std::mem::MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(1))];
            loop {
                let mut ancillary = RecvAncillaryBuffer::new(&mut space);
                match rustix::net::recvmsg(
                    stdin.as_fd(),
                    &mut [std::io::IoSliceMut::new(buffer)],
                    &mut ancillary,
                    RecvFlags::CMSG_CLOEXEC,
                ) {
                    Ok(received) => {
                        for message in ancillary.drain() {
                            if let RecvAncillaryMessage::ScmRights(arrived) = message {
                                self.descriptors.extend(arrived);
                            }
                        }
                        return Ok(received.bytes);
                    }
                    Err(rustix::io::Errno::INTR) => {}
                    // A worker started on a pipe, as a test may start it, is sent no region.
                    Err(rustix::io::Errno::NOTSOCK) => {
                        return rustix::io::read(stdin.as_fd(), buffer).map_err(Into::into);
                    }
                    Err(errno) => return Err(errno.into()),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arguments, THREADS_ARGUMENT, WHOLE_ARGUMENT};

    fn arguments(words: &[&str]) -> impl Iterator<Item = String> {
        words
            .iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
            .into_iter()
    }

    /// Audit 2485 O08: a refusal of the first stray does not leave the second to its drop.
    #[cfg(target_os = "linux")]
    #[test]
    fn every_stray_is_given_back_before_the_first_refusal_is_answered() {
        let mut given = Vec::new();
        let answered = super::received::give_back_every(["closed", "open"], |stray| {
            given.push(stray);
            if stray == "closed" {
                Err(std::io::Error::from_raw_os_error(9))
            } else {
                Ok(())
            }
        });
        assert_eq!(given, ["closed", "open"], "the second stray was given back");
        assert_eq!(
            answered.map_err(|refused| refused.raw_os_error()),
            Err(Some(9)),
            "the first refusal is the answer"
        );
    }

    #[test]
    fn a_worker_takes_its_budget_and_its_pool_or_nothing() {
        let read = |words: &[&str]| Arguments::read(arguments(words)).ok();
        assert_eq!(
            read(&[]),
            Some(Arguments {
                whole: None,
                threads: 1
            })
        );
        assert_eq!(
            read(&[WHOLE_ARGUMENT, "134217728"]),
            Some(Arguments {
                whole: Some(1 << 27),
                threads: 1
            })
        );
        assert_eq!(
            read(&[THREADS_ARGUMENT, "8", WHOLE_ARGUMENT, "4"]),
            Some(Arguments {
                whole: Some(4),
                threads: 8
            })
        );
        assert!(read(&[WHOLE_ARGUMENT, "many"]).is_none());
        assert!(read(&[WHOLE_ARGUMENT]).is_none());
        assert!(read(&["--other", "1"]).is_none());
        assert!(read(&[WHOLE_ARGUMENT, "1", "2"]).is_none());
        assert!(read(&[THREADS_ARGUMENT, "0"]).is_none());
        assert!(read(&[THREADS_ARGUMENT, "2", THREADS_ARGUMENT, "3"]).is_none());
        assert!(read(&[WHOLE_ARGUMENT, "1", WHOLE_ARGUMENT, "2"]).is_none());
    }
}
