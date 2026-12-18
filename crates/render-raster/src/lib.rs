//! The raster backend: [`Rasterizer`] over the document renderer this viewer's
//! brief commissioned (`doc/RENDER_LIBRARY.md`, built in this workspace under `raster/`).
//!
//! This crate is the bridge the brief's integration notes said would live on this
//! side: the display list's vocabulary maps onto raster's scene almost one-to-one —
//! both were shaped by the same contract — and what differs is stated per method
//! rather than absorbed silently. The three real seams:
//!
//! - **Shadings.** Axial and radial map directly (raster anchors a shading through
//!   its own transform, exactly as [`pdf_render::Shading`] does). A *sampled*
//!   shading — a grid, standing in for a function — becomes an image clipped to the
//!   filled path; the `render-gpu` backend refuses these outright, so drawing the
//!   domain is a strict improvement, and the one divergence (no pad-extension
//!   beyond the domain rectangle) is documented at the conversion.
//! - **Strokes.** raster strokes but does not dash — dashing is settled on this
//!   side by `RENDER_LIBRARY.md` section 4.5 — so dashes run through the same `kurbo::dash` the
//!   `render-gpu` backend uses, and the §8.5.3.2 zero-length rules through the same
//!   `pdf-render` helpers, keeping the backends' answers identical by construction.
//! - **Alpha and the medium.** raster renders onto transparency and hands back
//!   straight alpha (`RENDER_LIBRARY.md` section 3); the medium is imposed here through
//!   [`pdf_render::impose_on_medium`], the same function every backend uses — or, where a
//!   page is drawn whole onto one opaque colour, in the device's read-back pass by the same
//!   integer arithmetic, so that the processor copies and converts nothing (ADR 2150).

#![forbid(unsafe_code)]

use pdf_render::{
    ClipId, DisplayList, Medium, Raster, RasterFormat, Rasterizer, SoftMaskId, TargetSpec,
};

mod cache;
mod finish;
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[cfg(test)]
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;
mod present;
mod scene;
mod stroke;
mod tiles;
mod uncaptured;
mod video;

pub use present::{FrameCost, PresentFrame, QuorraWindowRenderer, WindowTextures};
pub use scene::FunctionPaints;
pub use uncaptured::{Uncaptured, UncapturedErrors};
pub use video::VideoCost;

/// A clip's pictures converted on the graphics device into one texture kept there, which a window
/// draws as a layer of its own and never reads back (RFC 0015 section 6, rounds 5 and 6; ADR 3538).
///
/// The formula is [`QuorraRasterizer::convert_picture`]'s, the same pass, so the oracle
/// comparison of ADR 3529 holds of what the window shows. The pass is compiled at the first
/// picture and never at bring-up. The sink holds handles to the device it was taken from and a
/// share of that device's lifetime section, so the section lasts until the sink's texture is
/// released, whether the sink is dropped before the window or rasterizer that made it or after
/// (ADR 4313).
#[derive(Debug)]
pub struct VideoSink {
    parts: raster_gpu::InSection<SinkParts>,
}

/// What a [`VideoSink`] holds on the device.
#[derive(Debug)]
struct SinkParts {
    gpu: raster_gpu::wgpu::Device,
    queue: raster_gpu::wgpu::Queue,
    pass: Option<video::VideoPass>,
}

impl VideoSink {
    fn new(device: &raster_gpu::Device) -> Self {
        let (gpu, queue) = device.wgpu();
        Self {
            parts: device.in_section(SinkParts {
                gpu: gpu.clone(),
                queue: queue.clone(),
                pass: None,
            }),
        }
    }

    /// The device the sink converts on, for a host that makes a texture to draw the kept one
    /// beside, or a harness that asks the device what it holds.
    #[must_use]
    pub fn device(&self) -> &raster_gpu::wgpu::Device {
        &self.parts.gpu
    }

    /// Converts `planes` by `conversion` into the kept texture and answers it with what recording
    /// and submitting the work cost. Nothing waits for the device.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Video`] for planes that are not the size's, and
    /// [`QuorraRasterError::VideoDevice`] for what the device refused.
    pub fn convert(
        &mut self,
        planes: &pdf_render::video::Planes<'_>,
        conversion: &pdf_render::video::Conversion,
    ) -> Result<(&raster_gpu::wgpu::Texture, std::time::Duration), QuorraRasterError> {
        if !planes.are_consistent() {
            return Err(pdf_render::video::ConversionRefused::Planes {
                width: planes.width,
                height: planes.height,
            }
            .into());
        }
        // One frame section around the whole conversion, compile and submission included: the
        // pass records and submits through the device's own handles, which open none (review
        // 2475, R07; ADR 8560).
        self.parts.framed_mut(|SinkParts { gpu, queue, pass }| {
            let pass = match pass {
                Some(pass) => pass,
                empty => empty.insert(
                    video::VideoPass::compile(gpu).map_err(QuorraRasterError::VideoDevice)?,
                ),
            };
            pass.convert_on_device(gpu, queue, planes, conversion)
                .map_err(QuorraRasterError::VideoDevice)
        })
    }

