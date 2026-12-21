//! The resolved drawing command buffer.

use std::collections::BTreeMap;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

#[cfg(not(miri))]
use rayon::iter::{IntoParallelIterator as _, ParallelIterator as _};

use crate::geom::{Path, Point, Rect, Size, Transform};
use crate::paint::{BlendMode, FillRule, ImageSource, Paint, Stroke};
use crate::soft_mask::{SoftMask, SoftMaskId};

/// Identifies a clip region within a [`DisplayList`].
///
/// Clips are stored once and referenced by index because PDF clip state is
/// hierarchical and long-lived: a single clip commonly applies to thousands of
/// consecutive commands. Referencing avoids duplicating the path geometry per
/// command, and lets a backend recognise that a run of commands shares a clip and
/// so needs the clip mask rasterised only once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(u32);

impl ClipId {
    /// Creates an identifier for the clip at `index`.
    ///
    /// Only [`DisplayList::add_clip`] should mint one — it is what keeps the table and the
    /// identifiers in step, and it is what deduplicates a region already there. This exists,
    /// as [`SoftMaskId::new`] does, for the two callers that are handed a *table* and have to
    /// name entries in it: a backend's tests, and a decoder rebuilding a list that crossed a
    /// process boundary. Neither is minting an identifier so much as reading one back.
    #[must_use]
    pub fn new(index: u32) -> Self {
        Self(index)
    }

    /// Returns the index this identifier refers to.
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// The blending colour space of its own that one group's elements composite in, as the
/// conversion out of it (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.7.2 states what a group's own colour space means for the marks inside it:
///
/// > If the colour space of a graphics object within the group is not equivalent to the
/// > group's blending colour space, then it shall be converted to the group's colour space ,
/// > and all blending and compositing computations shall be done in that space (see 11.3.4,
/// > "Blending colour space"). The resulting colours shall then be interpreted in the
/// > group's colour space when the group is subsequently composited with its backdrop.
///
/// The same construction that draws §11.4.7's page group applies one scope down, in one of
/// three shapes, and what each resolves *into* is what the parent composites in: the device's
/// three components where the parent composites on the device, and otherwise the parent's own
/// channels, with §11.6.6's conversion into the parent — "\[i]f colour conversion needs to take
/// place in order to composite the group into its parent" — composed onto the group's own
/// conversion out by `pdf-model` before the list is built. A backend resolves one grid, curve
/// or cube per group and never learns which of the two it was handed.
///
/// - **Four components** ([`crate::blending`]): the group's elements are interpreted twice,
///   once carrying the additive complements of cyan, magenta and yellow —
///   [`Command::Group`]'s own `commands` — and once carrying the complement of black, which
///   is [`GroupBlending::FourComponents`]'s `black`. A backend composites each list onto
///   §11.4.5's transparent backdrop, resolves the pair through the space with
///   [`crate::blending::resolve`], and only then paints the result onto the parent.
/// - **One component through a curve** ([`crate::blending::GreyCurve`]): the elements are
///   interpreted once, each colour painted as its component in every channel, and a backend
///   composites the one list and resolves it through [`crate::blending::resolve_grey`]
///   before painting it. A `DeviceGray` group needs neither, because its component *is* the
///   channel (§10.4.2.2), and `pdf-model` builds no `GroupBlending` for it.
/// - **Three components through a cube** ([`crate::blending::ColourCube`]): the elements are
///   interpreted once, each colour painted as the space's three components, and a backend
///   composites the one list and resolves it through [`crate::blending::resolve_cube`]
///   before painting it. A `DeviceRGB` group needs none of this either, because its
///   components are the channels.
///
/// Either way the resolution runs before the group is painted, which is exactly where
/// §11.7.2's second sentence puts the interpretation of the group's accumulated colour.
///
/// The two lists of the four-component shape are two interpretations of one content stream
/// and differ only in what a colour resolved to; their geometry, clips, blend modes and
/// nesting are identical by construction, and `pdf-model` verifies that before pairing them.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupBlending {
    /// A space of four components: the conversion out, and the same elements drawn in the
    /// black component of the space.
    FourComponents {
        /// The conversion out of the group's four components, applied to the composited pair
        /// before the group is painted onto its parent.
        space: crate::blending::BlendingSpace,
        /// The same elements, drawn in the black component of the space.
        black: Vec<Command>,
    },
    /// A space of one component that reaches the device through a curve — `CalGray`, or an
    /// `ICCBased` 'GRAY' profile — applied to the composited elements before the group is
    /// painted onto its parent.
    OneComponent {
        /// The conversion out of the group's component.
        curve: crate::blending::GreyCurve,
    },
    /// A space of three components that reaches the device through curves and a matrix or
    /// a table — `CalRGB`, or an `ICCBased` 'RGB ' profile — applied to the composited
    /// elements before the group is painted onto its parent.
    ThreeComponents {
        /// The conversion out of the group's three components.
        cube: crate::blending::ColourCube,
    },
}

impl GroupBlending {
    /// The elements drawn in the space's black component, where the space has four.
    #[must_use]
    pub fn black(&self) -> Option<&[Command]> {
        match self {
            Self::FourComponents { black, .. } => Some(black),
            Self::OneComponent { .. } | Self::ThreeComponents { .. } => None,
        }
    }
}

/// A clip region: an intersected path, optionally nested inside another clip.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    /// The clipping path, in the coordinate space given by `transform`.
    ///
    /// **An empty path is a region that admits nothing**, not an absent clip — see
    /// [`Clip::admits_nothing`].
    pub path: Path,
    /// Transform mapping `path` into page space.
    pub transform: Transform,
    /// How the interior of `path` is determined.
    pub fill_rule: FillRule,
    /// The enclosing clip, if any. Effective clip is the intersection of the chain.
    pub parent: Option<ClipId>,
}

impl Clip {
    /// Whether this clip admits no pixel at all, ISO 32000-2 §8.5.4 with §8.5.3.3.1.
    ///
    /// §8.5.4 defines a clip by the area a fill would cover — "the same area that would be
    /// filled by the `f` operator" — and §8.5.3.3.1 says a path whose last subpath is a
    /// single-point open one "shall be disregarded and not considered to be part of the
    /// path". A path that is *only* such a subpath therefore encloses nothing, and
    /// intersecting the current clip with nothing leaves nothing: every command inside it
    /// marks no pixel.
    ///
    /// It is stated here rather than in each backend because the two would answer it
    /// differently and neither answer would be visible: `tiny-skia` refuses an empty path
    /// outright, which failed the whole page, and `kurbo` clips to an empty region, which
    /// happens to be right for a reason nobody wrote down. That is trap 2 exactly.
    ///
    /// `issue9017_reduced.pdf` is the corpus document that states one — `568.938 673.022 m
    /// W n`, wrapped around a shading that all three reference renderers leave undrawn.
    #[must_use]
    pub fn admits_nothing(&self) -> bool {
        self.path.is_empty()
    }
}

