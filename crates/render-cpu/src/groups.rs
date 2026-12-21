//! Transparency groups — ISO 32000-2 §11.4: a group's elements drawn onto a buffer of their own
//! and composited onto the page once, isolated or not, knockout or not.
//!
//! An isolated group starts on transparency (§11.4.5) and a non-isolated one on a copy of the page
//! (§11.4.4); [`CpuRasterizer::draw_group`] states how each comes back.

use std::sync::Arc;

use pdf_render::{BackendError, ClipId, Command, DisplayList, MAX_GROUP_DEPTH, SoftMaskId};

use crate::compose::Compose;
use crate::mask_cache::{Admitted, MaskCache};
use crate::surface::{Band, Shown, Surface, band_pixels, marks_extent, window_pixels};
use crate::{CpuRasterError, CpuRasterizer, blend, scan};

impl CpuRasterizer {
    /// Composites one transparency group (ISO 32000-2 §11.4.1).
    ///
    /// The elements are drawn onto a buffer the size of this surface and the result is then
    /// painted onto the page once, under the group's own constant alpha and blend mode.
    /// Compositing the elements one at a time onto the page instead is what §11.6.6's
    /// initialisation of the alpha constants exists to prevent, and is visibly different
    /// wherever two elements overlap.
    ///
    /// The buffer covers the whole surface rather than the group's band because the elements'
    /// clips are resolved against the surface, so their bands are its rows; a band-sized
    /// buffer would need every one of them shifted, and one coordinate system that is right
    /// beats two that have to agree. What comes back from it is only the part the group can
    /// change — its window ([`group_window`], ADR 5461) — and a group that can change nothing
    /// is not drawn.
    ///
    /// # The two backdrops, and the two ways the buffer comes back
    ///
    /// An **isolated** group starts on transparency — §11.4.5's initial backdrop — and comes
    /// back with source-over. A **non-isolated** one starts as a *copy of the page*, which is
    /// §11.4.4's own model, and comes back one of two ways.
    ///
    /// Under §11.3.3's **Normal** blend function at the `Do` it comes back as the
    /// interpolation `Command::Group`'s `isolated` derives: `(1 − w) × page + w × buffer`,
    /// with `w` the group's constant alpha times its soft mask at the pixel — §11.4.4's
    /// removal and the re-compositing having cancelled. Outside the group's marks the buffer
    /// still *is* the page, and the interpolation of a value with itself is that value, so the
    /// copy costs the region nothing.
    ///
    /// Under **any other mode** nothing cancels, so §11.4.4's result step is performed for
    /// itself ([`CpuRasterizer::remove_the_backdrop`]) and the group is then painted like any
    /// other single object — the clause's own sentence, that the result "shall then be treated
    /// as if it were a single object, which in turn is composited with the group's backdrop".
    ///
    /// # Errors
    ///
    /// Returns [`CpuRasterError::UnsupportedCommand`] for a non-isolated group carrying
    /// anything the collapse above does not hold for; `pdf-model` guarantees it does not
    /// build one, and refusing keeps that from becoming a silence.
    pub(crate) fn draw_group(
        &self,
        pixmap: &mut tiny_skia::PixmapMut<'_>,
        list: &DisplayList,
        group: Group<'_>,
        surface: Surface,
        masks: &mut MaskCache,
        depth: usize,
    ) -> Result<(), CpuRasterError> {
        let depth = depth.saturating_add(1);
        if depth > MAX_GROUP_DEPTH {
            return Err(BackendError::GroupsTooDeep {
                depth,
                limit: MAX_GROUP_DEPTH,
            }
            .into());
        }

        // The band is taken first so that a group whose clip admits no row costs nothing at
        // all — not even the buffer.
        let Some(Admitted { band, admits, .. }) =
            masks.group_admits(list, group.clip, group.mask)?
        else {
            return Ok(());
        };
        let reach = group_window(list, &group, surface, band, admits);
        #[cfg(test)]
        let reach = if masks.whole.groups {
            Reach::Surface
        } else {
            reach
        };
        let window = match reach {
            Reach::Nothing => return Ok(()),
            Reach::Window(window) => Some(window),
            Reach::Surface => None,
        };

        // What the group composites back is its window where it has one, and the band across
        // the surface where it has not, so that is what it is charged — before any of it
        // (`crate::composited`).
        let charged = window.map_or(
            u64::from(band.height).saturating_mul(u64::from(surface.width())),
            |window| u64::from(window.height).saturating_mul(u64::from(window.width)),
        );
        masks.composited.charge(charged)?;
        // The buffer the group finishes in, held for as long as this call holds it; what its
        // construction keeps beside it is held in `group_buffer` (`crate::live_surfaces`).
        let live = Arc::clone(&masks.live);
        let _finished = live.hold(1, surface)?;

        // §11.6.6, §11.7.2: a group with a blending colour space of its own is composited
        // in it and converted out at the end — two passes over the same geometry, resolved
        // per pixel, exactly the page-level construction in `rasterize` one scope down.
        // §11.4.6 with `isolated: false` is the other construction with a buffer discipline
        // of its own; everything else is one buffer and one pass.
        let mut buffer =
            self.group_buffer(pixmap, list, &group, (surface, band, window), masks, depth)?;

        // The elements may have evicted the soft mask this group is painted through, since
        // they share the cache; rebuilding it is what makes eviction safe here as it is for
        // a clip.
        if let Some(id) = group.mask {
            self.build_soft_mask(list, id, surface, masks, depth)?;
        }

        // Resolved again rather than held across the recursion: the elements' own clips
        // share this cache and may have evicted the entry, and a rebuilt mask is the mask
        // that was dropped — see `a_rebuilt_mask_is_the_mask_that_was_evicted`.
        let Some(Admitted { mask: clip, .. }) = masks.group_admits(list, group.clip, group.mask)?
        else {
            return Ok(());
        };

        // Negative, because the buffer covers the whole surface and the rows drawn into
        // start at the band's first row. Both are page rows, so the difference is what the
        // buffer has to be shifted by.
        let top = i32::try_from(band.top.saturating_sub(surface.rows.top)).map_err(|_| {
            CpuRasterError::Misplaced {
                width: surface.width(),
                height: band.height,
            }
        })?;

        // The mask the blit still owes, which is none where §8.5.4's intersection has already
        // folded it into the buffer — see `group_blit_mask`.
        let blit_mask = group_blit_mask(&mut buffer, &group, (surface, band, top), clip);

        let mut rows = band
            .rows(pixmap, surface)
            .ok_or(CpuRasterError::Misplaced {
                width: surface.width(),
                height: band.height,
            })?;
        // A computed mode composites through a layer of the band's rows (`composite_back`).
        let _layer = group
            .into
            .computed(group.blend)
            .map(|_| live.hold(1, surface))
            .transpose()?;
        let composited = match window {
            None => composite_back(&mut rows, &buffer, top, &group, blit_mask),
            Some(window) => composite_window(
                &mut rows,
                &buffer,
                (surface, band, window),
                &group,
                blit_mask,
            ),
        };
        // The next group of this band draws into it, clearing only what it will read
        // (ADR 5565).
        masks.give_back_group_buffer(buffer);
        composited
    }
}

/// Composites `window` of a group's finished `buffer`, which covers `surface`, onto `rows`, the
/// band's rows of the surface, through `blit_mask`: [`composite_back`] over the window alone.
///
/// # Errors
///
/// As [`composite_back`], and [`CpuRasterError::Misplaced`] if the window does not lie inside the
/// band.
fn composite_window(
    rows: &mut tiny_skia::PixmapMut<'_>,
    buffer: &tiny_skia::Pixmap,
    (surface, band, window): (Surface, Band, Shown),
    group: &Group<'_>,
    blit_mask: Option<&tiny_skia::Mask>,
) -> Result<(), CpuRasterError> {
    // Only the window comes back (ADR 5461): its pixels of the band, the buffer and the
    // mask are cut out, composited by the very per-pixel arithmetic the band would have
    // been, and the band's are put back. Every pixel outside it is one the composite would
    // have left as it found it ([`group_window`]), and inside it each pixel is computed
    // from the same three values as before, so the page is the same to the byte.
    let in_band = Shown {
        top: window.top.saturating_sub(band.top),
        ..window
    };
    let at_band = Surface::showing(
        surface.page,
        Shown {
            left: surface.shown.left,
            top: 0,
            width: surface.width(),
            height: band.height,
        },
    );
    let mut part = cut_window(&rows.as_ref(), at_band, in_band)?;
    let drawn = cut_window(
        &buffer.as_ref(),
        Surface::showing(
            surface.page,
            Shown {
                left: surface.shown.left,
                top: 0,
                width: surface.width(),
                height: surface.rows.height,
            },
        ),
        Shown {
            top: window.top.saturating_sub(surface.rows.top),
            ..window
        },
    )?;
    let mask = blit_mask
        .map(|mask| cut_mask(mask, at_band, in_band))
        .transpose()?;
    composite_back(&mut part.as_mut(), &drawn, 0, group, mask.as_ref())?;
    put_window(rows, at_band, in_band, &part)
}

