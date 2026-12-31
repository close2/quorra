//! The launch path's sequence, shared by the gate and by the program that counts its heap.
//!
//! `tests/launch_path.rs` measures `quorra.rs`'s launch in children of its own binary, and
//! `examples/launch_heap.rs` counts the live heap of the same launch in a binary whose global
//! allocator counts (ADR 4533). A global allocator is the binary's, so the two cannot be one
//! program without the count's bookkeeping landing in every instruction count and clock the gate
//! holds; this file is what keeps them the same launch. Each includes it by `#[path]`.

#![allow(
    dead_code,
    reason = "each including binary uses the part it needs, and a #[path] module is compiled per crate"
)]

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use pdf_render::Rasterizer as _;
use pdf_script_worker::{OpenCost, ScriptWorker};
use pdf_syntax::FileBytes;
use render_raster::QuorraRasterizer;
use viewer_core::{
    Command, DocumentId, Event, Rendered, RestrictionLevel, ScriptRunners, Scripting,
};
use viewer_seat::Seat;

/// The identity a host gives the one document it opens — `quorra.rs`'s own.
pub(crate) const DOCUMENT: DocumentId = DocumentId(0);

/// What `quorra.rs`'s `open_document` does, with nothing added and nothing left out.
///
/// Kept as one function because that is what makes this gate a measurement of the launch path
/// rather than of a sequence somebody wrote down beside it: the steps, their order and the
/// commands are the host's, and the only difference is that no fragment and no `--page` are
/// given.
///
/// `scripts` is a window whose reader's level runs scripts: the viewer is told so before the
/// document opens, as a window tells it at its own start, so that the document is handed a runner
/// as it opens — and the runner starts nothing until the first trigger (ADR 1620).
pub(crate) fn open_document(path: &Path, scripts: Option<Arc<KeptWorkers>>) -> (Seat, usize) {
    let bytes = match FileBytes::on_disk(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            println!("failed cannot open {}: {error}", path.display());
            std::process::exit(1);
        }
    };
    let mut viewer = Seat::here(0, 0, 1.0);
    drop(
        viewer.handle(Command::Restrict(viewer_core::RestrictionScope::Window(
            viewer_core::RestrictionPolicy::uniform(RestrictionLevel::On),
        ))),
    );
    if let Some(workers) = scripts {
        drop(viewer.handle(Command::Scripts(Scripting::Run(workers))));
    }
    let opened: Vec<Event> = viewer.handle(Command::Open {
        id: DOCUMENT,
        bytes,
        password: None,
        fragment: None,
    });
    let pages = opened
        .iter()
        .find_map(|event| match event {
            Event::Opened { pages, .. } => Some(*pages),
            _ => None,
        })
        .unwrap_or(0);
    (viewer, pages)
}

/// The runners a first-page child's viewer is handed, each kept so that the script stage can read
/// what its worker cost.
///
/// **A test host's maker, and the only one this gate has**: `ScriptWorker` is the runner a window
/// at `on` supplies, constructing one starts nothing, and the worker it starts at the first
/// trigger is the program the windows install (ADR 1620).
#[derive(Debug, Default)]
pub(crate) struct KeptWorkers {
    /// Every runner made, in order.
    made: Mutex<Vec<Arc<ScriptWorker>>>,
}

impl KeptWorkers {
    /// The runners made so far, from a lock nothing under it can poison.
    pub(crate) fn made(&self) -> Vec<Arc<ScriptWorker>> {
        self.made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// How many workers the runners made so far have started between them.
    pub(crate) fn spawns(&self) -> usize {
        self.made()
            .iter()
            .map(|worker| worker.spawns())
            .fold(0, usize::saturating_add)
    }

    /// What the first worker started and its first run cost, once both have happened.
    pub(crate) fn open_cost(&self) -> Option<OpenCost> {
        self.made().iter().find_map(|worker| worker.open_cost())
    }
}

impl ScriptRunners for KeptWorkers {
    fn runner(&self) -> Arc<dyn pdf_model::view::ScriptRunner> {
        let worker = Arc::new(ScriptWorker::new());
        self.made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&worker));
        worker
    }
}

/// What [`draw_one_timed`] drew, and when the request for it arrived.
pub(crate) struct Drawn {
    /// The display list's command count, the witness that a page was interpreted.
    pub(crate) commands: usize,
    /// The frame's pixel count, the witness that it was drawn.
    pub(crate) pixels: usize,
    /// The instant the viewer's request reached the host.
    pub(crate) asked: Instant,
    /// The frame's bytes, kept so that they can be hashed after the clock has stopped.
    pub(crate) frame: Vec<u8>,
}

/// [`draw_one`], and the instant the viewer's request reached the host.
///
/// That instant divides a first page into the two halves principle 2 tells apart — what the
/// document costs (the page interpreted, its fonts loaded, its display list built) and what the
/// device costs (the scene, the encode, the frame) — so the run can say which half a slow first
/// page is in without a profiler (ADR 1531).
pub(crate) fn draw_one_timed(
    viewer: &mut Seat,
    backend: &mut QuorraRasterizer,
    command: Command,
) -> Option<Drawn> {
    let events: Vec<Event> = viewer.handle(command);
    let asked = Instant::now();
    let request = events.into_iter().find_map(|event| match event {
        Event::NeedsRender(request) => Some(request),
        _ => None,
    })?;
    let commands = request.list.command_count();
    let drawn = backend.rasterize(&request.list, request.target).ok()?;
    let pixels = drawn.data.len() / 4;
    // The answer matters rather than the events it produces: a request the host never answers
    // leaves its page unrendered, so the next turn would be measured against a scheduler still
    // waiting for this one.
    viewer
        .handle(Command::RenderReady {
            token: request.token,
            rendered: Rendered::Presented,
        })
        .into_iter()
        .for_each(drop);
    Some(Drawn {
        commands,
        pixels,
        asked,
        frame: drawn.data,
    })
}