/// One drawing operation, with all graphics state resolved.
///
/// Every variant carries its own absolute `transform` and `clip`, so commands are
/// independent of one another and of any ordering-dependent state. That
/// independence is what allows a backend to reorder or parallelise them.
///
/// # Geometry is shared, not copied
///
/// Paths are held behind an `Arc`. A page of text is mostly the same few dozen glyph
/// outlines repeated, and `pdf-font` already hands them out shared, so copying one into
/// every command duplicated the same segments hundreds of times: 3005 fill commands on a
/// dense specification page carried 101 320 path segments between them. Sharing costs an
/// atomic refcount and keeps the list `Send + Sync`, so the property below still holds.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// Fills the interior of a path.
    Fill {
        /// Geometry to fill.
        ///
        /// Shared rather than owned because glyphs dominate a text page and every
        /// occurrence of a letter is the same outline. Copying it per occurrence meant
        /// 101 320 path segments duplicated on one dense specification page; see the
        /// note on [`Command`].
        path: Arc<Path>,
        /// Transform mapping `path` into page space.
        transform: Transform,
        /// How the interior is determined.
        fill_rule: FillRule,
        /// How the interior is painted.
        paint: Paint,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// Active soft mask, or `None` for none.
        ///
        /// §11.5.1's NOTE 2 calls a soft mask a *soft clip* — "a hard clip can be
        /// represented as a soft clip having shape values of 1.0 inside and 0.0 outside the
        /// clipping path" — which is why it is referenced beside the clip and resolved the
        /// same way.
        mask: Option<SoftMaskId>,
        /// How the result combines with the backdrop.
        blend: BlendMode,
    },
    /// Draws a decoded image into the unit square.
    ///
    /// PDF images occupy the unit square in user space, with the image's *top* row at
    /// y = 1: the transform carries everything else, including the flip that PDF's y-up
    /// space requires. Keeping that convention here rather than baking a flip into the
    /// samples means the image data is exactly what the file contained.
    Image {
        /// Where the samples come from.
        ///
        /// Usually [`ImageSource::Decoded`], which is the raster on the grid the file states.
        /// An image whose grid is not settled until the device scale is — §11.6.5.2's
        /// soft-mask image on a grid of its own is the case this exists for — arrives as
        /// [`ImageSource::AtDeviceScale`] and is produced by the backend at the resolution it
        /// is about to draw at.
        image: ImageSource,
        /// Transform mapping the unit square into page space.
        transform: Transform,
        /// Constant alpha applied on top of the image's own, in `0.0..=1.0`.
        alpha: f32,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// Active soft mask, or `None` for none.
        ///
        /// §11.6.4.3 makes an image's own mask supersede this one — "\[e]ither form of mask
        /// in the image dictionary shall override, for this image object only, the current
        /// soft mask in the graphics state" — so an image carrying an `/SMask` or a `/Mask`
        /// arrives here with `None` however the graphics state was left.
        mask: Option<SoftMaskId>,
        /// How the result combines with the backdrop.
        blend: BlendMode,
    },
    /// Composites a nested sequence of commands as a single object (§11.4).
    ///
    /// ISO 32000-2 §11.4.1: a transparency group is "a sequence of consecutive objects in
    /// a transparency stack that shall be collected together and composited to produce a
    /// single colour, shape, and opacity at each point", and
    ///
    /// > The result shall then be treated as if it were a single object for subsequent
    /// > compositing operations.
    ///
    /// That is the whole of what this command asks a backend for: draw `commands` onto the
    /// backdrop `isolated` names, then paint the result once, under `alpha` and
    /// `blend`.
    ///
    /// # Why knockout is a flag
    ///
    /// The two models differ in the *elements'* compositing and no rewriting of the element
    /// list can express it: see `knockout`.
    Group {
        /// The group's elements, in painting order.
        ///
        /// [`ClipId`]s inside refer to the enclosing [`DisplayList`], not to a table of
        /// their own: a group's elements are clipped by chains that begin outside it, so
        /// one table is what keeps a chain expressible.
        commands: Vec<Command>,
        /// Constant alpha applied to the composited group, in `0.0..=1.0`.
        ///
        /// §11.6.6 initialises the alpha constants to 1.0 *inside* a group precisely so
        /// that this one is applied once, here, rather than to each element as well.
        alpha: f32,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// Soft mask applied to the composited group, or `None` for none.
        ///
        /// The mask in force at the `Do`, not inside the group: §11.6.6 initialises "the
        /// current soft mask to None " for the group's own content, for the same reason it
        /// initialises the alpha constants — the mask belongs to the group as an object.
        mask: Option<SoftMaskId>,
        /// How the composited group combines with its backdrop.
        blend: BlendMode,
        /// What the elements are composited *onto* (§11.4.5, §11.4.4).
        ///
        /// `true` is §11.4.5's isolated group, which is what a layer in any rasterising
        /// library is:
        ///
        /// > An isolated group is one whose elements shall be composited onto a fully
        /// > transparent initial backdrop rather than onto the group's backdrop.
        ///
        /// `false` is §11.4.4's own model, where the elements composite onto the backdrop
        /// the group is being painted over and the backdrop's contribution is then taken
        /// out again (its NOTE 3: "Essentially, these formulas remove the contribution of
        /// the group backdrop from the computed results."). It matters only where an
        /// element *blends*, which is what §11.4.4's NOTE 2 gives as the whole reason the
        /// two kinds of group exist — with every element painting Normal the backdrop is
        /// composited in and removed again exactly, and the two models are the same page.
        ///
        /// # What a backend must do for `false`, and why it needs no second alpha
        ///
        /// §11.4.4's removal divides by Table 140's *group alpha* — the elements' own
        /// accumulated alpha, "excluding the initial backdrop" — which is not the alpha a
        /// raster of premultiplied samples holds. NOTE 4 is the clause's own advice:
        ///
        /// > For shape and alpha, backdrop removal can be accomplished by maintaining two
        /// > sets of variables to hold the accumulated values.
        ///
        /// **Under [`BlendMode::Normal`] a rasteriser needs only one set**, because the
        /// quantity the removal divides out is multiplied straight back in when the group's
        /// result is composited with that same backdrop under §11.3.3. Writing `B` for the
        /// backdrop and `E(B)` for the elements composited onto it, both premultiplied, and
        /// `w` for `alpha` times [`Self::mask`] at the pixel, the two steps together
        /// are
        ///
        /// ```text
        /// result = (1 − w) × B + w × E(B)
        /// ```
        ///
        /// — an ordinary interpolation, exact for every backdrop alpha and every blend mode
        /// *inside* the group. ADR 0237 has the derivation; `w = 1` reduces it to `E(B)`,
        /// which is NOTE 5's flattening, and that is the case `pdf-model` never builds a
        /// group for at all.
        ///
        /// **Under any other mode the second set is owed, and it is a second run of the
        /// elements.** The step that cancels is §11.3.3 with the Normal blend function; under
        /// any other the group's own colour is needed and with it the group alpha, and the
        /// identity above is false — 0.60 of full scale apart at its worst over random
        /// inputs. So a backend handed `false` beside a non-Normal [`Self::blend`] runs
        /// `commands` a second time onto transparency, whose accumulated alpha *is* Table
        /// 140's group alpha — §11.4.8's recurrence for shape and alpha reads no colour, so
        /// it is the same number whatever backdrop the first run used — performs NOTE 3's
        /// removal with it, and composites the result once as one object. `render-cpu` does
        /// exactly that (`blend::remove_backdrop`, ADR 1107); a backend that cannot shall
        /// refuse by name rather than substitute §11.4.5's transparent backdrop.
        ///
        /// # What is guaranteed
        ///
        /// `pdf-model` emits `false` only where no enclosing group is a knockout group, and
        /// reports the groups it therefore cannot draw. A backend may rely on that and
        /// should refuse rather than approximate if handed anything else.
        ///
        /// `false` **with `knockout` set** is §11.4.6's non-isolated knockout
        /// group, whose initial backdrop is the group's own — see `knockout` for
        /// what that asks of a backend and what `pdf-model` guarantees about its elements.
        isolated: bool,
        /// Whether the elements knock each other out (§11.4.6).
        ///
        /// > In a knockout group, each individual element shall be composited with the
        /// > group's initial backdrop rather than with the stack of preceding elements in
        /// > the group.
        ///
        /// The backdrop this command composites onto is transparent, so compositing an
        /// element with it yields the element itself — and the group's accumulated result
        /// is then "replaced by only a fraction of the result", the fraction being the
        /// element's *shape*. For a rasteriser that fraction is usually the coverage the
        /// element is drawn with, so such an element is Porter-Duff Source modulated by
        /// coverage, and its own blend mode has a transparent backdrop to blend against and
        /// therefore no effect.
        ///
        /// # What a backend may assume, and who guarantees it
        ///
        /// The clause is explicit that shape and opacity are different quantities:
        ///
        /// > The existence of the knockout feature is the main reason for maintaining a
        /// > separate shape value rather than only a single alpha that combines shape and
        /// > opacity.
        ///
        /// A raster of premultiplied samples carries only the one, so an element whose
        /// shape is *not* its coverage arrives as [`Command::Shaped`], which states the two
        /// separately. Every other element of a knockout group has a shape a backend can
        /// read off the coverage it draws with, and `pdf-model` guarantees that: it emits
        /// this flag only where every element is one or the other, and reports the groups
        /// where a shape cannot be stated at all.
        ///
        /// # A non-isolated knockout group, where the two backdrops differ
        ///
        /// With `isolated` `false` beside this flag, the initial backdrop every
        /// element composites with is **the group's own backdrop** rather than
        /// transparency — "\[a] non-isolated knockout group composites its topmost enclosing
        /// element with the group's backdrop" — and the staged reading above no longer
        /// holds, because an element's blend mode now has that backdrop to blend against.
        /// §11.4.6's two stages per element `i`, in premultiplied form with `B` the
        /// initial backdrop, `P` the accumulation (which starts at `B`), `fᵢ` the
        /// element's shape and `Eᵢ(B)` the element composited onto `B`, are
        ///
        /// ```text
        /// Pᵢ = (1 − fᵢ) × Pᵢ₋₁ + fᵢ × Eᵢ(B)
        /// ```
        ///
        /// so a backend has to retain `B` beside the accumulation and composite each
        /// element against it in a scratch of its own. `pdf-model` emits the combination
        /// only where **every** element is a [`Command::Shaped`] (the per-pixel `fᵢ` has
        /// to come from somewhere) and no enclosing group is an *isolated* knockout group.
        /// [`Self::blend`] may be any mode: under Normal the non-isolated collapse above
        /// applies unchanged, and under another the accumulation is taken through
        /// §11.4.4's result step with Table 140's group alpha — §11.4.8's knockout stage
        /// b) run again onto transparency — and composited once under the mode, which is
        /// what `render-cpu` does (ADR 1305). A backend that cannot retain the backdrop
        /// refuses the combination rather than substituting either backdrop for the other.
        knockout: bool,
        /// Whether the raster this group accumulates carries Table 139's shape `f` as well as
        /// its alpha `α` (ISO 32000-2 §11.4.4, §11.3.7.1).
        ///
        /// # Why a group has two numbers per pixel and a raster has one
        ///
        /// §11.4.4's group compositing function returns three things, and Table 139 names two
        /// of them separately: a computed *shape* `f`, which is used as the object shape when
        /// the group is treated as an object, and a computed *alpha* `α`, used as its object
        /// alpha. A buffer of premultiplied samples holds the second and not the first. §11.3.7.1
        /// gives the relation between them — alpha is "the product of shape and opacity" — so
        /// the two coincide exactly where the group's opacity is 1.0 at every point, and
        /// §11.6.4.2 says where that is:
        ///
        /// > All elementary objects shall have an intrinsic opacity q j of 1.0 everywhere. Any
        /// > desired opacity less than 1.0 shall be applied by means of an opacity mask or
        /// > constant
        ///
        /// So this is `true` for a group nothing inside which states §11.6.4.3's mask or
        /// §11.6.4.4's constant *as opacity* — which is what §11.6.4.3's NOTE 1 `/AIS` flag
        /// decides, and why `pdf-model` rather than a backend answers it: the display list
        /// holds a translucent colour, not the reason it is translucent.
        ///
        /// # What it is for
        ///
        /// §8.5.4 constrains a group's shape by the clip at its blit as well as by the clips
        /// its elements were painted under — the shape being, in that subclause's own words,
        /// the union of the shapes of the group's constituent objects — and §10.7.4 makes that
        /// influence an intersection of
        /// sets rather than a product. A backend that composites `α × C` where the clause asks
        /// for `min(f, C) × q` paints a group's own boundary pixel at the square of its
        /// coverage; with this flag set, `α` *is* `f` and the intersection is expressible
        /// without a second channel. Where it is `false` a backend has no `f` and the product
        /// is what it can state.
        ///
        /// A backend may treat it as `false` at any time — it enables an exact composition
        /// rather than licensing anything — and `pdf-model` answers `false` wherever it cannot
        /// prove the equality, which is any element whose own shape it declines to state.
        /// **§11.4.6's knockout is not one of those and was until ADR 0554**: that clause
        /// applies its recurrence to shape and to alpha alike, so the equality survives a
        /// knockout stage exactly as it survives §11.3.7.3's union.
        ///
        /// It says nothing about `isolated`, deliberately. A non-isolated group's
        /// buffer starts as a copy of its backdrop, so the alpha in it is not the group's own
        /// shape whatever this flag says — a fact about the *buffer* rather than about the
        /// commands, and one every backend that reads this flag tests for itself.
        alpha_is_shape: bool,
        /// The blending colour space of its own this group's elements composite in, as the
        /// conversion out of it, or `None` for a group composited in the space its parent
        /// already composites in (§11.6.6, §11.7.2). See [`GroupBlending`].
        ///
        /// `pdf-model` emits `Some` only for an isolated group, because §11.6.6 gives a
        /// `/CS` effect for isolated groups alone — "\[f]or non-isolated groups, or if no
        /// group colour space is specified, the group colour space shall be inherited from
        /// the parent group or page". A backend that cannot composite the elements and
        /// resolve them must refuse the command: the colours the lists hold are ink
        /// complements or a curve's components, and drawing a list alone paints the page
        /// in them.
        blending: Option<Box<GroupBlending>>,
    },
    /// An object of a knockout group whose shape is not the coverage it is drawn with
    /// (ISO 32000-2 §11.4.6, §11.6.4.2).
    ///
    /// # Why the display list says this twice
    ///
    /// §11.6.4.2 gives an object's *shape* from its geometry alone — for a path "the shape
    /// shall always be 1.0 inside and 0.0 outside the path" — while a soft mask and the
    /// constant alpha are *opacity*, §11.6.4.3 and §11.6.4.4. §11.6.4.3:
    ///
    /// > The mask may serve as a source of either shape … or opacity … values, depending on
    /// > the setting of the alpha source parameter in the graphics state (see 8.4,
    /// > "Graphics state").
    ///
    /// Everywhere except §11.4.6 the two quantities are only ever multiplied together, and
    /// one alpha channel per pixel carries the product exactly. A knockout group is where
    /// they are used apart: §11.4.6's first stage composites the object with the group's
    /// initial backdrop
    ///
    /// > disregarding the object's shape and using a source shape value of 1.0 everywhere
    ///
    /// and its second stage takes a
    ///
    /// > weighted average of this result with the object's immediate backdrop, using the
    /// > source shape as the weighting factor
    ///
    /// — so the shape weights the *backdrop* while shape × opacity weights the object.
    ///
    /// # The two steps a backend draws, and why they are exactly the clause
    ///
    /// Onto the transparent initial backdrop a group is built on, §11.4.6's two stages come
    /// to one line per pixel in premultiplied form: with the accumulated result `P`, the
    /// object's shape `f` and its premultiplied colour `S` (which already carries
    /// `f × opacity`),
    ///
    /// ```text
    /// P' = (1 − f) × P + S
    /// ```
    ///
    /// which a backend draws as **Porter-Duff Destination-Out with `shape`, then
    /// Plus with `object`** — the first factor and the second term, in that order.
    /// Ordinary source-over would multiply the backdrop term by `(1 − f × opacity)` as
    /// well, which is right only where the object is opaque or its shape is 0 or 1.
    ///
    /// # What is guaranteed
    ///
    /// This command appears only as a direct element of a [`Self::Group`] whose `knockout`
    /// is set. Outside one the shape is unused — §11.4.4's non-knockout formulas reach it
    /// only through `shape × opacity` — so a backend may draw `object` alone there.
    ///
    /// `pdf-model` also states the pair for an element painted under the other reading of
    /// §11.6.4.3's `/AIS` than the rest of its scope, before anything knows whether the element
    /// will be a knockout group's, and takes it off again wherever it was not — so the
    /// guarantee holds of every list a backend is handed, and a backend relies on it as before
    /// (ADR 1319).
    Shaped {
        /// The object, drawn exactly as it would be anywhere else.
        object: Box<Command>,
        /// The same object with every source of *opacity* removed, so that the alpha a
        /// backend draws it with is §11.6.4.2's shape.
        ///
        /// A backend reads the coverage and alpha this marks and ignores its colour.
        shape: Box<Command>,
    },
    /// Draws the outline of a path.
    Stroke {
        /// Geometry to stroke.
        path: Arc<Path>,
        /// Transform mapping `path` into page space.
        transform: Transform,
        /// Stroke parameters, in `path`'s coordinate space.
        stroke: Stroke,
        /// How the stroke is painted.
        paint: Paint,
        /// Active clip, or `None` for unclipped.
        clip: Option<ClipId>,
        /// Active soft mask, or `None` for none.
        mask: Option<SoftMaskId>,
        /// How the result combines with the backdrop.
        blend: BlendMode,
    },
}