/// Composites a group's finished `buffer` onto `rows`, whose first row is the buffer's row
/// `from_row`, through `mask` — the three ways [`CpuRasterizer::draw_group`] brings a buffer back.
///
/// # Errors
///
/// [`CpuRasterError::Allocation`] if the layer a computed blend mode is composited through
/// cannot be reserved.
fn composite_back(
    rows: &mut tiny_skia::PixmapMut<'_>,
    buffer: &tiny_skia::Pixmap,
    from_row: i32,
    group: &Group<'_>,
    mask: Option<&tiny_skia::Mask>,
) -> Result<(), CpuRasterError> {
    let paint = tiny_skia::PixmapPaint {
        opacity: group.alpha.clamp(0.0, 1.0),
        // `Compose::mode` reads the group's own blend where the group composites
        // ordinarily, and §11.4.6's operator where it is half of a shaped element —
        // whose blend mode the clause leaves nothing to blend against.
        blend_mode: group.into.mode(group.blend),
        // The buffer is drawn at 1:1 with no transform, so no sample is ever
        // interpolated and the quality setting cannot change a pixel.
        quality: tiny_skia::FilterQuality::Nearest,
    };

    // §11.4.4's own model, for a group whose elements were drawn onto a copy of the
    // page: `(1 − w) × page + w × buffer`, with `w` the group's constant alpha times its
    // soft mask at the pixel. One pass over the band rather than two Porter-Duff draws,
    // for the rounding reason `blend::interpolate` records. The whole band is walked
    // because outside the group's marks the buffer *is* the page and the interpolation
    // has to put it back unchanged — which it does, exactly, and cheaply.
    // Only under §11.3.3's Normal blend function: the interpolation *is* the removal
    // composited back, and a group whose `Do` states another mode had its backdrop
    // removed above and is composited as one object by the blit below.
    if !group.isolated && group.blend == pdf_render::BlendMode::Normal {
        // A **non-isolated** group's raster is still composited through its clip as a
        // product, and here that is the buffer's own construction rather than a reading
        // of §10.7.4: §8.5.4 does give a group a shape for the clip to intersect — "the
        // shape of a transparency group … shall be influenced … by the [clipping path] in
        // effect at the time the group's results are painted onto its backdrop" — and this
        // buffer started as a copy of the page, so what its alpha holds is the backdrop's
        // unioned with the group's and not that shape. The interpolation buries the
        // group's own shape inside `E(B)` besides, where no factor can reach it.
        // `doc/todo/11` item 4 carries it; ADR 0492 pays the isolated case above.
        blend::interpolate(rows, buffer, from_row.unsigned_abs(), paint.opacity, mask);
        return Ok(());
    }

    // §11.3.5.3's four modes are this backend's own (ADR 0047) and §11.7.4.3's is in no
    // rasteriser at all, and a group reaches both by the same two steps a command does:
    // the group's clip, alpha and offset are applied onto transparency, and the result is
    // composited by `blend`. The extra buffer is the price of the mode, not of every group.
    if let Some(mode) = group.into.computed(group.blend) {
        let mut layer = crate::buffer::pixmap(rows.width(), rows.height())?;
        layer.as_mut().draw_pixmap(
            0,
            from_row.saturating_neg(),
            buffer.as_ref(),
            &tiny_skia::PixmapPaint {
                blend_mode: tiny_skia::BlendMode::SourceOver,
                ..paint
            },
            tiny_skia::Transform::identity(),
            mask,
        );
        blend::composite(rows.pixels_mut(), layer.pixels(), mode);
        return Ok(());
    }

    rows.draw_pixmap(
        0,
        from_row.saturating_neg(),
        buffer.as_ref(),
        &paint,
        tiny_skia::Transform::identity(),
        mask,
    );
    Ok(())
}

impl CpuRasterizer {
    /// The buffer a group's elements are composited into, drawn and ready to be painted onto
    /// the parent.
    ///
    /// Three constructions, and the comment at the call site says which clause each answers:
    /// §11.6.6's own blending colour space, §11.4.6's non-isolated knockout group, and
    /// otherwise one pass onto [`initial_backdrop`]'s backdrop, followed for a non-isolated
    /// group under a mode of its own by §11.4.4's result step
    /// ([`CpuRasterizer::remove_the_backdrop`]).
    ///
    /// # Errors
    ///
    /// As [`CpuRasterizer::encode`], plus [`CpuRasterError::Allocation`], [`CpuRasterError::Misplaced`] and the refusals
    /// [`initial_backdrop`], [`CpuRasterizer::composite_in_own_space`] and
    /// [`CpuRasterizer::knockout_on_backdrop`] state.
    fn group_buffer(
        &self,
        pixmap: &tiny_skia::PixmapMut<'_>,
        list: &DisplayList,
        group: &Group<'_>,
        (surface, band, window): (Surface, Band, Option<Shown>),
        masks: &mut MaskCache,
        depth: usize,
    ) -> Result<tiny_skia::Pixmap, CpuRasterError> {
        // What each construction keeps beside the buffer it finishes in, while deeper groups
        // draw (`crate::live_surfaces`): §11.7.2's black half; §11.4.6's backdrop, transparency
        // and two scratches, and under a mode of its own Table 140's group alpha and a third
        // scratch; §11.4.4's second run onto transparency.
        let beside = match group.blending {
            Some(pdf_render::GroupBlending::FourComponents { .. }) => 1,
            Some(_) => 0,
            None if !group.isolated && group.compose == Compose::Knockout => {
                if group.blend == pdf_render::BlendMode::Normal {
                    4
                } else {
                    6
                }
            }
            None => u64::from(!group.isolated && group.blend != pdf_render::BlendMode::Normal),
        };
        let _beside = Arc::clone(&masks.live).hold(beside, surface)?;
        if let Some(blending) = group.blending {
            return self.composite_in_own_space(list, blending, group, surface, masks, depth);
        }
        if !group.isolated && group.compose == Compose::Knockout {
            return self.knockout_on_backdrop(pixmap, list, group, surface, band, masks, depth);
        }
        let reused = masks.take_group_buffer(surface.width(), surface.rows.height);
        let mut buffer = initial_backdrop(pixmap, surface, band, group, (reused, window))?;
        self.encode(
            &mut buffer.as_mut(),
            list,
            group.commands,
            surface,
            masks,
            depth,
            group.compose,
        )?;
        if !group.isolated && group.blend != pdf_render::BlendMode::Normal {
            self.remove_the_backdrop(
                (&mut buffer, pixmap.as_ref()),
                list,
                group,
                (surface, band),
                masks,
                depth,
            )?;
        }
        Ok(buffer)
    }

