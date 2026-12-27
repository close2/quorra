//! Which signatures each state of a document holds, so that applying one, taking one away and
//! drawing an empty field are told apart (ISO 32000-2 §12.8.2.2.2, Table 257's "signing").

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object};

use super::{Bucket, MAX_FIELD_ANCESTRY, field_type, steps};
use crate::signature::{self, Value};

/// Which of the two states an object is read in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum State {
    /// The revision that was signed.
    Signed,
    /// The document as the file now states it.
    Current,
}

/// The signature a field holds.
#[derive(Debug, Clone)]
pub(super) struct Held {
    /// What it is.
    pub(super) value: Rc<Value>,
    /// The object its dictionary is, where it is one.
    pub(super) number: Option<u32>,
}

/// What the dictionary that is an object of a state holds, `None` where it is no signature.
type ReadSoFar = BTreeMap<(State, u32), Option<Rc<Value>>>;

/// The signatures of the signed revision, and the objects each state keeps them in.
pub(super) struct Signatures<'a> {
    /// The revision that was signed.
    signed: &'a Document,
    /// The document as the file now states it.
    current: &'a Document,
    /// Every signature the signed revision holds, in a field or in §12.8.6's permissions
    /// dictionary.
    held: Vec<Value>,
    /// The dictionaries of those that are objects of their own.
    then: BTreeSet<u32>,
    /// The dictionaries that are a signature field's value in the current state.
    now: BTreeSet<u32>,
    /// The fields and widgets the current state's form leads to ([`FormNow`]).
    fields: BTreeSet<u32>,
    /// The signature fields the update touched that have a new signature somewhere below them.
    above_a_new_one: BTreeSet<u32>,
    /// Those that state a value which a field below them has as well ([`Self::is_taken_below`]).
    taken_below: BTreeSet<u32>,
    /// The dictionaries read so far, since any number of fields may name one.
    read: RefCell<ReadSoFar>,
    /// Which of the current state's are new, for the same reason.
    new: RefCell<BTreeMap<u32, bool>>,
}

/// What tells one signature from another, so that its annotations can be counted: two dictionaries
/// that hold one signature are one of these.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Identity(Vec<(u64, u64)>, Arc<[u8]>);

impl<'a> Signatures<'a> {
    /// Reads both states, `touched` being what the update changed.
    pub(super) fn of(
        signed: &'a Document,
        current: &'a Document,
        touched: &[(u32, Bucket)],
    ) -> Self {
        let (held, then) = signature::held(signed);
        let form = FormNow::of(current);
        let mut now = signature::held(current).1;
        now.extend(form.values);
        let mut found = Self {
            signed,
            current,
            held,
            then,
            now,
            fields: form.fields,
            above_a_new_one: BTreeSet::new(),
            taken_below: BTreeSet::new(),
            read: RefCell::default(),
            new: RefCell::default(),
        };
        let (mut fields, mut with_a_value) = (Vec::new(), Vec::new());
        for &(number, bucket) in touched {
            if bucket != Bucket::Removed
                && let Object::Dictionary(dict) = current.get(current.defined_id(number))
                && field_type(current, &dict).as_deref() == Some("Sig")
            {
                fields.push(number);
                if !matches!(current.get_key(&dict, "V"), Object::Null) {
                    with_a_value.push(number);
                }
            }
        }
        found.above_a_new_one = found.above(fields, |kid| {
            found
                .stated(State::Current, kid)
                .is_some_and(|held| found.is_new(&held))
        });
        found.taken_below = found.above(with_a_value, |kid| {
            kid.get("T").is_some() && matches!(current.get_key(kid, "V"), Object::Null)
        });
        found
    }

