//! The vocabulary a scene is written in: one command per mark, and the four
//! definitions a command may point at.
//!
//! Nothing here validates and nothing here draws — these types are what a
//! [`Scene`](super::Scene) *is*, which is why they carry the clause citations rather
//! than the builder that checks them or the device that executes them. ISO 32000-2
//! §11.4 for a group, §11.5 for a soft mask, §8.5.4 for a clip chain.
//!
//! The enum is exhaustive on purpose (see [`Command`]): a device that forgets a new
//! command fails to compile. That promise is a property of this module's shape, so it
//! is stated where the shape is.

use crate::blend::{BlendMode, Compose, FillRule};
use crate::geom::{Affine, Point, Rect};
use crate::ids::ClipId;
use crate::ids::{ImageId, MaskId, OutlineId};
use crate::mask::{MaskKind, Transfer};
use crate::paint::{Color, LineCap, Paint, Stroke};

/// How an image's samples map to pixels for one placement — the caller's
/// already-taken decision (brief section 4.5), never re-taken here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFilter {
    /// Nearest sample: §8.9.5.3's default (`/Interpolate` false), and what three
    /// reference renderers draw for a magnified image.
    Nearest,
    /// Linear interpolation: `/Interpolate` true, or a placement the caller decided
    /// to smooth.
    Linear,
    /// The encode resolves the filter — and the caller's documented area-averaging
    /// reduction for minification — per placement, from `/Interpolate` and the device
    /// extent the viewport gives the image (ADR 0089; the caller's ADR 0706).
    ///
    /// This is the brief section 4.5 amendment pattern a third time: the decision is
    /// resolution-dependent by nature, so a scene that carried its answer was true at
    /// exactly one viewport. With the flag crossing instead, an image command is true
    /// at every viewport and the caller's page-space scenes survive zooming a page
    /// with pictures on it.
    Auto {
        /// ISO 32000-2 §8.9.5.3's `/Interpolate`, as the document stated it.
        interpolate: bool,
    },
}

/// The deepest a group may nest. The brief's section 1.1 bounds the caller's display list at
/// 16, so a deeper scene means something upstream went wrong, and the builder refuses
/// it rather than letting a device discover it mid-frame.
pub const MAX_GROUP_DEPTH: usize = 16;

