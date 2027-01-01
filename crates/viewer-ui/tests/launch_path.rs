//! The four numbers `CLAUDE.md` principle 2 names, measured, with a band on each.
//!
//! # Why this exists
//!
//! Principle 2 says "[p]erf gates run in CI: cold open, time-to-first-page, page-turn latency,
//! memory high-water. A regression fails the build", and makes cold graphics bring-up "its own
//! gate, separate from time-to-first-page, so that a regression in the driver, the adapter
//! selection or the shader set is legible as itself rather than as a slower page". Nothing in this
//! tree printed any of those five figures on demand: `doc/performance.md` records launch timelines
//! a round took by hand, `examples/open_cost`, `examples/bring_up` and `examples/first_frame` are
//! the instruments a person points at one document, and no gate ran any of them
//! (`doc/questions/Q24`).
//!
//! This is the gate. It is deliberately **not** a benchmark suite: it measures the launch path of
//! the program this crate contains, in the shape `quorra.rs`'s `main` runs it, and holds each
//! figure to a band in [`doc/checks/launch-path.toml`](../../../doc/checks/launch-path.toml).
//!
//! # What each number is
//!
//! | number | what is inside it | what is not |
//! |---|---|---|
//! | **cold open** | `FileBytes::on_disk`, `Seat::here`, `Command::Restrict`, `Command::Open` — `quorra.rs`'s `open_document` exactly, on a file whose page cache has just been dropped | the process's own creation, the window, the device |
//! | **warm open** | the same, second time, with the file in the page cache, in a child that kept its cores busy for thirty milliseconds first (ADR 1621) | the idle clock a core wakes at, which on a figure of a few tenths of a millisecond was half of what moved it |
//! | **time to first page** | the document opening on one thread, and page one interpreted there (`Seat::anticipate`, ADR 1531), while the graphics device comes up on this one, joined, given a viewport, and page one's pixels drawn on the device; the run prints a timeline from the process's spawn — each thread's milestones, one line each (ADR 1544) — and a hash of the frame | the outline and the page tree, read on a thread of their own after the join (ADR 1543) and joined after the clock stops;  winit's `EventLoop::new`, the window, the surface and the present |
//! | **time to first page from a cold page cache** | the same child, each sample begun by dropping the document's pages and reading back that none are left (`fincore`), so the open on the document thread waits for the disk — principle 2's "measured with a cold page cache" (ADR 2158) | the binary, the driver, the loader's libraries and the machine's fonts, whose pages are shared with every neighbour and are not dropped; a drop the filesystem ignored (`tmpfs`), which declines the figure rather than judging a warm one |
//! | **cold bring-up** | `QuorraRasterizer::new_headless` in a process that has done nothing else | everything else |
//! | **cold bring-up and time to first page, the shader cache cold** | the same two children, each pointed by [`COLD_SHADERS`] at a driver cache directory of its own that is empty when it starts — the launch after an install or a driver update | the driver's warm on-disk cache, which every other figure here has |
//! | **the script stage** | after page one's frame, `Command::Presented` to a viewer that was handed a runner before it opened the document (`Command::Scripts`, a window at `on`): RFC 0008 section 6.5's open sequence, which starts `pdf-script-worker` at its first trigger — `OpenCost::line()`'s `script_open spawn_ms=<f> first_run_ms=<f>`, the worker's start through its greeting and the first run's exchange with the realm constructed inside it (ADR 1620) | time to first page, which every row's child measures with the same runner supplied and whose clock has stopped before the stage begins; a worker started before the frame is a failure of its own |
//! | **page turn** | `Command::GoTo(Next)`, the interpretation it causes, and the frame drawn on the device | — |
//! | **memory high-water** | `VmHWM` of a process that drew page one with its transparent huge pages off, less the resident pages of the files it has mapped — what the program touched of what the allocator asked the kernel for ([`SMALL_PAGES`], ADR 1902) — less what the same process had allocated once its device was up, which is the driver's, as the median of nine such processes ([`Row::peak_anon_mib`], ADRs 2667, 3957) | every shared object the Vulkan loader brought in, which is nine tenths of the process's own `VmHWM` and is the kernel's decision rather than this program's (ADR 0910); the device's own allocation at bring-up, printed and unbanded (ADR 2667) |
//! | **what an open allocates** | `VmHWM` of a process that only opened the document, with its transparent huge pages off, less the resident pages of the files it has mapped, less its anonymous pages just before the open ([`Row::open_anon_mib`], ADRs 2244, 4055) | the test binary's and the C library's resident text, seven parts in eight of that process's `VmHWM`, whose size is the page cache's decision; the pages the dynamic loader wrote relocating the binary, whose number moves with code anywhere in the workspace |
//! | **what an open holds live** | the most bytes the same open held allocated at once, counted from just before it by the global allocator of [`HEAP_PROGRAM`], a program of its own that runs `launch_sequence` (`counting_allocator.rs`); the median of five such processes ([`Row::open_heap_mib`], ADR 4533) | what glibc's allocator keeps resident after a free, which the row above carries; anything not allocated through `GlobalAlloc` |
//! | **what page one holds live** | the same count in a [`HEAP_PROGRAM`] process that brings its device up, starts counting, then opens, interprets and draws page one as the high-water row's child does and joins its preparation; the median of five ([`Row::peak_heap_mib`], ADR 4533) | the device's bring-up; the driver's and the Vulkan loader's allocations, which are the C library's, and memory the device maps — the high-water row still holds those |
//! | **bytes read** | `rchar` from `/proc/self/io` across the open, which is what principle 2's "reads the trailer and the objects page one needs — not the whole file" is a claim about | the binary's own loading, which is `mmap` rather than `read` |
//! | **instructions an open executes** | every thread of a process that opens the document and stops, counted under callgrind in this program's own object — what principle 2's "cold open" asks about, with no clock in it (see [`open_kinstructions`]) | the disk, and how fast this machine happens to be executing today; the dynamic loader's relocation of the binary, which the link editor decides, and the C library's instructions, which the system's C library decides — both printed beside it (ADR 2666) |
//! | **instructions the read of settings executes** | the person's one file of settings read, every setting in it changed, and the words a command line is read onto made of it, counted the same way as the difference from a start that finds no file (see [`counted_settings`], ADR 11240) | the search for the file's place, which is two environment variables; the disk |
//! | **instructions a first frame executes** | every thread of a process that runs the program's sequence to page one's render request — the open, page one interpreted (`Seat::anticipate`), and the first `Resize` at `quorra`'s default window, which arranges, raises Table 197's `/PV` and asks for the render — counted the same way (see [`phase_count_first_frame`], ADR 2944) | the device's encoding and draw of the request, and the window's own handling of the open's events; what the open alone executes is the row above |
//! | **instructions the script stage's first run executes** | the open sequence's first run, made in `pdf-script-worker`'s example [`FIRST_RUN_PROGRAM`] rather than in the worker: the realm constructed under the worker's budget, its wall ceiling lifted so that the load decides nothing (ADR 4729), with the bridge installed, and the document's first script run, collected by callgrind inside that one function, in the example's own object (ADR 3934) | the worker's process, its confinement and its frames, which valgrind cannot run confined and which the clocks keep; the open before the run |
//!
//! **Every duration above is elapsed time less the time the thread spent waiting for a
//! processor**, which the kernel counts exactly and which is not this program's (see
//! [`corrected`]). On a quiet machine that is zero and the figure is unchanged; under a
//! neighbour it is the whole of an excursion.
//!
//! **What the first-page figure leaves out is the window, and it is left out on purpose.**
//! `EventLoop::new` and the first present need a display server; a gate that skipped silently
//! without one would be worse than no gate (`doc/environment.md` says the same about `Xvfb`), and
//! one that failed without one would be a coin toss. So the figure here is the launch path minus
//! winit, which is the half this project's own code owns — and `quorra --trace` under `Xvfb`
//! remains the instrument for the whole of it, recorded in `doc/performance.md`.
//!
//! # Why it may be believed on a machine running three other rounds
//!
//! A wall-clock gate that fires under a neighbour's load gets switched off, and this tree has
//! three recorded false failures of exactly that kind (`doc/todo/02` section 2). These answer it,
//! and none of them is a wider band:
//!
//! - **A figure taken while the machine is above one runnable task per physical core is re-taken,
//!   and then printed without being judged.** That ceiling is derived from the kernel's own
//!   topology rather than written down ([`the_load_ceiling`]), and the reason it is the physical
//!   core count is the measurement below: above it a fresh child has to share a core with a
//!   neighbour, and a neighbour inside a core costs a figure 43% with nothing in any clock to
//!   subtract. **A judged figure is still the minimum of exactly [`SAMPLES`] children**, because
//!   [`quickest`] stops repeating at the first attempt taken under the ceiling rather than
//!   pooling the attempts — a band has a floor as well as a ceiling, and pooling would fail a
//!   figure out of the bottom of one. The load, the ceiling and the population are printed.
//!
//!   **This exists because the gate was being declined rather than disbelieved.** Three rounds in
//!   one week did not run it at all, each on a private judgement that the load was too high, and
//!   a figure nobody takes is not a figure anybody can argue with. A gate that says which of its
//!   figures the machine was fit to judge can be run at any load.
//!
//! - **One figure has no clock in it at all, and it is the one principle 2's cold-open gate is
//!   really asking about.** `open_kinstructions` counts the instructions a process executes to
//!   open the document; it does not move with the processor's clock, with a neighbour inside the
//!   same core, with the page cache or with the disk, so it is judged on every machine under
//!   every load. It is there because the clock figures' contention has a component nothing
//!   beside them can subtract (ADR 0917) — see below.
//! - **Every duration is elapsed time less the wait for a processor.** The kernel counts that
//!   wait exactly, per thread, in nanoseconds (`sched_info.run_delay`), and it is time somebody
//!   else took rather than time this program spent, so it comes off — the same subtraction the
//!   memory high-water makes, in another unit (ADRs 0910, 0916). [`corrected`] has the measurement.
//! - **Every figure is the *minimum* of [`SAMPLES`] fresh processes.** Contention adds time and
//!   never removes it, so the fastest of nine is the closest estimate of a quiet machine that a
//!   loaded one can produce. A run fails only if *every* sample was slow.
//! - **Every child is pinned to the machine's fastest cores**, on a list derived from
//!   `cpuinfo_max_freq` rather than written down ([`the_performance_cores`]). This processor has
//!   two classes of core 57% apart in clock, and where a process lands moved the same fixed work
//!   by a factor of two on an idle machine — a lottery no band can span, and the single change
//!   that took this gate's spread from 100–400% to 0.6–22%.
//! - **Two probes decide, per figure, whether the machine was the machine.** The first is a
//!   fixed, serial, in-memory piece of this tree's own work — opening the small document and
//!   interpreting its first page — run by **every child, after its own phase**, so that what is
//!   asked is whether *the process that produced this figure* had the machine to itself. The
//!   second is a cold read of a fixed file, timed beside every cold sample, because the first is
//!   CPU-bound and a cold open is mostly disk. Each has a band in the check file; a figure whose
//!   probes are out of band is printed and not judged, and the run says so. That is what makes
//!   the bands safe to keep tight, and it is what stops this gate from failing on a machine
//!   nobody measured.
//!
//!   **Both halves were paid for.** A single probe taken once by the parent let two false
//!   failures through in five consecutive runs, because the machine changed during the seven
//!   seconds between it and the figures; and with the probe moved into the children, a cold open
//!   still failed at 0.841 ms against 0.49 .. 0.80 while its child's calibration sat dead centre,
//!   because no amount of CPU probing can see a neighbour queueing the disk.
//!
//!   **And they answer only what a probe can answer, as measured (ADR 0916).** With eight
//!   spinning processes on exactly the eight CPUs these children are pinned to, a warm open rose
//!   43% and the calibration probe rose 74% — while the kernel's wait counter read *exactly zero*
//!   in all twenty samples. The neighbour was not taking a turn on the processor, it was sitting
//!   inside the core: an SMT sibling, a shared cache, a boost clock that four busy cores do not
//!   reach. Nothing in a wall-clock figure can be subtracted for that, and the probe over-reads
//!   it — which is why a *count* was added rather than a wider band. ADR 0916.
//! - **Three of each row's figures cannot be moved by the machine, and are judged always.** How
//!   many bytes an open reads, what an open costs in memory, and how much this program has
//!   allocated when page one is drawn are the same under any load, so the claims principle 2
//!   makes about *what the launch path does* are gated even when the clock is not. The third of
//!   them is the high-water's anonymous share and not the process's whole high-water, which
//!   would not belong in this group, because most of that figure is the driver's shared objects
//!   (ADR 0910) — see
//!   [`anonymous_high_water_mib`] and [`Judged::steady`].
//! - **The profile is checked, and another one is refused** (ADR 9455). `[profile.gates]` costs
//!   `Document::open` 4.06% to 12.30% against `[profile.release]` (`Cargo.toml`'s own table, ADR
//!   0666), which is larger than the band, and an instruction count moves with the optimiser as
//!   much as a clock does; a launch number is a claim about the program a person runs, so this
//!   runs under the check file's profile and fails before it measures under any other — the
//!   counted rows included, which no other condition stops being judged.
//!
//! # Running it
//!
//! ```text
//! ulimit -u 8192; tools/bounded.sh --lock --round <session> --clock --tree 12 \
//!     --build '--release -p pdf-sandbox --bins' \
//!     --build '--release -p pdf-script-worker --features engine --bins --example script_first_run' -- \
//!     cargo test --release -p viewer-ui --test launch_path -- --ignored --nocapture
//! ```
//!
//! A clock run, alone on both of the lock's lanes, because its verdict is a time; the two workers
//! are other packages' programs, which Cargo does not build for this test (trap 10), and the
//! wrapper builds them inside the hold so that neither is older than the tree the run measures
//! (trap 109, ADR 1710). So is the example that counts the script stage's first run (ADR 3934).
//!
//! Without the script worker beside the test binary the script stage is printed `NOT MEASURED`
//! with the line that builds it, and counted, as a missing `valgrind` is; without the example, its
//! count is printed `NOT COUNTED` the same way. A counted figure its row bands and the run could
//! not count — no `valgrind`, or no example — ends the run `NOT JUDGED` (ADR 8102).
//!
//! `PDFVIEWER_LAUNCH_WARM_CORES` makes the cold arm's children keep their cores busy first as
//! well, the warm arm's method (ADR 1621): an instrument for whether a cold figure is the idle
//! clock's or the program's, printed at the top of the run, and not the method the cold bands were
//! taken by (see [`WARM_CORES`]).
//!
//! `PDFVIEWER_LAUNCH_XFA_READ` forces XFA's read on a thread beside every first-page child's open
//! and prints its span among the timeline's milestones; nothing reads a form's XFA on the launch
//! path, so such a run judges no figure, and says so (see [`XFA_READ`], ADR 4119).
//!
//! `PDFVIEWER_LAUNCH_SAMPLES` overrides the sample count and **turns judging off**, saying so:
//! the minimum of three is not the minimum of nine, so a band taken at one is not a band at the
//! other. Three of the documents are `doc/`'s own, which the specification zip provides (`NOTICE`
//! section 3), and two are `doc/pdf.js`'s; a row whose document is absent fails the run by its path,
//! unless `PDFVIEWER_CLOCK_GATES_WITHOUT_DOCUMENTS` says documents are not expected here, and a run
//! that finds none of them fails whatever it says (`absent_documents.rs`, ADR 9783).

#![expect(
    clippy::print_stdout,
    reason = "a gate whose output is the numbers a person reads to see what moved"
)]

#[path = "../../../tools/conformance/test-support/absent_documents.rs"]
mod absent_documents;
#[path = "../../../tools/conformance/test-support/callgrind.rs"]
mod callgrind;
#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;
#[path = "launch_sequence/mod.rs"]
mod launch_sequence;
#[path = "../../../tools/conformance/test-support/machine_bands.rs"]
mod machine_bands;
#[path = "../../../tools/conformance/test-support/not_judged.rs"]
mod not_judged;
#[path = "../../../tools/conformance/test-support/own_processors.rs"]
mod own_processors;
#[path = "../../../tools/conformance/test-support/physical_cores.rs"]
mod physical_cores;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command as Child;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pdf_script_worker::OpenCost;
use pdf_syntax::FileBytes;
use render_raster::QuorraRasterizer;
use viewer_core::{Command, Event, PageTarget};
use viewer_seat::Seat;

use launch_sequence::{Drawn, KeptWorkers, draw_one_timed, open_document};

/// What a child's one line of numbers begins with.
const MARKER: &str = "measured ";

/// Names the phase a child process is to run; unset in the parent.
const PHASE: &str = "PDFVIEWER_LAUNCH_PHASE";

/// The phase that counts the program's first frame, [`phase_count_first_frame`].
const FIRST_FRAME: &str = "count-first-frame";

/// The count that is not a phase of this binary: the script stage's first run, which
/// `pdf-script-worker`'s example [`FIRST_RUN_PROGRAM`] makes (ADR 3934).
const SCRIPT_STAGE: &str = "count-script-stage";

/// The program [`SCRIPT_STAGE`] runs under callgrind, from the Cargo profile's `examples/`.
///
/// **Not this binary**, because the first run needs the script engine and this binary stands for
/// a viewer host, which starts the worker and does not link the engine. Linked here, the engine
/// doubled the relocated read-only data the loader writes at every start: no banded figure counts
/// those pages since ADR 4055, and every whole-process figure printed beside them would.
const FIRST_RUN_PROGRAM: &str = "script_first_run";

/// The one function callgrind collects inside for [`SCRIPT_STAGE`], the example's first run: its
/// name, as the example spells it.
const FIRST_RUN_FUNCTION: &str = "the_script_stage_s_first_run";

/// Names the document a child process is to open.
const DOCUMENT_PATH: &str = "PDFVIEWER_LAUNCH_DOCUMENT";

/// When the parent spawned the child, in nanoseconds of the system clock since the epoch.
///
/// The one instant a child cannot take for itself: its own clock starts at the phase, after the
/// process was created, `taskset` exec'd it and the test harness started. Given by the parent so
/// that the first-page timeline begins where a launch begins (ADR 1544).
const SPAWNED: &str = "PDFVIEWER_LAUNCH_SPAWNED_NS";

/// Names the document every child's calibration probe opens.
const CALIBRATION_PATH: &str = "PDFVIEWER_LAUNCH_CALIBRATION";

/// Overrides [`SAMPLES`], and turns judging off.
const SAMPLE_OVERRIDE: &str = "PDFVIEWER_LAUNCH_SAMPLES";

/// Asks for the figures that are wall clocks, which are otherwise measured and not judged.
///
/// **`doc/questions/Q29`'s option 2, which the owner asked for together with option 1.** The
/// figures with no clock in them are properties of this program and are judged on any machine at
/// any load; the ones with a clock in them are claims about a machine, and this tree has had four
/// consecutive rounds in which the machine was not available to make such a claim about. So they
/// are asked for rather than assumed: `doc/todo/02` section 2 runs this gate without the variable
/// and gets the counted figures on every round in about two seconds, and `doc/verify.md` says to
/// run it *with* the variable when a round has the machine to itself.
///
/// **An environment variable rather than a flag** — the owner's own preference, stated in
/// `doc/questions/A28` about a different switch in this tree and taken as the house style here.
const CLOCK_FIGURES: &str = "PDFVIEWER_LAUNCH_CLOCKS";

/// Asks the cold arm's `open` children to keep their cores busy for [`WARM_SPIN`] first as well,
/// which the warm arm's always do.
///
/// **The warm arm warms by default, and the cold arm does not** (ADR 1621). A cold open is what a
/// person meets, so its bands are taken from a child that idled while it was spawned and read the
/// disk. A warm open is the open's own work with the disk taken out, a few tenths of a millisecond
/// — short enough to live its whole run at the clock an idle core wakes at, which on this
/// machine's governor is a quarter lower than a working one's (trap 110): ten runs on a quiet
/// machine read `bug1815476.pdf`'s warm open inside its band in ten of ten with the spin and in
/// five of ten without it. So the warm arm starts as every round of the turn gate does (ADR
/// 1577), and this variable is what asks the same of the cold arm, an instrument for whether a cold
/// figure that reads high is the idle clock or the program. The run says so at the top.
const WARM_CORES: &str = "PDFVIEWER_LAUNCH_WARM_CORES";

/// Forces XFA's read in every first-page child: a thread of its own, started beside the document
/// thread, that opens the file a second time and calls `pdf_model::xfa::merged`, its start and
/// end two milestones of the timeline (ADR 4119).
///
/// **An instrument, and the gate judges nothing while it is set.** Nothing on the launch path
/// reads a form's XFA (ADR 4120), so no band in `doc/checks/launch-path.toml` was taken with the
/// read in it; a run that forces it prints every figure and the read's place among the
/// milestones, which is the question it exists to answer: on a form whose read is heavy, does
/// it end before the device is up. The thread's second open holds the file as the gate's own open
/// does, read where its offsets point rather than whole, so what it adds to a figure is the
/// read's and not a second copy of the file's bytes.
const XFA_READ: &str = "PDFVIEWER_LAUNCH_XFA_READ";

/// How long a warmed child keeps its cores busy: `frame_cost::WARM_SPIN`'s thirty milliseconds,
/// which is what ADRs 1519 and 1556 measured with.
const WARM_SPIN: Duration = Duration::from_millis(30);

/// What a phase's name ends with when its child is to run with transparent huge pages off.
///
/// **Every row's `peak_anon_mib` is taken in such a child, one beside the row's first-page
/// children, and it is the state of the machine pinned rather than sensed** (ADR 1902, trap 34).
/// Where `/sys/kernel/mm/transparent_hugepage/enabled` is `always`, the first fault in an aligned
/// two-mebibyte range of a large anonymous mapping maps the whole range, however little of it is
/// touched — but only where the buddy allocator has a free two-mebibyte block at that moment, and
/// only for the ranges a mapping's placement happens to align. Both are the machine's: the same
/// binary's `PDF20_AN001-BPC.pdf` first page reached two huge pages in some children and three in
/// others with every block free, 19.4 to 20.9 MiB, and none when a neighbour's build had spent
/// the blocks, 17.5 to 18.3 — the figure fell under its floor on a tree that had not moved it.
/// No reading can decline the first of the two, because no fault fell back, so a decline-shaped
/// guard would have judged the 19.4. With the pages off, the child reads what it touched.
///
/// The first-page children keep the machine's huge pages, because every clock figure is what a
/// person's launch meets, and they print their own allocation beside this one, unbanded.
const SMALL_PAGES: &str = "+small-pages";

/// What a phase's name ends with when its child is to find every driver's on-disk shader cache
/// empty (review 2309's P10, ADR 6237).
///
/// **Every other figure here is taken with the driver's cache warm**, because the gate's own
/// earlier children filled it: Mesa keeps each pipeline it compiled under the user's cache
/// directory, and a second launch reads it back instead of compiling. The launch after an
/// install, or after a driver update changes the cache's key, compiles every pipeline page one
/// asks for, and until this suffix no figure was that launch. The child is given a directory of
/// its own that is empty when it starts, under each variable a driver reads its cache's place
/// from ([`SHADER_CACHE_VARIABLES`]), and the directory is removed when the child has ended.
///
/// **And it is judged only where the driver wrote into it**: a driver that ignored all three
/// variables read its warm cache, and its figure is a warm one wearing the cold one's name, so
/// [`run_child`] reports what was written as `shader_cache_written_kib` and the gate prints such a
/// figure without judging it.
const COLD_SHADERS: &str = "+cold-shaders";

/// The variables a driver reads its on-disk shader cache's directory from, every one pointed at
/// the [`COLD_SHADERS`] child's empty directory.
///
/// - `MESA_SHADER_CACHE_DIR`: Mesa's disk cache, which RADV, `lavapipe`, `llvmpipe` and
///   `radeonsi` share — on the server VM the `mesa_shader_cache_db` under the user's cache.
/// - `XDG_CACHE_HOME`: where that cache goes when the first is unset, and where RADV keeps
///   `radv_builtin_shaders`, its meta shaders, which it does not put under the first.
/// - `__GL_SHADER_DISK_CACHE_PATH`: the NVIDIA driver's, which reads neither.
///
/// No variable is unset in the other children, so a person's own setting of any of them is what
/// the warm figures meet, as it is what their launch meets.
const SHADER_CACHE_VARIABLES: [&str; 3] = [
    "MESA_SHADER_CACHE_DIR",
    "XDG_CACHE_HOME",
    "__GL_SHADER_DISK_CACHE_PATH",
];

/// The viewport every figure here is measured at, in device pixels at scale 1.0.
///
/// Stated rather than derived: a page-turn latency is a function of how many pixels are drawn,
/// so a gate that took the machine's screen size would compare two different questions on two
/// machines. This is a window a person would have.
const VIEWPORT: (u32, u32) = (1600, 1000);

/// The window `quorra` opens, in logical pixels, which is what the counted first frame is given.
///
/// **Not [`VIEWPORT`], and on purpose**: the clocks above ask a question about a window a person
/// would have, while [`phase_count_first_frame`] counts the sequence the program runs, and the
/// program's first `Resize` is its window's default inner size (`quorra/window.rs`'s
/// `with_inner_size`, 800 × 1000 logical), less the panel Table 29's `/PageMode` opened. The size
/// is the program's choice, argued by ADR 3105; the figure follows it.
const WINDOW: (u32, u32) = (800, 1000);

/// The device scale the counted first frame's `Resize` states: 1.0, the scale every figure of
/// this gate is taken at, under which [`WINDOW`]'s logical pixels are its device pixels. A window
/// on a display of another scale is told `winit`'s `scale_factor`, and would count a different
/// number of pixels' arrangement; the gate states one (ADR 2944).
const WINDOW_SCALE: f32 = 1.0;

/// How many pages a page-turn sample turns.
///
/// Five, because five arrow keys is what every by-hand launch measurement in `doc/performance.md`
/// uses, and a figure comparable with the ones already written down is worth more than a rounder
/// number.
const TURNS: usize = 5;

/// How many fresh processes each figure is the minimum of.
///
/// **A minimum rather than a mean, because contention adds time and never removes it**: the
/// fastest of several is the closest thing to a quiet measurement that a machine running three
/// other rounds can produce, and a run fails only if every one of the samples was slow. Fresh
/// processes rather than repetitions inside one, because that is what makes each sample an
/// independent draw — and because three of these figures are about a process's own start.
///
/// **Nine is a choice with a cost beside it rather than a derivation, and it says so.** This
/// began at five and was raised when the spread had to come down; what actually took the spread
/// down — from 100–400% to 0.6–22% — was the pinning in [`the_performance_cores`], measured, and
/// no controlled comparison of five samples against nine was run beside it. Nine is kept because
/// the whole gate still costs about six seconds, which is not a number worth tuning against
/// (ADR 0884).
const SAMPLES: usize = 9;

/// The program that counts the launch's live heap: `viewer-ui`'s example of that name, a binary of
/// its own because the counting allocator is a binary's global allocator, and in this one it would
/// be in every instruction count and clock the gate takes (ADR 4533).
const HEAP_PROGRAM: &str = "launch_heap";

/// How many [`HEAP_PROGRAM`] children each row's [`Row::peak_heap_mib`] is the median of.
const HEAP_SAMPLES: usize = 5;

/// Bytes in a mebibyte, for the heap counts [`HEAP_PROGRAM`] prints in bytes.
const MIB: f64 = 1024.0 * 1024.0;

/// How many memory children each row's [`Row::peak_anon_mib`] is the median of.
///
/// **Each child's own device is subtracted, and the figure is the median of nine differences**
/// (ADR 3957). The device's share was once the median of nine children that only brought a device
/// up, subtracted from one first-page child. That median moved as a block between runs — on the
/// train of 2026-11-27 all nine read 11.4 to 12.0 MiB against 12.7 to 13.2 before it — and three
/// rows went outside together while their first pages read what they always read (review 2346,
/// Q01). So each memory child brings its device up first and reads its high-water there (phase
/// `first-page-device-first`), and the row's figure is the median of what nine such children
/// allocated beyond their own devices. Over six runs of six rows on the server VM, that median's
/// run-to-run spread was 0.29 to 0.86 MiB, every reading inside its band, where one child less a
/// separate median spread 0.49 to 7.93 and put `PDF20_AN001-BPC.pdf` 0.09 MiB under its top edge.
/// Nine for the same reason [`SAMPLES`] is nine, and with the same cost written beside it: about
/// half a second a child, so a few seconds a row.
const MEMORY_SAMPLES: usize = 9;

/// How much of a figure may be time its thread spent waiting for a processor before the figure
/// is declined rather than corrected.
///
/// **`doc/questions/Q29`'s option 1, answered with a count instead of an afternoon.** That option
/// asked for a band on a busy probe so that a loaded run declines instead of failing, and said
/// the derivation needed ten minutes of an idle machine — which four rounds in a row did not get.
/// The kernel counts the contention exactly, per thread, so no band is needed: [`corrected`]
/// takes the wait off the figure, and where the wait was more than this share of the elapsed time
/// the sample is declined outright, because a thread preempted that heavily also came back to
/// caches and a branch predictor somebody else had used, and *that* part cannot be subtracted.
///
/// A tenth, which is a dimensionless choice rather than a measured one and says so. What decided
/// the order of magnitude: over fifteen consecutive warm opens on a loaded machine, fourteen
/// waited for nothing at all and one waited for 72% of its own elapsed time (ADR 0916). There is
/// no observed population between those two, so anything from a few per cent to a half would
/// separate the same samples.
const WAITED_SHARE: f64 = 0.10;

/// How far under its floor a warm open may read and still be printed rather than failed, as a
/// share of the floor — and only where the same row's counted open held (ADR 2667 §5).
///
/// **A warm open is a processor figure of one to two milliseconds, and a quieter minute than the
/// band's runs reads under its floor.** On the server VM the band's runs were taken at a one-minute
/// load of 15 to 25 from another account, and three of ten gate runs then put one warm open 4 to
/// 8 % under its floor, a different row each time, each with its row's bytes, read calls and
/// instruction count inside: the open did all its work and the machine was quicker. A floor that
/// fires on three runs in ten is a floor whose red is not read. What a floor is still for is a
/// clock that stopped before the work did, which no counted figure sees; such a reading is far
/// under, so a reading more than this share under the floor still fails. The share is the band
/// rule's own lower margin (`smallest × 0.85`), so the furthest a warm open can read and pass is
/// what a band taken with that reading among its runs would have allowed.
const QUICKER_THAN_ITS_FLOOR: f64 = 0.85;

