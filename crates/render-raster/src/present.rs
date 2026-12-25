//! Tier 3: the window's frame drawn into textures the host owns, no readback.
//!
//! This is the tier `RENDER_LIBRARY.md` section 6.1 measurements pointed at from the start: the
//! readback that dominates a `rasterize` call simply does not exist here — raster
//! renders the scene into a texture, and the pixels never cross back to the CPU.
//! Each list is drawn at its own placement (which is why the adapter bakes placements
//! into commands rather than into the viewport): the page under its target transform, or a
//! CPU-rendered raster standing in for it, and the window-pixel overlay lists —
//! selection, sidebar, modal.
//!
//! # Two textures rather than one, and why the split is here
//!
//! [`QuorraWindowRenderer::render`] draws a window's frame into **two** host textures: the page
//! with the medium under it, and the chrome on transparency. A host that put both in one raster
//! could only ever move both together, and moving the page is exactly what a host does while the
//! next frame is still being drawn — so the seam is a texture boundary rather than a compositing
//! rule somebody has to remember. What is done with the two afterwards is entirely the host's;
//! this crate hands back rasters and knows nothing about where they go.
//!
//! **Nothing here presents.** Since raster's ADR 0056 the surface leaves the device with
//! [`raster_gpu::Presenter`], and [`QuorraWindowRenderer::detach_presenter`] is the whole of what
//! this crate has to say about it: the presenter is `Send`, the host moves it to whichever thread
//! owns its window, and the device stays here drawing pages. Before that split this type owned
//! the surface and one call did both, which meant a frame of a heavy page held the only path to
//! the screen for as long as it took.

use std::sync::Arc;

use pdf_render::{Color, DisplayList, Medium, Raster, Selection, TargetSpec, Transform};
use raster_scene::ResourceId;

use crate::QuorraRasterError;
use crate::scene::{Encoder, FunctionPaints};

/// One frame of the window, everything included.
#[derive(Debug, Clone, Copy)]
pub struct PresentFrame<'a> {
    /// The surface size in device pixels.
    pub width: u32,
    /// See [`PresentFrame::width`].
    pub height: u32,
    /// The pages on the screen and where each goes — empty when a raster stands in for them.
    ///
    /// **A list since ISO 32000-2 Table 29's `/PageLayout` reached a tier-2 host** (ADR 0442).
    /// `OneColumn` puts several pages in one window and each carries its own [`TargetSpec`], so
    /// the frame is a sequence of placed lists exactly as [`Self::overlays`] already was; they
    /// are drawn in the order given. One entry is `SinglePage`, which is Table 29's own default.
    ///
    /// **How the pages compose is not decided here and could not be**: each list's placement is
    /// stated by its own `TargetSpec`, so a backend executes an arrangement rather than choosing
    /// one — which is what keeps `doc/traps/pixels-and-rasterisers.md` trap 2 satisfied with two
    /// backends drawing the same frame.
    ///
    /// **The `Arc` is the identity a frame is reused by, and it is why these are not plain
    /// references** (ADR 0351). `FrameSlot` keeps the pages' scene across frames and decides
    /// whether to rebuild it by the address of these samples, so it must be able to *pin* those
    /// addresses — the same ABA argument `crate::cache` makes for every other key in this
    /// crate. A borrowed `&DisplayList` could be dropped between two frames and the allocator
    /// could hand the same address to the next page, which is a stale page drawn with no
    /// report; holding the `Arc` makes the address unique for as long as the slot keeps it.
    pub pages: &'a [(&'a Arc<DisplayList>, TargetSpec)],
    /// A pre-rendered page, drawn 1:1 from the window's top-left corner: the CPU
    /// fallback path, which must stay presentable even when the page itself is
    /// something the device refused.
    pub raster: Option<&'a Raster>,
    /// Window-pixel display lists drawn over the page, in order (selection
    /// highlights, sidebar, modal card — chrome crosses as geometry, not pixels).
    pub overlays: &'a [&'a DisplayList],
}

/// The two textures one window frame is drawn into.
///
/// **Both are the host's**, created with [`QuorraWindowRenderer::layer_texture`] so that they
/// carry the two usages a texture needs to be rendered into *and* sampled afterwards — raster's
/// `LayerProblem::NotSampleable` is the refusal a texture that has only ever been a render target
/// earns, and it is a trap worth naming here rather than at the point it fires.
#[derive(Debug, Clone, Copy)]
pub struct WindowTextures<'a> {
    /// The page, with the window's medium under it: opaque everywhere, so a host may move it
    /// about without a hole appearing in the middle of it.
    pub page: &'a raster_gpu::wgpu::Texture,
    /// The chrome, on transparency, in window pixels — so that it composites over the page
    /// wherever the host puts that page, and shows the page through everywhere it draws nothing.
    pub chrome: &'a raster_gpu::wgpu::Texture,
}

/// What one frame of [`QuorraWindowRenderer::render`] spent, part by part.
///
/// **The question this exists to answer is "which of the stages was the slow one".** A host's
/// own timer around `present` gives one number over four different things — translating display
/// lists into a scene, handing resources to the device, encoding and submitting, and the device's
/// own execution — so a frame that is slow because it re-uploads a 30 MB image every time and one
/// that is slow because the page has four thousand commands look identical. ADR 0227 is the
/// argument; this is the split.
///
/// **Gathered on every frame, whether anything asks for it or not.** That is a deliberate cost:
/// three `Instant::now()` calls, two `u32` additions and a copy of this struct, tens of
/// nanoseconds against a frame measured in milliseconds. The alternative — a flag threaded down
/// from the host — would mean the instrument's presence changes the program being measured, which
/// is what ADR 0227 forbids outright.
///
/// **No boundary here is fabricated, and that is worth stating because it easily could have
/// been.** [`raster_gpu::Device::render`] measures its own three phases and already blocks on the
/// device — `poll` with an indefinite wait — before it returns, so [`Self::execute`] is a number
/// this crate *reports* rather than a wait it introduced. [`Self::execute_measured`] says whether
/// the adapter's timestamp queries produced it or a host-side wall clock stood in, because
/// raster's own rule is that a wall clock is context and a timestamp query is evidence.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameCost {
    /// The whole call, which is what a host's own timer would have seen alone.
    pub total: std::time::Duration,
    /// Translating this frame's display lists into a [`raster_scene::Scene`] — the walk in
    /// `build`, including every resource this crate uploaded on the way through.
    pub scene: std::time::Duration,
    /// Inside `scene`: the part of it spent *inside* raster's own `upload_*` calls.
    ///
    /// **The phase `doc/todo/45` §5 said nothing could see into**, and the launch path is where
    /// it matters: a first frame builds every outline the page states, so on the project owner's
    /// own drawing `scene` is a fifth of the whole launch while a *second* frame of the same page
    /// spends almost nothing there. One number could not say whether that fifth is this crate's
    /// walk of the display list or the boundary it hands each resource across, and the two have
    /// different owners. ADR 0423; `crate::cache::ResourceCaches::handed` is where it accumulates
    /// and what it costs to take.
    ///
    /// Zero on a frame that reused its scene, exactly as [`Self::scene`] is.
    pub handover: std::time::Duration,
    /// [`Self::handover`]'s denominator: path segments handed over in this frame's outlines.
    ///
    /// A count beside a duration is read as that duration's denominator whether or not it is one
    /// (ADR 0387), so the one that *is* one is here rather than left to be inferred from
    /// [`Self::uploads`] — an outline's upload costs by the segment, and a page of glyphs and a
    /// draughtsman's line work differ by two orders of magnitude in segments per resource.
    pub outline_segments: u64,
    /// [`raster_gpu::Device::render`] end to end: the three below, plus acquiring the swapchain
    /// texture, presenting it and reading the instrumentation back.
    pub device: std::time::Duration,
    /// Inside `device`: turning the scene into device commands.
    pub encode: std::time::Duration,
    /// Inside `device`: preparing and scheduling this frame's CPU→GPU transfers.
    pub upload: std::time::Duration,
    /// Inside `device`: the drawing passes themselves.
    pub execute: std::time::Duration,
    /// Inside `device`: copying the finished frame back off the device, mapping it, and
    /// converting premultiplied alpha to straight.
    ///
    /// **Zero for every frame that goes to a window**, and still owed a field of its own. A
    /// window frame is drawn into a
    /// texture and never read, so [`QuorraWindowRenderer::render`] reports zero here and nothing
    /// about the viewer's own trace changes. What *does* read back is
    /// [`crate::QuorraRasterizer::rasterize_frame`] — every corpus and oracle page, and the
    /// zoom-step instrument — and there the copy of a multi-megabyte frame was landing in the
    /// remainder a caller computes by subtracting the other three. A phase raster measures and a
    /// host drops is a phase a host will attribute to something else (ADR 0387).
    pub readback: std::time::Duration,
    /// Whether [`Self::execute`] came from the adapter's timestamp queries rather than from a
    /// wall clock over the submit-and-wait.
    pub execute_measured: bool,
    /// Whether this frame's device commands were encoded by it or replayed from an earlier
    /// frame of the same scene — `None` when the frame never reached the device.
    ///
    /// **An observable rather than an inference from a small [`Self::encode`]** (raster's ADR
    /// 0048). A frame loop that expects to reuse its scene and does not is the failure mode
    /// `FrameSlot` can have, and "encode was small" is not a state a test or a gate can
    /// assert on. `None` rather than a third variant because a refusal that never reached
    /// [`raster_gpu::Device::render_retained`] has no encode source to report, which is the
    /// same answer [`Self::device`]'s zero gives.
    pub encode_source: Option<raster_gpu::EncodeSource>,
    /// Whether this frame drew the scene an earlier frame built rather than building its own.
    ///
    /// The scene's half of what [`Self::encode_source`] says of the encode, and the observable a
    /// test of a scene kept across views asserts on (ADR 0702, ADR 1877): a frame at a new view
    /// re-encodes whatever happened to its scene, so the encode source cannot say whether the scene
    /// survived, and a small [`Self::scene`] is an inference rather than a state.
    pub scene_kept: bool,
    /// Heap bytes the retained encode holds, or zero when none is retained.
    ///
    /// The price of the reuse above, reported every frame because it is the number a host
    /// budgets a retained page against and nothing else in this tree can compute it: a page of
    /// dense text retains about a third of a megabyte, and a page placing a quarter of a
    /// gigabyte of coverage tiles at 4× retains that.
    pub retained_bytes: u64,
    /// Releasing the previous scene's transient resources and evicting settled cache entries.
    ///
    /// Zero on a frame that reused its scene, and that is the whole of what moved in ADR 0351:
    /// both are the *rebuild's* work, because the scene being replaced named those resources
    /// until it was replaced.
    pub settle: std::time::Duration,
    /// Resources this frame handed the device: cache misses plus its own transients.
    ///
    /// A count rather than a duration, and the reason is in `crate::cache`: the caches are
    /// keyed by `Arc` identity, so a display list rebuilt from scratch every frame re-uploads
    /// everything, and a number that stays high on a page that has not changed is what says so.
    pub uploads: u32,
    /// Scene commands the device encoded, as raster counted them.
    pub commands: u32,
    /// Of those, how many reached no pixel of the target and were dropped before any geometry
    /// was built (raster's ADR 0015) — the share of a frame the window did not need.
    pub commands_culled: u32,
    /// Bytes raster scheduled for transfer to the device this frame.
    pub bytes_uploaded: u64,
    /// [`Self::bytes_uploaded`] divided by the stream each byte crossed in — the line lane's
    /// instances, the coverage sheet, the glyph atlas's rows, the compute lane's records and the
    /// rest (raster's [`raster_gpu::UploadSplit`], ADR 1992), so a window's trace can say
    /// what a frame sent rather than only how much. The shares sum to [`Self::bytes_uploaded`].
    ///
    /// **Carried by value, and a host passes the cost by reference where clippy's by-value bound
    /// asks** (ADR 2009): the share is eighty bytes, and `Copy` is what lets a host keep
    /// the last frame's cost beside its next without an allocation.
    pub streams: raster_gpu::UploadSplit,
    /// Whether the device repacked its glyph atlas after this frame, throwing every tile's
    /// placement away.
    ///
    /// **The one event outside this crate that can make [`Self::encode_source`] read `Encoded`
    /// on a frame `FrameSlot` meant to replay** (raster's ADR 0050). ADR 0351 enumerated every
    /// input on *this* side of the boundary and gave each its own test, and left the device's own
    /// invalidation unobservable: a window whose retained encode dies every frame looked exactly
    /// like a key that keeps missing. It is not a rate and not a duration — a page that changes
    /// settles after at most one repack, so `true` frame after frame is the pathology and one
    /// `true` is the ordinary cost of a page turn.
    pub atlas_repacked: bool,
    /// Atlas bytes this frame's distinct glyph tiles asked for, cache hits included.
    ///
    /// The number [`Self::atlas_repacked`] is only actionable against, which is why it is here
    /// and its three companions are not: it is what holding *all* of this page's tiles would
    /// cost, so it is what says whether a repeated repack means the atlas is holding another
    /// page's tiles or that this page has never fitted the budget the device was built with.
    pub atlas_working_set_bytes: u64,
}

