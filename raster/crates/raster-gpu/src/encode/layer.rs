//! A child layer: what becomes one, and the composite that puts it back.
//!
//! ISO 32000-2 §11.4.5 draws a transparency group into a buffer of its own and
//! composites the result once, under the group's blend mode, alpha, clip and soft mask.
//! Three things in a scene reach that: a `Command::Group`; an element whose blend mode
//! is not `Normal`, which §11.3.5 requires to see its *own* backdrop and so is wrapped
//! in an implicit one-element group; and a soft mask, whose group is realised as a plan
//! like any other and reduced before the frame draws (§11.5).
//!
//! They are one module because they are one clause read three ways, and because the
//! fields of a [`ChildOp`] are where the three would drift apart. The composite's own
//! refusal to run — a child whose marks cannot reach a pixel of the plan below it
//! (ADR 0041) — is here too, with the argument for why dropping it draws the same frame
//! written beside the drop rather than in an ADR nobody re-reads.
//!
//! What the compositor *does* with a `ChildOp` is `compose`'s half; what a group means
//! to the walk is this one.

use raster_scene::{BlendMode, Command, Compose, GroupSpec, MaskId, MaskKind};

use super::clips::{OPEN_CLIP, ResolvedClip};
use super::opacity::every_opacity_is_one;
use super::{DrawStyle, Encoder, LayerPlan, Op};
use crate::error::RenderError;
use crate::raster;

/// Composite one finished child layer onto this layer (§11.4.5), exactly once.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChildOp {
    /// Index into `Encoded::layers`.
    pub layer: usize,
    /// §11.3.5 mode, in `BlendMode`'s declaration order (the shader's numbering).
    pub mode: u32,
    /// The group's constant alpha.
    pub alpha: f32,
    /// The group's resolved clip rectangle, device space.
    pub clip_rect: [f32; 4],
    /// Clip-residue placement in the scratch image: region rect then texel origin;
    /// an empty region means no residue.
    pub residue_rect: [f32; 4],
    pub residue_origin: [f32; 2],
    /// §11.4.6's stage this group *is*, when it is one: 0 ordinary, 1 erase by the
    /// group's own alpha, 2 add it (ADR 0033) — or 3, §11.7.4.3's special overprinting
    /// blend mode, whose channels are [`ChildOp::kept`] (`doc/adr/1295`).
    pub compose: u32,
    /// Under `compose == 3`, which colour channels keep the backdrop — red in bit 0,
    /// green in bit 1, blue in bit 2 — and so take `B(Cb, Cs) = Cb` in §11.3.6's formula;
    /// every other channel takes `Cs`. Zero under every other `compose`.
    pub kept: u32,
    /// The group's soft mask, as a mask index.
    pub mask: Option<u32>,
    /// §11.4.5's isolated group (the ordinary case) or §11.4.4's non-isolated one,
    /// whose layer is seeded with the backdrop and interpolated back onto it
    /// (ADR 0019). The implicit one-element groups §11.3.5 needs for a blended
    /// element are isolated: the wrapper is a device trick, not a PDF group.
    pub isolated: bool,
    /// For a non-isolated group composited under a blend mode other than Normal, the
    /// index into `Encoded::layers` of NOTE 4's second accumulator: the same elements
    /// drawn onto transparency, whose alpha is Table 140's group alpha `αg`. The
    /// composite recovers the group's premultiplied colour from it as
    /// `αg × C = E(B) − (1 − αg) × B` (`GroupSpec::isolated` carries the derivation).
    /// `None` everywhere else, where §11.4.4's removal cancels or does not arise.
    pub group_alpha: Option<usize>,
    /// Whether this layer's alpha **is** §11.6.4.2's group shape, which is what lets the
    /// composite meet it with the clip by §8.5.4's intersection rather than by a product
    /// (ADR 0074). Proved from the group's own commands by [`every_opacity_is_one`], or
    /// stated by a caller that sees more of the document (the caller's ADR 11744).
    pub alpha_is_shape: bool,
}

