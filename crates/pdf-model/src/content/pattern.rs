//! §8.7's patterns and shadings: the `sh` operator, shading paints and tiling cells.
//!
//! A shading pattern travels into the display list as a paint; a tiling pattern is a content
//! stream read **once** and its marks copied to every site the lattice reaches, which is why
//! most of this module is about placing, clipping and folding cells rather than about colour.

use std::rc::Rc;
use std::sync::Arc;

use pdf_render::display_list::Clip;
use pdf_render::{
    BlendMode, Command, FillRule, Paint, Path, Shading, Stroke, Transform, stroked_bounds,
};
use pdf_syntax::{Dictionary, Name, Object};

use super::report::Unsupported;
use super::transparency::Painted;
use super::{GraphicsState, Interpreter};

mod cell;
mod colouring;
mod initial;
mod joined;
mod lattice;
mod repeat;
mod shading;
mod tiling;
mod wrapping;

use pdf_render::lattice_reach::Reach;

use colouring::MarkColouring;
pub(super) use initial::PatternInitial;
use joined::Sites;
use lattice::{as_f32, bounds_of, spans};
use tiling::Tiling;
pub(super) use tiling::TintSource;

/// The selected tint and the parameters of the mark using it, separate from cell state.
///
/// Binding the retained tint to each mark's parameters is what ADR 2212 accepted and priced:
/// paired whole interpretations of 20 000 cell marks read median ratios of 1.017 for one cell,
/// 1.011 for many, 1.030 for alternating tints and 1.044 for changed pairs — about 60–408 ns a
/// mark. `black_generation_order --pattern-cost` runs the four populations.
#[derive(Debug)]
pub(super) struct TintBinding {
    source: Rc<TintSource>,
    rendering: crate::icc::Rendering,
    generation: Option<Arc<crate::black_generation::BlackGeneration>>,
}

impl TintBinding {
    /// Whether the two are one tint, converted alike wherever a cell's marks are painted.
    pub(super) fn is_that_of(&self, other: &Self) -> bool {
        self.rendering == other.rendering
            && match (&self.generation, &other.generation) {
                (None, None) => true,
                (Some(one), Some(two)) => Arc::ptr_eq(one, two),
                _ => false,
            }
            && self.source.is_that_of(&other.source)
    }

    /// The mark's conversion parameters combined with the current target.
    fn conversion(&self, interpreter: &Interpreter<'_>) -> crate::colour::Conversion {
        interpreter
            .conversion_under(self.rendering)
            .under_black_generation(self.generation.clone())
    }

    /// Resolves the source in the current nested target without replacing definition state.
    pub(super) fn paint(&self, interpreter: &mut Interpreter<'_>, fill: bool) -> pdf_render::Color {
        if matches!(self.source.space, crate::colour::ColourSpace::Rgb)
            && let Ok(values) = self.source.values.as_ref().try_into()
        {
            return interpreter.rgb_paint(values, self.rendering, self.generation.as_ref(), fill);
        }
        let conversion = self.conversion(interpreter);
        let read = super::colour::read_where_painted(
            &conversion,
            &self.source.space,
            self.source.device_cmyk.as_ref(),
        );
        // not a repair: the space this reader read the colour in, not a value the file states.
        conversion.paint(
            read.as_ref().unwrap_or(&self.source.space),
            &self.source.values,
        )
    }
}

/// What a `/Pattern` colour space's `scn` selected.
///
/// The two kinds are drawn in completely different ways. A shading pattern is a paint and
/// travels into the display list as one. A tiling pattern is a *content stream*, drawn once
/// inside a clip shaped like the path being filled and copied to every other tile position —
/// so it never becomes a paint and is expanded here instead.
///
/// Both arms are one reference count wide because this rides in [`GraphicsState`], which `q`
/// copies: a page that selects a pattern and then saves and restores around every mark pays a
/// pointer per level rather than a shading, a box and a transfer apiece.
#[derive(Debug, Clone)]
pub(super) enum PatternPaint {
    /// A shading pattern (`/PatternType 2`).
    Shading(Rc<ShadingPattern>),
    /// A tiling pattern (`/PatternType 1`).
    Tiling(Rc<Tiling>),
}

