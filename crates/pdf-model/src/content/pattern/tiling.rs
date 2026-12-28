//! §8.7.3: a tiling pattern read from its stream: the cell, its steps and bounding box, and the
//! resources its content runs under (ADR 2081).

use std::rc::Rc;

use pdf_render::Transform;
use pdf_syntax::{Dictionary, Object, ObjectId};

use crate::colour::ColourSpace;

use crate::content::report::Unsupported;
use crate::content::{GraphicsState, Interpreter};
use crate::narrowing::finite;

use super::lattice::non_zero;

/// A tiling pattern: a cell of content, and how to repeat it.
#[derive(Debug)]
pub(in crate::content) struct Tiling {
    /// The cell's content stream, read **once** for the whole tiling (ADR 0430).
    ///
    /// Routed like the other three of §7.8.2's nested streams since the cell stopped being
    /// re-interpreted per site: a decode the memo declines is windowed, and a window is read
    /// once here rather than four thousand times. ADR 0427's exception ends with the loop that
    /// caused it.
    pub(in crate::content) content: crate::content::reader::NestedContent,
    /// The resources its operators name.
    pub(super) resources: Dictionary,
    /// The pattern stream's own object, where the `/Pattern` entry named it by reference.
    ///
    /// Carried for the ledger alone: the cell is run where the pattern is painted, not where
    /// it is selected, and the run is what has to say which stream it is.
    pub(super) source: Option<ObjectId>,
    /// Spacing between cells, in pattern space. Never zero.
    pub(super) step: (f32, f32),
    /// ISO 32000-2 §8.7.3.1 Table 74's `/BBox`, the pattern cell's bounding box, in pattern
    /// space.
    ///
    /// > These boundaries shall be used to clip the pattern cell.
    ///
    /// Carried per cell rather than applied once, because the clause clips *each* cell: a
    /// cell whose content runs past its own box would otherwise spill into the next cell's,
    /// and where `/XStep` exceeds the box — which is how a pattern tiles with gaps — it would
    /// spill into the gap between them. `/BBox` is required, so a pattern without one is
    /// malformed; it is then not clipped, which is the only reading that draws anything.
    pub(super) bbox: Option<[f32; 4]>,
    /// Maps pattern space to page space, through the parent content stream's default space
    /// (§8.7.2).
    pub(in crate::content) to_page: Transform,
    /// The graphics state the pattern's parent content stream began with, which the cell starts
    /// from (ISO 32000-2 §8.7.3.1's second step).
    ///
    /// Taken here, at the `scn` that selects the pattern, from the stream the `scn` runs in —
    /// the same stream [`Self::to_page`] is placed from through `Interpreter::base` — rather than
    /// at the paint. §8.7.2 makes the parent stream one stream for both: the matrix maps "to the
    /// default coordinate system of the pattern's parent content stream", and the state installed
    /// is the one "in effect at the beginning of the pattern's parent content stream". A pattern
    /// selected on a page and painted in a form or a Type 3 glyph that inherits the colour is
    /// still the page's pattern, so its cell starts from the page's beginning state and not the
    /// form's (ADR 8063).
    pub(in crate::content) starts_from: Rc<GraphicsState>,
    /// The colour an uncoloured pattern is poured through, if it is uncoloured.
    ///
    /// `/PaintType 2` cells carry no colour of their own; the colour comes from `scn`.
    pub(in crate::content) tint: Option<Rc<TintSource>>,
}

/// Immutable source selected alongside an uncoloured tiling pattern.
#[derive(Debug)]
pub(in crate::content) struct TintSource {
    /// The resolved selection space, independent of later resource dictionaries.
    pub(in crate::content) space: ColourSpace,
    /// Only components the selected space can consume are retained.
    pub(in crate::content) values: Box<[f32]>,
    /// The reading of the `DeviceCMYK` family the space is or holds where it was selected,
    /// which a cell mark reads again where it is painted (§11.7.2, ADR 2276).
    pub(in crate::content) device_cmyk: Option<ColourSpace>,
}

