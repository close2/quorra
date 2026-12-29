//! Entering a form `XObject` and the frame a stream runs in, ISO 32000-2 §8.10 and §12.5.6.23.
//!
//! `Do` is where the walk leaves one content stream for another: it decides between an image
//! and a form, enters the form under its `/Matrix` and `/Resources` (§8.10.1), saves and
//! restores the walk's state around it ([`Walk::enter_frame`], [`Walk::leave_frame`]) and records
//! the edit the form asked for, so a form drawn more than once can be split ([`super::forms`]).

use pdf_render::Transform;
use pdf_syntax::object::{Dictionary, Name, Object};

use super::forms::Asked;
use super::{
    AddedForms, AddedImages, AddedMasks, AddedStates, Edits, Entered, FormEdit, Frame,
    GraphicsState, InForce, MAX_DEPTH, Operand, Overrides, Saved, TextState, Walk, apply_edits,
    holds, map_box, overlaps, page_resources, proxies, stated_resources,
};

/// What a stream's edits name that its producer's resources do not hold.
pub(super) struct Named {
    forms: AddedForms,
    images: AddedImages,
    overrides: Overrides,
    masks: AddedMasks,
}

impl Named {
    /// Whether they name nothing new.
    pub(super) fn is_empty(&self) -> bool {
        self.forms.is_empty()
            && self.images.is_empty()
            && self.overrides.is_empty()
            && self.masks.is_empty()
    }
}