/// A shading pattern as the `scn` left it, and everything the *mark* needs to finish it.
///
/// ISO 32000-2 §11.6.7 splits a shading pattern in two, and the split is this struct. One half
/// is fixed before the `scn` and no later operator may move it:
///
/// > The definition shall not inherit the current values of the graphics state parameters at the
/// > time it is evaluated; those parameters shall take effect only when the resulting pattern is
/// > later used to paint an object.
///
/// The other half belongs to whichever mark paints it, and the same clause says so in as many
/// words:
///
/// > This painting operation is subject to the values of the graphics state parameters in effect
/// > at the time, just as in painting an object with a constant colour.
///
/// [`ShadingDefinition`] is the first half; [`MarkColouring`] is the second. `shading` is the
/// colours one particular [`MarkColouring`] produced — recorded in `built`, so that a mark asking
/// for a different one can tell, and rebuild through `shading::Cache` rather than paint colours
/// the clause does not put there. See [`Interpreter::shading_paint`].
#[derive(Debug)]
pub(super) struct ShadingPattern {
    /// The colours and the geometry, as built under `built`.
    shading: Arc<Shading>,
    /// Table 77's `/BBox` where the pattern's shading states one, and the transform that
    /// places it.
    ///
    /// The box travels as a rectangle and a transform rather than as a `ClipId`, because
    /// the clause makes it a clip "in addition to the current clipping path … in effect at
    /// that time" — the time being when the *pattern is painted*, which may be several `q`
    /// levels away from the `scn` that selected it.
    bbox: Option<([f32; 4], Transform)>,
    /// What §11.6.7 fixed before the `scn`, which is all a rebuild is allowed to read.
    definition: ShadingDefinition,
    /// The mark-time colouring `shading` carries, which one mark later may no longer be current.
    built: MarkColouring,
}

/// The half of a shading pattern's colours ISO 32000-2 §11.6.7 fixes before the `scn`.
///
/// Held whole rather than resolved once because the colours are built again at the mark, and the
/// rebuild has to reach the same answer for every parameter but the two [`MarkColouring`] carries.
/// Keeping the definition's own [`PatternInitial`] *in* this struct is what makes that structural:
/// [`Interpreter::mark_colouring`] and [`Interpreter::build_shading`] take a `&ShadingDefinition`
/// and no `&GraphicsState`, so there is no argument through which the state at the mark could
/// supply the black point, the intent or the smoothness the clause has already decided.
#[derive(Debug)]
pub(super) struct ShadingDefinition {
    /// Table 75's `/Shading`, **unresolved**: `shading::Cache` is keyed by the reference, so a
    /// rebuild of a pattern painted a thousand times costs one build.
    object: Object,
    /// The resource dictionary §8.6.5.1 resolves the shading's `/ColorSpace` name through.
    resources: Dictionary,
    /// §8.7.2's pattern matrix composed with the parent content stream's default space.
    ///
    /// A property of the definition for the same reason as the three `initial` carries: §8.7.2 maps
    /// it to "the default coordinate system of the pattern's parent content stream", which is
    /// §11.6.7's first named parameter and which [`Interpreter::base`] scopes.
    transform: Transform,
    /// §11.6.7's black point compensation, rendering intent and smoothness.
    initial: PatternInitial,
}

impl ShadingPattern {
    /// Whether `other` is this pattern selected again: one shading, placed alike, under one resource
    /// dictionary. What the state a stream began with adds is asked of that state.
    pub(super) fn is_that_of(&self, other: &Self) -> bool {
        self.definition.object == other.definition.object
            && self.definition.transform == other.definition.transform
            && self
                .definition
                .resources
                .is_the_same_map(&other.definition.resources)
    }

    /// Table 75's `/Shading` and the resources its `/ColorSpace` name resolves through: what a
    /// mark painting the pattern asks for the colourants it paints (ADR 8038).
    pub(super) fn stated_space(&self) -> (&Object, &Dictionary) {
        (&self.definition.object, &self.definition.resources)
    }
}