/// The figures that say an open did all of its work, judged in the same run as its warm open.
const THE_OPENS_WORK: [&str; 3] = ["open_kinstructions", "read_kib", "read_calls"];

/// How many times a figure taken above [`the_load_ceiling`] is re-taken before it is declined.
///
/// **Three, and the reason repeating helps at all is that the ceiling's quantity lags.** The
/// one-minute load average decays over a minute while a figure here is milliseconds, so an average
/// still above the ceiling can describe a machine a neighbour's build left free seconds ago;
/// re-taking the figure is how that is found out, and it costs one more round of [`SAMPLES`]
/// children per attempt. What it cannot do is wait out a machine that is genuinely busy, which is
/// why there is a small number of attempts and then a figure that says so rather than a figure
/// that quietly passes.
///
/// A dimensionless choice rather than a measured one, and it says so: what decides it is that the
/// whole gate costs about six seconds, so three attempts on a figure is a cost nobody notices and
/// thirty would make this the gate a round declines to run — which is the thing it is here to stop.
const LOAD_ATTEMPTS: usize = 3;

/// How many times the calibration probe repeats inside its child.
///
/// Fifty passes of a millisecond and a half — a tenth of a second — of which the quickest is
/// kept, so that a scheduling hiccup inside one child cannot make the machine look busy. The
/// *core* lottery is not what this is for: the child is pinned like every other, which is why
/// the probe's own spread over sixteen consecutive quiet runs is under a percent.
const CALIBRATION_PASSES: usize = 50;

/// The repository root, from this crate's manifest directory.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every machine's clock bands merge into the band file and the result parses — read without
/// measuring anything, so it runs in every workspace test run, on a machine whose own bands are
/// not among them as well (ADR 2662).
#[test]
fn every_machine_s_clock_bands_merge_and_parse() {
    let root = root();
    let dirs = machine_bands::machine_dirs(&root);
    assert!(!dirs.is_empty(), "doc/checks/machines holds no machine");
    for dir in dirs {
        let text = match machine_bands::for_dir(&root, "launch-path", &dir) {
            Ok(text) => text,
            Err(complaint) => panic!("{complaint}"),
        };
        if let Err(complaint) = parse(&text) {
            panic!("{}: {complaint}", dir.display());
        }
    }
}

/// **The signed form's page-one memory is judged by the bytes the program holds** (ADR 10076,
/// `doc/questions/A2689`): the figure beside it follows the driver's allocation from child to child,
/// so that row prints it, and every other row still judges both.
#[test]
fn the_signed_form_s_memory_is_judged_by_its_heap() {
    let root = root();
    let checks: Vec<Check> = machine_bands::machine_dirs(&root)
        .iter()
        .filter_map(|dir| machine_bands::for_dir(&root, "launch-path", dir).ok())
        .filter_map(|text| parse(&text).ok())
        .collect();
    assert!(!checks.is_empty(), "no machine's bands parse");
    for row in checks.iter().flat_map(|check| &check.documents) {
        let signed = row.path.ends_with("xfa_filled_imm1344e.pdf");
        assert_eq!(
            matches!(row.peak_anon_mib, Pin::Nothing),
            signed,
            "{}",
            row.path
        );
        assert!(matches!(row.peak_heap_mib, Pin::Within(_)), "{}", row.path);
    }
}

/// **A clock band whose figure no child answered with is named** (review 3263's C04, ADR 9943), so
/// that its row goes to the day's record as not judged: a driver that wrote no shader where it was
/// pointed, a document that is not here, a child that failed. A figure that was taken is not, and
/// neither is a band stated `none` nor a count.
#[test]
fn a_clock_figure_that_was_not_taken_is_named() {
    let root = root();
    let dirs = machine_bands::machine_dirs(&root);
    // A machine whose device has a shader cache to empty, so that every kind of clock band is stated.
    let check = dirs
        .iter()
        .filter_map(|dir| machine_bands::for_dir(&root, "launch-path", dir).ok())
        .filter_map(|text| parse(&text).ok())
        .find(|check| check.cold_shaders_first_page_ms.is_some())
        .expect("a machine's bands state one");
    let named = |judged: &[(String, Judged)]| -> Vec<(String, &'static str)> {
        clock_figures_not_taken(&check, judged)
            .into_iter()
            .map(|(what, key, _)| (what, key))
            .collect()
    };
    let every = named(&[]);
    assert!(
        every.iter().all(|(_, key)| key.ends_with("_ms")),
        "{every:?}"
    );
    let wanted = [
        (
            "page one of the calibration document, its shader cache empty",
            "cold_shaders_first_page_ms",
        ),
        ("doc/PDF20_AN001-BPC.pdf: the warm open", "warm_open_ms"),
        (
            "doc/pdf.js/test/pdfs/opt_demo.pdf: starting the script worker",
            "script_spawn_ms",
        ),
    ];
    for (what, key) in wanted {
        assert!(every.contains(&(what.to_owned(), key)), "{what}: {every:?}");
    }
    let mut taken = Vec::new();
    // Counted as steady, so that it is remembered by a run no clock was asked of.
    band_it(
        &mut taken,
        "the graphics device".to_owned(),
        "bring_up_ms",
        50.0,
        check.bring_up_ms.map_or(Pin::Nothing, Pin::Within),
        true,
        Sample {
            fields: &Vec::new(),
            waited: None,
        },
    );
    let mut left = every;
    left.retain(|(_, key)| *key != "bring_up_ms");
    assert_eq!(named(&taken), left);
}

/// A row stating one figure twice is refused, naming the second line, rather than read with the
/// second band in place of the first (review 2346, Q05).
#[test]
fn a_figure_stated_twice_in_one_row_is_refused_by_its_line() {
    let text = "[[document]]\npath = \"a.pdf\"\nwarm_open_ms = 1.0 .. 2.0\n\
                warm_open_ms = 3.0 .. 4.0\n";
    let complaint = parse(text).expect_err("a key stated twice");
    assert!(
        complaint.starts_with("line 4 states `warm_open_ms` a second time"),
        "{complaint}"
    );
    // The same key in the next row is that row's own.
    let two_rows = "[[document]]\nwarm_open_ms = 1.0 .. 2.0\n[[document]]\n\
                    warm_open_ms = 1.0 .. 2.0\n";
    if let Err(complaint) = parse(two_rows) {
        assert!(!complaint.contains("a second time"), "{complaint}");
    }
}

/// A counted child's `measured` line — the script stage's example prints the same shape — read into
/// its `key=number` fields.
fn stage_said(line: &str) -> HashMap<String, f64> {
    line.split_whitespace()
        .filter_map(|piece| piece.split_once('='))
        .filter_map(|(key, value)| Some((key.to_owned(), value.parse::<f64>().ok()?)))
        .collect()
}

/// **A counted script stage whose first run did not finish fails the gate on a line the gate's
/// filter keeps, naming the row** (ADR 4730). Four runs exited 101 with "0 outside" because this
/// reason reached only the panic's message, which `tools/state.sh launch` drops.
#[test]
fn a_script_stage_that_did_not_finish_is_named_on_a_report_line() {
    let path = "doc/pdf.js/test/pdfs/bug1815476.pdf";
    let reading = read_counted_stage(
        path,
        &stage_said("measured pages=1 runs=3 finished=0"),
        true,
    );
    let StageReading::Complaint(complaint) = reading else {
        panic!("a first run that did not finish was read as {reading:?}");
    };
    let line = failure_line(&complaint);
    assert!(
        line.starts_with("launch-path: "),
        "the filter drops {line:?}"
    );
    assert!(line.contains(path), "{line:?} does not name the row");
    assert!(line.contains("did not finish"), "{line:?} does not say why");
}

/// The other readings of the same line: a finished run is the figure, a banded row that ran no
/// script is a complaint, and an unbanded one is nothing to judge (trap 16).
#[test]
fn a_counted_script_stage_is_read_by_what_its_run_did() {
    let path = "row.pdf";
    assert_eq!(
        read_counted_stage(
            path,
            &stage_said("measured pages=1 runs=2 finished=1"),
            true
        ),
        StageReading::Counts
    );
    assert_eq!(
        read_counted_stage(
            path,
            &stage_said("measured pages=1 runs=0 finished=0"),
            false
        ),
        StageReading::RanNothing
    );
    assert!(matches!(
        read_counted_stage(path, &stage_said("measured pages=1 runs=0 finished=0"), true),
        StageReading::Complaint(complaint) if complaint.contains("ran no script")
    ));
    // A line with no `finished` at all is a run that did not say it finished.
    assert!(matches!(
        read_counted_stage(path, &stage_said("measured pages=1 runs=1"), true),
        StageReading::Complaint(_)
    ));
}

/// A reason written over several lines reaches the report as one, so that the filter, which keeps
/// lines, keeps all of it.
#[test]
fn a_reason_over_several_lines_is_one_report_line() {
    let line = failure_line("row.pdf: the counted open said nothing:\n  exit status: 1");
    assert_eq!(
        line,
        "launch-path: FAILED row.pdf: the counted open said nothing: / exit status: 1"
    );
}

// ---------------------------------------------------------------------------------------------
// The child: one process, one phase, one line of numbers.
// ---------------------------------------------------------------------------------------------

/// The process's resident high-water mark in kibibytes, off `/proc/self/status`.
///
/// A high-water mark rather than a sample, because the kernel keeps it across frees and it does
/// not move with the machine's load — `examples/open_cost` and `examples/confined_peak` quote it
/// for the same reason. `None` where there is no `/proc`, which is every platform but Linux.
fn peak_resident_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .trim()
        .trim_end_matches(" kB")
        .parse()
        .ok()
}

/// How many kibibytes of this process's resident set are pages of a *file*, off
/// `/proc/self/smaps_rollup`.
///
/// **The other half of a high-water mark, and the half nothing in this program decides.**
/// `Rss - Anonymous` is every resident page that came from a mapped file — the shared objects
/// the dynamic loader and the Vulkan loader brought in, and this binary's own text. ADR 0910
/// measured what that is worth here: a process that brings the graphics device up and does
/// nothing else has a 108 MiB high-water of which **97 MiB is file-backed**, 52 of those in
/// `libLLVM.so` — which `libvulkan_radeon.so` links directly — and 26 in `libgallium.so`, which
/// comes in with `libEGL_mesa.so`. `libLLVM.so` is 163 MiB on disk, so what that 52 measures is
/// how much of it the kernel happened to keep.
///
/// How many of those pages are resident is the kernel's decision rather than ours: a fault on a
/// mapping whose pages are already in the page cache maps a whole fault-around window, and a
/// fault on one that has been evicted maps a single page. Measured by evicting the two libraries
/// above and nothing else, the same binary's high-water fell from 108.4 MiB to 81.2 MiB — 25% —
/// while its *anonymous* total moved by 30 KiB. ADR 0910.
///
/// Read before [`peak_resident_kib`] by every caller, so that the figure subtracted from a
/// high-water is one this process had already reached.
fn mapped_resident_kib() -> Option<u64> {
    let rollup = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    Some(rollup_kib(&rollup, "Rss:")?.saturating_sub(rollup_kib(&rollup, "Anonymous:")?))
}

/// How many kibibytes of this process's resident set are anonymous *now*, off
/// `/proc/self/smaps_rollup`: what an open child holds just before its open (ADR 4055).
///
/// **The rollup's count, and not `VmHWM` less [`mapped_resident_kib`]**, because the kernel
/// keeps a process's resident total in per-processor counters and `VmHWM` reads them as they
/// stand, while the rollup walks the page tables. Read that way, the figure before the open
/// moved by 64 KiB between three children of one binary whose high-water read the same to the
/// kibibyte; the rollup's moved by a page only where the high-water moved by the same page.
fn anonymous_resident_kib() -> Option<u64> {
    let rollup = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    rollup_kib(&rollup, "Anonymous:")
}

/// One `key: N kB` line of a `smaps_rollup`, in kibibytes.
fn rollup_kib(rollup: &str, key: &str) -> Option<u64> {
    rollup
        .lines()
        .find_map(|line| line.strip_prefix(key))?
        .trim()
        .trim_end_matches(" kB")
        .parse::<u64>()
        .ok()
}

/// Turns this process's transparent huge pages off for every fault after this one, which is the
/// state [`SMALL_PAGES`] asks for: `prctl(PR_SET_THP_DISABLE)`, which the kernel keeps on the
/// process's address space, so it reaches the mappings made before it as well as after.
#[cfg(target_os = "linux")]
fn small_pages() -> Result<(), String> {
    rustix::thread::disable_transparent_huge_pages(true).map_err(|error| error.to_string())
}

/// Whether this process's huge pages are off, as the child prints it: `1`, `0`, or `-` where the
/// kernel will not say. The parent refuses a small-pages figure that does not read `1`, so that
/// a child which ran with the machine's pages cannot pass for one that did not (trap 13).
#[cfg(target_os = "linux")]
fn small_pages_are_on() -> String {
    rustix::thread::transparent_huge_pages_are_disabled()
        .map_or_else(|_| "-".to_owned(), |off| u8::from(off).to_string())
}

/// No transparent huge pages off Linux, so every page is a small one.
#[cfg(not(target_os = "linux"))]
fn small_pages_are_on() -> String {
    "1".to_owned()
}

/// How long this thread has been on a processor and how long it has waited for one, in
/// nanoseconds — the first two fields of `/proc/thread-self/schedstat`.
///
/// **The second is the part of a wall clock that belongs to somebody else, and the kernel counts
/// it exactly.** Elapsed time is three things: the thread running, the thread blocked on
/// something it asked for, and the thread *ready to run with a processor somebody else had*.
/// `sched_info.run_delay` is the third, accumulated in nanoseconds at every wakeup — a count of
/// what happened to this figure rather than an estimate taken beside it.
///
/// `/proc/thread-self/` rather than `/proc/self/`, and the difference is the whole measurement:
/// `/proc/self/` is the thread *group leader*, libtest runs a test on a thread of its own, and
/// the leader is asleep in a join for the whole of every phase — so it reads zero however busy
/// the machine is. Measured both ways before this was written.
///
/// `None` where there is no `/proc`, which is every platform but Linux, and on a kernel built
/// without `CONFIG_SCHED_INFO`, where the fields are absent.
fn scheduling() -> Option<(u64, u64)> {
    let line = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let mut fields = line.split_whitespace();
    let on_cpu = fields.next()?.parse().ok()?;
    let waiting = fields.next()?.parse().ok()?;
    Some((on_cpu, waiting))
}

/// One phase's elapsed time less the time it spent waiting for a processor, then the elapsed time
/// and the wait themselves — the three numbers every clock figure here is printed as.
///
/// **The subtraction is the memory high-water's in another unit (ADRs 0910, 0916).** Nine tenths
/// of a memory high-water was found to be resident pages of somebody else's shared libraries, and
/// `VmHWM - mapped` is banded in its place; this takes the same step on a clock, on
/// the same argument — a gate should band a quantity that does not contain the mechanism that
/// moves it.
///
/// On a machine with nothing else on it the wait is zero and the figure is exactly what it was,
/// which is why the bands derived before this change still hold. Under a neighbour it is the
/// whole of an excursion: over fifteen consecutive warm opens of the five-page document,
/// fourteen read 0.97 to 1.08 ms with a wait of zero and one read 3.947 ms with a wait of 2.825
/// (ADR 0916).
///
/// **What it cannot remove is the other half, and no clock can.** A neighbour that shares a core
/// rather than queueing for one makes the same instructions take longer and leaves nothing here
/// to subtract: under eight spinning processes on exactly the eight CPUs these children are
/// pinned to, a warm open rose 43% with this wait at exactly zero in all twenty samples. That is
/// what the calibration probes decline on, and what `open_instructions` counts around.
fn corrected(
    elapsed: f64,
    before: Option<(u64, u64)>,
    after: Option<(u64, u64)>,
) -> (String, String, String) {
    let waited = match (before, after) {
        (Some((_, before)), Some((_, after))) => {
            // Integer nanoseconds to milliseconds: `u64` is exact in `f64` far above any wait a
            // process of this length can accumulate.
            #[expect(
                clippy::cast_precision_loss,
                reason = "a nanosecond count of a phase measured in milliseconds; f64 is exact                           to 2^53 and this is bounded by the phase"
            )]
            Some(after.saturating_sub(before) as f64 / 1e6)
        }
        _ => None,
    };
    let judged = elapsed - waited.unwrap_or(0.0);
    (
        format!("{judged:.3}"),
        format!("{elapsed:.3}"),
        waited.map_or_else(|| "-".to_owned(), |value| format!("{value:.3}")),
    )
}

/// One counter of `/proc/self/io`.
fn io_counter(key: &str) -> Option<u64> {
    let io = std::fs::read_to_string("/proc/self/io").ok()?;
    io.lines()
        .find_map(|line| line.strip_prefix(key))?
        .trim()
        .parse()
        .ok()
}

/// How many bytes this process has had returned by a read, off `/proc/self/io`.
///
/// `rchar` rather than `read_bytes`: the second counts what actually reached the block layer,
/// which is zero for a file in the page cache and is therefore a measurement of the cache rather
/// than of the reader. What principle 2's "not the whole file" claims is about how much the
/// reader *asked for*, and that is this.
fn read_chars() -> Option<u64> {
    io_counter("rchar:")
}

/// How many read calls the process has made, off `/proc/self/io`.
///
/// **The other counted half of a cold open (ADR 0917).** A cold open's elapsed time
/// is the program's work plus one round trip to the disk *for each read that misses the page
/// cache*, and the second term is the machine's rather than this program's — it is what moved
/// this gate's smallest rows out of band on afternoons when nothing else had. What belongs to
/// the program is **how many trips it makes**, and `syscr` counts them exactly: a change that
/// read the same bytes in ten times as many calls would cost a cold open ten round trips and
/// would show here as a number, on any machine, with no disk in the claim.
///
/// Beside [`read_chars`], which is the bytes: §7.5's "reads the trailer and the objects page one
/// needs" is a claim about both.
fn read_calls() -> Option<u64> {
    io_counter("syscr:")
}

/// The adapter's carve-out as this process's device found it: how large it is, what the
/// adapter's clients hold of it, and what this process asked to be placed there and was (ADR 1891).
///
/// **The guard `bring_up_ms` and `first_page_ms` need, made of what moves them** (trap 34). On
/// an integrated adapter the carve-out is a fixed reservation of system memory — 512 MiB here —
/// that every client shares, and `wgpu`'s first device-local block is 128 MiB. Where the
/// desktop holds most of it, the kernel places that block in system memory instead and clears
/// its pages inside `request_device`, which is what moved bring-up from 1–2 ms of that call to
/// 7–11 (ADR 1872). The calibration probe cannot see it, because it is no processor's state; the
/// load average cannot either. What can is the process's own placement: the kernel's per-client
/// counters, `/proc/self/fdinfo`, say how much the device asked to be in the carve-out
/// (`amd-requested-vram`) and how much is (`drm-memory-vram`), and the adapter's own
/// `mem_info_vram_used` says what every client holds. So the reading is the figure's own child,
/// after its work, about the one resource the work was slowed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CarveOut {
    /// The carve-out's size, `mem_info_vram_total`, in kibibytes.
    total: u64,
    /// What every client of the adapter holds of it, this process included, `mem_info_vram_used`.
    used: u64,
    /// What this process's clients asked to be placed in it, `amd-requested-vram` summed.
    asked: u64,
    /// What of that the kernel placed in it, `drm-memory-vram` summed.
    placed: u64,
}

impl CarveOut {
    /// What the adapter's other clients hold of the carve-out: everything held, less this
    /// process's own placement.
    fn others_kib(self) -> u64 {
        self.used.saturating_sub(self.placed)
    }

    /// **Whether the carve-out had room for this device**: every kibibyte it asked to be placed
    /// there was. A shortfall of any size is a block the kernel put in system memory and cleared
    /// inside the call that asked for it — ADR 1872's mechanism — and a threshold on the others'
    /// occupancy would be a guess at the block size, which `wgpu`'s memory hints choose.
    fn had_room(self) -> bool {
        self.placed >= self.asked
    }

    /// The reading as a phrase a line of the report carries.
    fn phrase(self) -> String {
        let mib = |kib: u64| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a memory size in kibibytes; f64 is exact to 2^53"
            )]
            let kib = kib as f64;
            kib / 1024.0
        };
        format!(
            "the carve-out {:.0} MiB, {:.0} MiB of it held by others, the device asked {:.1} MiB \
             of it and was placed {:.1}{}",
            mib(self.total),
            mib(self.others_kib()),
            mib(self.asked),
            mib(self.placed),
            if self.had_room() {
                ""
            } else {
                " — no room, so the rest went to system memory"
            }
        )
    }

    /// The four fields a child prints it as.
    fn fields(reading: Option<Self>) -> [(&'static str, String); 4] {
        [
            ("carve_out_kib", or_absent(reading.map(|it| it.total))),
            ("carve_out_used_kib", or_absent(reading.map(|it| it.used))),
            ("vram_asked_kib", or_absent(reading.map(|it| it.asked))),
            ("vram_placed_kib", or_absent(reading.map(|it| it.placed))),
        ]
    }

    /// The reading a child printed, or `None` where it printed `-` for any of the four.
    fn of(fields: &Fields) -> Option<Self> {
        let kib = |key: &str| -> Option<u64> {
            fields
                .iter()
                .find(|(name, _)| name == key)
                .and_then(|(_, value)| value.parse().ok())
        };
        Some(Self {
            total: kib("carve_out_kib")?,
            used: kib("carve_out_used_kib")?,
            asked: kib("vram_asked_kib")?,
            placed: kib("vram_placed_kib")?,
        })
    }
}

/// A size as the kernel's DRM usage statistics print it, in kibibytes: a number and `KiB`,
/// `MiB` or `GiB`, or a bare number of bytes (the kernel's `drm-usage-stats` document).
fn usage_stat_kib(value: &str) -> Option<u64> {
    let mut words = value.split_whitespace();
    let number: u64 = words.next()?.parse().ok()?;
    let kib = match words.next() {
        None => number / 1024,
        Some("KiB") => number,
        Some("MiB") => number.checked_mul(1 << 10)?,
        Some("GiB") => number.checked_mul(1 << 20)?,
        Some(_) => return None,
    };
    words.next().is_none().then_some(kib)
}

/// One DRM client's entry of `/proc/self/fdinfo`: its id, its adapter's PCI address, what it
/// asked of the carve-out and what was placed there, or `None` for any other descriptor.
fn drm_client(fdinfo: &str) -> Option<(String, String, u64, u64)> {
    let value = |key: &str| {
        fdinfo.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.trim() == key).then(|| value.trim())
        })
    };
    let placed = value("drm-memory-vram").or_else(|| value("drm-resident-vram"))?;
    Some((
        value("drm-client-id")?.to_owned(),
        value("drm-pdev")?.to_owned(),
        usage_stat_kib(value("amd-requested-vram")?)?,
        usage_stat_kib(placed)?,
    ))
}

/// This process's reading of its adapter's carve-out, taken now; see [`CarveOut`].
///
/// `None` where the process holds no DRM client that reports a request — a software
/// rasteriser, a driver other than `amdgpu`, a platform without `/proc` — or the adapter has no
/// `mem_info_vram_*`, and a figure with no reading is judged as it was before there was one.
/// Two descriptors of one client are one client (`drm-client-id`), and where clients of more
/// than one adapter are open the reading is of the adapter the most was asked of.
fn carve_out_now() -> Option<CarveOut> {
    let mut clients: Vec<(String, String, u64, u64)> = Vec::new();
    for entry in std::fs::read_dir("/proc/self/fdinfo").ok()?.flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        if let Some(client) = drm_client(&text)
            && !clients.iter().any(|known| known.0 == client.0)
        {
            clients.push(client);
        }
    }
    let asked_of = |pdev: &str| -> u64 {
        clients
            .iter()
            .filter(|client| client.1 == pdev)
            .map(|client| client.2)
            .sum()
    };
    let pdev = clients
        .iter()
        .map(|client| client.1.as_str())
        .max_by_key(|pdev| asked_of(pdev))?
        .to_owned();
    let placed = clients
        .iter()
        .filter(|client| client.1 == pdev)
        .map(|client| client.3)
        .sum();
    let sysfs = |name: &str| -> Option<u64> {
        let path = format!("/sys/bus/pci/devices/{pdev}/{name}");
        let bytes: u64 = std::fs::read_to_string(path).ok()?.trim().parse().ok()?;
        Some(bytes / 1024)
    };
    Some(CarveOut {
        total: sysfs("mem_info_vram_total")?,
        used: sysfs("mem_info_vram_used")?,
        asked: asked_of(&pdev),
        placed,
    })
}

/// Milliseconds since `began`.
fn ms(began: Instant) -> f64 {
    began.elapsed().as_secs_f64() * 1e3
}

/// Gives the viewer a viewport and draws whatever it asks for, once.
///
/// Returns the page's command count and its pixel count, which are the witnesses that the work
/// happened: a band on a duration that fell because nothing was drawn would otherwise read as an
/// improvement (trap 27 — an assertion is only as good as what it excludes).
fn draw_one(
    viewer: &mut Seat,
    backend: &mut QuorraRasterizer,
    command: Command,
) -> Option<(usize, usize)> {
    draw_one_timed(viewer, backend, command).map(|drawn| (drawn.commands, drawn.pixels))
}

/// How long before this phase began its process was spawned, in milliseconds, where the parent
/// said when.
///
/// The system clock on both sides, because an `Instant` does not cross a process boundary; a
/// clock stepped between the two would show as a figure out of all proportion, which is why it
/// is printed on the timeline and judged nowhere.
fn spawned_before(began: Instant) -> Option<f64> {
    let spawned: u128 = std::env::var(SPAWNED).ok()?.parse().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let before_now = now.checked_sub(spawned)?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "nanoseconds of one process's start, far inside an f64's exact range"
    )]
    let before_now = before_now as f64 / 1e6;
    Some(before_now - ms(began))
}

/// The document this child was told to open.
fn document_of_the_child() -> PathBuf {
    let Ok(path) = std::env::var(DOCUMENT_PATH) else {
        println!("failed no {DOCUMENT_PATH}");
        std::process::exit(1);
    };
    PathBuf::from(path)
}

/// Prints a phase's own fields with [`calibration_fields`]'s two after them.
///
/// Every phase but `calibrate` says it this way, so that a figure and the state of the machine
/// that produced it arrive on one line and cannot be paired wrongly by the parent.
fn measured_beside_the_machine(fields: &[(&str, String)]) {
    let mut all: Vec<(&str, String)> = fields.to_vec();
    all.push(("small_pages", small_pages_are_on()));
    all.extend(calibration_fields());
    measured(&all);
}

/// Prints one `key=value` line, which is the only thing a child says.
///
/// **The leading newline is load-bearing.** libtest prints `test launch_probe ... ` without one
/// and the test's own output continues that same line, so a parent looking for a line that
/// *starts with* the marker finds nothing — which is exactly what the first run of this gate did,
/// while a by-hand run with `2>&1` looked right because the child's stderr happened to break the
/// line for it. The parent slices from the marker rather than from the line's start for the same
/// reason, and the two together are belt and braces.
fn measured(fields: &[(&str, String)]) {
    let mut line = String::from("\nmeasured");
    for (key, value) in fields {
        line.push(' ');
        line.push_str(key);
        line.push('=');
        line.push_str(value);
    }
    println!("{line}");
}

/// What a figure's own wait for a processor reads, where there was one, as a phrase to append.
///
/// **Nothing at all where the wait was zero**, which is the ordinary case even under heavy load:
/// a figure of a millisecond or two is rarely preempted, because a freshly woken short task is
/// what this scheduler runs first. Printing `+0.000 ms waiting` on every line would bury the
/// samples where it is the whole story — one warm open in fifteen was measured at 3.947 ms of
/// which 2.825 was this (ADR 0916).
fn waiting(fields: &Fields, key: &str) -> String {
    match field(fields, key) {
        Some(waited) if waited > 0.0 => {
            format!(" ({waited:.3} ms of waiting for a processor already taken off)")
        }
        _ => String::new(),
    }
}

/// A number a child measured, or `-` where this platform does not offer it.
fn or_absent(value: Option<u64>) -> String {
    value.map_or_else(|| "-".to_owned(), |number| number.to_string())
}

/// Whether this run's `open` children warm the cores first; see [`WARM_CORES`].
fn cores_are_warmed() -> bool {
    std::env::var_os(WARM_CORES).is_some()
}

/// Keeps every core this process may run on busy for [`WARM_SPIN`], one thread a core, and
/// returns when all of them have stopped — `frame_cost::warm_the_cores`, for the reason
/// [`WARM_CORES`] gives.
fn warm_the_cores() {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let began = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| {
                let mut state = 1_u64;
                while began.elapsed() < WARM_SPIN {
                    for _ in 0..1_000 {
                        state = std::hint::black_box(
                            state
                                .wrapping_mul(6_364_136_223_846_793_005)
                                .wrapping_add(1),
                        );
                    }
                }
            });
        }
    });
}

/// **Phases `open` and `warm-open`**: what a launch pays before it has a window.
///
/// `warm` is the warm arm's child, which keeps its cores busy first (ADR 1621); the cold arm's
/// does only where [`WARM_CORES`] asks.
fn phase_open(warm: bool) {
    if warm || cores_are_warmed() {
        warm_the_cores();
    }
    let path = document_of_the_child();
    // What the process had allocated before the open, read before the read counters are, since
    // reading `/proc` is itself a read: the loader's private pages are in it (ADR 4055).
    let allocated_before = anonymous_resident_kib();
    let before = read_chars();
    let before_calls = read_calls();
    let scheduled = scheduling();
    let began = Instant::now();
    let (viewer, pages) = open_document(&path, None);
    let elapsed = ms(began);
    let waited = scheduling();
    drop(viewer);
    let read = match (read_chars(), before) {
        (Some(after), Some(before)) => Some(after.saturating_sub(before)),
        _ => None,
    };
    let calls = match (read_calls(), before_calls) {
        (Some(after), Some(before)) => Some(after.saturating_sub(before)),
        _ => None,
    };
    let (judged, wall, runq) = corrected(elapsed, scheduled, waited);
    measured_beside_the_machine(&[
        ("open_ms", judged),
        ("read_calls", or_absent(calls)),
        ("open_wall_ms", wall),
        ("open_runq_ms", runq),
        ("pages", pages.to_string()),
        ("read_bytes", or_absent(read)),
        ("mapped_kib", or_absent(mapped_resident_kib())),
        ("peak_kib", or_absent(peak_resident_kib())),
        ("before_anonymous_kib", or_absent(allocated_before)),
    ]);
}

