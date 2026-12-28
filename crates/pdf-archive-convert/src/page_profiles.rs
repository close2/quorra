//! What becomes of the destination profiles pages' own output intents name (ADR 10510).
//!
//! ISO 19005-4 section 6.2.3 lets a page state an `OutputIntents` array of its own and holds it to
//! the rules of the catalog's. A profile the clause does not admit under any header is replaced, and
//! this module answers for it as [`super::rejected_destination`] does for the catalog's:
//!
//! - **What is written in its place is an object of its own**, which the page's intents then name.
//!   The producer's object keeps the producer's bytes: a colour space of the page, or another
//!   profile's `/Alternate`, may name it too, and its colours are not the intent's to move
//!   (ADR 10694).
//! - **The profile written** is the operator's where it is of the colour family the page needs, and
//!   otherwise the one this program ships; the report says which.
//! - **The producer's profile becomes the page's default colour space** where it drew a colour of
//!   the page and ISO 32000-2 §8.6.5.5 admits it in an `ICCBased` one, so that each colour is drawn
//!   as before (ADR 10695). That takes a resource dictionary no page under another profile reads,
//!   and otherwise the colours move, which is the loss `destination-profile-replaced`.
//! - **The loss is asked of the pages the profile drew**, and of no other.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_archive::survey::{DeviceFamily, SpaceKind, Survey};
use pdf_model::Page;
use pdf_model::icc::Identification;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::decision::{Because, Loss, Losses};
use super::destination::{OnAPage, on_a_page};
use super::prepare::{
    ASSUMED_INKS, SRGB, Spare, admitted_family, output_intent_entries, profile_stream,
};
use super::rejected_destination::DefaultSpace;
use super::rewrite::DefaultSites;

/// Why a page's profile is not replaced where no object can be numbered for the one in its place.
const NO_SPARE_OBJECT: &str = "no free object number is left for the profile a page's own output \
     intent is to name in place of one ISO 19005-4 section 6.2.3 does not admit";

/// Why a page's array is not corrected where the page is no object.
const PAGE_NOT_AN_OBJECT: &str = "a page whose own output intent names a profile ISO 19005-4 \
     section 6.2.3 does not admit is written inside its parent's Kids array rather than as an \
     object, so there is no object its corrected OutputIntents array can be written in";

/// How many objects the walks that place the kept profiles visit, all pages together.
const MOST_PLACED: usize = 1 << 20;

/// What the conversion does around the page's profiles, which decides where a default may go.
#[derive(Debug, Clone, Copy)]
pub(super) struct Around<'a> {
    /// The profile the operator named, where one was.
    pub(super) named: Option<&'a [u8]>,
    /// Whether another rewrite writes resource dictionaries into forms that state none.
    pub(super) gives_resources: bool,
    /// Whether every page can be given a resource dictionary of its own.
    pub(super) copies_fit: bool,
}

/// The output intents that pages' own `OutputIntents` arrays point at one shared profile, and the
/// profiles written for them.
///
/// ISO 19005-4 section 6.2.3.
#[derive(Debug, Default)]
pub(super) struct PageProfiles {
    /// Each output intent object whose `/DestOutputProfile` is repointed, and the profile object
    /// it names afterwards, in the source's numbering.
    pub(super) at: BTreeMap<ObjectId, ObjectId>,
    /// Each page whose array holds an entry written directly inside it that had to change, and the
    /// array corrected: such an entry has no object of its own for the new value to go in.
    pub(super) arrays: BTreeMap<ObjectId, Vec<Object>>,
    /// Each profile object a page's array names whose header misstates it, and the stream written
    /// there: the same profile, its header saying what it is (`super::destination`, ADR 10510).
    pub(super) restated: BTreeMap<ObjectId, Object>,
    /// The objects written for the profiles replaced, in the source's numbering.
    pub(super) written: BTreeMap<ObjectId, Object>,
    /// The profiles the clause admits under no header, by their objects.
    rejected: BTreeMap<ObjectId, Rejected>,
    /// The profile written in place of those of each colour family.
    replacements: BTreeMap<DeviceFamily, Replacement>,
    /// Each default colour space a replaced profile is kept as, and where it is written.
    kept: Vec<(DefaultSpace, DefaultSites)>,
    /// Which of [`Self::kept`] is written at an object.
    holders: BTreeMap<ObjectId, usize>,
}

