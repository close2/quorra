//! Pipelines and shaders: how few, how late, and what happens when one is refused.
//!
//! Section 7 of the brief makes this module a startup-latency problem before it is a
//! rendering problem. The caller renders page one on its CPU backend *while we
//! initialise*, so what we cost before the first frame is what decides whether the
//! handover is invisible. The rules, from the brief and `raster/doc/PLAN.md` section 1.8:
//!
//! - **No pipeline compilation on the critical path of device construction.**
//!   `PipelineStore::new` creates nothing on the GPU; the warm set compiles on a
//!   background thread (`PipelineStore::spawn_warm_up`), and its duration lands in
//!   `StartupTimings::pipeline_compilation`. Nobody waits on that thread — but the
//!   device *owns* it and joins it when dropped, because a thread inside the driver
//!   may not outlive the device it compiles for (ADR 0018).
//! - **Compiled lazily.** A render that needs a pipeline the warm thread has not
//!   already produced compiles it on the spot — correct frames, sooner, at a one-off
//!   cost the frame's `Timings::phases` names — and every later frame finds it cached.
//! - **Few.** The warm set is the two lanes a page of text needs — the analytic
//!   rectangle (`Kind::RectOver`) and the coverage quad (`Kind::CoverOver`) — plus
//!   the compositor's `Kind::Composite` and `Kind::Blit`, which a first frame with a
//!   group otherwise compiles inside itself (ADR 0040). Everything else — knockout
//!   variants, the image and shading quads (ADR 0011) — compiles on first use, except
//!   that a host which turns pages asks for the page lane's image, line and shading quads
//!   and the soft mask's reduction once its first frame is complete (ADR 7493). Each
//!   kind is instantiated per target format, and a device constructed for a surface
//!   warms the presenting lanes in the surface's negotiated format too (ADR 0043) —
//!   including `Kind::Present`, the one pass a detached
//!   [`Presenter`](crate::present::Presenter) draws with, so that detaching one
//!   compiles nothing (ADR 0056).
//!
//! The pipeline cache blob brief section 7 also asks for is deliberately absent: `wgpu` 30 exposes
//! it only through an `unsafe` constructor, this crate is `#![forbid(unsafe_code)]`,
//! and ADR 0013 weighed the exception against the startup measurement and declined
//! it — the warm set compiles in ~9 ms on a thread nobody blocks on.
//!
//! # A pipeline that cannot be built is refused, not survived
//!
//! `wgpu` reports a shader or pipeline failure *out of band*: the constructor hands
//! back a handle either way and the error goes to the device's uncaptured-error
//! handler, whose default is to panic — on whatever thread was compiling, which for
//! the warm set is a thread nobody is listening to. Every compile here therefore runs
//! inside a validation and an internal error scope (`captured`), a captured failure
//! becomes a [`PipelineProblem`], and the store's `get` is fallible so the frame that
//! needed the pipeline is refused by name (ADR 0042) — and refused again in the same
//! words without a second compile, because the adapter's answer does not change (ADR
//! 1929). What the warm-up thread ends with is recorded in [`WarmUp`] on **every** exit
//! path, so its `wait_until_warm` always returns.
//!
//! # The module's five files, and what each one's one thing is
//!
//! Fallibility is the seam three of them are cut along: `layouts.rs` is the half of a
//! pipeline no adapter can refuse, `spec.rs` is what each pipeline `Kind` *is*, and
//! this file is the store. `warm.rs` is cut along a different one — it is a state
//! machine with a thread of its own — and `function.rs` along a third, the key. rustdoc
//! inlines a re-export from a private module (ADR 0051 section 1), so this table is the only
//! place the structure survives into the documentation:
//!
//! | Module | Its one thing |
//! |---|---|
//! | `pipeline.rs` | the store: one slot per pipeline, laziness, and the compile that fills a slot |
//! | `pipeline/layouts.rs` | the binding tables every pipeline is built against — the half that cannot be refused |
//! | `pipeline/spec.rs` | what each `Kind` *is*: its shader, entry points, vertex layout and blend state |
//! | `pipeline/warm.rs` | the warm-up: which pipelines are compiled before anyone asks, and the state machine that reports what became of that |
//! | `pipeline/function.rs` | ADR 0053's generated shaders, keyed by a program's content hash rather than by a `Kind` |
//!
//! The store knows nothing about the warm-up beyond one field: `warm.rs` asks
//! `PipelineStore::get` for the pipelines it wants like any other caller, which is why
//! **a change to what a device warms cannot change what a frame compiles.**
//!
//! # Shaders are code, and this project's rules apply to them
//!
//! WGSL lives in `src/shaders/`, and every function implementing a normative
//! requirement carries its clause number in a comment — a WGSL blend function is not
//! exempt from CLAUDE.md principle 5 just because it is not Rust. A shader whose
//! invariants are not stated beside it is write-only code (principle 4); each shader
//! states its coverage definition and its determinism argument inline.

