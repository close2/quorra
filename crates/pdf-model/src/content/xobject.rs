//! `Do`: form `XObject`s (§8.10) and the entries their dictionaries share.
//!
//! An image `XObject` is dispatched from here and drawn by [`super::image`]; a form with a
//! `/Group` is handed to [`super::transparency`].

use pdf_render::Transform;
use pdf_syntax::{Dictionary, Document, Object};

use super::report::{ContentStream, ObjectItem, ObjectSpan, Presence, Unsupported};
use super::run::name_at;
use super::transparency::GroupBody;
use super::{GraphicsState, Interpreter};
use crate::narrowing::{finite, saturated};

impl Interpreter<'_> {
    /// Draws an `XObject`: a form is interpreted inline, an image is reported.
    ///
    /// §8.8.1's Table 86 states what `Do`'s operand finds:
    ///
    /// > Paint the specified XObject . The operand name shall appear as a key in the XObject
    /// > subdictionary of the current resource dictionary (see 7.8.3, "Resource
    /// > dictionaries"). The associated value shall be a stream whose Type entry, if present,
    /// > is XObject .
    ///
    /// **A name that finds no stream is reported**, against trap 5's shape: a missing *font* says "no /Font resource
    /// named /F1" and `sh` says "/Sh0 is not in /Shading", and a silent undefined `XObject` would
    /// be the one resource category out of the three whose absence looks exactly like a page the
    /// producer meant to leave sparse (ADR 0255). §7.8.3 makes the file
    /// wrong rather than this reader — "\[a] content stream's named resources shall be defined
    /// by a resource dictionary, which shall enumerate the named resources needed by the
    /// operators in the content stream" — and this tree's rule for a malformed file is to draw
    /// what can be drawn and say what could not.
    ///
    /// A stream whose `/Type` is present and is not `XObject` is drawn all the same, by its
    /// `/Subtype`, which is what Table 86 has the operator depend on; and the entry is logged and
    /// said as `XOBJECT_TYPE_WRONG`.
    pub(super) fn draw_xobject(
        &mut self,
        operands: &[Object],
        resources: &Dictionary,
        state: &GraphicsState,
    ) {
        let Some(name) = name_at(operands, 0) else {
            // Table 86's operand column is `name`, so a `Do` with anything else — or with
            // nothing — is not a `Do` at all. Reported by operator rather than by resource,
            // because there is no name to say was undefined.
            self.note(Unsupported::Operator {
                operator: super::report::DO_WITHOUT_A_NAME.to_owned(),
            });
            return;
        };
        // Looked up unresolved and resolved here, rather than through [`Interpreter::resource`],
        // because §14.7.5.2's identifier is only unique within one content stream and Table 357's
        // `/Stm` names that stream by *reference*: resolving first throws away the one thing that
        // tells a form's `/MCID 0` from the page's. The lookup is still one.
        let Some(entry) = self.resource_entry(resources, "XObject", &name) else {
            self.note_missing_resource("XObject", &name, "is not in /XObject");
            return;
        };
        // The object and not its name: a structure element's `/Obj` or `/Stm`, or another resource
        // name, may reach the same one through another reference (§7.3.10).
        let named = entry
            .as_reference()
            .map(|named| self.document.place_of(named).0);
        let object = self.document.resolve(&entry);
        let Some(stream) = object.as_stream().cloned() else {
            self.note_missing_resource("XObject", &name, "is not a stream");
            return;
        };

        self.note_picture_placed(named, &stream.dict, state);

        // §8.11.3.3: a form or image XObject may carry an `/OC` entry naming a group or a
        // membership dictionary, and its visibility is that of the group "along with the
        // current visibility state in the context in which the XObject is invoked" — which
        // is what `is_hidden` already carries. §8.11.3.1 permits skipping such an object
        // entirely, because a form's state changes do not outlive it, and skipping is what
        // keeps an undrawable image inside a hidden layer from being reported as a gap.
        // Read unresolved: a group is identified by *which object* it is (§8.11.2.2).
        let group = stream.dict.get("OC").cloned();
        if let Some(oc) = &group
            && !self.shows_optional_content(oc)
        {
            self.note_met_object(named, Presence::HiddenByOptionalContent);
            if self.entered_hidden(&name, named, &stream, (group.as_ref(), resources), state) {
                return;
            }
            self.walk_skipped_form(named, &stream);
            // §8.9.5.4 step a), as Errata Collection 3 amends it: "[i]f the base image contains
            // an OC entry that specifies that the content is not visible, then nothing shall be
            // shown." Terminal — the `/Alternates` are **not** examined, because steps c) and d)
            // begin at "Otherwise" and are reached only by an image that states no `/OC` at all.
            // Step b) is the fall-through below, since drawing the base image is what it asks
            // for. `Interpreter::alternate_image` carries the whole amended algorithm.
            return;
        }
        if self.is_hidden() {
            self.note_met_object(named, Presence::HiddenByOptionalContent);
            if self.entered_hidden(&name, named, &stream, (group.as_ref(), resources), state) {
                return;
            }
            self.walk_skipped_form(named, &stream);
            return;
        }

        // What a *report* and an image's diagnostic label want is text; §7.3.5 binds the lookups
        // above, which take the name's own bytes.
        let label = String::from_utf8_lossy(name.as_bytes()).into_owned();

        // ISO 32000-2 §14.7.5.3: an `XObject` can be a structure element's content outright,
        //
        // > When a structure element's content consists of an entire PDF object, such as an
        // > XObject directly or indirectly referenced by a page description or an annotation, the
        // > object shall be identified in the structure element's K entry by an object reference
        // > dictionary
        //
        // and §14.7.5.4 gives it the way back, its own `/StructParent`. Such an object carries no
        // `/MCID`, so what it draws is recorded here as the element's — without it, §14.8.2.2.2
        // would call its text an artifact by absence. Hidden content is not recorded: it was
        // returned from above.
        self.note_met_object(named, Presence::Shown);
        let stated = self.document.get_key(&stream.dict, "Type");
        if !stated.is_null()
            && stated
                .as_name()
                .is_none_or(|name| name.as_bytes() != b"XObject")
        {
            self.say_repair(&crate::repair::XOBJECT_TYPE_WRONG);
        }
        let claimed = self
            .tagged
            .as_ref()
            .is_some_and(|tree| tree.claims_object(self.document, &stream.dict));
        if !claimed {
            self.draw_shown_xobject(&label, named, &stream, group.as_ref(), resources, state);
            return;
        }
        let before = self.text.len();
        self.open_object_item();
        self.draw_shown_xobject(&label, named, &stream, group.as_ref(), resources, state);
        let closed = self.close_object_item();
        self.object_items.push(ObjectSpan {
            object: named,
            range: before..self.text.len(),
            item: ObjectItem::XObject {
                drawn: closed.and_then(|closed| closed.drawn),
                enclosed_a_refusal: closed.is_some_and(|closed| closed.enclosed_a_refusal),
            },
        });
    }

    /// Enters a form `XObject` §8.11 hides with nothing drawn, where the host asks for that
    /// ([`crate::view::ViewState::enter_hidden_forms`], ADR 9423); whether it did.
    ///
    /// The form runs as a hidden section's content does (§8.11.3.2): every code it shows is placed
    /// in the text layer as hidden, and no mark is made. An image is never entered, since it holds
    /// no code.
    fn entered_hidden(
        &mut self,
        name: &pdf_syntax::Name,
        named: Option<pdf_syntax::ObjectId>,
        stream: &std::sync::Arc<pdf_syntax::Stream>,
        (group, resources): (Option<&Object>, &Dictionary),
        state: &GraphicsState,
    ) -> bool {
        if !(self.view.hidden_forms_entered() && self.is_form(stream)) {
            return false;
        }
        let label = String::from_utf8_lossy(name.as_bytes()).into_owned();
        self.hidden = self.hidden.saturating_add(1);
        self.draw_shown_xobject(&label, named, stream, group, resources, state);
        self.hidden = self.hidden.saturating_sub(1);
        true
    }

    /// Records that this page met `object`, shown or hidden by §8.11 as a whole, for
    /// [`super::Interpretation::hidden_objects`].
    ///
    /// Only on a page whose document claims §14.8's rules, as [`super::Interpretation::objects`]
    /// is: the record exists for the structure tree, and an untagged page pays nothing for it.
    pub(super) fn note_met_object(
        &mut self,
        object: Option<pdf_syntax::ObjectId>,
        presence: Presence,
    ) {
        if self.tagged.is_some()
            && let Some(object) = object
        {
            self.meet_object(object, presence);
        }
    }

    /// Adds one meeting with `object` to what the page met: shown once is shown.
    pub(super) fn meet_object(&mut self, object: pdf_syntax::ObjectId, presence: Presence) {
        self.met_objects.meet(object, presence);
    }

    /// Draws a form or image `XObject` that [`Self::draw_xobject`] found, and found visible — or a
    /// hidden form [`Self::entered_hidden`] enters.
    fn draw_shown_xobject(
        &mut self,
        label: &str,
        named: Option<pdf_syntax::ObjectId>,
        stream: &std::sync::Arc<pdf_syntax::Stream>,
        group: Option<&Object>,
        resources: &Dictionary,
        state: &GraphicsState,
    ) {
        let subtype = self.document.get_key(&stream.dict, "Subtype");
        let subtype = subtype
            .as_name()
            .map_or_default(|name| name.as_bytes().to_vec());

        if subtype == b"Image" {
            // §8.9.5.4 steps c), d) and e): a base image stating no `/OC` may be replaced by the
            // `/DefaultForPrinting` alternate when the output is a printing, or by the first of
            // its `/Alternates` whose own `/OC` says it is visible; where neither identifies one,
            // "the base image shall be rendered".
            let alternate = match group {
                Some(_) => None,
                None => self.alternate_image(&stream.dict, label),
            };
            // not a repair: the image this reader chose to draw, not a value the file states.
            let drawn = alternate.as_ref().unwrap_or(stream);
            // Table 87's `/Measure` is the named image's, and an alternate is another rendition of
            // that image (§8.9.5.4), so the base image's entry is the one read. Its bounds are
            // the unit square §8.9.4 draws it into, and the CTM here is where that landed — the
            // region Table 269's `/LPTS` describes (ADR 3030).
            self.note_measured(&stream.dict, state.transform, [0.0, 0.0, 1.0, 1.0]);
            // An `XObject` is an object the resource dictionary hands out, so the same `Do`
            // twice is the same allocation twice and its address is the name of the image.
            self.draw_image(
                crate::image::NamedStream::allocation(drawn),
                (label, None),
                resources,
                state,
            );
            return;
        }
        if subtype != b"Form" {
            self.note(Unsupported::Operator {
                operator: format!("{}{label}", super::report::DO_ON),
            });
            return;
        }

        // §8.10.4: "[t]he presence of the Ref entry shall distinguish reference XObjects from
        // other types of form XObjects", and what such a form draws depends on whether the target
        // document is here. §8.10.4.1 writes a `shall` to each of the two cases, and this reader
        // is in one or the other according to what a host supplied — never according to the file.
        // `imported_page` is where the supply is asked, once, and the proxy below is the answer
        // for every reference whose page it cannot produce (`crate::reference`, ADR 1101).
        if let Some((supplied, index)) = self.imported_page(&stream.dict, label) {
            self.draw_imported_page(&stream.dict, label, state, supplied, index);
            return;
        }

        // §8.10.1 makes a form "a self-contained description of any sequence of graphics
        // objects", which is §7.8.2's content stream under another name — so a form that
        // decoded only part-way is drawn to where its damage is and reported for the rest.
        // See [`Interpreter::content_stream`].
        let Some(data) = self.content_stream(stream, &format!("a form XObject /{label} (§8.10)"))
        else {
            self.note(Unsupported::Operator {
                operator: format!("{}form /{label}", super::report::UNDECODABLE),
            });
            return;
        };

        // A form carries its own matrix and its own resources, or inherits the page's.
        let mut inner = state.clone();
        if let Some(matrix) = self.matrix(&stream.dict) {
            inner.transform = matrix.then(inner.transform);
        }

        // §8.10.1 lists what `Do` performs on a form XObject, and step c) is "Clips
        // according to the form dictionary's BBox entry"; Table 93 says of `/BBox` that
        //
        // > These boundaries shall be used to clip the form XObject and to determine its
        // > size for caching.
        //
        // Required of every form, not only of an annotation's appearance — which is the one
        // place this tree had it. §11.6.6 needs it too: a group's shape is the union of its
        // elements "clipped by the group XObject's bounding box".
        //
        // A form with no `/BBox` is malformed, since Table 93 makes it required. It is drawn
        // unclipped rather than refused: there is no box to honour, and the alternative
        // reading — clip to nothing — would delete content the producer plainly meant to
        // draw.
        if let Some(bbox) = self.rectangle(&stream.dict, "BBox") {
            // Table 95's `/Measure` applies "to the form", whose rectangular bounds Table 269
            // maps its unit square to: the `/BBox`, where the form's matrix and the CTM put it.
            self.note_measured(&stream.dict, inner.transform, bbox);
            let Some(clip) = self.rect_clip(bbox, inner.transform, inner.clip) else {
                self.note(Unsupported::LimitReached { limit: "max_clips" });
                return;
            };
            inner.clip = Some(clip);
        }

        // A form that omits `/Resources` is looked up in the **page's** dictionary, and every
        // sentence on the subject names that dictionary and no other. §7.8.3's NOTE 3, which
        // Errata Collection 3 Issue #128 put where the struck fourth bullet was, and which
        // `annotations.rs` quotes in full one construct over: resources referenced from such a
        // stream "can be inherited from the resource dictionary of the page on which they are
        // used". Table 93's `/Resources` cell says the same as a `shall` for the files that
        // omit the entry — "In a PDF whose version is 1.1 and earlier, all named resources used
        // in the form XObject shall be included in the resource dictionary of each page object
        // on which the form XObject appears" — so the *direction* of the fallback is stated
        // twice even though the fallback itself is now a choice about pre-2.0 and malformed
        // files rather than a `shall` (ADR 0255).
        //
        // The stream that *invoked* the form is the page's dictionary only until a form is
        // nested inside a form with `/Resources` of its own, and that is where the two readings
        // part: the inner form's names are the page's to define, and a name only the outer form
        // defines is one nothing defines. ADR 1059, and `tests/missing_resources.rs` holds the
        // fixture the corpus cannot (trap 8).
        //
        // **The fallback is on the entry's absence and not on a name's**: a form that states a
        // `/Resources` has stated which names it uses, so a name that dictionary omits is reported
        // by `draw_xobject` above rather than looked up a second time here. That is the same choice
        // `font` makes for `Tf` (ADR 0115), which matters because a page's `/Fm0` and a form's
        // `/Fm0` are two objects as often as they are one, and reaching past the dictionary that
        // names them is how a reader draws the wrong one and says nothing (ADR 0255).
        //
        // A `/Resources` that Table 93 does not allow, a dictionary, is a repair the page logs: a
        // stream is read as its dictionary, anything else as the entry's absence.
        let stated = self.document.get_key(&stream.dict, "Resources");
        if !matches!(stated, Object::Null | Object::Dictionary(_)) {
            self.record_repair(&crate::repair::FORM_RESOURCES_NOT_A_DICTIONARY);
        }
        let form_resources = stated
            .as_dict()
            .cloned()
            .unwrap_or_else(|| self.page_resources.as_ref().clone());
        // Read before the stream below becomes the form's, so that a `/Group` stating no subtype
        // is logged where `/Resources` is: at the content that invoked the form.
        let group = self.transparency_group(&stream.dict);

        // Two forms are not read, and each is decided once from the form's bytes so that the answer
        // holds in whatever state the form is invoked (`super::markless`). §8.10.1's step c) clips
        // the form to its box and §8.5.4 makes every clip an intersection, so where the clip just
        // made admits nothing, a form that leaves nothing but marks leaves nothing (ADR 4076). And
        // steps a) and e) save and restore the graphics state around the content, so a form whose
        // content only sets state leaves nothing anywhere (ADR 4075) — a group is read even so,
        // because §11.6.6 composites it whatever it holds. This is what reads a fan-out of `Do`s
        // in time linear in its forms rather than in its paths through them (review 2307, S04).
        // One that leaves besides only reports the file earns at every invocation is read once a
        // page, to say them, and is then left unread like the rest (ADR 4103); one whose reading
        // reaches `MAX_FORM_DEPTH`, a cycle of such forms among them, is read once for each depth
        // and each set of the forms it reaches that are on the chain above it (ADR 4167). So is a
        // culled form whose reading reaches the bound, since the refusal there is a report and not
        // a mark (ADR 4204).
        let culled = self.is_clipped_away(&inner);
        let culled_reading = if culled {
            self.culled_reading(stream, named, &inner)
        } else {
            None
        };
        let reading = match (culled_reading, &group) {
            (Some(reading), _) => reading,
            (None, None) => self.form_reading(stream, named, &inner),
            (None, Some(_)) => super::markless::Reading::Read,
        };
        if reading == super::markless::Reading::Unread {
            return;
        }
        let notes_before = self.notes_raised;
        let shows_before = self.text_operations;

        // §8.7.2: a pattern's matrix maps pattern space to "the default coordinate system of
        // the pattern's parent content stream", and the clause says what that means here:
        //
        // > Similarly, if a pattern is used within a form XObject (see 8.10, "Form XObjects"
        // > ), the pattern matrix maps pattern space to the form's default user space (that
        // > is, the form coordinate space at the time the form is painted with the Do
        // > operator).
        //
        // Which is `inner.transform`: §8.10.1's step b) concatenates the form's `/Matrix`
        // with the CTM before its content stream runs, so the form's default user space is
        // the space that content starts in. Restored afterwards, because the *page's*
        // default space is what a pattern used on the page maps to and the two are different
        // spaces with the same name.
        let outer_base = std::mem::replace(&mut self.base, inner.transform);
        // §14.7.5.2 permits this stream to carry marked-content sequences of its own, numbered
        // from zero like the page's, and §14.7.5.4 gives it its own parent tree entry to match:
        // "[t]he tree shall contain an entry … for each content stream containing at least one
        // marked-content sequence that is a content item". So for as long as it runs, a sequence
        // that closes belongs to *this* stream. A form written as a direct object cannot be named
        // by Table 357's `/Stm`, which requires an indirect reference, and says so.
        let outer_stream = std::mem::replace(
            &mut self.stream,
            named.map_or(ContentStream::Unnameable, ContentStream::Object),
        );
        // §14.7.5.4's own route back, per stream: this form's `/StructParents` names an array of
        // its own, and reading the page's with a form's identifier is how §14.9's `/Alt` arrives
        // from somebody else's element. A form stating no `/StructParents` has no array at all,
        // and its identifiers name no element (§14.7.5.2's first method; ADR 8669).
        let outer_structure = self.enter_stream_structure(named, &stream.dict);
        self.enter_ledger_frame(super::ledger::Route::Form, named);
        match group {
            None => self.run(&data, &form_resources, &inner),
            Some(group) => {
                self.run_transparency_group(&group, &data, &form_resources, &inner, state);
            }
        }
        self.leave_ledger_frame();
        self.leave_stream_structure(outer_structure);
        self.stream = outer_stream;
        self.base = outer_base;
        if let super::markless::Reading::ReadOnce(key) = reading {
            let left = super::markless::Said {
                notes: self.notes_raised.saturating_sub(notes_before),
                shows: self.text_operations.saturating_sub(shows_before),
            };
            self.said(key, left);
        }
    }

    /// Reads a form dictionary's `/Matrix` (§8.10.2 Table 93).
    ///
    /// > An array of six numbers specifying the form matrix , which maps form space into
    /// > user space (see 8.3.4, "Transformation matrices").
    ///
    /// Shared by the two places that need it, because §11.6.5.1 defines a soft mask's
    /// coordinate system as this matrix concatenated with the transform in force at the
    /// `gs` — the same reading of the same entry that `Do` makes, and one worth making
    /// once.
    ///
    /// An absent `/Matrix` is Table 93's "Default value: the identity matrix" and no repair; one
    /// that is longer is read as its first six, one that does not begin with six numbers is read as
    /// absent, and the page says so of both.
    pub(super) fn matrix(&mut self, dict: &Dictionary) -> Option<Transform> {
        let entry = self.document.get_key(dict, "Matrix");
        if matches!(entry, Object::Null) {
            return None;
        }
        let Some(items) = entry.as_array() else {
            self.say_repair(&crate::repair::FORM_MATRIX_MALFORMED);
            return None;
        };
        let values = in_place(self.document, items, finite);
        if items.len() != 6 || values.is_none() {
            self.say_repair(&crate::repair::FORM_MATRIX_MALFORMED);
        }
        values.map(|[a, b, c, d, e, f]| Transform::new(a, b, c, d, e, f))
    }

    /// Keeps an image's or a form's own `/Measure` with where its bounds were drawn
    /// ([`crate::measurement::MeasuredXObject`]), up to the bound a page's `/VP` has: a `Do`'s
    /// and an annotation's appearance stream's alike, the second being a form too (§12.5.5).
    pub(super) fn note_measured(
        &mut self,
        dict: &Dictionary,
        transform: Transform,
        bounds: [f32; 4],
    ) {
        if self.measured_xobjects.len() >= crate::measurement::MAX_VIEWPORTS {
            return;
        }
        let matrix = [
            transform.a,
            transform.b,
            transform.c,
            transform.d,
            transform.e,
            transform.f,
        ];
        if let Some(measured) =
            crate::measurement::MeasuredXObject::of(self.document, dict, matrix, bounds)
        {
            self.measured_xobjects.push(measured);
        }
    }

    /// Reads a rectangle entry as four numbers, in the order the file wrote them.
    ///
    /// Every caller reads a form's `/BBox`, which Table 93 makes required: one longer is
    /// read as its first four, one that does not begin with four numbers clips nothing, and the
    /// page says so of both. A corner past `f32`'s range is
    /// the farthest one that type holds: `[-1e39 -1e39 1e39 1e39]` is how a producer writes a box
    /// that takes nothing off.
    pub(super) fn rectangle(&mut self, dict: &Dictionary, key: &str) -> Option<[f32; 4]> {
        let entry = self.document.get_key(dict, key);
        let Some(items) = entry.as_array() else {
            self.say_repair(&crate::repair::FORM_BBOX_UNUSABLE);
            return None;
        };
        let values = in_place(self.document, items, |value| Some(saturated(value)));
        if items.len() != 4 || values.is_none() {
            self.say_repair(&crate::repair::FORM_BBOX_UNUSABLE);
        }
        values
    }
}