/// **Phase `bring-up`**: the graphics device, in a process that has done nothing else.
///
/// One measurement per process, which is `examples/bring_up`'s rule and its reason: everything
/// here loads drivers, and a second device in the same process is measured with the loader
/// already warm.
fn phase_bring_up() {
    // The phase is a device section from here to its return: the lock is taken before the clock
    // starts, so no figure includes a wait for another process (ADR 2664).
    let _device_section = gpu_lock::Hold::unless_software("bring-up-phase");
    let scheduled = scheduling();
    let began = Instant::now();
    let backend = QuorraRasterizer::new_headless();
    let elapsed = ms(began);
    let waited = scheduling();
    let adapter = match backend {
        // **Named rather than counted**, because the number above is a claim about *this*
        // adapter: a machine that quietly fell back to a software rasteriser reports a bring-up
        // that is a different measurement wearing the same figure, which is precisely what
        // principle 2 means by a regression in adapter selection being "legible as itself".
        Ok(ref raster) => raster.adapter_description().replace(' ', "_"),
        Err(ref error) => {
            println!("failed no graphics device: {error}");
            std::process::exit(1);
        }
    };
    let (judged, wall, runq) = corrected(elapsed, scheduled, waited);
    let mut fields = vec![
        ("bring_up_ms", judged),
        ("bring_up_wall_ms", wall),
        ("bring_up_runq_ms", runq),
        ("adapter", adapter),
        ("mapped_kib", or_absent(mapped_resident_kib())),
        ("peak_kib", or_absent(peak_resident_kib())),
    ];
    if let Ok(ref raster) = backend {
        fields.extend(device_steps(raster));
    }
    // Read with the device up and nothing else done, so the placement is the device's own.
    fields.extend(CarveOut::fields(carve_out_now()));
    measured_beside_the_machine(&fields);
}

/// The device thread's own steps, as the child's fields: each one's duration as raster and the
/// host timed it, in milliseconds, and `-` for a step this host did not make (ADRs 1569, 1658).
///
/// They happen in this order and nothing else on the thread is between them but the device's
/// assembly — its pipeline store, the warm-up thread's spawn, a sampler and the timestamp query
/// sets — and the host's caches, which is what the printed remainder is.
fn device_steps(backend: &QuorraRasterizer) -> Vec<(&'static str, String)> {
    let ms = |duration: Duration| format!("{:.3}", duration.as_secs_f64() * 1e3);
    let (launch, device) = backend.startup();
    vec![
        (
            "device_wake_ms",
            launch.map_or_else(|| "-".to_owned(), |steps| ms(steps.render_node_wake)),
        ),
        (
            "device_nodes_woken",
            launch.map_or_else(
                || "-".to_owned(),
                |steps| steps.render_nodes_opened.to_string(),
            ),
        ),
        (
            "device_instance_ms",
            launch.map_or_else(|| "-".to_owned(), |steps| ms(steps.instance_creation)),
        ),
        (
            "device_check_ms",
            launch.map_or_else(|| "-".to_owned(), |steps| ms(steps.adapter_check)),
        ),
        ("device_adapter_ms", ms(device.adapter_selection)),
        ("device_request_ms", ms(device.device_creation)),
    ]
}

/// **Phase `first-page`**: process start to page one's pixels, the device on the critical path.
///
/// The two threads are `main`'s: the document opens on one while the graphics stack comes up on
/// the other, because "[r]eading a document depends on none of it" (`quorra.rs`). What stands
/// in for the window is nothing at all — see the module comment.
///
/// Then the script stage, after the clock: the open sequence a window's `Command::Presented`
/// runs, with the runner the viewer was handed before the open, and what its worker cost to start
/// and to answer its first run (ADR 1620).
///
/// **`device_first`** is phase `first-page-device-first`, the memory child's (ADR 3957): the
/// device is brought up before the document thread starts, and the child's anonymous high-water
/// is read between the two, so the device's own share is this process's own draw and not another
/// process's. Its clock figures are not the launch's and nothing judges them.
#[expect(
    clippy::too_many_lines,
    reason = "one launch in the order `quorra` runs it, two threads and a join, and every instant \
              on its timeline; a split would hand the instants across functions"
)]
fn phase_first_page(device_first: bool) {
    let path = document_of_the_child();
    let before = read_chars();
    // This thread's wait alone, and the document thread's is not in it — which under-corrects
    // rather than over-corrects, so a figure this leaves too large is never one that passes when
    // it should have failed.
    // The phase is a device section from here to its return, locked before its clock starts
    // (ADR 2664); the document thread's processor work inside it overlaps the bring-up by design.
    let _device_section = gpu_lock::Hold::unless_software("first-page-phase");
    let scheduled = scheduling();
    let began = Instant::now();
    let spawned = spawned_before(began);
    // `quorra.rs`'s document thread: the open, and then page one interpreted while the device is
    // still coming up (ADR 1531). Each of the two says when it finished, because the join says
    // only when the longer of the two threads did (ADR 1544).
    //
    // The viewer is handed a runner as a window at `on` hands it one, on every row: what a
    // reader who lets scripts run pays before page one is inside this figure, and the worker the
    // runner starts is not, because nothing starts it before the first trigger (ADR 1620).
    let bring_up = || match QuorraRasterizer::with_options(&render_raster::window_options()) {
        Ok(backend) => backend,
        Err(error) => {
            println!("failed no graphics device: {error}");
            std::process::exit(1);
        }
    };
    // The memory child's device, up before anything of the document exists, and what the
    // process had allocated once it was (ADR 3957).
    let device_before = device_first.then(|| {
        let backend = bring_up();
        let mapped = mapped_resident_kib();
        let peak = peak_resident_kib();
        (backend, mapped, peak)
    });
    let xfa_read = std::env::var_os(XFA_READ).map(|_| {
        let path = path.clone();
        std::thread::spawn(move || read_xfa_beside_the_open(&path))
    });
    let workers = Arc::new(KeptWorkers::default());
    let supplied = Arc::clone(&workers);
    let opening = std::thread::spawn(move || {
        let (mut viewer, pages) = open_document(&path, Some(supplied));
        let opened = Instant::now();
        viewer.anticipate().into_iter().for_each(drop);
        (viewer, pages, opened, Instant::now())
    });
    // A window's device, as `quorra`'s is: the compute lane compiles on raster's warm-up thread
    // once page one's frame is complete, and this figure is where a wait for it would show (ADR
    // 2354).
    let (mut backend, device_alone) = match device_before {
        Some((backend, mapped, peak)) => (backend, Some((mapped, peak))),
        None => (bring_up(), None),
    };
    let device = ms(began);
    let Ok((mut viewer, pages, opened, anticipated)) = opening.join() else {
        println!("failed the document thread panicked");
        std::process::exit(1);
    };
    let joined = ms(began);
    // `quorra`'s window does this at the join: what page one does not need — the outline and the
    // placed page tree — read on a thread of its own while this one draws (ADR 1543).
    let preparing = viewer.preparation().map(|preparation| {
        std::thread::spawn(move || {
            let prepared = preparation.run();
            (prepared, Instant::now())
        })
    });
    let drawn = draw_one_timed(
        &mut viewer,
        &mut backend,
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
    );
    let elapsed = ms(began);
    let waited = scheduling();
    // Asked the moment the clock stops: a worker started before page one's frame would be the
    // critical path waiting for one, which is the one thing the runner supplied above may not do.
    let spawned_before_frame = workers.spawns();
    // Where page one's device found its carve-out, read once the frame is drawn and before the
    // script stage allocates anything (ADR 1891).
    let carve_out = carve_out_now();
    // Read after the clock, off what the backend kept of the frame it just drew.
    let cost = frame_fields(&backend.last_frame(), backend.last_phases());
    let Some(Drawn {
        commands,
        pixels,
        asked,
        frame,
    }) = drawn
    else {
        println!("failed page one was not drawn");
        std::process::exit(1);
    };
    let since = |instant: Instant| instant.duration_since(began).as_secs_f64() * 1e3;
    let requested = since(asked);
    // Joined after the clock, as the preparation is: where it ended against the device is the
    // figure, and the join's wait is in none.
    let xfa_fields: Vec<(&str, String)> =
        xfa_read.map_or_else(Vec::new, |thread| match thread.join() {
            Ok(read) => vec![
                ("xfa_began_ms", format!("{:.3}", since(read.began))),
                ("xfa_ended_ms", format!("{:.3}", since(read.ended))),
                ("xfa_outcome", read.outcome),
            ],
            Err(_) => vec![("xfa_outcome", "the-thread-panicked".to_owned())],
        });
    // Joined after the clock has stopped, so that it is a line on the timeline and never part of
    // the figure; the answer is handed over as the window hands it over.
    let prepared = preparing
        .and_then(|thread| thread.join().ok())
        .map(|(prepared, at)| {
            viewer.prepared(prepared).into_iter().for_each(drop);
            since(at)
        });
    // Hashed after the clock, so that a change to the launch path can be shown to have drawn the
    // same frame — the first page's bytes, which a lever that moves work earlier must not move
    // (ADR 1531).
    let frame_hash = {
        use std::hash::{Hash as _, Hasher as _};
        let mut hasher = std::hash::DefaultHasher::new();
        frame.hash(&mut hasher);
        hasher.finish()
    };
    drop(frame);
    let read = match (read_chars(), before) {
        (Some(after), Some(before)) => Some(after.saturating_sub(before)),
        _ => None,
    };
    let (judged, wall, runq) = corrected(elapsed, scheduled, waited);
    let mut fields = vec![
        ("first_page_ms", judged),
        ("first_page_wall_ms", wall),
        ("first_page_runq_ms", runq),
        (
            "spawned_ms",
            spawned.map_or_else(|| "-".to_owned(), |at| format!("{at:.3}")),
        ),
        ("opened_ms", format!("{:.3}", since(opened))),
        ("anticipated_ms", format!("{:.3}", since(anticipated))),
        ("device_ms", format!("{device:.3}")),
        ("joined_ms", format!("{joined:.3}")),
        ("requested_ms", format!("{requested:.3}")),
        ("drawn_ms", format!("{elapsed:.3}")),
        (
            "prepared_ms",
            prepared.map_or_else(|| "-".to_owned(), |at| format!("{at:.3}")),
        ),
        ("frame_hash", format!("{frame_hash:016x}")),
        ("pages", pages.to_string()),
        ("commands", commands.to_string()),
        ("pixels", pixels.to_string()),
        ("read_bytes", or_absent(read)),
        ("mapped_kib", or_absent(mapped_resident_kib())),
        ("peak_kib", or_absent(peak_resident_kib())),
    ];
    fields.extend(xfa_fields);
    if let Some((mapped, peak)) = device_alone {
        fields.push(("device_mapped_kib", or_absent(mapped)));
        fields.push(("device_peak_kib", or_absent(peak)));
    }
    fields.extend(script_stage(
        &mut viewer,
        &workers,
        began,
        spawned_before_frame,
    ));
    fields.extend(cost.into_iter().chain(device_steps(&backend)));
    fields.extend(CarveOut::fields(carve_out));
    measured_beside_the_machine(&fields);
}

/// What [`XFA_READ`]'s thread did: when it began and ended, and what the read answered, in one
/// word because a child's line is words.
struct XfaRead {
    began: Instant,
    ended: Instant,
    outcome: String,
}

/// **XFA's read, forced, on a thread beside the document thread** (ADR 4119): the file opened a
/// second time and its resource read, parsed and merged (`pdf_model::xfa::merged`, XFA 3.3
/// chapter 4; ISO 32000-2 §12.7.9 and Annex K). The outcome says `nodes-<n>` for a Form DOM of `n`
/// nodes, `no-resource` for a document that states none, and why the read stopped otherwise.
fn read_xfa_beside_the_open(path: &Path) -> XfaRead {
    let began = Instant::now();
    let outcome = match FileBytes::on_disk(path) {
        Err(_) => "the-file-did-not-open".to_owned(),
        Ok(bytes) => match pdf_syntax::Document::open(bytes) {
            Err(_) => "the-document-did-not-open".to_owned(),
            Ok(document) => match pdf_model::xfa::merged(&document) {
                None => "no-resource".to_owned(),
                Some(Ok(form)) => format!("nodes-{}", form.len()),
                Some(Err(_)) => "the-merge-refused".to_owned(),
            },
        },
    };
    XfaRead {
        began,
        ended: Instant::now(),
        outcome,
    }
}