mod function;
mod layouts;
mod spec;
mod warm;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::error::PipelineProblem;
use crate::function::ProgramHash;
use crate::shaders;
use crate::startup::WarmUp;
use function::FunctionKey;
use layouts::Layouts;
use spec::Spec;

pub(crate) use spec::{Kind, Style};
pub(crate) use warm::AfterFirstFrame;

/// The format the warm-up thread compiles for: the readback and host-texture format,
/// which every headless frame needs.
pub(crate) const WARM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Run `create` inside a `wgpu` validation and an internal error scope, and hand back what
/// either captured.
///
/// This is the whole mechanism by which a refused shader becomes a value rather than a
/// panic. The scope is thread-local, so the warm-up thread and a frame compiling on
/// demand each capture their own without seeing the other's — and so does a
/// [`Presenter`](crate::present::Presenter) binding a layer texture on a third thread,
/// which is the other creation in this crate whose failure must be a value (ADR 0056).
///
/// **Two scopes, because a scope catches one of `wgpu`'s error types and a refused pipeline
/// arrives as either** (ADR 1929). What `wgpu` finds wrong with a descriptor is a validation
/// error; what the backend's own shader compiler refuses — DX12's FXC failing to compile the
/// HLSL `naga` wrote — is an internal one (`wgpu-core` 30 maps `hal::PipelineError::Linkage`
/// to `CreateRenderPipelineError::Internal`). A validation scope alone let that reach the
/// uncaptured handler while the handle came back as though built, and the frame then drew
/// with a pipeline that did not exist. They are popped innermost first, as `wgpu` requires.
///
/// `pollster` resolves the pops, which block on nothing: `wgpu`'s own backend pops a
/// scope synchronously and returns an already-ready future, so this is the same "a
/// thread is not a runtime" position CLAUDE.md's stack table takes for the two awaits
/// in device creation.
pub(crate) fn captured<T>(
    device: &wgpu::Device,
    create: impl FnOnce() -> T,
) -> (T, Option<String>) {
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let handle = create();
    let invalid = pollster::block_on(validation.pop());
    let failed = pollster::block_on(internal.pop());
    (handle, invalid.or(failed).map(|error| error.to_string()))
}

/// The ten parsed WGSL modules, made together on first need.
///
/// Together because they are one artefact: the shaders this crate ships either all
/// parse on an adapter or the adapter cannot run this renderer, and there is no useful
/// state in between where some of a page draws.
struct Modules {
    rect: wgpu::ShaderModule,
    line: wgpu::ShaderModule,
    cover: wgpu::ShaderModule,
    image: wgpu::ShaderModule,
    shading: wgpu::ShaderModule,
    composite: wgpu::ShaderModule,
    reduce: wgpu::ShaderModule,
    blit: wgpu::ShaderModule,
    present: wgpu::ShaderModule,
    winding: wgpu::ShaderModule,
}

impl Modules {
    /// Parse every module, or name the first one this adapter refused.
    fn new(device: &wgpu::Device) -> Result<Self, PipelineProblem> {
        let module = |shader: &'static str, source: &str| {
            let (module, detail) = captured(device, || {
                device.create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some(shader),
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
            });
            match detail {
                Some(detail) => Err(PipelineProblem::Shader { shader, detail }),
                None => Ok(module),
            }
        };
        Ok(Self {
            rect: module("raster rect", shaders::RECT)?,
            line: module("raster line", shaders::LINE)?,
            cover: module("raster coverage", shaders::COVERAGE)?,
            image: module("raster image", shaders::IMAGE)?,
            shading: module("raster shading", shaders::SHADING)?,
            composite: module("raster composite", shaders::COMPOSITE)?,
            reduce: module("raster reduce", shaders::REDUCE)?,
            blit: module("raster blit", shaders::BLIT)?,
            present: module("raster present", shaders::PRESENT)?,
            winding: module("raster winding", shaders::WINDING)?,
        })
    }
}