/// What a transparency group is composited with once its content is complete
/// (ISO 32000-2 §11.4.4, §11.4.5): the group's elements draw onto the backdrop
/// [`GroupSpec::isolated`] names, and the finished group is painted exactly once under
/// these parameters.
///
/// [`GroupSpec::isolated`] is Table 145's `/I`, and it is the one entry whose default —
/// `true` — is the behaviour every rasterising library offers. See its documentation
/// for what `false` costs a backend and for the two conditions a scene must meet
/// before the builder will accept it (ADR 0019).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupSpec {
    /// The group's constant alpha, `0..=1`.
    ///
    /// §11.6.4.4's nonstroking alpha constant, which "shall also be applied when
    /// painting a transparency group's results onto its backdrop", in the range
    /// §11.3.7.2 states for every shape and opacity input: "values in the range 0.0 to
    /// 1.0 (inclusive), with a default value of 1.0".
    pub alpha: f32,
    /// How the finished group combines with its backdrop (§11.3.5).
    pub blend: BlendMode,
    /// Active clip for the composited group, or `None` for unclipped.
    pub clip: Option<ClipId>,
    /// Whether the group is a knockout group (§11.4.6): each element composites with
    /// the group's initial backdrop rather than with the stack of preceding elements.
    pub knockout: bool,
    /// Soft mask applied to the composited group, or `None` (§11.6.4.3).
    pub mask: Option<MaskId>,
    /// How the finished group combines with its backdrop, for the one case where
    /// [`BlendMode`] cannot say it: §11.4.6's two stages (ADR 0033).
    ///
    /// [`Compose::SrcOver`] is the ordinary group and what every other entry of this
    /// struct assumes. [`Compose::DestOut`] and [`Compose::Plus`] write the clause's
    /// second stage — `P' = (1 − f) × P + S` — with a *group* as the source of each
    /// half, which is what §11.6.4.2 forces for a knockout element that is itself a
    /// group, on §11.3.7.2's definition of a group's shape:
    ///
    /// > The shape of a group object shall be the union […] of the shapes of the objects
    /// > it contains.
    ///
    /// A caller states the erase half as the same group drawn opaque, so its alpha *is*
    /// its shape, and the deposit half as the group itself. [`Compose::Src`] is refused
    /// here: an element whose shape is its coverage is what [`GroupSpec::knockout`]
    /// already means.
    ///
    /// [`Compose::DestOver`] and [`Compose::DestOverIn`] composite the finished group under
    /// ISO 32000-2 §11.7.4.3's special overprinting blend mode, which is how a caller states
    /// that mode for a mark with no operator of its own — a stroke or an image — as an
    /// isolated group holding the mark alone: onto a transparent backdrop the group *is*
    /// the mark, so compositing it is compositing the mark. The group's own blend must be
    /// Normal and it must be isolated
    /// ([`SceneError::OverprintComposeUnsupported`](crate::error::SceneError::OverprintComposeUnsupported)).
    pub compose: Compose,
    /// The caller's statement that the alpha the elements accumulate **is** the group's shape
    /// (ISO 32000-2 §11.4.4's `f` beside its `α`), so that the clip at its composite is
    /// intersected with it as §8.5.4 has it rather than multiplied in (the caller's ADR 11744).
    ///
    /// `false` states nothing: the encoder then takes the intersection where it can see that
    /// every opacity inside is 1, and the product elsewhere. A caller that holds the document
    /// can see more of it — an image or a ramp that is opaque, and §11.6.4.3's alpha source,
    /// under which a constant alpha and a soft mask *are* shape. It is a claim about the
    /// elements alone: [`GroupSpec::alpha`] and [`GroupSpec::mask`] weigh the finished group
    /// either way. Under Normal it is not read for a group that is not
    /// [`isolated`](GroupSpec::isolated), whose raster's alpha is its backdrop's too.
    ///
    /// **A wrong claim paints a translucent group at more than its alpha along its clip's
    /// edge**, and nothing here can find it.
    pub alpha_is_shape: bool,
    /// What the elements composite **onto** (ISO 32000-2 §11.4.5, §11.4.4).
    ///
    /// `true` is §11.4.5's isolated group, which is what a layer in any rasterising
    /// library is:
    ///
    /// > An isolated group is one whose elements shall be composited onto a fully
    /// > transparent initial backdrop rather than onto the group's backdrop.
    ///
    /// `false` is §11.4.4's own model: the elements composite onto the backdrop the
    /// group is being painted over, and the Result step then takes that backdrop's
    /// contribution out again so it is counted once (its NOTE 3 — "Essentially, these
    /// formulas remove the contribution of the group backdrop from the computed
    /// results"). The two differ only where an element **blends**, which §11.4.4's
    /// NOTE 2 gives as the whole reason both kinds exist.
    ///
    /// # Two constructions, and the two conditions the builder enforces
    ///
    /// §11.4.4's removal divides by Table 140's *group alpha* — the elements' own
    /// accumulated alpha, "excluding the initial backdrop" — which is not the alpha a
    /// premultiplied raster holds. Under the **Normal** blend function the quantity the
    /// removal divides out is multiplied straight back in when the group's result is
    /// composited with that same backdrop. Writing `B` for the backdrop, `E(B)` for the
    /// elements composited onto it — both premultiplied — and `w` for
    /// [`GroupSpec::alpha`] times the group's soft mask and clip at the pixel, the two
    /// steps together are
    ///
    /// ```text
    /// result = (1 − w) × B + w × E(B)
    /// ```
    ///
    /// Checked against transcriptions of §11.4.4's recurrence, its Result step and
    /// §11.3.6's composite over 200 000 random inputs: worst deviation 5.6 × 10⁻¹⁶
    /// (`raster-gpu/tests/non_isolated_groups.rs`, which is that transcription).
    ///
    /// Under **any other** blend function nothing cancels, and the group's own colour
    /// `C` is needed as the clause states it. It follows from the group alpha `αg`
    /// alone: the Result step's `C = Cn + (Cn − C0) × (α0/αg − α0)`, multiplied through
    /// by `αg` with `αn = Union(α0, αg)`, is the premultiplied
    ///
    /// ```text
    /// αg × C = E(B) − (1 − αg) × B
    /// ```
    ///
    /// — NOTE 3's "essentially the reverse of compositing with the Normal blend mode",
    /// stated exactly. `αg` is what NOTE 4's second set of accumulators holds, and a
    /// device keeps it by drawing the elements a second time onto transparency: §11.3.7.3
    /// accumulates alpha by the union whatever the blend mode, so that second raster's
    /// alpha *is* the group alpha. `raster-gpu/tests/non_isolated_blended_groups.rs`
    /// holds both halves against the clause.
    ///
    /// What neither construction survives is a knockout group, whose elements composite
    /// with the initial backdrop rather than with each other, so seeding that backdrop
    /// into the accumulating buffer describes neither model. So a non-isolated group is
    /// accepted only where [`GroupSpec::knockout`] is `false` and no enclosing group is
    /// a knockout group; anything else is a
    /// [`SceneError::NonIsolatedGroupUnsupported`](crate::error::SceneError::NonIsolatedGroupUnsupported),
    /// refused at the builder rather than approximated at the device (section 5 of the brief).
    pub isolated: bool,
}