impl Command {
    /// Returns the clip in effect for this command, if any.
    #[must_use]
    pub fn clip(&self) -> Option<ClipId> {
        match self {
            Self::Fill { clip, .. }
            | Self::Stroke { clip, .. }
            | Self::Image { clip, .. }
            | Self::Group { clip, .. } => *clip,
            // A shaped element's two halves carry the same clip — a clip constrains a
            // shape as much as it constrains a mark — so the object answers for both.
            Self::Shaped { object, .. } => object.clip(),
        }
    }

    /// Replaces the clip in effect for this command.
    ///
    /// Exists for one caller and states its reason here rather than there: a tiling pattern's
    /// cell is drawn under its `/BBox` clip and the clip is taken back off where it removed no
    /// geometry (§8.7.3.1, Table 74). Doing that by editing the command is what saves running
    /// the cell's content stream a second time to find out.
    pub fn set_clip(&mut self, clip: Option<ClipId>) {
        match self {
            Self::Fill { clip: at, .. }
            | Self::Stroke { clip: at, .. }
            | Self::Image { clip: at, .. }
            | Self::Group { clip: at, .. } => *at = clip,
            // Both halves, or the shape would knock out an area the object no longer marks.
            Self::Shaped { object, shape } => {
                object.set_clip(clip);
                shape.set_clip(clip);
            }
        }
    }

    /// The geometry this command draws, or `None` where it draws none.
    ///
    /// A group's is its elements', which a caller walking them reads one at a time; an image's is
    /// the unit square its transform places, which is not a path.
    #[must_use]
    pub fn path(&self) -> Option<&Arc<Path>> {
        match self {
            Self::Fill { path, .. } | Self::Stroke { path, .. } => Some(path),
            Self::Image { .. } | Self::Group { .. } => None,
            Self::Shaped { object, .. } => object.path(),
        }
    }

    /// The geometry this command draws, for a caller replacing it, or `None` where it draws
    /// none.
    ///
    /// Exists for one caller and states its reason here rather than there, as
    /// [`Self::set_clip`] does: a tiling pattern's cell may state a mark that a neighbouring
    /// cell states again a whole lattice step away, and folding the pair to the one mark of the
    /// tiling they both describe is an edit to the path of a command already emitted
    /// (§8.7.3.1, §11.6.2 — see [`crate::repeat`]). Doing it by editing the command is what
    /// saves running the cell's content stream a second time to find out.
    #[expect(
        clippy::match_same_arms,
        reason = "the two `None`s are different answers: an image and a group have no path \
                  to hand out, and a shaped element has one it withholds"
    )]
    pub fn path_mut(&mut self) -> Option<&mut Arc<Path>> {
        match self {
            Self::Fill { path, .. } | Self::Stroke { path, .. } => Some(path),
            Self::Image { .. } | Self::Group { .. } => None,
            // **Not** the object's, although [`Self::path`] reads it: this hands out a
            // geometry to *replace*, and replacing the object's without its shape's would
            // leave the pair describing two different marks. A shaped element is left whole.
            Self::Shaped { .. } => None,
        }
    }

    /// The region of the target this command can mark, ignoring its clip, or `None` where
    /// this cannot say.
    ///
    /// `to_device` maps page space to target pixels. The answer is a **bound**: a curve
    /// inside its control polygon and a mitre at its limit are both counted, so a caller may
    /// use it to rule a command out of a region but never to decide what it covers.
    ///
    /// `None` for a group, whose extent is its elements' and which a caller walking them
    /// bounds one at a time. A caller that cannot walk them must treat `None` as "anywhere",
    /// which is the safe reading and the only one that keeps this usable for skipping work.
    #[must_use]
    pub fn device_bounds(&self, to_device: Transform) -> Option<Rect> {
        match self {
            Self::Fill {
                path, transform, ..
            } => path.bounds(transform.then(to_device)),
            Self::Stroke {
                path,
                transform,
                stroke,
                ..
            } => {
                let placed = transform.then(to_device);
                // A mitre reaches `miter_limit × width / 2` from the join, which is the
                // furthest any stroke decoration goes: §8.4.3.5's caps reach half a width,
                // and a dash's caps are on the same line. One whole width times the limit is
                // that with room to spare, which is the direction a bound has to err in.
                //
                // **The reach is grown into the path's hull before it is mapped**, because a
                // line width is stated in the path's own space and this rectangle is in the
                // device's. Growing the mapped box by an unmapped width under-bounds every
                // stroke drawn at a scale above the slack above — a page at 3× with a mitre
                // near its limit — and `misses_target` would then skip a strip the mitre
                // reaches into. Found by `outline::stroked_bounds`, which answers the same
                // question the slow exact way and refused to fit inside this one.
                let reach = stroke.device_width(placed) * stroke.miter_limit.max(1.0);
                Some(path.hull()?.grown(reach).mapped(placed))
            }
            // §8.9.4 puts an image in the unit square and the transform carries the rest.
            Self::Image { transform, .. } => {
                let placed = transform.then(to_device);
                let corners = [
                    placed.apply(Point::new(0.0, 0.0)),
                    placed.apply(Point::new(1.0, 0.0)),
                    placed.apply(Point::new(1.0, 1.0)),
                    placed.apply(Point::new(0.0, 1.0)),
                ];
                let mut bounds = Rect::from_corners(corners[0], corners[0]);
                for corner in corners {
                    bounds = bounds.union(Rect::from_corners(corner, corner));
                }
                Some(bounds)
            }
            Self::Group { .. } => None,
            // The shape is the object with its opacity taken off, so the two mark the same
            // region and the object's bound holds for both.
            Self::Shaped { object, .. } => object.device_bounds(to_device),
        }
    }

    /// Returns the blend mode this command is composited under (§11.3.5).
    ///
    /// Every command carries one, including a group, for which §11.6.6 makes it the mode
    /// the group's *result* is painted with rather than one its elements see.
    #[must_use]
    pub fn blend(&self) -> BlendMode {
        match self {
            Self::Fill { blend, .. }
            | Self::Stroke { blend, .. }
            | Self::Image { blend, .. }
            | Self::Group { blend, .. } => *blend,
            // §11.4.6 leaves a knockout element's own mode nothing to blend against, but
            // the object states it and this reports what the object says.
            Self::Shaped { object, .. } => object.blend(),
        }
    }

    /// Returns the soft mask in effect for this command, if any.
    ///
    /// Per command rather than per run of commands because §11.6.4.3's NOTE 2 makes the
    /// mask apply to one object at a time: "\[i]f a soft mask is applied when painting two or
    /// more overlapping objects, the effect of the mask multiplies with itself in the area
    /// of overlap". Applying it once to a run of objects would be a different picture, and
    /// the one the clause warns is *not* what a mask does.
    #[must_use]
    pub fn mask(&self) -> Option<SoftMaskId> {
        match self {
            Self::Fill { mask, .. }
            | Self::Stroke { mask, .. }
            | Self::Image { mask, .. }
            | Self::Group { mask, .. } => *mask,
            // The object's. The shape carries none by construction: §11.6.4.3's mask is
            // opacity, which is exactly what a shape has had removed.
            Self::Shaped { object, .. } => object.mask(),
        }
    }
}