/// The first `N` items of an array, each where the file wrote it, or `None` where one of them is
/// not a number `narrowed` keeps.
///
/// ISO 32000-2 Table 93 gives each place of a form's `/BBox` and `/Matrix` its own meaning, so an
/// item that is no number leaves its place unstated. Passing over it would move every later number
/// one place on, which is another box and another matrix (ADR 9883).
fn in_place<const N: usize>(
    document: &Document,
    items: &[Object],
    narrowed: impl Fn(f64) -> Option<f32>,
) -> Option<[f32; N]> {
    let mut values = [0.0; N];
    for (at, value) in values.iter_mut().enumerate() {
        *value = narrowed(document.resolve(items.get(at)?).as_number()?)?;
    }
    Some(values)
}

/// ISO 32000-2 §8.10.4's imported page, as the content of the groups it is composited in.
///
/// Held whole rather than run at once because a group may run its content more than once (see
/// [`GroupBody`]), and each run has to find the same page, placed and clipped the same way.
pub(super) struct ImportedPage<'a> {
    /// The target document the page is read from.
    supplied: &'a crate::reference::Supplied,
    /// The page itself, for its `/Group`, its resources and its annotations.
    page: crate::page::Page,
    /// Its `/Contents`, assembled once.
    content: super::reader::NestedContent,
    /// §8.10.4.1's placement: the proxy's `/Matrix` concatenated with the CTM at the `Do`.
    placement: Transform,
    /// §8.10.4.1's clip to the proxy's `/BBox`, which the page's annotations are drawn inside.
    clip: Option<pdf_render::ClipId>,
}