    /// The kept texture read back as an RGBA8 raster: what the oracle comparison reads of the
    /// picture a window draws (ADR 3538). A window never calls it; reading back is the 31.6 ms the
    /// sink exists to avoid.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::VideoDevice`] where nothing was converted, or the device refused.
    pub fn read_back(&self) -> Result<Raster, QuorraRasterError> {
        let (data, width, height) = self.parts.framed(|parts| {
            let pass = parts.pass.as_ref().ok_or_else(|| {
                QuorraRasterError::VideoDevice("no picture has been converted".to_owned())
            })?;
            pass.read_kept(&parts.gpu, &parts.queue)
                .map_err(QuorraRasterError::VideoDevice)
        })?;
        Ok(Raster {
            width,
            height,
            format: RasterFormat::Rgba8,
            data,
        })
    }

    /// The texture the last picture was converted into, where one was.
    #[must_use]
    pub fn texture(&self) -> Option<&raster_gpu::wgpu::Texture> {
        self.parts.pass.as_ref().and_then(video::VideoPass::kept)
    }
}

/// Why a frame could not be produced. Every variant names what refused (the same
/// contract as the other backends: unsupported input is an error, never a skipped
/// command — a silently omitted draw hands the comparison harness a
/// plausible-looking wrong image instead of a failure).
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum QuorraRasterError {
    /// raster's device said no: bringing it up, or a resource upload (named inside).
    ///
    /// **No prefix.** A prefix such as `resource upload refused` is true of three of
    /// `DeviceError`'s seven variants and false of the four that are about *construction*, so a
    /// machine with no adapter for the backend it was given would report two claims and one of
    /// them invented. Every variant already names what happened, so there is nothing for a
    /// prefix to add.
    #[error("{0}")]
    Device(#[from] raster_gpu::DeviceError),
    /// raster refused the frame (budget, limits, a dangling resource id, or a pipeline this
    /// adapter would not build).
    ///
    /// A pipeline refused once is refused again in the same words without a second compile, and
    /// only for the frames that need it (raster's `PipelineStore`, ADR 1929); `quorra`'s window
    /// answers it as it answers every refused frame, by drawing it on the processor and saying so.
    #[error("frame refused: {0}")]
    Render(#[from] raster_gpu::RenderError),
    /// raster's scene boundary refused a value the display list carried.
    #[error("scene refused: {0}")]
    Scene(#[from] raster_scene::SceneError),
    /// The display list references a clip it does not define.
    #[error("display list references unknown clip {0:?}")]
    UnknownClip(ClipId),
    /// A clip chain loops back on itself.
    #[error("clip chain cycles at {0:?}")]
    CyclicClip(ClipId),
    /// The display list references a soft mask it does not define.
    #[error("display list references unknown soft mask {0:?}")]
    UnknownSoftMask(SoftMaskId),
    /// A command or paint this backend cannot draw as asked.
    #[error("this backend cannot draw {0}")]
    Unsupported(String),
    /// A bound every backend holds refused the page before it was drawn.
    ///
    /// Today that is [`pdf_render::BackendError::GroupsTooCostly`] and nothing else, because
    /// this backend states the extent and depth bounds through its own device. It is the
    /// shared variant rather than a raster-specific one so that a host reports one refusal by
    /// one name whichever backend drew.
    #[error("{0}")]
    Target(#[from] pdf_render::BackendError),
    /// The whole raster a tiled target is stitched into could not be allocated (ADR 1472).
    #[error("cannot allocate the {width}x{height} raster a tiled frame is stitched into")]
    Allocation {
        /// The target's width in pixels.
        width: u32,
        /// The target's height in pixels.
        height: u32,
    },
    /// A tile of a target drawn in tiles came back other than its size, or would land outside the
    /// raster it is stitched into: a defect of the tiled path, said rather than left as zeroes in
    /// the picture (ADR 1472, ADR 8561).
    #[error(
        "the {width}x{height} tile at ({left}, {top}) came back as {bytes} bytes or does not lie \
         inside the raster it is stitched into"
    )]
    Stitch {
        /// The tile's left column in the target.
        left: u32,
        /// The tile's top row in the target.
        top: u32,
        /// The tile's width in pixels.
        width: u32,
        /// The tile's height in pixels.
        height: u32,
        /// The bytes the tile came back as.
        bytes: usize,
    },
    /// A video picture's signal or planes have no conversion (ADR 3529).
    #[error("{0}")]
    Video(#[from] pdf_render::video::ConversionRefused),
    /// The device refused a video picture's conversion: its pipeline, its resources or its pass,
    /// named inside.
    #[error("the device's video conversion: {0}")]
    VideoDevice(String),
    /// A window layer asked for past the side the adapter's textures can have, refused before
    /// the device was asked (ADR 4316).
    #[error("the {width}x{height} layer \"{label}\" is past this adapter's {limit}-pixel side")]
    LayerTooLarge {
        /// What the layer was for.
        label: String,
        /// The width asked for, in pixels.
        width: u32,
        /// The height asked for, in pixels.
        height: u32,
        /// The adapter's largest texture side, in pixels.
        limit: u32,
    },
    /// The device refused a window layer's texture within its own limits, named inside.
    #[error("the device refused the layer \"{label}\": {reason}")]
    LayerDevice {
        /// What the layer was for.
        label: String,
        /// What the device's error scope caught.
        reason: String,
    },
}

/// raster's options as *this host* asks for them: [`raster_gpu::Options::default`] with the one
/// field this tree decides rather than accepts.
///
/// **`Options::encode_threads` is a permission, not a preference** — upstream's own word for it
/// (their ADR 0054, `doc/QUORRA_ENCODE_THREADS_ANSWER.md` section 4). Its default is 1, because
/// only a host knows whether it has a pool of its own, a seccomp policy that forbids a thread, or
/// a launch path a pool would land on. So the number is ours to choose, and this is the one place
/// that chooses it: every constructor below and every caller that wants raster's defaults plus
/// this decision spreads `..render_raster::options()` rather than repeating the reasoning.
///
/// **The answer is what the machine says it has**, and it is measured rather than assumed —
/// `examples/encode_threads.rs` is the instrument and ADR 0377 has every row. On the project
/// owner's 58 009-command drawing at its fit view, a cold device per sample and the minimum of
/// five round-robin rounds, raster's `encode` phase falls from 467 ms on one thread to 221 on
/// eight and 151 on twenty-four with the machine quiet; with it deliberately loaded past its own
/// core count the twenty-four-thread column is still the fastest of the six. Upstream reported a
/// round of *theirs* where twenty-four threads read worse than eight at load 25–33 and declined
/// to publish any crossover as a constant, which is exactly why this asks the machine at run time
/// instead of naming a number here: [`std::thread::available_parallelism`] answers the question
/// this machine's cgroup and affinity mask were asked, and a build moved to a smaller machine
/// gets that machine's answer.
///
/// **Nothing here is built at startup.** raster clamps this number when the device is
/// constructed and spawns nothing until a frame's geometry passes its own floor, so the
/// cold-start gate is untouched — checked in ADR 0377 rather than repeated from upstream.
///
/// **One path's edges are bounded by the number the oracle reads** (ADR 6317):
/// [`pdf_render::MOST_PATH_EDGES`] is handed to raster here, so a device this crate makes and the
/// processor rasteriser it is compared with refuse past one figure, each by its own flattening.
#[must_use]
pub fn options() -> raster_gpu::Options {
    raster_gpu::Options {
        encode_threads: std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get),
        max_path_edges: pdf_render::MOST_PATH_EDGES,
        ..raster_gpu::Options::default()
    }
}

/// [`options`] for a device that draws a window, which also compiles the page lane's lazy kinds
/// and the compute lane on raster's warm-up thread after the first frame
/// ([`raster_gpu::Options::warm_page_kinds`], [`raster_gpu::Options::warm_compute_lane`]).
///
/// **A window turns pages, and the first page with an image, a stroked rule or a shading
/// compiled that kind inside its own frame**: 0.49, 1.1 and 1.2 s on Direct3D 12 WARP, a turn
/// to page two or three that lagged where page one did not (ADR 7461). Asked here they compile
/// once page one has been drawn, so the launch path is unchanged and a later turn finds them
/// built, or waits for the one compile still in flight (ADR 7493).
///
/// **A window takes the compute lane on every moved view of a hardware adapter** (ADR 0700's
/// `lane_for`), so its first zoom's first frame compiled the lane's four pipelines inside itself,
/// 1.99 to 6.12 ms of that frame (ADR 2339). Asked here they compile on raster's warm-up thread
/// once the device has completed its first frame, so page one neither waits for them nor shares
/// the machine with their compile (ADR 2354). A corpus device, a gate's oracle device and any
/// other device that never draws a moved view keeps [`options`] and compiles nothing it will not
/// use.
#[must_use]
pub fn window_options() -> raster_gpu::Options {
    raster_gpu::Options {
        warm_compute_lane: true,
        warm_page_kinds: true,
        ..options()
    }
}

/// The raster backend: a persistent device, resource caches keyed by the display
/// list's own `Arc` identities (pinned and evicted by `cache::ResourceCaches`,
/// whose docs carry both the ABA argument for pinning and the eviction policy
/// `QUORRA_FEEDBACK.md` section 2 asked for), and the medium colour to impose.
#[derive(Debug)]
pub struct QuorraRasterizer {
    device: raster_gpu::Device,
    /// What making the device's instance cost; see [`QuorraRasterizer::startup`].
    launch: Option<raster_gpu::LaunchSteps>,
    medium: Medium,
    caches: cache::ResourceCaches,
    /// The window frame [`QuorraRasterizer::rasterize_frame`] last drew, kept for the next one,
    /// inside the device's lifetime section because its retained scene holds device buffers
    /// (ADR 4313).
    slot: raster_gpu::InSection<present::FrameSlot>,
    last: FrameCost,
    /// See [`QuorraRasterizer::last_clip_residue`].
    residue: (u32, u32),
    functions: FunctionPaints,
    /// See [`QuorraRasterizer::last_phases`]; filled rather than replaced, so it allocates once.
    phases: Vec<(&'static str, std::time::Duration)>,
    /// See [`QuorraRasterizer::last_counters`].
    counters: raster_gpu::Counters,
    /// The video conversion's pass, compiled on the first picture (ADR 3529), inside the device's
    /// lifetime section because it holds textures and buffers there (ADR 4313).
    video: raster_gpu::InSection<Option<video::VideoPass>>,
    /// See [`QuorraRasterizer::last_video_cost`].
    video_cost: VideoCost,
}

impl QuorraRasterizer {
    /// A backend on the best adapter raster can find.
    ///
    /// Returns as soon as the device exists; raster compiles its warm pipeline set
    /// on a background thread, so construction does not wait for shaders.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Device`] when no adapter yields a device.
    pub fn new_headless() -> Result<Self, QuorraRasterError> {
        Self::with_options(&options())
    }

    /// A backend pinned to a software adapter (llvmpipe), for CI and comparison
    /// runs that must not depend on hardware.
    ///
    /// # Errors
    ///
    /// As [`QuorraRasterizer::new_headless`].
    pub fn new_headless_software() -> Result<Self, QuorraRasterError> {
        Self::with_options(&raster_gpu::Options {
            adapter: Some("llvmpipe".into()),
            ..options()
        })
    }

    /// A backend with explicit raster options — `RENDER_LIBRARY.md` section 4.5 makes the glyph
    /// cache's sub-pixel quantum the caller's decision to take, and this is where
    /// a caller takes it.
    ///
    /// **Spread [`options`] rather than [`raster_gpu::Options::default`]** unless the point is to
    /// have raster's own defaults: the difference is `encode_threads`, whose default is 1 and
    /// whose value is this host's decision to make once (see [`options`]).
    ///
    /// # Errors
    ///
    /// As [`QuorraRasterizer::new_headless`].
    pub fn with_options(options: &raster_gpu::Options) -> Result<Self, QuorraRasterError> {
        // The instance is this host's to make, so that `WGPU_BACKEND` is honoured on the one
        // path every headless caller takes — see `Present::instance`, which explains why a
        // machine may have exactly one usable backend and why `wgpu` panics rather than saying
        // so. `Device::headless` would make its own over every backend there is.
        let (instance, launch) = QuorraWindowRenderer::instance_timed();
        let device = raster_gpu::Device::headless_on_launch(&instance, options)?;
        Ok(Self {
            slot: device.in_section(present::FrameSlot::default()),
            video: device.in_section(None),
            device,
            launch,
            medium: Medium::PAGE_ONLY,
            caches: cache::ResourceCaches::new(),
            last: FrameCost::default(),
            residue: (0, 0),
            functions: FunctionPaints::default(),
            phases: Vec::new(),
            counters: raster_gpu::Counters::default(),
            video_cost: VideoCost::default(),
        })
    }

    /// A decoded 4:2:0 picture converted to an opaque RGBA8 raster on the device, by the formula
    /// and numbers `pdf_render::video` states and `render_cpu::video::convert_picture` computes as
    /// the oracle (RFC 0015 section 6, ADR 3529).
    ///
    /// The pass is compiled on the first picture, never at bring-up.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Video`] for planes that are not the size's, and
    /// [`QuorraRasterError::VideoDevice`] for what the device refused.
    pub fn convert_picture(
        &mut self,
        planes: &pdf_render::video::Planes<'_>,
        conversion: &pdf_render::video::Conversion,
    ) -> Result<Raster, QuorraRasterError> {
        if !planes.are_consistent() {
            return Err(pdf_render::video::ConversionRefused::Planes {
                width: planes.width,
                height: planes.height,
            }
            .into());
        }
        let (gpu, queue) = self.device.wgpu();
        // As [`VideoSink::convert`]: one frame section around the conversion (ADR 8560).
        let (data, cost) = self.video.framed_mut(|video| {
            let pass = match video {
                Some(pass) => pass,
                empty => empty.insert(
                    video::VideoPass::compile(gpu).map_err(QuorraRasterError::VideoDevice)?,
                ),
            };
            pass.convert(gpu, queue, planes, conversion)
                .map_err(QuorraRasterError::VideoDevice)
        })?;
        self.video_cost = cost;
        Ok(Raster {
            width: planes.width,
            height: planes.height,
            format: RasterFormat::Rgba8,
            data,
        })
    }

    /// A sink that converts pictures into a texture kept on this rasterizer's device, for a test
    /// that compares it with [`Self::convert_picture`] (ADR 3538). It shares the device's
    /// lifetime section, so it may be dropped before the rasterizer or after (ADR 4313).
    #[must_use]
    pub fn video_sink(&self) -> VideoSink {
        VideoSink::new(&self.device)
    }

    /// What the last [`QuorraRasterizer::convert_picture`] cost, on the device and in reading back.
    #[must_use]
    pub fn last_video_cost(&self) -> VideoCost {
        self.video_cost
    }

    /// Sets what the finished page is imposed on: §11.4.7's 𝑊, and what lies outside the page.
    ///
    /// [`Medium::PAGE_ONLY`] by default, as on the other backends — one white for the whole of a
    /// target that is its own page. A window says [`Medium::WINDOW`], which is what
    /// [`QuorraWindowRenderer`] is built with.
    #[must_use]
    pub fn with_medium(mut self, medium: Medium) -> Self {
        self.medium = medium;
        self
    }

    /// Which lane draws coverage from now on, as [`QuorraWindowRenderer::set_coverage`] does it.
    ///
    /// Here as well as on the presenter because the *offscreen* path is where a lane can be
    /// compared against the CPU oracle: `viewer-ui` switches lanes at a magnification
    /// (`GPU_COVERAGE_MAGNIFICATION`), so a headless ladder that never switches is not
    /// measuring what a person sees past 1000%. `examples/zoom_ladder` is the caller.
    ///
    /// [`QuorraWindowRenderer::set_coverage`]: crate::present::QuorraWindowRenderer::set_coverage
    pub fn set_coverage(&mut self, coverage: raster_gpu::Coverage) {
        self.device.set_coverage(coverage);
    }

    /// The adapter raster selected, for reports and golden-file metadata.
    #[must_use]
    pub fn adapter_description(&self) -> &str {
        self.device.description()
    }

    /// What bringing this backend's device up cost, one number per step: the instance and its
    /// adapter check where this host made them (`None` where `WGPU_BACKEND` named the set), then
    /// the device's own steps. The launch gate prints them as the device thread's timeline
    /// (ADR 1569).
    #[must_use]
    pub fn startup(&self) -> (Option<raster_gpu::LaunchSteps>, raster_gpu::StartupTimings) {
        (self.launch, self.device.startup())
    }

    /// A whole *window's* frame — page, raster stand-in and overlays — drawn offscreen.
    ///
    /// [`QuorraWindowRenderer::render`] is the same scene into a texture a host puts on a window,
    /// and this is the only way to look at one without a window. It exists because a defect lived where no instrument
    /// reached: `viewer-ui`'s sidebar stops being drawn above about 2000% magnification on the
    /// graphics device and not on the processor (ADR 0198), and every gate in this tree
    /// rasterises **one** display list — the corpus and the oracle a page, `tests/corpus.rs` a
    /// page at 1×, 2× and 4×. None of them puts chrome over a magnified page, which is exactly
    /// the combination that breaks.
    ///
    /// The medium is the bottom of the scene rather than imposed afterwards, as it is on the
    /// surface path: a window has an opaque background, and this is a window's frame.
    ///
    /// **It reuses its scene exactly as the surface path does** (ADR 0351) — the same
    /// `present::FrameSlot`, the same key — which is what lets a test look at a replayed frame
    /// at all: `Device::render_retained` replays into a `Readback` target as readily as onto a
    /// swapchain, and raster's own survival table says the target is not part of the question.
    /// [`QuorraRasterizer::last_frame`] says which of the two this call was.
    ///
    /// # Errors
    ///
    /// As [`Rasterizer::rasterize`], plus whatever the overlays' own commands refuse.
    ///
    /// [`QuorraWindowRenderer::render`]: crate::present::QuorraWindowRenderer::render
    pub fn rasterize_frame(
        &mut self,
        frame: &PresentFrame<'_>,
    ) -> Result<Raster, QuorraRasterError> {
        let began = std::time::Instant::now();
        self.last = FrameCost::default();
        // This path does not report the residue pair, and a pair left over from an earlier
        // `rasterize` would read as this frame's. Cleared rather than kept.
        self.residue = (0, 0);
        self.counters = raster_gpu::Counters::default();
        let drawn = self.slot.render(
            &mut self.device,
            &mut self.caches,
            Some(self.medium),
            frame,
            raster_gpu::Target::Readback,
            &mut present::Reported {
                cost: &mut self.last,
                functions: &mut self.functions,
                phases: &mut self.phases,
            },
        );
        self.last.total = began.elapsed();
        let drawn = drawn?;
        self.counters = drawn.counters();
        Ok(Raster {
            width: frame.width,
            height: frame.height,
            // Opaque throughout: the medium is the bottom of this scene, so straight and
            // premultiplied alpha are the same bytes and no imposition is owed.
            format: RasterFormat::Rgba8,
            data: drawn.into_raster()?.into_pixels(),
        })
    }

    /// The idle build (ADR 2134) of the frame [`Self::rasterize_frame`] drew last: where its walk
    /// culled a line, the same frame walked again culling none and read back, its encode kept in
    /// the first's place so that the next view takes its lines in runs from the stream on the
    /// device (ADR 2056). `None` where `frame` is not the one drawn last or where nothing would be
    /// gained (`raster_gpu::Device::build_whole`). [`Self::last_frame`] stays the last frame's: the
    /// build is what a host does while nobody waits, and a measurement of the step after it reads
    /// the step.
    ///
    /// # Errors
    ///
    /// Whatever the device refused.
    pub fn build_whole(
        &mut self,
        frame: &PresentFrame<'_>,
    ) -> Result<Option<Raster>, QuorraRasterError> {
        let mut cost = FrameCost::default();
        let drawn = self.slot.build_whole(
            &mut self.device,
            Some(self.medium),
            frame,
            raster_gpu::Target::Readback,
            &mut cost,
        )?;
        let Some(drawn) = drawn else {
            return Ok(None);
        };
        Ok(Some(Raster {
            width: frame.width,
            height: frame.height,
            // Opaque throughout, as `rasterize_frame`'s.
            format: RasterFormat::Rgba8,
            data: drawn.into_raster()?.into_pixels(),
        }))
    }

    /// What the last [`Self::rasterize_frame`] cost, stage by stage — including whether it
    /// encoded its scene or replayed one, which is the observable this whole path is tested by.
    #[must_use]
    pub fn last_frame(&self) -> FrameCost {
        self.last
    }

    /// raster's own counters of the frame [`Self::rasterize_frame`] last drew — which lane drew
    /// each mark (`lanes`) and which stream each uploaded byte went to (`uploads`), the
    /// denominators a zoom step's `encode` and `transfer` are read against (ADR 1992). Zero after a
    /// refused frame, and not filled by [`Rasterizer::rasterize`], whose separations draw several.
    #[must_use]
    pub fn last_counters(&self) -> raster_gpu::Counters {
        self.counters
    }

    /// What the device's compute-lane segment arena holds now — live segments, the holes released
    /// outlines left, and the buffer — which a session of zoom steps is read by (ADR 2037).
    #[must_use]
    pub fn segment_arena_bytes(&self) -> raster_gpu::ArenaBytes {
        self.device.segment_arena_bytes()
    }

    /// The named spans raster measured inside the last frame — see
    /// [`QuorraWindowRenderer::last_phases`], which documents what is in the list and what is not.
    ///
    /// [`QuorraWindowRenderer::last_phases`]: crate::QuorraWindowRenderer::last_phases
    #[must_use]
    pub fn last_phases(&self) -> &[(&'static str, std::time::Duration)] {
        &self.phases
    }

    /// What the scene last built did with §8.7.4.5.2's type 1 shadings: how many the device
    /// evaluated, and the ground on which it declined each of the rest (ADR 0376).
    #[must_use]
    pub fn last_function_paints(&self) -> &FunctionPaints {
        &self.functions
    }

    /// How the last [`Rasterizer::rasterize`] paid for §8.5.4's clip chains that are not all
    /// rectangles: `(regions, tiles)` — chains rasterised once over their own region, and
    /// rasterisations charged to a single command's tile because a region would have cost more
    /// than the tiles it replaced (raster's ADR 0049).
    ///
    /// **Deliberately not a [`FrameCost`] field**, which is the argument
    /// `doc/QUORRA_FEEDBACK.md` section 25.3 made to the raster team and this keeps: the pair answers a question about a *corpus*
    /// — how much of it is in the expensive shape — and a number printed on every frame of a
    /// window to answer that is the wrong instrument in the wrong place. It is here because a
    /// census is the right one, and a census needs a way to ask.
    ///
    /// A four-component page renders twice ([`Rasterizer::rasterize`] draws the ink pass against
    /// the same device), and what is reported is the **last** of those renders. A target past the
    /// adapter's side is drawn in tiles, and its pair is the sum over every tile.
    #[must_use]
    pub fn last_clip_residue(&self) -> (u32, u32) {
        self.residue
    }
}

impl Rasterizer for QuorraRasterizer {
    type Error = QuorraRasterError;

    fn name(&self) -> &'static str {
        "raster"
    }

    fn rasterize(&mut self, list: &DisplayList, target: TargetSpec) -> Result<Raster, Self::Error> {
        let began = std::time::Instant::now();
        // §14.11.2.1's clip, which belongs to the page rather than to the medium — so it is
        // asked for even where the caller wants the page's own alpha back.
        let crop = pdf_render::crop_area(list, target);
        // Where the page owes no pass over its components, the crop and the medium are the
        // device's, in the read-back's own pass, and the bytes come back opaque (ADR 2150).
        let onto = if finish::converts(list) {
            None
        } else {
            self.backdrop_on_the_device(target, crop)
        };

        // The cost is a local the call fills as it goes, so that a refused frame still reports
        // what it did before refusing — the same bargain [`present::FrameSlot::render`] keeps
        // with its caller, and the reason `self.last` is assigned before the `?` rather than
        // after it.
        let mut cost = FrameCost::default();
        let drawn = match onto {
            Some(backdrop) => self.render_whole(list, target, &mut cost, Some(backdrop)),
            None => self.render(list, target, &mut cost),
        };
        self.last = cost;
        let mut data = drawn?;

        // The passes the clauses put after compositing, in `finish`'s order — the same sequence
        // the window's present runs for a page that needs it (ADR 3701), and the same passes the
        // CPU oracle runs over its own read-back (trap 2). A plane of ink is the page's cost; the
        // shapes §11.7.5.2 draws to choose each pixel's transfer function are not, so the frame's
        // counters are kept across them.
        let medium = self.medium;
        finish::finish(
            list,
            target,
            medium,
            &mut data,
            onto.is_some(),
            |plane, kind| {
                let mut plane_cost = FrameCost::default();
                let residue = self.residue;
                let drawn = self.render(plane, target, &mut plane_cost);
                match kind {
                    finish::Plane::Ink => self.last.add(plane_cost),
                    finish::Plane::Shapes => self.residue = residue,
                }
                drawn
            },
        )?;

        self.last.total = began.elapsed();
        Ok(Raster {
            width: target.width,
            height: target.height,
            format: RasterFormat::Rgba8,
            data,
        })
    }
}

impl QuorraRasterizer {
    /// The backdrop the device puts under a read-back page in place of the processor's three
    /// passes over it — premultiply, §14.11.2.1's crop and §11.4.7's medium, demultiply — or
    /// `None` where those passes stay here (ADR 2150).
    ///
    /// **The same bytes either way**, and that is the condition rather than a hope: the device's
    /// pass is the integer arithmetic of the three, and `onto.wgsl` states why each step agrees.
    /// It is offered only where that arithmetic has nothing after it to disagree with —
    ///
    /// - one colour under the whole target ([`Medium::is_uniform`]), which is
    ///   [`pdf_render::impose_within`]'s own shortcut to [`pdf_render::impose_on_medium`], and
    ///   an opaque one, whose result is opaque so that the demultiply after it is the identity;
    /// - a target the device draws in one frame, since a tile's crop and medium would be
    ///   stated against the tile rather than the target, and whose copy the device can bind
    ///   ([`raster_gpu::Device::backdrop_fits`]).
    ///
    /// A transparent or translucent medium, a window's two colours and a page whose group
    /// composites in its own components take the passes below on the processor, as they did.
    fn backdrop_on_the_device(
        &self,
        target: TargetSpec,
        crop: Option<pdf_render::Rect>,
    ) -> Option<raster_gpu::Backdrop> {
        let [red, green, blue, alpha] = pdf_render::medium_bytes(self.medium.page);
        if !self.medium.is_uniform() || alpha != u8::MAX {
            return None;
        }
        let limit = self.device.limits().max_target_size;
        if target.width > limit
            || target.height > limit
            || !self.device.backdrop_fits(target.width, target.height)
        {
            return None;
        }
        Some(raster_gpu::Backdrop {
            colour: [red, green, blue],
            keep: crop.map(|area| pdf_render::crop_pixels(target.width, target.height, area)),
        })
    }

    /// One display list through the device, as straight-alpha RGBA8 with no medium under it —
    /// in one frame, or in tiles where the target is wider or taller than the adapter renders
    /// ([`tiles`], ADR 1472).
    ///
    /// # Errors
    ///
    /// As [`Rasterizer::rasterize`], and [`QuorraRasterError::Allocation`] where the target's
    /// whole raster cannot be held to stitch the tiles into.
    fn render(
        &mut self,
        list: &DisplayList,
        target: TargetSpec,
        cost: &mut FrameCost,
    ) -> Result<Vec<u8>, QuorraRasterError> {
        self.before_a_frame()?;
        let drawn = finish::draw(&mut self.drawing(), list, target, cost);
        self.after_a_frame(drawn)
    }

    /// One display list through the device in **one** frame, as straight-alpha RGBA8 with no
    /// medium under it — or, given a `backdrop`, as the opaque bytes of the page on it
    /// ([`Self::backdrop_on_the_device`]) — through [`finish::draw_once`], the frame the window's
    /// present draws a page that needs finishing through as well (ADR 3701).
    ///
    /// # Errors
    ///
    /// As [`Rasterizer::rasterize`].
    fn render_whole(
        &mut self,
        list: &DisplayList,
        target: TargetSpec,
        cost: &mut FrameCost,
        backdrop: Option<raster_gpu::Backdrop>,
    ) -> Result<Vec<u8>, QuorraRasterError> {
        self.before_a_frame()?;
        let drawn = finish::draw_once(&mut self.drawing(), list, target, cost, backdrop);
        self.after_a_frame(drawn)
    }

    /// What a single-list frame asks first. It evicts, so an entry the retained window frame's
    /// scene still names could go and leave that scene holding released ids: discarding the
    /// scene first is three lines against a class of reasoning about an instance used both ways.
    /// And a refused frame has no counters, so the previous page's residue pair is not this one's.
    fn before_a_frame(&mut self) -> Result<(), QuorraRasterError> {
        self.slot.discard(&mut self.device)?;
        self.residue = (0, 0);
        Ok(())
    }

    /// A single-list frame's pixels, its residue pair kept for [`Self::last_clip_residue`].
    fn after_a_frame(
        &mut self,
        drawn: Result<(Vec<u8>, (u32, u32)), QuorraRasterError>,
    ) -> Result<Vec<u8>, QuorraRasterError> {
        let (data, residue) = drawn?;
        self.residue = residue;
        Ok(data)
    }

    /// The parts of this backend a single-list frame is drawn through.
    fn drawing(&mut self) -> finish::Drawing<'_> {
        finish::Drawing {
            device: &mut self.device,
            caches: &mut self.caches,
            functions: &mut self.functions,
            phases: &mut self.phases,
        }
    }
}

/// Converts straight-alpha RGBA to premultiplied, in place ([`demultiply`]'s
/// inverse; the same rounding as the other backends).
pub(crate) fn premultiply(data: &mut [u8]) {
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha == u8::MAX {
            continue;
        }
        for channel in &mut pixel[..3] {
            // u8 × u8 peaks at 65 025, inside u16; the quotient is at most 255.
            let scaled = u16::from(*channel)
                .saturating_mul(u16::from(alpha))
                .saturating_add(127);
            *channel = u8::try_from(scaled / 255).unwrap_or(u8::MAX);
        }
    }
}

/// Converts premultiplied RGBA to straight alpha, in place.
///
/// §11.3.3's result colour is unassociated with alpha. The eight-bit boundary uses nearest
/// rounding, as raster's readback does (ADR 2183), so cropping cannot change surviving colours.
pub(crate) fn demultiply(data: &mut [u8]) {
    for pixel in data.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        if alpha == 0 || alpha == u8::MAX {
            continue;
        }
        for channel in &mut pixel[..3] {
            let scaled = u16::from(*channel)
                .saturating_mul(255)
                .saturating_add(u16::from(alpha) / 2);
            let value = scaled
                .checked_div(u16::from(alpha))
                .unwrap_or(u16::from(u8::MAX));
            *channel = u8::try_from(value).unwrap_or(u8::MAX);
        }
    }
}
