//! The fields a form leads to, and what each says its data value is (ISO 32000-2 §12.7.3, §12.7.4).
//!
//! Table 224's `/Fields` names the root fields and Table 226's `/Kids` the fields below each, so an
//! object that merely looks like a field is none of the form's. A field has one parent, which it
//! names; a name made of it and those above it; and a value, its own or the nearest above. Where
//! the file says two things of one of these the field is in doubt, and data that rest on a field in
//! doubt are not taken for its value (ADR 10717).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};
use xfa_form::datasets::Change;

use super::super::filling;
use super::super::form::{MAX_NAMES, name_above};
use super::super::{Bucket, Evidence, MAX_FIELD_ANCESTRY, field_type, steps};

/// A field of the form, or what stands above some and has no name itself.
struct Field {
    /// Its object, where it is one of its own.
    number: Option<u32>,
    dict: Dictionary,
    /// The place of the field above it in [`Fields::all`].
    above: Option<usize>,
    /// §12.7.4.2's fully qualified name.
    name: Option<Arc<str>>,
    /// Its value, or the one it takes from above (Table 226); null for none.
    value: Object,
    /// Whether that value is written in it.
    states_a_value: bool,
    /// Its kids that have no name of their own, each a widget of it, in the order of `/Kids`; itself
    /// where it has no kids.
    widgets: Vec<(Option<u32>, Dictionary)>,
    /// Whether the file says two things of whose field it is or what it is called.
    is_in_doubt: bool,
}

/// The fields the form of one document leads to, each after the one above it.
struct Fields {
    all: Vec<Field>,
    /// Every object met on the way, with the object it was met in.
    met: BTreeMap<u32, Option<u32>>,
}

/// The walk down from `/Fields`.
struct Walk<'d> {
    document: &'d Document,
    fields: Fields,
    /// Kids still to be entered, each with the place and the depth of the field above it.
    waiting: Vec<(Object, Option<usize>, usize)>,
    /// The objects that two places name as theirs.
    twice: BTreeSet<u32>,
    /// The `/Kids` arrays of their own entered.
    arrays: BTreeSet<ObjectId>,
    /// How many bytes of names are left ([`MAX_NAMES`]).
    names_left: usize,
}

/// The object `named` leads to, and its number where it is one of its own.
fn placed(document: &Document, named: &Object) -> (Option<u32>, Object) {
    match named {
        Object::Reference(id) => {
            let (place, object) = document.place_of(*id);
            (Some(place.number), object)
        }
        object => (None, object.clone()),
    }
}

impl Fields {
    /// The fields of `document`'s form; `None` where it has none, or is no tree this can read.
    fn of(document: &Document) -> Option<Self> {
        let catalog = document.catalog().ok()?;
        let form = document.get_key(&catalog, "AcroForm");
        let roots = document.get_key(form.as_dict()?, "Fields");
        let mut walk = Walk {
            document,
            fields: Self {
                all: Vec::new(),
                met: BTreeMap::new(),
            },
            waiting: Vec::new(),
            twice: BTreeSet::new(),
            arrays: BTreeSet::new(),
            names_left: MAX_NAMES,
        };
        // Table 224 has the array name "the document's root fields (those with no ancestors in the
        // field hierarchy)". One that states a parent is entered below it, and by itself only where
        // the parent does not lead to it.
        let mut below_another = Vec::new();
        for root in roots.as_array()? {
            steps::step();
            let (number, object) = placed(document, root);
            let states_a_parent = object
                .as_dict()
                .is_some_and(|dict| !document.get_key(dict, "Parent").is_null());
            match number.filter(|_| states_a_parent) {
                Some(number) => below_another.push((number, root)),
                None => walk.waiting.push((root.clone(), None, 0)),
            }
        }
        walk.run()?;
        for (number, root) in below_another {
            if !walk.fields.met.contains_key(&number) {
                walk.waiting.push((root.clone(), None, 0));
                walk.run()?;
            }
        }
        Some(walk.finish())
    }
}