/// Everything needed to rasterise one page.
///
/// A display list is self-contained and immutable once built: it borrows nothing
/// from the document it came from. That property is what lets the parser run in a
/// sandboxed process and hand only this across the process boundary, and what lets
/// rasterisation happen on any thread without synchronisation.
///
/// Deliberately not `Default`: a display list without a page size is not a
/// meaningful value, and a zero-sized default would silently produce empty renders
/// rather than a compile error at the call site that forgot to supply the size.
///
/// `Debug` is written out rather than derived for one field's sake: see the `impl`.
#[derive(Clone, PartialEq)]
pub struct DisplayList {
    /// Page dimensions in PDF user-space units (1/72 inch).
    pub page_size: Size,
    commands: Vec<Command>,
    clips: Vec<Clip>,
    soft_masks: Vec<SoftMask>,
    /// Which [`ClipId`]s describe which region, so that [`DisplayList::add_clip`] can hand
    /// back one that is already there.
    ///
    /// Keyed by a hash of the clip's content with the identifiers that hashed to it, because
    /// the alternative — a map keyed by the clip itself — would store a second copy of every
    /// clipping path. A collision costs one `PartialEq`, which is what decides the answer.
    clip_index: BTreeMap<u64, Vec<ClipId>>,
    /// §11.4.7's blending colour space, where it is one whose components this list carries in
    /// two rasters rather than one. See [`DisplayList::set_blending`].
    blending: Option<crate::blending::BlendingSpace>,
    /// The same page, drawn in the black component of that space.
    black: Option<Box<DisplayList>>,
    /// §11.4.7's blending colour space, where it is one component that reaches the device
    /// through a curve. See [`DisplayList::set_grey_curve`].
    grey_curve: Option<crate::blending::GreyCurve>,
    /// §11.4.7's blending colour space, where it is three components that reach the device
    /// through curves and a grid. See [`DisplayList::set_colour_cube`].
    colour_cube: Option<crate::blending::ColourCube>,
    /// §14.11.2.1's boundary, in this list's own space, or `None` for a list that is not a
    /// page. See [`DisplayList::content_clip`].
    content_clip: Option<Rect>,
    /// §11.7.5.2's transfer function per elementary mark, where any mark on the page carried
    /// one. See [`DisplayList::set_transfers`].
    transfers: Option<Box<crate::transfer_channel::TransferChannel>>,
    /// Whether any command in this list composites under §11.7.4.3's special overprinting
    /// blend mode. See [`DisplayList::note_overprinting`].
    overprinting: bool,
    /// §10.8.3's spot planes, where a reader asked for the simulation and the page names a spot
    /// colourant. See [`DisplayList::set_separated`].
    separation: Option<Box<crate::separation::SpotSeparation>>,
    /// §10.8.3's simulated press under a page whose group composites in one or three components.
    /// See [`DisplayList::set_press_conversion`].
    press_conversion: Option<Box<crate::press_conversion::PressConversion>>,
    /// Every top-level command's device bound at the magnification last asked for — derived from
    /// the commands, invisible to equality and to `Debug`. See [`DisplayList::mark_bounds`].
    bounds: crate::reach::KeptBounds,
    /// The lowest command index taken back since a builder last asked — what says whether a
    /// part of this list already handed to another thread is still this list's. See
    /// [`DisplayList::taken_back_since_asked`].
    taken_back: TakenBack,
    /// How many commands have ever been pushed, which wrapping them never lowers. See
    /// [`DisplayList::commands_pushed`].
    pushed: Pushed,
}

/// How many commands a list has ever been given, wherever they now are (ADR 5607), and how many
/// dash-array elements the strokes among them carried (ADR 5848).
///
/// A record of the building, invisible to equality for [`TakenBack`]'s reason.
#[derive(Debug, Clone, Copy, Default)]
struct Pushed {
    /// Every command pushed or appended at the top level.
    commands: usize,
    /// The dash-array elements of every `Stroke` among them, each of which owns its copy.
    dash_elements: usize,
}

impl Pushed {
    /// Counts one command given to the list.
    fn count(&mut self, command: &Command) {
        self.commands = self.commands.saturating_add(1);
        if let Command::Stroke { stroke, .. } = command {
            self.dash_elements = self.dash_elements.saturating_add(stroke.dash_array.len());
        }
    }
}

impl PartialEq for Pushed {
    /// Always equal: the record is of the building, and the list compares what was built.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The lowest command index [`DisplayList::split_off_commands`] has taken from, since asked.
///
/// A record of how the list was *built* rather than of what it holds, so it is invisible to
/// equality and to `Debug` for [`crate::reach::KeptBounds`]'s reason: two lists holding the same
/// commands are the same list however they were assembled.
#[derive(Debug, Clone, Copy, Default)]
struct TakenBack(Option<usize>);

impl PartialEq for TakenBack {
    /// Always equal: the record is of the building, and the list compares what was built.
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// How much of a list has been stated: the lengths of its three tables.
///
/// Every table of a [`DisplayList`] is appended to and never reordered — a clip or a soft mask
/// is named by its index, and a command taken back is taken from the end — so three lengths
/// name a prefix of the list exactly, while nothing below them has been taken back
/// ([`DisplayList::taken_back_since_asked`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stated {
    /// Commands at the top of the list.
    pub commands: usize,
    /// Clips in its table.
    pub clips: usize,
    /// Soft masks in its table.
    pub soft_masks: usize,
}

/// What a list stated between two [`Stated`]s, owned, for a thread that draws a list while it
/// is still being built (ADR 1855).
///
/// The commands name clips and soft masks by index into the list they came from, so a part is
/// drawable only beside the tables of every part before it: [`DisplayList::extend_tables`] is
/// what a drawer keeps them in.
#[derive(Debug, Clone, PartialEq)]
pub struct ListPart {
    /// Where the part begins in the list it came from.
    pub from: Stated,
    /// The page's size, which the first part's drawer makes its tables' list with.
    pub page_size: Size,
    /// §14.11.2.1's boundary, stated on the list before any command is.
    pub content_clip: Option<Rect>,
    /// The top-level commands stated since [`Self::from`], in painting order.
    pub commands: Vec<Command>,
    clips: Vec<Clip>,
    soft_masks: Vec<SoftMask>,
}

impl ListPart {
    /// Where the next part of the same list begins.
    #[must_use]
    pub fn until(&self) -> Stated {
        Stated {
            commands: self.from.commands.saturating_add(self.commands.len()),
            clips: self.from.clips.saturating_add(self.clips.len()),
            soft_masks: self.from.soft_masks.saturating_add(self.soft_masks.len()),
        }
    }

    /// How many soft masks the part adds to the tables.
    #[must_use]
    pub fn soft_mask_count(&self) -> usize {
        self.soft_masks.len()
    }

    /// Restates the part's collapsed marks as [`DisplayList::restate_collapsed_marks`] restates
    /// the finished list's — command by command, so that a part restated is what the same
    /// commands are once the list is finished.
    pub fn restate_collapsed_marks(&mut self) {
        restate_collapsed(&mut self.commands);
    }
}

/// The derived rendering field for field, with [`DisplayList::separation`] written only where
/// there is one.
///
/// `pdf-model`'s `raster_golden` digests this rendering of every page it holds (trap 41), so a
/// field printed as `None` on every page would move every row of it without a pixel moving. The
/// separation exists only under a reader's request for §10.8.3's simulation on a page naming a
/// spot colourant, and a page without one renders exactly as the derived `Debug` rendered it
/// (ADR 1317). A field added to the struct is added here too, or it is missing from the digest.
#[expect(
    clippy::missing_fields_in_debug,
    reason = "the kept bounds are derived from the commands and printing them would move every \
              digest of this rendering without a pixel moving; `finish_non_exhaustive` would too"
)]
impl std::fmt::Debug for DisplayList {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut fields = formatter.debug_struct("DisplayList");
        fields
            .field("page_size", &self.page_size)
            .field("commands", &self.commands)
            .field("clips", &self.clips)
            .field("soft_masks", &self.soft_masks)
            .field("clip_index", &self.clip_index)
            .field("blending", &self.blending)
            .field("black", &self.black)
            .field("grey_curve", &self.grey_curve)
            .field("colour_cube", &self.colour_cube)
            .field("content_clip", &self.content_clip)
            .field("transfers", &self.transfers)
            .field("overprinting", &self.overprinting);
        if let Some(separation) = &self.separation {
            fields.field("separation", separation);
        }
        if let Some(conversion) = &self.press_conversion {
            fields.field("press_conversion", conversion);
        }
        fields.finish()
    }
}

/// How many commands a list holds before it is let go of on every core rather than on the thread
/// that drops it.
#[cfg(not(miri))]
const LET_GO_ON_THE_POOL: usize = 1 << 16;

// Not under Miri: the pool's work-stealing reaches crossbeam-epoch 0.9.20, whose
// `Local::register` widens a pointer taken from a reference to an eight-byte list entry into the
// whole `Local` that holds it, and Stacked Borrows forbids a retag outside the tag's range — the
// dependency's unsafe, not this tree's (ADRs 0450, 2010). Without this impl the interpreter drops
// the commands where the list is, as any list under the bound is dropped, and no test reads which.
#[cfg(not(miri))]
impl Drop for DisplayList {
    /// A long list's commands let go of on every core, in no order — what dropping one is, a
    /// reference count given back per path and per paint, each a cache line of its own, has no
    /// order a reader can see.
    ///
    /// A list of 4 333 950 commands, most of the owner's witness, took 31 to 34 ms to let go of on
    /// one thread and takes 18 to 21 on the pool (ADR 1941). A list of fewer commands is dropped
    /// where it is, because handing it to the pool costs more than it does. The threshold itself,
    /// `LET_GO_ON_THE_POOL`, is **unmeasured**: ADR 1941 timed only the one long list.
    fn drop(&mut self) {
        if self.commands.len() >= LET_GO_ON_THE_POOL {
            std::mem::take(&mut self.commands)
                .into_par_iter()
                .for_each(drop);
        }
    }
}

impl DisplayList {
    /// Creates an empty display list for a page of the given size.
    #[must_use]
    pub fn new(page_size: Size) -> Self {
        Self {
            page_size,
            commands: Vec::new(),
            clips: Vec::new(),
            soft_masks: Vec::new(),
            clip_index: BTreeMap::new(),
            blending: None,
            black: None,
            grey_curve: None,
            colour_cube: None,
            content_clip: None,
            transfers: None,
            overprinting: false,
            separation: None,
            press_conversion: None,
            bounds: crate::reach::KeptBounds::default(),
            taken_back: TakenBack::default(),
            pushed: Pushed::default(),
        }
    }

    /// Records that the builder *chose* §11.7.4.3's special overprinting blend mode while
    /// building this list.
    ///
    /// **This is a hint and not the verdict.** Choosing the mode and emitting a command under
    /// it are two different events: a mode is asked for once per painting operator and per
    /// part, before the operator knows whether that part marks the page at all, and a run of
    /// content that drew under the mode can be thrown away and run again in a space that
    /// cannot reach it. [`DisplayList::settle_overprinting`] is what turns this into the
    /// question a backend actually asks. ADR 1181.
    pub fn note_overprinting(&mut self) {
        self.overprinting = true;
    }