/// Everything about a frame that decides its scene, apart from the chrome.
///
/// Two frames with equal keys **and** equal overlays ([`Retained::draws`]) were built from the
/// same inputs, so the scene one of them produced is the scene the other would.
///
/// The floating-point fields compare by `PartialEq` rather than by bits, unlike the key raster
/// keeps one layer down, and the difference costs nothing here: a `NaN` compares unequal and so
/// rebuilds, which is the safe direction, and `-0.0 == 0.0` is the one case where equality is
/// wider than identity — a placement that changed sign of zero draws the page in the same
/// pixels, because every coordinate it produces differs only in the sign of a zero.
#[derive(Debug, PartialEq)]
struct SceneKey {
    width: u32,
    height: u32,
    /// The medium under everything, or `None` for a scene drawn straight onto transparency.
    ///
    /// **`None` is the chrome's**, and it is part of the key rather than a fixed property of a
    /// slot because it decides the bottom of the scene: a frame drawn over a medium and the same
    /// frame drawn over nothing are two pictures, and a key that could not tell them apart would
    /// let one replay for the other.
    ///
    /// **Both of its colours are in the key**, because both reach the pixels: §11.4.7's 𝑊 under
    /// each page and the surround outside every page are two rectangles of the scene, so a frame
    /// that changed either is a frame that has to be built again.
    medium: Option<Medium>,
    /// Where each page of the arrangement was placed, in the order they are drawn.
    ///
    /// *Which* pages these are is not here: identity lives in [`Retained::pages`], which are the
    /// `Arc`s that make the addresses mean something, and [`Retained::draws`] asks them. One
    /// representation of one fact, rather than an address here and the pin that keeps it unique
    /// somewhere else. The **count** is part of the key by construction, which is what makes a
    /// scroll that puts a further page on the screen rebuild rather than replay.
    pages: Vec<TargetSpec>,
    /// Which CPU raster stood in for the page, by a serial rather than by identity.
    ///
    /// **A raster frame never reuses a scene, and the serial is how that is stated rather than
    /// remembered.** [`PresentFrame::raster`] is bytes the processor produced for *this* frame
    /// and handed over by reference: there is no allocation this slot can pin and no identity
    /// to key on, so a key that recorded only "a raster was here" would let the next raster's
    /// frame replay the previous one's pixels. What that costs is one upload and one encode per
    /// fallback frame, against a full CPU rasterisation of the page on the same frame — which
    /// is what the fallback path is, and what `doc/todo/45` would have to cache first for this
    /// to be worth an identity.
    raster: Option<u64>,
}

/// One frame's scene, kept for the frames that ask for it again.
#[derive(Debug)]
struct Retained {
    key: SceneKey,
    /// Whether this scene was built in page space (ADR 0702): geometry without the
    /// placement, the viewport carrying it at render.
    page_space: bool,
    /// Whether the build read no view (ADR 0702): a page-space scene that did not is
    /// true at every viewport, and [`Retained::draws`] then ignores the placement and
    /// the frame's extent — the scene survives every zoom, scroll and resize.
    view_free: bool,
    /// The questions the scene answered at its view, by the page each is on — the round dots it
    /// drew as lines, the marks §8.5.3.2's splits stated and the dashed strokes §10.7.5's fit
    /// declined: a view-free scene is kept at another view only where that view answers every one
    /// the same (ADRs 1877, 2884, 2902).
    marks: Vec<(usize, crate::stroke::KeptMark)>,
    /// The pages this scene was built from — **the identities, and the pins that make them ones**.
    ///
    /// Their addresses are what [`Self::draws`] compares, and holding the `Arc`s is what stops the
    /// allocator handing one of those addresses to the next page ([`crate::cache`]'s argument, and
    /// [`PresentFrame::pages`]'s). The outlines the lists carry stay reachable for the same
    /// reason [`Self::overlays`] gives. It costs the arrangement's display lists held past the
    /// page turn that replaced them — the posture the host's own `presentation.rs` already has,
    /// for the transition that may want to draw from one.
    pages: Vec<Arc<DisplayList>>,
    /// The chrome this scene was built from, by value.
    ///
    /// Held rather than keyed by address for two reasons, and the second is the one that makes
    /// the whole scheme work. The chrome is rebuilt from the host's own state on every frame
    /// (`Overlays::of`), so its allocations are this frame's and an address would either miss
    /// every time or match a different list that landed on the same one. And holding it keeps
    /// the outlines it uploaded *reachable*: [`crate::cache`] releases an entry whose pin is the
    /// only reference left to that allocation, so overlays dropped after their frame would take
    /// their cache entries with them, bump raster's resource generation, and cost every frame an
    /// encode — the reuse defeating itself through the cache it shares with the page.
    overlays: Vec<DisplayList>,
    scene: raster_gpu::RetainedScene,
    /// This scene's own per-frame resources: split clips, dashed strokes, soft masks, images.
    ///
    /// **Released when the scene is replaced, not after the frame that built them.** The
    /// retained scene names these ids until something else takes its place, so releasing them
    /// at the end of their frame would leave the handle holding a scene whose resources are
    /// gone — and the next re-encode of it would be refused by name rather than drawn.
    transient: Vec<ResourceId>,
    /// Whether the terminal has been told that the device keeps this scene's instance streams
    /// per frame rather than resident (raster's `RetainedScene::residency_refused`, ADR 2030):
    /// once a scene, so that a zoom whose every step is a new encode says it once and not per
    /// notch.
    residency_said: bool,
}

impl Retained {
    /// Draws the scene for `frame` and leaves the encode it holds, if any, alone.
    fn draw_once(
        &self,
        device: &mut raster_gpu::Device,
        frame: &PresentFrame<'_>,
        into: raster_gpu::Target<'_>,
        reported: &mut Reported<'_>,
    ) -> Result<(), QuorraRasterError> {
        let submitted = std::time::Instant::now();
        let viewport = viewport_of(self.page_space, frame);
        let drawn = device.render(self.scene.scene(), &viewport, into);
        reported.cost.device = submitted.elapsed();
        reported.cost.read(&drawn?, reported.phases);
        Ok(())
    }

    /// Whether this is the scene `frame` asks for.
    ///
    /// Three questions, in the order that rejects soonest: [`SceneKey`]'s derived comparison, the
    /// pages by identity ([`Self::pages`]), the chrome by value ([`Self::overlays`]).
    ///
    /// The pages need no length check of their own: [`SceneKey::pages`] holds one placement per
    /// page, so a key that compared equal has already said the two frames show as many.
    fn draws(&self, frame: &PresentFrame<'_>, key: &SceneKey) -> bool {
        let keyed = self.key == *key
            || (self.view_free
                // ADR 0702: a view-free page-space scene is true at every placement and
                // every window size, so only what reaches its pixels is compared — the
                // medium, the absence of a raster, and the page count (the identities
                // below carry which page) …
                && self.key.medium == key.medium
                && self.key.raster.is_none()
                && key.raster.is_none()
                && self.key.pages.len() == key.pages.len()
                // … and every question it answered at its view is answered the same at this one:
                // its dots drawn as lines (ADR 1877), its split marks as stated (ADR 2884), its
                // dashed strokes under `/SA` unfitted (ADR 2902).
                && self.marks.iter().all(|(page, mark)| {
                    frame
                        .pages
                        .get(*page)
                        .is_some_and(|(_, target)| mark.holds_at(target.transform))
                }));
        keyed
            && self
                .pages
                .iter()
                .zip(frame.pages)
                .all(|(kept, (asked, _))| identity(kept) == identity(asked))
            && self.overlays.len() == frame.overlays.len()
            && self
                .overlays
                .iter()
                .zip(frame.overlays)
                .all(|(kept, asked)| kept == *asked)
    }
}

/// How long a scene built by [`FrameSlot::scene_for`] is wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Life {
    /// Held for the frames after it, which may be at other views.
    Retained,
    /// Drawn once and let go, so nothing outside its own frame is worth building.
    Once,
}

