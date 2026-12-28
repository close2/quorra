//! The data that filling in a blank XFA form gives it (ISO 32000-2 §K.2).
//!
//! A form a producer wrote blank may state no data beside its template. §K.2 binds whoever fills
//! it in:
//!
//! > The XFA field values shall be consistent with the corresponding V entries of the PDF field
//! > objects.
//!
//! so a save that writes a field's `/V` writes the form's first data with it, and changes the
//! form's `/XFA` to name it. That is the "filling in forms" Table 257 permits, and it is nothing
//! more only where the data say what the fields say. This module does not look for what is wrong
//! with the data. It makes them again, from the *signed* form and the values the fields hold now,
//! and asks whether the update wrote those bytes: a value no field has, an element of its own, a
//! comment, an attribute or a packet changed beside them are all another text (ADR 10602). The
//! fields are those the form leads to, and one in doubt says nothing ([`fields`], ADR 10717).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use pdf_syntax::{Document, Object, ObjectId};
use xfa_form::config::Config;
use xfa_form::datasets::{Bound, Change, Datasets};
use xfa_form::locale::LocaleSet;
use xfa_form::template::{Class, Construct, Template, Unresolved};
use xfa_form::{MAX_PACKET_BYTES, encloses, xml};

use super::claim::{Claim, Claims};
use super::reach::Ways;
use super::{
    Bucket, Evidence, Exercise, Kind, Registered, all_named, changed_keys, named_in, steps,
};
use crate::signature::Operation;

mod fields;

use fields::{Said, Was};

/// The entries that say how a stream's bytes are written and nothing of what they are.
const HOW_IT_IS_WRITTEN: [&str; 3] = ["Length", "Filter", "DecodeParms"];

/// The objects an update changed to give a blank XFA form the data of its fields.
#[derive(Debug, Default)]
pub(super) struct GivenData {
    /// The stream of the data, and the array of packets where that is an object of its own.
    objects: BTreeSet<u32>,
    /// Whether the array gained the packet, so that whatever holds it changed in its `/XFA`.
    in_the_array: bool,
}

/// Claims the objects of [`Evidence::given_data`] as the filling in they are part of.
pub(super) fn place(evidence: &Evidence<'_>, claims: &mut Claims) {
    if claims.of_kind(Kind::Unclassified).is_empty() {
        return;
    }
    for &number in evidence
        .given_data()
        .iter()
        .flat_map(|given| &given.objects)
    {
        claims.place_object(number, FILLED_IN);
    }
}

/// What data given to a form is: every name it has was asked for ([`Evidence::gains_names`]).
const FILLED_IN: Claim = Claim::judged(Kind::FieldFilledIn, Exercise::Did(Operation::FormFilledIn));

impl Registered {
    /// [`Self::kind`] of a form or a catalog whose `/XFA` gained the data of its fields: what else
    /// it registered decides, and beside nothing, or beside what no level looks at, it is filling in.
    pub(super) fn kind_beside_the_data(
        &self,
        evidence: &Evidence<'_>,
        claims: &Claims,
    ) -> Option<Kind> {
        let registers_nothing = self.annotations.gained.is_empty()
            && self.annotations.lost.is_empty()
            && self.fields.gained.is_empty()
            && self.fields.lost.is_empty()
            && !self.store
            && self.flags.is_none()
            && self.dated.is_none()
            && !self.declares;
        if registers_nothing {
            return Some(Kind::FieldFilledIn);
        }
        let besides = Self {
            annotations: self.annotations.clone(),
            fields: self.fields.clone(),
            data: false,
            ..*self
        };
        match besides.kind(evidence, claims)? {
            Kind::ValidationMaterial | Kind::ModificationDate => Some(Kind::FieldFilledIn),
            other => Some(other),
        }
    }
}

/// A form's `/XFA` entry as one state has it (§K.2).
struct Entry {
    /// The object of its own that holds it, where one does.
    place: Option<u32>,
    /// The stream or the array.
    value: Object,
}