/// **The script stage, once every figure of the first-page phase has been read** (ADR 1620).
///
/// A window sends `Command::Presented` at its first present; here it is sent after the frame's
/// clock, its hash and the memory high-water, so that nothing of the stage can reach one of them.
/// The open sequence it runs starts the worker at its first trigger, a process of its own, so what
/// this one allocates for it is the runner's bookkeeping. Answers the child's fields for it, the
/// instants measured from `began` like every other on the timeline.
fn script_stage(
    viewer: &mut Seat,
    workers: &KeptWorkers,
    began: Instant,
    before_frame: usize,
) -> [(&'static str, String); 6] {
    let since = |instant: Instant| instant.duration_since(began).as_secs_f64() * 1e3;
    let presented = since(Instant::now());
    viewer.handle(Command::Presented).into_iter().for_each(drop);
    let sequenced = since(Instant::now());
    let open_cost = workers.open_cost();
    let in_ms = |duration: Duration| format!("{:.3}", duration.as_secs_f64() * 1e3);
    [
        ("script_before_frame", before_frame.to_string()),
        ("script_workers", workers.spawns().to_string()),
        ("presented_ms", format!("{presented:.3}")),
        ("sequenced_ms", format!("{sequenced:.3}")),
        (
            "script_spawn_ms",
            open_cost.map_or_else(|| "-".to_owned(), |cost| in_ms(cost.spawn)),
        ),
        (
            "script_first_run_ms",
            open_cost.map_or_else(|| "-".to_owned(), |cost| in_ms(cost.first_run)),
        ),
    ]
}

/// **Phase `page-turn`**: five arrow keys, each timed, on a viewer that has already drawn.
fn phase_page_turn() {
    let path = document_of_the_child();
    let (mut viewer, pages) = open_document(&path, None);
    // The document was opened on the processor; the device section starts here (ADR 2664).
    let _device_section = gpu_lock::Hold::unless_software("page-turn-phase");
    let mut backend = match QuorraRasterizer::new_headless() {
        Ok(backend) => backend,
        Err(error) => {
            println!("failed no graphics device: {error}");
            std::process::exit(1);
        }
    };
    if draw_one(
        &mut viewer,
        &mut backend,
        Command::Resize {
            width: VIEWPORT.0,
            height: VIEWPORT.1,
            scale: 1.0,
        },
    )
    .is_none()
    {
        println!("failed page one was not drawn");
        std::process::exit(1);
    }
    // What a window's preparation thread has read by the time a person turns a page (ADR 1543):
    // without it the first turn would read the outline and the whole page tree for its caption,
    // which no turn in `quorra` does.
    if let Some(preparation) = viewer.preparation() {
        viewer
            .prepared(preparation.run())
            .into_iter()
            .for_each(drop);
    }
    // As many turns as the document has pages to turn to, up to [`TURNS`]. A five-page document
    // has four `Next`s in it and the fifth draws nothing, which is not a defect and must not read
    // as one — the first run of this gate failed on exactly that.
    let wanted = TURNS.min(pages.saturating_sub(1));
    if wanted == 0 {
        println!("failed a document of {pages} pages has no page to turn to");
        std::process::exit(1);
    }
    let mut turns = Vec::new();
    let mut commands = 0;
    // The scheduling of the *quickest* turn, which is the one the figure is: a run of five in
    // which one waited for a processor says nothing about the one that did not.
    let mut quickest_scheduling = (None, None);
    for _ in 0..wanted {
        let scheduled = scheduling();
        let began = Instant::now();
        let drawn = draw_one(&mut viewer, &mut backend, Command::GoTo(PageTarget::Next));
        let elapsed = ms(began);
        let after_turn = scheduling();
        let Some((drew, _)) = drawn else {
            println!("failed a page turn drew nothing");
            std::process::exit(1);
        };
        commands = commands.max(drew);
        if turns.iter().copied().fold(f64::INFINITY, f64::min) > elapsed {
            quickest_scheduling = (scheduled, after_turn);
        }
        turns.push(elapsed);
    }
    let slowest = turns.iter().copied().fold(0.0_f64, f64::max);
    let quickest = turns.iter().copied().fold(f64::INFINITY, f64::min);
    let (judged, wall, runq) = corrected(quickest, quickest_scheduling.0, quickest_scheduling.1);
    drop(viewer);
    let (ahead, back) = turns_read_ahead_and_back(&path, &mut backend, wanted);
    measured_beside_the_machine(&[
        ("turn_ms", judged),
        ("turn_wall_ms", wall),
        ("turn_runq_ms", runq),
        ("slowest_turn_ms", format!("{slowest:.3}")),
        ("turn_ahead_ms", format!("{:.3}", quickest_of(&ahead))),
        (
            "slowest_turn_ahead_ms",
            format!("{:.3}", slowest_of(&ahead)),
        ),
        ("turn_back_ms", format!("{:.3}", quickest_of(&back))),
        ("slowest_turn_back_ms", format!("{:.3}", slowest_of(&back))),
        ("turns", turns.len().to_string()),
        ("pages", pages.to_string()),
        ("commands", commands.to_string()),
        ("mapped_kib", or_absent(mapped_resident_kib())),
        ("peak_kib", or_absent(peak_resident_kib())),
    ]);
}

/// The quickest of `figures`, in milliseconds.
fn quickest_of(figures: &[f64]) -> f64 {
    figures.iter().copied().fold(f64::INFINITY, f64::min)
}

/// The slowest of `figures`, in milliseconds.
fn slowest_of(figures: &[f64]) -> f64 {
    figures.iter().copied().fold(0.0_f64, f64::max)
}

/// [`phase_page_turn`]'s other two gestures, on a viewer of their own so that the forward turns
/// above are taken exactly as before (`doc/questions/A1203`, ADR 4229): `wanted` forward turns, each
/// onto a page read ahead while the viewer was idle, and `wanted` turns back, each onto the page
/// just left. Milliseconds of each, from the key to the frame, as `turn_ms` is.
///
/// **The read ahead is done as a host does it**: once the frame in front has been answered and
/// nothing is queued, the page is read on a thread of its own ([`viewer_core::ReadAhead::read`])
/// and taken in before the next key ([`Seat::read_ahead_done`]); only the key and its frame are
/// timed. A page the core hands nothing out for — the last, or one past the memo's budget — is
/// turned onto all the same, so the figure says what a reader feels there too.
///
/// **Each turn back is onto the page just left**: back timed, then forward untimed, from the page
/// the forward turns ended on, so every timed turn lands on the one page the owner's answer keeps
/// behind the reader.
fn turns_read_ahead_and_back(
    path: &Path,
    backend: &mut QuorraRasterizer,
    wanted: usize,
) -> (Vec<f64>, Vec<f64>) {
    let (mut viewer, _) = open_document(path, None);
    let resize = Command::Resize {
        width: VIEWPORT.0,
        height: VIEWPORT.1,
        scale: 1.0,
    };
    if draw_one(&mut viewer, backend, resize).is_none() {
        println!("failed page one was not drawn a second time");
        std::process::exit(1);
    }
    if let Some(preparation) = viewer.preparation() {
        viewer
            .prepared(preparation.run())
            .into_iter()
            .for_each(drop);
    }
    let mut ahead = Vec::new();
    for _ in 0..wanted {
        if let Some(read_ahead) = viewer.read_ahead() {
            let read = std::thread::scope(|scope| {
                scope
                    .spawn(|| read_ahead.read())
                    .join()
                    .unwrap_or_else(|_| {
                        println!("failed the read ahead's thread panicked");
                        std::process::exit(1);
                    })
            });
            viewer.read_ahead_done(read);
        }
        let began = Instant::now();
        if draw_one(&mut viewer, backend, Command::GoTo(PageTarget::Next)).is_none() {
            println!("failed a page turn onto a page read ahead drew nothing");
            std::process::exit(1);
        }
        ahead.push(ms(began));
    }
    let mut back = Vec::new();
    for _ in 0..wanted {
        let began = Instant::now();
        let drawn = draw_one(&mut viewer, backend, Command::GoTo(PageTarget::Previous));
        back.push(ms(began));
        if drawn.is_none()
            || draw_one(&mut viewer, backend, Command::GoTo(PageTarget::Next)).is_none()
        {
            println!("failed a turn back, or the turn forward after it, drew nothing");
            std::process::exit(1);
        }
    }
    (ahead, back)
}

/// **Phase `count-open`**: the same open as [`phase_open`], with nothing beside it, for counting.
///
/// **This phase's figure is not the one it prints.** What is measured is the whole process, from
/// outside, by callgrind: [`counted_kinstructions`] runs this and reads the instruction count off
/// the profile. So the phase does the open and stops — no calibration probe, no `/proc`, no
/// memory reading — because every instruction it executes beside the open is an instruction in
/// the figure.
///
/// It prints its page count all the same, and the parent checks it, because a count is a number
/// whatever the process did: a run that failed to open the document would otherwise report a
/// smaller figure and read as a win (trap 16).
///
/// **No viewport, because the program's open has none.** A window's size reaches the viewer at
/// its first `Resize`, after the open and after page one is interpreted; a viewer built with a
/// size would interpret page one inside `Command::Open` and count a sequence no host runs. Table
/// 197's `/PV`, raised at that `Resize`, is therefore in the first-page clocks and not here (ADR
/// 2926).
fn phase_count_open() {
    let path = document_of_the_child();
    let (viewer, pages) = open_document(&path, None);
    drop(viewer);
    measured(&[("pages", pages.to_string())]);
}

/// **Phase `count-settings`**: the one read of settings on the launch path, for counting (ADR
/// 11240): the file at the path the parent names read and the organisation's file beside it (ADR
/// 11348), each line made a level or a look, and the words a command line is read onto made of them.
///
/// Prints how many bytes the two files have, so that a start that read nothing cannot pass for one that
/// read every setting (trap 16).
fn phase_count_settings() {
    let path = document_of_the_child();
    let company = the_company_of(&path);
    // Whoever runs the gate stands for the administrator, and a folder nobody can ask about for one
    // whose file is not believed, which the count below says.
    #[cfg(unix)]
    let owner = path
        .parent()
        .and_then(|folder| std::fs::metadata(folder).ok())
        .map_or(0, |folder| std::os::unix::fs::MetadataExt::uid(&folder));
    // A system without owners asks nothing about one.
    #[cfg(not(unix))]
    let owner = 0;
    let start = viewer_host::kept_settings::AtLaunch::of_a_company(
        path.clone(),
        &viewer_host::kept_settings::company::Place {
            path: company.clone(),
            owner,
        },
        viewer_ui::window_size::DELIVERED,
    );
    let words = start.words();
    assert_eq!(
        words.reader().look.window_size.is_some(),
        path.exists(),
        "the settings read are the file's"
    );
    // Asked of the words, as a window asks, so that nothing is copied for the count's sake.
    assert_eq!(
        words.settings().links == viewer_host::Links::Refuse,
        company.exists(),
        "what the organisation fixed stands"
    );
    let bytes = |path: &Path| std::fs::metadata(path).map_or(0, |file| file.len());
    measured(&[(
        "pages",
        bytes(&path).saturating_add(bytes(&company)).to_string(),
    )]);
}

/// Where `count-settings` finds the organisation's file for the person's at `path`.
fn the_company_of(path: &Path) -> PathBuf {
    path.with_extension("company")
}

/// Takes the right to write `paths` from everybody but their owner, since an organisation's file that
/// others may write is not believed and a build's directory may be a group's.
fn only_the_owner_writes(paths: &[&Path]) -> std::io::Result<()> {
    #[cfg(unix)]
    for path in paths {
        use std::os::unix::fs::PermissionsExt as _;
        let mut permissions = std::fs::metadata(path)?.permissions();
        permissions.set_mode(permissions.mode() & !0o022);
        std::fs::set_permissions(path, permissions)?;
    }
    // Where files have no such rights there is nothing to take, only whether they are there to ask.
    #[cfg(not(unix))]
    for path in paths {
        std::fs::metadata(path)?;
    }
    Ok(())
}

/// How many thousand instructions a start with every setting changed executes beyond one that finds
/// no file, and how many bytes that file has.
///
/// The difference of two children, because the rest of the process — the harness of this binary —
/// is no part of the read, and is more than the read is.
fn counted_settings(into: &Path) -> Result<(f64, f64), String> {
    use std::fmt::Write as _;

    use viewer_host::kept_settings::Name;
    let directory = into.join(format!("settings-{}", std::process::id()));
    std::fs::create_dir_all(&directory).map_err(|error| format!("no directory: {error}"))?;
    let (full, absent) = (directory.join("settings.txt"), directory.join("none.txt"));
    let mut text = String::new();
    // The settings that wait for page one lie in a file this read does not open.
    for name in Name::all().filter(|name| !name.waits_for_page_one()) {
        let value = match name {
            Name::WindowSize => "1234x987",
            Name::Tools => "ribbon",
            Name::PageLayout => "two-pages-cover-alone-continuous",
            Name::Restriction(_) | Name::Act(_) => "warn",
            other => {
                return Err(format!(
                    "{other} is on page one's path and has no value here"
                ));
            }
        };
        let _ = writeln!(text, "{name} = {value}"); // Writing into a string does not fail.
    }
    let company = "fixed links = refuse\nreason links = \"Written by the test\"\n";
    let counted = std::fs::write(&full, text)
        .and_then(|()| std::fs::write(the_company_of(&full), company))
        .and_then(|()| only_the_owner_writes(&[&directory, &the_company_of(&full)]))
        .map_err(|error| format!("no file of settings: {error}"))
        .and_then(|()| counted_kinstructions("count-settings", &full, into))
        .and_then(|(with, _, said)| {
            let (without, _, _) = counted_kinstructions("count-settings", &absent, into)?;
            Ok((with - without, said.get("pages").copied().unwrap_or(0.0)))
        });
    // What is left behind is a directory under the build's own.
    drop(std::fs::remove_dir_all(&directory));
    counted
}

/// **Phase `count-first-frame`**: the program's sequence from the open to page one's render
/// request, with nothing beside it, for counting (ADR 2944).
///
/// `quorra`'s document thread opens the document ([`open_document`], the program's open) and
/// interprets page one (`Seat::anticipate`, ADR 1531); its window joins that thread, obeys
/// Table 29's `/PageMode`, whose panel narrows the page's share of the window, and dispatches the
/// first `Command::Resize`. That `Resize` settles: it arranges the pages, raises Table 197's `/PV`
/// for the page that became visible (§12.6.3, through `visibility_of`), and asks for page one's
/// render. Those three, in that order, are what this child does, at [`WINDOW`] and
/// [`WINDOW_SCALE`].
///
/// **The count stops at the request.** The render request's display list is the last thing the
/// core hands over; what follows is the host handing it to the device, the device's encoding and
/// the draw, which are the graphics device's work and which this child, with no device, does not
/// do. The window's own handling of the open's events — its title, its panel's lists, its
/// terminal lines — is the toolkit host's and is not counted either; the one answer of it that
/// decides what the core is asked, the page mode's panel, is.
///
/// **`Seat::anticipate` and not the program's `viewer_host::Ahead`**: the program's call draws
/// page one beside its read only once the read has run `GLIMPSE_AFTER`, a clock this child runs
/// fifty times slower under callgrind, so a count of it would depend on the machine's speed. A
/// page read inside that wait is read and taken in exactly as `Seat::anticipate` takes it
/// (`viewer-host`'s own test says so), and every row of this gate is read inside it.
///
/// **Run with rayon's pool at one thread** ([`counted_kinstructions`] sets it): the program decodes
/// page one's images ahead of their `Do`s on the pool (ADR 1321), which races the interpreter and
/// makes the count a function of the scheduler; one thread turns that decode off, and each image
/// is decoded once, by the interpreter (ADR 2944).
///
/// It prints its page count, page one's command count and the panel's inset, and the parent
/// checks the first two, because a child that found no page or drew nothing would count fewer
/// instructions and read as a win (trap 16).
fn phase_count_first_frame() {
    let path = document_of_the_child();
    let (mut viewer, pages) = open_document(&path, None);
    // Whether the line above the page gets its row is asked twice before page one: by the thread that
    // draws it early, and by the window that takes the document in (ADR 11214). The viewer finds the
    // answer once and keeps it (ADR 11305).
    std::hint::black_box(viewer.front_may_have_something_to_say());
    viewer.anticipate().into_iter().for_each(drop);
    std::hint::black_box(viewer.front_may_have_something_to_say());
    // `obey_page_mode`'s one answer that reaches the core: the panel it opens, before the first
    // `Resize` is dispatched.
    let mut panel = viewer_ui::chrome::Sidebar::default();
    if let viewer_core::Answer::Opening(opening) = viewer.query(viewer_core::Query::Opening)
        && let Some(tab) = viewer_ui::chrome::Tab::of_page_mode(opening.mode)
    {
        panel.show(tab);
    }
    let inset = panel.inset(WINDOW_SCALE);
    let events: Vec<Event> = viewer.handle(Command::Resize {
        width: WINDOW.0.saturating_sub(inset).max(1),
        height: WINDOW.1,
        scale: WINDOW_SCALE,
    });
    let commands = events
        .iter()
        .find_map(|event| match event {
            Event::NeedsRender(request) => Some(request.list.command_count()),
            _ => None,
        })
        .unwrap_or(0);
    drop(events);
    drop(viewer);
    measured(&[
        ("pages", pages.to_string()),
        ("commands", commands.to_string()),
        ("inset", inset.to_string()),
    ]);
}

/// **Phase `calibrate`**: is this machine the machine the bands were taken on, and is it busy?
///
/// A fixed, serial, in-memory piece of this tree's own work — the smallest document opened from
/// bytes already in memory and its first page interpreted, [`CALIBRATION_PASSES`] times. No file
/// is read after the first, no device is created and no subprocess is spawned, so what moves it
/// is the processor this run got: a core class, or a neighbour.
///
/// **A child rather than the parent's own work**, so that it is drawn from the same lottery as
/// every figure it stands guard over — same pinning, same fresh process, same minimum over
/// [`SAMPLES`] of them.
///
/// **Two numbers come back, and the second exists because the first cannot see what the figures
/// see.** The quickest of fifty passes is the machine's *identity* — its spread over sixteen
/// consecutive quiet runs is under a percent, which is what makes it able to say "this is that
/// processor". It is a poor answer to the other half of the question this probe is asked, *and
/// is it busy*, because by pass fifty the allocator, the caches, the branch predictors and the
/// core's own clock have all been warmed by the forty-nine before it — while **every figure this
/// gate judges is one first pass in a fresh process**. ADR 0902 measured the gap: over twelve
/// consecutive runs the fifty-pass minimum moved 1.3% (0.703 to 0.749 ms) while the figures it
/// guards moved by factors of two — a five-page document's *warm* open, which has no disk in it
/// at all, read 0.45 ms in nine runs and 1.01 in another, with the probe at 0.705 in both. So the
/// first pass is reported beside it, and it is the one made of the same stuff as a figure.
///
/// It is **printed and not judged** — `doc/todo/05`'s rule for a new figure — because a band for
/// it has to be derived on a quiet machine and this round had none. `doc/todo/42` says what that
/// derivation is.
fn calibration_pass() -> (f64, f64, usize) {
    let Ok(path) = std::env::var(CALIBRATION_PATH) else {
        println!("failed no {CALIBRATION_PATH}");
        std::process::exit(1);
    };
    let path = PathBuf::from(path);
    let Ok(bytes) = std::fs::read(&path) else {
        println!("failed the calibration document does not read");
        std::process::exit(1);
    };
    let mut quickest = f64::INFINITY;
    let mut first = f64::INFINITY;
    let mut commands = 0;
    for pass in 0..CALIBRATION_PASSES {
        let began = Instant::now();
        let Ok(opened) = pdf_syntax::Document::open(bytes.clone()) else {
            println!("failed the calibration document does not open");
            std::process::exit(1);
        };
        let pages = pdf_model::Pages::new(&opened);
        let Some(page) = pages.get(0) else {
            println!("failed the calibration document has no first page");
            std::process::exit(1);
        };
        let interpreted = pdf_model::interpret(&opened, &page);
        let elapsed = ms(began);
        commands = interpreted.display_list.command_count();
        quickest = quickest.min(elapsed);
        if pass == 0 {
            first = elapsed;
        }
    }
    if commands == 0 {
        println!("failed the calibration document's first page draws nothing");
        std::process::exit(1);
    }
    (quickest, first, commands)
}

/// The calibration this child measured, as the two fields to print beside its figure.
///
/// **Every child runs it, after its own phase, and that pairing is the point.** A calibration
/// taken once by the parent says what the machine was like when the run began; a figure taken
/// eight seconds later by a process that lost its cores to a neighbour is not covered by it, and
/// this gate produced exactly that — two false failures in five consecutive runs, each with a
/// headline calibration well inside its band. The figure a run judges is the *minimum* over
/// children, so what has to be quiet is the child that produced it, and only that child can say.
///
/// After the phase rather than before it, because before it would warm the allocator and the page
/// cache of a document one of the rows is measured on.
///
/// Both of [`calibration_pass`]'s numbers go out, because a figure that is declined should be able
/// to say which probe declined it and what that probe read — which this gate could not say, and
/// which is why `doc/todo/42` carried three hypotheses for a round to separate rather than one.
fn calibration_fields() -> [(&'static str, String); 2] {
    let (quickest, first, _) = calibration_pass();
    [
        ("calibration_ms", format!("{quickest:.3}")),
        ("calibration_first_ms", format!("{first:.3}")),
    ]
}

/// The one test a child runs: a no-op in the parent's own run, one phase in a child's.
///
/// Not `#[ignore]`d, so `cargo nextest run --workspace` runs it — where it does nothing and
/// costs nothing, because [`PHASE`] is unset. A child is this same binary re-executed with
/// `--exact`, which is `pdf-vfs`'s `tests/confined.rs` idiom and exists for the same reason: the
/// thing under measurement is a *process*, and a process cannot measure its own creation twice.
#[test]
fn launch_probe() {
    let Ok(phase) = std::env::var(PHASE) else {
        return;
    };
    // The empty shader cache is the parent's to make ([`run_child`]); the child's phase is the
    // same work either way.
    let phase = phase
        .strip_suffix(COLD_SHADERS)
        .map_or_else(|| phase.clone(), str::to_owned);
    let phase = match phase.strip_suffix(SMALL_PAGES) {
        Some(base) => {
            // A platform with no transparent huge pages is already in the state
            // [`SMALL_PAGES`] asks for, so only Linux has a step to take.
            #[cfg(target_os = "linux")]
            if let Err(complaint) = small_pages() {
                println!("failed transparent huge pages could not be turned off: {complaint}");
                std::process::exit(1);
            }
            base.to_owned()
        }
        None => phase,
    };
    match phase.as_str() {
        "calibrate" => {
            let (quickest, first, commands) = calibration_pass();
            measured(&[
                ("calibration_ms", format!("{quickest:.3}")),
                ("calibration_first_ms", format!("{first:.3}")),
                ("commands", commands.to_string()),
            ]);
        }
        // Nothing but the state, for the test that reads it back both ways.
        "pages" => measured(&[("small_pages", small_pages_are_on())]),
        "open" => phase_open(false),
        "warm-open" => phase_open(true),
        "count-open" => phase_count_open(),
        "count-settings" => phase_count_settings(),
        FIRST_FRAME => phase_count_first_frame(),
        "bring-up" => phase_bring_up(),
        "first-page" => phase_first_page(false),
        "first-page-device-first" => phase_first_page(true),
        "page-turn" => phase_page_turn(),
        other => {
            println!("failed no such phase: {other}");
            std::process::exit(1);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The parent: the check file, the samples, and the verdict.
// ---------------------------------------------------------------------------------------------

/// A band, `low .. high`, on one figure.
#[derive(Debug, Clone, Copy)]
struct Band {
    /// Smallest value that passes.
    ///
    /// **Not decoration.** A figure that falls out of the bottom of its band is either a win to
    /// record or an instrument that stopped measuring — a cold open that is suddenly warm, a page
    /// that drew nothing — and the two are told apart by the witnesses printed beside it.
    low: f64,
    /// Largest value that passes.
    high: f64,
}

impl Band {
    /// Whether `value` is inside.
    fn holds(self, value: f64) -> bool {
        value >= self.low && value <= self.high
    }
}

/// What a row states about one figure.
///
/// A named pair rather than an `Option`, because "this row deliberately pins nothing" is a
/// statement a round makes and not the absence of one — `doc/checks/fixed-documents.toml`'s
/// `Ink::Unpinned` for the same reason. A one-page document has no page to turn to, and a row
/// that had to invent a band for the turn it cannot make would be pinning a number nobody
/// measured.
#[derive(Debug, Clone, Copy)]
enum Pin {
    /// `none` in the file: printed, never judged.
    Nothing,
    /// The figure must lie inside this band.
    Within(Band),
}

impl Pin {
    /// The band this pin states, or `None` where it states none.
    fn band(self) -> Option<Band> {
        match self {
            Self::Nothing => None,
            Self::Within(band) => Some(band),
        }
    }
}

/// One `[[document]]` of `doc/checks/launch-path.toml`.
#[derive(Debug)]
struct Row {
    /// Where the document is, relative to the repository root.
    path: String,
    /// How many pages it has, as a witness that this is the document the bands were taken on.
    pages: usize,
    /// The band on a cold open — the file's page cache dropped first.
    cold_open_ms: Pin,
    /// The band on a warm one.
    warm_open_ms: Pin,
    /// The band on process start to page one's pixels, the device on the critical path.
    first_page_ms: Pin,
    /// The band on the same figure with the document's page cache dropped before the child
    /// started: principle 2's "measured with a cold page cache", for time to first page (ADR
    /// 2158).
    ///
    /// **Only the document is cold.** The test binary, the Vulkan loader, the driver and the
    /// machine's fonts stay wherever the kernel keeps them, because evicting a shared object
    /// would evict it from every neighbouring process too.
    cold_first_page_ms: Pin,
    /// The band on one page turn.
    turn_ms: Pin,
    /// The band on one forward turn onto a page read ahead (ADRs 4229, 4246).
    turn_ahead_ms: Pin,
    /// The band on one turn back onto the page just left (ADRs 4229, 4246).
    turn_back_ms: Pin,
    /// The band on starting the script worker at the open sequence's first trigger, through its
    /// greeting: the program's load and its confinement (`OpenCost::spawn`, ADR 1620).
    ///
    /// `none` on a row whose document is here for something other than its scripts; the stage is
    /// still run and printed on every row, which is how a document with no script is seen to
    /// start no worker.
    script_spawn_ms: Pin,
    /// The band on the open sequence's first run in that worker: the realm constructed, the
    /// bridge installed, the document's first script parsed and run, and the frames both ways
    /// (`OpenCost::first_run`, ADR 1620).
    script_first_run_ms: Pin,
    /// The band on how much *this program* had allocated at its high-water, in mebibytes, in
    /// a process that drew page one with its transparent huge pages off.
    ///
    /// **Not the process's high-water mark, which is mostly somebody else's**: see
    /// [`anonymous_high_water_mib`] for the arithmetic and [`mapped_resident_kib`] for what was
    /// measured. The whole-process figure is printed beside it and banded nowhere. **And not the
    /// first-page children's own allocation**, which carries the machine's huge pages: see
    /// [`SMALL_PAGES`]. Both are printed.
    ///
    /// **And less the device's own allocation**, read in the same child once its device is up and
    /// before its document thread starts, because that share is the driver's (ADR 2667); the
    /// figure is the median of [`MEMORY_SAMPLES`] such children (ADR 3957). On the server VM it read 8.9 MiB where the notebook's read
    /// 5.3, 5.4 of the 8.9 being the pages the dynamic loader wrote relocating Debian's
    /// `libLLVM.so.19.1` for RADV; every row's first page read past its band by about that
    /// difference, and every row less its machine's bring-up read where the notebook's had.
    ///
    /// **The coarser of the two first-page figures, beside [`Row::peak_heap_mib`]** (ADR 4533):
    /// it holds what the heap figure cannot see, the driver's allocations as page one is drawn,
    /// and also what the C library's allocator keeps resident after a free, which is why its band
    /// is rounded to half a mebibyte and the heap figure's to a tenth.
    peak_anon_mib: Pin,
    /// The band on how much *this program* had allocated at the high-water of a process that
    /// only *opened* it, in mebibytes, in a child whose transparent huge pages are off.
    ///
    /// The one memory figure with no graphics driver in it, and so the one that answers what a
    /// *document* costs: a device's own allocations are an order of magnitude larger than any
    /// document here and would hide the whole question.
    ///
    /// **The anonymous share, as [`Row::peak_anon_mib`] is, and for ADR 0910's reason** (ADR
    /// 2244). The process's whole `VmHWM` is seven parts in eight the test binary's and the C
    /// library's resident text, and how much of a mapped file a fault brings in is the page
    /// cache's decision: the same bytes at the same path read 1.0 to 1.4 MiB apart from one run
    /// to the next while what the open allocated stayed the same to the kibibyte. The whole
    /// figure is printed beside this one, unbanded; [`SMALL_PAGES`] is why the child is one of
    /// its own.
    ///
    /// **And less what the child held before the open** (ADR 4055): the pages the dynamic loader
    /// wrote relocating the binary are anonymous, and their number moved with code anywhere in the
    /// workspace while the open stayed the same. See [`open_allocation_mib`].
    ///
    /// **Printed beside [`Row::open_heap_mib`], which is the figure banded** (ADR 4533): an
    /// open allocates nothing outside the Rust heap, so what this figure holds beyond that one
    /// is what the C library's allocator keeps resident after a free, and a change that frees
    /// more can read higher here.
    open_anon_mib: Pin,
    /// The band on the most bytes the open held live at once, counted by [`HEAP_PROGRAM`]'s global
    /// allocator, in mebibytes: the median of [`HEAP_SAMPLES`] children (ADR 4533).
    ///
    /// **What the code holds, and not what the C library's allocator keeps.** Every allocation
    /// the reader makes goes through `GlobalAlloc`, and the count is the bytes asked for less the
    /// bytes freed, from just before the open; how glibc's per-thread arenas keep freed pages
    /// resident is not in it, and that is what moved [`Row::open_anon_mib`] against the code
    /// (`doc/questions/A1865`).
    open_heap_mib: Pin,
    /// The band on the most bytes the open and page one held live at once beyond the device, in
    /// mebibytes: the median of [`HEAP_SAMPLES`] [`HEAP_PROGRAM`] children, each counting from the
    /// moment its device was up, as [`Row::peak_anon_mib`]'s children subtract theirs (ADR 4533).
    ///
    /// **Not the driver's**: Mesa's and the Vulkan loader's allocations are the C library's and
    /// never reach `GlobalAlloc`, and neither does memory the device maps. Those are still in
    /// [`Row::peak_anon_mib`], which keeps its band for them.
    peak_heap_mib: Pin,
    /// The band on how many bytes of the file an open reads, in kibibytes.
    read_kib: Pin,
    /// The band on how many read calls an open makes.
    ///
    /// **What a cold open's disk time is proportional to, counted.** Each read that misses the
    /// page cache is one round trip, and on this machine a round trip to a small file costs 0.125
    /// to 0.199 ms against a whole-figure band a fifth of a millisecond wide. The duration is the
    /// machine's; the number of trips is the program's, and this is it (see [`read_calls`]).
    read_calls: Pin,
    /// The band on how many thousands of instructions an open *executes*.
    ///
    /// **The figure with no machine in it at all, and the one this gate was missing.** Every
    /// other duration here is a claim about an afternoon: a warm open was measured rising 43%
    /// under eight spinning neighbours with the kernel's own wait counter at exactly zero (ADR
    /// 0916), which is a machine executing the same instructions more slowly and is not something
    /// any clock beside the figure can subtract. An instruction count cannot move that way. It is
    /// the same number on a loaded machine, on a quiet one, on a slower processor and on a
    /// faster one, so it is judged always — and what principle 2 asks a cold-open gate for,
    /// *did opening a document become more expensive*, is exactly what it answers.
    ///
    /// Counted under callgrind, which this tree has used for the same reason since ADR 0180.
    /// Thousands of instructions, the way [`Row::read_kib`] is kibibytes.
    open_kinstructions: Pin,
    /// The band on how many thousands of instructions the program's sequence to page one's render
    /// request executes: the open, `Seat::anticipate`, and the first `Resize` at [`WINDOW`].
    ///
    /// **The counted figure for the first frame**, beside [`Row::open_kinstructions`] and never in
    /// place of it (ADR 2944): the program's open has no viewport, so page one's interpretation,
    /// the arrangement and Table 197's `/PV` (§12.6.3) are after it, and until this figure only
    /// the first-page clocks saw them. Counted as the open is, in this program's own object.
    frame_kinstructions: Pin,
    /// The band on how many thousands of instructions the open sequence's first run executes: the
    /// realm constructed with the bridge installed, and the document's first script run.
    ///
    /// **The counted figure for the script stage**, beside [`Row::script_first_run_ms`] and never in
    /// place of it (ADR 3934): what that clock times, less the worker's process and its frames,
    /// counted in its own object by `pdf-script-worker`'s example [`FIRST_RUN_PROGRAM`]. `none` where the
    /// clock is `none`, for the same reason.
    script_first_run_kinstructions: Pin,
    /// What this row is here to say, in one line.
    why: String,
}

/// The whole check file.
#[derive(Debug, Default)]
struct Check {
    /// What the machine the bands were taken on was.
    machine: String,
    /// Which cargo profile the bands are a claim about.
    profile: String,
    /// The document the calibration probe opens, relative to the repository root.
    calibration_document: String,
    /// The band the calibration probe must land in for anything below to be judged.
    calibration_ms: Option<Band>,
    /// The band the *first pass* of that same work must land in, where the file states one.
    ///
    /// **`None` is the file saying nothing, and then nothing is judged on it**: the quantity is the
    /// one every figure is made of (see [`calibration_pass`]), and the band for it has to be
    /// derived on a quiet machine. The code is here so that deriving it is an edit to the check
    /// file rather than to this harness. ADR 0903, `doc/questions/Q29`.
    calibration_first_ms: Option<Band>,
    /// The band on a cold graphics bring-up, which principle 2 makes a gate of its own.
    bring_up_ms: Option<Band>,
    /// The band on what the graphics device costs *in allocated memory*, in mebibytes.
    ///
    /// Principle 2 makes cold bring-up a gate of its own "so that a regression in the driver, the
    /// adapter selection or the shader set is legible as itself"; the driver's memory is part of
    /// what that sentence is about, and this is the figure here that carries it (ADR 0911): the
    /// device's share of a document row's [`Row::peak_anon_mib`], measured in a process that has
    /// done nothing else.
    ///
    /// **`none` in the file: the figure is the driver's, so it is printed and subtracted, not
    /// banded as this program's** (ADR 2667). It is the driver's build and its libraries' as
    /// much as anything: 5.4 of the 8.9 MiB it reads on the server VM are the loader's relocation
    /// of `libLLVM.so`, and a Mesa upgrade moved it by a fifth on the notebook with the tree still.
    bring_up_anon_mib: Option<Band>,
    /// The band on what reading a full file of settings executes ([`counted_settings`]).
    settings_kinstructions: Option<Band>,
    /// The band on a cold bring-up whose driver finds its on-disk shader cache empty
    /// ([`COLD_SHADERS`], ADR 6237).
    cold_shaders_bring_up_ms: Option<Band>,
    /// The band on [`Check::calibration_document`]'s time to first page with the same empty cache:
    /// every pipeline page one's frame asks for compiled, as the launch after an install or a
    /// driver update compiles them (ADR 6237).
    cold_shaders_first_page_ms: Option<Band>,
    /// The band a cold read of [`IO_PROBE_BYTES`] must land in for a *cold* figure to be judged.
    io_ms: Option<Band>,
    /// The band a cold read of [`IO_LATENCY_BYTES`] must land in for a *cold* figure to be judged.
    ///
    /// **The disk's latency where [`Check::io_ms`] is its throughput**, and the two are not the
    /// same machine's state: this gate's smallest documents fetch a hundred kibibytes in a
    /// handful of seeks, so what decides their cold opens is a round trip rather than a rate.
    /// See [`cold_latency_ms`].
    io_latency_ms: Option<Band>,
    /// The documents.
    documents: Vec<Row>,
}

/// Reads a `low .. high` band, or `none` where a row deliberately pins nothing.
///
/// `None` is a statement a row makes rather than the absence of one —
/// `doc/checks/fixed-documents.toml`'s `Ink::Unpinned` for the same reason. A one-page document
/// has no page to turn to, and a row that had to invent a band for the turn it cannot make would
/// be pinning a number nobody measured.
fn band(value: &str, at: usize) -> Result<Pin, String> {
    if value.trim() == "none" {
        return Ok(Pin::Nothing);
    }
    let (low, high) = value
        .split_once("..")
        .ok_or_else(|| format!("line {at} is not `low .. high`"))?;
    let number = |part: &str| {
        part.trim()
            .parse::<f64>()
            .map_err(|_| format!("line {at}'s bound is not a number"))
    };
    Ok(Pin::Within(Band {
        low: number(low)?,
        high: number(high)?,
    }))
}

/// A row under construction: every field optional until the row ends.
#[derive(Default)]
struct Partial {
    /// See [`Row::path`].
    path: Option<String>,
    /// See [`Row::pages`].
    pages: Option<usize>,
    /// See [`Row::cold_open_ms`]. `None` here is "the key was not stated at all".
    cold_open_ms: Option<Pin>,
    /// See [`Row::warm_open_ms`]. `None` here is "the key was not stated at all".
    warm_open_ms: Option<Pin>,
    /// See [`Row::first_page_ms`]. `None` here is "the key was not stated at all".
    first_page_ms: Option<Pin>,
    /// See [`Row::cold_first_page_ms`]. `None` here is "the key was not stated at all".
    cold_first_page_ms: Option<Pin>,
    /// See [`Row::turn_ms`]. `None` here is "the key was not stated at all".
    turn_ms: Option<Pin>,
    /// See [`Row::turn_ahead_ms`]. `None` here is "the key was not stated at all".
    turn_ahead_ms: Option<Pin>,
    /// See [`Row::turn_back_ms`]. `None` here is "the key was not stated at all".
    turn_back_ms: Option<Pin>,
    /// See [`Row::script_spawn_ms`]. `None` here is "the key was not stated at all".
    script_spawn_ms: Option<Pin>,
    /// See [`Row::script_first_run_ms`]. `None` here is "the key was not stated at all".
    script_first_run_ms: Option<Pin>,
    /// See [`Row::peak_anon_mib`]. `None` here is "the key was not stated at all".
    peak_anon_mib: Option<Pin>,
    /// See [`Row::open_anon_mib`]. `None` here is "the key was not stated at all".
    open_anon_mib: Option<Pin>,
    /// See [`Row::open_heap_mib`]. `None` here is "the key was not stated at all".
    open_heap_mib: Option<Pin>,
    /// See [`Row::peak_heap_mib`]. `None` here is "the key was not stated at all".
    peak_heap_mib: Option<Pin>,
    /// See [`Row::read_kib`]. `None` here is "the key was not stated at all".
    read_kib: Option<Pin>,
    /// See [`Row::read_calls`]. `None` here is "the key was not stated at all".
    read_calls: Option<Pin>,
    /// See [`Row::open_kinstructions`]. `None` here is "the key was not stated at all".
    open_kinstructions: Option<Pin>,
    /// See [`Row::frame_kinstructions`]. `None` here is "the key was not stated at all".
    frame_kinstructions: Option<Pin>,
    /// See [`Row::script_first_run_kinstructions`]. `None` here is "the key was not stated at all".
    script_first_run_kinstructions: Option<Pin>,
    /// See [`Row::why`].
    why: Option<String>,
}

/// Turns a finished [`Partial`] into a [`Row`], or says which field it lacks.
fn finish(partial: Partial, at: usize, into: &mut Vec<Row>) -> Result<(), String> {
    let Partial {
        path: Some(path),
        pages: Some(pages),
        cold_open_ms: Some(cold_open_ms),
        warm_open_ms: Some(warm_open_ms),
        first_page_ms: Some(first_page_ms),
        cold_first_page_ms: Some(cold_first_page_ms),
        turn_ms: Some(turn_ms),
        turn_ahead_ms: Some(turn_ahead_ms),
        turn_back_ms: Some(turn_back_ms),
        script_spawn_ms: Some(script_spawn_ms),
        script_first_run_ms: Some(script_first_run_ms),
        peak_anon_mib: Some(peak_anon_mib),
        open_anon_mib: Some(open_anon_mib),
        open_heap_mib: Some(open_heap_mib),
        peak_heap_mib: Some(peak_heap_mib),
        read_kib: Some(read_kib),
        read_calls: Some(read_calls),
        open_kinstructions: Some(open_kinstructions),
        frame_kinstructions: Some(frame_kinstructions),
        script_first_run_kinstructions: Some(script_first_run_kinstructions),
        why: Some(why),
    } = partial
    else {
        return Err(format!(
            "the row ending at line {at} is missing one of path, pages, cold_open_ms, \
             warm_open_ms, first_page_ms, cold_first_page_ms, turn_ms, turn_ahead_ms, \
             turn_back_ms, script_spawn_ms, \
             script_first_run_ms, peak_anon_mib, open_anon_mib, open_heap_mib, peak_heap_mib, \
             read_kib, read_calls, \
             open_kinstructions, frame_kinstructions, script_first_run_kinstructions, why"
        ));
    };
    into.push(Row {
        path,
        pages,
        cold_open_ms,
        warm_open_ms,
        first_page_ms,
        cold_first_page_ms,
        turn_ms,
        turn_ahead_ms,
        turn_back_ms,
        script_spawn_ms,
        script_first_run_ms,
        peak_anon_mib,
        open_anon_mib,
        open_heap_mib,
        peak_heap_mib,
        read_kib,
        read_calls,
        open_kinstructions,
        frame_kinstructions,
        script_first_run_kinstructions,
        why,
    });
    Ok(())
}

/// Reads the check file, or says what is wrong with it.
///
/// A hand-written parser for a hand-written file, following `doc/checks/fixed-documents.toml`'s
/// precedent: **anything it does not recognise is an error rather than a skipped line**, which is
/// the whole difference between a check a round can append to and one a round can silently append
/// nothing to.
fn parse(text: &str) -> Result<Check, String> {
    let mut check = Check::default();
    let mut partial: Option<Partial> = None;
    // The keys the header or the row being read has stated: a key stated twice is how a row whose
    // `[[document]]` header was left out reads, its figures landing on the row above, and taking
    // the second would drop the first from the check without a word (review 2346, Q05).
    let mut stated: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
        let at = index.saturating_add(1);
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[document]]" {
            if let Some(previous) = partial.take() {
                finish(previous, at, &mut check.documents)?;
            }
            partial = Some(Partial::default());
            stated.clear();
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("line {at} is neither a key nor a header: {line}"));
        };
        let (key, value) = (key.trim(), value.trim());
        if !stated.insert(key.to_owned()) {
            return Err(format!(
                "line {at} states `{key}` a second time; is a [[document]] header missing above it?"
            ));
        }
        let quoted = || {
            value
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_owned)
                .ok_or_else(|| format!("line {at}'s value is not a quoted string"))
        };
        if let Some(row) = partial.as_mut() {
            match key {
                "path" => row.path = Some(quoted()?),
                "why" => row.why = Some(quoted()?),
                "pages" => {
                    row.pages = Some(
                        value
                            .parse()
                            .map_err(|_| format!("line {at}'s pages is not a number"))?,
                    );
                }
                "cold_open_ms" => row.cold_open_ms = Some(band(value, at)?),
                "warm_open_ms" => row.warm_open_ms = Some(band(value, at)?),
                "first_page_ms" => row.first_page_ms = Some(band(value, at)?),
                "cold_first_page_ms" => row.cold_first_page_ms = Some(band(value, at)?),
                "turn_ms" => row.turn_ms = Some(band(value, at)?),
                "turn_ahead_ms" => row.turn_ahead_ms = Some(band(value, at)?),
                "turn_back_ms" => row.turn_back_ms = Some(band(value, at)?),
                "script_spawn_ms" => row.script_spawn_ms = Some(band(value, at)?),
                "script_first_run_ms" => row.script_first_run_ms = Some(band(value, at)?),
                "peak_anon_mib" => row.peak_anon_mib = Some(band(value, at)?),
                "open_anon_mib" => row.open_anon_mib = Some(band(value, at)?),
                "open_heap_mib" => row.open_heap_mib = Some(band(value, at)?),
                "peak_heap_mib" => row.peak_heap_mib = Some(band(value, at)?),
                "read_kib" => row.read_kib = Some(band(value, at)?),
                "read_calls" => row.read_calls = Some(band(value, at)?),
                "open_kinstructions" => row.open_kinstructions = Some(band(value, at)?),
                "frame_kinstructions" => row.frame_kinstructions = Some(band(value, at)?),
                "script_first_run_kinstructions" => {
                    row.script_first_run_kinstructions = Some(band(value, at)?);
                }
                other => return Err(format!("line {at} states an unknown row key `{other}`")),
            }
            continue;
        }
        match key {
            "machine" => check.machine = quoted()?,
            "profile" => check.profile = quoted()?,
            "calibration_document" => check.calibration_document = quoted()?,
            "calibration_ms" => check.calibration_ms = band(value, at)?.band(),
            "calibration_first_ms" => check.calibration_first_ms = band(value, at)?.band(),
            "bring_up_ms" => check.bring_up_ms = band(value, at)?.band(),
            "bring_up_anon_mib" => check.bring_up_anon_mib = band(value, at)?.band(),
            "settings_kinstructions" => check.settings_kinstructions = band(value, at)?.band(),
            "cold_shaders_bring_up_ms" => check.cold_shaders_bring_up_ms = band(value, at)?.band(),
            "cold_shaders_first_page_ms" => {
                check.cold_shaders_first_page_ms = band(value, at)?.band();
            }
            "io_ms" => check.io_ms = band(value, at)?.band(),
            "io_latency_ms" => check.io_latency_ms = band(value, at)?.band(),
            other => return Err(format!("line {at} states an unknown key `{other}`")),
        }
    }
    if let Some(last) = partial {
        finish(last, text.lines().count(), &mut check.documents)?;
    }
    Ok(check)
}

/// The `key=value` fields one child printed.
type Fields = Vec<(String, String)>;

/// The figures a device's placement in the carve-out is the guard of (ADR 1891): cold bring-up,
/// and time to first page from either page cache, of which the device is the longer thread. The
/// script stage's two are read from first-page children too, and neither has the device in it.
const CARVE_OUT_FIGURES: [&str; 5] = [
    "bring_up_ms",
    "first_page_ms",
    "cold_first_page_ms",
    "cold_shaders_bring_up_ms",
    "cold_shaders_first_page_ms",
];

/// The carve-out line beneath a figure a device is on the path of, judged or not (ADR 1891).
///
/// **Printed on every run**, so that the occupancy is read beside the figure it moves on the
/// runs it does not decline as well as on the ones it does.
fn print_carve_out(fields: &Fields) {
    match CarveOut::of(fields) {
        Some(carve_out) => println!("launch-path:     {}", carve_out.phrase()),
        None => println!(
            "launch-path:     the carve-out not reported — no DRM client of this process says \
             what it asked of the adapter's memory, so the figure is not held to it"
        ),
    }
}