impl Walk<'_> {
    /// Enters what is waiting, and what that leads to.
    fn run(&mut self) -> Option<()> {
        while let Some((field, above, depth)) = self.waiting.pop() {
            steps::step();
            let (number, object) = placed(self.document, &field);
            let Object::Dictionary(dict) = object else {
                continue;
            };
            let holder = above.and_then(|above| self.fields.all.get(above)?.number);
            if self.is_met(number, holder) {
                continue;
            }
            self.enter(number, dict, above, depth)?;
        }
        Some(())
    }

    /// Whether object `number` was met before; now it was met in `holder`.
    ///
    /// Table 226: a field "can be included in the Kids array of at most one other field".
    fn is_met(&mut self, number: Option<u32>, holder: Option<u32>) -> bool {
        let Some(number) = number else {
            return false;
        };
        let earlier = self.fields.met.get(&number).copied();
        if earlier.is_some_and(|earlier| earlier != holder) {
            self.twice.insert(number);
        }
        if earlier.is_none() {
            self.fields.met.insert(number, holder);
        }
        earlier.is_some()
    }

    /// Whether `dict` names `holder` as its parent, or none where it is `None`.
    fn names_its_parent(&self, dict: &Dictionary, holder: Option<u32>) -> bool {
        match dict.get("Parent") {
            None => holder.is_none(),
            Some(parent) => {
                let (number, object) = placed(self.document, parent);
                if object.is_null() {
                    holder.is_none()
                } else {
                    number.is_some() && number == holder
                }
            }
        }
    }

    /// Adds the field `dict` below the one at `above`, and has its kids wait.
    fn enter(
        &mut self,
        number: Option<u32>,
        dict: Dictionary,
        above: Option<usize>,
        depth: usize,
    ) -> Option<()> {
        let document = self.document;
        let parent = above.and_then(|above| self.fields.all.get(above));
        let mut is_in_doubt = parent.is_some_and(|parent| parent.is_in_doubt)
            || !self.names_its_parent(&dict, parent.and_then(|parent| parent.number))
            // What is inherited is read no further up than this.
            || depth >= MAX_FIELD_ANCESTRY;
        let prefix = parent.and_then(|parent| parent.name.clone());
        let name = match (document.get_key(&dict, "T"), prefix) {
            (Object::String(partial), prefix) => {
                let partial = pdf_syntax::text_string(&partial);
                let prefix = prefix.as_deref();
                let length = prefix.map_or(0, str::len).saturating_add(partial.len());
                self.names_left = self.names_left.checked_sub(length)?;
                Some(match prefix {
                    Some(prefix) => format!("{prefix}.{partial}").into(),
                    None => partial.into(),
                })
            }
            (Object::Null, prefix) => prefix,
            (_, prefix) => {
                is_in_doubt = true;
                prefix
            }
        };
        let own = document.get_key(&dict, "V");
        let states_a_value = !own.is_null();
        let value = if states_a_value {
            own
        } else {
            parent.map_or(Object::Null, |parent| parent.value.clone())
        };
        // An array that two fields name would have each kid be both's (Table 226's `/Parent`).
        if let Some(array) = dict.get("Kids").and_then(Object::as_reference)
            && !self.arrays.insert(document.place_of(array).0)
        {
            return None;
        }
        let at = self.fields.all.len();
        let kids = document.get_key(&dict, "Kids");
        let kids = kids.as_array().unwrap_or_default();
        let mut widgets = Vec::new();
        for kid in kids {
            steps::step();
            let (kid_number, object) = placed(document, kid);
            let Object::Dictionary(widget) = object else {
                continue;
            };
            // §12.7.4.2: one with no partial name "shall not be considered a field but simply a
            // Widget annotation".
            if !document.get_key(&widget, "T").is_null() {
                self.waiting
                    .push((kid.clone(), Some(at), depth.saturating_add(1)));
                continue;
            }
            if self.is_met(kid_number, number) {
                continue;
            }
            // A widget has no kids; whatever is below this one is not said to be the field's.
            is_in_doubt |= !self.names_its_parent(&widget, number) || widget.get("Kids").is_some();
            widgets.push((kid_number, widget));
        }
        if kids.is_empty() {
            widgets.push((number, dict.clone()));
        }
        self.fields.all.push(Field {
            number,
            dict,
            above,
            name,
            value,
            states_a_value,
            widgets,
            is_in_doubt,
        });
        Some(())
    }

    /// The fields, each in doubt that has something of its own in two places, or is below such a one.
    fn finish(mut self) -> Fields {
        for at in 0..self.fields.all.len() {
            let is_below_one = self.fields.all.get(at).is_some_and(|field| {
                field
                    .above
                    .and_then(|above| self.fields.all.get(above))
                    .is_some_and(|above| above.is_in_doubt)
            });
            let twice = &self.twice;
            if let Some(field) = self.fields.all.get_mut(at) {
                field.is_in_doubt |= is_below_one
                    || (field.widgets.iter())
                        .map(|&(number, _)| number)
                        .chain([field.number])
                        .flatten()
                        .any(|number| twice.contains(&number));
            }
        }
        self.fields
    }
}