impl Entry {
    /// The entry of `document`'s form.
    fn of(document: &Document) -> Option<Self> {
        let catalog = document.catalog().ok()?;
        let form = document.get_key(&catalog, "AcroForm");
        Some(match form.as_dict()?.get("XFA")? {
            Object::Reference(id) => {
                let (place, value) = document.place_of(*id);
                Self {
                    place: Some(place.number),
                    value,
                }
            }
            value => Self {
                place: None,
                value: value.clone(),
            },
        })
    }
}

/// The packet `name` of §K.2's array: a text string followed by a reference.
fn packet(packets: &[Object], name: &str) -> Option<ObjectId> {
    let (pairs, _) = packets.as_chunks::<2>();
    pairs.iter().find_map(|pair| match pair {
        [Object::String(stated), Object::Reference(id)]
            if pdf_syntax::text_string(stated) == name =>
        {
            Some(*id)
        }
        _ => None,
    })
}

/// The bytes of the packet at `id`, within the bound its reader holds one to.
fn bytes_of(document: &Document, id: ObjectId) -> Option<Arc<[u8]>> {
    let object = document.value_of(id);
    let decoded = document
        .decoded_within(object.as_stream()?, MAX_PACKET_BYTES)
        .ok()?;
    (decoded.data.len() <= MAX_PACKET_BYTES).then_some(decoded.data)
}

/// The elements of the packet at `id`.
fn tree_of(document: &Document, id: ObjectId) -> Option<xml::Tree> {
    xml::parse(&bytes_of(document, id)?).ok()
}

/// The text of the signed packet at `id` with a place for data in it; `None` where it has data,
/// or is none a save would write into.
fn blank(document: &Document, id: ObjectId) -> Option<(Datasets, xml::Tree)> {
    let bytes = bytes_of(document, id)?;
    let tree = xml::parse(&bytes).ok()?;
    let states_data = tree
        .first("datasets")
        .is_some_and(|packet| tree.child(packet, "data").is_some());
    if states_data {
        return None;
    }
    let text = String::from_utf8(bytes.to_vec()).ok()?;
    Some((Datasets::within(text, tree.clone()).ok()?, tree))
}

/// A form as it was signed: what its data are made from.
struct Signed {
    template: Template,
    locales: LocaleSet,
    config: Config,
}

impl Signed {
    /// The form whose template stands in `template` and whose locales and settings stand in the
    /// other two trees, where they are stated.
    fn of(
        template: &xml::Tree,
        locales: Option<&xml::Tree>,
        config: Option<&xml::Tree>,
    ) -> Option<Self> {
        let settings = config.map_or_default(Config::read);
        let root = template
            .child(0, "template")
            .or_else(|| template.first("template"))?;
        let locales = locales.and_then(|tree| Some((tree, tree.first("localeSet")?)));
        Some(Self {
            template: Template::read_in_views(template, root, settings.views()).0,
            locales: LocaleSet::read(locales, config),
            config: settings,
        })
    }

    /// The form of §K.2's array.
    fn of_packets(document: &Document, packets: &[Object]) -> Option<Self> {
        let tree = |name| tree_of(document, packet(packets, name)?);
        Self::of(
            &tree("template")?,
            tree("localeSet").as_ref(),
            tree("config").as_ref(),
        )
    }