    /// ISO 32000-2 §11.4.4's result step, for the non-isolated group whose `Do` composites
    /// under anything but §11.3.3's Normal blend function.
    ///
    /// Under Normal the removal cancels against the re-compositing and the two steps collapse
    /// to [`blend::interpolate`]; under any other mode they do not, and the group's own colour
    /// and Table 140's group alpha are both needed. §11.4.4's NOTE 4 says where the second
    /// comes from:
    ///
    /// > For shape and alpha, backdrop removal can be accomplished by maintaining two sets of
    /// > variables to hold the accumulated values.
    ///
    /// This is that second set — the same elements run again onto transparency, whose
    /// accumulated alpha *is* `αgn`, because §11.4.8's recurrence for shape and alpha reads no
    /// colour and so answers the same whatever backdrop the first run was given.
    /// [`blend::remove_backdrop`] then rewrites `buffer` into Table 139's `C` and `α`, which
    /// the caller composites once as one object.
    ///
    /// **It costs a second run of the elements**, and it is paid only here: `pdf-model` emits
    /// this combination for a group that is non-isolated, non-knockout, outside every knockout
    /// group, holds an element that blends, and is composited under a mode of its own.
    ///
    /// **Priced on the first corpus page that reaches it** —
    /// `doc/pdf.js/test/pdfs/issue12798_page1_reduced.pdf`, whose two groups are both
    /// §11.7.4's implicit construction under `/Multiply` (ADR 1206). `callgrind_rasterise`,
    /// 20 draws, one sitting, two arms from one tree with this call planted away in the second:
    /// 6 225 323 395 → 6 668 515 460, **+443 192 065 instructions, +7.12%**, or 22.2 M a draw.
    /// The elements re-run are the group's own, so the figure is the page's marks rather than a
    /// constant; what bounds it is that no other page of the curated corpora reaches this branch
    /// at all, and that a page stating no group under a mode of its own pays the one comparison
    /// at the call site.
    ///
    /// # Errors
    ///
    /// As [`CpuRasterizer::encode`], plus [`CpuRasterError::Allocation`] for the second buffer.
    fn remove_the_backdrop(
        &self,
        (buffer, backdrop): (&mut tiny_skia::Pixmap, tiny_skia::PixmapRef<'_>),
        list: &DisplayList,
        group: &Group<'_>,
        (surface, band): (Surface, Band),
        masks: &mut MaskCache,
        depth: usize,
    ) -> Result<(), CpuRasterError> {
        let mut own = crate::buffer::pixmap(surface.width(), surface.rows.height)?;
        self.encode(
            &mut own.as_mut(),
            list,
            group.commands,
            surface,
            masks,
            depth,
            group.compose,
        )?;
        blend::remove_backdrop(buffer, backdrop, &own, band_pixels(surface, band));
        Ok(())
    }

    /// Composites a group's elements in the blending colour space the group states, and
    /// converts the result out (ISO 32000-2 §11.6.6, §11.7.2).
    ///
    /// §11.7.2: "all blending and compositing computations shall be done in that space",
    /// and "\[t]he resulting colours shall then be interpreted in the group's colour space
    /// when the group is subsequently composited with its backdrop". For four components the
    /// first sentence is two `encode` passes — §11.3.4 composites per component, so four
    /// components are two passes of three, the same construction `rasterize` applies to
    /// §11.4.7's page — and the second is `pdf_render::blending::resolve`; for one component
    /// through a curve it is one pass with every colour painted as its component, and
    /// `pdf_render::blending::resolve_grey`; for three CIE-based components it is one pass
    /// with every colour painted as its components, and `pdf_render::blending::resolve_cube`.
    /// Each runs before the caller paints the buffer onto the parent. The group is isolated
    /// by `pdf_render::GroupBlending`'s own guarantee, so every pass starts on transparency.
    ///
    /// # Errors
    ///
    /// As [`CpuRasterizer::encode`], plus [`CpuRasterError::UnsupportedCommand`] for a
    /// non-isolated group carrying a space of its own, which `pdf-model` never builds.
    fn composite_in_own_space(
        &self,
        list: &DisplayList,
        blending: &pdf_render::GroupBlending,
        group: &Group<'_>,
        surface: Surface,
        masks: &mut MaskCache,
        depth: usize,
    ) -> Result<tiny_skia::Pixmap, CpuRasterError> {
        if !group.isolated {
            return Err(CpuRasterError::UnsupportedCommand(
                "a non-isolated group cannot composite in a blending colour space of its \
                 own: §11.6.6 inherits its space from the parent (ISO 32000-2 §11.6.6)"
                    .to_owned(),
            ));
        }
        let mut composited = crate::buffer::pixmap(surface.width(), surface.rows.height)?;
        self.encode(
            &mut composited.as_mut(),
            list,
            group.commands,
            surface,
            masks,
            depth,
            group.compose,
        )?;
        match blending {
            pdf_render::GroupBlending::FourComponents { space, black } => {
                let mut ink = crate::buffer::pixmap(surface.width(), surface.rows.height)?;
                self.encode(
                    &mut ink.as_mut(),
                    list,
                    black,
                    surface,
                    masks,
                    depth,
                    group.compose,
                )?;
                pdf_render::resolve_blending(composited.data_mut(), ink.data(), space);
            }
            pdf_render::GroupBlending::OneComponent { curve } => {
                pdf_render::resolve_grey(composited.data_mut(), curve);
            }
            pdf_render::GroupBlending::ThreeComponents { cube } => {
                pdf_render::resolve_cube(composited.data_mut(), cube);
            }
        }
        Ok(composited)
    }

    /// Accumulates §11.4.6's two stages for a non-isolated knockout group, whose initial
    /// backdrop is the group's own.
    ///
    /// > In a knockout group, each individual element shall be composited with the group's
    /// > initial backdrop rather than with the stack of preceding elements in the group.
    ///
    /// The clause's two stages, per element: a) "\[c]omposite the source object with the
    /// group's initial backdrop, disregarding the object's shape and using a source shape
    /// value of 1.0 everywhere", then b) "\[c]ompute a weighted average of this result with
    /// the object's immediate backdrop, using the source shape as the weighting factor".
    /// Stage a) is the element drawn onto a scratch copy of the backdrop `B` — its blend
    /// mode, opacity and soft mask all applied, against `B` — and stage b) is
    /// [`blend::knockout_average`], with the element's shape read per pixel off its
    /// [`Command::Shaped`] shape half, which `pdf-model` guarantees every element carries.
    ///
    /// Drawing the object bakes its shape into the scratch where stage a) asks for a shape
    /// of 1.0 everywhere, and the identity `f × E = scratch − (1 − f) × B` (see
    /// [`blend::knockout_average`]) is what takes it back out, so the accumulation is the
    /// clause's arithmetic and not an approximation of it. The buffer starts as `B` — the
    /// accumulation's own initial value — and the caller's non-isolated completion then
    /// interpolates it with the page by the group's alpha, which is the collapse of
    /// §11.4.4's backdrop removal against §11.3.3's recompositing under the Normal blend
    /// function (ADR 0307's formula; ADR 0237's cancellation, unchanged by knockout).
    ///
    /// # Under a blend mode of the group's own
    ///
    /// Where the `Do` composites under another mode that collapse is not available, and
    /// §11.4.4 says what the group's result is composited with and under which function:
    ///
    /// > In those formulas, the colour, shape, and alpha ( C, 𝑓 , and α ) calculated by the
    /// > group compositing function shall be used, respectively, as the source colour 𝐶𝑠 ,
    /// > the object shape 𝑓 j , and the object alpha α j .
    ///
    /// So the accumulation is taken through §11.4.4's result step before it leaves — the
    /// step §11.4.8 states once for every kind of group — and the caller composites the
    /// result as one object under the group's own mode, exactly as it does for a
    /// non-knockout group ([`CpuRasterizer::remove_the_backdrop`]). The step needs Table
    /// 140's group alpha beside the accumulation, and §11.4.8 gives it for a knockout group
    /// as `αgᵢ = (1 − fsᵢ) × αgᵢ₋₁ + αsᵢ` — the same stage b) with a transparent initial
    /// backdrop, since the group alpha excludes it. That is a second accumulation of the
    /// same elements onto transparency, weighted by the same stated shapes, and it is paid
    /// only here (ADR 1305).
    ///
    /// # Errors
    ///
    /// As [`CpuRasterizer::encode`], plus [`CpuRasterError::UnsupportedCommand`] where a
    /// guarantee `pdf-model` states for the combination does not hold: every element a
    /// [`Command::Shaped`], the group composited by Over rather than as a stage of an
    /// enclosing knockout group.
    #[expect(
        clippy::too_many_arguments,
        reason = "one arm of `draw_group`'s buffer construction, carrying what the \
                  recursion carries plus the band the backdrop is copied to"
    )]
    fn knockout_on_backdrop(
        &self,
        pixmap: &tiny_skia::PixmapMut<'_>,
        list: &DisplayList,
        group: &Group<'_>,
        surface: Surface,
        band: Band,
        masks: &mut MaskCache,
        depth: usize,
    ) -> Result<tiny_skia::Pixmap, CpuRasterError> {
        if group.into != Compose::Over {
            return Err(CpuRasterError::UnsupportedCommand(
                "a non-isolated knockout group drawn as a stage of an enclosing knockout \
                 group has no page for its initial backdrop to be copied from \
                 (ISO 32000-2 §11.4.6 NOTE 6)"
                    .to_owned(),
            ));
        }
        let misplaced = || CpuRasterError::Misplaced {
            width: surface.width(),
            height: surface.rows.height,
        };
        // The group's initial backdrop, retained beside the accumulation: every element
        // composites against *it*, not against what earlier elements left. Copied to the
        // group's band by ADR 0328's own argument, which carries over unchanged: the only
        // reader of this construction's result is the caller's band-rows interpolation, the
        // per-element scratches below are clones of this buffer and so hold the same rows,
        // and no operation moves a value between rows — so a row outside the band, which
        // here is transparency rather than the page, can never reach the page.
        let mut backdrop = crate::buffer::pixmap(surface.width(), surface.rows.height)?;
        let stride = (surface.width() as usize).saturating_mul(4);
        let start = (band.top.saturating_sub(surface.rows.top) as usize).saturating_mul(stride);
        let end = start.saturating_add((band.height as usize).saturating_mul(stride));
        let source = pixmap
            .as_ref()
            .data()
            .get(start..end)
            .ok_or_else(misplaced)?;
        backdrop
            .data_mut()
            .get_mut(start..end)
            .ok_or_else(misplaced)?
            .copy_from_slice(source);
        let mut accumulated = backdrop.clone();
        // Table 140's group alpha, kept only where §11.4.4's result step will read it: the
        // Normal composite at the `Do` is the collapse above and needs no second set.
        let transparent = crate::buffer::pixmap(surface.width(), surface.rows.height)?;
        let mut group_alpha =
            (group.blend != pdf_render::BlendMode::Normal).then(|| transparent.clone());
        // The per-element scratches, made once for the group and put back after each element
        // over the rows it touched, which `knockout_average` reports: outside them each already
        // holds what a fresh copy would, so the next element starts from exactly the buffer a
        // new one would give it. Made fresh per element they cost three surface-sized
        // allocations and copies an element: `examples/knockout_elements --once` (500 elements of
        // 10 by 10 at 1600 by 1000, one draw under Normal and one under Multiply, release) counted
        // 42.85 G instructions under callgrind that way and 24.72 G this way, to the same digests
        // (ADR 9024). The cost is one restore of the rows an element touched; the average still
        // reads the band once an element, which the blit bound charges.
        let mut composed = backdrop.clone();
        let mut stated = transparent.clone();
        let mut alone = group_alpha.as_ref().map(|_| transparent.clone());
        for element in group.commands {
            let Command::Shaped { object, shape } = element else {
                return Err(CpuRasterError::UnsupportedCommand(
                    "an element of a non-isolated knockout group must state its shape \
                     apart from its alpha (ISO 32000-2 §11.4.6)"
                        .to_owned(),
                ));
            };
            // Stage a): the element against the initial backdrop, in the scratch.
            self.encode(
                &mut composed.as_mut(),
                list,
                std::slice::from_ref(object),
                surface,
                masks,
                depth,
                Compose::Over,
            )?;
            // §11.6.4.2's shape, drawn onto transparency so its alpha *is* the shape.
            self.encode(
                &mut stated.as_mut(),
                list,
                std::slice::from_ref(shape),
                surface,
                masks,
                depth,
                Compose::Over,
            )?;
            let touched = blend::knockout_average(&mut accumulated, &backdrop, &composed, &stated);
            // The same stage b) with a transparent initial backdrop, whose alpha is `αgᵢ`.
            if let (Some(group_alpha), Some(alone)) = (group_alpha.as_mut(), alone.as_mut()) {
                self.encode(
                    &mut alone.as_mut(),
                    list,
                    std::slice::from_ref(object),
                    surface,
                    masks,
                    depth,
                    Compose::Over,
                )?;
                let drawn = blend::knockout_average(group_alpha, &transparent, alone, &stated);
                restore(alone, &transparent, drawn).ok_or_else(misplaced)?;
            }
            restore(&mut composed, &backdrop, touched.clone()).ok_or_else(misplaced)?;
            restore(&mut stated, &transparent, touched).ok_or_else(misplaced)?;
        }
        if let Some(group_alpha) = group_alpha {
            blend::remove_backdrop(
                &mut accumulated,
                pixmap.as_ref(),
                &group_alpha,
                band_pixels(surface, band),
            );
        }
        Ok(accumulated)
    }
}