    /// Settles [`DisplayList::overprints`] against the commands this list actually holds.
    ///
    /// Asked of the finished list rather than at each site a mark is pushed, for the reason
    /// [`DisplayList::noninvertible_marks`] is: the condition is a property of the command,
    /// and one walk cannot miss a route into the list or be left standing by a route out of
    /// it. The walk is gated on [`DisplayList::note_overprinting`] having fired, so a page
    /// that never reaches the mode — every page but the fraction
    /// `pdf-model`'s `examples/overprint_ink_group_census` counts — pays one boolean test and
    /// no walk at all. ADR 1181.
    ///
    /// **It narrows and never widens**, which is what the gate means: a builder says where it
    /// chose the mode and this says whether the choice reached a command. A list assembled by
    /// hand therefore carries the mode only if it states the hint as well as the command.
    ///
    /// Idempotent: settling a settled list asks the same question of the same commands.
    pub fn settle_overprinting(&mut self) {
        if !self.overprinting {
            return;
        }
        self.overprinting = self.soft_masks.iter().any(|mask| {
            Self::commands_overprint(&mask.commands)
                || mask
                    .black
                    .as_ref()
                    .is_some_and(|half| Self::commands_overprint(&half.commands))
        }) || Self::commands_overprint(&self.commands);
    }

    /// Whether any of `commands`, or anything nested in one of them, carries
    /// [`crate::BlendMode::Overprint`].
    fn commands_overprint(commands: &[Command]) -> bool {
        commands.iter().any(|command| {
            matches!(command.blend(), BlendMode::Overprint(_))
                || match command {
                    Command::Group {
                        commands, blending, ..
                    } => {
                        Self::commands_overprint(commands)
                            || blending
                                .as_deref()
                                .and_then(GroupBlending::black)
                                .is_some_and(Self::commands_overprint)
                    }
                    Command::Shaped { object, shape } => {
                        Self::commands_overprint(std::slice::from_ref(object.as_ref()))
                            || Self::commands_overprint(std::slice::from_ref(shape.as_ref()))
                    }
                    Command::Fill { .. } | Command::Stroke { .. } | Command::Image { .. } => false,
                }
        })
    }

    /// Whether any command here composites under §11.7.4.3's special overprinting blend mode.
    ///
    /// `render-gpu` reads it to refuse the list by name: Vello's scene vocabulary cannot choose
    /// a compositing operator per channel, and a page drawn as though the document had not asked
    /// for overprinting is the silent divergence the cross-backend comparison exists to prevent.
    /// So the answer has to be **exactly** whether a command under the mode is here — a refusal
    /// for a mark that is not on the page costs the page its backend for nothing.
    /// [`DisplayList::settle_overprinting`] is what makes it that. `render-raster` draws the mode
    /// (ADR 1295). ADRs 1157, 1181.
    #[must_use]
    pub fn overprints(&self) -> bool {
        self.overprinting
    }

    /// States which transfer function §11.7.5.2 chooses at each point of this page.
    ///
    /// ISO 32000-2 §11.7.5.2 picks the function by the topmost elementary object covering a
    /// point rather than by the colour under it, and §11.7.5.3's NOTE puts the mapping after all
    /// compositing — so the answer cannot ride on a colour and cannot be applied while one is
    /// being made. The channel carries every elementary mark's own function to the backend, which
    /// applies it once over the finished raster: see [`crate::resolve_transfers`], which is the
    /// one place the clause's rule is stated (trap 2).
    ///
    /// Set by `pdf_model`'s interpreter, and only where a mark on the page actually carried a
    /// function — a list without one is unchanged, and rasterises exactly as it did before the
    /// channel existed.
    pub fn set_transfers(&mut self, channel: crate::transfer_channel::TransferChannel) {
        self.transfers = Some(Box::new(channel));
    }

    /// States the device §10.5's functions on this page are applied on, where a mark carried one;
    /// a list with no channel has nothing to apply and is left alone.
    ///
    /// `pdf_model` states [`crate::TransferDevice::SimulatedPress`] on a page it drew as §10.8.3's
    /// separations, whose device is a CMYK one (ADR 3769).
    pub fn set_transfer_device(&mut self, device: crate::transfer_channel::TransferDevice) {
        if let Some(channel) = self.transfers.as_deref_mut() {
            channel.set_device(device);
        }
    }

    /// §11.7.5.2's channel for this page, or `None` where no mark carried a transfer function.
    #[must_use]
    pub fn transfers(&self) -> Option<&crate::transfer_channel::TransferChannel> {
        self.transfers.as_deref()
    }

    /// This list's clips and page, with `commands` in place of its own and no channel of its own.
    ///
    /// What [`crate::resolve_transfers`] rasterises to read §11.7.5.2's shapes off. A mark's
    /// [`ClipId`] names this list's clip table — "a group's elements are clipped by chains that
    /// begin outside it", which is why one table serves every nesting level — so a list of marks
    /// taken out of this one is only rasterisable beside the table they name.
    ///
    /// The blending colour spaces and §10.8.3's spot planes are deliberately not carried: those
    /// decide what a composited *colour* means, and a shape list is read for its alpha alone.
    #[must_use]
    pub fn shape_list(&self, commands: Vec<Command>) -> Self {
        Self {
            page_size: self.page_size,
            commands,
            clips: self.clips.clone(),
            soft_masks: self.soft_masks.clone(),
            clip_index: self.clip_index.clone(),
            blending: None,
            black: None,
            grey_curve: None,
            colour_cube: None,
            content_clip: self.content_clip,
            transfers: None,
            overprinting: self.overprinting,
            separation: None,
            press_conversion: None,
            bounds: crate::reach::KeptBounds::default(),
            taken_back: TakenBack::default(),
            pushed: Pushed::default(),
        }
    }

    /// This list with `commands` in place of its own: its clips, soft masks, page boundary,
    /// blending curve or cube, conversion onto a simulated press and overprinting carried over,
    /// and no plane drawn beside it.
    ///
    /// What [`crate::Window::copied`] builds a window's own list from. A caller keeps a list that
    /// carries §11.4.7's second raster, §11.7.5.2's channel or §10.8.3's spot planes whole, since
    /// those are drawn from lists of their own that this one's commands would fall out of step
    /// with.
    pub(crate) fn with_commands(&self, commands: Vec<Command>) -> Self {
        Self {
            page_size: self.page_size,
            commands,
            clips: self.clips.clone(),
            soft_masks: self.soft_masks.clone(),
            clip_index: self.clip_index.clone(),
            blending: self.blending.clone(),
            black: None,
            grey_curve: self.grey_curve.clone(),
            colour_cube: self.colour_cube.clone(),
            content_clip: self.content_clip,
            transfers: None,
            overprinting: self.overprinting,
            separation: None,
            press_conversion: self.press_conversion.clone(),
            bounds: crate::reach::KeptBounds::default(),
            taken_back: TakenBack::default(),
            pushed: Pushed::default(),
        }
    }

    /// Where [`DisplayList::mark_bounds`] keeps its answer.
    pub(crate) fn kept_bounds(&self) -> &crate::reach::KeptBounds {
        &self.bounds
    }

    /// States where §14.11.2.1 stops this page's contents, in this list's own space.
    ///
    /// ISO 32000-2 §14.11.2.1, of the five page boundaries, and it is a `shall`:
    ///
    /// > The crop box defines the region to which the contents of the page shall be clipped
    /// > (cropped) when displayed or printed.
    ///
    /// §12.2's `/ViewClip` may name a different one of the five — Table 147 states it as "the
    /// name of the page boundary to which the contents of a page shall be clipped when viewing
    /// the document on the screen", defaulting to `CropBox` — so what a caller sets here is
    /// *that* boundary rather than the crop box by name, and the two are the same rectangle for
    /// every document that states no preference.
    ///
    /// # Why the region is here rather than in a clipping path
    ///
    /// A [`Clip`] would say the same thing and would cost every page a page-sized coverage mask
    /// and a masked composite per command, on the ninety-seven percent of documents that never
    /// mark outside their own boundary. This is one rectangle, in the list's own space, that a
    /// backend maps into its target and applies once — see [`crate::crop_area`].
    ///
    /// # Why a list can decline to have one
    ///
    /// `None` means *this list is not a page*: a host's chrome — a sidebar, a find bar, a modal
    /// card — is a display list too, drawn into a window-sized target, and §14.11.2.1 says
    /// nothing about it. [`Self::new`] therefore starts at `None` and `pdf_model::interpret` is
    /// what sets it.
    pub fn set_content_clip(&mut self, region: Rect) {
        self.content_clip = Some(region);
    }

    /// §14.11.2.1's boundary in this list's own space, or `None` for a list that is not a page.
    ///
    /// See [`Self::set_content_clip`]; [`crate::crop_area`] is this in a target's pixels.
    #[must_use]
    pub fn content_clip(&self) -> Option<Rect> {
        self.content_clip
    }

    /// States that this page composites in a four-component blending colour space.
    ///
    /// ISO 32000-2 §11.4.7: "\[a]ll page-level compositing shall be done in the default
    /// blending colour space of the page". `black` is the same page drawn in the fourth
    /// component of that space, with identical geometry, shapes and opacities — see
    /// [`crate::blending`] for why two rasters answer four components, and
    /// [`DisplayList::geometry_digest`] for what a caller must check before calling this.
    ///
    /// A backend that cannot draw a page twice and put the halves together must refuse a list
    /// whose [`DisplayList::blending`] is `Some`, because the colours it holds are ink and not
    /// light: drawing the chromatic list alone would paint the page in the complements of
    /// cyan, magenta and yellow with no black at all.
    pub fn set_blending(&mut self, space: crate::blending::BlendingSpace, black: DisplayList) {
        self.overprinting |= black.overprinting;
        self.blending = Some(space);
        self.black = Some(Box::new(black));
    }

    /// States that this page is ISO 32000-2 §10.8.3's simulation of a press with spot inks:
    /// this list and `black` the process planes, composited in `space` as
    /// [`DisplayList::set_blending`] composites any four-component page, and `separation` the
    /// spot planes beside them.
    ///
    /// A backend draws every plane, puts the process pair through `space` and then multiplies each
    /// spot colourant in with [`crate::separation::resolve`] — steps b) to d) — before the medium.
    /// One that cannot must refuse the list by [`DisplayList::separation`], ahead of its answer to
    /// [`DisplayList::blending`]: a page resolved through the pair alone is the press with its
    /// spot inks left off, which is a picture of a different page.
    pub fn set_separated(
        &mut self,
        space: crate::blending::BlendingSpace,
        black: DisplayList,
        separation: crate::separation::SpotSeparation,
    ) {
        for plane in separation.planes() {
            self.overprinting |= plane.overprinting;
        }
        self.set_blending(space, black);
        self.separation = Some(Box::new(separation));
    }