/// One fixed-table pipeline's slot: empty until the first ask compiles it, then the pipeline or
/// the adapter's refusal of it for good.
///
/// The refusal is kept for the reason [`PipelineStore::modules`] keeps a refused module (ADR
/// 1929): the same descriptor is refused in the same words every time, and on DX12 asking again
/// costs a whole failing FXC compile inside every frame that needs it. A slot per key, so one
/// refused format takes no other format with it.
type Slot = Arc<OnceLock<Result<Arc<wgpu::RenderPipeline>, PipelineProblem>>>;

/// The generated shaders of ADR 0053, behind a lock of their own.
///
/// A second table rather than more slots in the first because their key is a program's content
/// hash rather than a [`Kind`]: what is compiled is a function of what a caller uploaded, so it
/// cannot be enumerated at construction and is never in the warm set. `pipeline/function.rs` owns
/// every operation on them, and a generated compile holds this lock and no other, so it holds up
/// no fixed-table ask and no layout.
struct FunctionTables {
    /// One parsed module per generated shader, shared by that shader's three styles.
    modules: HashMap<ProgramHash, wgpu::ShaderModule>,
    /// Which program each generated shader came from, so that a released program can find
    /// every shader it generated.
    shaders: HashMap<ProgramHash, ProgramHash>,
    pipelines: HashMap<FunctionKey, Arc<wgpu::RenderPipeline>>,
    /// The generated pipelines this adapter refused, kept by the key `pipelines` uses
    /// for a fixed slot's reason (ADR 1929, ADR 1962).
    refused: HashMap<FunctionKey, PipelineProblem>,
    /// How many times a generated pipeline was compiled, refused or not, so that a test can
    /// tell a kept refusal from a second compile that failed the same way (ADR 1962).
    #[cfg(test)]
    compiles: usize,
}

/// What a test can make a fixed-table compile do, so that it can watch the store from outside a
/// compile that has not finished.
#[cfg(test)]
#[derive(Default)]
struct CompileHooks {
    /// A kind built against an entry point its module does not have, so that a test can watch
    /// `create_render_pipeline` refuse (ADR 1929).
    broken: Option<Kind>,
    /// A kind whose next compile says it has begun on the first channel and then waits on the
    /// second before it builds anything.
    stall: Option<(
        Kind,
        std::sync::mpsc::Sender<()>,
        std::sync::mpsc::Receiver<()>,
    )>,
    /// How many fixed-table compiles ran, refused or not, per key.
    compiles: HashMap<(Kind, wgpu::TextureFormat), usize>,
}

/// The lazily-populated set of render pipelines, shared between the device and its
/// warm-up thread.
///
/// **A compile holds up only the asks for the pipeline it is compiling.** Each `(Kind, format)`
/// has a slot of its own ([`Slot`]), and the table of slots is locked only long enough to find or
/// add one; the compile itself runs in the slot's once-cell. Two threads therefore never compile
/// the same pipeline twice — whoever arrives second waits in that slot and finds it done — while
/// a frame that needs a pipeline already built, or another one, or only a bind-group layout,
/// waits for nothing the warm-up thread is compiling (CLAUDE.md principle 2: nothing on the launch
/// path waits for warmth; ADR 6879).
pub(crate) struct PipelineStore {
    device: wgpu::Device,
    /// The binding tables, made together on first need. No adapter can refuse one
    /// (`layouts.rs`), so the cell holds the tables themselves.
    layouts: OnceLock<Layouts>,
    /// The parsed modules, or the refusal that stopped them — cached either way. A module a
    /// backend rejects is rejected identically every time it is asked for, so re-parsing per
    /// frame would cost the parse and answer nothing new; keeping the refusal is also what lets
    /// every later frame be refused in the same words. Every compile needs them, so a compile
    /// that arrives during the parse waits for it, and a layout ask does not.
    modules: OnceLock<Result<Modules, PipelineProblem>>,
    /// One slot per fixed-table pipeline, locked only to find or add a slot.
    table: Mutex<HashMap<(Kind, wgpu::TextureFormat), Slot>>,
    /// The generated shaders' tables (`pipeline/function.rs`).
    functions: Mutex<FunctionTables>,
    #[cfg(test)]
    hooks: Mutex<CompileHooks>,
    /// Where the warm-up has got to, under a lock of its own rather than `state`'s.
    ///
    /// **Asking whether the device is warm must not wait for it to be.** A lock held across
    /// compiles, which the warm-up thread took again the moment it let go, made a reader queued
    /// behind it wait for the whole warm set: `Device::startup` read at
    /// once after construction took 4.1 to 4.3 ms on RADV and about 22 on llvmpipe, which put
    /// `CLAUDE.md`'s forbidden wait for warmth on a host's launch path through an instrument
    /// read (the caller's ADR 1558).
    warm_up: Mutex<WarmUp>,
    /// Released when `warm_up` stops being [`WarmUp::Running`]. **Every line that
    /// waits on it or notifies it is in `warm.rs`**, which is what makes "exactly one
    /// notifier, and it notifies on every exit path" a property of one file rather than
    /// a habit spread over two.
    warmed: Condvar,
    /// The compute coverage lane's four pipelines, or the refusal that stopped them
    /// ([`compute::Kept`](crate::compute::Kept)): compiled by the first frame that takes the
    /// lane, or ahead of it by the warm-up thread on a device whose host asked for that
    /// ([`Options::warm_compute_lane`](crate::startup::Options::warm_compute_lane), the caller's
    /// ADR 2354). A cell of its own rather than a slot of `table`, so that the lane's compile
    /// on the warm-up thread holds no lock a render pipeline's ask waits behind; a frame that
    /// arrives while that compile runs waits for it in the cell rather than starting a second.
    compute: OnceLock<crate::compute::Kept>,
    /// What the compute lane's warm-up waits for once the warm set is recorded: the device's
    /// first completed frame, or the device going ([`warm::LaneCue`]). **Every line that
    /// waits on it or notifies it is in `warm.rs`**, as `warmed`'s are.
    lane_cue: Mutex<warm::LaneCue>,
    /// Released when `lane_cue` stops being [`LaneCue::Waiting`](warm::LaneCue::Waiting).
    lane_cued: Condvar,
}