/// What [`Interpreter::enter_imported`] takes out of the interpreter for the span of ISO 32000-2
/// §8.10.4's imported page, and [`Interpreter::leave_imported`] puts back.
///
/// **Every field of it is keyed by, or derived from, one document**, and that is the whole reason
/// this type exists rather than three `mem::replace`s at the call site: two PDF files hand out the
/// same object numbers, so a memo carried across the swap answers a question about the target
/// document with a fact about the containing one. The failure that would produce is a page drawn
/// with another file's fonts, colours and masks, in silence — the shape `doc/traps/` records under
/// trap 1 and ADR 0115.
///
/// The destructure in [`Interpreter::leave_imported`] is exhaustive on purpose, for the reason
/// `Interpreter::checkpoint` gives: a field added here stops the crate compiling until somebody
/// has decided what an imported page does with it.
struct ImportedFrame<'a> {
    document: &'a Document,
    across: Option<&'a super::FontCache>,
    fonts: std::collections::BTreeMap<super::FontKey, Option<super::Font>>,
    icc_spaces: super::icc_spaces::IccSpaces,
    named_spaces: super::named_spaces::NamedSpaces,
    shadings: crate::shading::Cache,
    resource_tables:
        std::cell::RefCell<std::collections::BTreeMap<pdf_syntax::ObjectId, Dictionary>>,
    image_masks: crate::image::MaskCache,
    image_rasters: crate::image::RasterCache,
    structure: std::sync::Arc<crate::structure::ParentTree>,
    enclosing: std::cell::RefCell<crate::structure::EnclosingMemo>,
    stream_structures: std::collections::BTreeMap<
        pdf_syntax::ObjectId,
        std::sync::Arc<crate::structure::ParentTree>,
    >,
    output_intent: Option<super::ColourSpace>,
    of_the_intent: Vec<crate::output_intent::News>,
    grey: crate::colour::GreyReading,
    optional_content: Option<crate::optional_content::OptionalContent>,
    page_resources: std::sync::Arc<Dictionary>,
    view: std::borrow::Cow<'a, crate::view::ViewState>,
    delegated: std::collections::BTreeSet<pdf_syntax::ObjectId>,
    page: pdf_render::Size,
    ledger: Option<&'a std::cell::RefCell<super::Ledger>>,
    stream: ContentStream,
    annotations_clipped_to: Option<pdf_render::ClipId>,
}