    /// Whether `written`, the data made of `fields`, say of every field what it says itself.
    ///
    /// Two fields of the template may be bound to one data value (XFA 3.3 pages 176 and 200), and the one
    /// written last is then what an XFA reader shows in both. §K.2 has the values be "consistent with the
    /// corresponding V entries", so where one of them changed the others are to say the same.
    fn says_one_thing_of_each(&self, written: &[u8], fields: &[Said]) -> bool {
        let datasets = std::str::from_utf8(written).ok().and_then(|text| {
            let tree = xml::parse(written).ok()?;
            Datasets::within(text.to_owned(), tree).ok()
        });
        let Some(datasets) = datasets else {
            return false;
        };
        let bindings = datasets.bindings(&self.template, &self.config);
        let mut names = self.template.names();
        let mut bound: HashMap<Bound, (BTreeSet<Vec<&str>>, bool)> = HashMap::new();
        for field in fields {
            let target = match names.resolve(&field.name) {
                Ok(target) => target,
                // Not looked up, so not known to be bound elsewhere.
                Err(Unresolved::Declined(Construct::Bound)) => return false,
                // No field of the template's, which no data value is bound to.
                Err(_) => continue,
            };
            let Ok(Some(value)) = bindings.bound(target) else {
                continue;
            };
            let is_a_group = |target| {
                let container = self.template.get(target);
                container.is_some_and(|container| container.class == Class::ExclGroup)
            };
            let says = match &field.value {
                Change::Cleared | Change::Off => Vec::new(),
                Change::Text(text) if text.is_empty() => Vec::new(),
                Change::Text(text) => vec![text.as_str()],
                Change::Choices(texts) => texts.iter().map(String::as_str).collect(),
                // The name of a check button's state is its own, and the data value the template's.
                Change::On(_) if !is_a_group(target) => vec!["on"],
                Change::On(export) => vec![export.as_str()],
            };
            let (said, is_changed) = bound.entry(value).or_default();
            said.insert(says);
            *is_changed |= field.was == Was::Changed;
        }
        bound
            .values()
            .all(|(said, is_changed)| said.len() <= 1 || !is_changed)
    }
}