/// Copies `rows` of `from` back into `scratch`, the two being the same size; `None` where the
/// rows are not inside them.
fn restore(
    scratch: &mut tiny_skia::Pixmap,
    from: &tiny_skia::Pixmap,
    rows: Option<std::ops::Range<usize>>,
) -> Option<()> {
    let Some(rows) = rows else {
        return Some(());
    };
    let stride = (scratch.width() as usize).saturating_mul(4);
    let span = rows.start.saturating_mul(stride)..rows.end.saturating_mul(stride);
    scratch
        .data_mut()
        .get_mut(span.clone())?
        .copy_from_slice(from.data().get(span)?);
    Some(())
}

/// One transparency group, unpacked from its command.
///
/// Grouped for the same reason as [`ImagePlacement`]: five values that always travel
/// together, and a call site that would otherwise be a row of unlabelled arguments.
///
/// [`ImagePlacement`]: crate::image::ImagePlacement
#[derive(Debug, Clone, Copy)]
pub(crate) struct Group<'a> {
    pub(crate) commands: &'a [Command],
    pub(crate) alpha: f32,
    pub(crate) blend: pdf_render::BlendMode,
    pub(crate) clip: Option<ClipId>,
    pub(crate) mask: Option<SoftMaskId>,
    /// What the elements are composited onto — see `Command::Group`'s `isolated`.
    pub(crate) isolated: bool,
    /// Whether the raster the elements accumulate carries Table 139's shape as well as its
    /// alpha — see `Command::Group`'s `alpha_is_shape`, which is where the argument is.
    pub(crate) alpha_is_shape: bool,
    /// How this group's own elements combine with each other (§11.4.6).
    pub(crate) compose: Compose,
    /// How the finished group combines with what it is drawn onto.
    ///
    /// [`Compose::Over`] everywhere except the two halves of a [`Command::Shaped`], where a
    /// group is one element of a knockout group and §11.4.6's two stages are two draws.
    pub(crate) into: Compose,
    /// The blending colour space of its own the elements composite in, as the conversion out
    /// of it — see `pdf_render::GroupBlending`.
    pub(crate) blending: Option<&'a pdf_render::GroupBlending>,
}

/// The buffer a transparency group's elements are drawn onto (ISO 32000-2 §11.4.4, §11.4.5).
///
/// Transparent for §11.4.5's isolated group, and a **copy of `pixmap`** for a non-isolated
/// one, whose elements composite onto the group's own backdrop. Copied rather than aliased:
/// the elements read it while they blend, and [`blend::interpolate`] reads the original
/// again to put the two together.
///
/// A non-isolated group carries three guarantees from `pdf-model` — `Command::Group`'s
/// `isolated` states them, and each is what makes §11.4.4's backdrop removal cancel against
/// §11.3.3's re-compositing — and this is where they are checked rather than assumed.
///
/// # Only `band`'s rows are copied, and that is exact rather than approximate
///
/// The buffer still covers the whole surface, so the elements draw under the very transforms
/// they draw under on the page — a buffer starting at another row would shift `tiny-skia`'s
/// `y·sy + ty` into another binade, which is the departure ADR 0219 measured and this backend,
/// being the oracle, does not take. But only the rows of the group's band — the rows its clip
/// and mask admit — are copied into it, because no other row of the buffer can reach the page:
/// every way [`CpuRasterizer::draw_group`] brings the buffer back reads exactly the band's
/// rows, and every operation an element performs on a buffer pixel writes that pixel and no
/// other, so a value outside the band cannot travel into it. A nested group repeats the same
/// argument one level down, over its own band.
///
/// **The benchmark that justifies the crop**, per `CLAUDE.md`'s rule: `0423548.pdf`, the
/// second-slowest document of a 65 944-document crawl of the web, states 132 non-isolated
/// groups on one 1843 × 5103 page and paid **4.3 GB** of whole-surface copies for **82 MB**
/// of band — 2.85 s of the 6.6 that remained after ADR 0271. With this crop, and the
/// soft-mask banding that shipped beside it, `open_one` on that document — open, interpret,
/// rasterise — went from **149.48 G instructions to 76.48 G**, an A/B of two binaries built
/// in one sitting (ADR 0328). What it costs in readability is this paragraph and one block
/// of slice arithmetic below.
///
/// The mask a group's blit still owes, after §8.5.4's intersection has been taken over
/// `buffer`'s band where it could be.
///
/// `None` says the intersection is in the buffer already and the blit carries no mask; the clip's
/// own mask says it was not taken and the blit owes it, which is what this backend did for every
/// group before ADR 0492.
///
/// The arithmetic and its exactness are [`scan::intersect_group`]'s; this is the two conditions
/// that decide whether the buffer is one it may be asked of.
///
/// - **`alpha_is_shape`**, which is `pdf_render::Command::Group`'s own field and the whole
///   argument: Table 139 returns a group's shape beside its alpha and this buffer holds one
///   number per pixel, so the composition is expressible only for a group whose opacity is 1.0
///   everywhere. `pdf-model` answers it, because the display list holds a translucent colour
///   and not the reason it is translucent.
/// - **Isolated only.** A non-isolated group's buffer starts as a copy of the page
///   ([`initial_backdrop`]), so the alpha in it is the backdrop's unioned with the group's and
///   is not that shape at all — the sentence `pdf-model`'s `element_alpha_is_shape` writes one
///   layer up, and the reason the caller's interpolation is left alone.
///
/// A group composited in a blending colour space of its own is *not* excluded: `resolve_blending`
/// rewrites three channels of every pixel and leaves the fourth, so the alpha that reaches here
/// is the one the elements accumulated.
fn group_blit_mask<'a>(
    buffer: &mut tiny_skia::Pixmap,
    group: &Group<'_>,
    (surface, band, top): (Surface, Band, i32),
    clip: scan::Clip<'a>,
) -> Option<&'a tiny_skia::Mask> {
    if !group.isolated || !group.alpha_is_shape {
        return clip.mask();
    }
    let stride = (surface.width() as usize).saturating_mul(4);
    let start = (top.unsigned_abs() as usize).saturating_mul(stride);
    let end = start.saturating_add((band.height as usize).saturating_mul(stride));
    let composed = buffer
        .data_mut()
        .get_mut(start..end)
        .is_some_and(|rows| scan::intersect_group(rows, clip));
    if composed { None } else { clip.mask() }
}

