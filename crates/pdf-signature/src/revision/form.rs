//! Which form field each changed object belongs to, for ISO 32000-2 §12.8.2.4's transform.
//!
//! The transform names fields and an update changes objects. A field's value and its appearance
//! are the field wherever the file keeps them: `/V`, `/AP` and what an appearance draws with may
//! each be an indirect object, changed without the field dictionary being touched. So the fields
//! are walked first, and the objects each leads to are then followed back to it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::part::WHAT_IS_ACTED_ON;
use super::{MAX_FIELD_ANCESTRY, field_type, named_in, same_value, steps};

/// How many fields and widgets of one revision's interactive form are walked.
///
/// §12.7.3 states no bound — "\[a] PDF document may contain any number of fields appearing on any
/// combination of pages" — so the population comes out of the file (trap 38). A larger form is
/// read as far as this and [`Form::cut`] says so, after which no change is said to be outside
/// what the transform locks.
const MAX_FORM_FIELDS: usize = 8192;

/// How deep §12.7.4.1's `/Kids` hierarchy is walked building the fields' names.
///
/// A guard on the call stack rather than a reading of the clause, which says "\[a]n interactive
/// PDF processor shall not limit the range of inheritance for field dictionaries". A deeper field
/// is a cut, said as [`MAX_FORM_FIELDS`]'s is.
const MAX_FORM_DEPTH: usize = 32;

/// How many bytes the names of both states' fields hold between them.
///
/// §12.7.4.2 forms a name "by appending the child field's partial name to the parent's fully
/// qualified name", so every field below one with a long `/T` holds that length again, and a file
/// could ask for [`MAX_FORM_FIELDS`] times its size. More than this is a cut too: a thousand bytes
/// for each of the fields that are walked.
pub(super) const MAX_NAMES: usize = MAX_FORM_FIELDS << 10;

/// Table 226's inheritable entries, and Table 228's and Table 232's: what a field takes from the
/// field above it where it states none of its own.
pub(super) const INHERITED: [&str; 8] = ["FT", "Ff", "V", "DV", "DA", "Q", "MaxLen", "Opt"];

/// One field, or a widget of one, as one revision states it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Field {
    /// §12.7.4.2's fully qualified name, "formed by appending the child field's partial name to
    /// the parent's fully qualified name, separated by a PERIOD (2Eh)"; `None` where no chain of
    /// `/T` entries names it.
    pub(super) name: Option<String>,
    /// The field objects it sits under, itself first and then each ancestor.
    ///
    /// Table 256's `/Data` may name a field rather than the whole form, and this is what says
    /// whether a given object is inside what it named.
    pub(super) under: Vec<u32>,
    /// The dictionary, where the file wrote it inside its parent's array rather than as the
    /// indirect object §12.7.4.1 asks for.
    direct: Option<Dictionary>,
}

impl Field {
    /// The field's dictionary, as `document` states it.
    pub(super) fn dictionary(&self, document: &Document) -> Option<Dictionary> {
        match (&self.direct, self.under.first()) {
            (Some(direct), _) => Some(direct.clone()),
            (None, Some(&number)) => document.get(document.defined_id(number)).as_dict().cloned(),
            (None, None) => None,
        }
    }

    /// The number of the field's own object, `None` where the file wrote it inside another.
    pub(super) fn own_number(&self) -> Option<u32> {
        self.under
            .first()
            .copied()
            .filter(|_| self.direct.is_none())
    }
}

/// The fields of both states of a document, and the changed objects that belong to them.
#[derive(Debug, Default)]
pub(super) struct Form {
    /// Every field walked, the current state's first and the signed one's after it.
    fields: Vec<Field>,
    /// Which of [`Self::fields`] an object is, or belongs to.
    of: BTreeMap<u32, BTreeSet<usize>>,
    /// Fields of the signed revision the current one no longer holds, or no longer shows, by
    /// object number; 0 stands for one that was no object.
    pub(super) lost: BTreeMap<u32, BTreeSet<usize>>,
    /// How many bytes [`Self::fields`]' names hold.
    named: usize,
    /// Whether either state's form holds more than was walked.
    pub(super) cut: bool,
    /// What the fields of each state lead to, where an object that is no field changed.
    parts: Vec<Parts>,
}