impl Evidence<'_> {
    /// Whether the updates gave the form's array the data of what they filled in.
    pub(super) fn gives_the_form_data(&self) -> bool {
        self.given_data().is_some_and(|given| given.in_the_array)
    }

    /// The data the updates gave a form that was signed blank, where every byte of them is what
    /// the fields say.
    pub(super) fn given_data(&self) -> Option<&GivenData> {
        self.data.get_or_init(|| self.find_given_data()).as_ref()
    }

    fn find_given_data(&self) -> Option<GivenData> {
        let (was, now) = (Entry::of(self.signed)?, Entry::of(self.current)?);
        if was.place != now.place {
            return None;
        }
        let catalog = self.signed.catalog().ok()?;
        // Table 29: such a form's pages are made of its template, and a save gives it no data.
        if self.signed.get_key(&catalog, "NeedsRendering") == Object::Boolean(true) {
            return None;
        }
        let (base, form, stream, given) = match (&was.value, &now.value) {
            (Object::Stream(_), Object::Stream(_)) => {
                let stream = was.place?;
                let (base, tree) = blank(self.signed, self.signed.defined_id(stream))?;
                let form = Signed::of(&tree, Some(&tree), Some(&tree))?;
                (base, form, stream, GivenData::default())
            }
            (Object::Array(was_packets), Object::Array(packets)) if was_packets == packets => {
                let id = packet(was_packets, "datasets")?;
                let (base, _) = blank(self.signed, id)?;
                let form = Signed::of_packets(self.signed, was_packets)?;
                let stream = self.signed.place_of(id).0.number;
                (base, form, stream, GivenData::default())
            }
            (Object::Array(was_packets), Object::Array(packets)) => {
                let id = self.packet_gained(was_packets, packets)?;
                let mut given = GivenData {
                    in_the_array: true,
                    ..GivenData::default()
                };
                if let Some(array) = was.place {
                    if !self.is_the_xfas(array) || self.gains_names(array) != 0 {
                        return None;
                    }
                    given.objects.insert(array);
                }
                let form = Signed::of_packets(self.signed, was_packets)?;
                (Datasets::empty().ok()?, form, id.number, given)
            }
            _ => return None,
        };
        self.is_the_data(stream, given.in_the_array).then_some(())?;
        if form.template.dynamic().is_some() {
            return None;
        }
        let written = bytes_of(self.current, self.current.defined_id(stream))?;
        let fields = self.fields_as_data()?;
        // In the order of their names, the order a save states them in.
        let says = |are_stated: &[Was]| {
            let values: Vec<(String, Change)> = fields
                .iter()
                .filter(|field| are_stated.contains(&field.was))
                .map(|field| (field.name.clone(), field.value.clone()))
                .collect();
            base.keep(&form.template, (&form.locales, &form.config), &values)
                .text
                .is_some_and(|expected| *written == *expected.as_bytes())
        };
        // A value filled in and taken back in a later save is stated in the data as taken back.
        let is_what_they_say = says(&[Was::Changed]) || says(&[Was::Changed, Was::Restated]);
        if !is_what_they_say || !form.says_one_thing_of_each(&written, &fields) {
            return None;
        }
        let mut given = given;
        given.objects.insert(stream);
        Some(given)
    }

    /// The one packet `now` has beside those of `was`: named `datasets`, before the end tag that
    /// the last packet is (§K.2), every other where it was.
    fn packet_gained(&self, was: &[Object], now: &[Object]) -> Option<ObjectId> {
        let at = was.len().checked_sub(2)?;
        let (before, end) = was.split_at(at);
        let (first, rest) = now.split_at_checked(at)?;
        let ([Object::String(name), Object::Reference(id)], last) = rest.split_at_checked(2)?
        else {
            return None;
        };
        let has_one = |name: &Object| matches!(name, Object::String(name) if pdf_syntax::text_string(name) == "datasets");
        let bounds = |packets: &[Object]| packets.get(1).and_then(Object::as_reference);
        let (begin, close) = (bounds(before)?, bounds(end)?);
        (first == before
            && last == end
            && pdf_syntax::text_string(name) == "datasets"
            && !was.iter().step_by(2).any(has_one)
            && encloses(
                &bytes_of(self.signed, begin)?,
                &bytes_of(self.signed, close)?,
            ))
        .then_some(*id)
    }

    /// Whether object `number` is a stream that holds the form's data and nothing else: one the
    /// update added and named there alone where `is_new`, and else one that was the form's `/XFA` or a
    /// packet of it, written again under the same entries.
    fn is_the_data(&self, number: u32, is_new: bool) -> bool {
        let Object::Stream(now) = self.after(number) else {
            return false;
        };
        if is_new {
            return self.is_new_to_the_document(number)
                && self.gains_names(number) == 1
                && now
                    .dict
                    .iter()
                    .all(|(key, _)| named_in(&HOW_IT_IS_WRITTEN, key.as_bytes()));
        }
        let Object::Stream(was) = self.before(number) else {
            return false;
        };
        self.is_the_xfas(number)
            && self.gains_names(number) == 0
            && changed_keys(&was.dict, &now.dict)
                .iter()
                .all(|key| named_in(&HOW_IT_IS_WRITTEN, key))
    }

    /// Whether changed object `number` was the form's `/XFA`, or a packet of it, and nothing else.
    fn is_the_xfas(&self, number: u32) -> bool {
        self.buckets.get(&number) == Some(&Bucket::Redefined)
            && !self.is_out_of_reach(number)
            && self.ways(number).is_some_and(Ways::only_the_xfa)
    }

    /// How many more times the changed objects and the trailer name object `number` than they did.
    fn gains_names(&self, number: u32) -> usize {
        let names = |object: &Object| {
            let mut named = Vec::new();
            all_named(object, &mut named);
            steps::steps(named.len());
            named.into_iter().filter(|&named| named == number).count()
        };
        let trailer = |document: &Document| names(&Object::Dictionary(document.trailer().clone()));
        self.buckets
            .iter()
            .map(|(&holder, &bucket)| match bucket {
                Bucket::Added => names(&self.after(holder)),
                Bucket::Redefined | Bucket::Unplaceable => {
                    names(&self.after(holder)).saturating_sub(names(&self.before(holder)))
                }
                Bucket::Removed => 0,
            })
            .fold(
                trailer(self.current).saturating_sub(trailer(self.signed)),
                usize::saturating_add,
            )
    }
}