/// One field of a child's line, as a number, or `None` where it said `-` or nothing.
/// The first-page child's instants, one line each, from the process's start (ADR 1544).
///
/// **Habit 66: a gate that prints two events at one instant hides the work between them.** This
/// printed "device up" and "document joined" and nothing of what the document's thread did, so
/// which of the two threads a launch waited for — and for what — took a profiler to say. Each
/// line is a milestone of `quorra`'s launch in the order it happened, the two threads
/// interleaved, from the instant the process was spawned; the band is still judged from the
/// phase's start. The last line is after the frame and outside every figure: when the outline
/// and the page tree, which page one does not need, were read beside it (ADR 1543).
fn print_timeline(fields: &Fields) {
    // Where the parent's instant did not arrive the lines count from the phase instead.
    let spawned = field(fields, "spawned_ms");
    let began = spawned.unwrap_or(0.0);
    let milestones = [
        (
            "phase_began",
            "the phase begins — process, exec and the test harness before it",
        ),
        ("opened_ms", "document opened (document thread)"),
        ("anticipated_ms", "page one interpreted (document thread)"),
        (
            "xfa_began_ms",
            "XFA's read begins (a thread of its own, forced by PDFVIEWER_LAUNCH_XFA_READ)",
        ),
        (
            "xfa_ended_ms",
            "XFA's read, open and merge done (the same thread; ADR 4119)",
        ),
        (
            "device_wake_at",
            "render nodes opened and closed (device thread)",
        ),
        (
            "device_instance_at",
            "graphics instance made (device thread)",
        ),
        (
            "device_check_at",
            "adapters enumerated, one found on hardware (device thread)",
        ),
        ("device_adapter_at", "adapter chosen (device thread)"),
        (
            "device_request_at",
            "device and queue returned by request_device (device thread)",
        ),
        ("device_ms", "graphics device up"),
        ("joined_ms", "document joined"),
        ("requested_ms", "first render requested"),
        (
            "drawn_ms",
            "first frame drawn — read back headless; no window, no present",
        ),
        (
            "prepared_ms",
            "outline and page tree read (a thread of their own, after the frame's clock)",
        ),
        (
            "presented_ms",
            "Command::Presented: the open sequence begins (here after every figure was read)",
        ),
        (
            "sequenced_ms",
            "the open sequence done, its worker started at its first trigger (ADR 1620)",
        ),
    ];
    let steps = device_thread_instants(fields);
    let mut lines: Vec<(f64, &str)> = milestones
        .iter()
        .filter_map(|&(key, what)| {
            let at = if key == "phase_began" {
                Some(0.0)
            } else if let Some(&(_, at)) = steps.iter().find(|(step, _)| *step == key) {
                Some(at)
            } else {
                field(fields, key)
            };
            at.map(|at| (at + began, what))
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    if spawned.is_some() {
        println!("launch-path:     {:>7.1} ms  process spawned", 0.0);
    }
    for (at, what) in lines {
        println!("launch-path:     {at:>7.1} ms  {what}");
    }
}

/// The device thread's steps as instants from the phase's start: each step's own duration laid
/// end to end from the moment the thread began, which is when the phase did (ADR 1569). What
/// lies between the last of them and "graphics device up" is the device's assembly and the
/// host's caches.
fn device_thread_instants(fields: &Fields) -> Vec<(&'static str, f64)> {
    let mut at = 0.0;
    let mut instants = Vec::new();
    for (step, key) in [
        ("device_wake_at", "device_wake_ms"),
        ("device_instance_at", "device_instance_ms"),
        ("device_check_at", "device_check_ms"),
        ("device_adapter_at", "device_adapter_ms"),
        ("device_request_at", "device_request_ms"),
    ] {
        let Some(spent) = field(fields, key) else {
            continue;
        };
        at += spent;
        instants.push((step, at));
    }
    instants
}

/// The first-page child's script stage, as `pdf-script-worker`'s own `OpenCost::line()` and what
/// it stands beside (ADR 1620).
///
/// The line is rebuilt from the child's two figures, so that what a reader greps for is the line
/// the worker's host prints. A stage that started no worker says so, which is how a document with
/// no script, or none the open sequence reaches, is seen to cost nothing at all.
fn print_script_stage(fields: &Fields) {
    let workers = field(fields, "script_workers").unwrap_or(0.0);
    let took = match (field(fields, "presented_ms"), field(fields, "sequenced_ms")) {
        (Some(from), Some(to)) => format!("{:.1} ms", (to - from).max(0.0)),
        _ => "-".to_owned(),
    };
    let duration = |key: &str| field(fields, key).map(|ms| Duration::from_secs_f64(ms / 1e3));
    match (duration("script_spawn_ms"), duration("script_first_run_ms")) {
        (Some(spawn), Some(first_run)) => println!(
            "launch-path:   the script stage: {} — {workers:.0} worker(s) started by the open \
             sequence, which took {took}",
            OpenCost { spawn, first_run }.line()
        ),
        _ if workers > 0.0 => println!(
            "launch-path:   the script stage: {workers:.0} worker(s) started and no first run \
             answered, in {took}"
        ),
        _ => println!(
            "launch-path:   the script stage: no script ran at the open, so no worker was \
             started ({took})"
        ),
    }
}

/// The complaint a first-page child earns by starting a script worker before its frame was drawn.
///
/// **A count, judged on every machine**: `CLAUDE.md` principle 2's "[n]othing on the launch path
/// waits for warmth" has a script-shaped twin in RFC 0008 section 6.6 — the open sequence runs
/// after the first present — and a runner that started its worker while page one was being
/// interpreted would have put a process's start in front of the first page (ADR 1620).
fn started_before_the_frame(fields: &Fields, path: &str) -> Option<String> {
    let before = field(fields, "script_before_frame")?;
    (before > 0.0).then(|| {
        format!(
            "{path}: {before:.0} script worker(s) started before page one's frame was drawn — the \
             open sequence runs after the first present and no trigger comes before it"
        )
    })
}

/// Whether `pdf-script-worker` is where the script stage's runner looks for it, asked once.
///
/// The three places `ScriptWorker` searches — the variable that names it, beside this binary, and
/// one directory up, where Cargo puts programs — because the runner finds it there or nowhere.
/// **Absence is printed and counted rather than failed**, as a missing `valgrind` is: only this
/// gate's own sequence builds the worker (trap 10), and a stage that could not start one measured
/// nothing rather than something faster.
fn script_worker_is_here() -> bool {
    static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HERE.get_or_init(|| {
        if let Some(named) = std::env::var_os(pdf_script_worker::WORKER_PATH_VARIABLE) {
            return Path::new(&named).is_file();
        }
        let name = format!(
            "{}{}",
            pdf_script_worker::WORKER_PROGRAM,
            std::env::consts::EXE_SUFFIX
        );
        std::env::current_exe()
            .ok()
            .and_then(|exe| pdf_sandbox::beside::program(&exe, &name))
            .is_some()
    })
}

/// Where `pdf-script-worker`'s example [`FIRST_RUN_PROGRAM`] is, if it is built: the Cargo profile's
/// `examples/`, beside the profile this binary was built in (ADR 3934).
///
/// **Absence is printed and counted rather than failed**, as a missing worker is: only this
/// gate's own sequence builds the example (trap 10), and a stage that could not run it counted
/// nothing rather than something smaller.
fn first_run_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let profile = pdf_sandbox::beside::cargo_profile_directory(&exe).ok()?;
    let program = profile.join("examples").join(format!(
        "{FIRST_RUN_PROGRAM}{}",
        std::env::consts::EXE_SUFFIX
    ));
    program.is_file().then_some(program)
}

/// The bring-up child's steps on one line: what each cost and what is left of the figure.
fn print_device_thread(fields: &Fields) {
    let at = |key: &str| field(fields, key);
    let named = [
        "device_wake_ms",
        "device_instance_ms",
        "device_check_ms",
        "device_adapter_ms",
        "device_request_ms",
    ]
    .iter()
    .filter_map(|key| at(key))
    .sum::<f64>();
    let shown = |key: &str| at(key).map_or_else(|| "-".to_owned(), |value| format!("{value:.1}"));
    println!(
        "launch-path:   the device thread: render-node wake {} + instance {} + adapter check {} + \
         adapter {} + request_device {} + the device's assembly and the host's {:.1} ms",
        shown("device_wake_ms"),
        shown("device_instance_ms"),
        shown("device_check_ms"),
        shown("device_adapter_ms"),
        shown("device_request_ms"),
        (at("bring_up_wall_ms").unwrap_or(0.0) - named).max(0.0),
    );
}

/// What the first frame was made of on the device thread — the span between "first render
/// requested" and "first frame drawn" on the timeline, which is the frame and nothing else.
///
/// Read off the backend's own [`render_raster::FrameCost`] and the spans raster named inside it
/// (ADR 1558): the scene's translation, the device's encode, transfer and drawing passes, the
/// headless readback that stands in for a window's present, and every one-off the frame absorbed
/// by name — a pipeline compiled on first use is one, and it is the thing `CLAUDE.md` principle 2
/// forbids the launch path to wait for.
fn print_first_frame(fields: &Fields) {
    let at = |key: &str| field(fields, key).unwrap_or(0.0);
    let device = at("frame_device_ms");
    let parts = at("frame_encode_ms") + at("frame_upload_ms") + at("frame_execute_ms");
    let readback = at("frame_readback_ms");
    let named = fields
        .iter()
        .find(|(name, _)| name == "frame_named")
        .map_or("-", |(_, value)| value.as_str());
    println!(
        "launch-path:   the first frame: scene {:.1} ms, device {device:.1} = encode {:.1} + \
         transfer {:.1} + execute {:.1} + readback {readback:.1} + elsewhere {:.1}; named inside \
         it: {}",
        at("frame_scene_ms"),
        at("frame_encode_ms"),
        at("frame_upload_ms"),
        at("frame_execute_ms"),
        (device - parts - readback).max(0.0),
        named.replace('_', " ").replace(',', ", ").replace('@', " "),
    );
}

/// A frame's cost as the child's fields: each stage in milliseconds, and raster's named spans as
/// `name@ms` pairs joined by commas, a name's spaces written as underscores so that the line stays
/// one `key=value` per field.
fn frame_fields(
    cost: &render_raster::FrameCost,
    named: &[(&'static str, Duration)],
) -> Vec<(&'static str, String)> {
    let ms = |duration: Duration| format!("{:.3}", duration.as_secs_f64() * 1e3);
    let named = if named.is_empty() {
        "-".to_owned()
    } else {
        named
            .iter()
            .map(|(name, spent)| format!("{}@{}", name.replace(' ', "_"), ms(*spent)))
            .collect::<Vec<_>>()
            .join(",")
    };
    vec![
        ("frame_scene_ms", ms(cost.scene)),
        ("frame_device_ms", ms(cost.device)),
        ("frame_encode_ms", ms(cost.encode)),
        ("frame_upload_ms", ms(cost.upload)),
        ("frame_execute_ms", ms(cost.execute)),
        ("frame_readback_ms", ms(cost.readback)),
        ("frame_named", named),
    ]
}

fn field(fields: &Fields, key: &str) -> Option<f64> {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .and_then(|(_, value)| value.parse().ok())
}

/// What [`memory_high_water`] read of one row: the medians over its children, in mebibytes.
struct HighWater {
    /// The figure banded: the median of each child's allocation beyond its own device's.
    beyond: f64,
    /// The least and the most of those differences, printed beside the median.
    least: f64,
    /// See [`HighWater::least`].
    most: f64,
    /// The median of the children's whole allocation, device included; printed, unbanded.
    allocated: f64,
    /// The median of the children's devices' own allocation; printed, unbanded.
    device: f64,
    /// The fields of the child whose difference is the median, for the figure's [`Sample`].
    fields: Fields,
}

/// The memory high-water of `document`'s first page: [`MEMORY_SAMPLES`] children of phase
/// `first-page-device-first` with their huge pages off, each one's allocation less its own
/// device's (ADR 3957).
fn memory_high_water(document: &Path) -> Result<HighWater, String> {
    let mut children = Vec::with_capacity(MEMORY_SAMPLES);
    for _ in 0..MEMORY_SAMPLES {
        let fields = run_phase(
            &format!("first-page-device-first{SMALL_PAGES}"),
            Some(document),
        )?;
        if field(&fields, "small_pages") != Some(1.0) {
            return Err(format!(
                "a memory child says its huge pages were {}, not off, so its figure is not the \
                 one the band was taken from",
                fields
                    .iter()
                    .find(|(key, _)| key == "small_pages")
                    .map_or("not reported", |(_, value)| value.as_str())
            ));
        }
        let allocated = anonymous_high_water_mib(&fields);
        let (Some(peak), Some(mapped)) = (
            field(&fields, "device_peak_kib"),
            field(&fields, "device_mapped_kib"),
        ) else {
            return Err("a memory child did not read its device's own allocation".to_owned());
        };
        let device = (peak - mapped).max(0.0) / 1024.0;
        children.push((allocated - device, allocated, device, fields));
    }
    let median = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values.get(values.len() / 2).copied()
    };
    let allocated = median(children.iter().map(|child| child.1).collect());
    let device = median(children.iter().map(|child| child.2).collect());
    children.sort_by(|one, other| one.0.total_cmp(&other.0));
    let least = children.first().map(|child| child.0);
    let most = children.last().map(|child| child.0);
    let middle = children.len() / 2;
    match (
        children.into_iter().nth(middle),
        least,
        most,
        allocated,
        device,
    ) {
        (Some((beyond, _, _, fields)), Some(least), Some(most), Some(allocated), Some(device)) => {
            Ok(HighWater {
                beyond,
                least,
                most,
                allocated,
                device,
                fields,
            })
        }
        _ => Err("no memory child was sampled".to_owned()),
    }
}

/// The live heap's peak in `phase` of [`HEAP_PROGRAM`] on `document`: the median of `samples`
/// children's, the least and the most of them, in mebibytes, and the median child's fields
/// (ADR 4533).
fn heap_peak(phase: &str, document: &Path, samples: usize) -> Result<HeapPeak, String> {
    let program = heap_program().ok_or_else(|| {
        format!(
            "no {HEAP_PROGRAM} beside this binary: build it with `cargo build --release -p \
             viewer-ui --example {HEAP_PROGRAM}`"
        )
    })?;
    let mut children = Vec::with_capacity(samples);
    for _ in 0..samples {
        let fields = run_child(&program, &[], phase, Some(document))?;
        let Some(bytes) = field(&fields, "heap_peak_bytes") else {
            return Err(format!("a {HEAP_PROGRAM} child did not count its heap"));
        };
        children.push((bytes / MIB, fields));
    }
    children.sort_by(|one, other| one.0.total_cmp(&other.0));
    let least = children.first().map(|child| child.0);
    let most = children.last().map(|child| child.0);
    let middle = children.len() / 2;
    match (children.into_iter().nth(middle), least, most) {
        (Some((held, fields)), Some(least), Some(most)) => Ok(HeapPeak {
            held,
            least,
            most,
            fields,
        }),
        _ => Err(format!("no {HEAP_PROGRAM} child was sampled")),
    }
}

/// What [`heap_peak`] read.
struct HeapPeak {
    /// The figure banded: the median child's peak, in mebibytes.
    held: f64,
    /// The least of the children's peaks, printed beside the median.
    least: f64,
    /// The most of them, printed beside the median.
    most: f64,
    /// The median child's fields, for the figure's [`Sample`].
    fields: Fields,
}

/// [`HEAP_PROGRAM`] in this Cargo profile's `examples/`, where it was built.
fn heap_program() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let profile = pdf_sandbox::beside::cargo_profile_directory(&exe).ok()?;
    let program = profile
        .join("examples")
        .join(format!("{HEAP_PROGRAM}{}", std::env::consts::EXE_SUFFIX));
    program.is_file().then_some(program)
}

/// How much of a child's high-water mark was memory *this program* asked for, in mebibytes.
///
/// **The figure judged in place of the process's own high-water, and the reason is measured
/// rather than argued (ADR 0910).** `VmHWM` counts every resident page, and in a process that has
/// brought a graphics device up nine tenths of them are pages of a *mapped file* — the Vulkan
/// loader's shared objects, `libLLVM.so` and `libgallium.so` above all. How many of those the
/// kernel keeps resident is decided by the page cache and by fault-around, not by this program:
/// evicting those two libraries and changing nothing else moved the whole-process figure by 25%
/// and this one by 30 KiB. So the high-water this gate holds to a band is the *anonymous* one —
/// what the allocator asked the kernel for — and `VmHWM` is printed beside it, unbanded.
///
/// `Rss - Anonymous` is read a moment *before* `VmHWM` in the child, so subtracting it from a
/// high-water cannot go negative in the ordinary case; `saturating_sub` covers the case where the
/// resident set grew between the two reads, which would otherwise print a wrapped figure.
fn anonymous_high_water_mib(fields: &Fields) -> f64 {
    let peak = field(fields, "peak_kib").unwrap_or(0.0);
    let mapped = field(fields, "mapped_kib").unwrap_or(0.0);
    (peak - mapped).max(0.0) / 1024.0
}

/// What an open child allocated *in its open*, and what it had allocated before it, in
/// mebibytes: its anonymous high-water ([`anonymous_high_water_mib`]) less its anonymous pages
/// just before the open ([`anonymous_resident_kib`]). `None` where the child did not read the
/// second.
///
/// **The figure before the open is the loader's and the harness's, and the layout's.** A
/// position-independent executable's writable segment is relocated at load, and every page the
/// relocations write becomes a private, anonymous page of the binary's own mapping: how many
/// pages that is follows the segment's size and where it falls against a page boundary, which
/// code anywhere in the workspace moves. That term is in the high-water and in the figure before
/// the open alike, so it leaves by the subtraction, as the device's own allocation leaves
/// [`Row::peak_anon_mib`] (ADRs 2667, 4055).
fn open_allocation_mib(fields: &Fields) -> Option<(f64, f64)> {
    let before = field(fields, "before_anonymous_kib")? / 1024.0;
    Some(((anonymous_high_water_mib(fields) - before).max(0.0), before))
}

/// The CPUs the running machine is fastest on, as `taskset -c` spells them: those whose
/// `cpufreq/cpuinfo_max_freq` is the highest any CPU states.
///
/// **Derived from the machine rather than written down, because on a processor with two classes
/// of core an unpinned clock is a lottery.** Where it was found, an AMD Ryzen AI 9 HX 370 with
/// four Zen 5 cores at 5.16 GHz and eight denser Zen 5c cores at 3.29 GHz, a process the
/// scheduler put on the second kind ran a *fixed, serial, in-memory* probe in twice the time —
/// measured with a load average under two — so no band could span an unpinned wall-clock figure
/// there (ADRs 0884, 0894).
///
/// `None` where every CPU states the same speed, or none states one — one class of core, or no
/// `cpufreq` at all, which is the usual case on a server, a virtual machine and CI: there is then
/// nothing to choose between and nothing to pin.
///
/// Only the CPUs this process may run on are asked, so that a pinned child stays on the ones the
/// run was started on (ADR 9805).
fn the_performance_cores() -> Option<String> {
    let mut speeds: Vec<(usize, u64)> = Vec::new();
    let allowed = physical_cores::the_cpus_this_process_may_run_on();
    for cpu in 0..1024_usize {
        if allowed
            .as_ref()
            .is_some_and(|allowed| !allowed.contains(&cpu))
        {
            continue;
        }
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
        let Ok(text) = std::fs::read_to_string(&path) else {
            break;
        };
        let Ok(speed) = text.trim().parse::<u64>() else {
            return None;
        };
        speeds.push((cpu, speed));
    }
    let fastest = speeds.iter().map(|&(_, speed)| speed).max()?;
    if speeds.iter().all(|&(_, speed)| speed == fastest) {
        return None;
    }
    let list: Vec<String> = speeds
        .iter()
        .filter(|&&(_, speed)| speed == fastest)
        .map(|&(cpu, _)| cpu.to_string())
        .collect();
    Some(list.join(","))
}

/// The one-minute load average, and how many tasks are runnable right now out of how many.
///
/// `/proc/loadavg`'s first and fourth fields. **They answer two different questions and the gate
/// needs both**: the average is a statement about the last minute, decaying with a time constant
/// of a minute, and the runnable count is what the kernel sees at this instant. A figure here is
/// milliseconds long, so the instant is what actually shapes it — and the instant is also far too
/// noisy to band, because a single sample of it says nothing about the tens of children a figure
/// is made of. So the *average* is what [`the_load_ceiling`] is compared against, and the runnable
/// count is printed beside it so that a reader can see when the two disagree.
///
/// `None` where there is no `/proc`, which is every platform but Linux.
fn load_average() -> Option<(f64, u64, u64)> {
    let text = std::fs::read_to_string("/proc/loadavg").ok()?;
    let mut fields = text.split_whitespace();
    let average = fields.next()?.parse().ok()?;
    let entities = fields.nth(2)?;
    let (runnable, total) = entities.split_once('/')?;
    Some((average, runnable.parse().ok()?, total.parse().ok()?))
}

/// The load a figure is judged under: how many of the processors `tools/daily-clocks.sh` handed
/// this run are busy (ADR 9805), and where it handed none the one-minute load average of the whole
/// machine, which is `None` where there is no `/proc`.
fn the_load() -> Option<f64> {
    match own_processors::handed() {
        Some(handed) => Some(handed.busy()),
        None => load_average().map(|(average, ..)| average),
    }
}

/// The load above which a figure with a clock in it is re-taken and then declined: the ceiling
/// handed over with the processors where [`the_load`] reads those, and else the load average below.
///
/// **The physical cores this process may run on, derived rather than written down**, and the
/// derivation is
/// the one thing that makes this a threshold rather than a superstition. A load average of one per
/// physical core is the point at which a freshly woken child can no longer be given a core of its
/// own: above it the scheduler has to put somebody on the other hardware thread of a core this
/// gate's child is already on, and what that costs was measured — eight spinning processes
/// on exactly the eight CPUs these children are pinned to raised a warm open 43% and the
/// calibration probe 74% while the kernel's own wait counter read *exactly zero* in all twenty
/// samples (ADR 0916). That is contention with nothing to subtract, so the only honest answer is
/// to decline the figure, and this is where the declining starts.
///
/// On the machine these bands were taken on it comes to twelve, which is also the number three
/// rounds in one week used by instinct when they declined to run this gate at all. The instinct
/// was right and the derivation is why.
///
/// The cores counted are the ones in this process's affinity mask, never more than
/// [`std::thread::available_parallelism`] — not every CPU the kernel lists, which on the server VM
/// is 48 against this user's 32 ([`physical_cores`], ADR 3959).
///
/// `f64::INFINITY` where neither the mask nor [`std::thread::available_parallelism`] can be read: a machine this gate cannot ask about is not a machine to decline on, and the
/// run says the ceiling is unknown rather than silently judging or silently declining.
///
/// **Not a `gate_ratchet` bound, and it is worth saying why once.** That crate is for a number
/// this *tree* must not exceed, printed beside the population it bounds so that a creep toward it
/// is visible; a ratchet has a direction. This is a property of the **machine**, computed on every
/// run from the kernel's own topology, and "the load average must not grow" is not a claim
/// anything here could make. It is printed beside every figure it declines and in the run's own
/// header, which is the half of `gate_ratchet`'s rule that applies to it. ADR 1226.
fn the_load_ceiling() -> f64 {
    static CEILING: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *CEILING.get_or_init(|| {
        if let Some(handed) = own_processors::handed() {
            return handed.ceiling;
        }
        physical_cores::this_process_may_run_on()
            .and_then(|cores| u32::try_from(cores).ok())
            .map_or(f64::INFINITY, f64::from)
    })
}

/// Whether this run was asked for the figures that are wall clocks.
///
/// Asked once, because a run that measured half its figures under one answer and half under the
/// other would print a table nobody could read. See [`CLOCK_FIGURES`].
fn clocks_are_wanted() -> bool {
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| std::env::var(CLOCK_FIGURES).is_ok())
}

/// The calibration document every child is handed, set once by the gate.
///
/// A `OnceLock` rather than an environment variable of the parent's, because setting one is
/// `unsafe` since Rust 2024 and there is nothing to be gained by it: the value is this process's
/// own and it reaches the children through their own environment.
static CALIBRATION_DOCUMENT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// The core list every child is pinned to, asked for once.
///
/// `None` where the machine has nothing to choose between, or where `taskset` is not installed —
/// in which case the gate says so once and the figures are the machine's own lottery.
fn pinning() -> Option<String> {
    static CORES: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    CORES
        .get_or_init(|| {
            let cores = the_performance_cores()?;
            Child::new("taskset")
                .arg("--version")
                .output()
                .ok()
                .filter(|output| output.status.success())
                .map(|_| cores)
        })
        .clone()
}

/// Runs one phase in a fresh child and reads the line it printed.
///
/// The child is this same test binary, re-executed with a filter that selects [`launch_probe`] —
/// `pdf-vfs`'s `tests/confined.rs` idiom. `--test-threads=1` and `--nocapture` are what make the
/// child's own line reach this process's pipe.
fn run_phase(phase: &str, document: Option<&Path>) -> Result<Fields, String> {
    let exe = std::env::current_exe().map_err(|error| format!("no current exe: {error}"))?;
    run_child(
        &exe,
        &["--exact", "launch_probe", "--nocapture", "--test-threads=1"],
        phase,
        document,
    )
}

/// Runs `exe` with `arguments` as a child of [`run_phase`]'s kind — the same pinning, pool and
/// environment — and reads the line it printed. [`HEAP_PROGRAM`] is the other program run so.
fn run_child(
    exe: &Path,
    arguments: &[&str],
    phase: &str,
    document: Option<&Path>,
) -> Result<Fields, String> {
    // Pinned to the machine's fastest cores where it has more than one kind, and never to a
    // list this file wrote down: see [`the_performance_cores`].
    //
    // **And rayon is given the cores the child is pinned to, never the caller's
    // `RAYON_NUM_THREADS`** — `turn_path`'s rule (trap 122). A child that inherits the variable
    // measures the pool its caller chose: `tools/bounded.sh` sets four for a locked run and a
    // share of the machine for an unlocked one (ADR 1766), so the same binary's first page would
    // run on two pools of different widths depending on who started the gate. Where the child is
    // not pinned the variable is removed, and rayon finds the machine by itself (ADR 1646).
    let mut child = if let Some(cores) = pinning() {
        let mut wrapper = Child::new("taskset");
        let count = cores.split(',').count();
        wrapper
            .arg("-c")
            .arg(cores)
            .arg(exe)
            .env("RAYON_NUM_THREADS", count.to_string());
        wrapper
    } else {
        let mut bare = Child::new(exe);
        bare.env_remove("RAYON_NUM_THREADS");
        bare
    };
    if let Some(calibration) = CALIBRATION_DOCUMENT.get() {
        child.env(CALIBRATION_PATH, calibration);
    }
    child
        .args(arguments)
        // **No display, deliberately.** Every figure here is measured headless, and a graphics
        // stack that finds a `DISPLAY` it has no authority cookie for spends the difference
        // failing an X handshake — which this machine's agent user does on every run, printing
        // *Authorization required* twice per child. What is wanted is the device's own cost.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env(PHASE, phase);
    if let Some(path) = document {
        child.env(DOCUMENT_PATH, path);
    }
    let shaders = if phase.ends_with(COLD_SHADERS) {
        let empty = EmptyShaderCache::new()?;
        for variable in SHADER_CACHE_VARIABLES {
            child.env(variable, empty.path());
        }
        Some(empty)
    } else {
        None
    };
    if let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        child.env(SPAWNED, now.as_nanos().to_string());
    }
    let output = child
        .output()
        .map_err(|error| format!("the {phase} child did not run: {error}"))?;
    let written = shaders.as_ref().map(EmptyShaderCache::written_kib);
    let said = String::from_utf8_lossy(&output.stdout);
    let line = said
        .lines()
        .find_map(|line| line.find(MARKER).map(|at| &line[at..]))
        .ok_or_else(|| {
            // Its own words, and its `stderr` where it had none: a gate whose child died must
            // say what the child said, or a round debugging it has only "nothing happened".
            let failure = said
                .lines()
                .find_map(|line| line.find("failed ").map(|at| &line[at..]))
                .map_or_else(
                    || {
                        let complaint = String::from_utf8_lossy(&output.stderr);
                        let last = complaint
                            .lines()
                            .rev()
                            .take(3)
                            .collect::<Vec<_>>()
                            .join(" / ");
                        format!("{} — its last words: {last}", output.status)
                    },
                    str::to_owned,
                );
            format!("the {phase} child measured nothing: {failure}")
        })?;
    let mut fields: Fields = line
        .split_whitespace()
        .skip(1)
        .filter_map(|piece| piece.split_once('='))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    if let Some(written) = written {
        fields.push(("shader_cache_written_kib".to_owned(), written.to_string()));
    }
    Ok(fields)
}

/// A [`COLD_SHADERS`] child's driver cache: a directory of its own, empty when the child starts,
/// removed when this is dropped.
struct EmptyShaderCache {
    directory: PathBuf,
}

impl EmptyShaderCache {
    /// A fresh directory beside the gate's other files, named for this process and a count, so
    /// that no two children and no two gates share one.
    fn new() -> Result<Self, String> {
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let parent = cache_directory().unwrap_or_else(std::env::temp_dir);
        let directory = parent.join(format!("shaders-{}-{made}", std::process::id()));
        // A directory a killed gate left behind under the same name is not empty.
        drop(std::fs::remove_dir_all(&directory));
        std::fs::create_dir_all(&directory).map_err(|error| {
            format!("no empty shader cache at {}: {error}", directory.display())
        })?;
        Ok(Self { directory })
    }

    fn path(&self) -> &Path {
        &self.directory
    }

    /// How many kibibytes the child's driver wrote under the directory, every file at any depth.
    fn written_kib(&self) -> u64 {
        fn bytes_under(directory: &Path) -> u64 {
            let Ok(entries) = std::fs::read_dir(directory) else {
                return 0;
            };
            entries
                .filter_map(Result::ok)
                .map(|entry| match entry.file_type() {
                    Ok(kind) if kind.is_dir() => bytes_under(&entry.path()),
                    Ok(_) => entry.metadata().map_or(0, |data| data.len()),
                    Err(_) => 0,
                })
                .sum()
        }
        bytes_under(&self.directory).div_ceil(1024)
    }
}

impl Drop for EmptyShaderCache {
    fn drop(&mut self) {
        // What is left behind is a directory under the build's own, and the next gate's name for
        // it is removed before use; nothing else could be done with the failure.
        drop(std::fs::remove_dir_all(&self.directory));
    }
}