/// A profile a page's own intent names and stops naming.
#[derive(Debug)]
struct Rejected {
    /// The colour family it is replaced in.
    family: DeviceFamily,
    /// The colour family this reader drew through it, where it could read it.
    drew: Option<DeviceFamily>,
    /// Its bytes, where they decode.
    profile: Option<Arc<[u8]>>,
    /// What the report calls it.
    named: String,
    /// The first page whose intent names it.
    page: usize,
    /// The pages it was drawn through on, or would have been could it be read.
    drawn_on: BTreeSet<usize>,
    /// The entry of [`PageProfiles::kept`] it is.
    kept: Option<usize>,
    /// Whether a colour of [`Self::drawn_on`] is drawn otherwise after the conversion.
    moves: bool,
}

/// The rejected profiles of the same bytes, and where the default colour space they are is written.
#[derive(Debug, Default)]
struct Kept {
    /// Their objects.
    rejected: Vec<ObjectId>,
    /// The pages they drew.
    drawn_on: BTreeSet<usize>,
    /// Where the default is written for those pages.
    sites: DefaultSites,
}

/// A profile written for the pages' intents.
#[derive(Debug)]
struct Replacement {
    /// The object it is written at.
    at: ObjectId,
    /// Its colour family.
    family: DeviceFamily,
    /// Whether it is the one this reader draws the family by where a file states none.
    assumed: bool,
    /// What the report says of it.
    said: String,
}

impl Replacement {
    /// The profile that stands for `family`: `named` where it can, and the shipped one otherwise.
    /// A PDF/A output intent of any family licenses `DeviceGray`, so a grey slot takes an RGB one.
    fn of(family: DeviceFamily, named: Option<&[u8]>, at: ObjectId) -> (Self, Object) {
        let stated = named.and_then(|bytes| Some((bytes, Identification::read(bytes)?)));
        let fits = stated.filter(|(bytes, stated)| {
            pdf_archive::icc_version_tag_shortfall(bytes).is_none()
                && admitted_family(stated).is_some_and(|of| {
                    of == family || (family == DeviceFamily::Gray && of == DeviceFamily::Rgb)
                })
        });
        if let Some((bytes, stated)) = fits {
            let of = admitted_family(&stated).unwrap_or(family);
            let said = format!(
                "the profile{} named with --output-intent-profile",
                description(Some(&stated))
            );
            let replacement = Self {
                at,
                family: of,
                assumed: false,
                said,
            };
            return (replacement, profile_stream(bytes, of));
        }
        let (bytes, of) = match family {
            DeviceFamily::Cmyk => (ASSUMED_INKS, DeviceFamily::Cmyk),
            DeviceFamily::Rgb | DeviceFamily::Gray => (SRGB, DeviceFamily::Rgb),
        };
        let mut said = format!(
            "this program's own profile{}",
            description(Identification::read(bytes).as_ref())
        );
        if named.is_some() {
            said.push_str(
                " (the one named with --output-intent-profile is not an output or a monitor \
                 profile of the colour family these pages need)",
            );
        }
        let replacement = Self {
            at,
            family: of,
            assumed: true,
            said,
        };
        (replacement, profile_stream(bytes, of))
    }
}

/// A profile's own description, quoted after a space, or nothing where it states none.
fn description(stated: Option<&Identification>) -> String {
    stated
        .and_then(|stated| stated.description.as_ref())
        .map_or_else(String::new, |name| format!(" {name:?}"))
}

impl PageProfiles {
    /// What bringing the pages' arrays to the clause costs.
    pub(super) fn losses(&self) -> Losses {
        if self.rejected.values().any(|rejected| rejected.moves) {
            Losses::one(Loss::DestinationProfileReplaced)
        } else {
            Losses::default()
        }
    }

    /// The default colour space written at the object `id`, and the sites it is one of.
    pub(super) fn default_at(&self, id: ObjectId) -> Option<&(DefaultSpace, DefaultSites)> {
        self.kept.get(*self.holders.get(&id)?)
    }