    /// States that this page, whose group composites in one or three components, is ISO 32000-2
    /// §10.8.3's simulation of a press with spot inks: `conversion` carries the list onto the
    /// press's four inks as [`DisplayList::set_press_conversion`] does, and `separation` holds the
    /// spot planes beside it.
    ///
    /// §11.7.3 passes a spot colour through a group "with no colour conversions performed" and
    /// leaves the group's process components to the group's space, so such a page is separated
    /// this way rather than through [`DisplayList::set_separated`]'s pair; and §11.7.4.2 converts
    /// the group's result "to the device colour space", the press's, before anything of the
    /// device's acts on it. A backend therefore splits the list onto the press's pair and
    /// multiplies each spot colourant in with [`crate::separation::resolve`], as for a page
    /// carrying `set_separated`'s pair, before the medium. The two are set together because no
    /// other route composes spot planes: a list of the group's own components has no press its
    /// planes could print beside (ADR 3895). One that cannot refuses the list by
    /// [`DisplayList::separation`], for `set_separated`'s reason. ADR 1329.
    pub fn set_spot_planes(
        &mut self,
        conversion: crate::press_conversion::PressConversion,
        separation: crate::separation::SpotSeparation,
    ) {
        self.set_press_conversion(conversion);
        for plane in separation.planes() {
            self.overprinting |= plane.overprinting;
        }
        self.separation = Some(Box::new(separation));
    }

    /// §10.8.3's spot planes, where this page is a simulated press's.
    #[must_use]
    pub fn separation(&self) -> Option<&crate::separation::SpotSeparation> {
        self.separation.as_deref()
    }

    /// States that this page, whose group composites in one or three components, is drawn on
    /// ISO 32000-2 §10.8.3's simulated press: its composited result is converted onto the press's
    /// four inks through `conversion`'s cube and leaves through the press's own conversion.
    ///
    /// §10.5's functions on that device "shall always operate in the native colour space of the
    /// output device", and §11.7.4.2 converts a group's result "to the device colour space" before
    /// anything of the device's acts on it. A backend therefore splits the composited raster into
    /// the press's pair with [`crate::press_conversion::split`] **instead of** the list's curve or
    /// cube and step b)'s matte, and then composes it exactly as it composes a page carrying
    /// [`DisplayList::set_blending`]'s pair — the functions on the planes, the spot planes
    /// [`DisplayList::set_spot_planes`] states multiplied in with
    /// [`crate::separation::resolve`] — before the medium. One that cannot refuses the list by
    /// [`DisplayList::press_conversion`]. ADR 3857.
    pub fn set_press_conversion(&mut self, conversion: crate::press_conversion::PressConversion) {
        self.press_conversion = Some(Box::new(conversion));
    }

    /// §10.8.3's simulated press under a page whose group is not a press, where a reader asked for
    /// the simulation.
    #[must_use]
    pub fn press_conversion(&self) -> Option<&crate::press_conversion::PressConversion> {
        self.press_conversion.as_deref()
    }