/// How many thousands of instructions a child running `phase` on `document` executes in this
/// program's own object, how many it executes in all, and the numbers it said — counted by
/// callgrind.
///
/// Three phases are counted: [`phase_count_open`], the open and nothing else,
/// [`phase_count_first_frame`], the program's sequence to page one's render request (ADR 2944), and
/// [`SCRIPT_STAGE`], the open sequence's first run alone, in the example [`FIRST_RUN_PROGRAM`]
/// rather than in this binary (ADR 3934).
///
/// **The one figure here with no machine in it**, and the reason it is here (ADR 0917). Every other
/// duration this gate judges is a claim about an afternoon, and the check file's own header now
/// says what such a claim is worth on a machine three rounds share. An instruction count is not
/// that kind of claim: it does not move with a processor's clock, with a neighbour inside the
/// same core, with the page cache or with the disk, so it can be judged on any machine under any
/// load — and *did opening a document become more expensive* is the question principle 2 asks a
/// cold-open gate, answered without a stopwatch.
///
/// Measured over five consecutive runs of each document at one-minute load averages between 6
/// and 12, the four figures moved by at most 0.03% and two of them not at all. The residue is
/// this program's hash seeds, which are the process's own and differ from run to run; the bands
/// are the observed range widened by half a percent on each side, which is forty times tighter
/// than the clock bands beside them.
///
/// **Only the instructions executed in this program's own object are the figure** (ADR 2666).
/// The rest of the process is two other parties' work. The dynamic loader relocates the binary
/// before `main`, and what that costs is the link editor's decision: the same binary linked by
/// GNU `ld` carries `DT_RELACOUNT`, which sends the loader's fifteen thousand relative relocations
/// down its quick loop, and linked by `mold` it does not, so the loader executed 820 thousand
/// instructions against 503 on the server VM — 320 thousand on every row, from a linker named in a
/// user's cargo configuration and not in this tree. The C library's `malloc`, `memcpy` and
/// `memset` are the system's, and on the rows the server VM read past the notebook's bands with
/// the notebook's linker the excess was about a tenth of the C library's share of each open.
/// Every thread is counted, so work moved off the opening thread is still in the figure; the
/// whole-process total is returned and printed beside it, unbanded.
///
/// Each child does its sequence and stops: no calibration probe and no `/proc`, because every
/// instruction beside the sequence is an instruction in the figure. It is not
/// pinned — a count does not care which core runs it — and it costs a fifth of a second for
/// three of the documents and two fifths for the 1023-page one.
fn counted_kinstructions(
    phase: &str,
    document: &Path,
    into: &Path,
) -> Result<(f64, f64, HashMap<String, f64>), String> {
    let exe = if phase == SCRIPT_STAGE {
        first_run_program().ok_or_else(|| format!("no {FIRST_RUN_PROGRAM} example is built"))?
    } else {
        std::env::current_exe().map_err(|error| format!("no current exe: {error}"))?
    };
    let profile = into.join(format!("callgrind-{phase}.out"));
    // Removed rather than overwritten, so that a run in which valgrind produced nothing reads
    // the *previous* run's total and reports it as this one's (trap 10a — a stale artefact is a
    // measurement of the past wearing today's date).
    let _ = std::fs::remove_file(&profile);
    let mut child = Child::new("valgrind");
    child
        .arg("--tool=callgrind")
        .arg(format!("--callgrind-out-file={}", profile.display()))
        // **A cleared environment, and it is not tidiness.** Every byte of a process's
        // environment is copied and walked at start-up, so the same binary counted under `cargo
        // test` and counted from a shell differed by 22 thousand instructions — a figure that
        // moved with *how the gate was invoked* would not be the property of the program this
        // row claims it is. Two variables in, and one more for the first frame; the script
        // stage's program is given its document as an argument and nothing in its environment.
        // Cleared before any is set, since clearing also drops the ones set.
        .env_clear();
    // **The script stage is another program, collected inside its first run alone** (ADR 3934):
    // the open and the sequence's bookkeeping around the run are the other two figures' work, and
    // callgrind's toggle turns collection on at the function's entry and off at its return.
    if phase == SCRIPT_STAGE {
        child
            .arg(format!("--toggle-collect=*{FIRST_RUN_FUNCTION}*"))
            .arg(&exe)
            .arg(document);
    } else {
        child
            .arg(&exe)
            .args(["--exact", "launch_probe", "--nocapture", "--test-threads=1"])
            .env(PHASE, phase)
            .env(DOCUMENT_PATH, document);
    }
    // **The first frame is counted with rayon's pool at one thread** (ADR 2944). Page one's
    // interpretation decodes its images ahead of their `Do`s on the pool (ADR 1321), and how much
    // of that the walk ahead does before the interpreter reaches each image is a race between
    // threads: four children of HEAD read the font-walk row from 66.7 to 91.8 million, the higher
    // ones decoding its images twice, and the idle workers' search for work moved the 57-page
    // row by 6 %. One thread turns the decode ahead off (it asks for two) and leaves each image
    // decoded once, by the interpreter: the same four children then agree to 0.005 %. What that
    // costs is written in the ADR; the open does not touch the pool and is counted as it was.
    if phase == FIRST_FRAME {
        child.env("RAYON_NUM_THREADS", "1");
    }
    let output = child
        .output()
        .map_err(|error| format!("valgrind did not run: {error}"))?;
    let said = String::from_utf8_lossy(&output.stdout);
    // **The count is a number whatever the child did**, so the child has to say it opened
    // something: a process that failed to find the document executes fewer instructions and
    // would read as a win (trap 16).
    let fields: HashMap<String, f64> = said
        .lines()
        .find_map(|line| line.find(MARKER).map(|at| &line[at..]))
        .map(stage_said)
        .filter(|fields| fields.contains_key("pages"))
        .ok_or_else(|| {
            format!(
                "the counted {phase} said nothing: {} / {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
                    .lines()
                    .next_back()
                    .unwrap_or("no stderr")
            )
        })?;
    // A script stage that ran no script never entered the collected function, so its profile
    // charges nothing to any object; the caller reads the zero runs and says so.
    if phase == SCRIPT_STAGE && fields.get("runs").is_none_or(|&runs| runs < 1.0) {
        return Ok((0.0, 0.0, fields));
    }
    let (own, total) = callgrind::instructions(&profile, &exe)?;
    Ok((own / 1e3, total / 1e3, fields))
}

/// What the counted script stage's own line, `measured pages=<n> runs=<n> finished=<0|1>`, says
/// about the run it counted.
#[derive(Debug, PartialEq, Eq)]
enum StageReading {
    /// The first run ran and finished, so its count is the figure.
    Counts,
    /// No script ran at the open, and the row bands no count, so there is nothing to judge.
    RanNothing,
    /// The count is not the first run's: a reason, naming the row, the gate fails with.
    Complaint(String),
}

/// Reads the counted script stage's line for the row at `path`, whose band on the count is
/// `banded`.
///
/// A row banded on a first run that ran none, or whose first run did not finish, counted less than
/// the run and would read as a win (trap 16), so each is a complaint that names the row and what
/// the run did.
fn read_counted_stage(path: &str, said: &HashMap<String, f64>, banded: bool) -> StageReading {
    if said.get("runs").is_none_or(|&runs| runs < 1.0) {
        if banded {
            StageReading::Complaint(format!(
                "{path}: the counted script stage ran no script at the open"
            ))
        } else {
            StageReading::RanNothing
        }
    } else if said.get("finished").is_none_or(|&ran| ran < 1.0) {
        StageReading::Complaint(format!(
            "{path}: the counted script stage's first run did not finish"
        ))
    } else {
        StageReading::Counts
    }
}

/// A reason the gate fails, as a line of the report's own prefix (ADR 4730).
///
/// `tools/state.sh launch` keeps only the lines that open `launch-path:`, so a reason that reached
/// only the panic's message left a failed run printing a table in which every figure held its
/// band. A reason spread over lines is joined onto one, because the filter keeps a line, not a
/// message.
fn failure_line(complaint: &str) -> String {
    format!(
        "launch-path: FAILED {}",
        complaint
            .split('\n')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" / ")
    )
}

/// Drops one file's pages from the page cache, and says whether it could.
///
/// `posix_fadvise(POSIX_FADV_DONTNEED)`, which is what `dd oflag=nocache` is, and which an
/// unprivileged user may do to a file they can open for writing. `/proc/sys/vm/drop_caches` is
/// root's and is not available here — and it would be the wrong instrument anyway, since it
/// empties the *machine's* cache and would evict every neighbouring round's working set.
///
/// `conv=fdatasync` first, because a page that is still dirty cannot be dropped, and
/// `conv=notrunc` with `count=0` so that nothing is written: the file is opened for writing and
/// zero bytes go into it.
fn drop_the_page_cache(path: &Path) -> Result<(), String> {
    let output = Child::new("dd")
        .arg("if=/dev/null")
        .arg(format!("of={}", path.display()))
        .arg("oflag=nocache")
        .arg("conv=notrunc,fdatasync")
        .arg("count=0")
        .output()
        .map_err(|error| format!("dd did not run: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "dd refused: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// How many kibibytes of one file are in the page cache, or `None` where nothing here can say.
///
/// **What makes a dropped cache a measurement rather than an intention** (ADR 2158). A drop is
/// advice, and on `tmpfs` — where the pages *are* the file — `dd oflag=nocache` succeeds and the
/// file stays resident to the last byte, so a cold figure taken there is a warm one under the cold
/// one's name, and nothing in its clock says so. `fincore` asks `mincore(2)` about a mapping of
/// the file, which faults nothing in, so the question does not change its own answer. A machine
/// without it is told once at the top of the run, and its cold figures are judged unasked, as
/// they were before this existed.
fn left_in_the_cache_kib(path: &Path) -> Option<f64> {
    let output = Child::new("fincore")
        .args(["--bytes", "--noheadings", "--output", "RES"])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let bytes: f64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .ok()?;
    Some(bytes / 1024.0)
}

/// Where the copies this gate drops the page cache of live.
///
/// **A copy, and never the repository's own file.** Dropping a file's cache means opening it for
/// writing, and a gate that opens a document of `doc/` for writing is one bad flag away from
/// changing it. The copy is made once per run, beside the build directory rather than under
/// `/tmp`, which on this machine is a `tmpfs` whose pages cannot be dropped at all.
fn cache_directory() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let directory = pdf_sandbox::beside::cargo_profile_directory(&exe)
        .ok()?
        .join("launch-path");
    std::fs::create_dir_all(&directory).ok()?;
    Some(directory)
}

/// Fails the gate before it measures anything when this binary was built under `profile` and the
/// bands are a claim about `stated` (ADR 9455).
///
/// A refusal rather than a printed note, because the counted rows are judged under any load, and
/// nothing else stopped them being judged under any profile: a `cargo test` without `--release`
/// would hold a program nobody runs to bands taken on the one a person runs. An instruction count
/// is the compiled program's, and the optimiser is the larger part of what a profile changes
/// ([`profile_of_this_binary`]); the three programs the gate starts are found in this profile's
/// directory as well, where `cargo test` rebuilds none of them.
fn refuse_another_profile(profile: &str, stated: &str) {
    assert!(
        profile == stated,
        "launch-path: REFUSED — this binary was built under `{profile}`, and every band in \
         doc/checks/launch-path.toml, counted or clock, is a claim about `{stated}`; run it as \
         `cargo test --profile {stated} -p viewer-ui --test launch_path -- --ignored \
         --nocapture` (ADR 9455)"
    );
}

/// A run under another profile than the bands' is refused before it measures anything (ADR 9455).
#[test]
#[should_panic(expected = "REFUSED")]
fn a_gate_under_another_profile_is_refused() {
    refuse_another_profile("debug", "release");
}

/// The profile the bands are stated for is not refused.
#[test]
fn a_gate_under_the_bands_own_profile_is_not_refused() {
    refuse_another_profile("release", "release");
}

/// Which cargo profile this binary was built with, from the directory it sits in.
///
/// Derived rather than assumed, and it decides whether the gate runs at all: `[profile.gates]`
/// costs `Document::open` between 4.06% and 12.30% against `[profile.release]` (`Cargo.toml`),
/// which is wider than these bands, so a figure taken under the wrong profile is a figure about
/// a program nobody runs. The directory is `pdf_sandbox::beside`'s, which reads both of Cargo's
/// layouts for a test executable (ADR 2914).
fn profile_of_this_binary() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            pdf_sandbox::beside::cargo_profile_directory(&exe)
                .ok()?
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "unknown".to_owned())
}

/// Fails the gate if this build cannot reach the sandboxed image decoder.
///
/// `DCTDecode`, `CCITTFaxDecode`, `JBIG2Decode` and `JPXDecode` are decoded by a separate program, and Cargo
/// does not build another package's binaries when it tests this one (trap 10). A launch that
/// cannot decode an image is a *faster* launch, so without this the numbers below would improve
/// silently on a build that draws less (trap 16, ADR 0557).
#[expect(
    clippy::panic,
    reason = "a gate that cannot decode the images it is timing must stop rather than print a \
              number about a different program"
)]
fn require_the_sandbox() {
    if let Err(error) = pdf_model::image::sandboxed_decoder() {
        panic!(
            "the sandboxed image decoder is not available, so the figures below would be \
             wrong: {error}"
        );
    }
}

/// The smallest of `samples` runs of one phase, and the fields the quickest of them printed.
fn one_attempt(
    phase: &str,
    key: &str,
    document: Option<&Path>,
    samples: usize,
    before_each: &mut dyn FnMut() -> Result<Fields, String>,
) -> Result<(f64, Fields), String> {
    let mut best: Option<(f64, Fields)> = None;
    for _ in 0..samples {
        // Whatever the caller measured while preparing this sample joins the sample's own
        // fields: the cold arm's `io_ms` is the disk's state at the moment this child read, and
        // it is paired with the figure exactly as the child's own calibration is.
        let mut prepared = before_each()?;
        let mut fields = run_phase(phase, document)?;
        fields.append(&mut prepared);
        let value =
            field(&fields, key).ok_or_else(|| format!("the {phase} child printed no {key}"))?;
        if best.as_ref().is_none_or(|(seen, _)| value < *seen) {
            best = Some((value, fields));
        }
    }
    best.ok_or_else(|| format!("{phase} was not sampled at all"))
}

/// One figure, taken again while the machine is above [`the_load_ceiling`].
///
/// **This is what makes the gate runnable on a machine six rounds share, and the shape of it is
/// what keeps the bands valid.** An attempt is [`one_attempt`]'s whole population of [`SAMPLES`]
/// fresh children, bracketed by a load reading at each end; the load a figure is judged under is
/// the *larger* of the two, because a figure is only as quiet as the busiest moment at either end
/// of it.
///
/// - **The loop stops at the first attempt taken under the ceiling**, and that attempt's figure is
///   the one returned. So a judged figure is always the minimum of exactly [`SAMPLES`] children —
///   the population the bands were derived from. A loop that kept the smallest across every
///   attempt would judge the minimum of up to [`LOAD_ATTEMPTS`] times as many draws, and since a
///   [`Band`] has a floor as well as a ceiling, that would turn a busy afternoon into a failure
///   out of the *bottom* of a band. The population is printed for exactly this reason.
/// - **Where no attempt was quiet the smallest figure of all of them is kept, and it is not
///   judged.** A startup figure's noise is one-sided — contention adds time and never removes it —
///   so the smallest is the best estimate available, and it is still an estimate of a machine
///   nobody banded. The load it was taken under goes out beside it so that the run says *how* busy
///   rather than only *too busy*.
///
/// Returns the figure, the fields the child printed with the load appended, and how many attempts
/// it took.
fn quickest(
    phase: &str,
    key: &str,
    document: Option<&Path>,
    samples: usize,
    before_each: &mut dyn FnMut() -> Result<Fields, String>,
) -> Result<(f64, Fields), String> {
    // A figure with no clock in it cannot be moved by a neighbour, and a run that was not asked
    // for clocks judges nothing else — so it pays nothing for this.
    let attempts = if clocks_are_wanted() {
        LOAD_ATTEMPTS
    } else {
        1
    };
    let mut best: Option<(f64, Fields, f64)> = None;
    let mut taken = 0_usize;
    for _ in 0..attempts {
        taken = taken.saturating_add(1);
        let before = the_load();
        let (value, fields) = one_attempt(phase, key, document, samples, before_each)?;
        let load = match (before, the_load()) {
            (Some(before), Some(after)) => before.max(after),
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => 0.0,
        };
        let quiet = load <= the_load_ceiling();
        if quiet {
            best = Some((value, fields, load));
            break;
        }
        if best.as_ref().is_none_or(|&(seen, ..)| value < seen) {
            best = Some((value, fields, load));
        }
    }
    let (value, mut fields, load) =
        best.ok_or_else(|| format!("{phase} was not sampled at all"))?;
    fields.push(("load".to_owned(), format!("{load:.2}")));
    fields.push(("load_attempts".to_owned(), taken.to_string()));
    fields.push(("load_population".to_owned(), samples.to_string()));
    Ok((value, fields))
}

/// How large the file [`cold_latency_ms`] reads is.
///
/// A hundred and twenty-eight kibibytes, which is the order of the three smallest documents here
/// (84, 99 and 109 KiB read), and written in one piece so that it is one extent: what this probe is
/// asked is how long *one* trip to the disk costs, and a fragmented file would answer with
/// several.
const IO_LATENCY_BYTES: usize = 128 << 10;

/// How long a cold read of a *small* fixed file takes right now, in milliseconds.
///
/// **The disk probe made of the same stuff as the figure it guards, which trap 34 asks for (ADR
/// 0916).** [`cold_read_ms`] reads eight mebibytes, so what it measures is the disk's
/// *throughput*; a five-page document's cold open is a hundred kibibytes fetched in a handful of
/// seeks, so what decides it is the disk's *latency*, and the two move independently. Measured on
/// a quiet machine, this gate's own copies read cold in 0.125 ms (one extent, 134 KB) and 0.199
/// (two extents, 173 KB) at best over sixty samples, while the eight-mebibyte probe sat at 2.8 ms
/// throughout — 2.6 GB/s, at which rate a hundred kibibytes would be 0.04 ms. Almost all of a
/// small document's cold read is the round trip, and nothing in this gate could see it.
///
/// ADR 0902 recorded the same measurement at **0.109 min, 0.127 median** on
/// `PDF20_AN001-BPC.pdf`'s copy where ADR 0916 reads 0.199 and 0.239 on sixty samples of a
/// quiet machine, which is the size of the term that has been putting the smallest rows over
/// their ceilings. ADR 0916.
fn cold_latency_ms(probe: &Path) -> Result<f64, String> {
    drop_the_page_cache(probe)?;
    let began = Instant::now();
    let bytes = std::fs::read(probe)
        .map_err(|error| format!("the latency probe does not read: {error}"))?;
    let elapsed = ms(began);
    if bytes.len() < IO_LATENCY_BYTES {
        return Err(format!(
            "the latency probe is {} bytes and should be {IO_LATENCY_BYTES}",
            bytes.len()
        ));
    }
    Ok(elapsed)
}

/// How long a cold read of a fixed file takes right now, in milliseconds.
///
/// **The guard's other half, and the cold open is why it exists.** The calibration probe is
/// deliberately CPU-bound and in memory, so it cannot see a neighbour queueing the disk — and a
/// cold open is mostly disk. This gate failed on a five-page document's cold open at 0.841 ms
/// against a band of 0.49 .. 0.80 while its child's calibration read 0.707, dead centre, because
/// the two figures are about different machines' worth of contention.
///
/// The probe is a file of this gate's own, beside the copies whose caches it drops, evicted and
/// read the same way an open reads a document. Its band is in the check file, and a cold figure
/// is judged only where it holds.
fn cold_read_ms(probe: &Path) -> Result<f64, String> {
    drop_the_page_cache(probe)?;
    let began = Instant::now();
    let bytes =
        std::fs::read(probe).map_err(|error| format!("the io probe does not read: {error}"))?;
    let elapsed = ms(began);
    if bytes.len() < IO_PROBE_BYTES {
        return Err(format!(
            "the io probe is {} bytes and should be {IO_PROBE_BYTES}",
            bytes.len()
        ));
    }
    Ok(elapsed)
}

/// How large the file [`cold_read_ms`] reads is.
///
/// Eight mebibytes: large enough that the read is the disk rather than the syscall, small enough
/// that thirty-six of them cost a fraction of a second and that evicting it disturbs nothing
/// else. The five documents this gate opens read between 84 KiB and 4.3 MiB, so the probe is of
/// the same order as the largest of them.
const IO_PROBE_BYTES: usize = 8 << 20;

/// Makes the file [`cold_latency_ms`] reads, once per run.
fn io_latency_probe(directory: &Path) -> Result<PathBuf, String> {
    let probe = directory.join("io-latency.bin");
    let wanted = vec![0x5A_u8; IO_LATENCY_BYTES];
    // `u64` against a `usize` constant rather than a cast: exact on every target this builds for.
    if std::fs::metadata(&probe).is_ok_and(|found| found.len() == IO_LATENCY_BYTES as u64) {
        return Ok(probe);
    }
    std::fs::write(&probe, &wanted).map_err(|error| format!("the latency probe: {error}"))?;
    Ok(probe)
}

/// Makes the file [`cold_read_ms`] reads, once per run.
fn io_probe(directory: &Path) -> Result<PathBuf, String> {
    let probe = directory.join("io-probe.bin");
    let wanted = vec![0x5A_u8; IO_PROBE_BYTES];
    // `u64` against a `usize` constant rather than a cast: the constant is what the file must be,
    // and widening the comparison is exact on every target this builds for.
    if std::fs::metadata(&probe).is_ok_and(|found| found.len() == IO_PROBE_BYTES as u64) {
        return Ok(probe);
    }
    std::fs::write(&probe, &wanted).map_err(|error| format!("the io probe: {error}"))?;
    Ok(probe)
}

/// One figure, its band, and whether it held.
struct Judged {
    /// What it is called in the check file.
    key: &'static str,
    /// What was measured.
    value: f64,
    /// What the check file allows.
    band: Band,
    /// Whether the machine's state can move this figure.
    ///
    /// **The split this whole gate rests on.** A figure the machine cannot move is judged on any
    /// machine and under any load, because a neighbour has no way to make it wrong: how many
    /// bytes an open reads, and how much memory this program asks for, are properties of the
    /// reader. Every *duration* is in the other group, and is judged only where the calibration
    /// probe says this is the machine the bands were taken on.
    ///
    /// **Every memory figure here is in the first group, and the high-water is its anonymous
    /// share for that reason (ADR 0910).** The whole process's `VmHWM`, judged as the high-water,
    /// fell away from its band three times — 12%, then 13%, with no change to
    /// any code on the launch path — because nine tenths of it is resident pages of the Vulkan
    /// loader's shared objects and how many of those the kernel keeps is not this program's
    /// decision (see [`anonymous_high_water_mib`] and [`mapped_resident_kib`]). The figure banded
    /// now is the *anonymous* high-water, which held to 30 KiB across an eviction that moved the
    /// whole-process figure by 25%, and the whole-process figure is printed unbanded beside it.
    /// ADR 0910.
    steady: bool,
    /// What the child that produced this figure measured the machine at, right afterwards.
    ///
    /// `None` for a figure no child reported one for, which is judged as though the machine were
    /// unknown — that is, not at all.
    calibration: Option<f64>,
    /// What a cold read of a *small* fixed file cost at the moment this figure's sample was
    /// prepared — the disk's latency, where [`Self::io`] is its throughput.
    ///
    /// `None` for every figure but the cold open, as [`Self::io`].
    io_latency: Option<f64>,
    /// What a cold read of a fixed file cost at the moment this figure's sample was prepared.
    ///
    /// `None` for every figure but the cold open, which is the only one with a disk in it; a
    /// figure with no `io_ms` is not held to the disk's band. See [`cold_read_ms`].
    io: Option<f64>,
    /// What share of this figure was its thread waiting for a processor, before [`corrected`]
    /// took it off.
    ///
    /// `None` where the child did not report one, which is every platform but Linux.
    waited_share: Option<f64>,
    /// What one *first* pass of the calibration work cost in that same child.
    ///
    /// **Printed and not judged**, which is `doc/todo/05`'s rule for a figure whose band has not
    /// been derived yet. It is here because it is the quantity every figure above is made of —
    /// one pass, once, in a process that has not done it before — where [`Self::calibration`] is
    /// the best of fifty in a warmed one. See [`calibration_pass`] and `doc/todo/42`.
    calibration_first: Option<f64>,
    /// The load average the attempt behind this figure was taken under.
    ///
    /// The coarsest of the readings here and the first one asked, because it is the *cause* of
    /// which the others are symptoms: a probe out of band under a load average of twenty is the
    /// load, and naming the probe would send a reader looking for a regression in the machine.
    /// `None` where there is no `/proc/loadavg`. See [`the_load_ceiling`] and [`quickest`].
    load: Option<f64>,
    /// How many attempts [`quickest`] made before it kept this one.
    ///
    /// More than one says the machine was over the ceiling at least once, which is worth seeing
    /// even on a figure that was judged in the end.
    load_attempts: Option<f64>,
    /// How many fresh children the kept figure is the minimum of.
    ///
    /// Printed because a band is a claim about a population: [`quickest`] stops at the first
    /// attempt taken under the ceiling precisely so that this stays [`SAMPLES`], and a reader who
    /// cannot see it cannot check that it did.
    load_population: Option<f64>,
    /// Where the child that produced this figure found its adapter's carve-out (ADR 1891).
    ///
    /// `None` for every figure but [`CARVE_OUT_FIGURES`], and for those where the adapter reports
    /// no placement; a figure with no reading is not held to it. See [`CarveOut`].
    carve_out: Option<CarveOut>,
    /// How many kibibytes of the document were still in the page cache after its sample's drop.
    ///
    /// `None` for every figure that is not a cold one, and for a cold one where `fincore` is not
    /// on the machine to ask; anything above zero declines the figure, because a cold figure
    /// whose file stayed resident is a warm figure with the wrong name (ADR 2158). See
    /// [`left_in_the_cache_kib`].
    cache_left: Option<f64>,
}

/// Which of a figure's three conditions failed, in the order they are asked.
///
/// An enumeration rather than three flags, because three booleans in a signature is a place to
/// pass the wrong one — and because the *order* is the answer: a run that is not judging at all
/// says nothing about the disk.
#[derive(Clone, Copy)]
enum Declined {
    /// The whole run declined — a sample override, or the headline probe.
    TheRun,
    /// The machine was above [`the_load_ceiling`] for every attempt this figure was given.
    TheLoad,
    /// The child that produced this figure was not on the machine's own clock.
    ItsProbe,
    /// That child's *first* pass of the same work was outside its band.
    ItsFirstPass,
    /// That child's device asked the adapter's carve-out for more than it had room for.
    TheCarveOut,
    /// The disk was outside its band when this figure's sample was prepared.
    TheDisk,
    /// The disk answered a *small* read too slowly when this figure's sample was prepared.
    TheDiskLatency,
    /// The thread that produced it spent too much of its own time waiting for a processor.
    ItWaited,
    /// The document was still in the page cache after the drop that was to make the figure cold.
    TheCacheStayed,
    /// Nothing declined it — the figure was judged, and these are the readings beside it.
    Nothing,
}

impl Declined {
    /// The reason in the few words a row of the day's record has room for; [`why_not`] has the rest.
    const fn briefly(self) -> &'static str {
        match self {
            Self::TheRun => "the run is not judging",
            Self::TheLoad => "the load",
            Self::ItsProbe => "its child's calibration",
            Self::ItsFirstPass => "its child's first pass",
            Self::TheCarveOut => "the carve-out",
            Self::TheDisk => "the disk's rate",
            Self::TheDiskLatency => "the disk's latency",
            Self::ItWaited => "it waited for a processor",
            Self::TheCacheStayed => "the document stayed cached",
            Self::Nothing => "nothing declined it",
        }
    }
}

/// A figure outside its band as the summary names it: the document's file name, the check file's
/// key, the figure and the band — short enough that a summary naming every figure of a row stays
/// one line a merge's log can carry, where the line above it gives the figure's whole description.
fn outside_name(what: &str, figure: &Judged) -> String {
    let document = what
        .split_once(": ")
        .map_or(what, |(path, _)| path.rsplit('/').next().unwrap_or(path));
    format!(
        "{document} {} {:.3} not in {:.3} .. {:.3}",
        figure.key, figure.value, figure.band.low, figure.band.high
    )
}

/// Why one figure was not judged, in the words of the probe that declined it.
///
/// **A gate that declines has to say what declined it** (ADR 0903). Read without it, four runs
/// in which one cold open was outside its band could not tell a figure the processor declined
/// from one the disk declined, and left three hypotheses rather than a finding. The reading each probe took goes out beside the reason, because the reason alone
/// does not say by how much.
fn why_not(declined: Declined, figure: &Judged) -> String {
    let reading = |what: &str, value: Option<f64>| match value {
        Some(value) => format!("{what} {value:.3} ms"),
        None => format!("{what} not reported"),
    };
    let machine = format!(
        "load {}, kept from {} children on attempt {}, {}, {}, {}, {}",
        figure
            .load
            .map_or_else(|| "not reported".to_owned(), |load| format!("{load:.2}")),
        figure.load_population.unwrap_or(0.0),
        figure.load_attempts.unwrap_or(1.0),
        reading("this child's calibration", figure.calibration),
        reading("its first pass", figure.calibration_first),
        reading("the disk's rate", figure.io),
        reading("its latency", figure.io_latency)
    );
    let machine = match figure.waited_share {
        Some(share) if share > 0.0 => {
            format!(
                "{machine}, {:.1}% of it waiting for a processor",
                share * 100.0
            )
        }
        _ => machine,
    };
    let machine = match figure.carve_out {
        Some(carve_out) => format!("{machine}, {}", carve_out.phrase()),
        None => machine,
    };
    let machine = match figure.cache_left {
        Some(kib) => format!("{machine}, {kib:.0} KiB of the document left in the page cache"),
        None => machine,
    };
    let said = match declined {
        Declined::TheRun => "the run is not judging at all",
        Declined::TheLoad => {
            "the machine's load average was above one task per physical core for every attempt \
             this figure was given, and a neighbour that shares a core rather than queueing for \
             one leaves nothing in a clock to subtract"
        }
        Declined::ItsProbe => "the child that produced it was not on the machine's own clock",
        Declined::ItsFirstPass => {
            "the child's first pass of that same work was outside its band, so the machine was \
             busy in the way a figure feels and the fifty-pass minimum cannot see"
        }
        Declined::TheCarveOut => {
            "the device asked the adapter's carve-out for more than the other clients left of \
             it, so a block went to system memory and was cleared inside the call, which is the \
             environment's and no processor probe can see (ADR 1872)"
        }
        Declined::TheDisk => "the disk was outside its band when this sample was prepared",
        Declined::TheDiskLatency => {
            "the disk answered a small cold read outside its band when this sample was prepared, \
             and a small document's cold open is round trips rather than bytes"
        }
        Declined::ItWaited => {
            "the thread that produced it spent more than a tenth of its own time waiting for a \
             processor, so what it came back to was not this machine's caches either"
        }
        Declined::TheCacheStayed => {
            "the document was still in the page cache after the drop, which a filesystem whose \
             pages the kernel cannot drop (tmpfs) answers silently, so the figure is a warm one"
        }
        Declined::Nothing => return machine,
    };
    format!("{said} — {machine}")
}

