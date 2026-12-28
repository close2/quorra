//! What a requirement found, and where.
//!
//! A verdict that says only *failed* sends its reader back into the document to discover
//! where — so every failure carries a witness: the object, the page, or the name that made it
//! one. That is the same discipline `tools/conformance` applies to this project's own claims,
//! and the reason `doc/rfc/0006` argues the validator is the larger part of the value.

use std::collections::BTreeSet;
use std::sync::Arc;

use pdf_syntax::ObjectId;

/// Where in a document a requirement failed.
///
/// `None` in every field is a legitimate witness for a rule about the file as a whole — the
/// header's bytes, the trailer's keys — and says so rather than inventing a location.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Where {
    /// The object the failure is in, where it is in one.
    pub object: Option<ObjectId>,
    /// The zero-based page index, where the failure belongs to a page.
    pub page: Option<usize>,
    /// The name of the offending entry, filter, font or colourant.
    pub name: Option<String>,
    /// The object whose number [`Self::name`] ends in, where it speaks of one that is not the place
    /// itself, so that a copy with numbers of its own can say its number ([`Where::renumbered`]).
    pub(crate) spoken_of: Option<ObjectId>,
}

impl Where {
    /// The whole file, for a rule about its shape rather than its contents.
    #[must_use]
    pub const fn file() -> Self {
        Self {
            object: None,
            page: None,
            name: None,
            spoken_of: None,
        }
    }

    /// One object.
    #[must_use]
    pub const fn object(id: ObjectId) -> Self {
        Self {
            object: Some(id),
            page: None,
            name: None,
            spoken_of: None,
        }
    }

    /// One page, by zero-based index.
    #[must_use]
    pub const fn page(index: usize) -> Self {
        Self {
            object: None,
            page: Some(index),
            name: None,
            spoken_of: None,
        }
    }

    /// The same place, with the name of what was wrong there.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self.spoken_of = None;
        self
    }

    /// The same place, with `words` and the number of the object they speak of: a group an array
    /// leaves out, or the holder of a font that is no object of its own.
    #[must_use]
    pub fn speaking_of(mut self, words: &str, id: ObjectId) -> Self {
        self.name = Some(format!("{words}{}", in_words(id)));
        self.spoken_of = Some(id);
        self
    }

    /// This place in a copy of the document whose numbers `number_of` gives, or the object it names
    /// that the copy does not hold.
    fn renumbered(
        &self,
        number_of: &impl Fn(ObjectId) -> Option<ObjectId>,
    ) -> Result<Self, ObjectId> {
        let mut place = self.clone();
        if let Some(id) = self.object {
            place.object = Some(number_of(id).ok_or(id)?);
        }
        if let Some(id) = self.spoken_of {
            let there = number_of(id).ok_or(id)?;
            // not a repair: `speaking_of` alone sets the object, and it ends the name in these words.
            let name = self.name.as_deref().unwrap_or_default();
            let words = name.strip_suffix(&in_words(id)).unwrap_or(name);
            place = place.speaking_of(words, there);
        }
        Ok(place)
    }
}

/// An object as a place's name states it.
fn in_words(id: ObjectId) -> String {
    format!("object {} {}", id.number, id.generation)
}

/// One place a requirement was not met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Where it was found.
    pub place: Where,
    /// What was wrong, in one sentence a person can act on.
    pub what: String,
    /// Where the rest of the PDF world tolerates it, as the check that found it argued — evidence
    /// about the ecosystem, never a reading of the standard ([`crate::tolerance`], ADR 7509).
    pub tolerated: Option<crate::tolerance::Tolerance>,
}

/// What one requirement's predicate found, and how much of it was kept.
///
/// # The bound, and why it is reported rather than applied in silence
///
/// A hostile or merely enormous document can fail one requirement on every object it has, and
/// a report holding a million findings is not a report. So a predicate's findings are capped —
/// and the cap is *announced*, because "this requirement failed 12 times" and "this requirement
/// failed at least 12 times and we stopped counting" are different facts about the document,
/// and only the second one tells the reader the list in front of them is a prefix.
#[derive(Debug, Clone, Default)]
pub struct Findings {
    kept: Vec<Finding>,
    seen: usize,
    /// How many of those named an object, past the bound as well as inside it.
    objects: usize,
    /// Every distinct object those named, past `MAX_KEPT` as well as inside it.
    named: Named,
    /// Objects ISO 19005 section 6.2.2's exemption puts outside this requirement's population.
    exempt: Option<Arc<BTreeSet<ObjectId>>>,
    /// Every distinct note the predicate owed the verdict, in the order first stated.
    notes: Vec<crate::errata::Note>,
}