impl Form {
    /// The form of `signed` and of `current`, `changed` being the objects to be placed in it,
    /// `unplaced` the annotations a page of the signed revision named and no longer does, and
    /// `shown` the annotations of either state that may be widgets of it.
    pub(super) fn of(
        signed: &Document,
        current: &Document,
        changed: &BTreeSet<u32>,
        unplaced: &BTreeSet<u32>,
        shown: &Shown<'_>,
    ) -> Self {
        let mut form = Self::default();
        let mut now = form.walk(current);
        let mut then = form.walk(signed);
        let first_signed = form.fields.len().saturating_sub(then.fields);
        for index in first_signed..form.fields.len() {
            let Some(field) = form.fields.get(index) else {
                continue;
            };
            let number = field
                .under
                .first()
                .copied()
                .filter(|_| field.direct.is_none());
            let (number, lost) = match number {
                Some(number) => (
                    number,
                    !now.numbers.contains(&number) || unplaced.contains(&number),
                ),
                None => (
                    0,
                    !form.fields.iter().take(first_signed).any(|other| {
                        other.name == field.name
                            && same_dictionary(other.direct.as_ref(), field.direct.as_ref())
                    }),
                ),
            };
            if lost {
                form.lost.entry(number).or_default().insert(index);
            }
        }
        for (document, walked) in [(current, &mut now), (signed, &mut then)] {
            for &number in changed {
                if !walked.numbers.contains(&number) {
                    form.beside_the_form(document, number, walked);
                }
            }
        }
        // What is left is no field itself, and may be a part of one: of a widget the walk did not
        // come to and the update did not touch, as well as of a field.
        if changed.iter().any(|number| !form.of.contains_key(number)) {
            for (document, walked) in [(current, &mut now), (signed, &mut then)] {
                for &number in shown.objects {
                    steps::step();
                    if !walked.numbers.contains(&number) {
                        form.beside_the_form(document, number, walked);
                    }
                }
            }
            form.cut |= shown.written_in_a_page;
            form.parts = vec![
                Parts::of(current, now, &form.fields),
                Parts::of(signed, then, &form.fields),
            ];
        }
        form
    }

    /// Adds object `number` of `document`, changed or shown by a page, where it is a field, or a
    /// widget of one, that the walk down from `/Fields` did not come to.
    ///
    /// Table 191 has a widget name its field in `/Parent`, and a page shows the widgets its
    /// `/Annots` names whether or not that field's `/Kids` name them back. So one is followed up
    /// instead, and it is the field a lock names, as what it shows is that field's (ADR 9952). A
    /// chain past the bound has no name here, which leaves the change undecided.
    fn beside_the_form(&mut self, document: &Document, number: u32, walked: &mut Walked) {
        let Object::Dictionary(dict) = document.get(document.defined_id(number)) else {
            return;
        };
        if field_type(document, &dict).is_none() {
            return;
        }
        if walked.fields >= MAX_FORM_FIELDS || self.named > MAX_NAMES {
            self.cut = true;
            return;
        }
        let mut under = vec![number];
        let mut partial = Vec::new();
        let mut here = dict;
        let mut whole = false;
        for _ in 0..MAX_FIELD_ANCESTRY {
            steps::step();
            if let Object::String(bytes) = document.get_key(&here, "T") {
                partial.push(pdf_syntax::text_string(&bytes));
            }
            let Some(parent) = document.get_key(&here, "Parent").as_dict().cloned() else {
                whole = true;
                break;
            };
            under.extend(
                here.get("Parent")
                    .and_then(Object::as_reference)
                    .map(|id| id.number),
            );
            here = parent;
        }
        partial.reverse();
        let name = (whole && !partial.is_empty()).then(|| partial.join("."));
        self.named = self
            .named
            .saturating_add(name.as_ref().map_or(0, String::len));
        if self.named > MAX_NAMES {
            self.cut = true;
            return;
        }
        let index = self.fields.len();
        self.of.entry(number).or_default().insert(index);
        walked.numbers.insert(number);
        walked.indices.push(index);
        walked.fields = walked.fields.saturating_add(1);
        self.fields.push(Field {
            name,
            under,
            direct: None,
        });
    }