impl ChildOp {
    /// The composite of the implicit one-element group a blended element draws through
    /// (ISO 32000-2 §11.3.5).
    ///
    /// §11.3.5's blend function takes the *group's* backdrop, so an element whose blend
    /// mode is not `Normal` is wrapped in a group holding it alone and composited once,
    /// under the element's own mode — which is what makes the mode see the element's
    /// colour rather than the accumulated layer's.
    ///
    /// The wrapper is a device trick and not a PDF group, and every field this fixes
    /// says so: no group alpha, because the element's paint carries its own; no clip
    /// rectangle and no residue, because the element resolved its clip before it was
    /// wrapped and draws through it inside the layer; no stage of §11.4.6 (ADR 0033's
    /// `compose`), because a group that *is* an erase or a deposit is a group the scene
    /// asked for; and isolated, because a wrapper has no backdrop of its own to seed
    /// (ADR 0019). The soft mask is the one thing the wrapper does take over: the
    /// element is re-encoded without it, so the mask weighs the finished group once
    /// rather than each draw inside it.
    ///
    /// **And its alpha is not known to be its shape** (ADR 0074): the wrapper holds one
    /// element, whose paint alpha is §11.6.4.4's constant *opacity* and lives in this
    /// raster beside its coverage. The element resolved its own clip before it was
    /// wrapped, so there is no clip left at this blit for the distinction to reach — the
    /// `false` costs nothing here and keeps the field meaning one thing.
    ///
    /// Three arms reach this — a fill, a stroke and an image — and while each wrote the
    /// twelve fields out, a field that came to differ between them would have been
    /// three lanes disagreeing about one clause.
    pub(super) fn implicit_blend_group(layer: usize, blend: BlendMode, mask: Option<u32>) -> Self {
        Self {
            layer,
            mode: blend_word(blend),
            alpha: 1.0,
            clip_rect: OPEN_CLIP,
            residue_rect: [0.0; 4],
            residue_origin: [0.0; 2],
            compose: 0,
            kept: 0,
            mask,
            isolated: true,
            group_alpha: None,
            alpha_is_shape: false,
        }
    }

    /// The composite of the layer a fill under §11.7.4.3's mode in a proper subset of the
    /// channels draws through (`doc/adr/1295`).
    ///
    /// Every field but two is [`ChildOp::implicit_blend_group`]'s, for its reasons: the
    /// wrapper is a device trick holding one element, which resolved its own clip inside
    /// the layer, and the soft mask weighs the layer once here. The two are the mode
    /// itself — `compose` 3 with the kept channels — under Normal, because §11.7.4.3's
    /// value *is* the blend function and the builder refused it beside any other.
    pub(super) fn implicit_overprint_group(
        layer: usize,
        kept: [bool; 3],
        mask: Option<u32>,
    ) -> Self {
        Self {
            compose: OVERPRINT_COMPOSE,
            kept: kept_word(kept),
            ..Self::implicit_blend_group(layer, BlendMode::Normal, mask)
        }
    }

    /// The composite of the layer one fill's overlapping portions are drawn into, so that the
    /// object meets its backdrop once (ISO 32000-2 §11.6.2, ADR 9686).
    ///
    /// [`ChildOp::implicit_blend_group`]'s fields under Normal, for its reasons, and the
    /// fill's own `compose` — §11.4.6's two stages and §11.7.4.3's mode included, each of
    /// which a layer can be composited under.
    pub(super) fn implicit_object_group(layer: usize, compose: Compose, mask: Option<u32>) -> Self {
        Self {
            compose: compose_word(compose),
            kept: kept_channels(compose),
            ..Self::implicit_blend_group(layer, BlendMode::Normal, mask)
        }
    }
}

/// `composite.wgsl`'s `compose` word for the operator a layer meets its backdrop under.
fn compose_word(compose: Compose) -> u32 {
    match compose {
        Compose::DestOut => 1,
        Compose::Plus => 2,
        // §11.7.4.3's mode on a group is how a caller states it for a stroke or
        // an image, as an isolated group holding the mark alone (`doc/adr/1295`).
        Compose::DestOver | Compose::DestOverIn(_) => OVERPRINT_COMPOSE,
        // §11.4.6's other two are the group's own model rather than a
        // stage of it: `SrcOver` is the ordinary composite and `Src` is
        // what `knockout` states, which the builder refuses on a group.
        Compose::SrcOver | Compose::Src => 0,
    }
}

/// `composite.wgsl`'s `kept` word beside [`compose_word`]'s: the channels that keep the
/// backdrop's value under §11.7.4.3's mode, and none under any other operator.
fn kept_channels(compose: Compose) -> u32 {
    match compose {
        Compose::DestOver => kept_word([true; 3]),
        Compose::DestOverIn(kept) => kept_word(kept),
        Compose::SrcOver | Compose::Src | Compose::DestOut | Compose::Plus => 0,
    }
}

