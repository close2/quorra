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
//! comment, an attribute or a packet changed beside them are all another text (ADR 10602).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};
use xfa_form::config::Config;
use xfa_form::datasets::{Change, Datasets};
use xfa_form::locale::LocaleSet;
use xfa_form::template::Template;
use xfa_form::{MAX_PACKET_BYTES, encloses, xml};

use super::claim::{Claim, Claims};
use super::form::{MAX_NAMES, name_above};
use super::reach::Ways;
use super::{
    Bucket, Evidence, Exercise, Kind, MAX_FIELD_ANCESTRY, Registered, all_named, changed_keys,
    field_type, named_in, steps,
};
use crate::signature::Operation;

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

/// The values of the fields the updates wrote, each by its field's name.
struct Filled {
    /// The ones that are not what they were.
    changed: Vec<(String, Change)>,
    /// The ones that are: the field was written for another reason, or its value was changed and
    /// taken back.
    restated: Vec<(String, Change)>,
}

impl Filled {
    /// All of them in the order of their names, the order a save states them in.
    fn with_restated(self) -> Vec<(String, Change)> {
        let mut all = self.changed;
        all.extend(self.restated);
        all.sort_by(|(one, _), (other, _)| one.cmp(other));
        all
    }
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
        let says = |values: &[(String, Change)]| {
            base.keep(&form.template, (&form.locales, &form.config), values)
                .text
                .is_some_and(|expected| *written == *expected.as_bytes())
        };
        let filled = self.values_filled_in()?;
        // A value filled in and taken back in a later save is stated in the data as taken back.
        if !says(&filled.changed) && (filled.restated.is_empty() || !says(&filled.with_restated()))
        {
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

    /// Every field the updates wrote, by its name, with its value in XFA's terms.
    ///
    /// `None` where a field has no name, or their names are longer than a form's may be here.
    fn values_filled_in(&self) -> Option<Filled> {
        let changed = self.buckets.keys().flat_map(|&number| {
            // A value that is an object of its own is that of the fields naming it.
            std::iter::once(number).chain(self.reached.named_by(number))
        });
        let mut filled = BTreeMap::new();
        let mut restated = BTreeMap::new();
        let mut left = MAX_NAMES;
        for number in changed {
            let Some((holder, field)) = self.named_field(number) else {
                continue;
            };
            let after = self.fields_after.inherited_entry(&field, "V");
            let before = match self.before(holder) {
                Object::Dictionary(was) => self.fields_before.inherited_entry(&was, "V"),
                _ => Object::Null,
            };
            let name = name_above(self.current, &field)?;
            if let Some(change) = self.change(holder, &field, &after) {
                // Many fields may stand under one long name, so what they hold together is bounded.
                left = left.checked_sub(name.len())?;
                if before == after {
                    restated.insert(name, change);
                } else {
                    filled.insert(name, change);
                }
            }
        }
        Some(Filled {
            changed: filled.into_iter().collect(),
            restated: restated.into_iter().collect(),
        })
    }

    /// The field object `number` is or is a widget of: the nearest dictionary with a `/T`
    /// (§12.7.4.2), and its number.
    fn named_field(&self, number: u32) -> Option<(u32, Dictionary)> {
        let mut at = number;
        for _ in 0..MAX_FIELD_ANCESTRY {
            steps::step();
            let Object::Dictionary(dict) = self.after(at) else {
                return None;
            };
            if dict.get("T").is_some() {
                return Some((at, dict));
            }
            at = dict.get("Parent").and_then(Object::as_reference)?.number;
        }
        None
    }

    /// A `/V` in the terms an XFA data value needs, as the save that writes one states it: the
    /// value a submission exports, by Table 230's `/Opt` for a button and by §12.7.5.4's for a
    /// choice.
    fn change(&self, number: u32, field: &Dictionary, value: &Object) -> Option<Change> {
        let document = self.current;
        let options = self.fields_after.inherited_entry(field, "Opt");
        let options = options.as_array().unwrap_or_default();
        let string = |object: &Object| {
            let object = document.resolve(object);
            object.as_string().map(pdf_syntax::text_string)
        };
        let is_a_choice = field_type(document, field).as_deref() == Some("Ch");
        // §12.7.5.4: an option is its text, or the export value and the text.
        let choices: Vec<(Option<String>, String)> = options
            .iter()
            .filter(|_| is_a_choice)
            .filter_map(|option| {
                let option = document.resolve(option);
                match option.as_array() {
                    Some([export, label, ..]) => Some((string(export), string(label)?)),
                    Some(_) => None,
                    None => Some((None, string(&option)?)),
                }
            })
            .collect();
        let chosen = self.fields_after.inherited_entry(field, "I");
        let chosen: Vec<&(Option<String>, String)> = chosen
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|index| {
                let index = document.resolve(index).as_integer()?;
                choices.get(usize::try_from(index).ok()?)
            })
            .collect();
        let exported = |object: &Object, position: usize| {
            let label = string(object)?;
            let is_it = |choice: &&(Option<String>, String)| choice.1 == label;
            let choice = chosen
                .get(position)
                .copied()
                .filter(|choice| is_it(choice))
                .or_else(|| chosen.iter().copied().find(is_it))
                .or_else(|| choices.iter().find(is_it));
            Some(
                choice
                    .and_then(|(export, _)| export.clone())
                    .unwrap_or(label),
            )
        };
        Some(match value {
            Object::Null => Change::Cleared,
            Object::String(_) => Change::Text(exported(value, 0)?),
            Object::Array(items) => Change::Choices(
                items
                    .iter()
                    .enumerate()
                    .map(|(position, item)| exported(item, position))
                    .collect::<Option<_>>()?,
            ),
            Object::Name(state) if state.as_bytes() == b"Off" => Change::Off,
            Object::Name(state) => {
                let has_the_state = |(_, widget): &(u32, Dictionary)| {
                    let shown = document.get_key(widget, "AP");
                    let states = shown.as_dict().map(|shown| document.get_key(shown, "N"));
                    states
                        .as_ref()
                        .and_then(Object::as_dict)
                        .is_some_and(|states| states.get_bytes(state.as_bytes()).is_some())
                };
                let on = self
                    .fields_after
                    .widgets(number, field)
                    .iter()
                    .position(has_the_state);
                let export = on.and_then(|on| string(options.get(on)?));
                Change::On(
                    export
                        .unwrap_or_else(|| String::from_utf8_lossy(state.as_bytes()).into_owned()),
                )
            }
            _ => return None,
        })
    }
}
