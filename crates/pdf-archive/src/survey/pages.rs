//! One page, its group, and its annotations' appearances: where a walk starts and what it records about a page as a whole.

use crate::finding::Where;
use crate::repairs;
use pdf_model::content::grammar::Spaces;
use pdf_model::content::ledger::Route as Via;
use pdf_model::content::reader::ContentReader;
use pdf_model::page::Page;
use pdf_syntax::Dictionary;
use pdf_syntax::Object;
use pdf_syntax::ObjectId;
use pdf_syntax::Site;
use std::collections::BTreeMap;

use super::{
    Blending, DefaultSpace, DeviceColour, DeviceFamily, GroupSpace, IccProfile, IccSelection,
    MAX_OBSERVATIONS, Observation, OpenedStream, Origin, Route, SpaceKind, State, Walk, WrittenBy,
    below_one, blends, classify, icc_entry, icc_profile,
};

/// What a finding says selected `DeviceRGB` where a 3D stream's `ColorSpace` entry did.
const THREE_D_ARTWORK: &str = "a 3D stream's ColorSpace entry";

impl Walk<'_> {
    /// One page: its group, its content, and its annotations' appearances.
    ///
    /// `constructed` holds the appearance streams a conversion will write, by the annotation each
    /// is the normal appearance of ([`super::Survey::with_appearances`]); it is empty for a walk
    /// of the document alone.
    pub(super) fn page(
        &mut self,
        page: &Page,
        index: usize,
        constructed: &BTreeMap<ObjectId, Object>,
    ) {
        // §7.8.3: a page's content is associated with the dictionary its own `Resources` entry
        // designates *or* one it inherits, and only the first of those is explicit. Read the
        // same way a form XObject's entry is, so that an entry reaching no dictionary counts
        // as no association rather than as a broken one.
        let own = self
            .document
            .get_key(&page.dict, "Resources")
            .as_dict()
            .is_some();
        let blending = self.page_group(page, index, own);
        let state = State {
            blending: blending.clone(),
            leading: State::INITIAL_LEADING,
            ..State::default()
        };
        let origin = self.open_record(
            index,
            None,
            Where::page(index),
            "the page content",
            own,
            false,
        );
        self.page_resources = std::sync::Arc::clone(&page.resources);
        // A run like `12pt` is read whole, as the keyword ISO 32000-2 §7.2.3 makes it: section
        // 6.2.2 asks which operators the stream uses, not what a renderer salvages (ADR 2619).
        let mut reader = ContentReader::for_page(self.document, page)
            .with_runs_as_written()
            .keeping_lexing();
        if let Some(ledger) = &mut self.ledger {
            ledger.enter(Via::Page, page.id);
        }
        self.run(&mut reader, &page.resources, index, 0, &state, origin);
        self.charge_length(&reader);
        self.survey.content_unread |= reader.was_cut();
        self.survey.keep_lexing(&mut reader, self.document);
        // What reading the stream repaired — lexing it, its inline objects, the grammar of its
        // operators — goes on the document's one channel as the reader is dropped, at the page's
        // content site, where section 5.1's row reads it (ADR 3477, ADR 3521, ADR 3541).
        drop(reader);
        if let Some(ledger) = &mut self.ledger {
            ledger.leave();
        }
        self.annotations(page, index, &blending, own, constructed);
    }

    /// Notes that a content stream has been opened, and answers with what [`Walk::run`] needs.
    pub(super) fn open_record(
        &mut self,
        page: usize,
        object: Option<ObjectId>,
        place: Where,
        what: &'static str,
        own_resources: bool,
        through_page_table: bool,
    ) -> Origin {
        if self.survey.streams.len() >= MAX_OBSERVATIONS {
            self.stop_short(
                &repairs::SURVEY_OBSERVATIONS,
                Site::Content(object),
                MAX_OBSERVATIONS,
            );
        }
        let record = (self.survey.streams.len() < MAX_OBSERVATIONS).then(|| {
            self.survey.streams.push(OpenedStream {
                page,
                object,
                place,
                what,
                referenced: false,
                own_resources,
                through_page_table,
                began_in: Spaces::INITIAL,
                leading: None,
            });
            self.survey.streams.len().saturating_sub(1)
        });
        Origin {
            what,
            record,
            explicitly_associated: own_resources,
            object,
        }
    }

    /// A page's `/Group`, which ISO 32000-2 §11.4.7 makes the page's blending colour space.
    ///
    /// The clause is explicit that a page group's `CS` is honoured whatever its `I` entry says,
    /// because a page imposed on the output medium is effectively isolated — so, unlike a form
    /// `XObject`'s group below, no isolation test guards this one.
    fn page_group(&mut self, page: &Page, index: usize, explicitly_associated: bool) -> Blending {
        let group = self.document.get_key(&page.dict, "Group");
        let Some(group) = group.as_dict() else {
            return Blending::default();
        };
        if !self.is_transparency_group(group) {
            return Blending::default();
        }
        self.record_group_space(
            group,
            &page.resources,
            index,
            Where::page(index),
            explicitly_associated,
            None,
        )
    }

    /// Whether a group attributes dictionary is a transparency group: §11.6.6, Table 147.
    pub(super) fn is_transparency_group(&self, group: &Dictionary) -> bool {
        self.document
            .get_key(group, "S")
            .as_name()
            .is_some_and(|name| name.as_bytes() == b"Transparency")
    }

    /// Records one group's `CS` entry and answers with the blending space it establishes.
    ///
    /// `enclosing` is the kind of blending space the group is painted into, where there is one.
    pub(super) fn record_group_space(
        &mut self,
        group: &Dictionary,
        resources: &Dictionary,
        page: usize,
        place: Where,
        explicitly_associated: bool,
        enclosing: Option<SpaceKind>,
    ) -> Blending {
        let Some(stated) = group.get("CS") else {
            return Blending::default();
        };
        let stated = self.document.resolve(stated);
        let kind = classify(self.document, &stated, resources, 0);
        let in_force = match kind {
            SpaceKind::Device(family) => self.default_space(resources, family),
            _ => None,
        };
        let default = DefaultSpace::read(in_force, explicitly_associated);
        if self.first_time(Observation::Group(page, kind, default, enclosing)) {
            self.survey.groups.push(GroupSpace {
                kind,
                page,
                place: place.named("CS"),
                default,
                enclosing,
            });
        }
        Blending {
            kind: Some(kind),
            profile: icc_profile(self.document, &stated, resources, 0),
        }
    }

    /// Walks every appearance stream a page's annotations carry.
    ///
    /// ISO 32000-2 §12.5.5 makes an `/AP` entry either a stream or a dictionary of states, and
    /// each of the three entries is drawn under some condition, so all of them are content the
    /// document renders. §12.5.2's own `BM` entry is part of the graphics state the appearance
    /// is drawn in, so Annex Q's blend-mode test applies to it as it does to a `gs`.
    fn annotations(
        &mut self,
        page: &Page,
        index: usize,
        blending: &Blending,
        own: bool,
        constructed: &BTreeMap<ObjectId, Object>,
    ) {
        let Object::Array(annotations) = pdf_model::page_annots(self.document, &page.dict) else {
            return;
        };
        let state = State {
            blending: blending.clone(),
            leading: State::INITIAL_LEADING,
            ..State::default()
        };
        for annotation in annotations.iter() {
            let written =
                crate::named(self.document, annotation).and_then(|id| constructed.get(&id));
            let Object::Dictionary(annotation) = self.document.resolve(annotation) else {
                continue;
            };
            if self.annotation_is_transparent(&annotation) {
                self.survey.transparent.insert(index);
            }
            self.three_d_artwork(&annotation, page, index, blending, own);
            if let Some(written) = written {
                let constructed = State {
                    written_by: WrittenBy::Construction,
                    ..state.clone()
                };
                self.appearance(written, index, &constructed);
            }
            let appearances = self.document.get_key(&annotation, "AP");
            let Some(appearances) = appearances.as_dict() else {
                continue;
            };
            for (_, entry) in appearances.iter() {
                self.appearance(entry, index, &state);
            }
        }
    }

    /// A 3D annotation's artwork, where its 3D stream names the space its colour values are in: a
    /// colour space used on the page the annotation is on.
    ///
    /// ISO 32000-2 Table 311 makes the stream's `ColorSpace` entry "The RGB colour space in which
    /// the 3D artwork's colour values are encoded", and admits three values for it: the name
    /// `DeviceRGB`, a `CalRGB` array, or an RGB-based `ICCBased` array. ISO 19005-4's Annex B.2.3
    /// has the artwork specified in whichever space the entry names, so each is a use on that page,
    /// judged by the rows that judge the page's own content (ADRs 6486 and 6525):
    ///
    /// - **`DeviceRGB`** is a device colour. Erratum #18 to the same table, which ISO approved, has
    ///   the page on which the annotation referencing the stream is used remap it through its
    ///   `DefaultRGB`, by §8.6.5.6, so the default is read from the page's resources as the page
    ///   content's is.
    /// - **An `ICCBased` array** is an ICC selection, whatever family its profile is of, beside the
    ///   page's output intent and the page group's blending profile: it is what ISO 19005-4 section
    ///   6.2.4.2's sentence on a used space binds. A profile Table 311 would not admit there is
    ///   still the space the artwork is specified in.
    /// - **A `CalRGB` array** is device-independent, and no row restricts one, so nothing is
    ///   recorded for it.
    ///
    /// The blending space is the page group's, the one the annotations' appearance streams are
    /// walked under. The stream is the annotation's `3DD` or, through a 3D reference dictionary,
    /// that dictionary's own `3DD` (Tables 309 and 314). An entry that states no space leaves the
    /// choice to a processor and names none, and a value Table 311 does not admit — another device
    /// space's name, say — names nothing this survey records.
    fn three_d_artwork(
        &mut self,
        annotation: &Dictionary,
        page: &Page,
        index: usize,
        blending: &Blending,
        own: bool,
    ) {
        let document = self.document;
        let is =
            |object: &Object, name: &[u8]| object.as_name().is_some_and(|n| n.as_bytes() == name);
        if !is(&document.get_key(annotation, "Subtype"), b"3D") {
            return;
        }
        let Some(mut artwork) = annotation.get("3DD").cloned() else {
            return;
        };
        // One step through a reference dictionary and no more: Table 314's `3DD` is a stream.
        if let Object::Dictionary(reference) = document.resolve(&artwork) {
            let Some(stream) = reference.get("3DD").cloned() else {
                return;
            };
            artwork = stream;
        }
        let Some(id) = crate::named(document, &artwork) else {
            return;
        };
        let Object::Stream(stream) = document.resolve(&artwork) else {
            return;
        };
        let mut place = Where::object(id).named("ColorSpace");
        place.page = Some(index);
        let space = document.get_key(&stream.dict, "ColorSpace");
        if let Object::Array(items) = &space {
            let named = items.first().map(|first| document.resolve(first));
            if named.is_some_and(|first| is(&first, b"ICCBased"))
                && let Some(profile) = icc_entry(document, items.get(1))
            {
                self.three_d_icc(profile, place, index, blending);
            }
            return;
        }
        if !is(&space, b"DeviceRGB") {
            return;
        }
        let default =
            DefaultSpace::read(self.default_space(&page.resources, DeviceFamily::Rgb), own);
        if !self.first_time(Observation::Colour(
            index,
            DeviceFamily::Rgb,
            Route::Direct,
            THREE_D_ARTWORK,
            default,
            blending.kind,
        )) {
            return;
        }
        self.survey.colours.push(DeviceColour {
            family: DeviceFamily::Rgb,
            page: index,
            place,
            what: THREE_D_ARTWORK,
            via: Route::Direct,
            default,
            blending: blending.kind,
            only_in_iso_32000_2: true,
        });
    }

    /// A 3D stream's `ICCBased` space, recorded as the selection a page's content makes of one:
    /// on the annotation's page, reached directly, beside the page group's blending profile.
    fn three_d_icc(
        &mut self,
        profile: IccProfile,
        place: Where,
        index: usize,
        blending: &Blending,
    ) {
        let blending_id = blending.profile.as_ref().and_then(|blending| blending.id);
        if !self.first_time(Observation::Icc(
            index,
            THREE_D_ARTWORK,
            Route::Direct,
            profile.id,
            blending_id,
            None,
        )) {
            return;
        }
        self.survey.icc.push(IccSelection {
            page: index,
            place,
            what: THREE_D_ARTWORK,
            via: Route::Direct,
            profile,
            blending: blending.profile.clone(),
            default_cmyk: None,
        });
    }

    /// Whether an annotation's own dictionary puts transparency in the graphics state.
    ///
    /// `BM` always does. `CA` does only where the annotation has no appearance stream, because
    /// ISO 32000-2 §12.5.2, Table 166, says of it:
    ///
    /// > The specified value shall not be used if the annotation has an appearance stream (12.5.5,
    /// > "Appearance streams"); in that case, the appearance stream shall specify any
    /// > transparency.
    ///
    /// and the appearance streams are walked as content of their own below (ADR 2994).
    fn annotation_is_transparent(&self, annotation: &Dictionary) -> bool {
        if blends(self.document, annotation) {
            return true;
        }
        let has_appearance = self
            .document
            .get_key(annotation, "AP")
            .as_dict()
            .is_some_and(|appearances| !self.document.get_key(appearances, "N").is_null());
        !has_appearance && below_one(&self.document.get_key(annotation, "CA"))
    }

    /// One `/AP` entry, which is either the stream itself or a dictionary of appearance states.
    fn appearance(&mut self, entry: &Object, index: usize, state: &State) {
        let id = crate::named(self.document, entry);
        match self.document.resolve(entry) {
            Object::Stream(stream) => {
                self.form(&stream, id, index, 0, state, Via::Appearance, false);
            }
            Object::Dictionary(states) => {
                for (_, one) in states.iter() {
                    let id = crate::named(self.document, one);
                    if let Object::Stream(stream) = self.document.resolve(one) {
                        self.form(&stream, id, index, 0, state, Via::Appearance, false);
                    }
                }
            }
            _ => {}
        }
    }
}