impl std::fmt::Debug for PipelineStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let compiled = self
            .table()
            .values()
            .filter(|slot| matches!(slot.get(), Some(Ok(_))))
            .count();
        f.debug_struct("PipelineStore")
            .field("compiled", &compiled)
            .field("warm_up", &self.warm_up())
            .finish_non_exhaustive()
    }
}

impl PipelineStore {
    /// A store with nothing compiled. Cheap by design: this runs inside
    /// `Device::headless`, whose contract is to return before pipelines exist.
    pub(crate) fn new(device: wgpu::Device) -> Arc<Self> {
        Arc::new(Self {
            device,
            layouts: OnceLock::new(),
            modules: OnceLock::new(),
            table: Mutex::new(HashMap::new()),
            functions: Mutex::new(FunctionTables {
                modules: HashMap::new(),
                shaders: HashMap::new(),
                pipelines: HashMap::new(),
                refused: HashMap::new(),
                #[cfg(test)]
                compiles: 0,
            }),
            #[cfg(test)]
            hooks: Mutex::new(CompileHooks::default()),
            warm_up: Mutex::new(WarmUp::Running),
            warmed: Condvar::new(),
            compute: OnceLock::new(),
            lane_cue: Mutex::new(warm::LaneCue::NotAsked),
            lane_cued: Condvar::new(),
        })
    }

    /// The compute lane's pipelines, compiling them now if neither the warm-up thread nor an
    /// earlier frame has, or the refusal kept from the compile that tried (ADR 1962). The
    /// second element is `Some(duration)` when this call did the compiling or waited for the
    /// warm-up thread's compile to end, so the frame that paid can name it in its phases.
    pub(crate) fn compute_lane(&self) -> (&crate::compute::Kept, Option<Duration>) {
        if let Some(kept) = self.compute.get() {
            return (kept, None);
        }
        let started = Instant::now();
        let kept = self
            .compute
            .get_or_init(|| crate::compute::Pipelines::compile(&self.device));
        (kept, Some(started.elapsed()))
    }

    /// The compute lane's pipelines compiled ahead of its first frame, by the warm-up thread
    /// (the caller's ADR 2354). A refusal is kept in the cell, so the lane's first frame hears
    /// it by name as it would have from its own compile (ADR 1962).
    pub(crate) fn warm_compute_lane(&self) {
        self.compute
            .get_or_init(|| crate::compute::Pipelines::compile(&self.device));
    }