/// How many places one requirement reports before it starts counting instead.
const MAX_KEPT: usize = 32;

/// How many distinct objects one requirement's [`Named`] holds before it says it was cut short.
///
/// A remedy rewrites every object a failed requirement names (trap 289: a remedy that walked the
/// thirty-two places a report keeps restated thirty-two of a hundred and fourteen and wrote a
/// file failing the row it answered), so the set is kept past `MAX_KEPT`. It is bounded
/// because a hostile file can fail one requirement at every object it has: 4096 identifiers of
/// eight bytes each, in a tree, is a few hundred kilobytes for one requirement, and past it the
/// remedy is told the list is incomplete rather than handed a prefix.
pub const MAX_NAMED: usize = 4096;

/// How many bytes of entry names one requirement's [`Named::places`] holds before it is cut short.
///
/// A place's name can be a producer's string — a font's or a colourant's — so [`MAX_NAMED`]
/// places alone do not bound the set: four thousand names of a megabyte each are four gigabytes
/// for one requirement. A mebibyte of names is far past any place list a remedy reads (the
/// names it acts on are a dictionary's keys) and is the bound of its own the lifted cap needs
/// (trap 305).
pub const MAX_PLACE_NAME_BYTES: usize = 1 << 20;

/// Every distinct object and every distinct place one requirement's findings named, and whether
/// any place named no object.
///
/// What a remedy iterates where [`Findings::kept`] would hand it a prefix. The object set stops
/// growing at [`MAX_NAMED`] objects and then says so through [`Self::cut_short`]; the place list
/// stops at [`MAX_NAMED`] places or [`MAX_PLACE_NAME_BYTES`] of their names and says so through
/// [`Self::places_cut_short`]. A caller reading either after it was cut short has a prefix again
/// and refuses by name rather than half-remedy.
///
/// The places are what a remedy needs where the object is not the whole of the place — a page and
/// the boundary entry it failed at, a file specification and the `/EF` key under which the
/// failing stream sits — and they are kept in the order they were first found, so that a remedy
/// over them does its work in the order a remedy over [`Findings::kept`] did.
///
/// A place that names no object is in a page, in the trailer or in the file as a whole
/// ([`Self::elsewhere`]). One whose object a copy of the document does not hold is neither that nor an
/// object of the copy, and is kept apart ([`Self::left_out`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Named {
    objects: BTreeSet<ObjectId>,
    cut_short: bool,
    elsewhere: bool,
    places: Vec<Where>,
    distinct: BTreeSet<Where>,
    name_bytes: usize,
    places_cut_short: bool,
    left_out: BTreeSet<ObjectId>,
}

impl Named {
    /// The objects named, in identifier order.
    #[must_use]
    pub const fn objects(&self) -> &BTreeSet<ObjectId> {
        &self.objects
    }

    /// Whether an object past [`MAX_NAMED`] distinct ones was named and is not in the set.
    #[must_use]
    pub const fn cut_short(&self) -> bool {
        self.cut_short
    }

    /// Whether a place named no object: a page, a content stream's operator or the file.
    #[must_use]
    pub const fn elsewhere(&self) -> bool {
        self.elsewhere
    }

    /// Every distinct place named, in the order each was first found.
    #[must_use]
    pub fn places(&self) -> &[Where] {
        &self.places
    }

    /// Whether a place past [`MAX_NAMED`] distinct ones, or past [`MAX_PLACE_NAME_BYTES`] of
    /// their names, was found and is not in [`Self::places`].
    #[must_use]
    pub const fn places_cut_short(&self) -> bool {
        self.places_cut_short
    }

    /// The objects of the document read that a place named and the copy these lists were written for
    /// does not hold, by the numbers the document read gives them ([`crate::Judgement::renumbered`]).
    /// Empty for a judgement of the document itself.
    #[must_use]
    pub const fn left_out(&self) -> &BTreeSet<ObjectId> {
        &self.left_out
    }

    /// Whether every place named was at an object the copy does not hold, by lists that are whole.
    pub(crate) fn is_left_out(&self) -> bool {
        !self.left_out.is_empty()
            && self.places.is_empty()
            && self.objects.is_empty()
            && !self.elsewhere
            && !self.is_a_prefix()
    }

