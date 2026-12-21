//! What a form optional content skipped would have named: the objects its `Do`s invoke and the
//! identifiers its `BDC`s carry, read from its bytes without drawing anything (ADR 7286).
//!
//! # Why a skipped form is read at all
//!
//! ISO 32000-2 §8.10.2's Table 93 says of a form whose `/OC` is off:
//!
//! > If it is determined to be invisible, the entire form shall be skipped, as if there were no Do
//! > operator to invoke it.
//!
//! and §8.11.3.1 skips a `Do` inside a hidden section the same way. That `shall` is about
//! drawing, and it is kept: nothing here draws, sets state or reports. What the skipped form would
//! have *named* is a different question, and its bytes answer it without any graphics state: a
//! `Do` operand is a name resolved through the form's own resource dictionary (§7.8.3, §8.10.1),
//! and a `BDC`'s `/MCID` is in its property list, inline or under `/Properties` (§14.6.2). §14.7.5.3
//! makes an `XObject` "directly or indirectly referenced by a page description" a possible content
//! item, so a structure element may name a form two levels below the one the page skipped — by
//! Table 357's `/Stm`, or by a `/K` that states no `/Stm` for a sequence that lives in it. Without
//! this walk neither is stated hidden, and the accessibility tree keeps an element over content
//! a sighted reader is not given (ADR 7189, ADR 7213).
//!
//! An annotation's appearance stream is a form too (§12.5.5), and §14.7.5.3 names an `XObject`
//! "directly or indirectly referenced by a page description or an annotation". So the same walk
//! reads the appearance stream its own `/OC` skips (Table 93), and the one an annotation §8.11.3.3
//! hides would have drawn (ADR 7349).
//!
//! # What it writes, and where
//!
//! Only [`MetObjects`], which [`super::Interpretation::hidden_objects`] and
//! [`super::Interpretation::hidden_identifiers`] are made from. Not
//! [`super::Interpretation::marked`]: extraction, redaction and the archive checks read that, and a
//! skipped form's sequences were not interpreted (ADR 7286's narrowing).
//!
//! # What it costs
//!
//! Nothing on a page that skips no form, or whose document does not claim §14.8's rules: the walk
//! is entered from `draw_xobject`'s two hidden branches and the two hidden appearance routes only,
//! and only where the structure tree is kept. Nothing on a reading that draws first, either — the
//! one a page on the screen and page one at launch take — because that reading leaves the walk to
//! the one the structure asks for, as it leaves §14.9's element reads (ADR 3285). Where it runs it decodes each form it reaches once a
//! page, under the document's own decode bounds, and lexes it with the interpreter's own token
//! step, inline images stepped over by the interpreter's own reader of them, so every token after
//! one is read as the interpreter reads it. Over the corpus's 1 682 files, 2 of 5 937 tagged pages
//! skip an object whole; page 269 of `doc/ISO_32000-2_sponsored_EC3.pdf` pays about 4 ms for its
//! walk (`examples/skipped_form_cost.rs`, ADR 7286).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Object, ObjectId, Stream};

use super::reader::{NestedContent, Operator, Strings, inline_dictionary};
use super::report::Presence;
use super::run::{Step, name_at, next_step};
use super::{Interpreter, MAX_FORM_DEPTH};
use crate::page::Page;

/// Every object a content item can name that this page met, whether it was ever shown, and what
/// each form §8.11 skipped would have carried.
#[derive(Debug, Clone, Default)]
pub(super) struct MetObjects {
    /// Each object met, and whether any meeting showed it: shown once is shown.
    presence: BTreeMap<ObjectId, Presence>,
    /// Each form the skipped-form walk read, with the §14.7.5.2 identifiers its `BDC`s carry —
    /// empty for a form that marks none, or whose stream would not decode.
    identifiers: BTreeMap<ObjectId, BTreeSet<i64>>,
}

impl MetObjects {
    /// Adds one meeting with `object`: shown once is shown.
    pub(super) fn meet(&mut self, object: ObjectId, presence: Presence) {
        self.presence
            .entry(object)
            .and_modify(|met| {
                if presence == Presence::Shown {
                    *met = Presence::Shown;
                }
            })
            .or_insert(presence);
    }

    /// Takes in what another interpreter of the same page met (a divided page's piece).
    pub(super) fn absorb(&mut self, other: Self) {
        for (object, presence) in other.presence {
            self.meet(object, presence);
        }
        for (form, identifiers) in other.identifiers {
            self.identifiers
                .entry(form)
                .or_default()
                .extend(identifiers);
        }
    }

