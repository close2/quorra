//! The launch gate's live-heap child: how many bytes the launch path holds allocated at once,
//! counted by a global allocator (ADR 4533).
//!
//! `tests/launch_path.rs` spawns this program as it spawns its own phases — the same pinning, the
//! same pool, [`PHASE`] and [`DOCUMENT_PATH`] in the environment — and reads the one line it
//! prints. The sequence it counts is `tests/launch_sequence`, which the gate's own children run.
//!
//! **A program of its own because a global allocator is the binary's.** Installed in the gate's
//! binary, the count's bookkeeping runs on every allocation of every child: the gate's instruction
//! counts are of the binary's own object, and one built with the allocator read 2.5% to 3.7% more
//! on six figures, past the bands of seven, with the program unchanged. Here it measures only
//! itself.
//!
//! **What the count is.** The bytes asked of `GlobalAlloc` less the bytes freed, from the moment
//! counting starts, at their most; how the C library's allocator lays them out, and what it keeps
//! resident after a free, is not in it (`doc/questions/A1865`). Two phases:
//!
//! - `open`: counting from just before `quorra.rs`'s open, to its return.
//! - `first-page`: the device brought up first, then counting, then the open and page one
//!   interpreted on a thread of their own, page one drawn at the gate's viewport and the
//!   preparation joined — the gate's memory child's order (ADR 3957). The device's bring-up is
//!   before the count, as it is subtracted from that child's high-water; what the device allocates
//!   in the C library — the driver, the Vulkan loader — never reaches `GlobalAlloc` at all.
//!
//! ```text
//! PDFVIEWER_LAUNCH_PHASE=open PDFVIEWER_LAUNCH_DOCUMENT=doc/PDF20_AN001-BPC.pdf \
//!     target/release/examples/launch_heap
//! ```

#![expect(
    clippy::print_stdout,
    reason = "a child whose one line of output is what its parent reads"
)]

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../tests/launch_sequence/mod.rs"]
mod launch_sequence;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use render_raster::QuorraRasterizer;
use viewer_core::Command;

use launch_sequence::{KeptWorkers, draw_one_timed, open_document};

/// Names the phase, as it names the gate's own children's.
const PHASE: &str = "PDFVIEWER_LAUNCH_PHASE";

/// Names the document, as it names the gate's own children's.
const DOCUMENT_PATH: &str = "PDFVIEWER_LAUNCH_DOCUMENT";

/// The gate's viewport, in device pixels at scale 1.0 (`tests/launch_path.rs`'s `VIEWPORT`).
const VIEWPORT: (u32, u32) = (1600, 1000);

fn main() {
    let (Ok(phase), Ok(document)) = (std::env::var(PHASE), std::env::var(DOCUMENT_PATH)) else {
        println!("failed {PHASE} and {DOCUMENT_PATH} name the phase and the document");
        std::process::exit(1);
    };
    let document = PathBuf::from(document);
    let witnesses = match phase.as_str() {
        "open" => open(&document),
        "first-page" => first_page(document),
        other => {
            println!("failed no such phase: {other}");
            std::process::exit(1);
        }
    };
    let Some(peak) = counting_allocator::peak() else {
        println!("failed the heap was never counted");
        std::process::exit(1);
    };
    // The gate finds the line by its first word, as it finds its own children's.
    println!("measured heap_peak_bytes={peak} {witnesses}");
}

/// The open alone, counted from just before it; its page count, the witness that it opened.
fn open(document: &Path) -> String {
    counting_allocator::count_from_here(usize::MAX);
    let (viewer, pages) = open_document(document, None);
    drop(viewer);
    format!("pages={pages}")
}

/// The device, then the count, then the gate's memory child's first page; the page count, the
/// command count and the pixel count, the witnesses that it was drawn.
fn first_page(document: PathBuf) -> String {
    let _device_section = gpu_lock::Hold::unless_software("launch-heap");
    let mut backend = match QuorraRasterizer::with_options(&render_raster::window_options()) {
        Ok(backend) => backend,
        Err(error) => {
            println!("failed no graphics device: {error}");
            std::process::exit(1);
        }
    };
    counting_allocator::count_from_here(usize::MAX);
    let workers = Arc::new(KeptWorkers::default());
    let opening = std::thread::spawn(move || {
        let (mut viewer, pages) = open_document(&document, Some(workers));
        viewer.anticipate().into_iter().for_each(drop);
        (viewer, pages)
    });
    let Ok((mut viewer, pages)) = opening.join() else {
        println!("failed the document thread panicked");
        std::process::exit(1);
    };
    let preparing = viewer
        .preparation()
        .map(|preparation| std::thread::spawn(move || preparation.run()));
    let Some(drawn) = draw_one_timed(
        &mut viewer,
        &mut backend,
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
    ) else {
        println!("failed page one was not drawn");
        std::process::exit(1);
    };
    if let Some(prepared) = preparing.and_then(|thread| thread.join().ok()) {
        viewer.prepared(prepared).into_iter().for_each(drop);
    }
    format!(
        "pages={pages} commands={} pixels={}",
        drawn.commands, drawn.pixels
    )
}