/// What of a surface a transparency group can change ([`group_window`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// No pixel: its elements mark nothing, or nothing its band and clip admit.
    Nothing,
    /// This window of the surface, narrower or shorter than the band across it.
    Window(Shown),
    /// Anything in its band: the band comes back across the surface, as it always did.
    Surface,
}

/// The part of `surface` a group can change: the rows of its `band` and the columns its clip
/// admits, both narrowed to the device rectangle its elements can mark within their own clips
/// (ADRs 5461, 6381). It is what [`CpuRasterizer::draw_group`] composites back; the elements are
/// still drawn on the surface, under the masks the rest of the page is drawn under.
///
/// # Why no pixel outside it changes
///
/// And so why a group whose window is empty is not drawn at all. A pixel the group changes is one where what it composites back differs from what is there,
/// through its clip. Outside the band and outside `admits` the clip is zero, so nothing is
/// composited there at all. Outside its elements' marks the buffer is what it started as —
/// transparency for an isolated group, which every way the buffer comes back (an Over-family
/// mode, `blend::composite`'s computed ones, Destination-Out and Plus for a shaped element's two
/// halves) composites as the backdrop unchanged; and the page for a non-isolated one, which
/// `blend::interpolate` puts back as itself and §11.4.4's removal turns into that same
/// transparency. The elements' marks are bounded by [`marks_extent`] with [`Band::covering`]'s
/// pixel of margin on every side — the extents every cull in this backend reads
/// ([`crate::surface::misses_surface`]) — each cut to the bounds its clip chain's mask is built
/// in, so an element whose chain admits nothing marks nothing, as the draw finds it.
///
/// **The benchmark that justifies it**, per `CLAUDE.md`'s rule: `poppler-57-0.pdf`, whose 978
/// groups each composited back a band the width of the sheet — `blend::composite`, `memset`,
/// `tiny-skia`'s `gather` and `source_over` were 44% of its draw at 1:1 (ADR 5461). What it costs
/// is three copies of the window's pixels, each a fraction of the band they replace. And
/// `GHOSTSCRIPT-688696-0.pdf`, whose 68 068 soft-masked groups each hold two images that clips cut
/// to a few pixels or to nothing: measured by the images' own extents their windows came to 13.1 G
/// pixels and the page drew in 315 s at one thread; cut by the clips, in 28 s (ADR 6381).
fn group_window(
    list: &DisplayList,
    group: &Group<'_>,
    surface: Surface,
    band: Band,
    admits: Option<tiny_skia::Rect>,
) -> Reach {
    let mut extent = None;
    if !marks_extent(list, group.commands, surface.page.transform, &mut extent, 0) {
        return Reach::Surface;
    }
    // A group whose elements mark nothing — it has none, or a clip that admits nothing cuts every
    // one away — changes no pixel, for the reason below that a pixel outside its window is left
    // as it was found.
    let Some(marks) = extent else {
        return Reach::Nothing;
    };
    let shown = surface.shown;
    let mut left = f64::from(shown.left).max(f64::from(marks.min.x).floor() - 1.0);
    let mut right =
        f64::from(shown.left.saturating_add(shown.width)).min(f64::from(marks.max.x).ceil() + 1.0);
    let top = f64::from(band.top).max(f64::from(marks.min.y).floor() - 1.0);
    let bottom =
        f64::from(band.top.saturating_add(band.height)).min(f64::from(marks.max.y).ceil() + 1.0);
    if let Some(admits) = admits {
        left = left.max(f64::from(admits.left()).floor());
        right = right.min(f64::from(admits.right()).ceil());
    }
    if right <= left || bottom <= top {
        return Reach::Nothing;
    }
    let (width, height) = (right - left, bottom - top);
    if width * height >= f64::from(surface.width()) * f64::from(band.height) {
        return Reach::Surface;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "whole numbers clamped to the surface's own columns and the band's rows, each \
                  below MAX_EXTENT = 2^24, which f64 holds exactly"
    )]
    let window = Shown {
        left: left as u32,
        top: top as u32,
        width: width as u32,
        height: height as u32,
    };
    Reach::Window(window)
}

/// The byte ranges of each row of `window`: in a buffer covering `surface`, and in one covering
/// the window alone — [`window_pixels`]' rows, four bytes a pixel.
fn window_rows(
    surface: Surface,
    window: Shown,
) -> impl Iterator<Item = (core::ops::Range<usize>, core::ops::Range<usize>)> {
    let across = (window.width as usize).saturating_mul(4);
    window_pixels(surface, window)
        .enumerate()
        .map(move |(row, pixels)| {
            let from = pixels.start.saturating_mul(4);
            let to = row.saturating_mul(across);
            (
                from..from.saturating_add(across),
                to..to.saturating_add(across),
            )
        })
}

/// `window` of `pixmap`, which covers `surface`, as a pixmap of its own.
///
/// # Errors
///
/// [`CpuRasterError::Allocation`] if the window's buffer cannot be reserved, and
/// [`CpuRasterError::Misplaced`] if the window does not lie inside `surface`.
fn cut_window(
    pixmap: &tiny_skia::PixmapRef<'_>,
    surface: Surface,
    window: Shown,
) -> Result<tiny_skia::Pixmap, CpuRasterError> {
    let refused = || CpuRasterError::Misplaced {
        width: window.width,
        height: window.height,
    };
    let mut part = crate::buffer::pixmap(window.width, window.height)?;
    for (from, to) in window_rows(surface, window) {
        let source = pixmap.data().get(from).ok_or_else(refused)?;
        part.data_mut()
            .get_mut(to)
            .ok_or_else(refused)?
            .copy_from_slice(source);
    }
    Ok(part)
}

/// `window` of `mask`, which covers `surface`, as a mask of its own: [`cut_window`] for one byte a
/// pixel.
///
/// # Errors
///
/// [`CpuRasterError::Misplaced`] if the window does not lie inside `surface`.
fn cut_mask(
    mask: &tiny_skia::Mask,
    surface: Surface,
    window: Shown,
) -> Result<tiny_skia::Mask, CpuRasterError> {
    let refused = || CpuRasterError::Misplaced {
        width: window.width,
        height: window.height,
    };
    let mut values =
        Vec::with_capacity((window.width as usize).saturating_mul(window.height as usize));
    for (from, _) in window_rows(surface, window) {
        let (first, last) = (from.start / 4, from.end / 4);
        values.extend_from_slice(mask.data().get(first..last).ok_or_else(refused)?);
    }
    tiny_skia::IntSize::from_wh(window.width, window.height)
        .and_then(|size| tiny_skia::Mask::from_vec(values, size))
        .ok_or_else(refused)
}

/// Writes `part`, cut from `window` of `pixmap` by [`cut_window`], back where it came from.
///
/// # Errors
///
/// [`CpuRasterError::Misplaced`] if the window does not lie inside `surface`.
fn put_window(
    pixmap: &mut tiny_skia::PixmapMut<'_>,
    surface: Surface,
    window: Shown,
    part: &tiny_skia::Pixmap,
) -> Result<(), CpuRasterError> {
    let refused = || CpuRasterError::Misplaced {
        width: window.width,
        height: window.height,
    };
    for (to, from) in window_rows(surface, window) {
        let source = part.data().get(from).ok_or_else(refused)?;
        pixmap
            .data_mut()
            .get_mut(to)
            .ok_or_else(refused)?
            .copy_from_slice(source);
    }
    Ok(())
}