    /// Both lists in the numbers `number_of` gives, each place of an object it has none for taken out
    /// of them and kept in [`Self::left_out`]. A list that was a prefix stays one.
    ///
    /// For [`crate::Judgement::renumbered`] alone, which translates the places of the outcome with them.
    pub(crate) fn renumbered(&self, number_of: &impl Fn(ObjectId) -> Option<ObjectId>) -> Self {
        let mut out = Self {
            left_out: self.left_out.clone(),
            ..Self::default()
        };
        for place in &self.places {
            match place.renumbered(number_of) {
                Ok(place) => out.record(&place),
                Err(id) => {
                    out.left_out.insert(id);
                }
            }
        }
        // Past the places' own bound an object, or a place with none, is known by these alone.
        if self.places_cut_short {
            for &id in &self.objects {
                match number_of(id) {
                    Some(there) => out.objects.insert(there),
                    None => out.left_out.insert(id),
                };
            }
            out.elsewhere |= self.elsewhere;
        }
        out.cut_short |= self.cut_short;
        out.places_cut_short |= self.places_cut_short;
        out
    }

    /// Whether either list is a prefix of what was named.
    pub(crate) const fn is_a_prefix(&self) -> bool {
        self.cut_short || self.places_cut_short
    }

    /// Takes the lists for the whole of what was named: [`crate::Report::as_far_as_named`].
    pub(crate) const fn take_as_whole(&mut self) {
        self.cut_short = false;
        self.places_cut_short = false;
    }

    fn record(&mut self, place: &Where) {
        match place.object {
            Some(id) if self.objects.len() < MAX_NAMED || self.objects.contains(&id) => {
                self.objects.insert(id);
            }
            Some(_) => self.cut_short = true,
            None => self.elsewhere = true,
        }
        if self.places_cut_short || self.distinct.contains(place) {
            return;
        }
        let name_bytes = place.name.as_ref().map_or(0, String::len);
        if self.places.len() >= MAX_NAMED
            || self.name_bytes.saturating_add(name_bytes) > MAX_PLACE_NAME_BYTES
        {
            self.places_cut_short = true;
            return;
        }
        self.name_bytes = self.name_bytes.saturating_add(name_bytes);
        self.distinct.insert(place.clone());
        self.places.push(place.clone());
    }
}

impl Findings {
    /// The same, for a requirement section 6.2.2's exemption narrows.
    ///
    /// **A narrowing of the population, not a filter over the findings**, and the difference is
    /// [`Self::truncated`]: a report keeps the first `MAX_KEPT` places and counts the rest, so
    /// a filter applied afterwards could only ever see a prefix and would have to guess about
    /// everything past it. An exempt object dropped here is never *seen*, which is what the
    /// clause says — the resource is not used for rendering, so the requirement has nothing to
    /// be met or failed about there.
    ///
    /// Only a finding that names an object is dropped. A requirement that reports a page or the
    /// file for a fault whose subject is an exempt object keeps its finding, which over-reports
    /// rather than under-reports — the direction `doc/todo/62` section 3 argues every unit of
    /// risk in this work lies against.
    #[must_use]
    pub fn exempting(exempt: Arc<BTreeSet<ObjectId>>) -> Self {
        Self {
            kept: Vec::new(),
            seen: 0,
            objects: 0,
            named: Named::default(),
            exempt: Some(exempt),
            notes: Vec::new(),
        }
    }

    /// States a note the verdict carries whatever it is, met or failed (ADR 3605).
    ///
    /// Said once however many places owe it, because the note is about the rule's reading and
    /// not about a place: a document with forty such fonts is told the same sentence once.
    pub fn note(&mut self, note: crate::errata::Note) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    /// The notes stated, in the order first stated.
    #[must_use]
    pub fn notes(&self) -> &[crate::errata::Note] {
        &self.notes
    }

    /// Records a place the requirement was not met.
    pub fn record(&mut self, place: Where, what: impl Into<String>) {
        self.record_with(place, what.into(), None);
    }

    /// Records a place the requirement was not met, with the ecosystem's tolerance of it.
    ///
    /// The requirement still fails: the tolerance is said beside the finding, and the verdict does
    /// not read it ([`crate::tolerance`], ADR 7509).
    pub fn record_tolerated(
        &mut self,
        place: Where,
        what: impl Into<String>,
        tolerated: crate::tolerance::Tolerance,
    ) {
        self.record_with(place, what.into(), Some(tolerated));
    }

    fn record_with(
        &mut self,
        place: Where,
        what: String,
        tolerated: Option<crate::tolerance::Tolerance>,
    ) {
        if let Some(exempt) = self.exempt.as_ref()
            && place.object.is_some_and(|id| exempt.contains(&id))
        {
            return;
        }
        self.seen = self.seen.saturating_add(1);
        if place.object.is_some() {
            self.objects = self.objects.saturating_add(1);
        }
        self.named.record(&place);
        if self.kept.len() < MAX_KEPT {
            self.kept.push(Finding {
                place,
                what,
                tolerated,
            });
        }
    }