impl<'a> Interpreter<'a> {
    /// Which supplied document's page this reference `XObject` names, saying why where none does.
    ///
    /// ISO 32000-2 §8.10.4.1 addresses a `shall` to each of two classes of processor, and which
    /// one this is depends on what a host supplied rather than on the code:
    ///
    /// > Those PDF processors that do implement reference XObjects shall use the proxy in place
    /// > of the imported content if the latter is unavailable.
    ///
    /// So `None` means the proxy is drawn, which is that sentence, and the four ways of arriving
    /// at it are not one thing: three of them are reported and the fourth — no host supplied
    /// anything at all — is not, because it is the state every host is in by default and the
    /// clause states it as an alternative rather than as a gap (trap 11).
    fn imported_page(
        &mut self,
        form: &Dictionary,
        label: &str,
    ) -> Option<(&'a crate::reference::Supplied, usize)> {
        use crate::reference::Outcome;

        let reference = crate::reference::Reference::read(self.document, form)?;
        // Copied out of `self` before the call so that the answer borrows the supply rather than
        // the interpreter: a report below needs `&mut self` while the outcome is still in hand.
        let supply: &'a crate::reference::Supply = self.references;
        let named = reference
            .file
            .display_name()
            // not a repair: a label for this reader's report, not a value the file states.
            .unwrap_or_else(|| "an unnamed file".to_owned());
        match supply.find(&reference) {
            Outcome::NoneSupplied => None,
            Outcome::NotIdentified => {
                self.note(Unsupported::ReferenceXObject {
                    detail: format!(
                        "/{label} names {named} and states no /ID, so none of the {} supplied \
                         target document(s) can be matched to it",
                        supply.len()
                    ),
                });
                None
            }
            Outcome::Unavailable => {
                self.note(Unsupported::ReferenceXObject {
                    detail: format!(
                        "/{label} names {named}, and none of the {} supplied target document(s) \
                         states its /ID",
                        supply.len()
                    ),
                });
                None
            }
            Outcome::NoSuchPage { supplied, .. } => {
                // Table 95 says this happens without anybody doing anything wrong: the reference
                // "is a weak one and may be inadvertently invalidated if the referenced page is
                // changed or replaced in the target document after the reference is created".
                self.note(Unsupported::ReferenceXObject {
                    detail: format!(
                        "/{label} names a page of {} that the file does not have",
                        supplied.name()
                    ),
                });
                None
            }
            Outcome::Found {
                supplied,
                index,
                changed,
            } => {
                if changed {
                    // §8.10.4.1 Table 95 says what the entry is for — it "allows it to warn the
                    // user if the PDF file has changed since the reference was created" — and
                    // §14.4 says what this case is: "If only the first identifier matches, a
                    // different version of the correct PDF file has been found." Drawn, and said.
                    self.note(Unsupported::ReferenceXObject {
                        detail: format!(
                            "/{label} imports page {} of {}, whose /ID says it is a different \
                             version of the file the reference was made against",
                            index.saturating_add(1),
                            supplied.name()
                        ),
                    });
                }
                Some((supplied, index))
            }
        }
    }