    /// Those of `fields`, and of what their `/Kids` lead to, that have one below them of which `is_one`
    /// is true.
    ///
    /// Each object, a field or a `/Kids` array of its own, is entered once and its members are read
    /// once, however many fields name it. So the walk costs the kids the file states and needs no
    /// bound: §12.7.4.1 has none, and a walk that stopped short would have to call a field unsigned
    /// without having looked (ADR 9829). What holds such a one is then followed back up to every
    /// field it hangs under.
    fn above(&self, fields: Vec<u32>, is_one: impl Fn(&Dictionary) -> bool) -> BTreeSet<u32> {
        let current = self.current;
        let mut entered: BTreeSet<u32> = fields.iter().copied().collect();
        let mut waiting = fields;
        let mut hangs_under: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut above: BTreeSet<u32> = BTreeSet::new();
        while let Some(number) = waiting.pop() {
            // What is written inside the object is part of it: its kids, theirs, and no reference.
            let mut written_here = vec![current.get(current.defined_id(number))];
            while let Some(object) = written_here.pop() {
                let members: Vec<Object> = match &object {
                    Object::Array(kids) => kids.to_vec(),
                    Object::Dictionary(dict) => dict.get("Kids").cloned().into_iter().collect(),
                    _ => continue,
                };
                for member in members {
                    steps::step();
                    if let Object::Dictionary(kid) = current.resolve(&member)
                        && is_one(&kid)
                    {
                        above.insert(number);
                    }
                    if let Object::Reference(id) = member {
                        hangs_under.entry(id.number).or_default().push(number);
                        if entered.insert(id.number) {
                            waiting.push(id.number);
                        }
                    } else {
                        written_here.push(member);
                    }
                }
            }
        }
        let mut waiting: Vec<u32> = above.iter().copied().collect();
        while let Some(number) = waiting.pop() {
            for &parent in hangs_under.get(&number).into_iter().flatten() {
                steps::step();
                if above.insert(parent) {
                    waiting.push(parent);
                }
            }
        }
        above
    }

    /// The signature that is the `/V` which `dict` states itself.
    fn stated(&self, state: State, dict: &Dictionary) -> Option<Held> {
        let document = self.document(state);
        let entry = dict.get("V")?;
        let number = entry.as_reference().map(|id| id.number);
        let read = || {
            let value = document.resolve(entry);
            Some(Rc::new(Value::of(document, value.as_dict()?)?))
        };
        let value = match number {
            Some(number) => self
                .read
                .borrow_mut()
                .entry((state, number))
                .or_insert_with(read)
                .clone(),
            None => read(),
        }?;
        Some(Held { value, number })
    }

    /// The signature that is the value of the field or widget `dict`, its own or, `/V` being
    /// inheritable (Table 226), the one above it.
    pub(super) fn value_of(&self, state: State, dict: &Dictionary) -> Option<Held> {
        self.stated(state, &self.valued(state, dict)?)
    }

    /// `dict`, or the field above it, that states the value which the field or widget `dict` has,
    /// whether or not that is a signature; `None` where it has none.
    fn valued(&self, state: State, dict: &Dictionary) -> Option<Dictionary> {
        let document = self.document(state);
        let mut here = dict.clone();
        for _ in 0..MAX_FIELD_ANCESTRY {
            if !matches!(document.get_key(&here, "V"), Object::Null) {
                return Some(here);
            }
            let parent = document.get_key(&here, "Parent");
            here = parent.as_dict()?.clone();
        }
        None
    }

    /// Whether the current state's form leads to the field that states the signature of the field or
    /// widget `dict`, object `number`: to that object, or to the one above it whose `/V` it takes.
    ///
    /// §12.7.5.5 has a signature be a signature field's value, and Table 224's `/Fields` is where the
    /// document's fields are. A widget on a page that the form does not lead to shows a seal over a
    /// value which no list of the document's signatures holds and nobody is asked to check
    /// (ADR 10378).
    pub(super) fn is_in_the_form(&self, number: u32, dict: &Dictionary) -> bool {
        let (mut here, mut number) = (dict.clone(), Some(number));
        for _ in 0..MAX_FIELD_ANCESTRY {
            if !matches!(self.current.get_key(&here, "V"), Object::Null) {
                break;
            }
            let Some(parent) = here.get("Parent").cloned() else {
                break;
            };
            let Object::Dictionary(above) = self.current.resolve(&parent) else {
                break;
            };
            // A form that leads to the kid led there through the field above it.
            if number.is_some_and(|number| self.fields.contains(&number)) {
                return true;
            }
            (here, number) = (above, parent.as_reference().map(|id| id.number));
        }
        number.is_some_and(|number| self.fields.contains(&number))
    }

    /// Whether `held`, a signature of the current state, is one the signed revision did not hold.
    pub(super) fn is_new(&self, held: &Held) -> bool {
        let is_new = || self.is_a_new_signature(held.number, &held.value);
        match held.number {
            Some(number) => *self.new.borrow_mut().entry(number).or_insert_with(is_new),
            None => is_new(),
        }
    }