/// What one child said, and which of its fields carry the elapsed time and the wait.
///
/// A named pair rather than two arguments, because two `&str`s and a `&Fields` in a row is a
/// place to pass the wrong one — and because "this figure has no clock in it" is then the
/// absence of a `waited`, stated once at the call site.
#[derive(Clone, Copy)]
struct Sample<'a> {
    /// Every `key=value` the child printed.
    fields: &'a Fields,
    /// The two field names holding this figure's elapsed time and its wait for a processor, or
    /// `None` for a figure with no clock in it.
    waited: Option<(&'a str, &'a str)>,
}

/// Remembers a figure against the band its row states, and nothing where the row states `none`.
fn band_it(
    into: &mut Vec<(String, Judged)>,
    what: String,
    key: &'static str,
    value: f64,
    pin: Pin,
    steady: bool,
    sample: Sample<'_>,
) {
    let Sample { fields, waited } = sample;
    // No band was taken with XFA's read forced, so no figure of such a run is a claim (ADR 4119).
    if std::env::var_os(XFA_READ).is_some() {
        return;
    }
    // A figure with a clock in it is a claim about a machine, and this run was not asked for one.
    if !steady && !clocks_are_wanted() {
        return;
    }
    if let Some(band) = pin.band() {
        into.push((
            what,
            Judged {
                key,
                value,
                band,
                steady,
                calibration: field(fields, "calibration_ms"),
                io: field(fields, "io_ms"),
                io_latency: field(fields, "io_latency_ms"),
                waited_share: waited.and_then(|(elapsed, runq)| {
                    let elapsed = field(fields, elapsed)?;
                    let runq = field(fields, runq)?;
                    (elapsed > 0.0).then(|| runq / elapsed)
                }),
                calibration_first: field(fields, "calibration_first_ms"),
                load: field(fields, "load"),
                load_attempts: field(fields, "load_attempts"),
                load_population: field(fields, "load_population"),
                carve_out: CARVE_OUT_FIGURES
                    .contains(&key)
                    .then(|| CarveOut::of(fields))
                    .flatten(),
                cache_left: field(fields, "cache_left_kib"),
            },
        ));
    }
}

/// The gate.
///
/// `#[ignore]` for `doc/todo/02`'s reason: it spawns dozens of processes and takes tens of
/// seconds, so it is a gate line rather than a unit test.
#[test]
#[ignore = "spawns a process per sample and takes tens of seconds; run it from doc/todo/02's \
            sequence"]
#[expect(
    clippy::too_many_lines,
    reason = "one gate, printed in the order a reader wants it: the machine, the calibration, \
              the device, then a block per document. A split would scatter one table."
)]
fn the_launch_path_stays_inside_its_bands() {
    require_the_sandbox();
    let root = root();
    let file = root.join("doc/checks/launch-path.toml");
    // The clock bands are this machine's, found by its fingerprint, whose device is the adapter a
    // bring-up here takes — the one every child takes (ADR 2662). The bring-up holds the lock for
    // itself alone, through the hook (ADR 2664).
    gpu_lock_hook::install();
    let adapter = match QuorraRasterizer::new_headless() {
        Ok(raster) => raster.adapter_description().to_owned(),
        Err(error) => panic!("no graphics device to name this machine by: {error}"),
    };
    // `no_set` is why this walk's processors have no bands to judge a clock by (ADR 10074).
    let (text, no_set) = match machine_bands::for_this_machine(&root, "launch-path", &adapter) {
        Ok(bands) => {
            println!("launch-path: clock bands from {}", bands.said);
            (bands.text, bands.unjudged)
        }
        Err(complaint) => panic!("{}: {complaint}", file.display()),
    };
    let check = match parse(&text) {
        Ok(check) => check,
        Err(complaint) => panic!("{}: {complaint}", file.display()),
    };
    let profile = profile_of_this_binary();
    refuse_another_profile(&profile, &check.profile);

    let clocks = clocks_are_wanted();
    let (samples, sampling_is_the_file_s) = match std::env::var(SAMPLE_OVERRIDE) {
        Ok(said) => match said.trim().parse::<usize>() {
            Ok(count) if count > 0 => (count, false),
            _ => panic!("{SAMPLE_OVERRIDE}={said}: expected a count above zero"),
        },
        Err(_) => (SAMPLES, true),
    };
    // One sample is enough for a figure a machine cannot move, and nine is what a claim about a
    // machine costs.
    let samples = if clocks { samples } else { 1 };
    println!(
        "launch-path: bands taken on {} under `{}`",
        check.machine, check.profile
    );
    println!(
        "launch-path: this run is `{profile}`, {samples} samples per figure, viewport {}x{}",
        VIEWPORT.0, VIEWPORT.1
    );
    println!(
        "launch-path: every warm open's child keeps its cores busy for {} ms first (ADR 1621){}",
        WARM_SPIN.as_millis(),
        if cores_are_warmed() {
            format!(
                ", and {WARM_CORES} is set, so every cold open's does too — an instrument for the \
                 idle clock, and not the method the cold bands were taken by"
            )
        } else {
            String::new()
        }
    );

    // **The load and the population, printed before anything is measured.** This gate's figures
    // were disbelieved and then not run at all by three rounds in one week, on a judgement about
    // the machine that the output gave them no way to make; what a reader needs first is what the
    // machine was and what a figure is going to be the minimum of.
    match (own_processors::handed(), load_average(), the_load_ceiling()) {
        (Some(handed), _, ceiling) => println!(
            "launch-path: {:.2} of processors {} busy, against a ceiling of {ceiling} — the ones \
             this run was handed, and the only ones whose load it reads (ADR 9805). A figure taken \
             over it is re-taken up to {LOAD_ATTEMPTS} times and then printed without being judged",
            handed.busy(),
            handed.list
        ),
        (None, Some((average, runnable, total)), ceiling) if ceiling.is_finite() => println!(
            "launch-path: load average {average:.2} with {runnable} of {total} tasks runnable, \
             against a ceiling of {ceiling:.0} — this machine's physical cores, above which a \
             fresh child cannot be given one to itself. A figure taken over it is re-taken up to \
             {LOAD_ATTEMPTS} times and then printed without being judged"
        ),
        (None, Some((average, runnable, total)), _) => println!(
            "launch-path: load average {average:.2} with {runnable} of {total} tasks runnable, \
             and no ceiling — this machine's topology does not say how many physical cores it \
             has, so no figure is declined for load"
        ),
        (None, None, _) => println!(
            "launch-path: no /proc/loadavg, so no figure is declined for load on this machine"
        ),
    }

    println!(
        "launch-path: children pinned to {}",
        pinning().map_or_else(
            || "nothing — this machine has one class of core, or no `taskset`".to_owned(),
            |cores| format!("CPUs {cores}, which is where this machine is fastest")
        )
    );

    // Every figure is the minimum of `samples` fresh processes, so the calibration comes first
    // and decides whether any of them is judged.
    let calibration_document = root.join(&check.calibration_document);
    // Every child gets it, because every child measures the machine after its own phase.
    let _ = CALIBRATION_DOCUMENT.set(calibration_document.clone());
    let calibration_band = check.calibration_ms;
    let machine_is_the_machine = if clocks {
        let calibration = match quickest(
            "calibrate",
            "calibration_ms",
            Some(&calibration_document),
            samples,
            &mut || Ok(Vec::new()),
        ) {
            Ok((value, _)) => value,
            Err(complaint) => panic!("the calibration probe: {complaint}"),
        };
        println!(
            "launch-path: calibration {calibration:.3} ms, band {}",
            calibration_band.map_or_else(
                || "none stated".to_owned(),
                |band| format!("{:.3} .. {:.3}", band.low, band.high)
            )
        );
        // The same fixed work measured the way every figure below is measured — once, in a
        // process that has not done it before. Printed and not judged; the check file says what
        // was measured when a band for it was derived (ADR 0916).
        match quickest(
            "calibrate",
            "calibration_first_ms",
            Some(&calibration_document),
            samples,
            &mut || Ok(Vec::new()),
        ) {
            Ok((first, _)) => println!(
                "launch-path: the same work as one first pass {first:.3} ms, no band — the \
                 quantity every figure below is made of"
            ),
            Err(complaint) => println!("launch-path: no first-pass calibration: {complaint}"),
        }
        calibration_band.is_some_and(|band| band.holds(calibration))
    } else {
        println!(
            "launch-path: the figures with a clock in them are not measured — set \
             {CLOCK_FIGURES} and run this when the machine is yours (doc/verify.md). What \
             follows is what this program does, which no machine can move."
        );
        false
    };

    let judging = clocks && machine_is_the_machine && sampling_is_the_file_s;
    if std::env::var_os(XFA_READ).is_some() {
        println!(
            "launch-path: NOT JUDGED, any figure — {XFA_READ} is set, so every first-page child \
             reads its document's XFA beside the open, and no band was taken with that read in it \
             (ADR 4119); the timeline says where the read ended against the device"
        );
    }
    if clocks && !judging {
        println!(
            "launch-path: NOT JUDGED — {}",
            if sampling_is_the_file_s {
                // **The load is named here too, because it is what made the probe fail.** A run
                // told only that its calibration is out of band has been handed the symptom; the
                // load average is the one reading that says whether to look at the machine or at
                // the tree.
                match the_load() {
                    Some(load) if load > the_load_ceiling() => format!(
                        "the calibration probe is outside its band, and the load is \
                         {load:.2} against a ceiling of {:.0} — so this is not the machine the \
                         bands were taken on, because somebody else is on it",
                        the_load_ceiling()
                    ),
                    _ => "the calibration probe is outside its band, so this is not the machine \
                          the bands were taken on"
                        .to_owned(),
                }
            } else {
                "the sample count was overridden, and a minimum of n is not a minimum of five"
                    .to_owned()
            }
        );
    }

    let mut complaints: Vec<String> = Vec::new();
    let mut judged: Vec<(String, Judged)> = Vec::new();

    // Principle 2 makes cold bring-up a gate of its own, "so that a regression in the driver,
    // the adapter selection or the shader set is legible as itself rather than as a slower page".
    match quickest("bring-up", "bring_up_ms", None, samples, &mut || {
        Ok(Vec::new())
    }) {
        Ok((value, fields)) => {
            let adapter = fields
                .iter()
                .find(|(key, _)| key == "adapter")
                .map_or("unnamed", |(_, name)| name.as_str());
            let peak = field(&fields, "peak_kib").unwrap_or(0.0) / 1024.0;
            let allocated = anonymous_high_water_mib(&fields);
            println!(
                "launch-path: cold graphics bring-up {value:.1} ms on {adapter}, \
                 {peak:.0} MiB resident of which {allocated:.1} MiB is allocated \
                 and the rest is mapped libraries{}",
                waiting(&fields, "bring_up_runq_ms")
            );
            print_carve_out(&fields);
            print_device_thread(&fields);
            band_it(
                &mut judged,
                "the graphics device".to_owned(),
                "bring_up_ms",
                value,
                check.bring_up_ms.map_or(Pin::Nothing, Pin::Within),
                false,
                Sample {
                    fields: &fields,
                    waited: Some(("bring_up_wall_ms", "bring_up_runq_ms")),
                },
            );
            band_it(
                &mut judged,
                "what the graphics device allocates".to_owned(),
                "bring_up_anon_mib",
                allocated,
                check.bring_up_anon_mib.map_or(Pin::Nothing, Pin::Within),
                true,
                Sample {
                    fields: &fields,
                    waited: None,
                },
            );
        }
        Err(complaint) => complaints.push(format!("cold bring-up: {complaint}")),
    }

    // The settings a person changed are read on the launch path (`CLAUDE.md` principle 2's one
    // exception), and this is what the longest file of them costs.
    if let (true, Some(directory)) = (callgrind::is_here(), cache_directory()) {
        match counted_settings(&directory) {
            Ok((value, bytes)) => {
                println!(
                    "launch-path: every setting changed, a file of {bytes:.0} bytes: reading it \
                     executes {value:.1} thousand instructions in this program"
                );
                band_it(
                    &mut judged,
                    "the read of a full file of settings".to_owned(),
                    "settings_kinstructions",
                    value,
                    check
                        .settings_kinstructions
                        .map_or(Pin::Nothing, Pin::Within),
                    true,
                    Sample {
                        fields: &Vec::new(),
                        waited: None,
                    },
                );
            }
            Err(complaint) => complaints.push(format!("the read of settings: {complaint}")),
        }
    }

    // The same bring-up, and the five-page document's first page, with every driver's on-disk
    // shader cache empty: the launch after an install or a driver update (review 2309's P10).
    // Both figures are clocks and nothing else, so a run not asked for clocks does not take them
    // (ADR 9366).
    let calibration_document = root.join(&check.calibration_document);
    let cold_shaders = if clocks {
        vec![
            (
                "bring-up",
                "bring_up_ms",
                None,
                check.cold_shaders_bring_up_ms,
                "the graphics device, its shader cache empty",
            ),
            (
                "first-page",
                "first_page_ms",
                Some(calibration_document.as_path()),
                check.cold_shaders_first_page_ms,
                "page one of the calibration document, its shader cache empty",
            ),
        ]
    } else {
        Vec::new()
    };
    for (phase, key, document, band, what) in cold_shaders {
        let phase = format!("{phase}{COLD_SHADERS}");
        match quickest(&phase, key, document, samples, &mut || Ok(Vec::new())) {
            Ok((value, fields)) => {
                let written = field(&fields, "shader_cache_written_kib").unwrap_or(0.0);
                println!(
                    "launch-path: {what}: {value:.1} ms, {written:.0} KiB of shaders written into \
                     the empty cache{}",
                    waiting(&fields, &format!("{}_runq_ms", key.trim_end_matches("_ms")))
                );
                if written <= 0.0 {
                    // A driver that wrote nothing into the directory it was pointed at read a
                    // cache elsewhere, and this figure is not the cold one (see [`COLD_SHADERS`]).
                    println!(
                        "launch-path: NOT JUDGED — {what}: the driver wrote nothing where it was \
                         pointed, so this figure is not a cold cache's"
                    );
                    continue;
                }
                band_it(
                    &mut judged,
                    what.to_owned(),
                    if key == "bring_up_ms" {
                        "cold_shaders_bring_up_ms"
                    } else {
                        "cold_shaders_first_page_ms"
                    },
                    value,
                    band.map_or(Pin::Nothing, Pin::Within),
                    false,
                    Sample {
                        fields: &fields,
                        waited: Some(if key == "bring_up_ms" {
                            ("bring_up_wall_ms", "bring_up_runq_ms")
                        } else {
                            ("first_page_wall_ms", "first_page_runq_ms")
                        }),
                    },
                );
            }
            Err(complaint) => complaints.push(format!("{what}: {complaint}")),
        }
    }

    let cache = cache_directory();
    let probe = cache
        .as_deref()
        .and_then(|directory| match io_probe(directory) {
            Ok(probe) => Some(probe),
            Err(complaint) => {
                println!("launch-path: no io probe: {complaint}");
                None
            }
        });
    let latency_probe = cache
        .as_deref()
        .and_then(|directory| match io_latency_probe(directory) {
            Ok(probe) => Some(probe),
            Err(complaint) => {
                println!("launch-path: no io latency probe: {complaint}");
                None
            }
        });
    let mut absent = 0_usize;
    let mut documents = absent_documents::Documents::new();
    let mut measured_documents = 0_usize;
    let mut uncounted = 0_usize;
    // Each banded counted figure that was not counted, by row and name: a band this run was asked to
    // hold and did not judge (review 2387, Y25; ADR 8102).
    let mut uncounted_banded: Vec<String> = Vec::new();
    let mut unmeasured_scripts = 0_usize;
    if !callgrind::is_here() {
        println!(
            "launch-path: NOT COUNTED — valgrind is not on this machine, so no row's \
             open_kinstructions, frame_kinstructions or script_first_run_kinstructions is measured; every clock figure below is a claim about this \
             afternoon and nothing here is a claim about the program"
        );
    }
    if clocks
        && probe
            .as_deref()
            .is_some_and(|file| left_in_the_cache_kib(file).is_none())
    {
        println!(
            "launch-path: NOT CHECKED — `fincore` does not answer here, so whether each cold \
             sample's drop left the document out of the page cache is not asked, and a cold \
             figure on a filesystem that keeps its pages would be judged as a cold one"
        );
    }
    for row in &check.documents {
        let path = root.join(&row.path);
        let here = path.exists();
        documents.insert(row.path.clone(), here);
        if !here {
            absent = absent.saturating_add(1);
            println!("launch-path: {} is not here — skipped", row.path);
            continue;
        }
        measured_documents = measured_documents.saturating_add(1);
        println!("launch-path: {} — {}", row.path, row.why);

        // The cold arm reads a copy whose pages have just been dropped; the warm arm reads the
        // same copy with them in place. Both arms on the copy rather than one on each, so that
        // the only difference between the two figures is the cache.
        let copy = cache.as_ref().map(|directory| {
            let copy = directory.join(path.file_name().unwrap_or_else(|| "document.pdf".as_ref()));
            let _ = std::fs::copy(&path, &copy);
            copy
        });
        let cold_source = copy.as_deref().unwrap_or(path.as_path());
        let mut eviction: Option<String> = None;
        // **The cold arm is a clock and nothing else.** Its child reports the bytes, the read
        // calls and the memory too, but so does the warm arm's, and dropping a page cache nine
        // times over is most of what this gate costs — so a run that was not asked for clocks
        // reads those three from the warm arm instead.
        // What every cold sample is prepared by, the open's and the first page's alike: the copy's
        // pages dropped, whether they went asked, and the disk timed in the state the child will
        // find it in.
        let mut prepare_cold = || {
            let Some(copy) = copy.as_deref() else {
                return Err("there is no writable copy to drop the cache of".to_owned());
            };
            drop_the_page_cache(copy)?;
            // Asked before the probes read anything, and of the copy alone: see
            // [`left_in_the_cache_kib`].
            let left = left_in_the_cache_kib(copy)
                .map_or_else(|| "-".to_owned(), |kib| format!("{kib:.0}"));
            let Some(probe) = probe.as_deref() else {
                return Err("there is no io probe to time the disk with".to_owned());
            };
            let Some(latency) = latency_probe.as_deref() else {
                return Err("there is no io latency probe to time the disk with".to_owned());
            };
            let io = cold_read_ms(probe)?;
            // Latency after throughput, because the eight-mebibyte read leaves the disk in the
            // state a document's open finds it in, which is what this sample is about.
            let seek = cold_latency_ms(latency)?;
            Ok(vec![
                ("io_ms".to_owned(), format!("{io:.3}")),
                ("io_latency_ms".to_owned(), format!("{seek:.3}")),
                ("cache_left_kib".to_owned(), left),
            ])
        };
        let cold = if clocks {
            quickest(
                "open",
                "open_ms",
                Some(cold_source),
                samples,
                &mut prepare_cold,
            )
        } else {
            quickest("open", "open_ms", Some(cold_source), samples, &mut || {
                Ok(Vec::new())
            })
        };
        let cold = match cold {
            Ok((value, fields)) => Some((value, fields)),
            Err(complaint) => {
                eviction = Some(complaint);
                None
            }
        };
        // The warm arm's children keep their cores busy first, so that a figure of a few tenths
        // of a millisecond is the open's rather than the idle clock's (ADR 1621).
        let warm = if clocks {
            quickest(
                "warm-open",
                "open_ms",
                Some(cold_source),
                samples,
                &mut || Ok(Vec::new()),
            )
        } else {
            Err("not asked for".to_owned())
        };
        let first = quickest(
            "first-page",
            "first_page_ms",
            Some(cold_source),
            samples,
            &mut || Ok(Vec::new()),
        );
        // **Time to first page from a cold page cache**, principle 2's own condition (ADR 2158):
        // the same child as the warm figure's, each sample prepared as the cold open's is. Not
        // taken where the cold open could not drop the cache, which that arm has already said.
        let cold_first = (clocks && eviction.is_none()).then(|| {
            quickest(
                "first-page",
                "first_page_ms",
                Some(cold_source),
                samples,
                &mut prepare_cold,
            )
        });
        // The memory high-water's own children, beside them, with their huge pages off: see
        // [`SMALL_PAGES`] and [`MEMORY_SAMPLES`].
        let allocation = memory_high_water(cold_source);
        // And the open's, for the same reason (ADR 2244).
        let open_allocation = run_phase(&format!("open{SMALL_PAGES}"), Some(cold_source));
        // And what the same launch holds live, counted in a program of its own (ADR 4533).
        let open_heap = heap_peak("open", cold_source, HEAP_SAMPLES);
        let page_heap = heap_peak("first-page", cold_source, HEAP_SAMPLES);
        // A one-page document has no page to turn to, and asking for one is not a defect to
        // report. Its row states `turn_ms = none` and this is the other half of that.
        let turn = if row.pages > 1 && clocks {
            Some(quickest(
                "page-turn",
                "turn_ms",
                Some(cold_source),
                samples,
                &mut || Ok(Vec::new()),
            ))
        } else if clocks {
            println!("launch-path:   no page turn: the document has one page");
            None
        } else {
            None
        };

        if let Some(said) = eviction {
            println!("launch-path:   the cold arm did not run: {said}");
            complaints.push(format!(
                "{}: the cold open was not measured: {said}",
                row.path
            ));
        }
        if let Some((value, fields)) = cold.as_ref() {
            let pages = field(fields, "pages").unwrap_or(0.0);
            #[expect(
                clippy::cast_precision_loss,
                reason = "a page count; f64 is exact to 2^53"
            )]
            let stated = row.pages as f64;
            if (pages - stated).abs() > f64::EPSILON {
                complaints.push(format!(
                    "{}: the check file says {} pages and the document has {pages:.0}",
                    row.path, row.pages
                ));
            }
            let read = field(fields, "read_bytes").unwrap_or(0.0) / 1024.0;
            let calls = field(fields, "read_calls").unwrap_or(0.0);
            let peak = field(fields, "peak_kib").unwrap_or(0.0) / 1024.0;
            let allocated = anonymous_high_water_mib(fields);
            println!(
                "launch-path:   {} open {value:.2} ms{}, {pages:.0} pages, \
                 {read:.0} KiB read, {peak:.0} MiB resident of which {allocated:.1} MiB is \
                 allocated, {calls:.0} read calls{}",
                if clocks { "cold" } else { "warm" },
                waiting(fields, "open_runq_ms"),
                match (field(fields, "io_ms"), field(fields, "io_latency_ms")) {
                    (Some(rate), Some(seek)) => format!(
                        ", the disk at {rate:.1} ms for {} MiB and {seek:.3} ms for one small \
                         file",
                        IO_PROBE_BYTES >> 20
                    ),
                    _ => String::new(),
                }
            );
            band_it(
                &mut judged,
                format!("{}: the cold open", row.path),
                "cold_open_ms",
                *value,
                row.cold_open_ms,
                false,
                Sample {
                    fields,
                    waited: Some(("open_wall_ms", "open_runq_ms")),
                },
            );
            band_it(
                &mut judged,
                format!("{}: the bytes an open reads", row.path),
                "read_kib",
                read,
                row.read_kib,
                true,
                Sample {
                    fields,
                    waited: None,
                },
            );
            band_it(
                &mut judged,
                format!("{}: the read calls an open makes", row.path),
                "read_calls",
                calls,
                row.read_calls,
                true,
                Sample {
                    fields,
                    waited: None,
                },
            );
        }
        // The counted open and the counted first frame, the figures a loaded machine cannot
        // touch. After the cold arm, because they run the document through callgrind and would
        // leave its pages hot.
        match (callgrind::is_here(), cache.as_deref()) {
            (true, Some(directory)) => {
                match counted_kinstructions("count-open", cold_source, directory) {
                    Ok((value, whole, said)) => {
                        println!(
                            "launch-path:   the open executes {value:.1} thousand instructions \
                             for {:.0} pages in this program, {whole:.1} thousand in the whole \
                             process with the loader and the C library (ADR 2666)",
                            said.get("pages").copied().unwrap_or(0.0)
                        );
                        band_it(
                            &mut judged,
                            format!("{}: the instructions an open executes", row.path),
                            "open_kinstructions",
                            value,
                            row.open_kinstructions,
                            true,
                            Sample {
                                fields: &Vec::new(),
                                waited: None,
                            },
                        );
                    }
                    Err(complaint) => {
                        complaints.push(format!("{}: the counted open: {complaint}", row.path));
                    }
                }
                match counted_kinstructions(FIRST_FRAME, cold_source, directory) {
                    // A first frame that asked for no render drew nothing, and would read as a
                    // win (trap 16).
                    Ok((_, _, said)) if said.get("commands").is_none_or(|&count| count < 1.0) => {
                        complaints.push(format!(
                            "{}: the counted first frame asked for no render of page one",
                            row.path
                        ));
                    }
                    Ok((value, whole, said)) => {
                        println!(
                            "launch-path:   the first frame executes {value:.1} thousand \
                             instructions to page one's render request of {:.0} commands, at \
                             {} x {} less a panel of {:.0}, {whole:.1} thousand in the whole \
                             process (ADR 2944)",
                            said.get("commands").copied().unwrap_or(0.0),
                            WINDOW.0,
                            WINDOW.1,
                            said.get("inset").copied().unwrap_or(0.0)
                        );
                        band_it(
                            &mut judged,
                            format!("{}: the instructions a first frame executes", row.path),
                            "frame_kinstructions",
                            value,
                            row.frame_kinstructions,
                            true,
                            Sample {
                                fields: &Vec::new(),
                                waited: None,
                            },
                        );
                    }
                    Err(complaint) => complaints.push(format!(
                        "{}: the counted first frame: {complaint}",
                        row.path
                    )),
                }
                let counted_stage = if first_run_program().is_some() {
                    Some(counted_kinstructions(SCRIPT_STAGE, cold_source, directory))
                } else {
                    println!(
                        "launch-path:   the script stage is NOT COUNTED: no {FIRST_RUN_PROGRAM} \
                         example is built — `cargo build --release -p pdf-script-worker \
                         --features engine --bins --example {FIRST_RUN_PROGRAM}` builds it"
                    );
                    uncounted = uncounted.saturating_add(1);
                    if row.script_first_run_kinstructions.band().is_some() {
                        uncounted_banded.push(format!(
                            "{}: script_first_run_kinstructions, no {FIRST_RUN_PROGRAM} example",
                            row.path
                        ));
                    }
                    None
                };
                match counted_stage {
                    None => {}
                    // A row whose open sequence runs nothing has no first run to count, and says
                    // so; a row banded on one that ran none, or whose first run did not finish,
                    // counted less than the run and would read as a win (trap 16).
                    Some(Ok((value, whole, said))) => match read_counted_stage(
                        &row.path,
                        &said,
                        row.script_first_run_kinstructions.band().is_some(),
                    ) {
                        StageReading::Complaint(complaint) => complaints.push(complaint),
                        StageReading::RanNothing => println!(
                            "launch-path:   the script stage counts nothing: no script ran at \
                             the open"
                        ),
                        StageReading::Counts => {
                            println!(
                                "launch-path:   the script stage's first run executes \
                                 {value:.1} thousand instructions, the first of {:.0} run(s) at \
                                 the open, {whole:.1} thousand with the C library's under it \
                                 (ADR 3934)",
                                said.get("runs").copied().unwrap_or(0.0)
                            );
                            band_it(
                                &mut judged,
                                format!(
                                    "{}: the instructions the script stage's first run executes",
                                    row.path
                                ),
                                "script_first_run_kinstructions",
                                value,
                                row.script_first_run_kinstructions,
                                true,
                                Sample {
                                    fields: &Vec::new(),
                                    waited: None,
                                },
                            );
                        }
                    },
                    Some(Err(complaint)) => complaints.push(format!(
                        "{}: the counted script stage: {complaint}",
                        row.path
                    )),
                }
            }
            (true, None) => complaints.push(format!(
                "{}: the counted open has nowhere to write a profile",
                row.path
            )),
            (false, _) => {
                uncounted = uncounted.saturating_add(1);
                for (figure, pin) in [
                    ("open_kinstructions", row.open_kinstructions),
                    ("frame_kinstructions", row.frame_kinstructions),
                    (
                        "script_first_run_kinstructions",
                        row.script_first_run_kinstructions,
                    ),
                ] {
                    if pin.band().is_some() {
                        uncounted_banded.push(format!("{}: {figure}, no valgrind", row.path));
                    }
                }
            }
        }

        match warm {
            Ok((value, fields)) => {
                println!(
                    "launch-path:   warm open {value:.2} ms{}",
                    waiting(&fields, "open_runq_ms")
                );
                band_it(
                    &mut judged,
                    format!("{}: the warm open", row.path),
                    "warm_open_ms",
                    value,
                    row.warm_open_ms,
                    false,
                    Sample {
                        fields: &fields,
                        waited: Some(("open_wall_ms", "open_runq_ms")),
                    },
                );
            }
            Err(complaint) if complaint == "not asked for" => {}
            Err(complaint) => complaints.push(format!("{}: warm open: {complaint}", row.path)),
        }
        // What the cold first page is compared with: the warm one's frame, which it must draw to
        // the bit, and the instant its document thread finished, which says whether the disk's
        // cost reached the critical path or stayed beside the device.
        let warm_first = first.as_ref().ok().map(|(_, fields)| {
            (
                fields
                    .iter()
                    .find(|(name, _)| name == "frame_hash")
                    .map(|(_, value)| value.clone()),
                field(fields, "anticipated_ms"),
            )
        });
        match first {
            Ok((value, fields)) => {
                let frame = fields
                    .iter()
                    .find(|(name, _)| name == "frame_hash")
                    .map_or("-", |(_, value)| value.as_str());
                let commands = field(&fields, "commands").unwrap_or(0.0);
                let peak = field(&fields, "peak_kib").unwrap_or(0.0) / 1024.0;
                let allocated = anonymous_high_water_mib(&fields);
                println!(
                    "launch-path:   first page {value:.1} ms{} ({commands:.0} commands, frame \
                     {frame}), {peak:.0} MiB resident, {allocated:.1} MiB of it allocated with \
                     the machine's huge pages",
                    waiting(&fields, "first_page_runq_ms")
                );
                print_carve_out(&fields);
                print_timeline(&fields);
                print_first_frame(&fields);
                print_script_stage(&fields);
                if let Some(complaint) = started_before_the_frame(&fields, &row.path) {
                    complaints.push(complaint);
                }
                band_it(
                    &mut judged,
                    format!("{}: time to first page", row.path),
                    "first_page_ms",
                    value,
                    row.first_page_ms,
                    false,
                    Sample {
                        fields: &fields,
                        waited: Some(("first_page_wall_ms", "first_page_runq_ms")),
                    },
                );
            }
            Err(complaint) => complaints.push(format!("{}: first page: {complaint}", row.path)),
        }
        match cold_first {
            Some(Ok((value, fields))) => {
                let frame = fields
                    .iter()
                    .find(|(name, _)| name == "frame_hash")
                    .map(|(_, value)| value.clone());
                let at = |key: &str| {
                    field(&fields, key).map_or_else(|| "-".to_owned(), |ms| format!("{ms:.2}"))
                };
                let (warm_frame, warm_thread) = warm_first.clone().unwrap_or((None, None));
                println!(
                    "launch-path:   first page from a cold page cache {value:.1} ms{}: its \
                     document thread opened at {} ms and had page one interpreted at {} ms \
                     (warm: {}), the device up at {} ms",
                    waiting(&fields, "first_page_runq_ms"),
                    at("opened_ms"),
                    at("anticipated_ms"),
                    warm_thread.map_or_else(|| "-".to_owned(), |ms| format!("{ms:.2}")),
                    at("device_ms"),
                );
                print_carve_out(&fields);
                // The cache decides when the bytes arrive and never which bytes they are, so a
                // different frame is the instrument measuring another page — on any machine.
                if frame.is_none() || frame != warm_frame {
                    complaints.push(format!(
                        "{}: the first page from a cold page cache drew frame {} where the warm \
                         one drew {}",
                        row.path,
                        frame.as_deref().unwrap_or("-"),
                        warm_frame.as_deref().unwrap_or("-")
                    ));
                }
                if let Some(complaint) = started_before_the_frame(&fields, &row.path) {
                    complaints.push(complaint);
                }
                band_it(
                    &mut judged,
                    format!("{}: time to first page from a cold page cache", row.path),
                    "cold_first_page_ms",
                    value,
                    row.cold_first_page_ms,
                    false,
                    Sample {
                        fields: &fields,
                        waited: Some(("first_page_wall_ms", "first_page_runq_ms")),
                    },
                );
            }
            Some(Err(complaint)) => complaints.push(format!(
                "{}: first page from a cold page cache: {complaint}",
                row.path
            )),
            None if clocks => println!(
                "launch-path:   NOT MEASURED — the first page from a cold page cache: the cold \
                 open above could not drop the document's cache"
            ),
            None => {}
        }
        match open_allocation {
            Ok(fields) if field(&fields, "small_pages") == Some(1.0) => {
                match open_allocation_mib(&fields) {
                    Some((touched, before)) => {
                        println!(
                            "launch-path:   {touched:.2} MiB allocated by the same open in a \
                             child with transparent huge pages off, beyond the {before:.2} MiB \
                             the child had before it, the coarser figure (ADRs 2244, 4055, 4533)"
                        );
                        band_it(
                            &mut judged,
                            format!("{}: what an open allocates", row.path),
                            "open_anon_mib",
                            touched,
                            row.open_anon_mib,
                            true,
                            Sample {
                                fields: &fields,
                                waited: None,
                            },
                        );
                    }
                    None => complaints.push(format!(
                        "{}: the open's allocation child did not read what it had allocated \
                         before the open",
                        row.path
                    )),
                }
            }
            Ok(fields) => complaints.push(format!(
                "{}: the open's allocation child says its huge pages were {}, not off, so its \
                 figure is not the one the band was taken from",
                row.path,
                fields
                    .iter()
                    .find(|(key, _)| key == "small_pages")
                    .map_or("not reported", |(_, value)| value.as_str())
            )),
            Err(complaint) => {
                complaints.push(format!("{}: what an open allocates: {complaint}", row.path));
            }
        }
        match allocation {
            Ok(high_water) => {
                println!(
                    "launch-path:   {:.1} MiB allocated by the same first page in a child with \
                     transparent huge pages off (ADR 1902), {:.2} MiB of it beyond the child's \
                     own device's {:.1}: the median of {MEMORY_SAMPLES} such children ({:.2} to \
                     {:.2}), the coarser figure (ADRs 2667, 3957, 4533)",
                    high_water.allocated,
                    high_water.beyond,
                    high_water.device,
                    high_water.least,
                    high_water.most
                );

                band_it(
                    &mut judged,
                    format!("{}: the memory high-water it allocates", row.path),
                    "peak_anon_mib",
                    high_water.beyond,
                    row.peak_anon_mib,
                    true,
                    Sample {
                        fields: &high_water.fields,
                        waited: None,
                    },
                );
            }
            Err(complaint) => {
                complaints.push(format!("{}: the memory high-water: {complaint}", row.path));
            }
        }
        for (heap, what, key, pin) in [
            (open_heap, "the open", "open_heap_mib", row.open_heap_mib),
            (
                page_heap,
                "the open and page one beyond the device",
                "peak_heap_mib",
                row.peak_heap_mib,
            ),
        ] {
            match heap {
                Ok(peak) => {
                    println!(
                        "launch-path:   {:.3} MiB held live at once by {what}, counted by \
                         {HEAP_PROGRAM}'s global allocator: the median of {HEAP_SAMPLES} children \
                         ({:.3} to {:.3}), the figure banded (ADR 4533)",
                        peak.held, peak.least, peak.most
                    );
                    band_it(
                        &mut judged,
                        format!("{}: the live heap's peak in {what}", row.path),
                        key,
                        peak.held,
                        pin,
                        true,
                        Sample {
                            fields: &peak.fields,
                            waited: None,
                        },
                    );
                }
                Err(complaint) => {
                    complaints.push(format!(
                        "{}: the live heap of {what}: {complaint}",
                        row.path
                    ));
                }
            }
        }
        match turn.unwrap_or_else(|| Err("not asked for".to_owned())) {
            Ok((value, fields)) => {
                let slowest = field(&fields, "slowest_turn_ms").unwrap_or(0.0);
                println!(
                    "launch-path:   page turn {value:.1} ms{} (slowest of {TURNS}: {slowest:.1})",
                    waiting(&fields, "turn_runq_ms")
                );
                // The forward turn onto a page read ahead and the turn back onto the page just
                // left, from the same child (ADR 4229), each judged against its own band (ADR
                // 4246). They are the child's whose `turn_ms` is the figure, so the three are one
                // sitting's; they carry no scheduling of their own, so no wait corrects them.
                for (said, quickest, slowest, pin) in [
                    (
                        "read ahead",
                        "turn_ahead_ms",
                        "slowest_turn_ahead_ms",
                        row.turn_ahead_ms,
                    ),
                    (
                        "turned back",
                        "turn_back_ms",
                        "slowest_turn_back_ms",
                        row.turn_back_ms,
                    ),
                ] {
                    let (Some(figure), Some(slowest_figure)) =
                        (field(&fields, quickest), field(&fields, slowest))
                    else {
                        complaints.push(format!(
                            "{}: page turn: the child printed no {quickest}",
                            row.path
                        ));
                        continue;
                    };
                    println!(
                        "launch-path:   page turn, {said}, {figure:.1} ms (slowest of \
                         {TURNS}: {slowest_figure:.1})"
                    );
                    band_it(
                        &mut judged,
                        format!("{}: a page turn, {said}", row.path),
                        quickest,
                        figure,
                        pin,
                        false,
                        Sample {
                            fields: &fields,
                            waited: None,
                        },
                    );
                }
                band_it(
                    &mut judged,
                    format!("{}: a page turn", row.path),
                    "turn_ms",
                    value,
                    row.turn_ms,
                    false,
                    Sample {
                        fields: &fields,
                        waited: Some(("turn_wall_ms", "turn_runq_ms")),
                    },
                );
            }
            Err(complaint) if complaint == "not asked for" => {}
            Err(complaint) => complaints.push(format!("{}: page turn: {complaint}", row.path)),
        }

        // The script stage's two figures, where the row bands them: each the quickest of its own
        // first-page children, as every clock figure here is the minimum of its own (ADR 1620).
        let scripts_banded =
            row.script_spawn_ms.band().is_some() || row.script_first_run_ms.band().is_some();
        if scripts_banded && !script_worker_is_here() {
            unmeasured_scripts = unmeasured_scripts.saturating_add(1);
            println!(
                "launch-path:   NOT MEASURED — the script stage: `{}` is not beside this binary; \
                 `cargo build --release -p pdf-script-worker --features engine --bins` builds it",
                pdf_script_worker::WORKER_PROGRAM
            );
        } else if scripts_banded && clocks {
            for (key, pin, what) in [
                (
                    "script_spawn_ms",
                    row.script_spawn_ms,
                    "starting the script worker",
                ),
                (
                    "script_first_run_ms",
                    row.script_first_run_ms,
                    "the script worker's first run",
                ),
            ] {
                if pin.band().is_none() {
                    continue;
                }
                match quickest("first-page", key, Some(cold_source), samples, &mut || {
                    Ok(Vec::new())
                }) {
                    Ok((value, fields)) => {
                        println!(
                            "launch-path:   {what} {value:.3} ms, the quickest of its own \
                             first-page children"
                        );
                        if let Some(complaint) = started_before_the_frame(&fields, &row.path) {
                            complaints.push(complaint);
                        }
                        band_it(
                            &mut judged,
                            format!("{}: {what}", row.path),
                            key,
                            value,
                            pin,
                            false,
                            Sample {
                                fields: &fields,
                                waited: None,
                            },
                        );
                    }
                    Err(complaint) => {
                        complaints.push(format!("{}: {what}: {complaint}", row.path));
                    }
                }
            }
        }
    }

    // **Every reason the gate fails besides a figure outside its band goes out under the report's
    // own prefix** (ADR 4730): a script stage that did not finish, a child that said nothing, a
    // profile that was not written. Only the band loop below adds to the list after this, and it
    // prints its own lines, so these are the rest, counted again in the summary.
    for complaint in &complaints {
        println!("{}", failure_line(complaint));
    }
    let failed_otherwise = complaints.len();
    let mut unjudged = 0_usize;
    // The figures with a clock in them, and how many of those were judged: a run that judged
    // none of them ends NOT JUDGED (ADR 3958).
    let mut clock_figures = 0_usize;
    let mut clocks_judged = 0_usize;
    let mut for_load = 0_usize;
    let mut for_carve_out = 0_usize;
    let mut outside: Vec<String> = Vec::new();
    let mut quicker = 0_usize;
    for (what, figure) in &judged {
        // **The band goes out beside the figure on every run, and not only when the figure is
        // outside it.** A band this gate prints only on a failure is a band nobody reads until it
        // has already fired, so a figure creeping toward an edge over ten rounds is invisible for
        // all ten of them — the same defect `gate_ratchet` was written for one shape along, where
        // a ceiling printed nothing beside the population it bounded (ADR 1075). The distance to
        // the *nearer* edge is what a reader wants: which edge, how far, and how much of the
        // band's own width that is.
        gate_ratchet::band(
            &format!("{what} ({})", figure.key),
            figure.value,
            figure.band.low,
            figure.band.high,
        );
        let held = figure.band.holds(figure.value);
        // **A warm open under its floor, not far under, whose open did all its work** is the
        // machine quicker than the band's runs, and is printed rather than failed (ADR 2667 §5,
        // [`QUICKER_THAN_ITS_FLOOR`]).
        let quicker_than_its_floor = !held && {
            let document = what.split(": ").next().unwrap_or_default();
            let its_work_held = THE_OPENS_WORK.iter().all(|key| {
                judged.iter().any(|(other, done)| {
                    done.key == *key
                        && other.starts_with(&format!("{document}: "))
                        && done.band.holds(done.value)
                })
            });
            let just_under = figure.key == "warm_open_ms"
                && figure.value < figure.band.low
                && figure.value >= figure.band.low * QUICKER_THAN_ITS_FLOOR;
            if just_under && its_work_held {
                quicker = quicker.saturating_add(1);
                println!(
                    "launch-path:   ({what}) {:.3} ms, under its floor {:.3} by {:.1} %, with the \
                     open's bytes, read calls and instructions inside: the machine was quicker \
                     than the band's runs, printed and not failed (ADR 2667)",
                    figure.value,
                    figure.band.low,
                    (1.0 - figure.value / figure.band.low) * 100.0
                );
            }
            just_under && its_work_held
        };
        let held = held || quicker_than_its_floor;
        // **Per figure, and paired with its own child's probe.** A steady figure is judged
        // whatever the machine is doing; every other one is judged only where the process that
        // produced it says the machine was the machine — see [`Judged::steady`] and
        // [`calibration_field`].
        let probe_held = calibration_band
            .is_some_and(|band| figure.calibration.is_some_and(|its| band.holds(its)));
        let first_held = check
            .calibration_first_ms
            .is_none_or(|band| figure.calibration_first.is_none_or(|its| band.holds(its)));
        let disk_held = check
            .io_ms
            .is_none_or(|band| figure.io.is_none_or(|its| band.holds(its)));
        let latency_held = check
            .io_latency_ms
            .is_none_or(|band| figure.io_latency.is_none_or(|its| band.holds(its)));
        // The counted guard, and the one that needs no band: see [`WAITED_SHARE`].
        let waited_little = figure
            .waited_share
            .is_none_or(|share| share <= WAITED_SHARE);
        // The coarsest guard and the one [`quickest`] already gave this figure every chance
        // against: see [`the_load_ceiling`].
        let load_held = figure.load.is_none_or(|load| load <= the_load_ceiling());
        // The guard made of the device's own placement, for the two figures a device is on the
        // path of: see [`CarveOut::had_room`].
        let carve_out_had_room = figure.carve_out.is_none_or(CarveOut::had_room);
        // Whether a cold figure was cold at all: see [`left_in_the_cache_kib`].
        let cache_dropped = figure.cache_left.is_none_or(|kib| kib <= 0.0);
        let machine_was_right = cache_dropped
            && load_held
            && probe_held
            && first_held
            && disk_held
            && latency_held
            && waited_little
            && carve_out_had_room;
        if !figure.steady {
            clock_figures = clock_figures.saturating_add(1);
            if judging && machine_was_right {
                // Its band is unbounded where this walk's processors have no set, so it is read for
                // the set to be taken from and not judged (ADR 10074).
                if no_set.is_some() {
                    unjudged = unjudged.saturating_add(1);
                } else {
                    clocks_judged = clocks_judged.saturating_add(1);
                }
            }
        }
        let mut declined_by = Declined::Nothing;
        if !(figure.steady || (judging && machine_was_right)) {
            unjudged = unjudged.saturating_add(1);
            // **The load is asked first, because it is the cause of which the rest are
            // symptoms.** A calibration probe out of band under a load average of twenty is the
            // load, and naming the probe would send a reader looking for a regression in the
            // machine that produced it.
            if !load_held {
                for_load = for_load.saturating_add(1);
            } else if judging && !carve_out_had_room {
                for_carve_out = for_carve_out.saturating_add(1);
            }
            // **The load outranks even the run's own verdict.** Under a load average of twenty the
            // headline calibration probe is out of band too, so `judging` is false and the figure
            // would otherwise be declined as "the run is not judging at all" — which is true and
            // is the symptom. The cause is the load, and a reader who is told the symptom goes
            // looking for a regression in the machine.
            declined_by = if !load_held {
                Declined::TheLoad
            } else if judging {
                // The carve-out before the processor's guards: it is the cause of a slow device
                // that none of them can sense, so a figure it declines is named for it.
                // A figure whose file stayed resident is not the figure its name says, so that
                // is said before anything about the machine that took it.
                if !cache_dropped {
                    Declined::TheCacheStayed
                } else if !carve_out_had_room {
                    Declined::TheCarveOut
                } else if !waited_little {
                    Declined::ItWaited
                } else if !probe_held {
                    Declined::ItsProbe
                } else if !first_held {
                    Declined::ItsFirstPass
                } else if !disk_held {
                    Declined::TheDisk
                } else {
                    Declined::TheDiskLatency
                }
            } else {
                Declined::TheRun
            };
            // **Which probe declined it, and what it read** (ADR 0903). Four runs of this
            // gate had no way to tell a figure declined by the processor from one declined by
            // the disk, which is most of why `doc/todo/42` carried three hypotheses instead of a
            // finding. One line answers it.
            println!(
                "launch-path:   ({what}) not judged: {}",
                why_not(declined_by, figure)
            );
        } else if held && !figure.steady {
            // **A clock figure judged inside its band prints its child's readings too**, so that
            // whether a tighter guard would have declined it is asked of the figures that passed
            // as well as of the ones that failed: the calibration band's edge is decided from both
            // (ADR 2259).
            println!(
                "launch-path:   ({what}) {}: {}",
                if no_set.is_some() {
                    "read, with no band to judge it by"
                } else {
                    "judged in band"
                },
                why_not(Declined::Nothing, figure)
            );
        }
        // **Every figure outside its band is named on a line of the report's own prefix, and
        // again in the summary**, judged or not. The complaint below reaches only the panic's
        // message, which `tools/state.sh launch` filters away with every line that does not open
        // `launch-path:` — so a run read through it printed "2 outside" and named neither (ADR
        // 1851). A reader of one line learns which figures, and the line above it how far.
        if !held {
            println!(
                "launch-path: {} {what} ({}) is {:.3}, outside {:.3} .. {:.3}",
                if figure.steady || (judging && machine_was_right) {
                    "OUTSIDE"
                } else {
                    "(not judged) outside:"
                },
                figure.key,
                figure.value,
                figure.band.low,
                figure.band.high
            );
            outside.push(outside_name(what, figure));
        }
        if !held && (figure.steady || (judging && machine_was_right)) {
            // **A complaint carries the machine's readings too, and not only a declined figure
            // does** (ADR 0903). Twenty-six runs of this gate in which eight figures failed
            // could not ask what their children's probes had said, because only the declined
            // ones printed any — so the question "would a tighter guard have declined this
            // instead of failing it" had no answer in the output. A figure with no clock in it
            // says so rather than printing three dashes.
            let machine = if figure.steady {
                "no clock in this figure".to_owned()
            } else {
                why_not(Declined::Nothing, figure)
            };
            complaints.push(format!(
                "{what} is {:.3}, outside {} {:.3} .. {:.3} ({machine})",
                figure.value, figure.key, figure.band.low, figure.band.high
            ));
        }
        if !figure.steady {
            let verdict = if !(judging && machine_was_right) {
                format!("not judged ({})", declined_by.briefly())
            } else if let Some(why) = &no_set {
                format!("not judged ({why})")
            } else if quicker_than_its_floor {
                "BELOW (the open's work inside, ADR 2667)".to_owned()
            } else if held {
                "inside".to_owned()
            } else {
                "OUTSIDE".to_owned()
            };
            clock_row(what, figure.key, Some(figure.value), figure.band, &verdict);
        }
    }
    if clocks {
        let not_taken = clock_figures_not_taken(&check, &judged);
        for (what, key, band) in &not_taken {
            clock_row(what, key, None, *band, "not judged (not taken)");
        }
        println!(
            "clock rows printed: {}",
            clock_figures.saturating_add(not_taken.len())
        );
    }

    println!(
        "launch-path: {measured_documents} documents measured, {absent} absent, \
         {uncounted} not counted, {unmeasured_scripts} script stages not measured, {} figures \
         banded, {unjudged} not judged ({for_load} of them for load, {for_carve_out} for the \
         carve-out), {quicker} warm opens quicker than their floors with their work done, {} \
         outside{}, {failed_otherwise} failed otherwise",
        judged.len(),
        outside.len(),
        if outside.is_empty() {
            String::new()
        } else {
            format!(": {}", outside.join("; "))
        }
    );

    assert!(
        complaints.is_empty(),
        "the launch path moved:\n  {}",
        complaints.join("\n  ")
    );
    let absence = absent_documents::complaint(&documents, absent_documents::are_accepted());
    assert!(
        absence.is_none(),
        "launch-path: {}",
        absence.unwrap_or_default()
    );
    // **What the run was asked to judge and did not is not a pass** (review 2346, Q03; ADR 3958;
    // ADR 8102). A counted figure is the same number on any machine at any load, so one whose
    // check states a band and whose tool was not here — `valgrind`, or the example that counts the
    // script stage — is a band the run was asked to hold and left unjudged, whatever else held.
    // Clocks asked for and none judged measured the machine. Either way the run ends in the
    // failure that says so rather than in a pass, after every assertion above, so a figure outside
    // its band is still an ordinary failure.
    let mut unjudged_reasons = Vec::new();
    if !uncounted_banded.is_empty() {
        unjudged_reasons.push(format!(
            "{} banded counted figure(s) not counted: {}",
            uncounted_banded.len(),
            uncounted_banded.join("; ")
        ));
    }
    if clocks && clock_figures > 0 && clocks_judged == 0 {
        unjudged_reasons.push(format!(
            "{CLOCK_FIGURES} is set and 0 of the {clock_figures} clock figures were judged \
             ({for_load} of them for load{})",
            no_set
                .as_ref()
                .map_or_else(String::new, |why| format!("; the rest: {why}"))
        ));
    }
    if !unjudged_reasons.is_empty() {
        not_judged::fail("launch-path", &unjudged_reasons.join("; and "));
    }
}