    /// The pipeline for a lane and target format, compiling it now if the warm
    /// thread has not already. The second element is `Some(duration)` when this call
    /// did the compiling, or waited in the pipeline's slot for another thread's compile of it to
    /// end, so the frame that paid the one-off cost can name it in its `Timings::phases`.
    ///
    /// # Errors
    ///
    /// [`PipelineProblem`] when this adapter refuses one of the crate's shader modules
    /// or the pipeline built from them. Both are remembered, because neither will build
    /// next time either: a refused pipeline is refused again for its kind and format
    /// without a second compile (ADR 1929), and a later `get` for another format is
    /// unaffected.
    pub(crate) fn get(
        &self,
        kind: Kind,
        format: wgpu::TextureFormat,
    ) -> Result<(Arc<wgpu::RenderPipeline>, Option<Duration>), PipelineProblem> {
        // The table's lock ends with this block: it is held to find or add the slot, and
        // never across a compile.
        let slot = Arc::clone(self.table().entry((kind, format)).or_default());
        if let Some(done) = slot.get() {
            return done.clone().map(|pipeline| (pipeline, None));
        }
        let started = Instant::now();
        let done = slot.get_or_init(|| self.compile(kind, format).map(Arc::new));
        done.clone()
            .map(|pipeline| (pipeline, Some(started.elapsed())))
    }

    /// Builds `kind`'s pipeline from here on against an entry point its module does not
    /// have, so that `create_render_pipeline` refuses it (ADR 1929).
    #[cfg(test)]
    pub(crate) fn break_pipeline(&self, kind: Kind) {
        self.hooks().broken = Some(kind);
    }

    /// Makes the next compile of `kind` send on `begun` once it has started and then wait for
    /// `release` before it builds anything, so that a test can ask the store for other things
    /// while that compile is unfinished.
    #[cfg(test)]
    pub(crate) fn stall_compile(
        &self,
        kind: Kind,
        begun: std::sync::mpsc::Sender<()>,
        release: std::sync::mpsc::Receiver<()>,
    ) {
        self.hooks().stall = Some((kind, begun, release));
    }

    /// How many times the pipeline for `kind` and `format` was compiled, refused or not.
    #[cfg(test)]
    pub(crate) fn compiles_of(&self, kind: Kind, format: wgpu::TextureFormat) -> usize {
        self.hooks()
            .compiles
            .get(&(kind, format))
            .copied()
            .unwrap_or_default()
    }

    /// Whether the pipeline for `kind` and `format` is compiled and kept.
    #[cfg(test)]
    pub(crate) fn is_compiled(&self, kind: Kind, format: wgpu::TextureFormat) -> bool {
        self.table()
            .get(&(kind, format))
            .is_some_and(|slot| matches!(slot.get(), Some(Ok(_))))
    }

    /// Whether this adapter's refusal of `kind` in `format` is kept.
    #[cfg(test)]
    pub(crate) fn is_refused(&self, kind: Kind, format: wgpu::TextureFormat) -> bool {
        self.table()
            .get(&(kind, format))
            .is_some_and(|slot| matches!(slot.get(), Some(Err(_))))
    }

    /// Every key whose pipeline is compiled and kept.
    #[cfg(test)]
    pub(crate) fn compiled_keys(&self) -> Vec<(Kind, wgpu::TextureFormat)> {
        self.table()
            .iter()
            .filter(|(_, slot)| matches!(slot.get(), Some(Ok(_))))
            .map(|(key, _)| *key)
            .collect()
    }