/// Whether a scene built for `frame` may leave out the marks outside the window (ADR 1841),
/// given the scene it replaces.
///
/// A culled scene holds only what this view shows, so it is a scene of this view: where the build
/// would otherwise read no view, culling would cost every later scroll and zoom a rebuild the
/// view-free scene does not need. So a page-space build culls only where the scene it replaces was
/// of the same pages and read the view — the owner's witness, whose lines are this view's (ADR
/// 1835) — and a baked scene, which is of its view already, always does.
fn culls(previous: Option<&Retained>, frame: &PresentFrame<'_>, page_space: bool) -> bool {
    !page_space
        || previous.is_some_and(|previous| {
            !previous.view_free
                && previous.pages.len() == frame.pages.len()
                && previous
                    .pages
                    .iter()
                    .zip(frame.pages)
                    .all(|(kept, (asked, _))| identity(kept) == identity(asked))
        })
}

/// Releases a scene's transient resources, keeping the first refusal: every id is still asked, so
/// one the device refuses leaves none of the others held.
fn release_all(
    device: &mut raster_gpu::Device,
    ids: Vec<ResourceId>,
    first_error: &mut Option<raster_gpu::DeviceError>,
) {
    for id in ids {
        if let Err(error) = device.release(id) {
            first_error.get_or_insert(error);
        }
    }
}

/// A display list's address, which is a page's identity for exactly as long as something pins it.
///
/// The same construction, and the same one-line justification, as `cache::key`.
fn identity(list: &Arc<DisplayList>) -> usize {
    Arc::as_ptr(list) as usize
}

/// The frame's scene, built when it has to be and reused when it does not (ADR 0351).
///
/// **What this exists to stop paying for.** raster's `encode` walks the scene's commands,
/// rasterises their coverage and lays out their instances on every `Device::render` call, and on
/// the project owner's own document that is a median 233.8 ms of a 393.1 ms frame for an answer
/// that cannot differ — 28 frames of one page at one view, the display list unchanged after the
/// first (`doc/todo/44` §3). `raster_gpu::RetainedScene` replays that encode when nothing an
/// encode reads has moved, and this is the half of the bargain that lives here: the scene it
/// holds must stop being rebuilt, because a handle handed a freshly built scene has nothing to
/// replay.
///
/// **A rebuild is the only frame that translates, uploads, releases or evicts.** That is not
/// tidiness; each of the other three would defeat the reuse or break it:
///
/// - `Device::release` bumps a generation raster keys every retained encode on, so a frame that
///   released its transients would invalidate the encode it had just stored — and the re-encode
///   after it would name resources that no longer exist. [`Retained::transient`] is where they
///   wait instead.
/// - The caches' own eviction is keyed on a frame clock, and an entry this frame did not *look
///   up* is evictable. A reused frame looks nothing up, so advancing that clock on one would
///   make the live page's outlines evictable — and evicting them would leave the retained scene
///   naming released ids. So the clock counts *scenes* rather than frames: it advances on a
///   rebuild and on nothing else, which is exactly what it meant when every frame was one.
/// - A rebuild on every frame is the same thing as not adopting any of this, which is what
///   [`FrameCost::encode_source`] is in the trace to say out loud.
#[derive(Debug, Default)]
pub(crate) struct FrameSlot {
    held: Option<Retained>,
    /// How many frames have carried a CPU raster: see [`SceneKey::raster`].
    rasters: u64,
}

impl FrameSlot {
    /// Draws one frame into `into`, building its scene only if the last one will not do.
    ///
    /// Fills the parts of `cost` that are this call's; the caller owns [`FrameCost::total`],
    /// which is its own timer.
    ///
    /// # Errors
    ///
    /// Whatever the translation, the eviction or the device refused. As everywhere else in this
    /// crate, the frame's own error outranks a release problem.
    pub(crate) fn render(
        &mut self,
        device: &mut raster_gpu::Device,
        caches: &mut crate::cache::ResourceCaches,
        medium: Option<Medium>,
        frame: &PresentFrame<'_>,
        into: raster_gpu::Target<'_>,
        reported: &mut Reported<'_>,
    ) -> Result<raster_gpu::Frame, QuorraRasterError> {
        let Reported {
            cost,
            functions,
            phases,
        } = reported;
        let mut release_error: Option<raster_gpu::DeviceError> = None;
        let (held, rebuilt) = Self::scene_for(
            &mut self.held,
            &mut self.rasters,
            (device, caches),
            (medium, Life::Retained),
            frame,
            (&mut **cost, &mut **functions),
            &mut release_error,
        )?;
        cost.scene_kept = !rebuilt;

        let submitted = std::time::Instant::now();
        let viewport = viewport_of(held.page_space, frame);
        let rendered = device.render_retained(&mut held.scene, &viewport, into);
        cost.device = submitted.elapsed();
        cost.retained_bytes = held.scene.retained_bytes();
        if !held.residency_said
            && let Some(refused) = held.scene.residency_refused()
        {
            // Said rather than returned: the frame is drawn, byte for byte the frame a resident
            // encode draws, and what the person is owed is why a still page costs its transfer
            // on every frame (ADR 2030).
            eprintln!("note: {refused}");
            held.residency_said = true;
        }

        let drawn = rendered?;
        cost.read(&drawn, phases);
        if let Some(error) = release_error {
            return Err(error.into());
        }
        Ok(drawn)
    }

    /// The scene `frame` asks for: the one held where it draws it (ADR 0351, ADR 1877), built
    /// otherwise — and whether it was built. Fills `cost`'s scene, settle, handover and upload
    /// figures, which are a build's and zero on a frame that keeps its scene.
    ///
    /// The half of [`Self::render`] that [`Self::prepare`] runs alone. An associated function
    /// over the two fields rather than a method, so that the scene it returns borrows
    /// [`Self::held`] and nothing else.
    fn scene_for<'held>(
        held: &'held mut Option<Retained>,
        rasters: &mut u64,
        (device, caches): (&mut raster_gpu::Device, &mut crate::cache::ResourceCaches),
        (medium, life): (Option<Medium>, Life),
        frame: &PresentFrame<'_>,
        (cost, functions): (&mut FrameCost, &mut FunctionPaints),
        release_error: &mut Option<raster_gpu::DeviceError>,
    ) -> Result<(&'held mut Retained, bool), QuorraRasterError> {
        // Every path into this backend funnels through here — `Rasterizer::rasterize`,
        // `QuorraRasterizer::rasterize_frame` and the window's own `render` — which is why the
        // group-cost bound is asked here and not at each of the three. The *overlays* are not
        // asked: they are this program's own chrome rather than a document's, and a bound on
        // what we ourselves draw would be a bound on a bug. `pdf_render::group_cost` has the
        // measure, the census that sized it and the page that made it necessary.
        for (list, target) in frame.pages {
            pdf_render::check_group_blit(list, *target)?;
        }

        let began = std::time::Instant::now();
        let key = SceneKey::of(frame, medium, rasters);
        let page_space = page_space(medium, frame);
        let mut rebuilt = false;
        let keeps = held.as_ref().is_some_and(|held| held.draws(frame, &key));
        let held = match (keeps, held) {
            (true, Some(held)) => held,
            (_, slot) => {
                rebuilt = true;
                let cull = life == Life::Once || culls(slot.as_ref(), frame, page_space);
                // Settling first, and with the cache's clock still on the scene being replaced:
                // that keeps `evict_settled`'s rule exactly what it was — an entry the *current*
                // scene used is never evicted — while moving it off the frames that reuse one.
                let settling = std::time::Instant::now();
                if let Some(previous) = slot.take() {
                    release_all(device, previous.transient, release_error);
                }
                let evicted = caches.evict_settled(device);
                cost.settle = settling.elapsed();
                evicted?;

                // Cleared here rather than per frame, because what it describes is the *scene*:
                // a replayed frame draws the paints this build chose, and forgetting them on the
                // frame after would make a still page look as though it had stopped using them.
                functions.clear();
                // A page the device's composite does not finish — §11.4.7's conversions,
                // §10.8.3's planes, §10.5's transfer functions — drawn on frames of its own and
                // finished by the passes `rasterize` runs, before this scene's frame begins on the
                // same caches (ADR 3701). Its time is the scene's, because it is building it.
                let finished = finish_pages(device, caches, medium, frame, functions)?;
                caches.begin_frame();
                let mut builder = raster_scene::SceneBuilder::new();
                let mut transient: Vec<ResourceId> = Vec::new();
                let built = build(
                    device,
                    caches,
                    (medium, cull),
                    &mut builder,
                    (frame, &finished),
                    &mut transient,
                    functions,
                );
                cost.uploads = caches
                    .stored()
                    .saturating_add(u32::try_from(transient.len()).unwrap_or(u32::MAX));
                let (consumed_view, marks) = match built {
                    Ok(built) => built,
                    Err(problem) => {
                        // Nothing will draw this scene, so its resources go back now rather
                        // than waiting for a replacement that will never be asked for.
                        release_all(device, transient, release_error);
                        return Err(problem);
                    }
                };
                slot.insert(Retained {
                    key,
                    page_space,
                    view_free: page_space && !consumed_view,
                    marks,
                    pages: frame
                        .pages
                        .iter()
                        .map(|(list, _)| Arc::clone(list))
                        .collect(),
                    overlays: frame.overlays.iter().map(|list| (*list).clone()).collect(),
                    scene: raster_gpu::RetainedScene::new(builder.finish()),
                    transient,
                    residency_said: false,
                })
            }
        };
        // The two are disjoint by construction — a rebuild does one and then the other, a reuse
        // does neither — so this reports what the trace's columns have always reported.
        cost.scene = began.elapsed().saturating_sub(cost.settle);
        // A subdivision of the line above rather than a phase beside it. Read only on a
        // rebuild: `begin_frame` zeroes the accumulators and only a rebuild reaches one,
        // so on a reuse they still hold the *last* rebuild's numbers — reported as this
        // frame's, they would charge a frame that uploaded nothing with the whole
        // handover of the frame that built the scene. Found the day ADR 0702 made
        // reuse the common case for a moved view; a reuse reports zero for both.
        if rebuilt {
            cost.handover = caches.handed();
            cost.outline_segments = caches.segments();
        }
        Ok((held, rebuilt))
    }

    /// Draws `frame` into `into` and leaves the scene held, and its encode, as they were
    /// (ADR 10140).
    ///
    /// Where the held scene draws `frame` — a view-free scene does at any placement and size — it
    /// is drawn again through [`raster_gpu::Device::render`], which reads the scene and keeps no
    /// encode of its own. Otherwise a scene is built beside it, drawn once and let go; it is
    /// culled to `frame`, since no later view will be drawn from it.
    ///
    /// # Errors
    ///
    /// Whatever the translation, the eviction or the device refused, as [`Self::render`].
    pub(crate) fn render_aside(
        &mut self,
        (device, caches): (&mut raster_gpu::Device, &mut crate::cache::ResourceCaches),
        medium: Option<Medium>,
        frame: &PresentFrame<'_>,
        into: raster_gpu::Target<'_>,
        reported: &mut Reported<'_>,
    ) -> Result<(), QuorraRasterError> {
        let key = SceneKey::of(frame, medium, &mut self.rasters);
        if let Some(held) = self.held.as_ref().filter(|held| held.draws(frame, &key)) {
            reported.cost.scene_kept = true;
            return held.draw_once(device, frame, into, reported);
        }
        let mut beside: Option<Retained> = None;
        let mut release_error: Option<raster_gpu::DeviceError> = None;
        caches.begin_beside();
        let built = Self::scene_for(
            &mut beside,
            &mut self.rasters,
            (&mut *device, &mut *caches),
            (medium, Life::Once),
            frame,
            (&mut *reported.cost, &mut *reported.functions),
            &mut release_error,
        )
        .map(|_| ());
        caches.end_beside();
        let drawn = match (built, beside.as_ref()) {
            (Ok(()), Some(scene)) => scene.draw_once(device, frame, into, reported),
            (built, _) => built,
        };
        if let Some(beside) = beside {
            release_all(device, beside.transient, &mut release_error);
        }
        drawn?;
        release_error.map_or(Ok(()), |error| Err(error.into()))
    }

    /// The idle build of the scene held for `frame` (ADR 2134): its encode walked again at
    /// `frame`'s view with no line culled and drawn into `into`, so that the next view of the
    /// scene keeps its lines (`raster_gpu::Device::build_whole`). Fills `cost`'s device figures
    /// where it drew, and answers the frame it drew: none where the held scene is not `frame`'s, nor
    /// where raster says the next view would gain nothing.
    ///
    /// # Errors
    ///
    /// Whatever the device refused, as [`Self::render`].
    pub(crate) fn build_whole(
        &mut self,
        device: &mut raster_gpu::Device,
        medium: Option<Medium>,
        frame: &PresentFrame<'_>,
        into: raster_gpu::Target<'_>,
        cost: &mut FrameCost,
    ) -> Result<Option<raster_gpu::Frame>, QuorraRasterError> {
        let key = SceneKey::of(frame, medium, &mut self.rasters);
        let Some(held) = self.held.as_mut().filter(|held| held.draws(frame, &key)) else {
            return Ok(None);
        };
        let viewport = viewport_of(held.page_space, frame);
        let submitted = std::time::Instant::now();
        let drawn = device.build_whole(&mut held.scene, &viewport, into)?;
        cost.device = submitted.elapsed();
        cost.retained_bytes = held.scene.retained_bytes();
        if let Some(drawn) = drawn.as_ref() {
            cost.read(drawn, &mut Vec::new());
        }
        Ok(drawn)
    }

    /// Whether the held scene's encode would give the next view more from the idle build than it
    /// gives now (`raster_gpu::RetainedScene::wants_whole_walk`).
    pub(crate) fn wants_whole_walk(&self) -> bool {
        self.held
            .as_ref()
            .is_some_and(|held| held.scene.wants_whole_walk())
    }

    /// Builds the scene `frame` asks for where the one held would not draw it, and draws nothing:
    /// the next frame of these pages at a view the scene is true at then keeps it (ADR 1898).
    /// Answers whether it built.
    ///
    /// # Errors
    ///
    /// Whatever the translation, the eviction or the device refused, as [`Self::render`].
    pub(crate) fn prepare(
        &mut self,
        (device, caches): (&mut raster_gpu::Device, &mut crate::cache::ResourceCaches),
        medium: Option<Medium>,
        frame: &PresentFrame<'_>,
        (cost, functions): (&mut FrameCost, &mut FunctionPaints),
    ) -> Result<bool, QuorraRasterError> {
        let mut release_error: Option<raster_gpu::DeviceError> = None;
        let (_, rebuilt) = Self::scene_for(
            &mut self.held,
            &mut self.rasters,
            (device, caches),
            (medium, Life::Retained),
            frame,
            (cost, functions),
            &mut release_error,
        )?;
        release_error.map_or(Ok(rebuilt), |error| Err(error.into()))
    }

    /// Forgets the retained scene, releasing what it alone was holding.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Device`] if the device refused a release.
    pub(crate) fn discard(
        &mut self,
        device: &mut raster_gpu::Device,
    ) -> Result<(), QuorraRasterError> {
        let mut release_error: Option<raster_gpu::DeviceError> = None;
        if let Some(previous) = self.held.take() {
            release_all(device, previous.transient, &mut release_error);
        }
        release_error.map_or(Ok(()), |error| Err(error.into()))
    }
}