/// The buffer a group's elements are drawn into: transparent for an isolated group, and for a
/// non-isolated one the page's pixels, its backdrop — each over the pixels the group's result is
/// read back from, its `window` where it has one and its band across the surface where not.
///
/// A buffer `reused` from a finished group (ADR 5565) holds that group's pixels, and only what is
/// read back is cleared or copied. Every other pixel stays as the last group left it: the elements
/// drawn there change it pixel by pixel from what it held, nothing reads it into a pixel that is
/// read back, and [`CpuRasterizer::draw_group`] composites back only the window. A fresh buffer is
/// allocated zeroed, so an isolated group's needs nothing more.
///
/// # Errors
///
/// [`CpuRasterError::Allocation`] if the buffer cannot be reserved, [`CpuRasterError::Misplaced`]
/// if `band` lies outside it, and
/// [`CpuRasterError::UnsupportedCommand`] for a non-isolated group composited by §11.4.6's
/// staged pair, whose transparent start is not this group's backdrop.
fn initial_backdrop(
    pixmap: &tiny_skia::PixmapMut<'_>,
    surface: Surface,
    band: Band,
    group: &Group<'_>,
    (reused, window): (Option<tiny_skia::Pixmap>, Option<Shown>),
) -> Result<tiny_skia::Pixmap, CpuRasterError> {
    if !group.isolated && (group.compose != Compose::Over || group.into != Compose::Over) {
        return Err(CpuRasterError::UnsupportedCommand(
            "a non-isolated group composited by §11.4.6's staged pair: its elements start on \
             the group's own backdrop, which the pair's transparent start is not \
             (ISO 32000-2 §11.4.4, §11.4.6)"
                .to_owned(),
        ));
    }
    let unplaced = || CpuRasterError::Misplaced {
        width: surface.width(),
        height: band.height,
    };
    let reused_one = reused.is_some();
    let mut buffer = match reused {
        Some(buffer) => buffer,
        None => crate::buffer::pixmap(surface.width(), surface.rows.height)?,
    };
    if group.isolated && !reused_one {
        return Ok(buffer);
    }
    let read = window.unwrap_or(Shown {
        left: surface.shown.left,
        top: band.top,
        width: surface.width(),
        height: band.height,
    });
    // A byte copy rather than a `Source` draw: both move the band's bytes unchanged, and the
    // slice arithmetic is `window_rows`'s, over the same rows of both buffers.
    for (row, _) in window_rows(surface, read) {
        let into = buffer
            .data_mut()
            .get_mut(row.clone())
            .ok_or_else(unplaced)?;
        if group.isolated {
            into.fill(0);
        } else {
            into.copy_from_slice(pixmap.as_ref().data().get(row).ok_or_else(unplaced)?);
        }
    }
    Ok(buffer)
}

#[cfg(test)]
mod tests {

    use std::sync::Arc;

    use super::{Group, initial_backdrop};

    use crate::CpuRasterizer;
    use crate::compose::Compose;
    use crate::mask_cache::{MASK_BUDGET, MaskCache};
    use crate::surface::{Band, Shown, Surface};

    use pdf_render::{
        BlendMode, Clip, ClipId, Color, Command, DisplayList, FillRule, Paint, Path, PathCommand,
        Point, Rasterizer as _, Size, TargetSpec, Transform,
    };

    fn quad(corners: [(f32, f32); 4]) -> Path {
        let mut path = Path::new();
        let [first, rest @ ..] = corners;
        path.push(PathCommand::MoveTo(Point::new(first.0, first.1)));
        for (x, y) in rest {
            path.push(PathCommand::LineTo(Point::new(x, y)));
        }
        path.push(PathCommand::Close);
        path
    }

    fn fill(path: Path, color: Color, clip: Option<ClipId>) -> Command {
        Command::Fill {
            path: Arc::new(path),
            transform: Transform::IDENTITY,
            paint: Paint::Solid(color),
            fill_rule: FillRule::NonZero,
            clip,
            mask: None,
            blend: BlendMode::Normal,
        }
    }

    fn group(commands: Vec<Command>, blend: BlendMode, isolated: bool) -> Command {
        Command::Group {
            commands,
            alpha: 0.7,
            clip: None,
            mask: None,
            blend,
            isolated,
            knockout: false,
            alpha_is_shape: false,
            blending: None,
        }
    }

    /// `count` small transparency groups strewn across a sheet two thousand pixels wide, each
    /// holding one turned square at fractional coordinates — `poppler-57-0`'s groups, each of
    /// which made, cleared and composited a buffer the width of the sheet (ADR 5461). The modes
    /// cycle through every way a buffer comes back: an isolated group under Normal, under a
    /// separable mode `tiny-skia` composites and under a non-separable one this backend computes,
    /// a non-isolated group interpolated under Normal and one whose backdrop is removed under
    /// Multiply, a clipped group, and a group nested in another. Over a page-wide backdrop, so
    /// that every mode has something to blend with.
    fn groups_across_a_wide_sheet(count: u16) -> (DisplayList, TargetSpec) {
        let mut list = DisplayList::new(Size::new(2000.0, 300.0));
        list.push(fill(
            quad([(0.0, 20.3), (2000.0, 41.7), (2000.0, 280.2), (0.0, 259.9)]),
            Color::rgb(0.2, 0.5, 0.8),
            None,
        ));
        let band = list
            .add_clip(Clip {
                path: quad([(0.0, 90.4), (2000.0, 90.4), (2000.0, 170.6), (0.0, 170.6)]),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("under the clip limit");
        for index in 0..count {
            let at = f32::from(index);
            let (x, y) = (7.3 + at * 9.71, 60.2 + (at * 13.37) % 180.0);
            let mark = fill(
                quad([
                    (x, y),
                    (x + 4.6, y + 2.1),
                    (x + 2.5, y + 6.7),
                    (x - 2.1, y + 4.6),
                ]),
                Color::rgb(0.9, 0.3 + (at % 7.0) / 10.0, 0.1),
                (index % 5 == 0).then_some(band),
            );
            let command = match index % 7 {
                0 => group(vec![mark], BlendMode::Normal, true),
                1 => group(vec![mark], BlendMode::Multiply, true),
                2 => group(vec![mark], BlendMode::Hue, true),
                3 => group(vec![mark], BlendMode::Normal, false),
                4 => group(vec![mark], BlendMode::Multiply, false),
                5 => {
                    let Command::Group { commands, .. } =
                        group(vec![mark], BlendMode::Screen, true)
                    else {
                        unreachable!("`group` builds a group")
                    };
                    Command::Group {
                        commands,
                        alpha: 0.6,
                        clip: Some(band),
                        mask: None,
                        blend: BlendMode::Screen,
                        isolated: true,
                        knockout: false,
                        alpha_is_shape: false,
                        blending: None,
                    }
                }
                _ => group(
                    vec![group(vec![mark], BlendMode::Darken, true)],
                    BlendMode::Normal,
                    true,
                ),
            };
            list.push(command);
        }
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("valid target");
        (list, target)
    }

    /// A group's buffer comes back over its own window, and not across the surface.
    ///
    /// The draw's spend counts what each group composites back (`crate::composited`): across
    /// the band, every group paid the whole sheet; over its window, the few pixels round its
    /// square. `poppler-57-0`'s 978 groups each brought back a band the width of its 3371-pixel
    /// sheet (ADR 5461).
    #[test]
    fn a_groups_buffer_is_held_to_the_pixels_it_can_change() {
        let (list, target) = groups_across_a_wide_sheet(140);
        let mut rasterizer = CpuRasterizer::new().with_strips(1);
        rasterizer
            .rasterize(&list, target)
            .expect("drawn within the bound");
        let sheet = u64::from(target.width) * u64::from(target.height);
        let spent = rasterizer.composited();
        // The backdrop is charged a sheet; every square, its buffer and its nesting a few dozen
        // pixels each.
        assert!(
            spent < sheet + 140 * 400,
            "140 groups of one small square spent {spent} pixels on a sheet of {sheet}: {} \
             sheets",
            spent / sheet
        );
    }

    /// A group composited back over its window is the group composited back across its band,
    /// byte for byte, on a page, a strip of it and a window of it alike: inside the window each
    /// pixel is the same function of the same three values, and outside it the group leaves every
    /// pixel as it found it (ADR 5461).
    #[test]
    fn a_group_drawn_on_its_window_is_the_group_drawn_across_the_surface() {
        let (list, target) = groups_across_a_wide_sheet(98);
        let surfaces = [
            Surface::whole(target),
            Surface {
                rows: Band {
                    top: 101,
                    height: 57,
                },
                ..Surface::whole(target)
            },
            Surface::showing(
                target,
                Shown {
                    left: 211,
                    top: 47,
                    width: 389,
                    height: 160,
                },
            ),
        ];
        let rasterizer = CpuRasterizer::new();
        for surface in surfaces {
            let draw = |whole_groups: bool| {
                let mut pixmap = tiny_skia::Pixmap::new(surface.width(), surface.rows.height)
                    .expect("a small surface");
                let mut masks = MaskCache::new(surface, true, MASK_BUDGET);
                masks.whole.groups = whole_groups;
                rasterizer
                    .encode(
                        &mut pixmap.as_mut(),
                        &list,
                        list.commands(),
                        surface,
                        &mut masks,
                        0,
                        Compose::Over,
                    )
                    .expect("the list draws");
                (pixmap, masks.composited.spent())
            };
            let ((windowed, narrow), (whole, wide)) = (draw(false), draw(true));
            assert!(
                narrow < wide,
                "no group was drawn on a window of {surface:?}: {narrow} against {wide}"
            );
            assert!(
                windowed.data() == whole.data(),
                "a group drawn on its window differs on {surface:?}"
            );
        }
    }

    /// A band's groups draw into the buffers a finished group handed back, cleared only over the
    /// pixels each reads back, and the page is the page drawn with a fresh buffer for every group,
    /// byte for byte, on a page, a strip and a window alike (ADR 5565). Each fresh buffer was
    /// allocated zeroed across the surface, `memset`'s 12.4 % of `poppler-57-0`; here 98 groups,
    /// one in seven nesting another, are held to the two buffers a group and its nested one need.
    #[test]
    fn a_group_drawn_into_a_reused_buffer_is_the_group_drawn_into_a_fresh_one() {
        let (list, target) = groups_across_a_wide_sheet(98);
        let surfaces = [
            Surface::whole(target),
            Surface {
                rows: Band {
                    top: 101,
                    height: 57,
                },
                ..Surface::whole(target)
            },
            Surface::showing(
                target,
                Shown {
                    left: 211,
                    top: 47,
                    width: 389,
                    height: 160,
                },
            ),
        ];
        let rasterizer = CpuRasterizer::new();
        for surface in surfaces {
            let draw = |fresh: bool, whole_groups: bool| {
                let mut pixmap = tiny_skia::Pixmap::new(surface.width(), surface.rows.height)
                    .expect("a small surface");
                let mut masks = MaskCache::new(surface, true, MASK_BUDGET);
                if fresh {
                    masks.group_buffers_kept = 0;
                }
                masks.whole.groups = whole_groups;
                rasterizer
                    .encode(
                        &mut pixmap.as_mut(),
                        &list,
                        list.commands(),
                        surface,
                        &mut masks,
                        0,
                        Compose::Over,
                    )
                    .expect("the list draws");
                (pixmap, masks.group_buffers_allocated)
            };
            let (fresh, drawn) = draw(true, false);
            for whole_groups in [false, true] {
                let (reused, allocated) = draw(false, whole_groups);
                assert!(
                    allocated <= 2,
                    "{allocated} group buffers allocated on {surface:?} for {drawn} groups"
                );
                assert!(
                    reused.data() == fresh.data(),
                    "a group drawn into a reused buffer differs on {surface:?} \
                     (whole groups: {whole_groups})"
                );
            }
        }
    }

    /// The backdrop buffer holds the band's rows of the page and transparency elsewhere.
    ///
    /// [`initial_backdrop`]'s crop rests on one claim — no buffer row outside the group's
    /// band can reach the page — and this pins what the crop must still guarantee: inside
    /// the band the buffer *is* the page, byte for byte, because [`blend::interpolate`]
    /// reads those rows as the group's backdrop and any difference there would be a
    /// different picture, not a faster one.
    #[test]
    fn the_backdrop_copy_is_the_bands_rows() {
        let list = DisplayList::new(Size::new(8.0, 8.0));
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("valid target");
        let surface = Surface::whole(target);

        let mut page = tiny_skia::Pixmap::new(target.width, target.height).expect("a pixmap");
        for (index, pixel) in page.pixels_mut().iter_mut().enumerate() {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "an 8x8 fixture has 64 pixels, all of which fit u8"
            )]
            let level = index as u8;
            *pixel = tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, level)
                .expect("black under any alpha is premultiplied-valid");
        }