    #[cfg(test)]
    fn hooks(&self) -> MutexGuard<'_, CompileHooks> {
        // Poisoned only by a test that panicked while it set a hook, which leaves the hooks
        // whole: each write is one assignment.
        self.hooks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The bind-group layout for the globals uniform.
    pub(crate) fn globals_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.globals)
    }

    /// The bind-group layout for the lane textures (atlas, scratch, soft mask).
    pub(crate) fn textures_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.textures)
    }

    /// The image quad's bind-group layout.
    pub(crate) fn image_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.image)
    }

    /// The shading quad's bind-group layout.
    pub(crate) fn shading_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.shading)
    }

    /// The function quad's bind-group layout (ADR 0053).
    pub(crate) fn function_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.function)
    }

    /// The composite pass's bind-group layout.
    pub(crate) fn composite_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.composite)
    }

    /// The reduce pass's bind-group layout.
    pub(crate) fn reduce_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.reduce)
    }

    /// The winding sheet's globals layout, shared by both passes of the GPU lane.
    pub(crate) fn winding_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.winding)
    }

    /// The blit pass's bind-group layout.
    pub(crate) fn blit_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.blit)
    }

    /// The present pass's bind-group layout (ADR 0056).
    pub(crate) fn present_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.present)
    }

    /// The winding resolve's source layout: one sampled texture.
    pub(crate) fn sampled_layout(&self) -> wgpu::BindGroupLayout {
        self.layout(|layouts| &layouts.sampled)
    }

    /// One binding table, made with its siblings on first need.
    ///
    /// Infallible, and that is the point of `layouts.rs` being its own module: a
    /// layout is a description `wgpu` checks against nothing but itself, so no adapter
    /// can refuse one and no caller of these needs a `Result`.
    fn layout(
        &self,
        pick: impl FnOnce(&Layouts) -> &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroupLayout {
        pick(self.layouts()).clone()
    }

    /// The table of slots, held only to find or add one.
    fn table(&self) -> MutexGuard<'_, HashMap<(Kind, wgpu::TextureFormat), Slot>> {
        // Poisoned only by a panic while a slot was found or added, and each is one map
        // operation, so the table is whole either way. A compile that panics does so inside
        // its slot's once-cell, which this lock is not held across, and leaves that slot empty
        // for the next ask.
        self.table
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The generated shaders' tables.
    fn functions(&self) -> MutexGuard<'_, FunctionTables> {
        // A poisoned lock means a generated compile panicked; every mutation under this lock
        // is an atomic insert or retain, so the guarded data is still consistent and
        // continuing is sound.
        self.functions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The layouts alone, created on first need.
    fn layouts(&self) -> &Layouts {
        self.layouts.get_or_init(|| Layouts::new(&self.device))
    }

    /// The parsed modules, or the kept refusal of the first one this adapter refused.
    fn modules(&self) -> Result<&Modules, PipelineProblem> {
        self.modules
            .get_or_init(|| Modules::new(&self.device))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Build one pipeline, or name what this adapter refused.
    fn compile(
        &self,
        kind: Kind,
        format: wgpu::TextureFormat,
    ) -> Result<wgpu::RenderPipeline, PipelineProblem> {
        #[cfg(test)]
        let broken = self.test_hooks_before_compile(kind, format);
        let layouts = self.layouts();
        let modules = self.modules()?;
        let spec = Spec::of(kind, layouts, modules);
        #[cfg(test)]
        let entry = if broken {
            "an_entry_point_no_module_has"
        } else {
            spec.entry
        };
        #[cfg(not(test))]
        let entry = spec.entry;
        let buffers: Vec<Option<wgpu::VertexBufferLayout<'_>>> =
            spec.buffer.map_or_default(|(stride, attributes)| {
                vec![Some(wgpu::VertexBufferLayout {
                    array_stride: stride,
                    step_mode: spec.step,
                    attributes,
                })]
            });
        let (pipeline, detail) = captured(&self.device, || {
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(spec.label),
                    layout: Some(spec.layout),
                    vertex: wgpu::VertexState {
                        module: spec.shader,
                        entry_point: Some(spec.vertex),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &buffers,
                    },
                    primitive: wgpu::PrimitiveState {
                        topology: if spec.strip {
                            wgpu::PrimitiveTopology::TriangleStrip
                        } else {
                            wgpu::PrimitiveTopology::TriangleList
                        },
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: spec.shader,
                        entry_point: Some(entry),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: spec.blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        });
        match detail {
            Some(detail) => Err(PipelineProblem::Pipeline {
                pipeline: spec.label,
                format,
                detail,
            }),
            None => Ok(pipeline),
        }
    }

    /// Counts this compile, honours a stall staged for its kind, and says whether its kind is
    /// the one staged to be built broken.
    #[cfg(test)]
    fn test_hooks_before_compile(&self, kind: Kind, format: wgpu::TextureFormat) -> bool {
        let (broken, stall) = {
            let mut hooks = self.hooks();
            let count = hooks.compiles.entry((kind, format)).or_default();
            *count = count.saturating_add(1);
            let stall = if hooks.stall.as_ref().is_some_and(|(of, ..)| *of == kind) {
                hooks.stall.take()
            } else {
                None
            };
            (hooks.broken == Some(kind), stall)
        };
        if let Some((_, begun, release)) = stall {
            // Either end gone means the test has finished with this compile; it goes on.
            let _ = begun.send(());
            let _ = release.recv_timeout(Duration::from_secs(60));
        }
        broken
    }
}