/// Which mark a tiling pattern is the colour of (ISO 32000-2 §8.7.2).
///
/// > All patterns shall be treated as colours; ...
///
/// A colour is a colour whichever operator paints with it, so the same cell covers a path's
/// interior for `f` and a stroke's outline for `S`. The two differ in one thing only — the
/// region the tiles are cut to — and that is what this type carries.
///
/// # Why a stroke does not name a path here
///
/// The obvious construction for the stroking case is the outline as a path, tiled the way a fill's
/// path is; [`Interpreter::tile`] does not do that, on the reason ADR 0028 gives — no crate that
/// builds a display list expands a stroke, all three backends do it themselves, and computing an
/// outline here would be a fourth expander in the one crate whose whole point is that it has none.
/// That reason is about *one* construction. The region a stroke covers is equally the alpha of a
/// group whose single element is that stroke (§11.5.2), and a soft mask is already a command list
/// every backend rasterises with the machinery it has — so the shape travels as a `Command::Stroke`
/// and each backend expands it with its own expander, exactly once, exactly as it expands the
/// strokes it already draws. ADR 0735.
#[derive(Debug, Clone, Copy)]
pub(super) enum Tiled<'a> {
    /// §8.5.3.3's fill: the region is the path's interior under this rule.
    Fill(FillRule),
    /// §8.4.3's stroke: the region is the outline these parameters deposit around the path.
    Stroke(&'a Stroke),
}

/// Which sites the region reaches at all, where that can be asked.
///
/// A fill's interior is scanned onto the lattice ([`Reach`]), so a site whose cell box the interior
/// never touches is not laid: a hatched wall is a few per cent of its own hull. A stroke's outline
/// is not a region that scan can take, and its hull is kept whole.
fn reached(
    tiling: &Tiling,
    path: &Path,
    path_to_pattern: Transform,
    region: Tiled<'_>,
) -> Option<Reach> {
    let Tiled::Fill(rule) = region else {
        return None;
    };
    // not a repair: a cell box's absence is logged where the pattern is read
    //   (`TILING_PATTERN_ENTRY_UNUSABLE`).
    let cell = tiling
        .bbox
        .unwrap_or([0.0, 0.0, tiling.step.0, tiling.step.1]);
    Reach::of(
        path,
        path_to_pattern,
        rule,
        tiling.step,
        (cell[0], cell[2]),
        (cell[1], cell[3]),
    )
}