/// `composite.wgsl`'s `compose` word for §11.7.4.3's special overprinting blend mode.
const OVERPRINT_COMPOSE: u32 = 3;

/// §11.7.4.3's kept channels as `composite.wgsl`'s `kept` bits: red in bit 0, green in
/// bit 1, blue in bit 2.
fn kept_word(kept: [bool; 3]) -> u32 {
    u32::from(kept[0]) | (u32::from(kept[1]) << 1) | (u32::from(kept[2]) << 2)
}

/// A soft mask's realisation plan: its group's layer tree plus the reduction
/// parameters (§11.5, mirrored byte-for-byte against the caller's rule).
#[derive(Debug)]
pub(crate) struct MaskPlan {
    /// Index into `Encoded::layers` of the mask group's plan.
    pub root: usize,
    /// 0 = Alpha (§11.5.2), 1 = Luminosity (§11.5.3).
    pub kind_word: u32,
    /// The luminosity backdrop, device RGB (unused for Alpha).
    pub backdrop: [f32; 3],
    /// §11.6.5.1's transfer table, identity when the scene gave none.
    pub table: [u8; 256],
}

/// §11.3.5's mode numbering for the composite shader: `BlendMode`'s declaration
/// order, which follows the clause's own table.
pub(super) fn blend_word(mode: BlendMode) -> u32 {
    match mode {
        BlendMode::Normal => 0,
        BlendMode::Multiply => 1,
        BlendMode::Screen => 2,
        BlendMode::Overlay => 3,
        BlendMode::Darken => 4,
        BlendMode::Lighten => 5,
        BlendMode::ColorDodge => 6,
        BlendMode::ColorBurn => 7,
        BlendMode::HardLight => 8,
        BlendMode::SoftLight => 9,
        BlendMode::Difference => 10,
        BlendMode::Exclusion => 11,
        BlendMode::Hue => 12,
        BlendMode::Saturation => 13,
        BlendMode::Color => 14,
        BlendMode::Luminosity => 15,
    }
}