    /// Substitutes `substitute(mode)` for every command's blend mode, groups and knockout shapes
    /// entered, soft masks not.
    ///
    /// For a list that is one spot plane of §10.8.3's separations, whose compositor ISO 32000-2
    /// §11.7.4.2 restricts: "only separable, white-preserving blend modes shall be used for spot
    /// colours" — [`crate::BlendMode::on_spot_colourants`]. A soft mask is not entered because
    /// §11.7.3 keeps spot colours out of one ("spot colours shall not be available in a
    /// transparency group XObject that is used to define a soft mask"), so its elements composite
    /// no spot component for the rule to govern.
    #[expect(
        clippy::doc_markdown,
        reason = "the comment quotes §11.7.3 verbatim, and a quotation may not gain backticks"
    )]
    pub fn substitute_blend_modes(&mut self, substitute: impl Fn(BlendMode) -> BlendMode + Copy) {
        fn walk(commands: &mut [Command], substitute: impl Fn(BlendMode) -> BlendMode + Copy) {
            for command in commands {
                match command {
                    Command::Fill { blend, .. }
                    | Command::Image { blend, .. }
                    | Command::Stroke { blend, .. } => *blend = substitute(*blend),
                    Command::Group {
                        blend,
                        commands,
                        blending,
                        ..
                    } => {
                        *blend = substitute(*blend);
                        walk(commands, substitute);
                        if let Some(GroupBlending::FourComponents { black, .. }) =
                            blending.as_deref_mut()
                        {
                            walk(black, substitute);
                        }
                    }
                    Command::Shaped { object, shape } => {
                        walk(std::slice::from_mut(object.as_mut()), substitute);
                        walk(std::slice::from_mut(shape.as_mut()), substitute);
                    }
                }
            }
        }
        walk(&mut self.commands, substitute);
    }

    /// The blending colour space this page composites in, where it is not the device's.
    #[must_use]
    pub fn blending(&self) -> Option<&crate::blending::BlendingSpace> {
        self.blending.as_ref()
    }

    /// The companion list carrying the blending space's fourth component.
    #[must_use]
    pub fn black(&self) -> Option<&DisplayList> {
        self.black.as_deref()
    }

    /// States that this page composites in a one-component blending colour space whose
    /// component reaches the device through a curve.
    ///
    /// ISO 32000-2 §11.4.7 again — the page's compositing is done in its group's space and
    /// "the entire result shall then, if the colour spaces are not equivalent, be converted
    /// to the native colour space of the output device" — for a `CalGray` or `ICCBased`
    /// 'GRAY' page group. Every colour in this list is its component in all three channels,
    /// so a backend composites the list as it would any other and then resolves the raster
    /// through the curve with [`crate::blending::resolve_grey`], before the medium. A backend
    /// that cannot must refuse the list, because what it holds are components and not light.
    ///
    /// A list carries at most one of this, [`DisplayList::set_blending`] and
    /// [`DisplayList::set_colour_cube`]; the interpreter chooses one construction per page,
    /// and a reader that finds two refuses the list.
    pub fn set_grey_curve(&mut self, curve: crate::blending::GreyCurve) {
        self.grey_curve = Some(curve);
    }

    /// The curve this page's composited component leaves by, where it composites in one.
    #[must_use]
    pub fn grey_curve(&self) -> Option<&crate::blending::GreyCurve> {
        self.grey_curve.as_ref()
    }

    /// States that this page composites in a three-component CIE-based blending colour space
    /// whose components reach the device through curves and a grid.
    ///
    /// ISO 32000-2 §11.4.7 once more, for a `CalRGB` or `ICCBased` 'RGB ' page group: every
    /// colour in this list is the space's three components, so a backend composites the list
    /// as it would any other and then resolves the raster through the cube with
    /// [`crate::blending::resolve_cube`], before the medium. A backend that cannot must refuse
    /// the list, because what it holds are components and not light.
    ///
    /// One construction per page, as [`DisplayList::set_grey_curve`] says.
    pub fn set_colour_cube(&mut self, cube: crate::blending::ColourCube) {
        self.colour_cube = Some(cube);
    }

    /// The cube this page's composited components leave by, where it composites in three.
    #[must_use]
    pub fn colour_cube(&self) -> Option<&crate::blending::ColourCube> {
        self.colour_cube.as_ref()
    }

    /// A digest of everything about this list that is *not* a colour.
    ///
    /// The two lists [`DisplayList::set_blending`] pairs are two interpretations of one page
    /// that differ only in which components of the blending space each colour was resolved
    /// into, so their geometry, clips, masks, blend modes and nesting are identical by
    /// construction. This is what checks that they are: the halves are put back together per
    /// pixel, so a command present in one and absent from the other would be composited
    /// against a shape that never drew it, and no gate in this tree would see the result as
    /// anything but a wrong colour.
    ///
    /// Deliberately cheap and structural — each command's variant, its clip and mask
    /// identifiers, its blend mode and the *number* of segments in its path, plus the two table
    /// lengths — rather than a second `PartialEq` with colours masked out: this runs on every
    /// page that states such a space, and what it is guarding against is a *structural*
    /// divergence rather than a numerical one.
    ///
    /// **What it therefore does not see is a number**, and a caller measuring whether a page
    /// *changed* must not reach for it: two lists whose commands differ only in the transform
    /// on them, or only in a path's coordinates, hash the same. That is sound for the pair this
    /// exists for — the two runs differ in colour resolution alone, so their geometry is
    /// identical by construction and any divergence is structural — and unsound for anything
    /// else. `issue16038.pdf` page 1 is the standing witness: its tiling lattice snapped under
    /// §8.7.3.1 moves 12.8% of the page's pixels with the two digests equal (ADR 1080).
    #[must_use]
    pub fn geometry_digest(&self) -> u64 {
        self.digest(true)
    }

    /// [`DisplayList::geometry_digest`] without what a group converts its colours through: the
    /// structure ISO 32000-2 §11.7.3 requires every plane of a separated page to share.
    ///
    /// > Only a single shape value and opacity value shall be maintained at each point in the
    /// > computed group results; they shall apply to both process and spot colour components.
    ///
    /// A group compositing in a space of its own converts its process components out of it and
    /// its spot components not at all — "the spot colour passes directly through the group
    /// hierarchy to the device, with no colour conversions performed" — so the process plane's
    /// command carries a [`GroupBlending`] and the spot plane's the same command without one.
    /// That is a difference in colour and not in shape, and this is the digest that says so;
    /// everything [`DisplayList::geometry_digest`] hashes besides is hashed here too (ADR 1329).
    #[must_use]
    pub fn shape_digest(&self) -> u64 {
        self.digest(false)
    }

    /// The two digests above, with or without each group's conversion.
    fn digest(&self, conversions: bool) -> u64 {
        let mut hasher = std::hash::DefaultHasher::new();
        self.clips.len().hash(&mut hasher);
        self.soft_masks.len().hash(&mut hasher);
        Self::hash_commands(&self.commands, conversions, &mut hasher);
        hasher.finish()
    }

    /// [`DisplayList::geometry_digest`] over one level of commands, recursing into groups.
    fn hash_commands(
        commands: &[Command],
        conversions: bool,
        hasher: &mut std::hash::DefaultHasher,
    ) {
        commands.len().hash(hasher);
        for command in commands {
            std::mem::discriminant(command).hash(hasher);
            command.clip().map(ClipId::index).hash(hasher);
            command.mask().map(SoftMaskId::index).hash(hasher);
            std::mem::discriminant(&command.blend()).hash(hasher);
            if let Some(path) = command.path() {
                path.commands().len().hash(hasher);
            }
            match command {
                Command::Group {
                    commands, blending, ..
                } => {
                    Self::hash_commands(commands, conversions, hasher);
                    // The pair's second list is part of the geometry too: a group whose
                    // halves diverged structurally would be resolved against a shape that
                    // never drew it, exactly the failure this digest exists to catch.
                    if conversions {
                        blending.is_some().hash(hasher);
                        if let Some(black) = blending.as_deref().and_then(GroupBlending::black) {
                            Self::hash_commands(black, conversions, hasher);
                        }
                    }
                }
                Command::Shaped { object, shape, .. } => {
                    Self::hash_commands(std::slice::from_ref(object.as_ref()), conversions, hasher);
                    Self::hash_commands(std::slice::from_ref(shape.as_ref()), conversions, hasher);
                }
                _ => {}
            }
        }
    }

    /// Appends a drawing command.
    pub fn push(&mut self, command: Command) {
        self.bounds.forget();
        self.pushed.count(&command);
        self.commands.push(command);
    }

    /// Returns commands [`Self::split_off_commands`] took, in order, to the end of the list —
    /// what as many [`Self::push`]es would, but not counted again by
    /// [`Self::commands_pushed`], which counted them when they were first pushed (ADR 5607).
    ///
    /// For a builder that took a run back to restate it in place, one for one.
    pub fn put_back(&mut self, commands: Vec<Command>) {
        self.bounds.forget();
        let mut commands = commands;
        self.commands.append(&mut commands);
    }

    /// Appends the commands of every one of `pieces`, in order — what as many
    /// [`DisplayList::push`]es would, with one reservation and one copy of each piece.
    ///
    /// For a reader that built a page's list in pieces at once and joins them in order (ADR 1880):
    /// the pieces' commands are most of a large page's list, and pushing them one at a time grows
    /// the vector by doubling, which copies what was joined before each growth again.
    pub fn append(&mut self, pieces: Vec<Vec<Command>>) {
        self.bounds.forget();
        let more = pieces.iter().map(Vec::len).fold(0, usize::saturating_add);
        self.commands.reserve_exact(more);
        for command in pieces.iter().flatten() {
            self.pushed.count(command);
        }
        for mut piece in pieces {
            self.commands.append(&mut piece);
        }
    }

    /// Returns how many commands have been pushed.
    ///
    /// Exists for [`DisplayList::split_off_commands`]: a caller that is about to run
    /// content which may turn out to be a transparency group records the mark here and
    /// takes what was drawn after it.
    #[must_use]
    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    /// How many commands have ever been pushed or appended to this list, wherever they now are.
    ///
    /// [`Self::command_count`] is the top level now, and a run wrapped into one group by
    /// [`Self::split_off_commands`] counts there as one; this count never falls, so a budget that
    /// charges from it charges every command a run made, the group's elements as they were drawn
    /// and the group as it is pushed (review 2491's Q03, ADR 5607). A list cloned — a checkpoint —
    /// carries the count with it.
    #[must_use]
    pub fn commands_pushed(&self) -> usize {
        self.pushed.commands
    }

    /// How many dash-array elements the `Stroke` commands among [`Self::commands_pushed`] carried,
    /// each stroke counted with its own array however the graphics state changed after it.
    ///
    /// A stroke clones the dash array in force when it was made, so a budget that priced the
    /// commands by the dash in force at some later moment would charge `q [...] d ... S Q` as
    /// dashless and a fill drawn before a long `d` as dashed (review 2491's Q11, ADR 5848).
    #[must_use]
    pub fn dash_elements_pushed(&self) -> usize {
        self.pushed.dash_elements
    }

    /// Removes and returns every command pushed after `at`, leaving the clips behind.
    ///
    /// A transparency group is discovered from the outside — the elements are drawn, and
    /// only then are they collected into one object (§11.4.1) — so a builder needs to take
    /// back what it has just pushed. The clip table is deliberately not split: a group's
    /// elements are clipped by chains that begin outside the group, and renumbering them
    /// would break every parent link.
    ///
    /// A mark past the end returns nothing rather than panicking, since it can only mean
    /// the commands were already taken.
    ///
    /// Every command taken from the start is the vector itself, handed over rather than copied:
    /// `Vec::split_off(0)` copies each element into a new buffer and keeps the old one, which for
    /// a piece of a divided read is the piece's whole list copied once before the join copies it
    /// again (ADR 1924).
    pub fn split_off_commands(&mut self, at: usize) -> Vec<Command> {
        if at >= self.commands.len() {
            return Vec::new();
        }
        self.bounds.forget();
        self.taken_back = TakenBack(Some(self.taken_back.0.map_or(at, |lowest| lowest.min(at))));
        if at == 0 {
            return std::mem::take(&mut self.commands);
        }
        self.commands.split_off(at)
    }

    /// The lowest command index [`Self::split_off_commands`] has taken from since this was last
    /// asked, and the record started again.
    ///
    /// **What a builder that hands parts of the list away asks before each part** (ADR 1855): a
    /// command handed away and then taken back — a text object's glyphs gathered into its clip, a
    /// run of marks sealed under §11.6.4.3's other reading — is a command the finished list may
    /// state differently, so a part below the answer is no longer known to be the list's. A
    /// command taken back is not always changed, so the answer is a bound and errs one way only.
    pub fn taken_back_since_asked(&mut self) -> Option<usize> {
        std::mem::take(&mut self.taken_back).0
    }

    /// How much of this list has been stated so far.
    #[must_use]
    pub fn stated(&self) -> Stated {
        Stated {
            commands: self.commands.len(),
            clips: self.clips.len(),
            soft_masks: self.soft_masks.len(),
        }
    }

    /// What this list has stated since `since`, copied out for another thread — `None` where
    /// `since` is not a prefix of this list's tables.
    ///
    /// A copy rather than a share, because the builder goes on pushing into the same vectors; a
    /// command's geometry is an `Arc` and is not copied with it.
    #[must_use]
    pub fn part_since(&self, since: Stated) -> Option<ListPart> {
        Some(ListPart {
            from: since,
            page_size: self.page_size,
            content_clip: self.content_clip,
            commands: self.commands.get(since.commands..)?.to_vec(),
            clips: self.clips.get(since.clips..)?.to_vec(),
            soft_masks: self.soft_masks.get(since.soft_masks..)?.to_vec(),
        })
    }

    /// Takes a part's clips and soft masks into this list's tables, so that its commands name
    /// the entries they named where they were stated, and answers whether they line up.
    ///
    /// **For a drawer's list, which holds the tables of the list being built and none of its
    /// commands.** The tables line up when this list holds exactly what came before the part —
    /// and every clip lands at its own index, which [`Self::add_clip`]'s reuse of a region would
    /// break only for a region the builder's own table holds twice, which that same reuse rules
    /// out. `false` is a part this list cannot draw, and nothing has been taken.
    pub fn extend_tables(&mut self, part: &ListPart) -> bool {
        if self.clips.len() != part.from.clips || self.soft_masks.len() != part.from.soft_masks {
            return false;
        }
        for (offset, clip) in part.clips.iter().enumerate() {
            let expected = part.from.clips.saturating_add(offset);
            match self.add_clip(clip.clone()) {
                Ok(id) if id.index() == expected => {}
                _ => {
                    self.clips.truncate(part.from.clips);
                    self.clip_index.retain(|_, ids| {
                        ids.retain(|id| id.index() < part.from.clips);
                        !ids.is_empty()
                    });
                    return false;
                }
            }
        }
        self.soft_masks.extend(part.soft_masks.iter().cloned());
        if self.content_clip.is_none() {
            self.content_clip = part.content_clip;
        }
        true
    }

    /// Registers a clip region and returns its identifier.
    ///
    /// **A region already in the table gets its existing identifier back**, and that is not
    /// tidiness. A backend caches the *effective mask* of a chain, keyed by the leaf's
    /// identifier — which is a name — so two identifiers describing one region are two
    /// page-sized masks built and two page-sized buffers zeroed. Page 6 of ISO 32000-2 states
    /// **one** clipping region and `q`/`W n`/`Q` around **303** text runs, and before this the
    /// CPU backend built 303 identical masks: 18.1% of that page's rasterisation was `calloc`
    /// under `tiny_skia::Mask::new`, all of it. ADR 0132.
    ///
    /// The comparison is exact — the same path, transform, fill rule and parent — so nothing
    /// here decides that two regions are "close enough". A producer that states two clips one
    /// ten-thousandth of a point apart gets two identifiers, and gets what it asked for.
    ///
    /// # Errors
    ///
    /// Returns [`DisplayListError::TooManyClips`] if the list already holds
    /// `u32::MAX` clips. The bound exists because [`ClipId`] is a `u32`, and because
    /// a document that produces four billion clip regions is hostile rather than
    /// merely complex — refusing it is a resource-exhaustion defence.
    pub fn add_clip(&mut self, clip: Clip) -> Result<ClipId, DisplayListError> {
        let digest = Self::clip_digest(&clip);
        if let Some(candidates) = self.clip_index.get(&digest)
            && let Some(existing) = candidates
                .iter()
                .find(|id| self.clips.get(id.index()) == Some(&clip))
        {
            return Ok(*existing);
        }

        let index = u32::try_from(self.clips.len()).map_err(|_| DisplayListError::TooManyClips)?;
        self.clips.push(clip);
        let id = ClipId(index);
        self.clip_index.entry(digest).or_default().push(id);
        Ok(id)
    }

    /// Registers a soft mask and returns its identifier.
    ///
    /// Stored in a table for the same reason clips are: a mask set by `gs` applies to every
    /// object painted until it is replaced, and duplicating its group per command would
    /// copy the whole group thousands of times over a page of masked text.
    ///
    /// # Errors
    ///
    /// Returns [`DisplayListError::TooManySoftMasks`] if the list already holds `u32::MAX`
    /// of them — the same bound and the same reasoning as [`DisplayList::add_clip`]'s.
    pub fn add_soft_mask(&mut self, mask: SoftMask) -> Result<SoftMaskId, DisplayListError> {
        let index =
            u32::try_from(self.soft_masks.len()).map_err(|_| DisplayListError::TooManySoftMasks)?;
        self.soft_masks.push(mask);
        Ok(SoftMaskId::new(index))
    }

    /// Returns the soft mask with the given identifier.
    ///
    /// Returns `None` only if the identifier came from a different display list, which is a
    /// programming error rather than a document defect.
    #[must_use]
    pub fn soft_mask(&self, id: SoftMaskId) -> Option<&SoftMask> {
        self.soft_masks.get(id.index())
    }

    /// Returns how many soft masks the list holds.
    ///
    /// A backend evaluates each one at target resolution, so this is how many extra
    /// rasters a page costs.
    #[must_use]
    pub fn soft_mask_count(&self) -> usize {
        self.soft_masks.len()
    }

    /// Returns how many clips the list holds.
    ///
    /// Exists for [`crate::Cell`], which repeats a passage of commands and has to tell a clip
    /// the passage built — and which therefore travels with it — from one that was already in
    /// force and is shared by every copy.
    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    /// Returns the commands in painting order.
    #[must_use]
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Restates every solid mark whose matrix has no inverse and carries it onto a line as the
    /// fill of its image on that line — ISO 32000-2 §10.7.4, `doc/todo/11` item 8.
    ///
    /// §10.7.4 applies its rule to a shape whose "coordinates are mapped into device space", and
    /// the rule is stated for exactly the shape such a matrix leaves: "A shape shall be
    /// scan-converted by painting any pixel whose half-open square region intersects the shape, no
    /// matter how small the intersection is", with NOTE 1's "a filling region is considered to
    /// intersect every pixel through which its boundary passes, even if the interior of the
    /// filling region is empty". §8.3.4's third NOTE, which says such a matrix "can result in
    /// unpredictable behaviour", is informative and states no behaviour, so it cannot stand
    /// against a requirement that states one. [`crate::collapsed`] already builds that mark for a
    /// path flat in its own space; a mark carried flat by its matrix is the same shape once it is
    /// stated where it lies, so it is restated there and every backend draws it by that one
    /// construction (trap 2). A fill is its points through its own matrix (ADR 1348); a stroke is
    /// the image of §8.4.3.2's set, whose width is stated in the space the matrix collapsed, as
    /// the fill of the intervals that set covers on the line (ADR 1360). Along a page axis the
    /// restatement is in page space; across the axes it is in the frame whose x-axis is the line.
    ///
    /// What is not restated is left as it was, refused and counted by
    /// [`DisplayList::noninvertible_marks`]: a paint other than a solid colour, which a space with
    /// no inverse cannot position. A mark whose image is a single point is restated as that point,
    /// §8.5.3.3.1's degenerate subpath (ADR 2330). See [`collapsed_by_transform`].
    ///
    /// Nested groups are walked, because a group's elements are marks of this page.
    ///
    /// [`collapsed_by_transform`]: crate::collapsed::collapsed_by_transform
    pub fn restate_collapsed_marks(&mut self) {
        self.bounds.forget();
        restate_collapsed(&mut self.commands);
    }

    /// How many marking commands this list states under a matrix with no inverse, ISO 32000-2
    /// §8.3.4.
    ///
    /// The clause's third NOTE is the standard's whole statement about such a matrix — "all
    /// user coordinates map to the same device coordinates and there is no unique inverse
    /// transformation … can result in unpredictable behaviour" — and what follows from it here
    /// is that the command marks nothing. A page transform is invertible, so a singular command
    /// transform makes the device transform singular too and the whole path lands on a line or
    /// a point: no rasteriser measures an area there, and where the paint is one
    /// [`crate::paint_space`] positions, the mark is refused outright besides.
    ///
    /// Counted, and never made an error, because the two are different failures. Refusing the
    /// raster loses every command that *did* draw, which is what `doc/todo/11` item 8 is; saying
    /// nothing at all leaves a mark silently absent, which is the failure this project has
    /// recorded eleven times (`doc/traps/instruments-and-reports.md` trap 5). `pdf_model`
    /// carries the count out as a report beside every other per-mark refusal (ADR 0482).
    ///
    /// Nested groups are walked, because a group's elements are marks of this page.
    #[must_use]
    pub fn noninvertible_marks(&self) -> usize {
        fn count(commands: &[Command]) -> usize {
            let mut total = 0usize;
            for command in commands {
                total = total.saturating_add(match command {
                    Command::Fill { transform, .. }
                    | Command::Stroke { transform, .. }
                    | Command::Image { transform, .. } => usize::from(transform.invert().is_none()),
                    Command::Group { commands, .. } => count(commands),
                    Command::Shaped { object, shape } => count(std::slice::from_ref(object))
                        .saturating_add(count(std::slice::from_ref(shape))),
                });
            }
            total
        }
        count(&self.commands)
    }

    /// A hash of everything [`Clip`]'s `PartialEq` compares.
    ///
    /// Floating-point values are hashed by their bits, which is stricter than `==` in exactly
    /// one place — `-0.0` and `0.0` hash apart and compare equal — and stricter is the safe
    /// direction here: a missed match costs one extra clip, a false match would clip a page by
    /// the wrong region. `f32::NAN` is unreachable in a clip that any backend can draw.
    fn clip_digest(clip: &Clip) -> u64 {
        let mut hasher = std::hash::DefaultHasher::new();
        for command in clip.path.commands() {
            std::mem::discriminant(command).hash(&mut hasher);
            for value in Self::command_values(command) {
                value.to_bits().hash(&mut hasher);
            }
        }
        for value in [
            clip.transform.a,
            clip.transform.b,
            clip.transform.c,
            clip.transform.d,
            clip.transform.e,
            clip.transform.f,
        ] {
            value.to_bits().hash(&mut hasher);
        }
        std::mem::discriminant(&clip.fill_rule).hash(&mut hasher);
        clip.parent.map(ClipId::index).hash(&mut hasher);
        hasher.finish()
    }

    /// The coordinates one path command names, in order.
    fn command_values(command: &crate::geom::PathCommand) -> Vec<f32> {
        match *command {
            crate::geom::PathCommand::MoveTo(p) | crate::geom::PathCommand::LineTo(p) => {
                vec![p.x, p.y]
            }
            crate::geom::PathCommand::CurveTo(a, b, c) => vec![a.x, a.y, b.x, b.y, c.x, c.y],
            crate::geom::PathCommand::Close => Vec::new(),
        }
    }

    /// Returns the clip with the given identifier.
    ///
    /// Returns `None` only if the identifier came from a different display list,
    /// which is a programming error rather than a document defect.
    #[must_use]
    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.get(id.index())
    }

    /// The region a clip chain admits, in this list's own space, as a bound.
    ///
    /// ISO 32000-2 §8.5.4: "The closed subpaths of this path shall define the area that can be
    /// painted", and each `W` intersects it with what is already there — "the clipping path in
    /// the graphics state shall be set to the intersection of the current clipping path and the
    /// newly constructed path" — so the chain's
    /// region lies inside every one of its paths, and the rectangles that bound them intersect
    /// to a rectangle that bounds it.
    ///
    /// A **bound and never an underestimate**, the same direction [`Command::device_bounds`]
    /// errs in and for the same reason: the corners come from control points, so a curved clip
    /// admits less than this says and never more.
    ///
    /// `None` where the chain admits nothing — an empty clipping path (see
    /// [`Clip::admits_nothing`]) or two paths that do not meet — and where the identifier
    /// belongs to another list. The costly part is each path's hull, which [`Path::hull`]
    /// computes once and keeps, so a chain shared by a thousand commands is walked once.
    #[must_use]
    pub fn clip_bounds(&self, id: ClipId) -> Option<Rect> {
        let mut region: Option<Rect> = None;
        let mut at = Some(id);
        // The chain is a parent list rather than a cycle by construction — `add_clip` can only
        // name a clip already in the table — but a bound keeps a malformed caller from spinning.
        for _ in 0..=self.clips.len() {
            let Some(next) = at else {
                return region;
            };
            let clip = self.clip(next)?;
            let bounds = clip.path.hull()?.mapped(clip.transform);
            region = Some(match region {
                None => bounds,
                Some(region) => region.intersection(bounds)?,
            });
            at = clip.parent;
        }
        region
    }

    /// The rectangle a clip chain **admits wholly**, in this list's own space, or `None` where
    /// it states none this can read.
    ///
    /// ISO 32000-2 §10.7.4 states the clip as an intersection of sets:
    ///
    /// > For clipping, the clipping region consists of the set of pixels that would be included
    /// > by a fill operation. Subsequent painting operations shall affect a region that is the
    /// > intersection of the set of pixels defined by the clipping region with the set of pixels
    /// > for the region to be painted.
    ///
    /// and §8.5.4 says the same of the shape — "\[t]he effective shape is the intersection of the
    /// object's intrinsic shape with the clipping path". An intersection with a region that
    /// **contains** the mark is the mark, so a caller holding a mark inside this rectangle may
    /// draw it with no clip at all and have computed the intersection exactly — with no
    /// composition, and so with no arithmetic for a rasteriser to round differently on the two
    /// sides of one boundary pixel.
    ///
    /// **An *inner* bound, which is the opposite of [`Self::clip_bounds`]**: that one is a
    /// rectangle the region lies inside, and a containment test needs one that lies inside the
    /// region. §8.5.4 makes each `W` intersect the path with what is already there — "the
    /// clipping path in the graphics state shall be set to the intersection of the current
    /// clipping path and the newly constructed path" — so the chain admits the intersection of
    /// its links' rectangles.
    ///
    /// The population is `/BBox` and `re W n`, which is what [`crate::device_rectangle`] reads:
    /// a curved or many-sided region has an inner rectangle too and this does not look for it,
    /// and the answer for everything else is `None`, which keeps the clip. A link that admits
    /// nothing (§8.5.3.3.1's empty path) is `None` for the same reason — it is the caller's
    /// [`Clip::admits_nothing`] to act on, not a containment to take.
    #[must_use]
    pub fn clip_admits(&self, id: ClipId) -> Option<Rect> {
        let mut region: Option<Rect> = None;
        let mut at = Some(id);
        // The chain is a parent list rather than a cycle by construction, and the bound is
        // [`Self::clip_bounds`]'s: a malformed caller must not be able to spin here.
        for _ in 0..=self.clips.len() {
            let Some(next) = at else {
                return region;
            };
            let clip = self.clip(next)?;
            let here = crate::device_rectangle(&clip.path, clip.transform)?;
            region = Some(match region {
                None => here,
                Some(region) => region.intersection(here)?,
            });
            at = clip.parent;
        }
        region
    }

    /// Returns the page bounds in user space, with the origin at the bottom left.
    #[must_use]
    pub fn page_bounds(&self) -> Rect {
        Rect::from_corners(
            Point::new(0.0, 0.0),
            Point::new(self.page_size.width, self.page_size.height),
        )
    }
}