/// What one field name of the form says its data value is.
pub(super) struct Said {
    /// The fully qualified name.
    pub(super) name: String,
    /// The value in XFA's terms.
    pub(super) value: Change,
    /// What the updates did to it.
    pub(super) was: Was,
}

/// What the updates did to a field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Was {
    /// It is not what it was.
    Changed,
    /// It is what it was: the field was written for another reason, or its value was changed and
    /// taken back.
    Restated,
    /// Nothing wrote the field.
    LeftAlone,
}

/// One state of the document, and the fields read from it.
#[derive(Clone, Copy)]
struct State<'a> {
    document: &'a Document,
    fields: &'a filling::Fields<'a>,
}

impl State<'_> {
    /// The text of `object`, where it is a text string.
    fn text(self, object: &Object) -> Option<String> {
        let object = self.document.resolve(object);
        object.as_string().map(pdf_syntax::text_string)
    }

    /// The entry `key` of `field`, or of the nearest field above it that has one.
    fn inherited(self, field: &Dictionary, key: &str) -> Object {
        self.fields.inherited_entry(field, key)
    }

    /// The value `value` of the choice field `field` as it exports it: §12.7.5.4's export value of the
    /// item shown under that text, of two under one text the one `/I` names.
    fn chosen(self, field: &Dictionary, value: &Object) -> Option<Change> {
        let options = self.inherited(field, "Opt");
        // An option is its text, or the export value and the text.
        let options: Vec<(Option<String>, String)> = options
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|option| {
                steps::step();
                let option = self.document.resolve(option);
                match option.as_array() {
                    Some([export, label, ..]) => Some((self.text(export), self.text(label)?)),
                    Some(_) => None,
                    None => Some((None, self.text(&option)?)),
                }
            })
            .collect();
        let indices = self.inherited(field, "I");
        let named: Vec<&(Option<String>, String)> = indices
            .as_array()
            .unwrap_or_default()
            .iter()
            .filter_map(|index| {
                let index = self.document.resolve(index).as_integer()?;
                options.get(usize::try_from(index).ok()?)
            })
            .collect();
        let exported = |item: &Object, position: usize| {
            let label = self.text(item)?;
            let is_it = |option: &&(Option<String>, String)| option.1 == label;
            let option = named
                .get(position)
                .copied()
                .filter(is_it)
                .or_else(|| named.iter().copied().find(is_it))
                .or_else(|| options.iter().find(is_it));
            Some(
                option
                    .and_then(|(export, _)| export.clone())
                    .unwrap_or(label),
            )
        };
        Some(match value {
            Object::String(_) => Change::Text(exported(value, 0)?),
            Object::Array(items) => Change::Choices(
                items
                    .iter()
                    .enumerate()
                    .map(|(position, item)| exported(item, position))
                    .collect::<Option<_>>()?,
            ),
            _ => return None,
        })
    }

    /// The places among `widgets` of those whose normal appearance has the state `state`.
    fn with_the_state(self, widgets: &[Dictionary], state: &[u8]) -> BTreeSet<usize> {
        let has_it = |widget: &Dictionary| {
            steps::step();
            let shown = self.document.get_key(widget, "AP");
            let states = shown
                .as_dict()
                .map(|shown| self.document.get_key(shown, "N"));
            states
                .as_ref()
                .and_then(Object::as_dict)
                .is_some_and(|states| states.get_bytes(state).is_some())
        };
        widgets
            .iter()
            .enumerate()
            .filter(|(_, widget)| has_it(widget))
            .map(|(place, _)| place)
            .collect()
    }
}