/// The viewport a held scene draws `frame` at.
///
/// For a baked scene the target transform is inside every command (`Encoder::placed`) and the
/// viewport is identity. For a page-space scene (ADR 0702) the viewport IS the placement — which is
/// what lets a view-free scene survive a zoom: same scene, new affine, raster re-encodes and
/// nothing here rebuilds or re-uploads anything.
fn viewport_of(page_space: bool, frame: &PresentFrame<'_>) -> raster_gpu::Viewport<'static> {
    if page_space {
        raster_gpu::Viewport::full(
            frame.width,
            frame.height,
            crate::scene::affine(
                frame
                    .pages
                    .first()
                    .map_or(Transform::IDENTITY, |(_, target)| target.transform),
            ),
        )
    } else {
        raster_gpu::Viewport::full(frame.width, frame.height, raster_scene::Affine::IDENTITY)
    }
}

impl SceneKey {
    /// The key of the frame about to be drawn.
    fn of(frame: &PresentFrame<'_>, medium: Option<Medium>, rasters: &mut u64) -> Self {
        Self {
            width: frame.width,
            height: frame.height,
            medium,
            pages: frame.pages.iter().map(|(_, target)| *target).collect(),
            raster: frame.raster.map(|_| {
                *rasters = rasters.saturating_add(1);
                *rasters
            }),
        }
    }
}

impl FrameCost {
    /// Reads back what raster measured and counted, whichever way the frame was drawn.
    ///
    /// `phases` is filled rather than replaced, which is the whole reason it is an argument
    /// instead of a field: [`raster_gpu::Timings::phases`] is a `Vec` raster allocates every
    /// frame, and a host that cloned it would allocate every frame too. Cloning *into* a buffer
    /// the caller keeps reuses its capacity after the first frame, so what a still window pays
    /// for the finest instrument this boundary carries is a memcpy of a handful of entries.
    pub(crate) fn read(
        &mut self,
        drawn: &raster_gpu::Frame,
        phases: &mut Vec<(&'static str, std::time::Duration)>,
    ) {
        let timings = drawn.timings();
        phases.clone_from(&timings.phases);
        self.encode = timings.encode;
        self.upload = timings.upload;
        self.execute = timings.execute;
        self.readback = timings.readback;
        self.execute_measured = matches!(
            timings.execute_provenance,
            raster_gpu::TimingProvenance::TimestampQueries
        );
        self.encode_source = Some(drawn.encode_source());
        let counters = drawn.counters();
        self.commands = counters.commands;
        self.commands_culled = counters.commands_culled;
        self.bytes_uploaded = counters.bytes_uploaded;
        self.streams = counters.uploads;
        self.atlas_repacked = counters.atlas_repacked;
        self.atlas_working_set_bytes = counters.atlas_working_set_bytes;
    }

    /// Folds a second lane's accounting into this one, for a call that drew two.
    ///
    /// Every duration and every count adds, because the two lanes happened one after the other on
    /// one thread and their sum is what the call took. Three fields are not sums and say why
    /// where they are set: [`Self::total`] is the caller's own timer over both,
    /// [`Self::encode_source`] stays the *page's* — the lane whose reuse is worth reporting —
    /// and [`Self::execute_measured`] holds only where **both** lanes were measured, because a
    /// figure that is half a timestamp query and half a wall clock is neither.
    pub(crate) fn add(&mut self, other: Self) {
        self.scene = self.scene.saturating_add(other.scene);
        self.handover = self.handover.saturating_add(other.handover);
        self.outline_segments = self.outline_segments.saturating_add(other.outline_segments);
        self.device = self.device.saturating_add(other.device);
        self.encode = self.encode.saturating_add(other.encode);
        self.upload = self.upload.saturating_add(other.upload);
        self.execute = self.execute.saturating_add(other.execute);
        self.readback = self.readback.saturating_add(other.readback);
        self.settle = self.settle.saturating_add(other.settle);
        self.execute_measured = self.execute_measured && other.execute_measured;
        self.retained_bytes = self.retained_bytes.saturating_add(other.retained_bytes);
        self.uploads = self.uploads.saturating_add(other.uploads);
        self.commands = self.commands.saturating_add(other.commands);
        self.commands_culled = self.commands_culled.saturating_add(other.commands_culled);
        self.bytes_uploaded = self.bytes_uploaded.saturating_add(other.bytes_uploaded);
        self.streams = self.streams.saturating_add(&other.streams);
        self.atlas_repacked |= other.atlas_repacked;
        self.atlas_working_set_bytes = self
            .atlas_working_set_bytes
            .saturating_add(other.atlas_working_set_bytes);
    }
}

/// One scene the device keeps between frames, and the caches that keep its resources alive.
///
/// **Two of these rather than one, and it is a correctness requirement rather than tidiness.**
/// [`crate::cache`] evicts an entry the *current* scene did not look up, and its clock advances
/// on a rebuild; two scenes sharing one cache would therefore evict each other's outlines every
/// time either of them was rebuilt, leaving the other's retained encode naming released ids. The
/// page and the chrome are rebuilt on completely different occasions — a zoom rebuilds one, a
/// caret the other — so they get a lane each.
#[derive(Debug)]
struct Lane {
    caches: crate::cache::ResourceCaches,
    /// Inside the device's lifetime section, because a retained scene holds device buffers
    /// (ADR 4313).
    slot: raster_gpu::InSection<FrameSlot>,
}

impl Lane {
    /// An empty lane on `device`: no scene held and nothing cached.
    fn new(device: &raster_gpu::Device) -> Self {
        Self {
            caches: crate::cache::ResourceCaches::new(),
            slot: device.in_section(FrameSlot::default()),
        }
    }
}

/// The window-drawing form of the backend: raster's device draws a window's frame into two
/// textures the host owns, and the host puts them on its window itself.
///
/// **It does not present, and the name says so.** raster's ADR 0056 split the surface off the
/// device into a `Send` [`raster_gpu::Presenter`]; [`Self::detach_presenter`] hands that over,
/// and from then on this type is a renderer and nothing else, so a frame of a heavy page never
/// holds the only path to the screen for as long as it takes to draw.
#[derive(Debug)]
pub struct QuorraWindowRenderer {
    device: raster_gpu::Device,
    /// §11.4.7's 𝑊 under each page, and what the window shows outside every page.
    ///
    /// **[`Medium::WINDOW`] rather than a rasteriser's [`Medium::PAGE_ONLY`]**, and the type is
    /// what makes that a decision rather than a habit: this renderer's whole subject is a
    /// surface larger than a page, so it is the one place in the tree where the two colours are
    /// different by default. A `Rasterizer` is handed one list and a target for it and takes one
    /// colour for the whole of it, which is what a page-sized raster wants.
    medium: Medium,
    /// The page, over the medium.
    page: Lane,
    /// The chrome, over transparency. See [`Lane`] for why it is not the page's.
    chrome: Lane,
    /// A page the processor drew, uploaded (ADR 1898).
    ///
    /// **Its own lane so that an upload does not take the page's scene away.** A raster frame
    /// never keeps a scene ([`SceneKey::raster`]), so through the page's lane every processor
    /// frame, look and retained page replaced the scene the device had built of the page, and
    /// the device's next frame of it built again what it had held. It costs the last upload's
    /// image held on the device until the next one replaces it — a window's pixels, once.
    uploads: Lane,
    last: FrameCost,
    functions: FunctionPaints,
    phases: Vec<(&'static str, std::time::Duration)>,
    /// What the device has said that no call returned. See [`crate::UncapturedErrors`].
    uncaptured: Arc<crate::UncapturedErrors>,
    /// wgpu's account of this device's loss, once it is lost ([`Self::device_lost`]).
    lost: Arc<std::sync::OnceLock<String>>,
}

impl QuorraWindowRenderer {
    /// The instance a presenter would make for itself, made early.
    ///
    /// **The launch path's one lever that crosses this boundary.** A `wgpu::Instance` is the
    /// driver loader, it needs no window, no surface and no event loop — and on this machine it
    /// is roughly 80% of what bringing a device up blocks for (raster's ADR 0014). So a host
    /// creates it on a thread started before the window exists and hands it to
    /// [`Self::with_instance`]; a `raster_gpu::LaunchInstance` is `Send`, so the thread that made it
    /// can give it away.
    ///
    /// **It carries the adapters its check enumerated**, and [`Self::with_instance`] chooses among
    /// them, so a launch enumerates the machine's devices once: under a display each enumeration
    /// is a question Mesa's device-selection layer puts to the display server (ADRs 2282, 2298).
    ///
    /// It must be *this* function rather than a `wgpu::Instance::new` of the host's own: the
    /// descriptor has to match the one raster's own constructors use, and a host that guessed it
    /// would find out at `create_surface`.
    ///
    /// **The primary backends, and GL only where they have no hardware adapter**
    /// (`raster_gpu::create_launch_instance`, ADR 1532): initialising GL is a second driver
    /// brought up for an adapter nobody chooses, and on this machine it was a third of cold
    /// bring-up.
    /// **`WGPU_BACKEND` is honoured here and nowhere below.** The rasteriser consults no
    /// environment at all, deliberately (raster's ADR 0017), and says in the same breath that a
    /// host wanting the variable can say so in one line. This is that line, and this is the
    /// right place for it: a driver stack to avoid is a fact about the machine a *host* runs on.
    ///
    /// The reason it exists is a machine with exactly one working backend and `wgpu` reaching
    /// past it. On a headless runner with Mesa's software Vulkan driver installed, building a
    /// second device makes `wgpu-hal` try its GLES backend, whose EGL call answers `BadDisplay`
    /// and **panics** rather than reporting a backend it cannot use — under a virtual display
    /// too, so a display is not what is missing. `WGPU_BACKEND=vulkan` is then the only way to
    /// say "use the one that works", and CI says it.
    #[must_use]
    pub fn instance() -> raster_gpu::LaunchInstance {
        Self::instance_timed().0
    }

    /// [`Self::instance`], and what making it cost step by step — `None` where `WGPU_BACKEND`
    /// named the set, because no adapter check is made then (ADR 1569), and so no adapter is
    /// carried.
    #[must_use]
    pub fn instance_timed() -> (raster_gpu::LaunchInstance, Option<raster_gpu::LaunchSteps>) {
        raster_gpu::wgpu::Backends::from_env().map_or_else(
            || {
                let (instance, steps) = raster_gpu::create_launch_instance_timed();
                (instance, Some(steps))
            },
            |backends| (Self::instance_with(backends), None),
        )
    }

    /// [`Self::instance`], restricted to the driver stacks the host names.
    ///
    /// **An escape hatch from a driver**, which is raster's ADR 0017 as much as this project's
    /// ADR 0221. The speed half of the same choice — not loading GL where a primary backend has
    /// the adapter — is [`Self::instance`]'s own, made by `raster_gpu::create_launch_instance`
    /// (ADR 1532), so a host does not reach for this to be quick. What it is for is a machine
    /// with two driver stacks and one of them broken — the project owner's Windows machine,
    /// whose Intel Vulkan driver crashed while wgpu's hub order was choosing Vulkan over DX12
    /// (`doc/QUORRA_FEEDBACK.md` section 12).
    ///
    /// Naming a set this machine cannot supply is not an error here; it becomes
    /// [`raster_gpu::DeviceError::NoAdapter`] with an **empty** `available` list at
    /// [`Self::with_instance`], which is the signature a caller should report as "this machine
    /// has no such adapter" rather than as a broken driver.
    ///
    /// No adapter check is made here, so none is carried and [`Self::with_instance`] enumerates.
    #[must_use]
    pub fn instance_with(backends: raster_gpu::wgpu::Backends) -> raster_gpu::LaunchInstance {
        raster_gpu::LaunchInstance::from(raster_gpu::create_instance_with(backends))
    }

    /// The adapters *an instance* can see, which is the only list a host that restricted its
    /// backends may offer.
    ///
    /// `raster_gpu::Device::adapter_names` makes its own all-backends instance and so answers a
    /// different question — what the machine has, rather than what these constructors will
    /// choose among. One GPU appears once per backend that can drive it, under the same device
    /// name each time, so a repeated name is that and not a second card.
    #[must_use]
    pub fn adapters_on(instance: &raster_gpu::wgpu::Instance) -> Vec<String> {
        raster_gpu::Device::adapter_names_on(instance)
    }

    /// A presenter owning a surface on `window`, on an instance the caller made earlier.
    ///
    /// See [`Self::instance`] for why a host would. Everything else is [`Self::new`]'s.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Device`] when no adapter can present to the window.
    pub fn with_instance(
        instance: &raster_gpu::LaunchInstance,
        window: impl Into<raster_gpu::wgpu::SurfaceTarget<'static>>,
    ) -> Result<Self, QuorraRasterError> {
        let device =
            raster_gpu::Device::for_surface_on_launch(instance, window, &crate::window_options())?;
        Ok(Self::around(device))
    }

    /// A presenter owning a surface on `window` — anything convertible to the
    /// re-exported [`raster_gpu::wgpu::SurfaceTarget`], which a winit window is.
    ///
    /// Returns as soon as the device exists; shaders compile in the background.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Device`] when no adapter can present to the window.
    pub fn new(
        window: impl Into<raster_gpu::wgpu::SurfaceTarget<'static>>,
    ) -> Result<Self, QuorraRasterError> {
        let device = raster_gpu::Device::for_surface(window, &crate::window_options())?;
        Ok(Self::around(device))
    }

    /// A window renderer on a device with no surface, on the best adapter raster can find.
    ///
    /// **For a host's own tests of how its frames are scheduled**, which is the one question
    /// the window's two textures answer without a window: the render thread, the order in which
    /// it takes jobs and the passes it draws while idle can all be driven and timed on the real
    /// adapter by a process that has no display. [`Self::detach_presenter`] answers `None` on
    /// it, because there is no surface to hand over.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::Device`] when no adapter yields a device.
    pub fn new_headless() -> Result<Self, QuorraRasterError> {
        let device =
            raster_gpu::Device::headless_on_launch(&Self::instance(), &crate::window_options())?;
        Ok(Self::around(device))
    }

    /// The renderer around a device, however that device was brought up.
    fn around(device: raster_gpu::Device) -> Self {
        // wgpu reports validation failures and lost devices to a handler whose
        // default is silence — the one way this window could stop updating
        // without a word. Same lesson, same sentence as the Vello host had.
        //
        // **It records as well as saying**, and
        // that is the whole of [`crate::UncapturedErrors`]'s reason for existing: a note is not a
        // decision, and `Surface::configure` reports its failure *only* here — so a host that
        // could not ask afterwards had no way to know that the call it made next was about to
        // meet a surface the device had refused to configure.
        let uncaptured = Arc::new(crate::UncapturedErrors::default());
        let recorder = Arc::clone(&uncaptured);
        device
            .wgpu()
            .0
            .on_uncaptured_error(Arc::new(move |error: raster_gpu::wgpu::Error| {
                recorder.record(error.to_string());
            }));
        // **A lost device is a fact about the device, and wgpu states it in one place** (ADR
        // 4402): its device-lost callback, called once whatever the call that met the loss
        // returned — a readback that did not map, a wait on a submission that never happened.
        // Kept here so that a host can ask the one question every later frame's answer depends
        // on; the first account is the one kept, since a device is lost once.
        let lost = Arc::new(std::sync::OnceLock::new());
        let heard = Arc::clone(&lost);
        device
            .wgpu()
            .0
            .set_device_lost_callback(move |reason, message: String| {
                heard.get_or_init(|| {
                    let said = message.trim();
                    let cause = match reason {
                        raster_gpu::wgpu::DeviceLostReason::Destroyed => "the device was destroyed",
                        raster_gpu::wgpu::DeviceLostReason::Unknown => "the driver lost it",
                    };
                    if said.is_empty() {
                        cause.to_owned()
                    } else {
                        format!("{cause}: {said}")
                    }
                });
            });
        Self {
            page: Lane::new(&device),
            chrome: Lane::new(&device),
            uploads: Lane::new(&device),
            device,
            medium: Medium::WINDOW,
            last: FrameCost::default(),
            functions: FunctionPaints::default(),
            phases: Vec::new(),
            uncaptured,
            lost,
        }
    }

    /// wgpu's account of this renderer's device being lost, or `None` while it is not.
    ///
    /// A lost device refuses every frame from then on, and so does every upload of a frame drawn
    /// elsewhere: nothing this renderer is asked can succeed again (ADR 4402). That is a fact about
    /// the device rather than about a frame, so a host asks it after a refusal instead of reading
    /// it from whichever error the refused call happened to return.
    #[must_use]
    pub fn device_lost(&self) -> Option<&str> {
        self.lost.get().map(String::as_str)
    }

    /// What the graphics device has reported that no call returned.
    ///
    /// A handle rather than a borrow, because the renderer moves to a thread of its own the
    /// moment a host has one (`viewer-ui`'s `renderer` module) and goes on recording into this
    /// from there. The host keeps the other end and takes from it on the thread that presents.
    #[must_use]
    pub fn uncaptured(&self) -> Arc<crate::UncapturedErrors> {
        Arc::clone(&self.uncaptured)
    }

    /// What the scene last built did with §8.7.4.5.2's type 1 shadings: how many the device
    /// evaluated, and the ground on which it declined each of the rest (ADR 0376).
    ///
    /// The scene's rather than the frame's, which is the honest reading of a replayed frame: it
    /// draws the paints the last *build* chose, so this keeps saying what they were.
    #[must_use]
    pub fn last_function_paints(&self) -> &FunctionPaints {
        &self.functions
    }

    /// Chooses the coverage lane for the frames after this call.
    ///
    /// Forwarded to `raster_gpu::Device::set_coverage`, and the reason it is forwarded
    /// rather than fixed when the presenter is built is that the right answer changes
    /// while a document is open. raster's two lanes have opposite cost curves and the
    /// crossover is a magnification — see `doc/quorra-gpu-coverage.md` and the caller
    /// in `viewer-ui`, which is the crate that knows what magnification the next frame
    /// is at. Nothing here decides; this only carries the decision.
    pub fn set_coverage(&mut self, coverage: raster_gpu::Coverage) {
        self.device.set_coverage(coverage);
    }

    /// The adapter raster selected, for reports.
    #[must_use]
    pub fn adapter_description(&self) -> &str {
        self.device.description()
    }

    /// What bringing the device up cost, in the three parts raster measures it in.
    ///
    /// **`CLAUDE.md` makes this a first-class number**, since the project owner's decision that
    /// page one goes to the graphics device: with GPU bring-up on the critical path by choice,
    /// what it costs is part of time-to-first-page and may not be left unmeasured. Pipeline
    /// compilation is `None` while the background thread is still at it, which is the normal
    /// answer on the launch path and is itself the point — nothing here waits for warmth.
    #[must_use]
    pub fn startup(&self) -> raster_gpu::StartupTimings {
        self.device.startup()
    }

    /// What the last [`Self::render`] cost, stage by stage.
    ///
    /// Read after the call rather than returned by it, for the same reason [`Self::startup`] is
    /// a separate question: the call's answer is whether the frame was drawn, and a
    /// caller that does not care about the accounting should not have to destructure it. The
    /// figures are those of the most recent call, drawn or refused; a refusal that never reached
    /// the device leaves the device's own three at zero, which is itself the answer.
    #[must_use]
    pub fn last_frame(&self) -> FrameCost {
        self.last
    }

    /// The named spans raster measured inside the last frame, in raster's own words.
    ///
    /// **The finest instrument this boundary carries, and until ADR 0387 nothing on this side
    /// read it.** [`FrameCost`]'s four durations are a partition of one `Instant` span; these are
    /// whatever raster chose to name inside them, and what is in the list depends on what the
    /// adapter and the options allow:
    ///
    /// - **One entry per drawing pass**, wherever the adapter offers timestamp queries — the
    ///   subdivision of [`FrameCost::execute`], and the reason [`FrameCost::execute_measured`]
    ///   exists to be asked first.
    /// - **`encode: geometry`, `encode: staging` and `encode: recording`**, wherever the device
    ///   was built with `raster_gpu::Options::instrument_encode`. That is off by default and
    ///   costs a few per cent of `encode` when it is on (ADR 0368 measured 512.8 ms against
    ///   475.9), so a subdivision read from it is *shares* rather than absolutes.
    /// - **A one-off a frame absorbed**, such as a first-use pipeline compilation.
    ///
    /// So an empty slice is an ordinary answer and not a failure: it is what a device with no
    /// timestamp queries and no encode instrument has to say.
    ///
    /// - **`target acquire` and `present`**, the two host-side steps of
    ///   [`FrameCost::device`] that are in none of the three durations, which is what raster's
    ///   own documentation of [`raster_gpu::Timings`] directs a caller to read the remainder
    ///   against.
    ///
    /// **And reading them is what says the remainder is still unexplained.** On the project
    /// owner's own adapter the two together are under a *twentieth* of a millisecond on a frame
    /// whose unnamed span is over a hundred, so the span the viewer's trace calls `elsewhere`
    /// has a subdivision that accounts for none of it. Calling it a bound rather than a duration
    /// (ADR 0228) therefore stands, and `doc/QUORRA_FEEDBACK.md` section 29 is what went back with
    /// the numbers.
    #[must_use]
    pub fn last_phases(&self) -> &[(&'static str, std::time::Duration)] {
        &self.phases
    }

    /// Draws one window frame into two textures the host owns, and puts nothing anywhere.
    ///
    /// The page — with the window's medium under it — goes into `into.page`, and the chrome goes
    /// into `into.chrome` **on transparency**, in window pixels. Both must have been made by
    /// [`Self::layer_texture`] on this device and must be exactly `frame.width` by `frame.height`,
    /// which is what `Target::Texture` requires of any target.
    ///
    /// **A frame whose page, placement, size, medium and chrome are all the ones the last
    /// frame had costs neither a translation nor an encode** (ADR 0351): its scene is the scene
    /// `FrameSlot` is already holding, and raster replays the device commands it made from
    /// it. [`FrameCost::encode_source`] says which of the two happened, for the page — the lane
    /// whose reuse is worth thousands of commands.
    ///
    /// [`Self::last_frame`] afterwards is the **sum** of the two lanes, because they are two
    /// halves of one window frame and a caller timing this call would otherwise have to add them
    /// up itself. [`Self::last_phases`] is the page's alone: raster names its spans with static
    /// strings, so two lanes' worth of them would be one list with every name in it twice.
    ///
    /// # Errors
    ///
    /// Whatever either lane's translation, eviction or device call refused. The page's refusal
    /// outranks the chrome's: a window with no page and correct chrome is not a better answer
    /// than a window with neither, and what a caller needs is why the page is missing.
    pub fn render(
        &mut self,
        frame: PresentFrame<'_>,
        into: WindowTextures<'_>,
    ) -> Result<(), QuorraRasterError> {
        // Three clock reads and a struct copy per frame, spent whether anyone reads them or
        // not — see [`FrameCost`] for why that is the deliberate choice rather than a flag.
        let began = std::time::Instant::now();
        self.last = FrameCost::default();
        if frame.width == 0 || frame.height == 0 {
            return Ok(()); // minimised: nothing to draw into
        }
        let lane = if frame.raster.is_some() {
            &mut self.uploads
        } else {
            &mut self.page
        };
        let drawn = lane.slot.render(
            &mut self.device,
            &mut lane.caches,
            Some(self.medium),
            &PresentFrame {
                overlays: &[],
                ..frame
            },
            raster_gpu::Target::Texture(into.page),
            &mut Reported {
                cost: &mut self.last,
                functions: &mut self.functions,
                phases: &mut self.phases,
            },
        );
        // The chrome is drawn even where the page refused. Its cost belongs in the accounting
        // either way, and a lane that skipped a frame would hold a scene keyed to a window the
        // page has since moved out of — so the next frame would rebuild it for nothing.
        let mut chrome_cost = FrameCost::default();
        // The chrome states no §8.7.4.5.2 program, and a record shared with the page would be
        // cleared by whichever lane rebuilt last — so this one is written and dropped.
        let mut chrome_functions = FunctionPaints::default();
        let mut chrome_phases = Vec::new();
        let chrome = self.chrome.slot.render(
            &mut self.device,
            &mut self.chrome.caches,
            None,
            &PresentFrame {
                pages: &[],
                raster: None,
                ..frame
            },
            raster_gpu::Target::Texture(into.chrome),
            &mut Reported {
                cost: &mut chrome_cost,
                functions: &mut chrome_functions,
                phases: &mut chrome_phases,
            },
        );
        self.last.add(chrome_cost);
        self.last.total = began.elapsed();
        drawn?;
        chrome.map(|_| ())
    }

    /// Draws `frame`'s pages into `into` beside the page the window shows (ADR 10140): the page's
    /// held scene and its encode are what they were, so the next frame of the window replays them.
    /// Answers what it cost, and leaves [`Self::last_frame`] and [`Self::last_function_paints`]
    /// the last frame's.
    ///
    /// For a host's idle time: a whole page drawn small, the settled view drawn at twice its size
    /// (ADR 0699). Through [`Self::render`] each of them would put its own scene or encode in the
    /// page's place, and the first frame after a rest would encode a page that had not changed.
    ///
    /// **What it costs** is a scene translated for this frame alone where the held one does not
    /// draw it, its outlines found in the page's own caches; and one encode either way, which
    /// raster does not keep. A glyph atlas that must be repacked for the frame still takes the
    /// page's encode with it, as any frame's repack does.
    ///
    /// The texture is [`Self::layer_texture`]'s, `frame.width` by `frame.height`. No overlay is
    /// drawn.
    ///
    /// # Errors
    ///
    /// Whatever the translation, the eviction or the device refused.
    pub fn render_aside(
        &mut self,
        frame: PresentFrame<'_>,
        into: &raster_gpu::wgpu::Texture,
    ) -> Result<FrameCost, QuorraRasterError> {
        let began = std::time::Instant::now();
        let mut cost = FrameCost::default();
        if frame.width == 0 || frame.height == 0 {
            return Ok(cost);
        }
        self.page.slot.render_aside(
            (&mut self.device, &mut self.page.caches),
            Some(self.medium),
            &PresentFrame {
                overlays: &[],
                ..frame
            },
            raster_gpu::Target::Texture(into),
            &mut Reported {
                cost: &mut cost,
                functions: &mut FunctionPaints::default(),
                phases: &mut Vec::new(),
            },
        )?;
        cost.total = began.elapsed();
        Ok(cost)
    }

    /// Builds the page's scene for `frame` and draws nothing (ADR 1898): the next frame of these
    /// pages at a view the scene is true at keeps it, and re-encodes rather than builds (ADR 1877).
    /// A frame whose scene is held already builds nothing. Answers what the build cost — its scene,
    /// settle, handover and upload figures, and [`FrameCost::scene_kept`] where nothing was built —
    /// and leaves [`Self::last_frame`] the last frame's.
    ///
    /// For a host's idle time: the build is the part of a device frame no later view repeats, so
    /// paying it while nobody waits takes it out of the next frame somebody does wait for. A frame
    /// with a raster builds nothing here, because it keeps no scene.
    ///
    /// # Errors
    ///
    /// Whatever the page lane's translation, eviction or device call refused.
    pub fn prepare(&mut self, frame: PresentFrame<'_>) -> Result<FrameCost, QuorraRasterError> {
        let began = std::time::Instant::now();
        let mut cost = FrameCost::default();
        if frame.width == 0 || frame.height == 0 || frame.raster.is_some() {
            return Ok(cost);
        }
        let built = self.page.slot.prepare(
            (&mut self.device, &mut self.page.caches),
            Some(self.medium),
            &PresentFrame {
                overlays: &[],
                ..frame
            },
            (&mut cost, &mut self.functions),
        )?;
        cost.scene_kept = !built;
        cost.total = began.elapsed();
        Ok(cost)
    }

    /// The idle build (ADR 2134): where the page's held scene is `frame`'s and its encode culled a
    /// line, so that the next view of the page walks its lines again, the page walked again at
    /// `frame`'s view culling none and drawn into `into` — which must be [`Self::layer_texture`]'s,
    /// `frame.width` by `frame.height` — and kept in the held encode's place, so that every later
    /// view takes its lines in runs from a stream already on the device (ADR 2056). Answers what
    /// it cost, or `None` where nothing was built; [`Self::last_frame`] stays the last frame's.
    ///
    /// For a host's idle time, never its launch path: on the owner's witness at a window opened at
    /// 2.4 times the fit it sends 264 MB where the window's frame sent 26.
    ///
    /// # Errors
    ///
    /// Whatever the device refused.
    pub fn build_whole(
        &mut self,
        frame: PresentFrame<'_>,
        into: &raster_gpu::wgpu::Texture,
    ) -> Result<Option<FrameCost>, QuorraRasterError> {
        let began = std::time::Instant::now();
        let mut cost = FrameCost::default();
        if frame.width == 0 || frame.height == 0 || frame.raster.is_some() {
            return Ok(None);
        }
        let drew = self.page.slot.build_whole(
            &mut self.device,
            Some(self.medium),
            &PresentFrame {
                overlays: &[],
                ..frame
            },
            raster_gpu::Target::Texture(into),
            &mut cost,
        )?;
        cost.scene_kept = true;
        cost.total = began.elapsed();
        Ok(drew.map(|_| cost))
    }

    /// Whether [`Self::build_whole`] would build anything of the page drawn last: its encode culled
    /// a line, or met one it could not keep, and the idle build has not already been refused for
    /// its scene. Asked by a host before it waits for stillness, so that a page whose next view
    /// keeps its lines already costs it no wait.
    #[must_use]
    pub fn page_wants_whole_walk(&self) -> bool {
        self.page.slot.wants_whole_walk()
    }

    /// A texture this device can render a window layer into **and** sample afterwards.
    ///
    /// **Both usages, which is the trap raster's `LayerProblem::NotSampleable` exists to name**:
    /// `Target::Texture` needs `RENDER_ATTACHMENT` and putting the result on a window needs
    /// `TEXTURE_BINDING`, so a texture that has been a render target every frame is still
    /// unpresentable without the second. Asked for here, once, so that no host has to know.
    ///
    /// The format is the one `Target::Texture` renders in and the one a layer must be.
    ///
    /// **Checked against the adapter before it is made, and made inside an error scope** (ADR
    /// 4316): a size past the adapter's side is a validation error the device would otherwise
    /// report to nobody but the uncaptured handler, where a host reads it after its next present
    /// as though that present had failed.
    ///
    /// # Errors
    ///
    /// [`QuorraRasterError::LayerTooLarge`] for a side past
    /// [`raster_gpu::Limits::max_target_size`], and [`QuorraRasterError::LayerDevice`] for what
    /// the device refused within it.
    pub fn layer_texture(
        &self,
        label: &str,
        width: u32,
        height: u32,
    ) -> Result<raster_gpu::wgpu::Texture, QuorraRasterError> {
        let limit = self.device.limits().max_target_size;
        if width > limit || height > limit {
            return Err(QuorraRasterError::LayerTooLarge {
                label: label.to_owned(),
                width,
                height,
                limit,
            });
        }
        let (gpu, _) = self.device.wgpu();
        let (texture, refused) = crate::video::captured(gpu, || {
            gpu.create_texture(&raster_gpu::wgpu::TextureDescriptor {
                label: Some(label),
                size: raster_gpu::wgpu::Extent3d {
                    width: width.max(1),
                    height: height.max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: raster_gpu::wgpu::TextureDimension::D2,
                format: raster_gpu::wgpu::TextureFormat::Rgba8Unorm,
                usage: raster_gpu::wgpu::TextureUsages::RENDER_ATTACHMENT
                    | raster_gpu::wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        match refused {
            None => Ok(texture),
            Some(reason) => Err(QuorraRasterError::LayerDevice {
                label: label.to_owned(),
                reason,
            }),
        }
    }

    /// A sink that converts a clip's pictures into a texture kept on this window's device, drawn
    /// as a layer by the window's presenter (ADR 3538). Taken while the renderer is still the
    /// window's, as [`Self::medium_texture`] is, and dropped with the window.
    #[must_use]
    pub fn video_sink(&self) -> crate::VideoSink {
        crate::VideoSink::new(&self.device)
    }

    /// `value` kept inside this renderer's device's lifetime section (ADR 4313): the section, and
    /// the hold a hook takes for it, lasts until `value` is released, wherever its owner releases
    /// it. A host keeps here each texture it has of this device — [`Self::layer_texture`]'s,
    /// [`Self::medium_texture`]'s, a frame's pair — and each channel that carries them.
    #[must_use]
    pub fn in_section<T>(&self, value: T) -> raster_gpu::InSection<T> {
        self.device.in_section(value)
    }

    /// One opaque texel of the window's medium, for a host to put under everything else.
    ///
    /// **A window's background is not a page and is not drawn by one.** A host that moves a
    /// finished page about reveals whatever the page does not cover, and what belongs there is
    /// the surround this renderer draws outside every page — never page white, which would assert
    /// that the page is blank there. One texel scaled over the window says exactly that and costs
    /// one textured quad; a window-sized medium texture would spend the bytes of a whole window
    /// to hold one colour.
    ///
    /// Premultiplied, as every layer is — which for the opaque medium this renderer draws under
    /// every page is the same four bytes as the straight-alpha form `crate::scene` quantises to.
    #[must_use]
    pub fn medium_texture(&self) -> raster_gpu::wgpu::Texture {
        let (gpu, queue) = self.device.wgpu();
        let extent = raster_gpu::wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        };
        let texture = gpu.create_texture(&raster_gpu::wgpu::TextureDescriptor {
            label: Some("the window's medium"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: raster_gpu::wgpu::TextureDimension::D2,
            format: raster_gpu::wgpu::TextureFormat::Rgba8Unorm,
            usage: raster_gpu::wgpu::TextureUsages::TEXTURE_BINDING
                | raster_gpu::wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &crate::scene::byte_colour(self.medium.surround),
            raster_gpu::wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            extent,
        );
        texture
    }

    /// Takes the window's surface out of the device, so that it can be presented to from a thread
    /// that is not the one rendering (raster's ADR 0056).
    ///
    /// `None` for a device with no surface, and `None` on the second call. **It compiles nothing
    /// and waits for nothing** — raster's own documentation says it clones four handles and moves
    /// the surface state, asking the pipeline store nothing — which is why a host may call it on
    /// its launch path without putting a shader in front of page one (`CLAUDE.md`'s startup
    /// rules).
    #[must_use]
    pub fn detach_presenter(&mut self) -> Option<raster_gpu::Presenter> {
        self.device.detach_presenter()
    }

    /// Gives the surface back, so that this device could present again.
    ///
    /// # Errors
    ///
    /// [`raster_gpu::ForeignPresenter`] when the presenter came from another device — and it
    /// carries the presenter back out, because losing a window's surface over a caller's mix-up
    /// is not a cost any error path should impose.
    pub fn attach_presenter(
        &mut self,
        presenter: raster_gpu::Presenter,
    ) -> Result<(), raster_gpu::ForeignPresenter> {
        self.device.attach_presenter(presenter)
    }
}

/// What one [`FrameSlot::render`] hands back beside the frame: what it cost, and what it did
/// with §8.7.4.5.2's programs.
///
/// One borrow rather than two arguments because the two are the same thing — the caller's
/// record of the call — and because they are filled at different points inside it: the cost as
/// each stage ends, the paints only where the scene is rebuilt.
pub(crate) struct Reported<'a> {
    pub(crate) cost: &'a mut FrameCost,
    pub(crate) functions: &'a mut FunctionPaints,
    pub(crate) phases: &'a mut Vec<(&'static str, std::time::Duration)>,
}

/// Whether this frame builds in page space (ADR 0702): one page, over a medium, no
/// fallback raster, no overlays — the viewport then carries the placement, and a build
/// that read no view survives every view change.
///
/// The chrome lane (no medium), the multi-page arrangements, the raster fallback, and
/// any frame with overlays (they are stated in window pixels, which a page-space
/// viewport would move) keep the baked path. One predicate rather than a parameter,
/// asked identically by [`FrameSlot::render`] and [`build`], so the two can never
/// disagree about which space a scene is in.
fn page_space(medium: Option<Medium>, frame: &PresentFrame<'_>) -> bool {
    medium.is_some()
        && frame.pages.len() == 1
        && frame.raster.is_none()
        && frame.overlays.is_empty()
        // A finished page is a picture of its view, not geometry a viewport can move (ADR 3701).
        && !frame
            .pages
            .iter()
            .any(|(list, _)| crate::finish::needs_finishing(list))
}

/// How the scene draws one page of the frame.
pub(crate) enum PagePicture {
    /// From its commands, as every page without a pass of its own is drawn.
    Commands,
    /// As the picture [`crate::finish::finished_page`] made of it.
    Finished(crate::finish::Finished),
    /// Not at all: the page needed finishing and no pixel of it is in the frame.
    Outside,
}

/// The pictures of the frame's pages that [`crate::finish::needs_finishing`], by page — each drawn
/// at its placement and finished by the passes [`crate::QuorraRasterizer`]'s `rasterize` runs, onto
/// 𝑊 within the page and transparency beside it — or empty where no page needs one, which is the
/// whole of what a page without such a pass pays for them (ADR 3701).
///
/// ISO 32000-2 §10.5: "In the sequence of steps for processing colours, the PDF processor shall
/// apply the transfer function after performing any needed conversions between colour spaces."
/// A window is a device like any other, and a picture of the page before its pass is the file's
/// colours rather than the ones the device is to receive (review 2248, B01 and B02).
///
/// # Errors
///
/// Whatever a page's draw refused, which refuses the frame as a scene's translation does.
fn finish_pages(
    device: &mut raster_gpu::Device,
    caches: &mut crate::cache::ResourceCaches,
    medium: Option<Medium>,
    frame: &PresentFrame<'_>,
    functions: &mut FunctionPaints,
) -> Result<Vec<PagePicture>, QuorraRasterError> {
    if !frame
        .pages
        .iter()
        .any(|(list, _)| crate::finish::needs_finishing(list))
    {
        return Ok(Vec::new());
    }
    let medium = medium.unwrap_or(Medium {
        page: Color::TRANSPARENT,
        surround: Color::TRANSPARENT,
    });
    let mut finished = Vec::with_capacity(frame.pages.len());
    for (list, target) in frame.pages {
        if !crate::finish::needs_finishing(list) {
            finished.push(PagePicture::Commands);
            continue;
        }
        // The frame's own record is of the scene; a finished page's draws each clear theirs, so
        // they are kept apart and taken in.
        let mut paints = FunctionPaints::default();
        let mut phases = Vec::new();
        let picture = crate::finish::finished_page(
            &mut crate::finish::Drawing {
                device: &mut *device,
                caches: &mut *caches,
                functions: &mut paints,
                phases: &mut phases,
            },
            list,
            *target,
            medium,
        )?;
        functions.absorb(paints);
        finished.push(picture.map_or(PagePicture::Outside, PagePicture::Finished));
    }
    Ok(finished)
}

/// Assembles the frame's scene: medium, page (or its raster stand-in), overlays.
///
/// A free function rather than a method because there are two kinds of device that draw a
/// *window's* frame: [`QuorraWindowRenderer::render`] draws it into textures a host will put on a
/// window, and [`crate::QuorraRasterizer::rasterize_frame`] draws the same scene into a readback
/// so that a test can look at it. A second copy of this would be two scenes that drift.
///
/// `medium` is what lies under everything, or `None` for a scene drawn straight onto
/// transparency — which is what a chrome layer is, and what lets it composite over a page the
/// host places wherever the view now is.
///
/// **A medium is two colours and they go in two places.** [`pdf_render::medium`] has the
/// reading: §11.4.7's 𝑊 is the initial colour of *the page* and covers §14.11.2.1's crop box and
/// no more, while what a window shows where there is no page is this program's own choice. So the
/// surround is one rectangle over the whole frame and 𝑊 is one rectangle per placed page, at that
/// page's own boundary — which is what makes the gap between two pages of a column visible at all.
///
/// Answers whether the build read the view (ADR 0702), and the questions it answered at the view
/// by page — its dots drawn as lines and its split marks as stated — which another view asks
/// again before it keeps the scene (ADRs 1877, 2884).
pub(crate) fn build(
    device: &mut raster_gpu::Device,
    caches: &mut crate::cache::ResourceCaches,
    (medium, cull): (Option<Medium>, bool),
    builder: &mut raster_scene::SceneBuilder,
    (frame, finished): (&PresentFrame<'_>, &[PagePicture]),
    transient: &mut Vec<ResourceId>,
    functions: &mut FunctionPaints,
) -> Result<(bool, Vec<(usize, crate::stroke::KeptMark)>), QuorraRasterError> {
    let page_space = page_space(medium, frame);
    // The surround first, where there is one: a window frame has no compositor behind it to
    // impose on, so what lies outside every page is the bottom of the scene itself.
    //
    // **Except in page space (ADR 0702)**: the surround is the window's, not the page's, and a
    // page-space scene must state nothing of the window — the presenter's own medium layer is
    // under the base already, and shows through wherever this scene left transparency.
    if !page_space && let Some(medium) = medium {
        #[expect(
            clippy::cast_precision_loss,
            reason = "window dimensions are far below f32's exact integer range"
        )]
        let (w, h) = (frame.width as f32, frame.height as f32);
        fill(builder, 0.0, 0.0, w, h, medium.surround)?;
    }

    let mut consumed_view = false;
    let mut marks = Vec::new();
    // One encoder per page, in the order the arrangement placed them. Table 29's `SinglePage` is
    // the one-element case and is what this loop was before ADR 0442; the pages of a column do
    // not overlap, so the order is the arrangement's rather than a compositing decision.
    for (page, (list, target)) in frame.pages.iter().enumerate() {
        // A page finished on frames of its own ([`finish_pages`]) is its picture, 𝑊 and all, at
        // its placement — never in page space, so the target's pixels are the frame's.
        match finished.get(page) {
            Some(PagePicture::Finished(picture)) => {
                draw_finished(device, caches, builder, transient, picture)?;
                continue;
            }
            Some(PagePicture::Outside) => continue,
            Some(PagePicture::Commands) | None => {}
        }
        // §11.4.7's 𝑊 under *this* page and nowhere else. Drawn as part of the scene rather than
        // imposed afterwards for the reason `QuorraRasterizer::rasterize_frame` states: a window
        // has no compositor behind it, so the bottom of the scene is the medium. Its extent is
        // `pdf_render::page_area`, which every backend asks the same question of — in page
        // space against the identity, because the viewport carries the placement (ADR 0702).
        if let Some(medium) = medium {
            let spec = if page_space {
                TargetSpec {
                    width: target.width,
                    height: target.height,
                    transform: Transform::IDENTITY,
                }
            } else {
                *target
            };
            let area = pdf_render::page_area(list, spec);
            fill(
                builder,
                area.min.x,
                area.min.y,
                area.max.x,
                area.max.y,
                medium.page,
            )?;
        }
        // The marks that reach the window, where this build may cull (ADR 1841): the same
        // pixels, and on the owner's witness at four times the fit a ninth of the commands.
        // A window names the list's own commands, so the encoder reads its clips and masks from
        // the list itself (ADR 1980).
        let culled = if cull { list.reaching(*target) } else { None };
        let drawn = Selection::drawn(list, culled.as_ref());
        let mut encoder = Encoder::with_placement(
            device, list, *target, page_space, caches, transient, functions,
        );
        // §14.11.2.1's clip, hung under every chain this page's commands carry. A window is
        // larger than its page, so without it the marks a stream made outside the page's own
        // boundary draw over the ground beside it and over the next page of a column — the one
        // place this program showed ink the standard says shall not be displayed.
        encoder.crop_to_page(builder)?;
        encoder.commands(builder, drawn.commands())?;
        // A culled scene holds this view's marks and no others, which is reading the view.
        if culled.is_some() {
            encoder.consume_view();
        }
        consumed_view |= encoder.consumed_view();
        marks.extend(encoder.take_marks().into_iter().map(|mark| (page, mark)));
    }
    if let Some(raster) = frame.raster {
        let image = upload(
            device,
            caches,
            transient,
            raster.width,
            raster.height,
            &raster.data,
        )?;
        builder.image(
            image,
            crate::finish::unit_square_at(0, 0, raster.width, raster.height),
            1.0,
            raster_scene::ImageFilter::Nearest,
            None,
            raster_scene::BlendMode::Normal,
            None,
        )?;
    }
    for list in frame.overlays {
        let spec = TargetSpec {
            width: frame.width,
            height: frame.height,
            transform: Transform::IDENTITY,
        };
        Encoder::new(device, list, spec, caches, transient, functions)
            .commands(builder, list.commands())?;
    }
    Ok((consumed_view, marks))
}

/// A finished page's picture into the scene at its own rectangle of the frame (ADR 3701).
fn draw_finished(
    device: &mut raster_gpu::Device,
    caches: &mut crate::cache::ResourceCaches,
    builder: &mut raster_scene::SceneBuilder,
    transient: &mut Vec<ResourceId>,
    picture: &crate::finish::Finished,
) -> Result<(), QuorraRasterError> {
    let image = upload(
        device,
        caches,
        transient,
        picture.width,
        picture.height,
        &picture.pixels,
    )?;
    builder.image(
        image,
        crate::finish::unit_square_at(picture.left, picture.top, picture.width, picture.height),
        1.0,
        raster_scene::ImageFilter::Nearest,
        None,
        raster_scene::BlendMode::Normal,
        None,
    )?;
    Ok(())
}

/// A picture of the frame's pixels handed to the device for this scene alone.
///
/// Through the same clock as every other upload (`Encoder::handing_over`): a fallback frame's
/// whole picture crosses here, and leaving the one upload that is not the encoder's outside the
/// count would make `handover` mean two things.
fn upload(
    device: &mut raster_gpu::Device,
    caches: &mut crate::cache::ResourceCaches,
    transient: &mut Vec<ResourceId>,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<raster_scene::ImageId, QuorraRasterError> {
    let spec = raster_scene::ImageSpec {
        width,
        height,
        data: Arc::new(pixels.to_vec()),
        layout: raster_scene::SampleLayout::Rgba,
    };
    let began = std::time::Instant::now();
    let uploaded = device.upload_image(&spec);
    caches.hand_over(began.elapsed());
    let image = uploaded?;
    transient.push(image.into());
    Ok(image)
}

/// One flat rectangle in window pixels, which is what both halves of the medium are.
fn fill(
    builder: &mut raster_scene::SceneBuilder,
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    colour: Color,
) -> Result<(), QuorraRasterError> {
    builder.rect(
        raster_scene::Rect::new(
            raster_scene::Point::new(left, top),
            raster_scene::Point::new(right, bottom),
        ),
        raster_scene::Affine::IDENTITY,
        crate::scene::colour(colour),
        None,
        None,
    )?;
    Ok(())
}
