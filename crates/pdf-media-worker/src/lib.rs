//! A sound's samples and a movie's pictures decoded in a confined process of its own: RFC 0015
//! section 5's sound worker, and section 6's H.264 video in the same process (the owner's A1006).
//!
//! One responsibility: *carry a sound object's or a movie's data to a decoder that cannot reach
//! anything, and carry back samples a sink can play and pictures a window can show*. ISO 32000-2
//! §13.3 states the sound formats — raw, signed, µ-law and A-law samples under Table 305's `/R`,
//! `/C`, `/B` and `/E` — and "Sound players shall convert between formats, downsample rates, and
//! combine channels as necessary"; this crate does the first of the three, and the window's sink
//! the other two (ADR 3297). An MP4 clip's AAC sound and its H.264 video track are decoded here too
//! (ADRs 3405, 3526). Two halves:
//!
//! - **The host's half** ([`MediaWorker`], in `client`) starts nothing when it is made. The worker
//!   is started at the first sound or movie decoded — the first play the reader's level lets run —
//!   and never at open, so nothing here is on the launch path (RFC 0015 section 4.6). Each request
//!   is waited for under a processor-time budget read from outside the worker, with the wall clock
//!   as the machine's ceiling behind it (ADR 3133), and a worker that spends it is killed and
//!   replaced at the next play. The host reads no byte of a file as structure: it cuts the file
//!   where the worker's checked answers say (ADR 3381), and checks every picture the ring carries
//!   against the track's declared size.
//! - **The worker's half** ([`serve`], in `worker`) confines its own process with
//!   `pdf_sandbox::lockdown::Profile::Media` before it reads a byte, says what the kernel granted,
//!   and answers each request. On Linux that is Landlock's denial of the filesystem and the network;
//!   a system-call list of one thread (no `clone`), no executable memory (`mmap` only private and
//!   anonymous without `PROT_EXEC`, no `mprotect`) and no file written; **one descriptor beside the
//!   three it was started with, a video stream's ring** (ADR 3514), received by `recvmsg` on
//!   standard input only and mapped shared and read-write, never executable; and an address-space
//!   ceiling sized against a 1080-line clip's sixteen reference frames, its pictures held for output
//!   order and the ring (ADR 3528). `pdf_sandbox::lockdown` says what each other platform holds.
//!
//! [`wire`] is what crosses between them. In the worker, [`wave`] and [`mp4`] find a file's sound
//! samples and its video track, [`sound`] decodes §13.3's samples and [`aac`] an MP4 clip's AAC,
//! and [`video`] rewrites each H.264 sample as an Annex B stream and decodes it, after `vui` has
//! walked every parameter set and slice header for its pictures' colour and refused a set that would
//! size the decoder past the ceiling. Those seven are the code here that reads a byte the document
//! wrote, as structure or as samples. They run in the worker and in the fuzz targets; what the
//! host's process takes from them is their types and their bounds, never a reading of a byte.
//!
//! # Why not inside `pdf-view-worker`
//!
//! RFC 0008 section 6.2's reason, which RFC 0015 section 4.1 applies to every clause 13 payload:
//! the budget has to bound the hostile thing without bounding the work the person is waiting for.
//! A decoder that exhausts its ceiling takes a process that held nothing but one request's bytes,
//! and the page is still drawn.

#![forbid(unsafe_code)]

pub mod aac;
mod client;
pub mod mp4;
pub mod sound;
pub mod video;
mod vui;
pub mod wave;
pub mod wire;
mod worker;

pub use client::{
    Deliver, MAX_GROUP_PARTS, MAX_TOP_LEVEL_BOXES, MAX_WAVE_WINDOWS, MediaError, MediaWorker,
    PROCESSOR_BUDGET, RING_SLOTS, Run, Sound, Streamed, VideoStreamed,
};
pub use worker::{Worker, answer, serve};

/// The worker program's name, which is also the name its diagnostics are reported under.
pub const WORKER_PROGRAM: &str = "pdf-media-worker";

/// The variable that names the worker program where it is not beside the running executable.
pub const WORKER_PATH_VARIABLE: &str = "PDF_MEDIA_WORKER";

#[cfg(test)]
mod tests {
    /// The header above is the list a reviewer audits, fuzzes and keeps out of the host by, so a
    /// module declared here and not named in it is a reader of untrusted bytes nobody was told of
    /// (ADR 8718).
    #[test]
    fn the_header_names_every_module_of_the_crate() {
        let source = include_str!("lib.rs");
        let header: String = source
            .lines()
            .take_while(|line| line.starts_with("//!"))
            .collect::<Vec<_>>()
            .join(" ");
        let modules: Vec<&str> = source
            .lines()
            .filter_map(|line| {
                line.strip_prefix("pub mod ")
                    .or_else(|| line.strip_prefix("mod "))
            })
            .filter_map(|rest| rest.strip_suffix(';'))
            .collect();
        assert!(modules.contains(&"vui"), "{modules:?}");
        for module in modules {
            assert!(
                header.contains(&format!("`{module}`")),
                "the crate header does not name `{module}`"
            );
        }
    }
}