impl Evidence<'_> {
    /// Every field the form leads to, by its name, with its value in XFA's terms; those that say two
    /// things are left out where no update changed them.
    ///
    /// `None` where the value of a field that an update changed is in doubt: the form does not lead to
    /// it, or two parents do, or it names another parent; two fields of its name do not agree
    /// (§12.7.4.2), or two widgets of it; it is of no kind the data can state.
    pub(super) fn fields_as_data(&self) -> Option<Vec<Said>> {
        let form = Fields::of(self.current)?;
        if self.is_a_value_outside(&form) {
            return None;
        }
        let written: BTreeSet<u32> = self
            .buckets
            .keys()
            // A value that is an object of its own is that of the fields naming it.
            .flat_map(|&number| std::iter::once(number).chain(self.reached.named_by(number)))
            .collect();
        let is_written = |number: Option<u32>| number.is_some_and(|it| written.contains(&it));
        let mut was_written: Vec<bool> = Vec::with_capacity(form.all.len());
        // What each name says: its value where all its fields agree, and what was done to them.
        let mut names: BTreeMap<&str, (Option<Change>, Was)> = BTreeMap::new();
        for field in &form.all {
            steps::step();
            let takes_one_written = !field.states_a_value
                && field
                    .above
                    .and_then(|above| was_written.get(above))
                    .is_some_and(|&above| above);
            let is_it = takes_one_written
                || is_written(field.number)
                || field.widgets.iter().any(|&(number, _)| is_written(number));
            was_written.push(is_it);
            // One that only has others below it shows nothing, and they take its value.
            let Some(name) = field.name.as_deref().filter(|_| !field.widgets.is_empty()) else {
                continue;
            };
            if field_type(self.current, &field.dict).as_deref() == Some("Sig") {
                continue;
            }
            let (value, is_changed) = self.value_of(field, is_it);
            let was = match (is_changed, is_it) {
                (true, _) => Was::Changed,
                (false, true) => Was::Restated,
                (false, false) => Was::LeftAlone,
            };
            names
                .entry(name)
                .and_modify(|(said, before)| {
                    if *said != value {
                        *said = None;
                    }
                    *before = match (*before, was) {
                        (Was::Changed, _) | (_, Was::Changed) => Was::Changed,
                        (Was::Restated, _) | (_, Was::Restated) => Was::Restated,
                        _ => Was::LeftAlone,
                    };
                })
                .or_insert((value, was));
        }
        let mut said = Vec::with_capacity(names.len());
        for (name, (value, was)) in names {
            match value {
                Some(value) => said.push(Said {
                    name: name.to_owned(),
                    value,
                    was,
                }),
                None if was == Was::Changed => return None,
                None => {}
            }
        }
        Some(said)
    }

    /// Whether an update changed the value of a field that the document has and `form` does not lead to:
    /// a widget of a page, say. What nothing names at all is outside the document and is no field.
    fn is_a_value_outside(&self, form: &Fields) -> bool {
        self.buckets
            .iter()
            .filter(|&(number, &bucket)| {
                bucket != Bucket::Added || self.of_the_document.contains(number)
            })
            .flat_map(|(&number, _)| std::iter::once(number).chain(self.reached.named_by(number)))
            .filter_map(|number| self.named_field(number))
            .filter(|(holder, _)| !form.met.contains_key(holder))
            .any(|(holder, field)| {
                // An annotation's `/T` is its title (Table 172).
                let is_one = field_type(self.current, &field).is_some_and(|kind| kind != "Sig");
                is_one
                    && name_above(self.current, &field).is_some()
                    && self.fields_after.inherited_entry(&field, "V") != self.value_before(holder)
            })
    }

    /// The value field `number` had in the signed revision, its own or one from above.
    fn value_before(&self, number: u32) -> Object {
        match self.before(number) {
            Object::Dictionary(was) => self.fields_before.inherited_entry(&was, "V"),
            _ => Object::Null,
        }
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
            let parent = dict.get("Parent").and_then(Object::as_reference)?;
            at = self.current.place_of(parent).0.number;
        }
        None
    }

    /// What `field` says its data value is, `None` where that is in doubt; and whether it is another
    /// than the signed revision's.
    fn value_of(&self, field: &Field, was_written: bool) -> (Option<Change>, bool) {
        let now = State {
            document: self.current,
            fields: &self.fields_after,
        };
        let was = State {
            document: self.signed,
            fields: &self.fields_before,
        };
        let widgets: Vec<Dictionary> = (field.widgets.iter())
            .map(|(_, widget)| widget.clone())
            .collect();
        let widgets_before: Vec<Dictionary> = (field.widgets.iter())
            .map(|&(number, _)| {
                let before = number.map(|number| self.before(number));
                let before = before.as_ref().and_then(Object::as_dict);
                before.cloned().unwrap_or_default()
            })
            .collect();
        // What each widget shows: a value of its own, where it states one, and else the field's.
        let shown = |state: State<'_>, widgets: &[Dictionary], value: &Object| -> Vec<Object> {
            widgets
                .iter()
                .map(|widget| match state.document.get_key(widget, "V") {
                    Object::Null => value.clone(),
                    own => own,
                })
                .collect()
        };
        let value_before = field
            .number
            .map_or(Object::Null, |number| self.value_before(number));
        let shown_now = shown(now, &widgets, &field.value);
        let shown_before = shown(was, &widgets_before, &value_before);
        let one = |shown: &[Object]| match shown {
            [first, rest @ ..] if rest.iter().all(|other| other == first) => Some(first.clone()),
            _ => None,
        };
        let on_before = |state: &[u8]| was.with_the_state(&widgets_before, state);
        let said = one(&shown_now).and_then(|value| {
            Self::change(now, &field.dict, &value, |state| {
                let on = now.with_the_state(&widgets, state);
                // A state that another widget is given, or loses, makes the value another button's.
                let before = on_before(state);
                (before.is_empty() || before == on).then_some(on)
            })
        });
        let dict_before = field.number.map(|number| self.before(number));
        let said_before = one(&shown_before).and_then(|value| {
            let dict = dict_before.as_ref().and_then(Object::as_dict)?;
            Self::change(was, dict, &value, |state| Some(on_before(state)))
        });
        // One written inside another object has no number to be found in the signed revision by.
        let is_changed = if field.number.is_some() {
            shown_now != shown_before || said != said_before
        } else {
            was_written
        };
        (said.filter(|_| !field.is_in_doubt), is_changed)
    }

    /// The value `value` of `field` in the terms an XFA data value needs, as the save that writes one
    /// states it: the value a submission exports, by Table 230's `/Opt` for a button and by §12.7.5.4's
    /// for a choice.
    ///
    /// `None` for a value of another kind than the field's type has, and for a button's whose widgets
    /// with the state, which `on` gives, stand for more than one.
    fn change(
        state: State<'_>,
        field: &Dictionary,
        value: &Object,
        on: impl Fn(&[u8]) -> Option<BTreeSet<usize>>,
    ) -> Option<Change> {
        let kind = field_type(state.document, field)?;
        Some(match (kind.as_str(), value) {
            ("Tx" | "Ch" | "Btn", Object::Null) => Change::Cleared,
            ("Tx", Object::String(text)) => Change::Text(pdf_syntax::text_string(text)),
            ("Ch", value) => state.chosen(field, value)?,
            ("Btn", Object::Name(name)) if name.as_bytes() == b"Off" => Change::Off,
            ("Btn", Object::Name(name)) => {
                let options = state.inherited(field, "Opt");
                let options = options.as_array().unwrap_or_default();
                let exports: BTreeSet<Option<String>> = on(name.as_bytes())?
                    .into_iter()
                    .map(|place| state.text(options.get(place)?))
                    .collect();
                let mut exports = exports.into_iter();
                let export = exports.next().flatten();
                if exports.next().is_some() {
                    return None;
                }
                let own = || String::from_utf8_lossy(name.as_bytes()).into_owned();
                Change::On(export.unwrap_or_else(own))
            }
            _ => return None,
        })
    }
}