    /// Draws one page of a supplied target document in the proxy's place (§8.10.4.1).
    ///
    /// > When the imported content replaces the proxy, it shall be transformed according to the
    /// > proxy object's transformation matrix and clipped to the boundaries of its bounding box,
    /// > as specified by the Matrix and BBox entries in the proxy's form dictionary
    ///
    /// Which is §8.10.1's steps b) and c) for an ordinary form, read off the same two entries, so
    /// the three lines below are `draw_xobject`'s own and the clause is why they are repeated
    /// rather than shared: what changes is the *content*, not the placement.
    ///
    /// The page is then composited as §11.4.7's group under its own page `/Group`, inside the
    /// proxy's group where the proxy states one — see the comment at the `match` below, and
    /// ADR 1339.
    fn draw_imported_page(
        &mut self,
        proxy: &Dictionary,
        label: &str,
        state: &GraphicsState,
        supplied: &'a crate::reference::Supplied,
        index: usize,
    ) {
        let Some(page) = crate::page::Pages::new(supplied.document()).get(index) else {
            // `Supply::find` established the index against the same page tree, so this is the
            // tree answering differently twice rather than a reference being wrong. Reported
            // rather than dropped, because a silence here is a page missing for no stated reason.
            self.note(Unsupported::ReferenceXObject {
                detail: format!(
                    "/{label}: page {} of {} was found by /Ref and could not be read",
                    index.saturating_add(1),
                    supplied.name()
                ),
            });
            return;
        };

        let mut inner = state.clone();
        if let Some(matrix) = self.matrix(proxy) {
            inner.transform = matrix.then(inner.transform);
        }
        if let Some(bbox) = self.rectangle(proxy, "BBox") {
            let Some(clip) = self.rect_clip(bbox, inner.transform, inner.clip) else {
                self.note(Unsupported::LimitReached { limit: "max_clips" });
                return;
            };
            inner.clip = Some(clip);
        }

        // §7.8.2's nesting bound, asked here for the reason `Interpreter::run` asks it there: an
        // imported page may itself hold a reference `XObject`, and a supply holding two documents
        // that name each other is a cycle no entry in either file is wrong about. One counter for
        // every kind of nested stream, because what it bounds is one stack (`MAX_FORM_DEPTH`).
        if self.nesting >= super::MAX_FORM_DEPTH {
            self.note(Unsupported::LimitReached {
                limit: "MAX_FORM_DEPTH",
            });
            return;
        }

        // Table 31 lets `/Contents` be "an array of streams", so there is no one stream object to
        // window: the parts are assembled by the same reader a page of this document uses, under
        // the same `max_stream_len`, and what it could not decode is reported as itself — once,
        // here, because the runs below may read the page more than once.
        let which = (std::ptr::from_ref(supplied).addr(), index);
        let bytes = if let Some(held) = self.imported_pages.get(&which) {
            std::sync::Arc::clone(held)
        } else {
            let (bytes, issues) = page.content_with_report(supplied.document());
            for issue in issues {
                self.note(Unsupported::Content { issue });
            }
            let bytes: std::sync::Arc<[u8]> = bytes.into();
            self.imported_pages
                .insert(which, std::sync::Arc::clone(&bytes));
            bytes
        };
        let imported = ImportedPage {
            supplied,
            content: super::reader::NestedContent::of_an_imported_page(
                bytes,
                format!("the imported page of {} (§8.10.4)", supplied.name()),
            ),
            page,
            placement: inner.transform,
            clip: inner.clip,
        };

        // Two groups, one from each clause, and neither replaces the other. §8.10.4.1's last
        // sentence is about the proxy's: "[i]f the proxy object's form dictionary contains a
        // Group entry, the specified group attributes shall apply to the imported page as well".
        // §11.4.7's is about the page's own: it "shall be treated as a transparency group using
        // the page Group attributes dictionary". Both are satisfied by nesting — the proxy's
        // group holds exactly one element, the imported page's group — and the proxy's is read
        // here, before the target document is swapped in, because its dictionary and whatever
        // `/CS` it names are the containing document's objects (ADR 1339).
        match self.transparency_group(proxy) {
            None => self.run_imported_page(&imported, &inner, state),
            Some(group) => {
                // A `/Resources` of the wrong type is `FORM_RESOURCES_NOT_A_DICTIONARY`, logged
                // where the form itself is drawn; this reads the same entry a second time.
                let resources = self
                    .document
                    .get_key(proxy, "Resources")
                    .as_dict()
                    .cloned()
                    .unwrap_or_else(|| self.page_resources.as_ref().clone());
                self.run_transparency_group_body(
                    &group,
                    &GroupBody::ImportedPage(&imported),
                    &resources,
                    &inner,
                    state,
                );
            }
        }
    }