    /// For each object that is, or belongs to, a field `wanted` holds of, the first such field.
    ///
    /// The fields are followed to their parts in their order and an object is entered for the
    /// first field that leads to it and for no other, so the cost is that of the parts however
    /// many fields share them. A field the current state lost is asked after those it holds.
    pub(super) fn first_owners(&self, wanted: impl Fn(&Field) -> bool) -> BTreeMap<u32, &Field> {
        let holds: Vec<bool> = self.fields.iter().map(wanted).collect();
        let first = |of: &BTreeSet<usize>| {
            of.iter()
                .copied()
                .find(|&index| holds.get(index).copied().unwrap_or(false))
        };
        let mut owners: BTreeMap<u32, usize> = self
            .of
            .iter()
            .filter_map(|(&number, of)| Some((number, first(of)?)))
            .collect();
        let fields = owners.clone();
        for parts in &self.parts {
            let mut order: Vec<(usize, Source)> = parts
                .fields
                .iter()
                .filter_map(|number| Some((*fields.get(number)?, Source::Object(*number))))
                .collect();
            for (&index, takes) in &parts.takes {
                if holds.get(index).copied().unwrap_or(false) {
                    order.extend(takes.iter().map(|&from| (index, from)));
                }
            }
            order.sort_unstable();
            let mut entered: BTreeSet<u32> = BTreeSet::new();
            let mut taken: BTreeSet<Source> = BTreeSet::new();
            for (index, from) in order {
                if !taken.insert(from) {
                    continue;
                }
                let mut waiting = vec![from];
                while let Some(from) = waiting.pop() {
                    for &part in parts.leads.get(&from).into_iter().flatten() {
                        steps::step();
                        if entered.insert(part) {
                            // An object that is a field in the other state is that field alone.
                            if !self.of.contains_key(&part) {
                                let owner = owners.entry(part).or_insert(index);
                                *owner = (*owner).min(index);
                            }
                            waiting.push(Source::Object(part));
                        }
                    }
                }
            }
        }
        for (&number, lost) in &self.lost {
            if let Some(index) = first(lost) {
                owners.entry(number).or_insert(index);
            }
        }
        owners
            .into_iter()
            .filter_map(|(number, index)| Some((number, self.fields.get(index)?)))
            .collect()
    }

    /// For each object that is a field `wanted` holds of, or an ancestor of one, the first such
    /// field.
    pub(super) fn first_beneath(&self, wanted: impl Fn(&Field) -> bool) -> BTreeMap<u32, &Field> {
        let mut first = BTreeMap::new();
        for field in self.fields.iter().filter(|field| wanted(field)) {
            for &number in &field.under {
                first.entry(number).or_insert(field);
            }
        }
        first
    }