impl Walk<'_> {
    /// `Do`: an image that meets the region is cleared (§12.5.6.23); a form or an image the
    /// removal cannot clear is refused by its own narrower reason.
    pub(super) fn do_xobject(
        &mut self,
        operands: &[(Operand, usize)],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some((name, name_start)) = operands.iter().find_map(|(operand, start)| match operand {
            Operand::Name(bytes) => Some((bytes.clone(), *start)),
            _ => None,
        }) else {
            return Ok(());
        };
        let xobjects = self.document.get_key(&self.resources, "XObject");
        let Some(entry) = xobjects
            .as_dict()
            .and_then(|dict| dict.get_by_name(&Name::new(name.as_slice())))
            .cloned()
        else {
            return Err(format!(
                "the content draws /{} which /Resources /XObject does not define; the page is \
                 refused",
                String::from_utf8_lossy(&name)
            ));
        };
        let object = self.document.resolve(&entry);
        let Some(dict) = object.as_dict() else {
            return Err(format!(
                "the content draws /{}, which does not resolve to a stream; the page is refused",
                String::from_utf8_lossy(&name)
            ));
        };
        let subtype = self
            .document
            .get_key(dict, "Subtype")
            .as_name()
            .map_or_default(|name| name.as_bytes().to_vec());
        match subtype.as_slice() {
            b"Image" => {
                self.painted = self.painted.saturating_add(1);
                let placed = self.unit_square();
                // Every sample's centre lies inside the placed unit square, so a region holding
                // the square's box destroys every sample: the picture the image showed is gone,
                // and what is drawn in its place is the redaction's mark (`marked`, ADR 4429).
                self.took_whole(self.regions.iter().any(|region| holds(*region, placed)));
                self.stencil_painted(dict, placed)?;
                if !self.regions.iter().any(|region| overlaps(*region, placed)) {
                    // The image is nowhere near a redaction: it crosses the output untouched.
                    self.image_missed(&entry, dict);
                    return Ok(());
                }
                self.clear_image(
                    &name,
                    (&entry, &object),
                    (name_start, keyword_start.saturating_add(2)),
                )
            }
            b"Form" => self.run_form(
                &name,
                &entry,
                &object,
                Entered::Drawn {
                    name_start,
                    do_end: keyword_start.saturating_add(2),
                },
            ),
            _ => {
                if self
                    .regions
                    .iter()
                    .any(|region| overlaps(*region, self.unit_square()))
                {
                    return Err(format!(
                        "§12.5.6.23: a /{} XObject meets the region, whose content the removal \
                         does not reach; the page is refused",
                        String::from_utf8_lossy(&subtype)
                    ));
                }
                Ok(())
            }
        }
    }

    /// Whether a form whose box `bounds`, `placed` on the page, meets a region says more than its marks do
    /// of what is there: its `/Ref`, `/OPI` and `/PtData` are of all its area, whatever marks it has
    /// (ADRs 10678, 10702). A box that cannot be read meets every region.
    ///
    /// # Errors
    ///
    /// Where a written file is read back, which has no such form.
    fn says_more(
        &self,
        shown: &str,
        form: &Dictionary,
        (bounds, placed): (Option<[f32; 4]>, Transform),
    ) -> Result<bool, String> {
        let is_met = self
            .regions
            .iter()
            .any(|region| bounds.is_none_or(|bounds| overlaps(*region, map_box(placed, bounds))));
        let says_more = is_met
            && (proxies::stands_in(self.document, form)
                || self.document.get_key(form, "PtData") != Object::Null);
        if says_more && self.reading_back {
            return Err(format!(
                "§8.10.4, §14.11.7 and §12.10.5: the form /{shown} under the region still leads to what \
                 it stands in for, or has the data of its points"
            ));
        }
        Ok(says_more)
    }

    /// `Do` on a form `XObject` (§8.10): the walk **enters** the form's own content stream.
    ///
    /// A form is "a self-contained description of any sequence of graphics objects" (§8.10.1), so
    /// the marks it draws under the region are described in *its* stream and removing them is an
    /// edit of that stream. Entering it is not optional even for a form the region misses: the
    /// interpreter runs a form's content inline, so every code it shows is in the placed
    /// quadrilaterals this walk is held to, and a walk that skipped the form would disagree with
    /// the interpreter's count and refuse every page whose text is inside one.
    ///
    /// §8.10.1's step b) concatenates the form's `/Matrix` with the CTM before its content runs,
    /// and Table 93's `/Resources` is what its names resolve in — the page's dictionary where it
    /// states none, which is the direction §7.8.3's NOTE 3 gives and the reading ADR 0255 fixed.
    /// The graphics state is otherwise inherited, so the text state a `Tf` outside the form set
    /// is still in force inside it, and `Do` puts back the state it found: the same clause has it
    /// restore "the saved graphics state, as if by invoking the Q operator".
    ///
    /// Refused by name: a form whose content does not decode, and a form that draws itself
    /// (§8.10.1 states no recursion, and a walk that followed one would not end).
    pub(super) fn run_form(
        &mut self,
        name: &[u8],
        entry: &Object,
        object: &Object,
        entered: Entered,
    ) -> Result<(), String> {
        let shown = String::from_utf8_lossy(name);
        let Some(stream) = object.as_stream() else {
            return Err(format!(
                "the content draws the form /{shown}, which is not a stream; the page is refused"
            ));
        };
        let form_id = entry.as_reference();
        if let Some(id) = form_id
            && self.forms_open.contains(&id)
        {
            return Err(format!(
                "§8.10.1: the form /{shown} draws itself; the page is refused rather than walked \
                 for ever"
            ));
        }
        if self.forms_open.len() >= MAX_DEPTH {
            return Err(format!(
                "§8.10.1: forms are nested deeper than this removal walks at /{shown}; the page \
                 is refused"
            ));
        }
        let Some(data) = self.document.decoded_stream_data(stream) else {
            return Err(format!(
                "§8.10.1: the form /{shown} did not decode, so what it draws under the region \
                 cannot be read; the page is refused"
            ));
        };

        let matrix = super::stated::form_matrix(self.document, &stream.dict);
        let resources = self.resources_of(&stream.dict);
        let group = self.is_a_transparency_group(&stream.dict);
        let placed = matrix.then(self.ctm);
        // Table 93: the form is clipped to its `/BBox`.
        let bounds = super::stated::form_box(self.document, &stream.dict);
        let is_mask = matches!(entered, Entered::MaskGroup { .. });
        let saved = self.enter_frame(resources, placed, Some(entered), group);
        self.enter_bounds(bounds, placed);
        // A mask's group is reached through an `/ExtGState` table, a graphics state dictionary and
        // a soft-mask dictionary, any of which another page may share, so what the group draws is
        // copied for this page as the group itself is.
        let shared = is_mask || !form_id.is_some_and(|id| self.owns(id, "XObject"));
        let reached_from = self.reached.len();
        if let Some(id) = form_id {
            self.forms_open.push(id);
        }
        if shared {
            self.inside_shared = self.inside_shared.saturating_add(1);
        }
        let walked = self.run_stream(&data);
        if shared {
            self.inside_shared = self.inside_shared.saturating_sub(1);
        }
        // Left while the form is still the innermost open one, whose direct entries the frame
        // settles under its own key.
        let (edits, states, named, resources) = self.leave_frame(saved);
        if form_id.is_some() {
            self.forms_open.pop();
        }
        walked?;

        let says_more = self.says_more(&shown, &stream.dict, (bounds, placed))?;
        let edited = (says_more || !edits.is_empty()).then(|| apply_edits(&data, edits));
        let Some(content) = edited else {
            if let Some(id) = form_id {
                self.seen.forms.push((id, None));
            }
            // Nothing of this form falls under the region: its stream crosses the output byte
            // for byte, and so does the `Do` that draws it.
            return match form_id {
                Some(id) if self.plan.forms.contains_key(&id) => {
                    self.missed_forms.insert(id);
                    self.place_split(id, None, (entered, reached_from));
                    Ok(())
                }
                _ => Ok(()),
            };
        };
        let Some(id) = form_id else {
            return Err(format!(
                "§12.5.6.23: the form /{shown} draws marks under the region but is a direct \
                 object this removal cannot replace; the page is refused"
            ));
        };
        // A copy for this page is correct whether or not something shares the original, because
        // the original is carried into the output only where something else still reaches it.
        let private = shared;
        let edit = FormEdit {
            id,
            content,
            private,
            resources,
            states,
            forms: named.forms,
            images: named.images,
            overrides: named.overrides,
            masks: named.masks,
            placement_copy: false,
        };
        self.seen.forms.push((id, Some(Asked::of(&edit))));
        if self.plan.forms.contains_key(&id) {
            self.place_split(id, Some(edit), (entered, reached_from));
        } else {
            self.record_form_edit(edit, reached_from);
        }
        Ok(())
    }

    /// Whether a form states §11.6.6's transparency group.
    fn is_a_transparency_group(&self, form: &Dictionary) -> bool {
        let group = self.document.get_key(form, "Group");
        group.as_dict().is_some_and(|group| {
            let kind = self.document.get_key(group, "S");
            kind.as_name()
                .is_some_and(|name| name.as_bytes() == b"Transparency")
        })
    }

    /// Sets the page's per-stream state aside and starts a form's, returning what to put back.
    ///
    /// §8.10.1: a form inherits the graphics state, and its own `q`/`Q` nesting is its own — so
    /// the state carries in and the stack is set aside. Two things differ from inheritance: a
    /// transparency group starts from Table 51's initial alpha constants, blend mode and soft mask,
    /// which the table says a reader resets at the beginning of such a group's execution, and a soft mask's group is evaluated from the initial graphics state,
    /// text state included, under its own coordinate system (§11.6.5.1), which is what the
    /// interpreter runs it under. A tiling pattern's cell is a third: it starts from the state its
    /// parent content stream began with rather than the one its pattern is painted in (§8.7.3.1). It is entered by no operator of
    /// its own, and `entered` is `None`.
    pub(super) fn enter_frame(
        &mut self,
        resources: InForce,
        ctm: Transform,
        entered: Option<Entered>,
        group: bool,
    ) -> Frame {
        let saved = Frame {
            edits: std::mem::take(&mut self.edits),
            positions: std::mem::take(&mut self.positions),
            resources: InForce {
                names: std::mem::replace(&mut self.resources, resources.names),
                held: std::mem::replace(&mut self.resources_held, resources.held),
            },
            path: self.path.take(),
            state: self.state(),
            saved: std::mem::take(&mut self.saved),
            current_state: self.current_state.clone(),
            added_states: std::mem::take(&mut self.added_states),
            added_forms: std::mem::take(&mut self.added_forms),
            added_images: std::mem::take(&mut self.added_images),
            added_overrides: std::mem::take(&mut self.added_overrides),
            added_masks: std::mem::take(&mut self.added_masks),
            drawn_outside: std::mem::take(&mut self.drawn_outside),
            stream_base: std::mem::replace(&mut self.stream_base, ctm),
            stream_graphics: self.stream_graphics.clone(),
            scope: self.scope,
        };
        self.ctm = ctm;
        self.text_object = None;
        self.scopes_entered = self.scopes_entered.saturating_add(1);
        self.scope = self.scopes_entered;
        if group {
            self.graphics.stroking_alpha = 1.0;
            self.graphics.fill_alpha = 1.0;
            self.graphics.blend = None;
            self.graphics.soft_masked = false;
        }
        if matches!(entered, Some(Entered::MaskGroup { .. })) {
            self.graphics = GraphicsState::default();
            self.set_text_state(TextState::default());
        }
        if entered.is_none() {
            self.graphics = self.stream_graphics.clone();
        }
        self.stream_graphics = self.graphics.clone();
        saved
    }

    /// Puts the enclosing stream's state back, returning the form's edits, the graphics states
    /// its edits name and the resources its names were resolved in.
    pub(super) fn leave_frame(&mut self, saved: Frame) -> (Edits, AddedStates, Named, Dictionary) {
        self.settle_shadings();
        self.drawn_outside = saved.drawn_outside;
        let edits = std::mem::replace(&mut self.edits, saved.edits);
        self.positions = saved.positions;
        let states = std::mem::replace(&mut self.added_states, saved.added_states);
        let named = Named {
            forms: std::mem::replace(&mut self.added_forms, saved.added_forms),
            images: std::mem::replace(&mut self.added_images, saved.added_images),
            overrides: std::mem::replace(&mut self.added_overrides, saved.added_overrides),
            masks: std::mem::replace(&mut self.added_masks, saved.added_masks),
        };
        self.stream_base = saved.stream_base;
        self.stream_graphics = saved.stream_graphics;
        self.scope = saved.scope;
        let resources = std::mem::replace(&mut self.resources, saved.resources.names);
        self.resources_held = saved.resources.held;
        self.path = saved.path;
        self.saved = saved.saved;
        self.current_state = saved.current_state;
        self.restore(saved.state);
        self.answer_deferred();
        (edits, states, named, resources)
    }

    /// Records one form's edited content in the form's own place, the walk's sequences from
    /// `reached_from` on being the ones this placement reached.
    ///
    /// A form drawn twice on the page is one stream, so this place can hold it only one way: two
    /// placements asking for the same edit are one edit. Two asking for different ones are what
    /// one walk of a page notes and the next splits ([`super::forms`], ADR 1363), so here the
    /// disagreement is left for [`super::forms::split`] to find.
    ///
    /// A form the page does not own is written as a copy for the page (ADR 1196), and the
    /// sequences the placement reached are then in the copy's stream rather than the form's,
    /// which every other placement still draws: they are recorded as the copy's, so that the
    /// structure tree and the copy's own parent-tree entry find them there (ADR 3849).
    pub(super) fn record_form_edit(&mut self, edit: FormEdit, reached_from: usize) {
        let (id, private) = (edit.id, edit.private);
        let known = self
            .form_edits
            .iter()
            .any(|earlier| earlier.id == id && !earlier.placement_copy);
        if !known {
            self.form_edits.push(edit);
        }
        if private
            && let Some(index) = self
                .form_edits
                .iter()
                .position(|earlier| earlier.id == id && !earlier.placement_copy)
        {
            for reached in self.reached.iter_mut().skip(reached_from) {
                if reached.stream == Some(id) && reached.copy.is_none() {
                    reached.copy = Some(index);
                }
            }
        }
    }

    /// The resources a form's or a cell's stream resolves its names in: the ones its dictionary
    /// states, or the page's where it states none (§7.8.3, ADR 0255).
    pub(super) fn resources_of(&self, dict: &Dictionary) -> InForce {
        stated_resources(self.document, dict, self.counts)
            .unwrap_or_else(|| page_resources(self.document, self.page, self.counts))
    }

    /// The graphics state now in force, as one value: what a `q` saves and `Do` puts back.
    pub(super) fn state(&self) -> Saved {
        Saved {
            ctm: self.ctm,
            graphics: self.graphics.clone(),
            text: self.text_state(),
            text_object: self.text_object,
        }
    }

    /// Puts a saved graphics state in force.
    pub(super) fn restore(&mut self, saved: Saved) {
        self.ctm = saved.ctm;
        self.graphics = saved.graphics;
        self.set_text_state(saved.text);
        self.text_object = saved.text_object;
    }

    /// The text state the walk tracks, as one value, for a stream that starts from its own.
    fn text_state(&self) -> TextState {
        TextState {
            linear: self.text_linear,
            size: self.font_size,
            horizontal: self.horizontal,
            char_spacing: self.char_spacing,
            word_spacing: self.word_spacing,
            codes: self.codes.clone(),
            font: self.font,
            mode: self.text_mode,
        }
    }

    /// Puts a text state back.
    fn set_text_state(&mut self, state: TextState) {
        self.text_linear = state.linear;
        self.font_size = state.size;
        self.horizontal = state.horizontal;
        self.char_spacing = state.char_spacing;
        self.word_spacing = state.word_spacing;
        self.codes = state.codes;
        self.font = state.font;
        self.text_mode = state.mode;
    }
}