    /// Runs the content of a transparency group, whichever of [`GroupBody`]'s three it is.
    ///
    /// An imported page is two nested scopes, and they are entered in the order their documents
    /// require: the proxy's group, if any, is the containing document's and runs outside the
    /// swap; the page's own group is the target document's and runs inside it, with the page's
    /// content and annotations as its elements.
    pub(super) fn run_group_body(
        &mut self,
        body: &GroupBody<'_, 'a>,
        resources: &Dictionary,
        inner: &GraphicsState,
    ) {
        match body {
            GroupBody::Stream(content) => self.run(content, resources, inner),
            // Inside the proxy's group, whose `Do` §11.6.6 has already reset `inner` for, so the
            // page's group is composited into it under Normal, 1.0 and no mask.
            GroupBody::ImportedPage(imported) => self.run_imported_page(imported, inner, inner),
            GroupBody::ImportedContent(imported) => {
                self.run(&imported.content, resources, inner);
                // §8.10.4.3's first consideration, and the only one of its two that binds a
                // reader:
                //
                // > When the page imported by a reference XObject contains annotations (see
                // > 12.5, "Annotations"), all annotations that contain a printable, unhidden,
                // > visible appearance stream (12.5.5, "Appearance streams") shall be included in
                // > the rendering of the imported page.
                //
                // So they are elements of the imported page's group, drawn against the target
                // page's own annotations and the target document's own viewer state — which is
                // what `enter_imported` swapped in, and why Table 167's flags come out right
                // without being restated here. The base transform is the imported page's
                // default user space, where its `/Rect`s are stated.
                //
                // The clause's second consideration is a `may` and this reader takes it:
                // "[l]ogical structure information associated with a page … may be ignored when
                // importing that page into another document", which `enter_imported` does by
                // handing the span an empty parent tree.
                self.draw_annotations(&imported.page, imported.placement);
            }
        }
    }

