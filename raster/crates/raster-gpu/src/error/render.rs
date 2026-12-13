//! Why one frame was refused — and why one present was, which is a frame's last step
//! happening somewhere else (ADR 0056).
//!
//! One enum, and an enum is one item that cannot be split further, so this is the
//! largest file the seam admits: `Device::render`, `Device::render_retained`,
//! `Presenter::present` and `Frame::into_raster` return it and nothing else does. Its
//! variants are in no particular order to a reader, but the
//! *order they are raised in* is a contract stated where they are raised — `device/bound.rs`
//! for a target's four questions, `present/layer.rs` for a layer's, and both before
//! anything is acquired.
//!
//! Four variants delegate the *why* to a vocabulary of its own —
//! [`LayerProblem`], [`SurfaceProblem`], [`PipelineProblem`] and
//! [`FunctionRefusal`](crate::function::FunctionRefusal) — so that what a caller matches
//! on stays a list of situations while the reasons stay countable.

use thiserror::Error;

use crate::frame::CoverageSheet;

use super::layer::LayerProblem;
use super::pipeline::PipelineProblem;
use super::surface::SurfaceProblem;

/// Why a frame was refused — or a present, which is a frame's last step happening
/// somewhere else (ADR 0056). A refused frame draws nothing and reports nothing as
/// drawn, and a refused present acquires nothing; each variant names what ran out or
/// what did not hold (section 5 of the brief).
#[derive(Debug, Error)]
pub enum RenderError {
    /// The viewport exceeds what this adapter can render.
    #[error("target {width}x{height} exceeds this adapter's limit of {limit} pixels per side")]
    TargetTooLarge {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
        /// The per-side limit, from [`Device::limits`](crate::device::Device::limits).
        limit: u32,
    },
    /// An image or mesh the frame draws needs a texture with a side past this adapter's
    /// `max_texture_dimension_2d`, the limit [`TargetTooLarge`](Self::TargetTooLarge) names
    /// for a target (ADR 7117). Raised before anything of the frame is allocated; `resource`
    /// is `image`, `reduced image` or `mesh`, and the sides are the texture's, which for a
    /// reduced image are its reduction's grid.
    #[error(
        "{resource} texture {width}x{height} exceeds this adapter's limit of {limit} texels per side"
    )]
    PaintTextureTooLarge {
        /// What the texture holds: `image`, `reduced image` or `mesh`.
        resource: &'static str,
        /// The texture's width.
        width: u32,
        /// The texture's height.
        height: u32,
        /// The per-side limit, from [`Device::limits`](crate::device::Device::limits).
        limit: u32,
    },
    /// A zero-size viewport reached a target kind that cannot exist at zero size. (A
    /// zero-size `Readback` is legitimate and yields an empty raster.)
    #[error(
        "a zero-size viewport is renderable only to a Readback target; a {target} cannot exist at zero size"
    )]
    ZeroSizeTarget {
        /// Which target kind refused.
        target: &'static str,
    },
    /// The viewport transform contained NaN or infinity. Refused loudly per brief section 4.7;
    /// never turned into NaN geometry.
    #[error("the viewport transform has a non-finite coefficient")]
    NonFiniteViewportTransform,
    /// A viewport transform coefficient exceeded
    /// [`MAX_COORDINATE`](raster_scene::MAX_COORDINATE), the bound the scene boundary
    /// already holds every rectangle corner and command transform to.
    ///
    /// The two bounds together are what makes "no device coordinate is infinite" a
    /// statement one can *check* rather than one that happens to hold: a device point is
    /// a scene point (≤ `MAX_COORDINATE`) through a command transform (≤
    /// `MAX_COORDINATE`) through this one, so bounding all three keeps the product
    /// inside `f32` with thirty orders of magnitude to spare. Leave this one unbounded
    /// and the composition reaches infinity, and an infinite coordinate does not stop a
    /// frame — it paints a row of a coverage tile solid (`raster::fill::accumulate_edge`).
    #[error("viewport transform coefficient {coefficient} exceeds the limit of {limit}")]
    ViewportTransformTooLarge {
        /// The largest coefficient magnitude the transform carries.
        coefficient: f32,
        /// The limit, [`MAX_COORDINATE`](raster_scene::MAX_COORDINATE).
        limit: f32,
    },
    /// A damage rectangle was not a finite, ordered rectangle. Refused rather than
    /// repaired: a malformed damage list means the caller's change tracking broke,
    /// and a guessed region would risk exactly the stale frame damage exists to
    /// prevent (brief section 4.7).
    #[error("damage rect {index} is not a finite, ordered rectangle")]
    InvalidDamage {
        /// Index of the offending rectangle in `Viewport::damage`.
        index: usize,
    },
    /// The frame's rasterised coverage tiles outgrew the scratch image, which the
    /// device dimension bounds on each side. Distinct from the byte budget on
    /// purpose: the two run out independently, and a refusal that names the wrong
    /// one costs the reader the diagnosis.
    ///
    /// **It names the frame as well as the wall** (ADR 0057). `limit` alone is a
    /// property of the adapter, so a caller reading it could not tell a page that asks
    /// for a gigabyte of coverage from an adapter whose textures are small — and a
    /// refused frame has no [`Frame`](crate::frame::Frame), so no
    /// [`Counters`](crate::frame::Counters) either. `sheet` is what the frame had placed
    /// when the tile below would not fit, in the same fields
    /// [`Counters::coverage`](crate::frame::Counters::coverage) reports on a drawn one.
    ///
    /// This is the one budget principle 6's "discoverable before the frame" does not
    /// reach, and saying so is better than implying otherwise: the sheet's height is a
    /// function of the *viewport*, which a `Scene` does not have, so no
    /// [`Scene::cost`](raster_scene::Scene::cost) can answer it and
    /// [`Limits`](crate::device::Limits) can only state the wall.
    #[error(
        "the frame's rasterised coverage outgrew the {limit}x{limit} scratch image this \
         adapter allows: a {tile_width}x{tile_height} tile would not fit a sheet at {sheet}"
    )]
    ScratchExhausted {
        /// The device's per-side texture limit, which bounds the scratch sheet.
        limit: u32,
        /// What the sheet held when the tile below was refused.
        sheet: CoverageSheet,
        /// Width of the tile that did not fit.
        tile_width: u32,
        /// Height of the tile that did not fit. Compare `sheet.height + tile_height`
        /// against `limit` to see the overshoot, and `sheet.width` against `limit` to
        /// see that the other axis is rarely the binding one.
        tile_height: u32,
    },
    /// The frame's scene-derived allocations would exceed the stated budget. Raised
    /// for instance data (at encode) and for the compositor's internal textures
    /// (before the target is bound) alike; the message names the bytes, not their
    /// lane, because the budget they share is one number.
    #[error("frame needs {needed} scene-derived bytes, over the stated budget of {budget}")]
    FrameBudgetExceeded {
        /// Bytes the scene would need.
        needed: u64,
        /// The configured budget
        /// ([`Options::max_frame_bytes`](crate::startup::Options::max_frame_bytes)).
        budget: u64,
    },
    /// Converting an outline into the GPU coverage lane's quadratics would push the
    /// device's **resource** budget over (ADR 0075).
    ///
    /// Distinct from [`RenderError::FrameBudgetExceeded`] because the two are different
    /// ceilings: this one is
    /// [`Options::max_resource_bytes`](crate::startup::Options::max_resource_bytes), the
    /// bound on what stays resident between frames, and the bytes in question outlive
    /// the frame that built them.
    ///
    /// **It exists because the conversion moved.** Until ADR 0075 an outline was
    /// converted at `Device::upload_outline` and both forms were charged there, so this
    /// overflow was a
    /// [`DeviceError::ResourceBudgetExceeded`](crate::error::DeviceError::ResourceBudgetExceeded)
    /// on the upload. Converting on the first frame that reads the quadratics is what
    /// makes a launch stop paying for a lane it does not take, and this is that
    /// decision's cost: a device filled close to its ceiling can be refused by the frame
    /// that first crosses `Coverage::Gpu` rather than by the upload before it.
    ///
    /// It is the second budget principle 6's "discoverable before the frame" does not
    /// reach — [`RenderError::ScratchExhausted`] says the same about itself — and for a
    /// checkable reason: how many quadratics a cubic converts to is a property of the
    /// curve, so no bound short of 2⁸ per segment could be stated in advance and a bound
    /// that loose would refuse pages that fit. A caller that needs the old timing back
    /// gets it by drawing one frame under `Coverage::Gpu`, which converts every outline
    /// the page names and charges every byte.
    ///
    /// The message names the bytes and not the outline, as
    /// [`RenderError::FrameBudgetExceeded`] does: the budget they share is one number,
    /// and a host's answer to it is to release resources or to raise the ceiling rather
    /// than to treat one outline differently.
    #[error(
        "converting an outline into the GPU coverage lane's quadratics needs {needed} \
         resident bytes, over the device's resource budget of {budget}"
    )]
    OutlineConversionBudgetExceeded {
        /// What the device's resident bytes would have come to.
        needed: u64,
        /// The configured ceiling
        /// ([`Options::max_resource_bytes`](crate::startup::Options::max_resource_bytes)).
        budget: u64,
    },
    /// One path's flattening on the processor passed the bound on its edges (ADR 6317). The
    /// flattening stops one curve at a depth of 16 and nothing else bounded a path, so a path
    /// of curves millions of pixels across grew until the memory ran out; it is refused rather
    /// than drawn without the mark, which would be a plausible wrong page. Raised when the
    /// count passes the bound, so the message names the bound and not the path's whole count,
    /// which the refusal is there not to make.
    #[error(
        "a path would be flattened into more than {limit} edges, this device's bound for one path"
    )]
    PathEdges {
        /// The configured bound
        /// ([`Options::max_path_edges`](crate::startup::Options::max_path_edges)).
        limit: u64,
    },
    /// One tile of the compute lane was predicted to take longer than the bound on one tile's
    /// time (ADR 6469). The lane walks a tile's edges in one invocation and reads every one of
    /// them from each of its rows, so a tile of a million edges holds the device for seconds where
    /// a processor draws it in a fraction of that; the frame is refused before the device is asked,
    /// so that the caller draws it on the lane predicted sooner. Raised when the count passes the
    /// edges the bound leaves the tile, so the message names the bound and not the tile's count,
    /// which the refusal is there not to make.
    #[error(
        "a tile of the compute lane is predicted to take longer than {bound:?}, this device's \
         bound on one tile's time"
    )]
    TileTime {
        /// The configured bound
        /// ([`Options::max_tile_time`](crate::startup::Options::max_tile_time)).
        bound: std::time::Duration,
    },
    /// `Target::Surface` or
    /// [`Device::invalidate_surface`](crate::device::Device::invalidate_surface) on a
    /// device constructed with [`Device::headless`](crate::device::Device::headless).
    #[error(
        "this device is headless; construct it with Device::for_surface to render to a surface"
    )]
    NoSurface,
    /// The same two calls on a device whose surface is out with a
    /// [`Presenter`](crate::present::Presenter) (ADR 0056).
    ///
    /// Its own variant rather than [`RenderError::NoSurface`] because the two are
    /// different situations with different fixes, and the host can act on the
    /// difference: this one is answered by
    /// [`Device::attach_presenter`](crate::device::Device::attach_presenter) or by
    /// presenting through the presenter, the other by constructing a different device.
    #[error(
        "this device's surface is out with a Presenter; present through it, or return it \
         with Device::attach_presenter before rendering to Target::Surface"
    )]
    PresenterDetached,
    /// [`Presenter::present`](crate::present::Presenter::present) before any size was
    /// stated. A swapchain is configured for a window's size and this presenter has not
    /// been told one — by
    /// [`Presenter::resize`](crate::present::Presenter::resize), and not by a frame the
    /// device drew before the detach, because there was none.
    ///
    /// Refused rather than guessed: a size invented here configures a swapchain for a
    /// window nobody described (brief section 4.7).
    #[error("this presenter has no size; call Presenter::resize before presenting")]
    PresenterUnsized,
    /// A layer handed to [`Presenter::present`](crate::present::Presenter::present) that
    /// does not satisfy the contract. Nothing was acquired and nothing was presented.
    #[error("layer {index} was refused: {reason}")]
    LayerRefused {
        /// Which layer of the slice, in the order they were given.
        index: usize,
        /// What about it did not hold.
        reason: LayerProblem,
    },
    /// The surface could not provide a texture for this frame.
    #[error("the surface is not renderable right now: {reason:?}")]
    SurfaceUnavailable {
        /// What the surface reported.
        reason: SurfaceProblem,
    },
    /// A `Target::Texture` with the wrong format. The contract is `Rgba8Unorm` (brief section 3:
    /// the boundary format is 8-bit RGBA).
    #[error("target texture is {got:?}; the contract is Rgba8Unorm")]
    TextureFormat {
        /// The format the texture actually has.
        got: wgpu::TextureFormat,
    },
    /// A `Target::Texture` sized differently from the viewport.
    #[error(
        "target texture is {got_width}x{got_height}; the viewport says {need_width}x{need_height}"
    )]
    TextureSize {
        /// The texture's width.
        got_width: u32,
        /// The texture's height.
        got_height: u32,
        /// The viewport's width.
        need_width: u32,
        /// The viewport's height.
        need_height: u32,
    },
    /// A `Target::Texture` without `RENDER_ATTACHMENT` usage.
    #[error("target texture lacks RENDER_ATTACHMENT usage")]
    TextureUsage,
    /// A `Target::Texture` that is not a single-sampled 2D texture with one layer.
    #[error("target texture must be a single-sampled 2D texture with one array layer")]
    TextureShape,
    /// Reading results back from the device failed.
    #[error("reading back from the device failed: {detail}")]
    ReadbackFailed {
        /// What the map reported.
        detail: String,
    },
    /// The device was lost while waiting for the frame.
    #[error("the device was lost while waiting for the frame: {detail}")]
    DeviceLost {
        /// What the poll reported.
        detail: String,
    },
    /// A scene referenced an outline this device has not got — never uploaded,
    /// uploaded to a different device, or already released. Resource ids are
    /// device-scoped (brief section 2.2); a dangling one is a caller bug surfaced by name.
    #[error("the scene references outline {outline:?}, which is not resident on this device")]
    UnknownOutline {
        /// The identifier that was referenced.
        outline: raster_scene::OutlineId,
    },
    /// A scene referenced an image this device has not got — the same contract as
    /// [`RenderError::UnknownOutline`], per resource family.
    #[error("the scene references image {image:?}, which is not resident on this device")]
    UnknownImage {
        /// The identifier that was referenced.
        image: raster_scene::ImageId,
    },
    /// A scene referenced a colour ramp this device has not got.
    #[error("the scene references ramp {ramp:?}, which is not resident on this device")]
    UnknownRamp {
        /// The identifier that was referenced.
        ramp: raster_scene::RampId,
    },
    /// A scene referenced a mesh this device has not got.
    #[error("the scene references mesh {mesh:?}, which is not resident on this device")]
    UnknownMesh {
        /// The identifier that was referenced.
        mesh: raster_scene::MeshId,
    },
    /// A scene referenced a §7.10.5 program this device has not got — the same contract
    /// as [`RenderError::UnknownOutline`], per resource family.
    #[error("the scene references function {program:?}, which is not resident on this device")]
    UnknownFunction {
        /// The identifier that was referenced.
        program: raster_scene::FunctionId,
    },
    /// A [`Paint::Function`](raster_scene::Paint::Function) named a `Range` the program
    /// it references cannot fill, or one a clamp cannot be written against (ADR 0053).
    ///
    /// The program was admitted at upload; what fails here is the pairing of that program
    /// with *this* shading's `Range`, which is the one question about a function paint
    /// that cannot be answered until the two meet.
    /// [`Analysis::admits`](crate::function::Analysis::admits) is how a caller asks it
    /// before a frame.
    #[error(
        "the scene paints with §7.10.5 program {program:?} under a Range it cannot fill: {reason}"
    )]
    FunctionRangeRefused {
        /// The program the paint named.
        program: raster_scene::FunctionId,
        /// Which pairing failed.
        reason: crate::function::FunctionRefusal,
    },
    /// A pipeline this frame needs could not be built. The frame is refused rather
    /// than drawn without the pass that pipeline was for — a page missing its blit is
    /// exactly the plausible-looking wrong page brief section 5 has a name for.
    #[error("a pipeline this frame needs could not be built: {reason}")]
    PipelineUnavailable {
        /// Which module or pipeline, and what the adapter said.
        #[from]
        reason: PipelineProblem,
    },
    /// [`Frame::into_raster`](crate::frame::Frame::into_raster) on a frame rendered
    /// to a `Surface` or `Texture` target: those pixels are already where the caller
    /// asked.
    #[error("this frame was rendered to a Surface or Texture target and carries no raster")]
    NotAReadbackFrame,
}
