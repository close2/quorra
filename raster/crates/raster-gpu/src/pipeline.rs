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
//! | `pipeline.rs` | the store: one lock, one map, one slot per compile in flight, laziness, and the compile that fills it |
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

/// The store's mutable half, behind its one lock.
///
/// The three `function_*` maps are the generated shaders of ADR 0053, and they are a
/// second table rather than more entries in the first because their key is a program's
/// content hash rather than a [`Kind`]: what is compiled is a function of what a caller
/// uploaded, so it cannot be enumerated at construction and is never in the warm set.
/// `pipeline/function.rs` owns every operation on them.
struct StoreState {
    layouts: Option<Arc<Layouts>>,
    /// The parsed modules, or the refusal that stopped them — cached either way. A
    /// module a backend rejects is rejected identically every time it is asked for, so
    /// re-parsing per frame would cost the parse and answer nothing new; keeping the
    /// refusal is also what lets every later frame be refused in the same words.
    modules: Option<Result<Arc<Modules>, PipelineProblem>>,
    pipelines: HashMap<(Kind, wgpu::TextureFormat), Arc<wgpu::RenderPipeline>>,
    /// One slot per pipeline being compiled now, held by the thread compiling it for the whole
    /// of that compile (ADR 7493). A second asker of the same pipeline waits on the slot and
    /// on nothing else, and an asker of any other pipeline does not wait at all: the store's
    /// lock is not held across a compile, which on Direct3D 12 WARP can take over a second.
    compiling: HashMap<(Kind, wgpu::TextureFormat), Arc<Mutex<()>>>,
    /// The pipelines this adapter refused, kept for the reason `modules` keeps a refused
    /// module (ADR 1929): the same descriptor is refused in the same words every time, and on
    /// DX12 asking again costs a whole failing FXC compile inside every frame that needs it.
    /// Keyed as `pipelines` is, so one refused format takes no other format with it.
    refused: HashMap<(Kind, wgpu::TextureFormat), PipelineProblem>,
    /// A kind built against an entry point its module does not have, so that a test can
    /// watch `create_render_pipeline` refuse (ADR 1929).
    #[cfg(test)]
    broken: Option<Kind>,
    /// One parsed module per generated shader, shared by that shader's three styles.
    function_modules: HashMap<ProgramHash, wgpu::ShaderModule>,
    /// Which program each generated shader came from, so that a released program can find
    /// every shader it generated.
    function_shaders: HashMap<ProgramHash, ProgramHash>,
    function_pipelines: HashMap<FunctionKey, Arc<wgpu::RenderPipeline>>,
    /// The generated pipelines this adapter refused, kept by the key `function_pipelines` uses
    /// for `refused`'s reason (ADR 1929, ADR 1962).
    function_refused: HashMap<FunctionKey, PipelineProblem>,
    /// How many times a generated pipeline was compiled, refused or not, so that a test can
    /// tell a kept refusal from a second compile that failed the same way (ADR 1962).
    #[cfg(test)]
    function_compiles: usize,
}