/// One clock figure as a row of a Markdown table behind the prefix `clock row: `, the line
/// `tools/daily-clocks.sh` copies into the day's record: the figure, its value, its band and the
/// verdict, whatever the verdict was (ADR 9366), `?` for a figure not taken. A `|` in a figure's name would split the row, so it is written `/`.
fn clock_row(what: &str, key: &str, value: Option<f64>, band: Band, verdict: &str) {
    println!(
        "clock row: | launch_path | {} ({key}) | {} | {:.3} .. {:.3} | {verdict} |",
        what.replace('|', "/"),
        value.map_or_else(|| "?".to_owned(), |value| format!("{value:.3}")),
        band.low,
        band.high
    );
}

/// Every clock band `check` states whose figure is not among `judged`: a document that is not here, a
/// child that failed, a driver that wrote no shader where it was pointed. Each has its row all the
/// same, so that the day's record counts it as left unjudged and not as nothing (ADR 9943).
fn clock_figures_not_taken(
    check: &Check,
    judged: &[(String, Judged)],
) -> Vec<(String, &'static str, Band)> {
    let device = [
        ("the graphics device", "bring_up_ms", check.bring_up_ms),
        (
            "the graphics device, its shader cache empty",
            "cold_shaders_bring_up_ms",
            check.cold_shaders_bring_up_ms,
        ),
        (
            "page one of the calibration document, its shader cache empty",
            "cold_shaders_first_page_ms",
            check.cold_shaders_first_page_ms,
        ),
    ];
    let documents = check.documents.iter().flat_map(|row| {
        [
            ("the cold open", "cold_open_ms", row.cold_open_ms),
            ("the warm open", "warm_open_ms", row.warm_open_ms),
            ("time to first page", "first_page_ms", row.first_page_ms),
            (
                "time to first page from a cold page cache",
                "cold_first_page_ms",
                row.cold_first_page_ms,
            ),
            (
                "a page turn, read ahead",
                "turn_ahead_ms",
                row.turn_ahead_ms,
            ),
            ("a page turn, turned back", "turn_back_ms", row.turn_back_ms),
            ("a page turn", "turn_ms", row.turn_ms),
            (
                "starting the script worker",
                "script_spawn_ms",
                row.script_spawn_ms,
            ),
            (
                "the script worker's first run",
                "script_first_run_ms",
                row.script_first_run_ms,
            ),
        ]
        .map(|(what, key, pin)| (format!("{}: {what}", row.path), key, pin.band()))
    });
    device
        .map(|(what, key, band)| (what.to_owned(), key, band))
        .into_iter()
        .chain(documents)
        .filter_map(|(what, key, band)| Some((what, key, band?)))
        .filter(|(what, key, _)| {
            !judged
                .iter()
                .any(|(taken, figure)| taken == what && figure.key == *key)
        })
        .collect()
}

/// **A child asked for small pages runs with its huge pages off, and one not asked keeps the
/// machine's** (ADR 1902). Read back from the kernel in both directions, so that the state the
/// memory band rests on is seen to be set by the suffix and by nothing else (trap 13): a child
/// that read `1` either way would pass the gate's refusal while measuring the machine's pages.
#[cfg(target_os = "linux")]
#[test]
fn a_small_pages_child_has_its_huge_pages_off_and_no_other_child_does() {
    let state = |phase: &str| -> String {
        let exe = match std::env::current_exe() {
            Ok(exe) => exe,
            Err(error) => panic!("no current exe: {error}"),
        };
        let output = match Child::new(exe)
            .args(["--exact", "launch_probe", "--nocapture", "--test-threads=1"])
            .env(PHASE, phase)
            .output()
        {
            Ok(output) => output,
            Err(error) => panic!("the {phase} child did not run: {error}"),
        };
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        said.lines()
            .find_map(|line| line.split("small_pages=").nth(1))
            .map_or_else(
                || panic!("the {phase} child printed no state: {said}"),
                |value| value.split_whitespace().next().unwrap_or("").to_owned(),
            )
    };
    assert_eq!(state(&format!("pages{SMALL_PAGES}")), "1");
    assert_eq!(state("pages"), "0");
}

/// **The carve-out's reading is the kernel's words, and the rule declines ADR 1872's run** (ADR
/// 1891). The text is a render node's `fdinfo` as this machine's `amdgpu` prints it, with ADR
/// 1872's figures in it: 197 476 KiB asked of the carve-out, 868 KiB placed there. Planted the
/// other way — everything asked, placed — the same rule judges, so the guard is not one that
/// always fires (trap 39); and a descriptor that is no DRM client is no reading.
#[test]
fn the_carve_out_is_read_from_fdinfo_and_declines_a_device_it_had_no_room_for() {
    let fdinfo = "pos:\t0\nflags:\t02100002\nmnt_id:\t39\nino:\t515\ndrm-driver:\tamdgpu\n\
                  drm-client-id:\t772374\ndrm-pdev:\t0000:65:00.0\npasid:\t51644\n\
                  drm-total-vram:\t193 MiB\ndrm-resident-vram:\t1 MiB\n\
                  drm-memory-vram:\t868 KiB\ndrm-memory-gtt: \t265508 KiB\n\
                  amd-evicted-vram:\t0 KiB\namd-requested-vram:\t197476 KiB\n\
                  amd-requested-gtt:\t2048 KiB\n";
    assert_eq!(
        drm_client(fdinfo),
        Some(("772374".to_owned(), "0000:65:00.0".to_owned(), 197_476, 868))
    );
    assert_eq!(drm_client("pos:\t0\nflags:\t02\nmnt_id:\t39\n"), None);
    assert_eq!(usage_stat_kib("12 KiB"), Some(12));
    assert_eq!(usage_stat_kib("2 MiB"), Some(2048));
    assert_eq!(usage_stat_kib("1 GiB"), Some(1 << 20));
    assert_eq!(usage_stat_kib("4096"), Some(4));
    assert_eq!(usage_stat_kib("4 TiB"), None);
    assert_eq!(usage_stat_kib("4 KiB extra"), None);

    let full = CarveOut {
        total: 512 << 10,
        used: 420 << 10,
        asked: 197_476,
        placed: 868,
    };
    assert!(!full.had_room(), "ADR 1872's run had no room");
    assert_eq!(full.others_kib(), (420 << 10) - 868);
    assert!(full.phrase().contains("no room"), "{}", full.phrase());
    let roomy = CarveOut {
        placed: 197_476,
        used: 300 << 10,
        ..full
    };
    assert!(roomy.had_room(), "every kibibyte asked was placed");
    assert!(!roomy.phrase().contains("no room"), "{}", roomy.phrase());

    // A child's four fields come back as the reading they were printed from, and a child that
    // printed `-` for any of them has none.
    let printed: Fields = CarveOut::fields(Some(full))
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    assert_eq!(CarveOut::of(&printed), Some(full));
    let absent: Fields = CarveOut::fields(None)
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
    assert_eq!(CarveOut::of(&absent), None);
}

/// **The residency reading sees a drop that did nothing** (ADR 2158, trap 13): a file on `tmpfs`,
/// read and then dropped as every cold sample is, is still resident, and the reading says so —
/// the case that declines a cold figure. And a file just read reads as resident at all, so a
/// reading of nought on the build directory's copies is the drop working rather than an
/// instrument that always answers nought. A machine without `fincore` or `/dev/shm` says which.
#[cfg(target_os = "linux")]
#[test]
fn a_drop_that_left_the_file_resident_is_read_as_resident() {
    let shm = Path::new("/dev/shm");
    if !shm.is_dir() {
        println!("no /dev/shm here, so the tmpfs half of the reading is not asked");
        return;
    }
    let file = shm.join(format!("launch-path-residency-{}", std::process::id()));
    if let Err(error) = std::fs::write(&file, vec![0x5A_u8; 64 << 10]) {
        panic!("{} does not write: {error}", file.display());
    }
    let read = std::fs::read(&file).map(|bytes| bytes.len());
    let dropped = drop_the_page_cache(&file);
    let left = left_in_the_cache_kib(&file);
    let _ = std::fs::remove_file(&file);
    assert_eq!(read.ok(), Some(64 << 10));
    if let Err(complaint) = dropped {
        panic!("the drop itself was refused: {complaint}");
    }
    match left {
        Some(kib) => assert!(
            kib >= 64.0,
            "a tmpfs file read {kib} KiB resident after a drop where tmpfs keeps all 64, so the \
             reading cannot see a drop that did nothing"
        ),
        None => println!("`fincore` does not answer here, so the reading is not asked"),
    }
}