impl TintSource {
    /// Whether the two are one colour of one space ([`ColourSpace::is_that_of`]).
    pub(in crate::content) fn is_that_of(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
            || (self.values == other.values
                && self.space.is_that_of(&other.space)
                && crate::content::colour::are_one_space(
                    self.device_cmyk.as_ref(),
                    other.device_cmyk.as_ref(),
                ))
    }
}

impl Interpreter<'_> {
    /// Reads a tiling pattern's cell and how it repeats.
    #[expect(
        clippy::too_many_arguments,
        reason = "the pattern's entry arrives in three shapes — the object, its reference and \
                  its dictionary — and each is read by a different part of the cell's construction"
    )]
    pub(super) fn tiling(
        &mut self,
        name: &str,
        object: &Object,
        source: Option<ObjectId>,
        dict: &Dictionary,
        tint: &[f32],
        state: &GraphicsState,
        fill: bool,
    ) -> Option<Rc<Tiling>> {
        let stream = object.as_stream()?;
        // §8.7.3.1: "The appearance of the pattern cell shall be defined by a content stream
        // containing the painting operators needed to paint one instance of the cell." So the
        // cell is §7.8.2's sequence of instructions, what a damaged filter delivered of it is
        // drawn as such a sequence and reported (ADR 0343's choice; ADR 2812 says why it is a
        // choice and not a subset of the cell), and the tiling replicates that cell at the
        // file's own `/XStep` and `/YStep` — nothing stands in place of the marks the damage
        // took.
        // See [`Interpreter::content_stream`].
        //
        // A cell whose stream cannot be decoded at all is **reported**, never dropped with the
        // page coming back complete and the pattern silently unpainted. A form says
        // `undecodable form /Fx` in the same circumstance, and this is the same sentence for
        // the other of §7.8.2's five.
        let Some(content) =
            self.content_stream(stream, &format!("a tiling pattern /{name} (§8.7.3.1)"))
        else {
            self.note(Unsupported::Operator {
                operator: format!("undecodable tiling pattern /{name}"),
            });
            return None;
        };

        // Table 74's `/TilingType`, "[a] code that controls adjustments to the spacing of tiles
        // relative to the device pixel grid". `pdf_render::lattice` carries the three codes and
        // the arithmetic each one asks for; [`Interpreter::lattice`] below is where the device
        // pixel grid comes from, and ADR 1080 is why the answer lives in those two places.
        //
        // It is read and not **reported**, which is a decision and not an omission (ADR 1031):
        // an `Unsupported` here would name a departure on almost every patterned page in the
        // world, and take each of them off the oracle's judged list to say it.
        let tiling_type = self
            .document
            .integer_key(dict, "TilingType")
            .and_then(pdf_render::TilingType::from_code);
        // `/XStep` and `/YStep` may differ from the cell's bounding box, which is how a
        // pattern tiles with gaps or with overlap. Table 74 makes both "(Required)" and says of
        // each that it "shall not be zero": zero would put every cell in one place, and an
        // absent entry states no spacing at all.
        let step_x = self
            .document
            .get_key(dict, "XStep")
            .as_number()
            .and_then(finite)
            .and_then(non_zero);
        let step_y = self
            .document
            .get_key(dict, "YStep")
            .as_number()
            .and_then(finite)
            .and_then(non_zero);
        let bbox = self.document.get_key(dict, "BBox");
        let bbox: Vec<f32> = bbox.as_array().map_or_default(|items| {
            items
                .iter()
                // Each value's meaning is its place, so nothing is read past one that is no number.
                .map_while(|item| self.document.resolve(item).as_number().and_then(finite))
                .collect()
        });
        // **A pattern that states no nonzero spacing is refused, and said** (ADR 3451). The
        // cells' positions are the one thing §8.7.3.1 has the step decide, and no clause
        // supplies one in its place: spacing the cells by the `/BBox` would be a lattice the
        // file never stated, drawn as though it had. The paint stays §8.6.8's initial pattern,
        // which "causes nothing to be painted", and the page says which pattern and why.
        let (Some(step_x), Some(step_y)) = (step_x, step_y) else {
            let missing = match (step_x, step_y) {
                (None, None) => "/XStep and /YStep",
                (None, Some(_)) => "/XStep",
                _ => "/YStep",
            };
            self.note(Unsupported::Shading {
                name: format!(
                    "tiling pattern /{name} states no nonzero {missing}, which Table 74 requires"
                ),
            });
            return None;
        };
        let step = (step_x, step_y);
        // Normalised to (left, bottom, right, top): the clause names the four edges in that
        // order and producers write the corners in any of them, exactly as they do for a page
        // box. A box with no extent in one direction is still the cell's clip. Table 74's NOTE 1
        // — "\[a] BBox of zero height or width will still paint one pixel" — is what §10.7.4's
        // scan conversion makes of it, "\[a] zero-width or zero-height rectangle paints a line 1
        // pixel wide", and every backend builds a clip's region by that rule
        // (`pdf_render::clip_region`), so the cell keeps its line and loses what lies beyond it
        // (ADR 3009).
        let cell_box = match bbox.as_slice() {
            [x0, y0, x1, y1] => Some([x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)]),
            _ => None,
        };

        // Table 74 makes a tiling pattern's `/Resources` "( Required )", and §7.8.3 requires it
        // of a pattern in the same breath as of a form: "This shall apply to content streams that
        // define form XObjects, patterns, and annotation appearances." What no sentence does is
        // give a pattern the *fallback* it gives the other two — the fourth bullet Errata
        // Collection 3 retired named form XObjects and Type 3 fonts, its NOTE 3 adds annotation
        // appearance streams, and neither names a pattern. So a pattern stating none has a
        // current resource dictionary that defines nothing: every name its cell uses is reported
        // by `draw_xobject`, `font` and their neighbours as a resource the file never defined,
        // and what the cell draws without a name is still drawn (trap 5). Reading the invoking
        // stream's dictionary instead would be a fallback the clause does not state, and it is
        // the reading `pdf-archive`'s survey had until ADR 1059 (ADR 1055 section 5).
        // Either is a defect of the file Table 74 names, and logged (ADR 3792).
        let stated = self.document.get_key(dict, "Resources");
        if !matches!(stated, Object::Dictionary(_)) {
            self.record_repair(&crate::repair::TILING_PATTERN_ENTRY_UNUSABLE);
        }
        let resources = stated.as_dict().cloned().unwrap_or_default();

        // `/PaintType 2` describes a stencil rather than a picture: the cell carries no
        // colour and the current colour is poured through it.
        let tint = match self.document.integer_key(dict, "PaintType") {
            Some(2) => {
                let space = if fill {
                    &state.fill_space
                } else {
                    &state.stroke_space
                };
                // A bare `/Pattern` names no underlying space, so the operand count is the
                // only evidence of what the colour is — the same fallback `scn` uses when
                // a declared space and its operands disagree.
                let space = match space {
                    ColourSpace::Pattern { base: Some(base) } => (**base).clone(),
                    ColourSpace::Pattern { base: None } => match tint.len() {
                        3 => ColourSpace::Rgb,
                        4 => ColourSpace::Cmyk,
                        _ => ColourSpace::Gray,
                    },
                    other => other.clone(),
                };
                let count = space.components();
                Some(Rc::new(TintSource {
                    device_cmyk: self.device_cmyk_selected(&space),
                    space,
                    values: tint.iter().take(count).copied().collect(),
                }))
            }
            _ => None,
        };
        if cell_box.is_none() {
            // Table 74 makes `/BBox` "(Required)"; where it is not four finite numbers the cell is
            // tiled from the origin at the step's size and left unclipped (`lattice::spans`).
            self.record_repair(&crate::repair::TILING_PATTERN_ENTRY_UNUSABLE);
        }

        // §8.7.2: the pattern matrix "maps the pattern's internal coordinate system to the
        // default coordinate system of the pattern's parent content stream", which `base` holds.
        let stated = self.pattern_matrix(dict).then(self.base);
        let (to_page, step) = self.lattice(tiling_type, stated, step, cell_box);

        Some(Rc::new(Tiling {
            content,
            resources,
            source,
            step,
            bbox: cell_box,
            to_page,
            starts_from: Rc::clone(&self.pattern_initial.stream),
            tint,
        }))
    }
}