    /// Runs §8.10.4's imported page as §11.4.7's group, with the target document in force.
    ///
    /// `inner` is the state the page's content starts in and `outer` the state its group is
    /// composited under — the state at the proxy's `Do`, or the proxy group's reset one.
    fn run_imported_page(
        &mut self,
        imported: &ImportedPage<'a>,
        inner: &GraphicsState,
        outer: &GraphicsState,
    ) {
        let frame =
            self.enter_imported(imported.supplied.document(), &imported.page, imported.clip);
        let outer_base = std::mem::replace(&mut self.base, imported.placement);
        let group = self.imported_page_group(&imported.page.dict);
        let resources = std::sync::Arc::clone(&self.page_resources);
        self.run_transparency_group_body(
            &group,
            &GroupBody::ImportedContent(imported),
            &resources,
            inner,
            outer,
        );
        self.base = outer_base;
        self.leave_imported(frame);
    }

    /// Swaps in everything that is about the target document, for the span of its page.
    ///
    /// See [`ImportedFrame`] for why each of these is a correctness matter and not a cache.
    fn enter_imported(
        &mut self,
        document: &'a Document,
        page: &crate::page::Page,
        clip: Option<pdf_render::ClipId>,
    ) -> ImportedFrame<'a> {
        // §12.5.3's placement and §8.11.4.4's `/Zoom` are the *reader's* magnification rather
        // than either file's, §8.11.4.4's event and §8.9.5.4's step c) are the *operation's*
        // purpose rather than either file's, Table 100's `/Language` and `/User` are the
        // reader's audience, and §10.8.3's simulation and the substitute for a null `/Font`
        // entry are requests the reader made of this program rather than anything either file
        // states (ADRs 1228, 2612) — so those five are what is carried across; everything else
        // this state holds, §12.6.4.11's overrides and the annotations a person added, is filed
        // under an `ObjectId` of the containing document and means nothing here.
        // No memo: this is another document's intent, and the open one's memo is bound to it.
        let mut imported_news = Vec::new();
        let (imported_intent, imported_grey) = super::colour::output_intent_reading(
            document,
            Some(&page.dict),
            self.view.separation_simulation(),
            None,
            &mut imported_news,
        );
        let mut view = crate::view::ViewState::of(document);
        view.set_magnification(self.view.magnification());
        view.set_purpose(self.view.purpose());
        view.set_separation_simulation(self.view.separation_simulation());
        view.set_null_font_substitute(self.view.null_font_substitute());
        view.set_audience(self.view.audience().clone());
        // The target's groups under §8.11.4.5's usage application, reapplied by the setters
        // above against the carried factors: a printed page prints its imported page's layers
        // under the `/Print` event, not the `/View` event a fresh read applies.
        let imported_optional_content = view.optional_content().cloned();
        ImportedFrame {
            document: std::mem::replace(&mut self.document, document),
            across: self.across.take(),
            fonts: std::mem::take(&mut self.fonts),
            icc_spaces: std::mem::take(&mut self.icc_spaces),
            named_spaces: std::mem::take(&mut self.named_spaces),
            shadings: std::mem::take(&mut self.shadings),
            resource_tables: std::mem::take(&mut self.resource_tables),
            image_masks: std::mem::take(&mut self.image_masks),
            image_rasters: std::mem::take(&mut self.image_rasters),
            // §8.10.4.3's second consideration, taken: an imported page's logical structure is
            // ignored, so nothing here has a tree to be read against.
            structure: std::mem::replace(
                &mut self.structure,
                std::sync::Arc::new(crate::structure::ParentTree::default()),
            ),
            // Its answers name the containing document's objects by number.
            enclosing: std::mem::take(&mut self.enclosing),
            stream_structures: std::mem::take(&mut self.stream_structures),
            // §14.11.5's output intent describes the document whose colours it calibrates, and
            // the imported page's colours are the target document's.
            output_intent: std::mem::replace(&mut self.output_intent, imported_intent),
            of_the_intent: std::mem::replace(&mut self.of_the_intent, imported_news),
            // And what its `DeviceGray` means beside that intent, read from the same selection
            // (ADR 2765).
            grey: std::mem::replace(&mut self.grey, imported_grey),
            // §8.11's configuration likewise: an optional content group is identified by *which
            // object* it is (§8.11.2.2), in one file.
            optional_content: std::mem::replace(
                &mut self.optional_content,
                imported_optional_content,
            ),
            page_resources: std::mem::replace(
                &mut self.page_resources,
                std::sync::Arc::clone(&page.resources),
            ),
            view: std::mem::replace(&mut self.view, std::borrow::Cow::Owned(view)),
            // §6.3.2.2's delegation is a host naming widgets of the document it opened.
            delegated: std::mem::take(&mut self.delegated),
            page: std::mem::replace(&mut self.page, super::displayed_size(page)),
            // `pdf-archive`'s cross-check walks §7.8.3's lookups of *one* document against its own
            // survey of that document's streams, so a lookup made in another file's page has no
            // row to be compared with and is not written down (ADR 1055).
            ledger: self.ledger.take(),
            // §14.7.5.2's `/MCID` "uniquely identifies the marked-content sequence within its
            // content stream", and Table 357's `/Stm` names a stream by reference — in one file.
            stream: std::mem::replace(&mut self.stream, ContentStream::Unnameable),
            // §8.10.4.1: the imported page is "clipped to the boundaries of its bounding box",
            // and its annotations are part of its rendering, so they are drawn inside that clip
            // rather than over the containing page like the containing page's own.
            annotations_clipped_to: std::mem::replace(&mut self.annotations_clipped_to, clip),
        }
    }

    /// Puts back what [`Interpreter::enter_imported`] took.
    fn leave_imported(&mut self, frame: ImportedFrame<'a>) {
        let ImportedFrame {
            document,
            across,
            fonts,
            icc_spaces,
            named_spaces,
            shadings,
            resource_tables,
            image_masks,
            image_rasters,
            structure,
            enclosing,
            stream_structures,
            output_intent,
            of_the_intent,
            grey,
            optional_content,
            page_resources,
            view,
            delegated,
            page,
            ledger,
            stream,
            annotations_clipped_to,
        } = frame;
        self.document = document;
        self.across = across;
        self.fonts = fonts;
        self.icc_spaces = icc_spaces;
        self.named_spaces = named_spaces;
        self.shadings = shadings;
        self.resource_tables = resource_tables;
        self.image_masks = image_masks;
        self.image_rasters = image_rasters;
        self.structure = structure;
        self.enclosing = enclosing;
        self.stream_structures = stream_structures;
        self.output_intent = output_intent;
        self.of_the_intent = of_the_intent;
        self.grey = grey;
        self.optional_content = optional_content;
        self.page_resources = page_resources;
        self.view = view;
        self.delegated = delegated;
        self.page = page;
        self.ledger = ledger;
        self.stream = stream;
        self.annotations_clipped_to = annotations_clipped_to;
    }
}