        let band = Band { top: 2, height: 3 };
        let group = Group {
            commands: &[],
            alpha: 1.0,
            blend: BlendMode::Normal,
            clip: None,
            mask: None,
            isolated: false,
            alpha_is_shape: false,
            compose: Compose::Over,
            into: Compose::Over,
            blending: None,
        };
        let buffer = initial_backdrop(&page.as_mut(), surface, band, &group, (None, None))
            .expect("a small buffer allocates");

        let stride = target.width as usize * 4;
        let (start, end) = (band.top as usize * stride, 5 * stride);
        assert_eq!(
            &buffer.data()[start..end],
            &page.data()[start..end],
            "inside the band the buffer must be the page"
        );
        assert!(
            buffer.data()[..start].iter().all(|&byte| byte == 0)
                && buffer.data()[end..].iter().all(|&byte| byte == 0),
            "outside the band the buffer holds rows nothing can read, and copying them \
             was 2.85 s of a 6.6 s page (ADRs 0271, 0328)"
        );
    }

    /// One drawing of a surface: its pixels, what it spent and the group buffers it allocated.
    type Drawing = (tiny_skia::Pixmap, u64, usize);

    /// Draws `list` on each of a page, a strip of it and a window of it, once with `wide` set on
    /// the cache and once without, and returns per surface the two drawings, the two spends and the
    /// group buffers the narrow draw allocated.
    fn on_three_surfaces(
        list: &DisplayList,
        target: TargetSpec,
        wide: fn(&mut MaskCache),
    ) -> Vec<(Surface, [Drawing; 2])> {
        let surfaces = [
            Surface::whole(target),
            Surface {
                rows: Band {
                    top: 101,
                    height: 57,
                },
                ..Surface::whole(target)
            },
            Surface::showing(
                target,
                Shown {
                    left: 211,
                    top: 47,
                    width: 389,
                    height: 160,
                },
            ),
        ];
        let rasterizer = CpuRasterizer::new();
        surfaces
            .into_iter()
            .map(|surface| {
                let draw = |widened: bool| {
                    let mut pixmap = tiny_skia::Pixmap::new(surface.width(), surface.rows.height)
                        .expect("a small surface");
                    let mut masks = MaskCache::new(surface, true, MASK_BUDGET);
                    if widened {
                        wide(&mut masks);
                    }
                    rasterizer
                        .encode(
                            &mut pixmap.as_mut(),
                            list,
                            list.commands(),
                            surface,
                            &mut masks,
                            0,
                            Compose::Over,
                        )
                        .expect("the list draws");
                    (
                        pixmap,
                        masks.composited.spent(),
                        masks.group_buffers_allocated,
                    )
                };
                (surface, [draw(false), draw(true)])
            })
            .collect()
    }

    /// `count` transparency groups on a sheet two thousand pixels wide, each holding a mark the
    /// width of the sheet that a clip cuts down — `GHOSTSCRIPT-688696-0.pdf`'s 68 068 groups, whose
    /// clipped images reached 13.1 G pixels of windows and drew 1.0 M (ADR 6381). The clips cycle
    /// through every way a chain bounds what it admits: a small rectangle; two rectangles that do
    /// not meet, which admit nothing; a rectangle of no height, which rules a line a pixel past its
    /// own bound; a rectangle that misses its thin mark by less than a pixel, whose margins still
    /// share one; and a clipped group nesting an unclipped mark. The modes cycle as well.
    fn groups_cut_by_their_clips(count: u16) -> (DisplayList, TargetSpec) {
        let mut list = DisplayList::new(Size::new(2000.0, 300.0));
        list.push(fill(
            quad([(0.0, 20.3), (2000.0, 41.7), (2000.0, 280.2), (0.0, 259.9)]),
            Color::rgb(0.2, 0.5, 0.8),
            None,
        ));
        let mut clip = |corners: [(f32, f32); 4], parent: Option<ClipId>| {
            list.add_clip(Clip {
                path: quad(corners),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent,
            })
            .expect("under the clip limit")
        };
        let rectangle = |(x, y): (f32, f32), (w, h): (f32, f32)| {
            [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
        };
        let mut commands = Vec::new();
        for index in 0..count {
            let at = f32::from(index);
            let (x, y) = (11.3 + at * 31.7, 40.2 + (at * 17.37) % 200.0);
            let colour = Color::rgb(0.9, 0.3 + (at % 7.0) / 10.0, 0.1);
            let sheet_wide = |top: f32, height: f32| {
                quad([
                    (0.0, top),
                    (2000.0, top + 1.3),
                    (2000.0, top + height + 1.3),
                    (0.0, top + height),
                ])
            };
            let element = match index % 5 {
                0 => fill(
                    sheet_wide(y - 9.6, 21.0),
                    colour,
                    Some(clip(rectangle((x, y), (6.4, 5.3)), None)),
                ),
                1 => {
                    let outer = clip(rectangle((x, y), (6.4, 5.3)), None);
                    fill(
                        sheet_wide(y - 9.6, 21.0),
                        colour,
                        Some(clip(rectangle((x + 40.0, y), (6.4, 5.3)), Some(outer))),
                    )
                }
                2 => fill(
                    sheet_wide(y - 9.6, 21.0),
                    colour,
                    Some(clip(rectangle((x, y + 0.4), (8.2, 0.0)), None)),
                ),
                3 => fill(
                    sheet_wide(y, 2.1),
                    colour,
                    Some(clip(rectangle((x, y + 3.8), (6.4, 5.3)), None)),
                ),
                _ => {
                    let cut = clip(rectangle((x, y), (6.4, 5.3)), None);
                    let Command::Group { commands, .. } = group(
                        vec![fill(sheet_wide(y - 9.6, 21.0), colour, None)],
                        BlendMode::Normal,
                        true,
                    ) else {
                        unreachable!("`group` builds a group")
                    };
                    Command::Group {
                        commands,
                        alpha: 0.8,
                        clip: Some(cut),
                        mask: None,
                        blend: BlendMode::Normal,
                        isolated: true,
                        knockout: false,
                        alpha_is_shape: false,
                        blending: None,
                    }
                }
            };
            let mode = match index % 4 {
                1 => BlendMode::Multiply,
                2 => BlendMode::Hue,
                _ => BlendMode::Normal,
            };
            commands.push(group(vec![element], mode, index % 4 != 3));
        }
        for command in commands {
            list.push(command);
        }
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("valid target");
        (list, target)
    }

    /// A group whose elements a clip cuts down comes back over what the clips admit, and not over
    /// the elements' own extents — byte for byte the group composited back across its band, on a
    /// page, a strip and a window alike (ADR 6381). Its marks reach no further than its clips: an
    /// element is the intersection of its shape with its clip (§8.5.4), and the chain's bounds are
    /// the mask cache's own, so a chain the draw gives no mask marks nothing here either.
    #[test]
    fn a_group_comes_back_over_what_its_elements_clips_admit() {
        let (list, target) = groups_cut_by_their_clips(60);
        let sheet = u64::from(target.width) * u64::from(target.height);
        for (surface, [(windowed, narrow, _), (whole, wide, _)]) in
            on_three_surfaces(&list, target, |masks| masks.whole.groups = true)
        {
            assert!(
                windowed.data() == whole.data(),
                "a group drawn on its clipped window differs on {surface:?}"
            );
            assert!(
                narrow < wide,
                "no group was narrowed on {surface:?}: {narrow} against {wide}"
            );
        }
        let mut rasterizer = CpuRasterizer::new().with_strips(1);
        rasterizer
            .rasterize(&list, target)
            .expect("drawn within the bound");
        // The backdrop is charged a sheet. The twelve unclipped marks a clipped group nests are
        // drawn, and charged, across their own rows of the sheet before the group's clip cuts them
        // back; the twelve marks a clip misses by less than a pixel come back over their own rows;
        // every other group costs a few dozen pixels, and the twelve whose chains admit nothing
        // cost none. Came back across its band, each of those twelve was charged a sheet.
        let spent = rasterizer.composited();
        assert!(
            spent < sheet + 12 * 2000 * 24 + 12 * 2000 * 8 + 24 * 400,
            "60 clipped groups spent {spent} pixels on a sheet of {sheet}"
        );
    }

    /// `count` small marks under the modes this backend computes, strewn across a sheet two
    /// thousand pixels wide: fills at fractional corners, a stroke with a mitre join and one dashed
    /// with round caps, and a fill thinner than a pixel, every fifth cut by a clip that crosses it
    /// (trap 52) — `GHOSTSCRIPT-692627-0.pdf`'s 3 946 overprinted marks, each of which made, cleared
    /// and composited a layer the width of its 2376-pixel sheet (ADR 6382).
    fn computed_marks_across_a_wide_sheet(count: u16) -> (DisplayList, TargetSpec) {
        let mut list = DisplayList::new(Size::new(2000.0, 300.0));
        list.push(fill(
            quad([(0.0, 20.3), (2000.0, 41.7), (2000.0, 280.2), (0.0, 259.9)]),
            Color::rgb(0.2, 0.5, 0.8),
            None,
        ));
        let band = list
            .add_clip(Clip {
                path: quad([(0.0, 90.4), (2000.0, 90.4), (2000.0, 170.6), (0.0, 170.6)]),
                transform: Transform::IDENTITY,
                fill_rule: FillRule::NonZero,
                parent: None,
            })
            .expect("under the clip limit");
        for index in 0..count {
            let at = f32::from(index);
            let (x, y) = (7.3 + at * 9.71, 60.2 + (at * 13.37) % 180.0);
            let colour = Color::rgb(0.9, 0.3 + (at % 7.0) / 10.0, 0.1);
            let clip = (index % 5 == 0).then_some(band);
            let mode = match index % 5 {
                0 => BlendMode::Hue,
                1 => BlendMode::Saturation,
                2 => BlendMode::Color,
                3 => BlendMode::Luminosity,
                _ => BlendMode::Overprint(pdf_render::Overprint::new([true, false, true])),
            };
            let stroke = |path: Path, stroke: pdf_render::Stroke| Command::Stroke {
                path: Arc::new(path),
                transform: Transform::IDENTITY,
                stroke,
                paint: Paint::Solid(colour),
                clip,
                mask: None,
                blend: mode,
            };
            let mut polyline = Path::new();
            polyline.push(PathCommand::MoveTo(Point::new(x, y)));
            polyline.push(PathCommand::LineTo(Point::new(x + 5.3, y + 0.9)));
            polyline.push(PathCommand::LineTo(Point::new(x + 0.7, y + 2.2)));
            let mark = match index % 4 {
                0 => fill(
                    quad([
                        (x, y),
                        (x + 4.6, y + 2.1),
                        (x + 2.5, y + 6.7),
                        (x - 2.1, y + 4.6),
                    ]),
                    colour,
                    clip,
                ),
                1 => stroke(
                    polyline,
                    pdf_render::Stroke {
                        width: 2.3,
                        join: pdf_render::LineJoin::Miter,
                        miter_limit: 10.0,
                        ..pdf_render::Stroke::default()
                    },
                ),
                2 => stroke(
                    polyline,
                    pdf_render::Stroke {
                        width: 1.7,
                        cap: pdf_render::LineCap::Round,
                        dash_array: vec![1.5, 0.8],
                        dash_phase: 0.3,
                        ..pdf_render::Stroke::default()
                    },
                ),
                _ => fill(
                    quad([(x, y), (x + 7.9, y), (x + 7.9, y + 0.3), (x, y + 0.3)]),
                    colour,
                    clip,
                ),
            };
            let mark = match mark {
                Command::Fill {
                    path,
                    transform,
                    paint,
                    fill_rule,
                    clip,
                    mask,
                    ..
                } => Command::Fill {
                    path,
                    transform,
                    paint,
                    fill_rule,
                    clip,
                    mask,
                    blend: mode,
                },
                stroked => stroked,
            };
            list.push(mark);
        }
        let target = TargetSpec::for_page(&list, 1.0, 1 << 30).expect("valid target");
        (list, target)
    }

    /// A mark under a computed mode is drawn on a layer the cache keeps, cleared and composited
    /// over the pixels the mark can reach, and the page is the page drawn with a fresh layer
    /// composited across each mark's band, byte for byte, on a page, a strip and a window alike
    /// (ADR 6382). Outside its window the layer is the transparency it was cleared to, which
    /// `blend::composite` leaves the backdrop under; inside, each pixel is the same function of
    /// the same two values. One layer serves all 140 marks.
    #[test]
    fn a_computed_modes_layer_is_composited_over_its_window() {
        let (list, target) = computed_marks_across_a_wide_sheet(140);
        for (surface, [(windowed, narrow, allocated), (whole, wide, _)]) in
            on_three_surfaces(&list, target, |masks| masks.whole.layers = true)
        {
            assert!(
                windowed.data() == whole.data(),
                "a layer composited over its window differs on {surface:?}"
            );
            assert_eq!(
                narrow, wide,
                "what a mark is charged is its window either way, on {surface:?}"
            );
            assert_eq!(
                allocated, 1,
                "140 marks under a computed mode allocated {allocated} layers on {surface:?}"
            );
        }
    }
}