    /// The fields and widgets of `current` that are, are under, or lead to an object of `changed`: what
    /// may show or hold something else than it did.
    ///
    /// The other way round from [`Self::first_owners`], which names one field for each object: an
    /// appearance or a value that several fields share is what each of them shows (ADR 11180).
    pub(super) fn touched_by(&self, current: &Document, changed: &BTreeSet<u32>) -> Vec<ObjectId> {
        let mut led_from: BTreeMap<u32, Vec<Source>> = BTreeMap::new();
        // The current state's parts; with none, no changed object is anything but a field.
        let now = self.parts.first();
        for (&from, leads) in now.iter().flat_map(|parts| &parts.leads) {
            for &part in leads {
                steps::step();
                led_from.entry(part).or_default().push(from);
            }
        }
        let mut leading: BTreeSet<Source> = BTreeSet::new();
        let mut waiting: Vec<u32> = changed.iter().copied().collect();
        while let Some(part) = waiting.pop() {
            for &from in led_from.get(&part).into_iter().flatten() {
                steps::step();
                if leading.insert(from)
                    && let Source::Object(number) = from
                {
                    waiting.push(number);
                }
            }
        }
        let takes = |index: usize| {
            now.and_then(|parts| parts.takes.get(&index))
                .is_some_and(|takes| takes.iter().any(|from| leading.contains(from)))
        };
        let touched: BTreeSet<u32> = self
            .fields
            .iter()
            .enumerate()
            .filter_map(|(index, field)| {
                let number = field.own_number()?;
                (field.under.iter().any(|above| changed.contains(above))
                    || leading.contains(&Source::Object(number))
                    || takes(index))
                .then_some(number)
            })
            .collect();
        touched
            .into_iter()
            .map(|number| current.defined_id(number))
            .collect()
    }

    /// Every field walked, the current state's first.
    pub(super) fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// Whether `number` is a field in either state of the form.
    pub(super) fn names_a_field(&self, number: u32) -> bool {
        self.of.get(&number).is_some_and(|fields| {
            fields
                .iter()
                .filter_map(|&index| self.fields.get(index))
                .any(|field| field.direct.is_none() && field.under.first() == Some(&number))
        })
    }

    /// Walks `document`'s `/Fields`, adding what it finds.
    fn walk(&mut self, document: &Document) -> Walked {
        let mut walked = Walked::default();
        let Ok(catalog) = document.catalog() else {
            return walked;
        };
        let form = document.get_key(&catalog, "AcroForm");
        let Some(form) = form.as_dict() else {
            return walked;
        };
        let fields = document.get_key(form, "Fields");
        for field in fields.as_array().unwrap_or_default() {
            self.field(document, field, None, &[], &mut walked, 0);
        }
        walked
    }

    /// One level of [`Self::walk`].
    ///
    /// §12.7.4.2 decides the two cases that are not a simple append. A field with no parent takes
    /// its own partial name — "\[f]or a field with no parent, the partial and fully qualified
    /// names are the same" — and one with no `/T` at all is not a field but its parent's widget:
    ///
    /// > A field dictionary that does not have a partial field name ( T entry) of its own shall
    /// > not be considered a field but simply a Widget annotation.
    ///
    /// so such an object carries the parent's name rather than none, which is what makes a
    /// widget's change a change to the field a `/Fields` array can have named.
    fn field(
        &mut self,
        document: &Document,
        field: &Object,
        inherited: Option<&str>,
        ancestry: &[u32],
        walked: &mut Walked,
        depth: usize,
    ) {
        let id = field.as_reference();
        if id.is_some_and(|id| walked.seen.contains(&id)) {
            return;
        }
        if walked.fields >= MAX_FORM_FIELDS || self.named > MAX_NAMES {
            self.cut = true;
            return;
        }
        let resolved = document.resolve(field);
        let Some(dict) = resolved.as_dict() else {
            return;
        };
        let partial = match document.get_key(dict, "T") {
            Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
            _ => None,
        };
        // Counted before the name is made, which for one field is no longer than the file.
        let lengths = [
            inherited.map_or(0, str::len),
            partial.as_ref().map_or(0, String::len),
        ];
        self.named = lengths.into_iter().fold(self.named, usize::saturating_add);
        if self.named > MAX_NAMES {
            self.cut = true;
            return;
        }
        let name = match (inherited, partial) {
            (Some(prefix), Some(partial)) => Some(format!("{prefix}.{partial}")),
            (None, Some(partial)) => Some(partial),
            (Some(prefix), None) => Some(prefix.to_owned()),
            (None, None) => None,
        };
        let mut under = Vec::with_capacity(ancestry.len().saturating_add(1));
        under.extend(id.map(|id| id.number));
        under.extend_from_slice(ancestry);
        let index = self.fields.len();
        if let Some(id) = id {
            walked.seen.insert(id);
            walked.numbers.insert(id.number);
            self.of.entry(id.number).or_default().insert(index);
        }
        walked.indices.push(index);
        walked.fields = walked.fields.saturating_add(1);
        self.fields.push(Field {
            name: name.clone(),
            under: under.clone(),
            direct: id.is_none().then(|| dict.clone()),
        });
        let array = dict.get("Kids").and_then(Object::as_reference);
        let below = match array.and_then(|array| walked.arrays.get(&array)) {
            Some(written_there) => Object::Array(written_there.clone()),
            None => document.get_key(dict, "Kids"),
        };
        if depth >= MAX_FORM_DEPTH {
            self.cut |= !below.as_array().unwrap_or_default().is_empty();
            return;
        }
        // An array of its own that any number of fields name: the fields it names were entered
        // for the first of them, and those written inside it belong to each.
        if let Some(array) = array
            && let Object::Array(kids) = &below
        {
            walked.arrays.entry(array).or_insert_with(|| {
                kids.iter()
                    .filter(|kid| kid.as_reference().is_none())
                    .cloned()
                    .collect()
            });
        }
        for kid in below.as_array().unwrap_or_default() {
            steps::step();
            self.field(
                document,
                kid,
                name.as_deref(),
                &under,
                walked,
                depth.saturating_add(1),
            );
        }
    }
}