/// One soft mask: a transparency group plus the reduction that turns its pixels into
/// mask values (ISO 32000-2 §11.5; [`crate::mask`] carries the clause text).
///
/// A mask may only reference masks defined before it, which the builder enforces —
/// so mask dependencies are acyclic by construction, the same way clip chains are.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskDef {
    /// Which of §11.5's two rules reduces the rendered group.
    pub kind: MaskKind,
    /// §11.6.5.1's `/TR` as a 256-entry table, or `None` for the identity.
    pub transfer: Option<Transfer>,
    /// The mask group's content, drawn onto transparency at device resolution.
    pub commands: Vec<Command>,
}

/// One clip region: an outline, a rule, and an optional parent, so that a chain is an
/// intersection (section 4.7 of the brief). An **empty clip admits nothing**, which is a
/// different thing from an absent clip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipDef {
    /// The clipping outline, uploaded to the device the scene will render on.
    pub outline: OutlineId,
    /// The clip's absolute transform.
    pub transform: Affine,
    /// Which points the outline admits.
    pub rule: FillRule,
    /// The chain's next link: this clip intersected with its parent, recursively.
    pub parent: Option<ClipId>,
}

/// One drawing command, carrying its own absolute transform.
///
/// Nothing is inherited from a position in the list (section 1.1 of the brief), which is what
/// lets a device reorder and parallelise without the result changing (brief section 4.6). `Group` is
/// the one nested command, bounded at [`MAX_GROUP_DEPTH`].
///
/// The enum is exhaustive on purpose, and milestones extend it breakingly: a device
/// that forgets to handle a new command must fail to compile, not fall through a
/// wildcard arm. M6 adds the soft-mask reference to the drawing variants; M7 adds
/// `Image`.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Fill an axis-aligned rectangle with a solid colour, compositing with
    /// `BlendMode::Normal` over what is below.
    ///
    /// Not a special case of a path fill: brief section 6.4. A rectangle is exact analytic coverage
    /// in a fragment shader — no tiling, no binning, no edge list — and it is what
    /// rules, backgrounds, underlines, table cells and *most clips* are. M3 extends it
    /// with clip state.
    Rect {
        /// The rectangle, in the scene's own coordinate space.
        rect: Rect,
        /// The command's absolute transform.
        transform: Affine,
        /// Solid device-RGB colour with straight alpha.
        color: Color,
        /// Active clip, or `None` for unclipped. An empty clip admits nothing.
        clip: Option<ClipId>,
        /// Active soft mask, or `None` (§11.5.1 calls a soft mask a *soft clip*,
        /// which is why it travels beside the clip).
        mask: Option<MaskId>,
    },
    /// Fill an uploaded outline (ISO 32000-2 §8.5.3.3's two rules, §11.3 for the
    /// compositing). Drawable once the glyph and path lanes exist (M4/M5).
    Fill {
        /// The outline, uploaded once and referenced per occurrence (brief section 2.2).
        outline: OutlineId,
        /// The command's absolute transform.
        transform: Affine,
        /// Which points are inside (§8.5.3.3).
        rule: FillRule,
        /// How the interior is painted.
        paint: Paint,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// How the result combines with the backdrop (§11.3.5).
        blend: BlendMode,
        /// The compositing behaviour — brief section 4.1's coverage-modulated source is the second
        /// variant and the reason the field exists, and §11.7.4.3's special overprinting
        /// blend mode ([`Compose::DestOver`], [`Compose::DestOverIn`]) the last two.
        compose: Compose,
        /// Active soft mask, or `None`.
        mask: Option<MaskId>,
    },
    /// Stroke an uploaded outline (§8.4.3). Drawable once the path lane exists (M5).
    Stroke {
        /// The outline to stroke.
        outline: OutlineId,
        /// The command's absolute transform.
        transform: Affine,
        /// Width, caps, joins — resolved upstream where brief section 4.5 says so.
        stroke: Stroke,
        /// How the stroke is painted.
        paint: Paint,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// How the result combines with the backdrop (§11.3.5).
        blend: BlendMode,
        /// Active soft mask, or `None`.
        mask: Option<MaskId>,
    },
    /// Stroke one straight line segment with a solid colour under `BlendMode::Normal`
    /// (ISO 32000-2 §8.4.3), holding no uploaded outline.
    ///
    /// The command a page's one-segment strokes are written as when nothing about them
    /// needs a general outline: two points, a width and a cap. §8.4.3.3's cap is the
    /// only shape decision a single open segment has — it has no join (§8.4.3.4 applies
    /// where "consecutive segments of a path connect") and no dash (dashing is the
    /// caller's, brief section 4.5) — so the mark is wholly stated by these fields, and
    /// a device can compute its area in a pixel in closed form rather than upload,
    /// flatten and expand an outline for it (`raster/doc/adr/0097`). A page drawn as
    /// millions of such marks then holds millions of these and no outline at all.
    ///
    /// `from` and `to` differ unless `cap` is [`LineCap::Round`]: a zero-length subpath is
    /// §8.5.3.2's degenerate case, which the caller settles before a scene is built (brief
    /// section 4.5), and a round one is the caller's answer already — the clause's filled
    /// circle, which is this set at length zero (viewer ADR 1857).
    Line {
        /// Where the segment starts, in the command's own space.
        from: Point,
        /// Where it ends, in the same space.
        to: Point,
        /// The command's absolute transform.
        transform: Affine,
        /// The width in the command's own space, resolved per placement exactly as
        /// [`Stroke::width`] is (ADR 0085): zero is §8.4.3.2's thinnest line.
        width: f32,
        /// §10.7.5's automatic stroke adjustment, as [`Stroke::adjust`].
        adjust: bool,
        /// How both open ends are finished (§8.4.3.3).
        cap: LineCap,
        /// Solid device-RGB colour with straight alpha.
        color: Color,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// Active soft mask, or `None`.
        mask: Option<MaskId>,
    },
    /// Draw a decoded image into the unit square (ISO 32000-2 §8.9.4: the image's
    /// top row sits at y = 1 of the unit square; the transform carries everything
    /// else, including PDF's y-up flip).
    Image {
        /// The uploaded image.
        image: ImageId,
        /// Maps the unit square into the scene's space.
        transform: Affine,
        /// Constant alpha applied on top of the image's own, `0..=1`.
        alpha: f32,
        /// The **resolved** filtering decision for this placement — brief section 4.5's
        /// `/Interpolate` and the area-averaging departure are settled upstream,
        /// per placement, which is why this sits on the command and not on the
        /// uploaded resource (integration note 1).
        filter: ImageFilter,
        /// Active clip, or `None`.
        clip: Option<ClipId>,
        /// How the result combines with the backdrop (§11.3.5).
        blend: BlendMode,
        /// Active soft mask, or `None`.
        mask: Option<MaskId>,
    },
    /// A transparency group (§11.4): the nested commands draw onto transparency, and
    /// the finished group is painted once under its spec. Drawable at M6.
    Group {
        /// How the finished group is composited.
        spec: GroupSpec,
        /// The group's content, in order.
        commands: Vec<Command>,
    },
}