    /// The places kept, in the order they were found.
    #[must_use]
    pub fn kept(&self) -> &[Finding] {
        &self.kept
    }

    /// Every distinct object the places named, past the bound on places as well as inside it.
    #[must_use]
    pub const fn named(&self) -> &Named {
        &self.named
    }

    /// How many places the requirement was not met, including those past the bound.
    #[must_use]
    pub const fn seen(&self) -> usize {
        self.seen
    }

    /// Whether any place this requirement reported names an object.
    ///
    /// **What makes the unreferenced-resource exemption affordable.** `crate::check` narrows a
    /// failing requirement's population by running its predicate a second time against
    /// [`Self::exempting`], and a requirement whose places are pages or the file itself can have
    /// nothing withdrawn — [`Self::exempting`] drops a finding by its object and by nothing else.
    /// Asking this first skips the second run for every such row. It counts past the bound as
    /// well as inside it, because the answer has to be about what the predicate *found* rather
    /// than about the prefix a report keeps.
    ///
    /// The measurement that put it here: a full PDF/A-4 report over ISO 32000-2's own
    /// specification, whose dearest failing requirement reports a place per page over 1023 pages
    /// and names no object at any of them.
    #[must_use]
    pub const fn named_an_object(&self) -> bool {
        self.objects > 0
    }

    /// Whether the list is a prefix of what was found rather than the whole of it.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.seen > MAX_KEPT
    }

    /// Whether the requirement was met.
    #[must_use]
    pub const fn met(&self) -> bool {
        self.seen == 0
    }
}