impl Interpreter<'_> {
    /// Paints a tiling pattern over the area a path's fill or stroke covers.
    ///
    /// The region becomes a clip or a shape mask, the pattern's cell is drawn once inside it,
    /// and its marks are copied to every other tile position. Expanding the tiling here rather
    /// than inventing a display-list paint for it keeps the list flat: a backend never learns
    /// what a pattern is, and the result is resolution-independent because the cell is real
    /// geometry rather than a rendered image.
    ///
    /// [`Tiled`] says which of §8.7.2's two regions this is and why a stroke's arrives as a
    /// mask rather than as a clip.
    ///
    /// Answers whether the cell's own marks composite, which a combined fill and stroke asks:
    /// §11.6.7 makes what the cell evaluates to the object's own opacity, so a part painted
    /// through a translucent cell composites with the other part however opaque the painting
    /// mark's state is (§11.6.2, §11.7.4.4).
    pub(super) fn tile(
        &mut self,
        path: &Arc<Path>,
        transform: Transform,
        region: Tiled<'_>,
        tiling: &Tiling,
        state: &GraphicsState,
    ) -> bool {
        // The pattern is anchored to the page, so the question "which cells does this path
        // touch" has to be asked in the pattern's own coordinates.
        // ADR 4981: taken first, so that no tiling inside this one's cell records itself.
        let to_record = std::mem::take(&mut self.tiling_to_record);
        let Some(to_pattern) = tiling.to_page.invert() else {
            self.note(Unsupported::Shading {
                name: "a tiling pattern's matrix is degenerate".to_owned(),
            });
            return false;
        };
        let path_to_pattern = transform.then(to_pattern);

        // Which sites the region reaches. A fill's is the path's own hull; a stroke's is the
        // outline's, which `pdf_render::stroked_bounds` answers tightly — and it is asked in
        // *device* space, where §8.4.3.2's width is resolved, and the answer mapped into the
        // pattern's, because a zero width means one device pixel and a pattern unit is not one.
        let bounds = match region {
            Tiled::Fill(_) => bounds_of(path, path_to_pattern),
            Tiled::Stroke(stroke) => stroked_bounds(path, stroke, transform).map(|reach| {
                let reach = reach.mapped(to_pattern);
                (reach.min.x, reach.min.y, reach.max.x, reach.max.y)
            }),
        };
        let Some(bounds) = bounds else {
            return false;
        };
        // How many sites that is, is not asked here: the span is cut to what the budget affords
        // in [`Interpreter::repeat_cell`], which is the first place the cell's own size is known
        // and therefore the first place the question has a unit (ADR 0810).
        let ((first_column, last_column), (first_row, last_row)) = spans(tiling, bounds);

        // What cuts the tiles to the region. A fill's interior is a clip, which is exactly
        // what a clip is; a stroke's outline is a shape mask, for [`Tiled`]'s reason — and
        // then the tiles carry the state's own clip instead, unchanged.
        let (clip, shape) = match region {
            Tiled::Fill(rule) => {
                // The path clips every cell, so a tile that falls outside it contributes
                // nothing.
                let clip = Clip {
                    path: (**path).clone(),
                    transform,
                    fill_rule: rule,
                    parent: state.clip,
                };
                let Ok(clip) = self.list.add_clip(clip) else {
                    self.note(Unsupported::LimitReached { limit: "max_clips" });
                    return false;
                };
                (Some(clip), None)
            }
            Tiled::Stroke(stroke) => {
                let Some(shape) = self.stroke_shape(path, transform, stroke) else {
                    self.note(Unsupported::LimitReached {
                        limit: "max_soft_masks",
                    });
                    return false;
                };
                (state.clip, Some(shape))
            }
        };

        // §11.6.7: "the pattern definition shall be treated as if it were implicitly enclosed
        // in a non-isolated transparency group: a non-knockout group for tiling patterns …
        // The definition shall not inherit the current values of the graphics state
        // parameters at the time it is evaluated; those parameters shall take effect only
        // when the resulting pattern is later used to paint an object." So every cell below
        // runs with the transparency parameters at their defaults — which is what
        // `Interpreter::cell_state` gives it — and the state's own blend mode, alpha constant
        // and soft mask are applied *once*, to the finished tiling, by the group pushed after
        // the loop. NOTE 2 asks for exactly that shape: "[i]n a raster-based implementation of
        // tiling, it is advisable to treat all tiles as a single transparency group. This
        // avoids artifacts due to multiple marking of pixels along the boundaries between
        // adjacent tiles."
        //
        // Were each cell to inherit them instead, an `0.5 ca` under a pattern would be applied
        // per tile rather than to the pattern, and the graphics state's soft mask would reach
        // nothing at all (ADR 0107).
        let mark = self.list.command_count();

        // §11.6.4.4 puts the two alpha constants on different operators — `ca` on a fill and
        // `CA` on a stroke — and a pattern is the colour of one mark rather than of both, so
        // which constant applies to the finished tiling is which operator invoked it.
        let alpha = match region {
            Tiled::Fill(_) => state.fill_alpha,
            Tiled::Stroke(_) => state.stroke_alpha,
        };

        // The one interpretation the whole tiling gets, at the first site the span reaches.
        // §8.7.3.1's cell "shall be replicated at fixed horizontal and vertical intervals", and
        // a replica is this cell's commands displaced: see [`pdf_render::Cell`] for what makes
        // the two the same picture, and ADR 0430 for what it saves: a content stream run once
        // per site would make a bomb inside a cell cost its decode four thousand times over.
        let at = pdf_render::Mark::of(&self.list);
        let offset = Transform::translate(
            tiling.step.0 * as_f32(first_column),
            tiling.step.1 * as_f32(first_row),
        );
        // §11.7.5.2's sixth condition: "[i]f the current colour is a tiling pattern, all objects
        // in the definition of its pattern cell also satisfy the foregoing conditions." The cell
        // runs from `Interpreter::cell_state` for §11.6.7's reason, so a mark inside it cannot see
        // the mark that invoked it; the four conditions are read off `state` here and carried
        // down, with `alpha` above naming which of §11.6.4.4's two constants the invoking mark
        // is under. **A stroke's shape mask is a fifth condition and it fails**: the tiles are
        // multiplied by a coverage that is below 1.0 wherever the outline is anti-aliased, so
        // the marks inside such a cell are not opaque and §11.7.5.2's sixth condition cannot be
        // met through them.
        let (inside, transfer) = self.cell_paint_parameters(state, region, shape.is_none(), alpha);
        self.tiling_cells_running = self.tiling_cells_running.saturating_add(1);
        let (box_clip, transfer, reading) = self.run_cell_scoped(
            tiling,
            state,
            offset.then(tiling.to_page),
            clip,
            inside,
            transfer,
        );
        self.tiling_cells_running = self.tiling_cells_running.saturating_sub(1);
        let drawn = self.settle_cell(
            tiling,
            mark,
            (offset, to_pattern),
            (box_clip, clip),
            to_record,
        );

        // Taken after the box and the fold are settled, so that what every site copies is the
        // finished cell rather than the question.
        // `clip` is the path's own, which bounds the whole tiling: it is what tells a clip the
        // cell built from one that was already in force. See [`pdf_render::Cell`].
        let cell = pdf_render::Cell::drawn(&self.list, at, clip);
        // Asked of the one cell before it is copied: the copies are the same marks displaced.
        let cell_composites = self.marks_composite(mark);
        let reach = reached(tiling, path, path_to_pattern, region);
        self.repeat_cell(
            &cell,
            mark,
            tiling,
            Sites {
                columns: (first_column, last_column),
                rows: (first_row, last_row),
                reach: reach.as_ref(),
            },
            to_pattern,
        );

        // The two groups the finished tiling may want, and which of §11.6.4.1's sources of
        // shape and opacity each one carries.
        self.compose_tiling(mark, (alpha, shape), state, reading);
        self.record_tiling(mark, transfer);
        // A fill's tiles are inside the region's clip, a stroke's inside the clip in force and
        // shaped by `shape`: `clip` names the first in either case (ADR 5045).
        if let Some(cell) = drawn {
            self.recorded_shape = shape;
            self.note_recorded_tiling(mark, (cell, clip), tiling, offset);
        }
        cell_composites
    }

    /// Table 74's box, and the marks it halves: both are settled on the cell itself, so every site
    /// is a copy of the settled figure rather than a repetition of the question.
    ///
    /// ADR 4981: where `to_record`, the cell as it was drawn, once its box is settled — a box that
    /// cuts nothing taken off, as every copy will have it — and before the fold rewrites it for the
    /// copies.
    fn settle_cell(
        &mut self,
        tiling: &Tiling,
        mark: usize,
        placement: (Transform, Transform),
        clips: (Option<pdf_render::ClipId>, Option<pdf_render::ClipId>),
        to_record: bool,
    ) -> Option<Arc<[Command]>> {
        let corners = tiling.bbox?;
        let plan = self.settle_cell_box(mark, corners, placement, tiling.step, clips);
        // not a repair: a slice of this reader's own command list, not a value the file states.
        let drawn = to_record.then(|| self.list.commands().get(mark..).unwrap_or_default().into());
        if !plan.is_empty() {
            self.fold_repeated_marks(mark, &plan, clips);
        }
        drawn
    }

    /// ADR 5045: readies the record of the tiling a stroke is about to paint — under
    /// `Purpose::Print` alone, and not inside a cell whose commands the enclosing tiling copies.
    pub(super) fn prepare_tiling_record(&mut self) {
        self.recorded_tiling = None;
        self.recorded_shape = None;
        self.tiling_to_record = self.view.purpose() == crate::optional_content::Purpose::Print
            && self.tiling_cells_running == 0;
    }

    /// ADR 5045: the record of the tiling a stroke of `outline` under `transform` and `stroke` just
    /// painted, as a [`pdf_render::TiledFill`] whose part is the stroke and its shape mask; nothing
    /// where the tiling recorded nothing.
    pub(super) fn take_stroke_record(
        &mut self,
        outline: &Arc<Path>,
        transform: Transform,
        stroke: &Stroke,
    ) {
        let (Some(recorded), Some(shape)) =
            (self.recorded_tiling.take(), self.recorded_shape.take())
        else {
            return;
        };
        self.tiled_fills.push(pdf_render::TiledFill {
            outline: Arc::clone(outline),
            transform,
            part: pdf_render::TiledPart::Stroke {
                stroke: stroke.clone(),
                shape,
            },
            tiling: Arc::new(recorded),
        });
    }

    /// ADRs 4981, 5031 and 5045: what [`Interpreter::tile`] expanded for a glyph's or a path's fill
    /// or stroke, for its mark to carry — the tiles from `mark` on, the clip `region_clip` they are
    /// drawn inside, the settled `cell` drawn at `offset`, and the lattice.
    #[cold]
    fn note_recorded_tiling(
        &mut self,
        mark: usize,
        (cell, region_clip): (Arc<[Command]>, Option<pdf_render::ClipId>),
        tiling: &Tiling,
        offset: Transform,
    ) {
        self.recorded_tiling = Some(pdf_render::TilingMark {
            commands: mark..self.list.command_count(),
            region_clip,
            cell,
            matrix: tiling.to_page,
            step: tiling.step,
            site: (offset.e, offset.f),
            bbox: tiling.bbox,
        });
    }

    /// A pattern's `/Matrix` (ISO 32000-2 §8.7.2; Table 74 and Table 75 each state "An array of six
    /// numbers"), read by [`crate::shading::matrix_of`]. One that is not six numbers states no
    /// matrix: the pattern is read under the entry's default, the identity, and the page says so —
    /// in the log at the content that painted with it, and in its own report (ADR 6398).
    pub(super) fn pattern_matrix(&mut self, dict: &Dictionary) -> Transform {
        crate::shading::matrix_of(self.document, dict, "Matrix").unwrap_or_else(|_| {
            self.say_repair(&crate::repair::PATTERN_MATRIX_MALFORMED);
            Transform::IDENTITY
        })
    }

    /// Resolves a pattern name, for `scn` in a `/Pattern` colour space.
    ///
    /// §8.7.3.2 makes the operand a name into Table 34's `/Pattern` subdictionary:
    ///
    /// > This name shall be the key of an entry in the Pattern subdictionary of the current
    /// > resource dictionary (see 7.8.3, "Resource dictionaries"), whose value shall be the
    /// > stream object representing the pattern.
    ///
    /// A name that finds nothing there leaves the paint at §8.6.8's initial value for a
    /// `Pattern` space — "a pattern object that causes nothing to be painted" — so every
    /// subsequent fill and stroke in that space marks the page with nothing. That is why the
    /// miss is reported rather than left to look like a producer's transparent figure.
    pub(super) fn pattern(
        &mut self,
        name: &Name,
        resources: &Dictionary,
        tint: &[f32],
        state: &GraphicsState,
        fill: bool,
    ) -> Option<PatternPaint> {
        let label = String::from_utf8_lossy(name.as_bytes()).into_owned();
        // Unresolved first, for the same reason `draw_xobject` reads its entry that way: the
        // reference is the one thing that says which stream a tiling cell is.
        let Some(entry) = self.resource_entry(resources, "Pattern", name) else {
            self.note_missing_state_resource("Pattern", name, "is not in /Pattern");
            return None;
        };
        let source = entry.as_reference();
        let object = self.document.resolve(&entry);
        let dict = match &object {
            Object::Dictionary(dict) => dict.clone(),
            Object::Stream(stream) => stream.dict.clone(),
            // §8.7.3.2's "value shall be the stream object representing the pattern" for a
            // tiling one, Table 75's dictionary for a shading one — so a `/Pattern` entry that
            // is neither is a pattern with no definition, which is the same failure as a name
            // the subdictionary omits arriving one step later.
            _ => {
                self.note_missing_state_resource(
                    "Pattern",
                    name,
                    "is not a dictionary or a stream",
                );
                return None;
            }
        };

        match self.document.integer_key(&dict, "PatternType") {
            Some(1) => {
                return self
                    .tiling(&label, &object, source, &dict, tint, state, fill)
                    .map(PatternPaint::Tiling);
            }
            Some(2) => {}
            other => {
                self.note(Unsupported::Shading {
                    // not a repair: the number is only the text of a diagnostic, not a value drawn
                    // with.
                    name: format!("/{label} is pattern type {}", other.unwrap_or(0)),
                });
                return None;
            }
        }

        // A pattern is positioned relative to its parent content stream's default space
        // (§8.7.2), which `self.base` holds, not to the transform in force where it is used.
        // Getting this wrong moves every gradient by whatever the current transform happened
        // to be.
        let matrix = self.pattern_matrix(&dict);
        // Unresolved on purpose: `shading::Cache` is keyed by the reference, and a pattern
        // painted a thousand times states the same one every time.
        // not a repair: an absent entry stays absent (Null), no value is substituted.
        let shading_object = dict.get("Shading").cloned().unwrap_or(Object::Null);

        // §11.6.7 and Table 75 both say which graphics state a shading pattern's definition is
        // evaluated under, and it is the one the *content stream began with*, augmented by the
        // pattern's own `/ExtGState` — neither the `scn` that selects it nor the mark that paints
        // it. §8.6.5.9's black point compensation, §8.6.5.8's intent and §10.7.3's smoothness
        // come from there, and they are carried in the definition so that no mark can reach past
        // them for the state's own.
        //
        // The colours built here are the ones a mark under *this* state would ask for. That is
        // the whole of what the `scn` decides: §11.7.2's compositing target and §10.5's transfer
        // function belong to the mark, so [`Interpreter::shading_paint`] compares and rebuilds
        // where the mark asks for something else. Building now rather than only at the paint is
        // what makes the common page — one state from the `scn` to every mark — one build.
        let (initial, unreadable) = self.pattern_initial.clone().augmented(self.document, &dict);
        self.note_unreadable_black_generation(&format!("the pattern /{label}"), unreadable);
        let definition = ShadingDefinition {
            object: shading_object,
            resources: resources.clone(),
            transform: matrix.then(self.base),
            initial,
        };
        let built = self.mark_colouring(&definition);
        match self.build_shading(&definition, &built) {
            Ok(shading) => {
                self.note_unpainted_background(&label, &definition.object, shading.background);
                Some(PatternPaint::Shading(Rc::new(ShadingPattern {
                    shading: Arc::new(shading),
                    // Stated "in the shading's target coordinate space", which for a pattern is
                    // the pattern space — the shading's own `/Matrix` (type 1 only) is applied
                    // inside `build` and comes *after* this.
                    bbox: crate::shading::bbox_of(self.document, &definition.object)
                        .map(|corners| (corners, definition.transform)),
                    definition,
                    built,
                })))
            }
            Err(crate::shading::ShadingError::ColourSpace { refused }) => {
                self.note_refused_space(&definition.object, &format!("/{label}"), &refused);
                None
            }
            Err(error) => {
                self.note(Unsupported::Shading {
                    name: format!("/{label}: {error}"),
                });
                None
            }
        }
    }

    /// The paint a non-stroking mark under `state` puts on the page.
    ///
    /// On the interpreter rather than on [`GraphicsState`] because a shading pattern's colours
    /// are the *mark's* (§11.6.7, [`Interpreter::shading_paint`]) and building them needs the
    /// document, the resource dictionary and `shading::Cache` — none of which a graphics state
    /// has. Every other paint is the state's own and comes straight back from
    /// [`GraphicsState::solid_fill`].
    ///
    /// §11.6.4.4's constant alpha is applied here, and reaching every colour a shading carries is
    /// the only way to apply it to one (`Shading::with_alpha`): `alphatrans.pdf` states
    /// `Gradient: .5` on the page and draws its gradient over three other objects (ADR 0024).
    ///
    /// Called **once per mark**: a rebuild costs a build, so asking twice for one command would
    /// pay twice.
    ///
    /// §10.5's transfer function reaches no colour built here, and that is §11.7.5.3's NOTE
    /// rather than an omission: its values "are used only when all colour compositing has been
    /// completed and rasterization is being performed", which is where §11.7.5.2's channel
    /// applies them ([`Interpreter::mark_transfer`], ADR 1266).
    pub(super) fn fill_paint(&mut self, state: &GraphicsState) -> Paint {
        let Some(PatternPaint::Shading(pattern)) = &state.fill_pattern else {
            let colour = self.solid_colour(state, true);
            return Paint::Solid(pdf_render::Color {
                a: colour.a * state.fill_alpha,
                ..colour
            });
        };
        let pattern = Rc::clone(pattern);
        self.shading_paint(&pattern, state.fill_alpha)
    }

    /// §11.7.5.2's function for one mark, split into the half that goes inside the colour and
    /// the half that rides on the mark.
    ///
    /// §11.7.5.2 chooses the function by the topmost object covering a point and §11.7.5.3's NOTE
    /// applies it "only when all colour compositing has been completed", so the function belongs
    /// on the mark — [`Interpreter::draw_mark`] — and never in the colour. **Every paint answers
    /// the same way**, a shading pattern's ramp included: applying the function to a *simplified*
    /// ramp's stops would draw the chord between the transferred ends rather than the curve
    /// (ADR 0479), but the channel does not apply it to the ramp at all — it applies it to the
    /// finished device pixel, where the clause puts it, so the ramp is sampled raw and the curve
    /// is evaluated once per pixel instead of once per stop. ADR 1266.
    ///
    /// # A `DeviceGray` colour
    ///
    /// ISO 32000-2 §10.5:
    ///
    /// > When the current colour space is DeviceGray and the output device's native colour space
    /// > is DeviceCMYK , a PDF processor shall use only the gray transfer function.
    ///
    /// `DeviceGray` reaches a CMYK device in this tree as §10.4.2.3's black ink alone — the space
    /// `output_intent::grey_reading` chooses and `pdf_colour`'s `intent_grey` builds, on §10.8.3's
    /// simulated press and on a CMYK intent's preview — so a fill or a stroke painted in that
    /// space carries [`crate::content::Transfer::grey_alone`]. Which device the result reaches is
    /// still the backend's: the screen takes the three functions it always took. A `/DefaultGray`
    /// outranks the reading by §8.6.5.6, and its colour is then not a `DeviceGray` one by the
    /// time it is painted. ADR 3770.
    pub(super) fn mark_transfer(
        &mut self,
        state: &GraphicsState,
        painted: Painted,
    ) -> Option<Arc<crate::content::Transfer>> {
        let chosen = self.transfer_for_mark(state, painted)?;
        let space = match painted {
            Painted::Filled => &state.fill_space,
            Painted::Stroked => &state.stroke_space,
            Painted::Image { .. } | Painted::Shading { .. } => return Some(Arc::clone(chosen)),
        };
        if space.is_grey_as_intent_black() {
            return state.transfer.shared_grey_alone().cloned();
        }
        Some(Arc::clone(chosen))
    }

    /// [`Interpreter::mark_transfer`] for an image `XObject` or an inline image, whose colours are
    /// specified in its own `/ColorSpace` — or, for a stencil mask, in the current non-stroking
    /// colour's (§8.9.6.2) — rather than in the graphics state's.
    ///
    /// §10.5's special case is for "colours specified in the DeviceGray colour space", and an
    /// image's samples are colours specified in its space as much as a fill's operands are in the
    /// fill's: on §10.8.3's simulated press §10.4.2.3 puts a `DeviceGray` sample on the black ink
    /// alone and leaves cyan, magenta and yellow at 0, which "shall not be passed through their
    /// respective transfer functions but are rendered directly". So such an image carries
    /// [`crate::content::Transfer::grey_alone`] as a grey fill does. The space is read under
    /// [`Interpreter::reading`], the reading the decode reads it under, so a `/DefaultGray` that
    /// outranks the reading by §8.6.5.6 outranks it here too; and only where a function is in
    /// force and `DeviceGray` can be the black ink at all, so no other page parses the entry twice.
    /// ADR 3807.
    #[expect(
        clippy::doc_markdown,
        reason = "the paragraph quotes §10.5 verbatim, and a quotation may not gain backticks"
    )]
    pub(super) fn image_transfer(
        &mut self,
        state: &GraphicsState,
        soft_mask: bool,
        stencil: bool,
        dict: &Dictionary,
        resources: &Dictionary,
    ) -> Option<Arc<crate::content::Transfer>> {
        let chosen = self.transfer_for_mark(state, Painted::Image { soft_mask })?;
        if self.grey == crate::colour::GreyReading::Device {
            return Some(Arc::clone(chosen));
        }
        let grey = if stencil {
            state.fill_space.is_grey_as_intent_black()
        } else {
            crate::colour::ColourSpace::parse_under(
                self.document,
                &self.document.get_key(dict, "ColorSpace"),
                resources,
                self.reading(),
            )
            .is_some_and(|space| space.is_grey_as_intent_black())
        };
        if grey {
            return state.transfer.shared_grey_alone().cloned();
        }
        Some(Arc::clone(chosen))
    }

    /// Reads the invoking mark's opacity and transfer before definition-state evaluation.
    fn cell_paint_parameters(
        &mut self,
        state: &GraphicsState,
        region: Tiled<'_>,
        no_shape_mask: bool,
        alpha: f32,
    ) -> (bool, Option<Arc<crate::content::Transfer>>) {
        let inside = self.opaque_ancestry
            && no_shape_mask
            && alpha >= 1.0
            && state.blend == BlendMode::Normal
            && state.soft_mask.is_none();
        let transfer = self.mark_transfer(
            state,
            Painted::of(state, matches!(region, Tiled::Stroke(_))),
        );
        (inside, transfer)
    }

    /// As [`Interpreter::fill_paint`], for a stroking mark and §11.6.4.4's stroking constant.
    pub(super) fn stroke_paint(&mut self, state: &GraphicsState) -> Paint {
        let Some(PatternPaint::Shading(pattern)) = &state.stroke_pattern else {
            let colour = self.solid_colour(state, false);
            return Paint::Solid(pdf_render::Color {
                a: colour.a * state.stroke_alpha,
                ..colour
            });
        };
        let pattern = Rc::clone(pattern);
        self.shading_paint(&pattern, state.stroke_alpha)
    }
}
