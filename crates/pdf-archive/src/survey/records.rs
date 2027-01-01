//! Recording an observation, once: a colour, a space or a profile, and the resource lookups that feed them.

use crate::finding::Where;
use crate::repairs;
use pdf_model::content::reader::ContentReader;
use pdf_syntax::{BoundClass, Cut, Name, Object, Site};

use super::{
    BYTES_PER_TOKEN, Context, DeviceColour, DeviceFamily, IccProfile, IccSelection,
    MAX_OBSERVATIONS, MissingInStream, MissingProfile, MissingResource, MovingShow, Observation,
    Route, SpaceKind, Walk, colour_spaces::SELECTED_BY_NAME, device_uses, icc_uses,
    use_without_a_profile,
};

impl Walk<'_> {
    /// Records one device colour space selection at the site the walk is standing on.
    pub(super) fn record_colour(
        &mut self,
        used: (DeviceFamily, Route),
        context: &Context<'_>,
        what: &'static str,
        blending: Option<SpaceKind>,
    ) {
        let place = Where::page(context.page);
        self.push_colour(used, place, context, what, blending);
    }

    /// Every device colour space one named space reaches, recorded at this site.
    pub(super) fn record_space(
        &mut self,
        space: &Object,
        place: &Where,
        context: &Context<'_>,
        what: &'static str,
        blending: Option<SpaceKind>,
        blending_profile: Option<&IccProfile>,
    ) {
        for (profile, via) in icc_uses(self.document, space, context.resources) {
            self.push_icc(profile, via, place.clone(), context, what, blending_profile);
        }
        for used in device_uses(self.document, space, context.resources) {
            self.push_colour(used, place.clone(), context, what, blending);
        }
        if let Some((missing, via)) = use_without_a_profile(self.document, space, context.resources)
        {
            let used = self.survey.without_a_profile.entry(missing).or_default();
            used.elsewhere |= via != Route::Direct || what != SELECTED_BY_NAME;
        }
    }

    /// Counts the operands of a colour set in an `ICCBased` space that leads to no profile.
    pub(super) fn count_operands(&mut self, missing: MissingProfile, numbers: usize) {
        self.survey
            .without_a_profile
            .entry(missing)
            .or_default()
            .operands
            .insert(numbers);
    }

    /// Records one `ICCBased` colour space selection, with the blending profile then in force.
    fn push_icc(
        &mut self,
        profile: IccProfile,
        via: Route,
        place: Where,
        context: &Context<'_>,
        what: &'static str,
        blending: Option<&IccProfile>,
    ) {
        let blending_id = blending.and_then(|blending| blending.id);
        let default_cmyk = context.defaults[DeviceFamily::Cmyk.index()].in_force;
        if !self.first_time(Observation::Icc(
            context.page,
            what,
            via,
            profile.id,
            blending_id,
            default_cmyk,
        )) {
            return;
        }
        let mut place = place.named("ICCBased");
        place.page = Some(context.page);
        self.survey.icc.push(IccSelection {
            page: context.page,
            place,
            what,
            via,
            profile,
            blending: blending.cloned(),
            default_cmyk,
        });
    }

    /// The same, where the caller has a better witness than the page index.
    pub(super) fn push_colour(
        &mut self,
        used: (DeviceFamily, Route),
        place: Where,
        context: &Context<'_>,
        what: &'static str,
        blending: Option<SpaceKind>,
    ) {
        let (family, via) = used;
        let default = context.defaults[family.index()];
        if !self.first_time(Observation::Colour(
            context.page,
            family,
            via,
            what,
            default,
            blending,
        )) {
            return;
        }
        let mut place = place.named(family.name());
        place.page = Some(context.page);
        self.survey.colours.push(DeviceColour {
            family,
            page: context.page,
            place,
            what,
            via,
            default,
            blending,
            only_in_iso_32000_2: false,
        });
    }

    /// Looks one named resource up in the resources in force, recording a miss.
    ///
    /// ISO 32000-2 §7.8.3 makes a resource dictionary a table of subdictionaries keyed by
    /// category, so a name that reaches no entry is a name the content stream referenced and its
    /// resources did not define — which is the whole of ISO 19005-4 section 6.2.2's third sentence.
    pub(super) fn look_up(
        &mut self,
        category: &'static str,
        name: &[u8],
        context: &Context<'_>,
        what: &'static str,
    ) -> Option<Object> {
        // The name was referenced whether or not the resources define it, which is the fact
        // ISO 19005 section 6.2.2's second requirement turns on.
        let mut holder = (None, false);
        if let Some(record) = context.record
            && let Some(opened) = self.survey.streams.get_mut(record)
        {
            opened.referenced = true;
            holder = (opened.object, opened.own_resources);
        }
        let found = self.peek(category, name, context);
        self.note_selection(category, name, found.as_ref());
        if found.is_none() {
            if self.first_time(Observation::MissingIn(
                context.page,
                category,
                name.to_vec(),
                holder.0,
            )) {
                self.survey.missing_in.push(MissingInStream {
                    page: context.page,
                    category,
                    name: name.to_vec(),
                    what,
                    object: holder.0,
                    own_resources: holder.1,
                });
            }
            let printed = String::from_utf8_lossy(name).into_owned();
            if self.first_time(Observation::Missing(
                context.page,
                category,
                printed.clone(),
            )) {
                self.survey.missing.push(MissingResource {
                    page: context.page,
                    category,
                    name: printed,
                    what,
                });
            }
        }
        found
    }

    /// The record of a text-showing operator that ran under a font name nothing defines and did
    /// more than show glyphs, `None` where the name is defined (`doc/adr/2500`).
    pub(super) fn moving_show(&self, name: &[u8], context: &Context<'_>) -> Option<MovingShow> {
        if self.peek("Font", name, context).is_some() {
            return None;
        }
        let object = context
            .record
            .and_then(|record| self.survey.streams.get(record))
            .and_then(|opened| opened.object);
        Some(MovingShow {
            page: context.page,
            name: name.to_vec(),
            object,
        })
    }

    /// Records a show [`Self::moving_show`] described, once for each page, name and stream.
    pub(super) fn record_moving_show(&mut self, show: MovingShow) {
        if self.first_time(Observation::MovingShow(
            show.page,
            show.name.clone(),
            show.object,
        )) {
            self.survey.moving_shows.push(show);
        }
    }

    /// Whether an observation is new, and worth the entry it would cost.
    ///
    /// One already kept is a repeat however full the set is, so only an observation the bound
    /// drops is a cut.
    pub(super) fn first_time(&mut self, observation: Observation) -> bool {
        if self.seen.len() < MAX_OBSERVATIONS {
            return self.seen.insert(observation);
        }
        if !self.seen.contains(&observation) {
            self.stop_short(
                &repairs::SURVEY_OBSERVATIONS,
                Site::WholeFile,
                MAX_OBSERVATIONS,
            );
        }
        false
    }

    /// Records that `bound` cut this walk at `at`, once a bound: a bound reached is reached again
    /// by everything after it, and one site is what a report prints.
    pub(super) fn cut(&mut self, bound: &'static BoundClass, at: Site, limit: usize) {
        if !self.survey.running.cuts.insert(bound.name) {
            return;
        }
        // not a repair: a bound of this crate's own, and a usize past u64 does not exist on any
        // target.
        let limit = u64::try_from(limit).unwrap_or(u64::MAX);
        self.document.record_cut(Cut {
            bound,
            at,
            spent: limit.saturating_add(1),
            limit,
        });
    }

    /// [`Self::cut`] for a bound that left content unread or an observation unkept, so that no
    /// list of the survey is an absence ([`super::Survey::stopped_short`]).
    pub(super) fn stop_short(&mut self, bound: &'static BoundClass, at: Site, limit: usize) {
        self.survey.stopped_short = true;
        self.cut(bound, at, limit);
    }

    /// [`Self::stop_short`] for a bound that left content unread, where a font may show text the
    /// walk never met: so no font's strings are all of what the document shows in it
    /// ([`super::Survey::content_unread`]).
    pub(super) fn leave_unread(&mut self, bound: &'static BoundClass, at: Site, limit: usize) {
        self.survey.content_unread = true;
        self.stop_short(bound, at, limit);
    }

    /// Charges the allowance for the length of the content `reader` has just read, a page's own as
    /// much as a nested stream's: white space and comments are read and hand over no token.
    pub(super) fn charge_length(&mut self, reader: &ContentReader<'_, true>) {
        let length = u64::try_from(reader.offset() / BYTES_PER_TOKEN).unwrap_or(u64::MAX);
        self.budget = self.budget.saturating_sub(length);
    }

    /// One named resource as the resources in force define it, with no side effect.
    ///
    /// [`Walk::look_up`] is this plus the two facts ISO 19005 section 6.2.2 reads — that the
    /// stream referenced a name, and that the name reached nothing — and the `Tf` record above
    /// wants the entry without either.
    ///
    /// An entry whose value is null, written so or as a reference to an object the file does
    /// not define, defines nothing. ISO 32000-2 §7.3.9:
    ///
    /// > An indirect object reference (see 7.3.10, "Indirect objects") to a nonexistent object
    /// > shall be treated the same as a null object. Specifying the null object as the value of
    /// > a dictionary entry (7.3.7, "Dictionary objects") shall be equivalent to omitting the
    /// > entry entirely.
    ///
    /// So the value is resolved before it counts as found, and the entry is returned as the
    /// file wrote it, the reference kept, for the caller that follows it (`doc/adr/2550`).
    pub(super) fn peek(
        &self,
        category: &'static str,
        name: &[u8],
        context: &Context<'_>,
    ) -> Option<Object> {
        let name = Name::new(name.to_vec());
        // A category table written directly is read where it stands. `get_key` hands back an
        // owned copy of it, and a copy of a table of n names for each of n lookups makes a walk
        // quadratic in the table (`doc/adr/2500`).
        let entry = if let Some(Object::Dictionary(table)) = context.resources.get(category) {
            table.get_by_name(&name).cloned()
        } else {
            let table = self.document.get_key(context.resources, category);
            table
                .as_dict()
                .and_then(|table| table.get_by_name(&name))
                .cloned()
        }?;
        (!self.document.resolve(&entry).is_null()).then_some(entry)
    }

    /// Tells the ledger what a lookup found, where [`super::Survey::ledgered`] asked.
    pub(super) fn note_selection(
        &mut self,
        category: &'static str,
        name: &[u8],
        found: Option<&Object>,
    ) {
        if let Some(ledger) = &mut self.ledger {
            ledger.select(category, name, found);
        }
    }
}