/// The lazily-populated set of render pipelines, shared between the device and its
/// warm-up thread.
///
/// Two threads never compile the same pipeline twice: whoever arrives second waits on that
/// pipeline's slot in `compiling` and finds it done. The store's lock itself is held only to
/// look up, to take a slot and to record, never across a compile (ADR 7493), so a frame that
/// asks for a built pipeline while the warm-up thread compiles another is not kept waiting.
pub(crate) struct PipelineStore {
    device: wgpu::Device,
    state: Mutex<StoreState>,
    /// Where the warm-up has got to, under a lock of its own rather than `state`'s.
    ///
    /// **Asking whether the device is warm must not wait for it to be.** `state` is taken by
    /// every step of the warm set, the parse of the modules among them, and a reader queued
    /// behind those steps waits for the warm set: `Device::startup` read at once after
    /// construction took 4.1 to 4.3 ms on RADV and about 22 on llvmpipe that way, which put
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
    /// ADR 2354). A cell of its own rather than an entry of `state`, so that the lane's compile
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
        let state = self.lock();
        f.debug_struct("PipelineStore")
            .field("compiled", &state.pipelines.len())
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
            state: Mutex::new(StoreState {
                layouts: None,
                modules: None,
                pipelines: HashMap::new(),
                compiling: HashMap::new(),
                refused: HashMap::new(),
                #[cfg(test)]
                broken: None,
                function_modules: HashMap::new(),
                function_shaders: HashMap::new(),
                function_pipelines: HashMap::new(),
                function_refused: HashMap::new(),
                #[cfg(test)]
                function_compiles: 0,
            }),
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
    /// did the compiling, so the frame that paid the one-off cost can name it in its
    /// `Timings::phases`.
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
        let key = (kind, format);
        let started = Instant::now();
        let slot = {
            let mut state = self.lock();
            if let Some(done) = Self::finished(&state, key) {
                return done.map(|pipeline| (pipeline, None));
            }
            Arc::clone(state.compiling.entry(key).or_default())
        };
        // Held for the whole compile, so a second asker of this pipeline waits here for it
        // (and names the wait as its frame's compile), while the store's lock stays free. A
        // poisoned slot means a compile panicked; the slot guards no data, so taking it is sound.
        let _compiling = slot
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let base = {
            let mut state = self.lock();
            if let Some(done) = Self::finished(&state, key) {
                return done.map(|pipeline| (pipeline, Some(started.elapsed())));
            }
            #[cfg(test)]
            let broken = state.broken == Some(kind);
            #[cfg(not(test))]
            let broken = false;
            Self::base(&self.device, &mut state).map(|base| (base, broken))
        };
        let built = base.and_then(|((layouts, modules), broken)| {
            self.compile(&layouts, &modules, kind, format, broken)
        });
        let mut state = self.lock();
        state.compiling.remove(&key);
        match built {
            Ok(pipeline) => {
                let pipeline = Arc::new(pipeline);
                state.pipelines.insert(key, Arc::clone(&pipeline));
                Ok((pipeline, Some(started.elapsed())))
            }
            Err(problem) => {
                state.refused.insert(key, problem.clone());
                Err(problem)
            }
        }
    }

    /// What became of a pipeline already compiled or refused, if anything has.
    fn finished(
        state: &StoreState,
        key: (Kind, wgpu::TextureFormat),
    ) -> Option<Result<Arc<wgpu::RenderPipeline>, PipelineProblem>> {
        if let Some(pipeline) = state.pipelines.get(&key) {
            return Some(Ok(Arc::clone(pipeline)));
        }
        state.refused.get(&key).cloned().map(Err)
    }

    /// Builds `kind`'s pipeline from here on against an entry point its module does not
    /// have, so that `create_render_pipeline` refuses it (ADR 1929).
    #[cfg(test)]
    pub(crate) fn break_pipeline(&self, kind: Kind) {
        self.lock().broken = Some(kind);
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
        let mut state = self.lock();
        pick(Self::layouts(&self.device, &mut state)).clone()
    }

    fn lock(&self) -> MutexGuard<'_, StoreState> {
        // A poisoned lock means a compile panicked; every mutation under this lock is
        // an atomic insert or flag set, so the guarded data is still consistent and
        // continuing is sound.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The layouts alone, created on first need.
    fn layouts<'a>(device: &wgpu::Device, state: &'a mut StoreState) -> &'a Layouts {
        state
            .layouts
            .get_or_insert_with(|| Arc::new(Layouts::new(device)))
    }

    /// Both halves of what a pipeline is built from, each created on first need and handed
    /// out shared, so that the compile which uses them holds no lock of the store's.
    fn base(
        device: &wgpu::Device,
        state: &mut StoreState,
    ) -> Result<(Arc<Layouts>, Arc<Modules>), PipelineProblem> {
        let layouts = Arc::clone(
            state
                .layouts
                .get_or_insert_with(|| Arc::new(Layouts::new(device))),
        );
        let modules = state
            .modules
            .get_or_insert_with(|| Modules::new(device).map(Arc::new))
            .clone()?;
        Ok((layouts, modules))
    }

    /// Build one pipeline, or name what this adapter refused.
    ///
    /// `broken` is the test plant of `PipelineStore::break_pipeline`, always `false` outside
    /// the crate's tests.
    fn compile(
        &self,
        layouts: &Layouts,
        modules: &Modules,
        kind: Kind,
        format: wgpu::TextureFormat,
        broken: bool,
    ) -> Result<wgpu::RenderPipeline, PipelineProblem> {
        let spec = Spec::of(kind, layouts, modules);
        let entry = if broken {
            "an_entry_point_no_module_has"
        } else {
            spec.entry
        };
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
}