    /// The objects no meeting showed — [`super::Interpretation::hidden_objects`] — and the
    /// identifiers each of those the walk read carries: [`super::Interpretation::hidden_identifiers`].
    /// A form the page also showed is in neither, because what it holds was interpreted.
    pub(super) fn hidden(&self) -> (BTreeSet<ObjectId>, BTreeMap<ObjectId, BTreeSet<i64>>) {
        let hidden: BTreeSet<ObjectId> = self
            .presence
            .iter()
            .filter(|(_, presence)| **presence == Presence::HiddenByOptionalContent)
            .map(|(object, _)| *object)
            .collect();
        let identifiers = self
            .identifiers
            .iter()
            .filter(|(form, identifiers)| !identifiers.is_empty() && hidden.contains(form))
            .map(|(form, identifiers)| (*form, identifiers.clone()))
            .collect();
        (hidden, identifiers)
    }
}

impl Interpreter<'_> {
    /// Reads the form `Do` skipped as hidden, and every form it reaches, for what they name.
    ///
    /// `named` is the object the skipped `Do` found. Only a form an indirect reference names is
    /// read: §7.3.8.1 makes every stream an indirect object, and only such a form is one a content
    /// item's `/Stm` or `/Obj` can name or the visited set can hold. Each object a `Do` inside it
    /// names is met hidden, so the page states it hidden unless it shows it elsewhere; each form
    /// among them is read in turn, at most once a page and no deeper than [`MAX_FORM_DEPTH`].
    pub(super) fn walk_skipped_form(&mut self, named: Option<ObjectId>, stream: &Arc<Stream>) {
        let Some(form) = named else {
            return;
        };
        if self.is_form(stream) && self.walk_wanted() {
            self.read_skipped_forms(form, stream);
        }
    }

    /// Reads the appearance stream an annotation's own `/OC` skipped, and every form it reaches,
    /// as [`Self::walk_skipped_form`] reads a form a `Do` skipped.
    ///
    /// ISO 32000-2 §12.5.5 makes every appearance stream a form `XObject`, so Table 93's `/OC` skips
    /// it "as if there were no Do operator to invoke it" and what it invokes is not drawn through
    /// it; §14.7.5.3 makes each of those, an `XObject` "directly or indirectly referenced by a page
    /// description or an annotation", a content item a structure element may name. Its
    /// `/Subtype` is not asked: §12.5.5 already says what it is, and the stream is drawn as a form
    /// whatever its dictionary states.
    pub(super) fn walk_skipped_appearance(
        &mut self,
        source: Option<ObjectId>,
        stream: &Arc<Stream>,
    ) {
        let Some(form) = source else {
            return;
        };
        if self.walk_wanted() {
            self.read_skipped_forms(form, stream);
        }
    }

    /// Reads the appearance stream an annotation §8.11.3.3 hid would have drawn, states it hidden,
    /// and reads every form it reaches.
    ///
    /// ISO 32000-2 §8.11.3.3:
    ///
    /// > If an annotation contains an OC entry, it shall be visible for screen or print only if
    /// > the flags have the appropriate settings and the group or membership dictionary indicates
    /// > it shall be visible.
    ///
    /// Nothing of the annotation is drawn, so which of §12.5.5's appearances it would have drawn
    /// is asked of the same decision a shown annotation takes, and only of a stored stream: a
    /// constructed appearance is no object a structure element can name. The decision is the costly
    /// part, so it is taken only where the walk is wanted and the annotation states `/AP` at all.
    pub(super) fn walk_hidden_annotation(
        &mut self,
        dict: &Dictionary,
        id: Option<ObjectId>,
        page: &Page,
    ) {
        if dict.get("AP").is_none() || !self.walk_wanted() {
            return;
        }
        let view = self.view.annotation_on(page, id);
        if view.hidden_by_action == Some(true) {
            return;
        }
        if let crate::annotation::Decision::Draw { appearance, .. } = crate::annotation::decide(
            self.document,
            dict,
            view,
            self.annotation_geometry(page),
            &self.layout_fonts,
        ) && let crate::annotation::Content::Stored(stream) = &appearance.content
            && let Some(form) = appearance.source
        {
            self.meet_object(form, Presence::HiddenByOptionalContent);
            self.read_skipped_forms(form, stream);
        }
    }

    /// Whether the skipped-form walk runs on this reading: only where the structure tree is kept,
    /// and not on a reading that draws first.
    fn walk_wanted(&mut self) -> bool {
        if self.tagged.is_none() {
            return false;
        }
        // What the walk finds changes what the structure is told and no mark, so a reading wanted
        // for its marks first leaves it, and says it did, as it leaves §14.9's element reads: the
        // reading the structure asks for walks (ADR 3285).
        if self.view.structure_deferred() {
            self.structure_deferred.set(true);
            return false;
        }
        true
    }

    /// Reads the skipped form `form` and every form it reaches, at most once a page and no deeper
    /// than [`MAX_FORM_DEPTH`]; each object a `Do` inside them names is met hidden.
    fn read_skipped_forms(&mut self, form: ObjectId, stream: &Arc<Stream>) {
        let mut waiting: Vec<(ObjectId, Arc<Stream>, usize)> = vec![(form, Arc::clone(stream), 0)];
        while let Some((form, stream, depth)) = waiting.pop() {
            // A form already read, or one the page drew (its content was interpreted, and what it
            // invokes was met by that reading).
            if self.met_objects.identifiers.contains_key(&form)
                || self.met_objects.presence.get(&form) == Some(&Presence::Shown)
            {
                continue;
            }
            let (identifiers, invoked) = self.names_in_skipped(&stream);
            self.met_objects.identifiers.insert(form, identifiers);
            for (object, invoked_stream) in invoked {
                self.meet_object(object, Presence::HiddenByOptionalContent);
                if let Some(invoked_stream) = invoked_stream
                    && self.is_form(&invoked_stream)
                    && depth.saturating_add(1) < MAX_FORM_DEPTH
                {
                    waiting.push((object, invoked_stream, depth.saturating_add(1)));
                }
            }
        }
    }

    /// Whether `stream` is a form `XObject` (Table 93's `/Subtype /Form`).
    pub(super) fn is_form(&self, stream: &Stream) -> bool {
        self.document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .is_some_and(|subtype| subtype.as_bytes() == b"Form")
    }

    /// One skipped form's identifiers, and the objects its `Do`s name by reference, each with its
    /// stream where it is one.
    ///
    /// Quiet by construction: the decode's refusals, the lexer's repairs and an inline image's
    /// faults stay on this reader, which is dropped, because nothing of the form was drawn and none
    /// of them is the page's to report. A stream that does not decode names nothing.
    fn names_in_skipped(&mut self, stream: &Arc<Stream>) -> (BTreeSet<i64>, Vec<Invoked>) {
        let mut identifiers = BTreeSet::new();
        let mut invoked = Vec::new();
        // The dictionary `draw_shown_xobject` would look the form's names up in: its own
        // `/Resources`, or the page's where it states none.
        let stated = self.document.get_key(&stream.dict, "Resources");
        // not a repair: Table 93's own fallback, the one `draw_shown_xobject` takes, which that
        //   `Do` would log where the entry is malformed; a skipped form's `Do` logs nothing.
        let resources = stated
            .as_dict()
            .cloned()
            .unwrap_or_else(|| self.page_resources.as_ref().clone());
        let Ok(content) = NestedContent::of(self.document, stream, String::new()) else {
            return (identifiers, invoked);
        };
        let mut reader = content.reader();
        let mut pending: Vec<Object> = Vec::new();
        let mut array_depth = 0usize;
        let empty_string: Arc<[u8]> = Arc::from(&[][..]);
        loop {
            match next_step::<true>(
                &mut reader,
                Strings::StepOver,
                &mut pending,
                &mut array_depth,
                &empty_string,
            ) {
                Step::End => break,
                Step::Operand => {}
                Step::Dictionary => {
                    let dictionary = inline_dictionary(&mut reader);
                    if pending.len() < super::MAX_OPERANDS {
                        pending.push(Object::Dictionary(dictionary));
                    }
                }
                // §8.9.7: an inline image's data is not tokens, so it is stepped over by the reader
                // the interpreter's own `BI` uses, or every token after it would be misread.
                Step::Operator(Operator::BeginImage) => {
                    let scanned = self.inline_image(&mut reader, &resources);
                    reader.skip(scanned.resume);
                    pending.clear();
                }
                Step::Operator(Operator::XObject) => {
                    if let Some(found) = self.invoked_by(&pending, &resources) {
                        invoked.push(found);
                    }
                    pending.clear();
                }
                Step::Operator(Operator::BeginMarkedProperties) => {
                    if let Some(identifier) = self.identifier_in(&pending, &resources) {
                        identifiers.insert(identifier);
                    }
                    pending.clear();
                }
                Step::Operator(_)
                | Step::Unknown(_)
                | Step::InsideAnArray(_)
                | Step::TooManyOperands => pending.clear(),
            }
        }
        (identifiers, invoked)
    }

    /// The object a `Do` with `operands` names through `resources`, where an indirect reference
    /// names it (§7.8.3, Table 86), with its stream where it resolves to one.
    fn invoked_by(&self, operands: &[Object], resources: &Dictionary) -> Option<Invoked> {
        let name = name_at(operands, 0)?;
        let entry = self.resource_entry_unrecorded(resources, "XObject", &name)?;
        let object = entry.as_reference()?;
        let stream = self.document.resolve(&entry).as_stream().cloned();
        Some((object, stream))
    }

    /// §14.7.5.2's identifier in the property list a `BDC` with `operands` names, inline or
    /// through `/Properties` (§14.6.2).
    fn identifier_in(&self, operands: &[Object], resources: &Dictionary) -> Option<i64> {
        let list = match operands.get(1)? {
            Object::Dictionary(list) => list.clone(),
            Object::Name(name) => {
                let entry = self.resource_entry_unrecorded(resources, "Properties", name)?;
                self.document.resolve(&entry).as_dict()?.clone()
            }
            _ => return None,
        };
        self.document.get_key(&list, "MCID").as_integer()
    }
}

/// An object a skipped form's `Do` names, with its stream where it is one.
type Invoked = (ObjectId, Option<Arc<Stream>>);
