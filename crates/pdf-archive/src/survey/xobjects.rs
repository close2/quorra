//! Nested content: a `Do` operator, a form, an image, an inline image, and the one place a nested stream is opened.

use crate::finding::Where;
use pdf_model::content::ledger::Route as Via;
use pdf_model::content::reader::ContentReader;
use pdf_model::content::reader::LOOKAHEAD;
use pdf_model::content::reader::NestedContent;
use pdf_model::content::reader::WINDOW;
use pdf_syntax::Dictionary;
use pdf_syntax::Object;
use pdf_syntax::ObjectId;
use pdf_syntax::Stream;

use super::{
    Context, Leading, MAX_FORM_DEPTH, MAX_OBSERVATIONS, MAX_STREAMS, Reached, Route, State, Walk,
    jpeg2000_device_family,
};

impl Walk<'_> {
    /// Follows `Do` into a form or image `XObject`.
    pub(super) fn invoke(&mut self, name: &[u8], state: &State, context: &Context<'_>) {
        let Some(entry) = self.look_up("XObject", name, context, context.what) else {
            return;
        };
        let id = entry.as_reference();
        let Object::Stream(stream) = self.document.resolve(&entry) else {
            return;
        };
        let subtype = self.document.get_key(&stream.dict, "Subtype");
        let subtype = subtype.as_name().map(|name| name.as_bytes().to_vec());
        match subtype.as_deref() {
            Some(b"Form") => {
                // The page's own table is the one searched when the invoking stream is the page's
                // content or states no `/Resources` (§7.8.3), which is when the walk's resources
                // are the page's.
                let page_table = context.record.is_some_and(|record| {
                    self.survey.streams.get(record).is_some_and(|invoking| {
                        invoking.what == "the page content" || !invoking.own_resources
                    })
                });
                self.form(
                    &stream,
                    id,
                    context.page,
                    context.depth,
                    state,
                    Via::Form,
                    page_table,
                );
            }
            Some(b"Image") => self.image(&stream, id, context),
            _ => {}
        }
    }

    /// One form `XObject`: its transparency group, and then its content.
    ///
    /// ISO 32000-2 §11.6.6 makes an isolated group's own `CS` the blending colour space for
    /// what it contains; a non-isolated group, or one that states no `CS`, inherits the space of
    /// the page or group it is painted into. A soft mask's group is painted into neither: §11.5.3
    /// composites it with a backdrop Table 142's `BC` states in the components of its `CS`, and
    /// allows the group to be isolated or not, so its `CS` is the blending space of what it
    /// contains either way (`doc/adr/4188`).
    ///
    /// A form stating no `/Resources` is read against the page's dictionary — §7.8.3's NOTE 3
    /// since Errata Collection 3 names "the resource dictionary of the page on which they are
    /// used", and Table 93's `/Resources` cell says the same of a PDF 1.1 file in its own words
    /// — and not against the stream that invoked it, whatever route that was. The two are one
    /// dictionary until a form is nested inside a form with `/Resources` of its own, and there
    /// `pdf_model`'s interpreter reads the page's too (ADR 1059).
    #[expect(
        clippy::too_many_arguments,
        reason = "the walk's whole context travels together, as it does into `nested`, and naming \
                  a struct for the four call sites would hide which argument a caller changed"
    )]
    pub(super) fn form(
        &mut self,
        stream: &Stream,
        id: Option<ObjectId>,
        page: usize,
        depth: u32,
        state: &State,
        route: Via,
        through_page_table: bool,
    ) {
        let mut state = state.clone();
        let own = self.document.get_key(&stream.dict, "Resources");
        let stated_resources = own.as_dict().is_some();
        let resources = own
            .as_dict()
            .cloned()
            .unwrap_or_else(|| (*self.page_resources).clone());
        let group = self.document.get_key(&stream.dict, "Group");
        if let Some(group) = group.as_dict()
            && self.is_transparency_group(group)
        {
            self.survey.transparent.insert(page);
            let place = id.map_or_else(|| Where::page(page), Where::object);
            let stated = self.record_group_space(group, &resources, page, place, stated_resources);
            let isolated = self.document.get_key(group, "I") == Object::Boolean(true);
            if (isolated || route == Via::SoftMask) && stated.kind.is_some() {
                state.blending = stated;
            }
        }
        self.nested(
            stream,
            id,
            &resources,
            page,
            depth,
            &state,
            "a form XObject",
            stated_resources,
            route,
            through_page_table,
        );
    }

    /// Opens one nested content stream and runs it against the resources given.
    #[expect(
        clippy::too_many_arguments,
        reason = "the walk's whole context travels together, and naming a struct for one call \
                  site would hide which of the seven a caller changed"
    )]
    pub(super) fn nested(
        &mut self,
        stream: &Stream,
        id: Option<ObjectId>,
        resources: &Dictionary,
        page: usize,
        depth: u32,
        state: &State,
        description: &'static str,
        own_resources: bool,
        route: Via,
        through_page_table: bool,
    ) {
        if depth >= MAX_FORM_DEPTH || self.opened >= MAX_STREAMS {
            self.survey.stopped_short = true;
            return;
        }
        // A stream reached twice on one page in the same spaces draws the same marks twice, and
        // following it once is what stops a `/Resources` cycle from becoming an unbounded walk;
        // one begun in other spaces is judged again (`Walk::visited`, ADR 4111).
        let key = |id| {
            (
                page,
                id,
                state.within,
                (state.spaces.stroke, state.spaces.fill),
            )
        };
        // A form `XObject` reached by `Do` inherits the leading in force there (§8.10.1); every
        // other stream starts from one the walk does not state (`doc/adr/3893`).
        let leading = state.leading.stated().filter(|_| route == Via::Form);
        if let Some(id) = id {
            if let Some(&earlier) = self.visited.get(&key(id)) {
                // The second route to the stream is not followed again, but it is remembered:
                // a stream also reached some other way has another name for it to be changed at,
                // and one invoked again under another leading starts from neither.
                let Some(at) = earlier else {
                    return;
                };
                self.note_reached(at, state);
                let mut other_leading = false;
                if let Some(record) = self.survey.streams.get_mut(at) {
                    if !through_page_table {
                        record.through_page_table = false;
                    }
                    other_leading = record.leading != leading;
                }
                if other_leading {
                    self.clear_leading(at);
                }
                return;
            }
            self.visited.insert(key(id), None);
        }
        let Ok(content) = NestedContent::of(self.document, stream, description.to_owned()) else {
            return;
        };
        self.opened = self.opened.saturating_add(1);
        let place = id.map_or_else(|| Where::page(page), Where::object);
        let origin = self.open_record(
            page,
            id,
            place,
            description,
            own_resources,
            through_page_table,
        );
        if let Some(id) = id {
            self.visited.insert(key(id), origin.record);
        }
        if let Some(record) = origin.record.and_then(|at| self.survey.streams.get_mut(at)) {
            record.leading = leading;
        }
        // After the record states its leading, which `note_reached` may clear.
        if let Some(at) = origin.record {
            self.note_reached(at, state);
        }
        let inheriting;
        let starts_with = leading.map_or(Leading::Unstated, Leading::Stated);
        let state = if state.leading == starts_with {
            state
        } else {
            inheriting = State {
                leading: starts_with,
                ..state.clone()
            };
            &inheriting
        };
        // A run like `12pt` is read whole, as the keyword ISO 32000-2 §7.2.3 makes it: section
        // 6.2.2 asks which operators the stream uses, not what a renderer salvages (ADR 2619).
        // A stream whose decode stopped short is lexed by those who ask as they decode it, which
        // need not be where this window stopped (ADR 6221).
        let kept = id.filter(|_| content.stated_damage().is_none());
        let mut reader = content
            .reader()
            .with_runs_as_written()
            .keeping_lexing_as(kept);
        if let Some(ledger) = &mut self.ledger {
            // The interpreter's frame for a soft mask's group names no object — it holds the
            // group resolved rather than the reference — and the ledger is compared frame for
            // frame, so the survey's says the same (`doc/adr/2263`).
            let frame = if route == Via::SoftMask { None } else { id };
            ledger.enter(route, frame);
        }
        self.walking.push((origin.record, state.leading));
        self.run(
            &mut reader,
            resources,
            page,
            depth.saturating_add(1),
            state,
            origin,
        );
        self.walking.pop();
        self.survey.keep_lexing(&mut reader, self.document);
        // As for a page's content (ADR 3477).
        let site = pdf_syntax::Site::Content(id);
        for class in reader.lexical_repairs() {
            self.document.record_repair(class, site);
        }
        if let Some(ledger) = &mut self.ledger {
            ledger.leave();
        }
    }

    /// Records that the stream being walked reached the one at `record`, invoked in `state`.
    ///
    /// A stream reached in the walking stream's own starting leading while that stream's record
    /// already holds none — a revisit of the walking stream cleared it while its walk stood —
    /// begins in no leading the walk states either, and is cleared here, so that a cleared
    /// record's every such stream is cleared and [`Self::clear_leading`] may stop at one.
    fn note_reached(&mut self, record: usize, state: &State) {
        let Some(&(Some(parent), leading)) = self.walking.last() else {
            return;
        };
        let in_its_start = state.leading == leading;
        self.reached.entry(parent).or_default().insert(Reached {
            record,
            leading: in_its_start,
        });
        let parent_cleared = self
            .survey
            .streams
            .get(parent)
            .is_some_and(|walking| walking.leading.is_none());
        if in_its_start && parent_cleared {
            self.clear_leading(record);
        }
    }

    /// Clears the leading the stream at `record` records, and every stream reached from it in
    /// its starting leading, once a second invocation of `record` began it in another. ISO
    /// 32000-2 §8.10.1 has each such stream draw under the leading at the invocation, and the
    /// walk did not follow the second one. A second invocation in other colour spaces is walked
    /// again instead ([`Walk::visited`]), and reaches each stream under the spaces it hands on.
    ///
    /// A record already clear is not walked from: every stream it reached in its start was
    /// cleared with it, or by [`Self::note_reached`] since. So each record is cleared once, and
    /// the work of every revisit together is bounded by the records and what they reached,
    /// not by how often a page invokes them (2474-G03).
    fn clear_leading(&mut self, record: usize) {
        let mut pending = vec![record];
        while let Some(at) = pending.pop() {
            let Some(opened) = self.survey.streams.get_mut(at) else {
                continue;
            };
            if opened.leading.take().is_none() {
                continue;
            }
            let Some(reached) = self.reached.get(&at) else {
                continue;
            };
            pending.extend(
                reached
                    .iter()
                    .filter(|child| child.leading)
                    .map(|child| child.record),
            );
        }
    }

    fn image(&mut self, stream: &Stream, id: Option<ObjectId>, context: &Context<'_>) {
        let place = id.map_or_else(|| Where::page(context.page), Where::object);
        if matches!(
            self.document.get_key(&stream.dict, "SMask"),
            Object::Stream(_)
        ) || self
            .document
            .get_key(&stream.dict, "SMaskInData")
            .as_integer()
            .is_some_and(|value| value > 0)
        {
            self.survey.transparent.insert(context.page);
        }
        self.image_space(&stream.dict, &place, context, "an image XObject");
        if stream.dict.get("ColorSpace").is_none()
            && let Some(family) = jpeg2000_device_family(self.document, stream)
        {
            self.push_colour(
                (family, Route::Direct),
                place,
                context,
                "a JPEG 2000 image's own data",
                None,
            );
        }
    }

    /// One image dictionary's `/ColorSpace`, recorded where it names a device space.
    ///
    /// §8.6.5.6's remapping reaches an image's colour space through the resource dictionary the
    /// image was *drawn* from, which is the one in force here rather than any the image carries.
    fn image_space(
        &mut self,
        dict: &Dictionary,
        place: &Where,
        context: &Context<'_>,
        what: &'static str,
    ) {
        let Some(stated) = dict.get("ColorSpace") else {
            return;
        };
        let stated = self.document.resolve(stated);
        self.record_space(&stated, place, context, what, None, None);
    }

    /// ISO 32000-2 §8.9.7's inline image: its colour space, and then the bytes stepped over.
    pub(super) fn inline_image(
        &mut self,
        reader: &mut ContentReader<'_, true>,
        context: &Context<'_>,
    ) {
        let bound = LOOKAHEAD.min(self.document.limits().max_stream_len);
        let mut want = WINDOW;
        loop {
            let settled = {
                let (ahead, complete) = reader.lookahead(want);
                let scanned = pdf_model::inline_image::scan(
                    self.document,
                    ahead,
                    0,
                    context.resources,
                    complete,
                );
                if complete || scanned.image.is_ok() || want >= bound {
                    // Settled by the bound alone: the interpreter reads no further either, and
                    // logs it (ADR 3629).
                    let past_the_bound = !complete && scanned.image.is_err();
                    Some((
                        scanned.resume,
                        scanned.image.ok(),
                        scanned.repairs,
                        past_the_bound,
                    ))
                } else {
                    None
                }
            };
            if let Some((resume, image, repairs, past_the_bound)) = settled {
                // What reading the image needed goes with the stream's own repairs, to the page's
                // or form's content site (ADR 3541).
                for class in repairs {
                    reader.note_repair(class);
                }
                if past_the_bound {
                    reader.note_repair(&pdf_model::repair::CONTENT_PAST_A_BOUND);
                }
                reader.skip(resume);
                if let Some(image) = image {
                    let place = Where::page(context.page);
                    self.image_space(&image.dict, &place, context, "an inline image");
                    if self.survey.inline_images.len() < MAX_OBSERVATIONS {
                        self.survey
                            .inline_images
                            .push((context.page, image.dict.clone()));
                    }
                }
                return;
            }
            want = want.saturating_mul(2).min(bound);
        }
    }
}