    /// Settles what becomes of the profile `id`, which an output intent of the page at `index` names
    /// and which is held to `valid`.
    pub(super) fn answer(
        &mut self,
        document: &Document,
        id: ObjectId,
        valid: bool,
        index: usize,
    ) -> Result<(), Because> {
        let Object::Stream(stream) = document.get(id) else {
            return Ok(());
        };
        if self.restated.contains_key(&id) || self.rejected.contains_key(&id) {
            return Ok(());
        }
        match on_a_page(document, &stream, valid)? {
            OnAPage::Kept => {}
            OnAPage::Restated(written) => {
                self.restated.insert(id, written);
            }
            OnAPage::Replaced { family } => {
                let profile = document.decoded_stream_data(&stream);
                let read = profile.as_deref().and_then(pdf_model::icc::Profile::parse);
                self.rejected.insert(
                    id,
                    Rejected {
                        family,
                        drew: read.map(|read| match read.channels() {
                            1 => DeviceFamily::Gray,
                            4 => DeviceFamily::Cmyk,
                            _ => DeviceFamily::Rgb,
                        }),
                        named: description(
                            profile.as_deref().and_then(Identification::read).as_ref(),
                        ),
                        profile,
                        page: index,
                        drawn_on: BTreeSet::new(),
                        kept: None,
                        moves: false,
                    },
                );
            }
        }
        Ok(())
    }

    /// Writes a profile in place of each rejected one, at an object of its own, and points every
    /// intent of a page that named one at it. A document with none is left as it is.
    ///
    /// # Errors
    ///
    /// No object number is left, or an entry written inside a page's array is to change and the page
    /// is no object.
    pub(super) fn replace(
        &mut self,
        document: &Document,
        pages: &[Option<Page>],
        survey: Option<&Survey>,
        around: Around<'_>,
        spare: &mut Spare,
    ) -> Result<(), Because> {
        if self.rejected.is_empty() {
            return Ok(());
        }
        let families: BTreeSet<DeviceFamily> = self
            .rejected
            .values()
            .map(|rejected| rejected.family)
            .collect();
        for family in families {
            let at = spare
                .take(document)
                .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
            let (replacement, stream) = Replacement::of(family, around.named, at);
            self.written.insert(at, stream);
            self.replacements.insert(family, replacement);
        }
        for (index, page) in pages.iter().enumerate() {
            let Some(page) = page else { continue };
            self.repoint(document, page)?;
            if let Some(through) = self.drawn_through(document, page)
                && let Some(rejected) = self.rejected.get_mut(&through)
            {
                rejected.drawn_on.insert(index);
            }
        }
        self.keep(document, pages, survey, around, spare);
        for rejected in self.rejected.values_mut() {
            let Some(written) = self.replacements.get(&rejected.family) else {
                continue;
            };
            rejected.moves = rejected
                .drawn_on
                .iter()
                .any(|page| moves(survey, *page, rejected, written));
        }
        Ok(())
    }

    /// Points the entries of `page`'s own array that name a rejected profile at the one written.
    fn repoint(&mut self, document: &Document, page: &Page) -> Result<(), Because> {
        let mut entries = output_intent_entries(document, &page.dict);
        let mut corrected = false;
        for entry in &mut entries {
            let Some(written) = named_by(document, entry)
                .and_then(|id| self.rejected.get(&id))
                .and_then(|rejected| self.replacements.get(&rejected.family))
                .map(|written| written.at)
            else {
                continue;
            };
            if let Some(intent) = entry.as_reference() {
                self.at.insert(intent, written);
            } else if let Object::Dictionary(dict) = entry {
                dict.insert(
                    Name::new(&b"DestOutputProfile"[..]),
                    Object::Reference(written),
                );
                corrected = true;
            }
        }
        if corrected {
            let id = page.id.ok_or(Because::NotBuiltYet(PAGE_NOT_AN_OBJECT))?;
            self.arrays.insert(id, entries);
        }
        Ok(())
    }

    /// The rejected profile `page` is drawn through, or whose place the page is drawn through
    /// afterwards: that of the first usable entry of its own array, or of the catalog's where the
    /// page states no intent, as this reader chooses (ISO 32000-2 §14.11.5).
    fn drawn_through(&self, document: &Document, page: &Page) -> Option<ObjectId> {
        let own = output_intent_entries(document, &page.dict);
        let states_one = own
            .iter()
            .any(|entry| document.resolve(entry).as_dict().is_some());
        let entries = if states_one {
            own
        } else {
            output_intent_entries(document, document.catalog().ok().as_ref()?)
        };
        let mut unread = None;
        for id in entries.iter().filter_map(|entry| named_by(document, entry)) {
            // One the clause admits is one this reader draws through.
            let rejected = self.rejected.get(&id)?;
            if rejected.drew.is_some() {
                return Some(id);
            }
            unread = unread.or(Some(id));
        }
        unread
    }