impl Encoder<'_> {
    /// The group arm of the command walk: encode the elements into a plan of their own,
    /// then composite that plan once under the group's own spec (ISO 32000-2 §11.4.5).
    ///
    /// A match arm until this round, and its own method now for the reason the rest of
    /// this file is one: every field of the `ChildOp` it ends with is a clause read at
    /// the group, and the two other groups that build one are its neighbours here.
    ///
    /// **`self.style` is deliberately not consulted, and the builder is why** (ADR 0069).
    /// §11.4.6 weights each element of a knockout group by its own source shape, and a
    /// group's shape is §11.3.7.2's union of its elements' — a quantity this raster does
    /// not carry, since a layer's alpha is the union of shape *times opacity*. So a group
    /// composited ordinarily while `self.style` is `Knockout` would be §11.3.6's
    /// composite standing in for the clause's weighted average, which is a
    /// plausible-looking wrong page. `SceneBuilder::check_knockout_element_group` refuses
    /// that scene before it reaches here, and what is left in this position is
    /// [`Compose::DestOut`] and [`Compose::Plus`] — §11.4.6's two stages, which the
    /// caller states and the compositor already draws (ADR 0033). A branch here would be
    /// a second reading of the clause with no shape to read it from.
    pub(super) fn encode_group(
        &mut self,
        spec: &GroupSpec,
        commands: &[Command],
    ) -> Result<(), RenderError> {
        let mask = self.use_mask(spec.mask)?;
        let resolved = self.resolve_clip(spec.clip)?;
        // Inside §11.4.4's second accumulator only alpha is read, and alpha does not
        // depend on the blend mode or the initial backdrop (`group_alpha_walk`).
        let (isolated, blend) = if self.group_alpha_walk {
            (true, BlendMode::Normal)
        } else {
            (spec.isolated, spec.blend)
        };
        let child = self.plan_group_elements(spec, commands)?;
        // A non-isolated group under a blend of its own needs its colour as §11.4.4's
        // Result step states it, and that needs the group alpha NOTE 4 keeps apart: the
        // same elements drawn a second time, onto transparency (`ChildOp::group_alpha`).
        let group_alpha = if !isolated && blend != BlendMode::Normal {
            let outer = std::mem::replace(&mut self.group_alpha_walk, true);
            let accumulator = self.plan_group_elements(spec, commands);
            self.group_alpha_walk = outer;
            Some(accumulator?)
        } else {
            None
        };
        let (residue_rect, residue_origin) = self.plan_group_residue(&resolved)?;
        self.push_op(Op::Child(ChildOp {
            layer: child,
            mode: blend_word(blend),
            alpha: spec.alpha,
            clip_rect: [
                resolved.rect.min.x,
                resolved.rect.min.y,
                resolved.rect.max.x,
                resolved.rect.max.y,
            ],
            residue_rect,
            residue_origin,
            compose: compose_word(spec.compose),
            kept: kept_channels(spec.compose),
            mask,
            isolated,
            group_alpha,
            // §11.4.4 seeds a non-isolated group's buffer with its own backdrop, so its
            // raster's alpha carries the backdrop's as well as the group's and is nobody's
            // shape however opaque the elements are (ADR 0074). Under a blend of its own
            // the composite reads the group alpha instead, which is the group's shape
            // where every opacity is one — and the second accumulator states the same
            // clip meeting for a nested group that the colour walk does, so the two
            // walks' alphas cannot part at a clip edge.
            alpha_is_shape: (spec.isolated || spec.blend != BlendMode::Normal)
                && (spec.alpha_is_shape || every_opacity_is_one(commands)),
        }))
    }

    /// A group's elements, encoded into a plan of their own under the style the group
    /// sets (§11.4.6 binds inside it). What they draw *onto* is `ChildOp::isolated`:
    /// transparent for §11.4.5's group, a copy of the backdrop for §11.4.4's — a
    /// decision the compositor makes when it seeds the layer, not one the elements can
    /// see.
    fn plan_group_elements(
        &mut self,
        spec: &GroupSpec,
        commands: &[Command],
    ) -> Result<usize, RenderError> {
        let outer_style = self.style;
        let child = self.plan_child(|encoder| {
            encoder.style = if spec.knockout {
                DrawStyle::Knockout
            } else {
                DrawStyle::Over
            };
            for (i, command) in commands.iter().enumerate() {
                encoder.command(i, command)?;
            }
            Ok(())
        });
        self.style = outer_style;
        child
    }

    /// Plan a child layer: run `body` with the current plan switched to a fresh
    /// node, restoring on both paths.
    ///
    /// The two drains are the plan boundary: a queued mark belongs to the plan that was
    /// current when the walk reached it, and this is the one place `current_plan` moves
    /// (`parallel`). The second drain runs *inside* the child, before the restore, and
    /// only when the body succeeded — a body that failed is a frame that will be refused.
    ///
    /// **This is also where a frame leaves the replay road**, for every child layer at
    /// once: a group, the implicit group §11.3.5 puts a blended mark in, §11.7.4.3's
    /// layer, a soft mask's plan. A layer is frame-wide state — its plan, its texture, its
    /// composite — and no record rebuilds one (`replay.rs`). The records a body writes
    /// are the marks *inside* the layer, so a replay of them would draw those marks
    /// straight onto the parent without the composite that makes them a group.
    pub(super) fn plan_child(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<(), RenderError>,
    ) -> Result<usize, RenderError> {
        self.unreplayable();
        self.drain_queue()?;
        let child = self.layers.len();
        self.layers.push(LayerPlan::default());
        let outer = self.current_plan;
        self.current_plan = child;
        let result = body(self).and_then(|()| self.drain_queue());
        self.current_plan = outer;
        result?;
        Ok(child)
    }

    /// Realise a referenced soft mask's plan on first use; masks reference only
    /// earlier masks (the builder enforced it), so this terminates.
    pub(super) fn use_mask(&mut self, mask: Option<MaskId>) -> Result<Option<u32>, RenderError> {
        // A soft mask is realised once per frame and sampled by many draws: frame-wide
        // state no record rebuilds, so a frame that uses one re-walks (`replay.rs`).
        if mask.is_some() {
            self.unreplayable();
        }
        let Some(id) = mask else { return Ok(None) };
        let index = id.0 as usize;
        if self.mask_plans[index].is_none() {
            let def = &self.scene.masks()[index];
            let commands = def.commands.clone();
            let (kind_word, backdrop) = match def.kind {
                MaskKind::Alpha => (0, [0.0, 0.0, 0.0]),
                MaskKind::Luminosity { backdrop } => (1, [backdrop.r, backdrop.g, backdrop.b]),
            };
            let table = def
                .transfer
                .as_ref()
                .map_or_else(|| raster_scene::Transfer::identity().0, |t| t.0);
            // A mask's group is realised once per frame and read for its colour as well
            // as its alpha (§11.5.3's luminosity), so it is never drawn as a second
            // accumulator, whichever walk first asked for it.
            let outer_style = self.style;
            let outer_walk = std::mem::replace(&mut self.group_alpha_walk, false);
            let root = self.plan_child(|encoder| {
                encoder.style = DrawStyle::Over;
                for (i, command) in commands.iter().enumerate() {
                    encoder.command(i, command)?;
                }
                Ok(())
            });
            self.style = outer_style;
            self.group_alpha_walk = outer_walk;
            let root = root?;
            self.mask_plans[index] = Some(MaskPlan {
                root,
                kind_word,
                backdrop,
                table,
            });
        }
        Ok(Some(id.0))
    }

    /// A composited group's clip residue, rasterised over its visible region into
    /// the scratch image for the composite pass to sample.
    ///
    /// The region is [`ResolvedClip::mark_bounds`] ∩ target, which for a chain whose
    /// links are all residues is the links' own box rather than the whole page
    /// (ADR 0057). Outside that box the region is what the branch below calls "admit
    /// nothing inside, nothing outside" — so shrinking it drops the group nowhere it
    /// would have contributed, and a group under one curve clip stops costing a
    /// page-sized mask.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[expect(clippy::arithmetic_side_effects, clippy::cast_precision_loss)]
    pub(super) fn plan_group_residue(
        &mut self,
        resolved: &ResolvedClip,
    ) -> Result<([f32; 4], [f32; 2]), RenderError> {
        let Some(_) = resolved.residues else {
            return Ok(([0.0; 4], [0.0; 2]));
        };
        let region = resolved.mark_bounds();
        let vx0 = region.min.x.max(0.0);
        let vy0 = region.min.y.max(0.0);
        let vx1 = region.max.x.min(self.viewport.width as f32);
        let vy1 = region.max.y.min(self.viewport.height as f32);
        if vx0 >= vx1 || vy0 >= vy1 {
            // Clipped to nothing: an empty region, which the composite reads as
            // "admit nothing inside, nothing outside" — the group vanishes, as an
            // empty clip demands. Represent as a 1x1 zero mask.
            let zero = raster::CoverageMask {
                left: 0,
                top: 0,
                width: 1,
                height: 1,
                coverage: vec![0],
            };
            let (sx, sy) = self.pack_scratch(&zero)?;
            return Ok(([0.0, 0.0, 1.0, 1.0], [sx as f32, sy as f32]));
        }
        let left = vx0.floor() as i32;
        let top = vy0.floor() as i32;
        let width = (vx1.ceil() as i32 - left).max(1) as u32;
        let height = (vy1.ceil() as i32 - top).max(1) as u32;
        self.charge_tile(width, height)?;
        // Present by construction: the residues Option was checked above.
        let Some(mask) = self.residue_intersection(resolved, left, top, width, height)? else {
            return Ok(([0.0; 4], [0.0; 2]));
        };
        let (sx, sy) = self.pack_scratch(&mask)?;
        Ok((
            [left as f32, top as f32, vx1.ceil(), vy1.ceil()],
            [sx as f32, sy as f32],
        ))
    }

    /// Append a child composite — unless the clip the composite will apply leaves the
    /// child no pixel of this plan to contribute to, in which case it is dropped
    /// (ADR 0041).
    ///
    /// The child's subtree has already been encoded when this runs, so what is saved is
    /// its *rendering*: a layer texture, a pass per plan below it, and the composite
    /// itself. [`Counters::layers_culled`] reports how often that happened, since a
    /// saving nobody counts is a saving nobody can check.
    ///
    /// **Why dropping it draws the same frame**, for each of the five things
    /// `composite.wgsl` can be. Write `b` for the backdrop the pass reads, `s` for the
    /// child's pixel and `w` for the group's constant alpha times its soft mask, its
    /// clip coverage and its clip residue. [`child_contribution`] establishes that at
    /// every pixel of this plan either `s = 0` or `w = 0` — the first outside the
    /// child's own marks, the second outside its clip rectangle — and both branches of
    /// each formula land on `b`:
    ///
    /// - §11.3.6, the ordinary composite: `co = as·(1−ab)·Cs + ab·(1−as)·Cb +
    ///   as·ab·B(Cb, Cs)` with `as = s.a·w = 0` is `ab·Cb`, and `ao = as + ab·(1−as)` is
    ///   `ab`. The pass writes back the backdrop it read.
    /// - §11.4.6 stage 1, the erase this group *is* when `compose == 1` (ADR 0033):
    ///   `P' = (1 − f) × P` with the group's alpha as the shape `f`, so
    ///   `b × (1 − s.a·w)` = `b`. **An erase weighted by a shape that is zero everywhere
    ///   erases nothing** — which is the case worth stating, because a wrong cull here
    ///   would show as a hole rather than as a missing mark.
    /// - §11.4.6 stage 2, the deposit: `P' = P + S`, so `b + s·w` = `b`.
    /// - §11.4.4, the non-isolated group: `mix(b, s, w)`. Its layer was seeded with a
    ///   texel-for-texel copy of this very accumulator and nothing wrote the accumulator
    ///   in between, so wherever the child marked nothing `s` *is* `b` and the
    ///   interpolation is `b` for any weight; wherever `w` is zero it is `b` again.
    ///   A seeded plan also takes its parent's region rather than its own (ADR 0038), so
    ///   this is the one case the compositor's own `region.meet` can never catch, and
    ///   the only place it can be caught is here.
    ///
    /// - §11.4.4 under a blend of the group's own: §11.3.6 again, with the source the
    ///   group `(E(B) − (1 − αg) × B, αg)` recovers. Wherever the child marked nothing
    ///   its seeded texel is `b` and its group alpha is zero, so the source is zero and
    ///   the first bullet's argument lands on `b`; wherever `w` is zero, likewise.
    ///
    /// The staged pair and the non-isolated group cannot combine — `SceneBuilder`
    /// refuses `DestOut`/`Plus` on a group that is not isolated, because §11.4.4's seed
    /// would put the backdrop's alpha into the shape those stages read — so the second
    /// and third bullets are always about a group whose `s` is its own marks alone.
    ///
    /// [`Counters::layers_culled`]: crate::frame::Counters::layers_culled
    /// [`child_contribution`]: Self::child_contribution
    pub(super) fn push_child(&mut self, child: ChildOp) {
        let Some(contribution) = self.child_contribution(&child) else {
            self.culled_layers = self.culled_layers.saturating_add(1);
            return;
        };
        self.plan_mut().mark(contribution);
        self.plan_mut().ops.push(Op::Child(child));
    }

    /// The rectangle a child layer can put on the plan that composites it — its own
    /// marks held to the clip the composite applies to them — or `None` when that
    /// rectangle holds no device pixel.
    ///
    /// Two ways to reach `None`, and they are different situations with the same answer:
    /// a child whose `bounds` are `None` **marked nothing at all**, so its texture is a
    /// cleared texel and `s = 0` everywhere; a child whose bounds miss its clip marked
    /// something the composite's `clip_coverage` will multiply by zero. The first is not
    /// necessarily an empty group — an image with a singular placement and a fill of an
    /// empty outline both draw nothing while being perfectly well-formed commands.
    ///
    /// **Emptiness is decided at pixel granularity, not on area**, because that is the
    /// granularity the composite works at: `clip_coverage` is the overlap of the whole
    /// pixel cell with the clip rectangle, and `s` is one colour for the whole pixel
    /// however little of it the child marked. A pixel `p` can therefore carry a
    /// contribution only if `[p, p+1)²` overlaps the bounds *and* the clip with positive
    /// area, and the integers that do lie in `[floor(min), ceil(max))` for each — so the
    /// test is that the intersection, rounded **out**, is empty. Rounding in instead
    /// would drop a real half-covered edge pixel; testing positive area instead would
    /// cull a bounds and a clip that abut at a fractional coordinate and still share a
    /// pixel between them.
    ///
    /// A plan marks nothing outside its bounds — every lane's rectangle is exactly what
    /// its instance draws (ADR 0036) — which is what makes `s = 0` outside them a fact
    /// about the texture rather than a hope.
    ///
    /// The lookup below cannot miss: `plan_child` hands back the index it has just
    /// pushed. Treating a miss as nothing to contribute is the safe direction regardless,
    /// since the compositor indexes that list without a bound of its own.
    fn child_contribution(&self, child: &ChildOp) -> Option<[f32; 4]> {
        let bounds = self.layers.get(child.layer)?.bounds?;
        let clip = child.clip_rect;
        let reach = [
            bounds[0].max(clip[0]),
            bounds[1].max(clip[1]),
            bounds[2].min(clip[2]),
            bounds[3].min(clip[3]),
        ];
        let holds_a_pixel =
            reach[0].floor() < reach[2].ceil() && reach[1].floor() < reach[3].ceil();
        holds_a_pixel.then_some(reach)
    }
}