/// §12.7.4.2's name of the field `field`, made of its own partial name and those above it; `None`
/// where nothing names it, or the chain is past the bound.
pub(super) fn name_above(document: &Document, field: &Dictionary) -> Option<String> {
    let mut partial = Vec::new();
    let mut here = field.clone();
    for _ in 0..MAX_FIELD_ANCESTRY {
        steps::step();
        if let Object::String(bytes) = document.get_key(&here, "T") {
            partial.push(pdf_syntax::text_string(&bytes));
        }
        let Object::Dictionary(parent) = document.get_key(&here, "Parent") else {
            partial.reverse();
            return (!partial.is_empty()).then(|| partial.join("."));
        };
        here = parent;
    }
    None
}

/// The annotations the pages of either state show, as far as a form may be theirs.
pub(super) struct Shown<'a> {
    /// Those that are objects of their own.
    pub(super) objects: &'a BTreeSet<u32>,
    /// Whether a page writes one in its own array, so that nothing here names it.
    pub(super) written_in_a_page: bool,
}

/// What names a part of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    /// A field's own object, or a part of one.
    Object(u32),
    /// An entry of [`INHERITED`], by its place there, in the object that states it for the fields below.
    Entry(u32, usize),
    /// A field written in its parent's array, by its place in [`Form::fields`].
    InPlace(usize),
}

/// What the fields of one state lead to.
#[derive(Debug, Default)]
struct Parts {
    /// The fields and widgets, by object number.
    fields: BTreeSet<u32>,
    /// What a field has beside what its own object names, by its place in [`Form::fields`]: the entries
    /// it takes from above, and what it names where it is no object itself.
    ///
    /// §12.7.4.1 has a field below inherit such an entry, so the entry's object is as much the value of
    /// each field that takes it as of the one that states it (ADR 10498). It is followed once, however
    /// many take it.
    takes: BTreeMap<usize, BTreeSet<Source>>,
    /// What each field, and each part of one, names that is no field itself.
    leads: BTreeMap<Source, Vec<u32>>,
}