    /// Keeps each rejected profile that drew a colour as the default colour space of the pages it
    /// drew, where it can be one there.
    fn keep(
        &mut self,
        document: &Document,
        pages: &[Option<Page>],
        survey: Option<&Survey>,
        around: Around<'_>,
        spare: &mut Spare,
    ) {
        let (Some(survey), true) = (survey, around.copies_fit) else {
            return;
        };
        if survey.stopped_short() {
            return;
        }
        // Copies of one profile are one default colour space.
        let mut alike: BTreeMap<(DeviceFamily, Arc<[u8]>), Kept> = BTreeMap::new();
        for (id, rejected) in &self.rejected {
            if let Some(profile) = rejected.profile.clone()
                && rejected.may_be_a_default(survey)
            {
                let of = alike.entry((rejected.family, profile)).or_default();
                of.rejected.push(*id);
                of.drawn_on.extend(&rejected.drawn_on);
            }
        }
        let mut placed: Vec<(DeviceFamily, Arc<[u8]>, Kept)> = Vec::new();
        let mut left = MOST_PLACED;
        for ((family, profile), mut kept) in alike {
            let drawn: Vec<&Page> = kept
                .drawn_on
                .iter()
                .filter_map(|index| pages.get(*index)?.as_ref())
                .collect();
            kept.sites = DefaultSites::over(document, drawn.iter().copied());
            let Some(after) = left.checked_sub(kept.sites.visited) else {
                return;
            };
            left = after;
            let reached = kept.sites.reach_every_stream(around.gives_resources)
                && drawn
                    .iter()
                    .all(|page| page.id.is_some() && every_appearance_stated(document, page));
            if reached {
                placed.push((family, profile, kept));
            }
        }
        if placed.is_empty() {
            return;
        }
        // A dictionary read by a page under another profile is not this one's to write in.
        let among: BTreeSet<usize> = placed
            .iter()
            .flat_map(|(_, _, kept)| kept.drawn_on.iter().copied())
            .collect();
        let others = pages
            .iter()
            .enumerate()
            .filter(|(index, _)| !among.contains(index))
            .filter_map(|(_, page)| page.as_ref());
        let others = DefaultSites::over(document, others);
        if others.cut {
            return;
        }
        let mut readers: BTreeMap<ObjectId, usize> = BTreeMap::new();
        for sites in placed
            .iter()
            .map(|(_, _, kept)| &kept.sites)
            .chain([&others])
        {
            for holder in sites.holders() {
                let count = readers.entry(holder).or_default();
                *count = count.saturating_add(1);
            }
        }
        for (family, profile, kept) in placed {
            let holders = kept.sites.holders();
            if holders
                .iter()
                .any(|holder| readers.get(holder).is_some_and(|count| *count > 1))
            {
                continue;
            }
            let Some(default) = DefaultSpace::over(document, &profile, family, spare) else {
                return;
            };
            let index = self.kept.len();
            for id in &kept.rejected {
                if let Some(rejected) = self.rejected.get_mut(id) {
                    rejected.kept = Some(index);
                }
            }
            self.holders
                .extend(holders.into_iter().map(|holder| (holder, index)));
            self.written.extend(default.written.iter().cloned());
            self.kept.push((default, kept.sites));
        }
    }

    /// The report's and the history's sentence about the profiles replaced, where one was.
    pub(super) fn sentence(&self) -> Option<String> {
        if self.rejected.is_empty() {
            return None;
        }
        let each: Vec<String> = self
            .rejected
            .iter()
            .map(|(id, rejected)| self.sentence_of(*id, rejected))
            .collect();
        Some(each.join("; "))
    }