impl Finding {
    /// This finding in a copy of the document whose numbers `number_of` gives; `None` where the copy
    /// does not hold an object its place names.
    pub(crate) fn renumbered(
        &self,
        number_of: &impl Fn(ObjectId) -> Option<ObjectId>,
    ) -> Option<Self> {
        Some(Self {
            place: self.place.renumbered(number_of).ok()?,
            ..self.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Findings, MAX_NAMED, MAX_PLACE_NAME_BYTES, Named, Where};
    use pdf_syntax::ObjectId;

    fn id(number: usize) -> ObjectId {
        ObjectId::new(u32::try_from(number).expect("a small object number"), 0)
    }

    #[test]
    fn every_object_named_is_kept_past_the_places_and_up_to_its_own_bound() {
        // Trap 289: a remedy over the kept places restated 32 of 114 objects. The set holds
        // all 114, and at MAX_NAMED distinct objects it is still whole.
        let mut findings = Findings::default();
        for number in 1..=114 {
            findings.record(Where::object(id(number)), "wrong");
        }
        assert_eq!(findings.kept().len(), 32);
        assert_eq!(findings.named().objects().len(), 114);
        assert!(!findings.named().cut_short() && !findings.named().elsewhere());

        let mut at_the_bound = Findings::default();
        for number in 1..=MAX_NAMED {
            at_the_bound.record(Where::object(id(number)), "wrong");
        }
        // An object already held is named again past the bound without cutting the set short.
        at_the_bound.record(Where::object(id(1)), "wrong again");
        assert_eq!(at_the_bound.named().objects().len(), MAX_NAMED);
        assert!(!at_the_bound.named().cut_short());

        at_the_bound.record(Where::object(id(MAX_NAMED + 1)), "one more");
        assert_eq!(at_the_bound.named().objects().len(), MAX_NAMED);
        assert!(
            at_the_bound.named().cut_short(),
            "the set says it is a prefix"
        );
    }

    #[test]
    fn every_distinct_place_is_kept_in_the_order_found_up_to_its_own_bounds() {
        // A page and the entry it failed at: the place, not its object, is the population.
        let mut findings = Findings::default();
        for page in 0..40 {
            findings.record(Where::page(page).named("BleedBox"), "too small");
            findings.record(Where::page(page).named("BleedBox"), "reported twice");
            findings.record(Where::page(page).named("TrimBox"), "too small");
        }
        assert_eq!(findings.kept().len(), 32);
        let places = findings.named().places();
        assert_eq!(places.len(), 80);
        assert_eq!(places[0], Where::page(0).named("BleedBox"));
        assert_eq!(places[1], Where::page(0).named("TrimBox"));
        assert_eq!(places[79], Where::page(39).named("TrimBox"));
        assert!(!findings.named().places_cut_short());

        let mut at_the_bound = Findings::default();
        for page in 0..MAX_NAMED {
            at_the_bound.record(Where::page(page), "wrong");
        }
        at_the_bound.record(Where::page(0), "a place already held");
        assert_eq!(at_the_bound.named().places().len(), MAX_NAMED);
        assert!(!at_the_bound.named().places_cut_short());
        at_the_bound.record(Where::page(MAX_NAMED), "one more");
        assert_eq!(at_the_bound.named().places().len(), MAX_NAMED);
        assert!(at_the_bound.named().places_cut_short());

        // The names' bytes are a bound of their own: a producer's string can be long.
        let mut by_bytes = Findings::default();
        let long = "N".repeat(MAX_PLACE_NAME_BYTES / 2);
        by_bytes.record(Where::page(0).named(long.clone()), "wrong");
        by_bytes.record(Where::page(1).named(long.clone()), "wrong");
        assert!(!by_bytes.named().places_cut_short());
        by_bytes.record(Where::page(2).named("N"), "one byte past");
        assert_eq!(by_bytes.named().places().len(), 2);
        assert!(by_bytes.named().places_cut_short());
    }

    #[test]
    fn a_place_past_the_kept_ones_that_names_no_object_is_still_seen() {
        let mut findings = Findings::default();
        for number in 1..=40 {
            findings.record(Where::object(id(number)), "wrong");
        }
        findings.record(Where::page(0), "in a content stream");
        assert!(
            findings
                .kept()
                .iter()
                .all(|kept| kept.place.object.is_some())
        );
        assert!(findings.named().elsewhere());
    }

    /// Every list of [`Named`] says what a copy's own numbers make of it, and a place of an object the
    /// copy does not hold is not one that names no object.
    #[test]
    fn a_copy_s_numbers_reach_every_list_and_what_it_leaves_out_is_kept_apart() {
        // Even objects are held, under half their number.
        let half = |id: ObjectId| {
            (id.number.is_multiple_of(2)).then(|| ObjectId::new(id.number / 2, id.generation))
        };
        let of = |places: Vec<Where>| {
            let mut findings = Findings::default();
            for place in places {
                findings.record(place, "wrong");
            }
            findings.named().renumbered(&half)
        };
        let group = |number| Where::file().speaking_of("the group ", id(number));
        assert_eq!(group(8).name.as_deref(), Some("the group object 8 0"));
        let named = of(vec![
            Where::object(id(8)).named("Lang"),
            Where::object(id(7)),
            Where::page(2),
            group(6),
            group(5),
        ]);
        assert_eq!(Vec::from_iter(named.objects()), [&id(4)]);
        assert_eq!(
            named.places(),
            [Where::object(id(4)).named("Lang"), Where::page(2), group(3)]
        );
        assert_eq!(Vec::from_iter(named.left_out()), [&id(5), &id(7)]);
        assert!(named.elsewhere() && !named.is_left_out());

        // Nothing but what the copy leaves out, which is no place without an object.
        let gone = of(vec![Where::object(id(7)), group(5)]);
        assert!(gone.is_left_out() && !gone.elsewhere());
        assert!(!of(vec![Where::file()]).is_left_out());
        assert!(!Named::default().is_left_out());

        // A list that was a prefix is one still, and the objects past the places are translated.
        let long = "N".repeat(MAX_PLACE_NAME_BYTES);
        let cut = of(vec![
            Where::object(id(3)).named(long),
            Where::object(id(5)).named("N"),
            Where::object(id(10)).named("N"),
            Where::page(0).named("N"),
        ]);
        assert!(cut.places_cut_short() && cut.elsewhere() && !cut.is_left_out());
        assert_eq!(Vec::from_iter(cut.objects()), [&id(5)]);
        assert_eq!(Vec::from_iter(cut.left_out()), [&id(3), &id(5)]);
    }

    #[test]
    fn a_requirement_nothing_reported_is_met() {
        let findings = Findings::default();
        assert!(findings.met());
        assert!(!findings.truncated());
        assert_eq!(findings.seen(), 0);
    }

    #[test]
    fn past_the_bound_the_count_keeps_going_and_says_so() {
        let mut findings = Findings::default();
        for index in 0..100 {
            findings.record(Where::page(index), "wrong");
        }
        assert!(!findings.met());
        assert_eq!(
            findings.seen(),
            100,
            "the count is of what the document did"
        );
        assert_eq!(
            findings.kept().len(),
            32,
            "the list is of what a report can hold"
        );
        assert!(
            findings.truncated(),
            "and the difference between them is announced"
        );
    }
}