    /// Whether `value`, of object `number` where it is one, is a signature and not among those the
    /// signed revision held. A dictionary with a `/Contents` and no `/ByteRange` is any other
    /// object, a note among them.
    ///
    /// The walk that lists those stops at a depth and a number, so the signed revision's own
    /// object of that number is asked as well: a signature it states there was seen by the
    /// signer, whatever field an update has name it (ADR 9898).
    fn is_a_new_signature(&self, number: Option<u32>, value: &Value) -> bool {
        let stood_there = || {
            let object = self.signed.get(self.signed.defined_id(number?));
            Value::of(self.signed, object.as_dict()?)
        };
        value.covers_something()
            && !self.held.iter().any(|held| held.is(value))
            && !stood_there().is_some_and(|before| before.is(value))
    }

    /// Whether object `number` was a signature's dictionary in the signed revision.
    pub(super) fn was_one(&self, number: u32) -> bool {
        self.then.contains(&number)
    }

    /// Whether the dictionary `dict`, object `number` of the current state, is a signature field's
    /// value and a signature the signed revision did not hold.
    pub(super) fn is_a_new_value(&self, number: u32, dict: &Dictionary) -> bool {
        self.now.contains(&number)
            && Value::of(self.current, dict)
                .is_some_and(|value| self.is_a_new_signature(Some(number), &value))
    }

    /// Whether the current state's field `number` states a value and a field below it states none, and
    /// so has that value as well.
    ///
    /// ISO 32000-2 §12.7.4.1 has the values of inheritable entries be "taken from those of its parent in
    /// the field hierarchy", Table 226's `/V` among them, and §12.7.4.2 makes a dictionary with a `/T` of
    /// its own a field and any other a widget. A signature written so is the value of a field that
    /// nobody signed (ADR 10594).
    pub(super) fn is_taken_below(&self, number: u32) -> bool {
        self.taken_below.contains(&number)
    }

    /// Whether the added field `dict`, object `number`, or a field below it, holds a signature the
    /// signed revision did not, and the form leads there. One that has any other value holds none,
    /// whatever is below it: §12.7.5.5 has a signature field's `/V` be a signature.
    pub(super) fn gains_one(&self, number: u32, dict: &Dictionary) -> bool {
        self.is_in_the_form(number, dict)
            && match self.value_of(State::Current, dict) {
                Some(held) => self.is_new(&held),
                None => {
                    self.above_a_new_one.contains(&number)
                        && self.valued(State::Current, dict).is_none()
                }
            }
    }

    /// The signature the widget or field `dict` of the current state shows.
    pub(super) fn identity(&self, dict: &Dictionary) -> Option<Identity> {
        let held = self.value_of(State::Current, dict)?;
        let (covered, contents) = held.value.identity();
        Some(Identity(covered.to_vec(), Arc::clone(contents)))
    }

    /// The document as it is in `state`.
    fn document(&self, state: State) -> &'a Document {
        match state {
            State::Signed => self.signed,
            State::Current => self.current,
        }
    }
}

/// The objects the current state's interactive form leads to.
#[derive(Default)]
struct FormNow {
    /// Its fields and their widgets: the members of `/Fields`, and of `/Kids` below them.
    fields: BTreeSet<u32>,
    /// The objects that are the `/V` of one of them.
    values: BTreeSet<u32>,
}

impl FormNow {
    /// Walks the form of `document`, each object of it entered once, so the walk costs what the file
    /// states and needs no other bound.
    fn of(document: &Document) -> Self {
        let mut found = Self::default();
        let Ok(catalog) = document.catalog() else {
            return found;
        };
        let form = document.get_key(&catalog, "AcroForm");
        let Some(fields) = form.as_dict().and_then(|form| form.get("Fields")) else {
            return found;
        };
        // Arrays of fields, one of which may be an object of its own that several fields name.
        let mut arrays = vec![fields.clone()];
        let mut entered = BTreeSet::new();
        while let Some(array) = arrays.pop() {
            if let Object::Reference(id) = array
                && !entered.insert(id.number)
            {
                continue;
            }
            let resolved = document.resolve(&array);
            for member in resolved.as_array().unwrap_or_default() {
                steps::step();
                if let Object::Reference(id) = member
                    && !found.fields.insert(id.number)
                {
                    continue;
                }
                let Object::Dictionary(field) = document.resolve(member) else {
                    continue;
                };
                if let Some(Object::Reference(value)) = field.get("V") {
                    found.values.insert(value.number);
                }
                arrays.extend(field.get("Kids").cloned());
            }
        }
        found
    }
}