impl Parts {
    /// What the fields `walked` in `document`, among `all`, lead to, each object read once however many
    /// of them share it.
    fn of(document: &Document, walked: Walked, all: &[Field]) -> Self {
        let fields = walked.numbers;
        let mut leads: BTreeMap<Source, Vec<u32>> = BTreeMap::new();
        let mut takes: BTreeMap<usize, BTreeSet<Source>> = BTreeMap::new();
        let mut entered: BTreeSet<Led> = BTreeSet::new();
        let mut waiting: Vec<Led> = fields
            .iter()
            .map(|&number| Led {
                to: number,
                within: Within::Field,
            })
            .collect();
        let mut above = Above::default();
        for index in walked.indices {
            let Some((field, dict)) = all
                .get(index)
                .and_then(|field| Some((field, field.dictionary(document)?)))
            else {
                continue;
            };
            let mut sources: Vec<(Source, Vec<Led>)> = Vec::new();
            for (holder, entry) in above.taken_by(document, field, &dict) {
                let from = Source::Entry(holder, entry);
                let mut names = Vec::new();
                if !leads.contains_key(&from)
                    && let Object::Dictionary(states) = document.get(document.defined_id(holder))
                    && let Some(value) = INHERITED.get(entry).and_then(|key| states.get(key))
                {
                    leads_to(value, Within::Field, &mut names);
                }
                sources.push((from, names));
            }
            if let Some(direct) = &field.direct {
                let mut names = Vec::new();
                leads_to(
                    &Object::Dictionary(direct.clone()),
                    Within::Field,
                    &mut names,
                );
                sources.push((Source::InPlace(index), names));
            }
            for (from, names) in sources {
                takes.entry(index).or_default().insert(from);
                let of_it = leads.entry(from).or_default();
                for next in names {
                    steps::step();
                    if !fields.contains(&next.to) {
                        of_it.push(next.to);
                        if entered.insert(next) {
                            waiting.push(next);
                        }
                    }
                }
            }
        }
        while let Some(at) = waiting.pop() {
            let mut names = Vec::new();
            leads_to(
                &document.get(document.defined_id(at.to)),
                at.within,
                &mut names,
            );
            for next in names {
                steps::step();
                if fields.contains(&next.to) {
                    continue;
                }
                leads
                    .entry(Source::Object(at.to))
                    .or_default()
                    .push(next.to);
                if entered.insert(next) {
                    waiting.push(next);
                }
            }
        }
        Self {
            fields,
            takes,
            leads,
        }
    }
}

/// The object that states each entry of [`INHERITED`] for a field, where one does.
type Stated = [Option<u32>; INHERITED.len()];

/// Where the fields of one state find the entries they may inherit, each object asked once.
#[derive(Debug, Default)]
struct Above {
    /// By object number, what it states or takes itself.
    stated: BTreeMap<u32, Stated>,
}

impl Above {
    /// The entries `field`, which is `dict`, takes from above, each by the object that states it and
    /// its place in [`INHERITED`].
    ///
    /// The field above is the one `/Parent` names, and the one whose `/Kids` led here where a file has
    /// the two disagree: a reader may go by either.
    fn taken_by(
        &mut self,
        document: &Document,
        field: &Field,
        dict: &Dictionary,
    ) -> BTreeSet<(u32, usize)> {
        let named = dict.get("Parent").and_then(Object::as_reference);
        let listed = field.under.get(usize::from(field.direct.is_none()));
        let above: BTreeSet<u32> = named
            .map(|id| id.number)
            .into_iter()
            .chain(listed.copied())
            .collect();
        let mut taken = BTreeSet::new();
        for number in above {
            for (entry, holder) in self.stated(document, number).into_iter().enumerate() {
                if let Some(holder) = holder
                    && INHERITED
                        .get(entry)
                        .is_some_and(|key| document.get_key(dict, key).is_null())
                {
                    taken.insert((holder, entry));
                }
            }
        }
        taken
    }