    /// [`Self::sentence`] of one profile.
    fn sentence_of(&self, id: ObjectId, rejected: &Rejected) -> String {
        let by = self
            .replacements
            .get(&rejected.family)
            .map_or("another", |written| written.said.as_str());
        let kept = rejected.kept.and_then(|index| self.kept.get(index));
        let became = match (kept, rejected.moves) {
            (Some((space, _)), false) => format!(
                "it is written as the {} of the pages it drew, which draws each colour as before",
                space.key
            ),
            (Some((space, _)), true) => format!(
                "it is written as the {} of the pages it drew; the DeviceGray and the transparent \
                 pages it also drew are drawn through the profile written in its place \
                 (destination-profile-replaced)",
                space.key
            ),
            (None, true) => "the device colours of the pages that name it are drawn through the \
                             profile written in its place (destination-profile-replaced)"
                .to_owned(),
            (None, false) => "no page that names it draws a colour that this moves".to_owned(),
        };
        format!(
            "the destination profile object {} {}{} of page {}'s own output intent is replaced by \
             {by}, because it is not one ISO 19005-4 section 6.2.3 admits; {became}",
            id.number,
            id.generation,
            rejected.named,
            rejected.page.saturating_add(1),
        )
    }
}

impl Rejected {
    /// Whether the profile drew a colour of its family and may be the default colour space that
    /// draws it. A mark painted under overprint mode 1 may not be `ICCBased` over CMYK (ISO 19005-4
    /// section 6.2.4.2), so a page with one keeps no such default.
    fn may_be_a_default(&self, survey: &Survey) -> bool {
        self.drew == Some(self.family)
            && self
                .drawn_on
                .iter()
                .any(|page| draws(survey, *page, self.family))
            && self
                .profile
                .as_deref()
                .is_some_and(|profile| DefaultSpace::admits(profile, self.family))
            && (self.family != DeviceFamily::Cmyk
                || !survey
                    .process_cmyk_overprints()
                    .iter()
                    .any(|mark| self.drawn_on.contains(&mark.page)))
    }
}

/// Whether a colour of the page at `page` is drawn otherwise once `written` stands for `rejected`.
/// A document no survey read to the end is taken to draw one.
fn moves(survey: Option<&Survey>, page: usize, rejected: &Rejected, written: &Replacement) -> bool {
    let Some(survey) = survey.filter(|survey| !survey.stopped_short()) else {
        return true;
    };
    // Under a CMYK intent this reader draws `DeviceGray` as the press's black ink, and a
    // transparent page may blend in it; no default colour space answers for either.
    let beside_cmyk =
        || draws(survey, page, DeviceFamily::Gray) || survey.page_is_transparent(page);
    let before = rejected.drew.is_some_and(|family| {
        rejected.kept.is_none() && draws(survey, page, family)
            || family == DeviceFamily::Cmyk && beside_cmyk()
    });
    // What the profile written draws that the rejected one did not.
    let after = rejected.drew != Some(written.family)
        && (!written.assumed && draws(survey, page, written.family)
            || written.family == DeviceFamily::Cmyk && beside_cmyk());
    before || after
}

/// Whether the page at `page` draws `family`'s device space, as a colour or as a transparency
/// group's `CS`, with no default colour space standing in for it. The resources in force answer,
/// since a form that states none is drawn through the page's.
fn draws(survey: &Survey, page: usize, family: DeviceFamily) -> bool {
    survey.device_colours().iter().any(|colour| {
        colour.page == page && colour.family == family && colour.default.in_force.is_none()
    }) || survey.group_spaces().iter().any(|group| {
        group.page == page
            && group.kind == SpaceKind::Device(family)
            && group.default.in_force.is_none()
    })
}

/// The profile object an output intent entry names.
fn named_by(document: &Document, entry: &Object) -> Option<ObjectId> {
    document
        .resolve(entry)
        .as_dict()?
        .get("DestOutputProfile")?
        .as_reference()
}

/// Whether every annotation of `page` states its appearance. One that states none is drawn as this
/// reader constructs it, in device colours no resource dictionary of the file answers for; a link
/// and a pop-up draw nothing a default would reach.
fn every_appearance_stated(document: &Document, page: &Page) -> bool {
    let listed = pdf_model::page_annots(document, &page.dict);
    listed.as_array().is_none_or(|annotations| {
        annotations.iter().all(|annotation| {
            let resolved = document.resolve(annotation);
            let Some(dict) = resolved.as_dict() else {
                return true;
            };
            draws_nothing_of_its_own(document, dict)
                || document.get_key(dict, "AP").as_dict().is_some()
        })
    })
}

/// Whether an annotation is one of the two kinds that state no appearance and draw no colour.
fn draws_nothing_of_its_own(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| matches!(subtype.as_bytes(), b"Popup" | b"Link"))
}