/// Failures that can arise while building a display list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DisplayListError {
    /// More clip regions were added than a [`ClipId`] can address.
    #[error("display list exceeded the maximum of {} clip regions", u32::MAX)]
    TooManyClips,
    /// More soft masks were added than a [`SoftMaskId`] can address.
    #[error("display list exceeded the maximum of {} soft masks", u32::MAX)]
    TooManySoftMasks,
}

/// [`DisplayList::restate_collapsed_marks`]'s walk, over any run of a list's commands: the
/// restatement is a function of the command alone, so a part restated on its own is restated
/// exactly as the whole list would restate it.
fn restate_collapsed(commands: &mut [Command]) {
    for command in commands {
        match command {
            Command::Fill {
                path,
                transform,
                paint: Paint::Solid(_),
                ..
            } => {
                if let Some((flat, frame)) =
                    crate::collapsed::collapsed_by_transform(path, *transform)
                {
                    *path = Arc::new(flat);
                    *transform = frame;
                }
            }
            Command::Stroke {
                path,
                transform,
                stroke,
                paint: paint @ Paint::Solid(_),
                clip,
                mask,
                blend,
            } => {
                if let Some((image, frame)) =
                    crate::collapsed::collapsed_stroke_by_transform(path, stroke, *transform)
                {
                    *command = Command::Fill {
                        path: Arc::new(image),
                        transform: frame,
                        fill_rule: FillRule::NonZero,
                        paint: paint.clone(),
                        clip: *clip,
                        mask: *mask,
                        blend: *blend,
                    };
                }
            }
            Command::Group { commands, .. } => restate_collapsed(commands),
            Command::Shaped { object, shape } => {
                restate_collapsed(std::slice::from_mut(object.as_mut()));
                restate_collapsed(std::slice::from_mut(shape.as_mut()));
            }
            Command::Fill { .. } | Command::Stroke { .. } | Command::Image { .. } => {}
        }
    }
}