    /// What object `number` states of [`INHERITED`], or takes from the objects its `/Parent` leads to.
    fn stated(&mut self, document: &Document, number: u32) -> Stated {
        let mut chain: Vec<(u32, Dictionary)> = Vec::new();
        let mut passed = BTreeSet::new();
        let mut next = Some(number);
        let mut found = Stated::default();
        while let Some(number) = next {
            steps::step();
            if let Some(stated) = self.stated.get(&number) {
                found = *stated;
                break;
            }
            let Object::Dictionary(dict) = document.get(document.defined_id(number)) else {
                break;
            };
            if !passed.insert(number) {
                break;
            }
            next = dict
                .get("Parent")
                .and_then(Object::as_reference)
                .map(|id| id.number);
            chain.push((number, dict));
        }
        for (number, dict) in chain.into_iter().rev() {
            for (holder, key) in found.iter_mut().zip(INHERITED) {
                if !document.get_key(&dict, key).is_null() {
                    *holder = Some(number);
                }
            }
            self.stated.insert(number, found);
        }
        found
    }
}

/// What one state's walk entered.
#[derive(Debug, Default)]
struct Walked {
    /// The field objects entered, so that a tree naming one twice enters it once.
    seen: BTreeSet<ObjectId>,
    /// The `/Kids` arrays of their own entered, each with what it holds that is no reference.
    arrays: BTreeMap<ObjectId, Arc<[Object]>>,
    /// The numbers of the field objects entered.
    numbers: BTreeSet<u32>,
    /// How many fields and widgets, direct ones included.
    fields: usize,
    /// Where each of them stands in [`Form::fields`].
    indices: Vec<usize>,
}

/// Whether two directly written fields say the same.
fn same_dictionary(one: Option<&Dictionary>, other: Option<&Dictionary>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => same_value(
            Some(&Object::Dictionary(one.clone())),
            Some(&Object::Dictionary(other.clone())),
        ),
        _ => false,
    }
}

/// What a part of a field is part of, which decides what its entries are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Within {
    /// The field, its widget, its value and what they state.
    Field,
    /// An appearance, whose keys are names the file chose.
    Appearance,
    /// The actions of a field or a widget by what triggers them (Tables 197 and 199), whose keys are
    /// the triggers.
    Triggers,
    /// An action the field runs (Tables 191, 197 and 199).
    Action,
}

/// One reference a field's parts hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Led {
    /// The object it names.
    to: u32,
    /// What the reference stands in.
    within: Within,
}

/// What a field, or a part of one, refers to.
///
/// Not followed outside an appearance are the entries that name another part of the document
/// rather than a part of the field: the field and page above it, its kids, which are walked as
/// fields, and Table 256's `/Data`, which from a signature field's value leads to the whole document.
/// Of an action that is what it acts on; its script, the file it names and the action after it are
/// what the field does (ADR 10383). In an appearance the same letters are resource and state names,
/// and all of them are followed.
fn leads_to(object: &Object, within: Within, out: &mut Vec<Led>) {
    match object {
        Object::Reference(id) => out.push(Led {
            to: id.number,
            within,
        }),
        Object::Array(items) => items.iter().for_each(|item| leads_to(item, within, out)),
        Object::Dictionary(dict) => {
            for (key, value) in dict.iter() {
                let key = key.as_bytes();
                match (within, key) {
                    (
                        Within::Field,
                        b"Parent" | b"P" | b"Kids" | b"Dest" | b"Popup" | b"IRT" | b"Data" | b"Pg",
                    ) => {}
                    (Within::Field, b"AA") => leads_to(value, Within::Triggers, out),
                    (Within::Field, b"A") | (Within::Triggers, _) => {
                        leads_to(value, Within::Action, out);
                    }
                    (Within::Field, b"AP") => leads_to(value, Within::Appearance, out),
                    (Within::Action, key) if named_in(&WHAT_IS_ACTED_ON, key) => {}
                    _ => leads_to(value, within, out),
                }
            }
        }
        Object::Stream(stream) => {
            // A script's stream is the action's, and any other is drawn.
            let within = match within {
                Within::Action | Within::Triggers => Within::Action,
                Within::Field | Within::Appearance => Within::Appearance,
            };
            for (_, value) in stream.dict.iter() {
                leads_to(value, within, out);
            }
        }
        _ => {}
    }
}
