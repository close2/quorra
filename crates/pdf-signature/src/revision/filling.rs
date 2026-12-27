//! What filling a field in writes, by the type of the field (ISO 32000-2 §12.8.2.2.2, Table 257's
//! "filling in forms").
//!
//! Four entries are any field's ([`FILLING_WRITES`]). Two types of field have their value said a
//! second time by an entry of their own, which the standard then requires: the items chosen in a list
//! (Table 234's `/I`) and the text of a rich text field (Table 228's `/RV`). Each is filling in where
//! it says what the value says (ADR 10435).
//!
//! Any number of fields may name one value, one list of options or one array of kids (§7.3.10), and
//! each may be as long as the file. [`Fields`] therefore asks what is an object of its own once, and
//! keeps the answer and not the text (ADR 10468).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId, text_string};

use super::claim::{Claims, Stands};
use super::defaults::inherited;
use super::part::{Part, is_an_appearance};
use super::{Evidence, FILLING_WRITES, Kind, MAX_FIELD_ANCESTRY, can_be_a_value, named_in, steps};
use crate::cms::Digest;
use crate::xml::unescape;

/// Table 231's `RichText`, bit 26.
const RICH_TEXT: i64 = 1 << 25;

/// Table 233's `Combo`, bit 18, and `Edit`, bit 19: a field that takes a text its options do not hold.
const EDITABLE: i64 = 1 << 17 | 1 << 18;

/// The digest of a text, which stands for it: a file may name one long text from every field, and
/// what is kept of each object asked is as long as this.
type Text = [u8; 32];

/// What a field's value says: its octets, and its words.
type Plain = Option<(Text, Text)>;

/// What a rich text string says: its octets, and its words in each encoding it may be in.
type Marked = Option<(Text, Vec<Text>)>;

/// Which names of an item are asked for.
type NamesOf = dyn Fn(&[Text]) -> Vec<Text>;

/// A name: what stands for it, and its octets.
type State = Option<(Text, Rc<[u8]>)>;

/// The state of a button that is not on, which is what one without a value or a state is in.
const OFF: &[u8] = b"Off";

/// The kids of an array by the field each names as its `/Parent`.
type Kids = Rc<BTreeMap<u32, BTreeSet<u32>>>;

/// What stands somewhere any number of fields may share it, by which an answer about it is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum At {
    /// An object, named by its number.
    Object(ObjectId),
    /// An entry written in this object, which is a field that others name as the one above them.
    In(ObjectId),
}

/// A member of what stands there, by its index.
type Member = (At, usize);

/// The index of an object itself, in place of a member's.
const ITSELF: usize = usize::MAX;

/// Where a choice is stated: the items chosen, the value, and the options where others may have them.
type Choice = (At, At, Option<At>);

/// What a field's value comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Value {
    /// Whether it may be one ([`can_be_a_value`]).
    is_one: bool,
    /// What it says, as [`super::same_value`] has two be the same.
    says: Text,
}

/// The fields of one state of the document, and what has been asked of the objects they share.
pub(super) struct Fields<'d> {
    /// The state.
    document: &'d Document,
    /// The text of each string asked.
    texts: RefCell<BTreeMap<At, Option<Text>>>,
    /// The texts of each list of options asked.
    offered: RefCell<BTreeMap<At, Rc<BTreeSet<Text>>>>,
    /// Whether the items an `/I` identifies are those a `/V` names, of the options.
    chosen: RefCell<BTreeMap<Choice, bool>>,
    /// What each value and each rich text string says.
    plain: RefCell<BTreeMap<At, Plain>>,
    /// The same of rich text strings.
    marked: RefCell<BTreeMap<At, Marked>>,
    /// The members of an array of options, as the names each has.
    members: RefCell<BTreeMap<Member, Vec<Text>>>,
    /// Those of a value, as the text each is.
    members_of_values: RefCell<BTreeMap<Member, Option<Text>>>,
    /// The values of fields.
    values: RefCell<BTreeMap<At, Value>>,
    /// The values of buttons, and the states of their widgets, as names.
    states: RefCell<BTreeMap<At, State>>,
    /// Whether a dictionary of appearances has a state.
    has: RefCell<BTreeMap<(At, Text), bool>>,
    /// The arrays of kids.
    kids: RefCell<BTreeMap<At, Kids>>,
}

/// The answer `kept` has for `at`, found by `find` where it has none; found each time for what is
/// written where it stands, whose length is its field's own.
fn once<K: Copy + Ord, T: Clone>(
    kept: &RefCell<BTreeMap<K, T>>,
    at: Option<K>,
    find: impl FnOnce() -> T,
) -> T {
    let Some(at) = at else {
        return find();
    };
    if let Some(found) = kept.borrow().get(&at) {
        return found.clone();
    }
    let found = find();
    kept.borrow_mut().insert(at, found.clone());
    found
}

/// `text` as what stands for it.
fn digest(text: &[u8]) -> Text {
    steps::steps(text.len());
    let mut found = [0; 32];
    for (at, octet) in found.iter_mut().zip(Digest::Sha256.compute(&[text])) {
        *at = octet;
    }
    found
}

/// Writes `object` so that two come to the same octets where [`super::same_value`] has them say the
/// same.
fn written(object: &Object, out: &mut Vec<u8>) {
    steps::step();
    let mut counted = |tag: u8, length: usize| {
        out.push(tag);
        out.extend(length.to_be_bytes());
    };
    match object {
        Object::Null => out.push(b'0'),
        Object::Boolean(value) => out.extend([b'b', u8::from(*value)]),
        // One number has two written forms (§7.3.3).
        Object::Integer(number) => out.extend(format!("n{number};").bytes()),
        Object::Real(number) => out.extend(format!("n{};", number + 0.0).bytes()),
        Object::String(text) => {
            counted(b's', text.len());
            out.extend_from_slice(text);
        }
        Object::Name(name) => {
            counted(b'/', name.as_bytes().len());
            out.extend_from_slice(name.as_bytes());
        }
        Object::Array(members) => {
            counted(b'[', members.len());
            for member in members.iter() {
                written(member, out);
            }
        }
        Object::Dictionary(dict) => written_entries(dict, out),
        Object::Stream(stream) => {
            counted(b'~', stream.data.len());
            out.extend_from_slice(&stream.data);
            out.push(u8::from(stream.decryption_failed));
            written_entries(&stream.dict, out);
        }
        Object::Reference(id) => out.extend(format!("r{} {};", id.number, id.generation).bytes()),
    }
}

/// [`written`] of the entries of a dictionary, in one order.
fn written_entries(dict: &Dictionary, out: &mut Vec<u8>) {
    let entries: BTreeMap<&[u8], &Object> = dict
        .iter()
        .map(|(key, value)| (key.as_bytes(), value))
        .collect();
    out.push(b'<');
    out.extend(entries.len().to_be_bytes());
    for (key, value) in entries {
        out.extend(key.len().to_be_bytes());
        out.extend_from_slice(key);
        written(value, out);
    }
}

impl<'d> Fields<'d> {
    /// The fields of `document`, of which nothing has been asked.
    pub(super) fn of(document: &'d Document) -> Self {
        Self {
            document,
            texts: RefCell::default(),
            offered: RefCell::default(),
            chosen: RefCell::default(),
            plain: RefCell::default(),
            marked: RefCell::default(),
            members: RefCell::default(),
            members_of_values: RefCell::default(),
            values: RefCell::default(),
            states: RefCell::default(),
            has: RefCell::default(),
            kids: RefCell::default(),
        }
    }

    /// The object at `key` of `field`, and where it is kept by where it is an object of its own.
    fn stated(&self, field: &Dictionary, key: &str) -> (Object, Option<At>) {
        (
            self.document.get_key(field, key),
            field
                .get(key)
                .and_then(Object::as_reference)
                .map(At::Object),
        )
    }

    /// What `field` or the nearest field above it states at `key`, and where, but for an entry written
    /// in `field` itself.
    fn inherited(&self, field: &Dictionary, key: &str) -> (Object, Option<At>) {
        let (mut here, mut holder) = (field.clone(), None);
        for _ in 0..MAX_FIELD_ANCESTRY {
            steps::step();
            let (found, own) = self.stated(&here, key);
            if !found.is_null() {
                return (found, own.or(holder));
            }
            let above = here.get("Parent").and_then(Object::as_reference);
            let Object::Dictionary(parent) = self.document.get_key(&here, "Parent") else {
                break;
            };
            (here, holder) = (parent, above.map(At::In).or(holder));
        }
        (Object::Null, None)
    }

    /// What `field` or the nearest field above it states at `key`.
    pub(super) fn inherited_entry(&self, field: &Dictionary, key: &str) -> Object {
        self.inherited(field, key).0
    }

    /// What the value of `field` comes to, its own or that of a field above it.
    fn value(&self, field: &Dictionary) -> Value {
        let (value, at) = self.inherited(field, "V");
        once(&self.values, at, || {
            let mut says = Vec::new();
            written(&value, &mut says);
            Value {
                is_one: can_be_a_value(self.document, &value),
                says: digest(&says),
            }
        })
    }

    /// Whether the value of `field` is that of `earlier`, a field of the state `before`.
    pub(super) fn has_the_value_of(
        &self,
        field: &Dictionary,
        before: &Fields<'_>,
        earlier: &Dictionary,
    ) -> bool {
        self.value(field).says == before.value(earlier).says
    }

    /// Whether the value of `field` may be one of a field that is no signature field.
    pub(super) fn has_a_value(&self, field: &Dictionary) -> bool {
        self.value(field).is_one
    }

    /// The text of a string, as one encoding of it, so that two writings of one text are one.
    fn text(&self, object: &Object) -> Option<Text> {
        once(
            &self.texts,
            object.as_reference().map(At::Object),
            || match self.document.resolve(object) {
                Object::String(bytes) => Some(digest(text_string(&bytes).as_bytes())),
                _ => None,
            },
        )
    }

    /// The names of the option at `index` of those at `options`: its export value and the one shown, or
    /// the one text that is both.
    fn names(&self, options: Option<At>, index: usize, option: &Object) -> Vec<Text> {
        // The strings of an option written in an array have no number, and the array may be anybody's.
        let at = match option {
            Object::Reference(id) => Some((At::Object(*id), ITSELF)),
            _ => options.map(|options| (options, index)),
        };
        once(&self.members, at, || match self.document.resolve(option) {
            // Table 234: "an array consisting of two text strings".
            Object::Array(pair) => pair
                .iter()
                .take(2)
                .filter_map(|name| self.text(name))
                .collect(),
            _ => self.text(option).into_iter().collect(),
        })
    }

    /// Whether the items `/I` identifies are those the value names, or it identifies none and is
    /// gone.
    ///
    /// ISO 32000-2 Table 234 has `/I` be "an array of integers, sorted in ascending order, representing
    /// the zero-based indices in the Opt array of the currently selected option items". An item's name
    /// is the second of its two strings where it has two, and programs write its export value, the
    /// first, as often; either names it. A text typed into the field is no item's, and none is then
    /// selected.
    fn names_the_items(&self, field: &Dictionary) -> bool {
        let (chosen, chosen_at) = self.stated(field, "I");
        let chosen = match chosen {
            Object::Null => return true,
            Object::Array(chosen) => chosen,
            _ => return false,
        };
        let (value, value_at) = self.stated(field, "V");
        let several;
        let values: &[Object] = match &value {
            Object::Null => &[],
            Object::Array(values) => values,
            one => {
                // By its number, which its text is kept by.
                several = [field.get("V").cloned().unwrap_or_else(|| one.clone())];
                &several
            }
        };
        let (options, options_at) = self.inherited(field, "Opt");
        let options = options.as_array().unwrap_or_default();
        if chosen.is_empty()
            && let [typed] = values
        {
            let flags = inherited(self.document, field, "Ff")
                .as_integer()
                .unwrap_or(0);
            return flags & EDITABLE == EDITABLE
                && self
                    .text(typed)
                    .is_some_and(|typed| !self.offers(options, options_at).contains(&typed));
        }
        // Where one of the two is written in the field, both are as long as what is written there.
        if chosen.len() != values.len() {
            return false;
        }
        let find = || self.are_the_items(&chosen, (values, value_at), (options, options_at));
        let (Some(chosen_at), Some(value_at)) = (chosen_at, value_at) else {
            return find();
        };
        let shared = (chosen_at, value_at, options_at);
        if let Some(&found) = self.chosen.borrow().get(&shared) {
            return found;
        }
        let found = find();
        self.chosen.borrow_mut().insert(shared, found);
        found
    }

    /// Every text of the options, each a name of one of them.
    fn offers(&self, options: &[Object], at: Option<At>) -> Rc<BTreeSet<Text>> {
        once(&self.offered, at, || {
            let names = options.iter().enumerate().flat_map(|(index, option)| {
                steps::step();
                self.names(at, index, option)
            });
            Rc::new(names.collect())
        })
    }

    /// Whether the indices `chosen` ascend and name each of `values` once, as many as they are.
    fn are_the_items(
        &self,
        chosen: &[Object],
        (values, value_at): (&[Object], Option<At>),
        (options, options_at): (&[Object], Option<At>),
    ) -> bool {
        let mut last = None;
        // The options first: they end where a field's own few do, however long the other two are.
        let mut items = Vec::new();
        for index in chosen {
            steps::step();
            let index = self.document.resolve(index).as_integer();
            let Some(index) = index.and_then(|index| usize::try_from(index).ok()) else {
                return false;
            };
            if last.replace(index).is_some_and(|last| last >= index) {
                return false;
            }
            let Some(option) = options.get(index) else {
                return false;
            };
            items.push(self.names(options_at, index, option));
        }
        let mut named: BTreeMap<Text, usize> = BTreeMap::new();
        for (index, value) in values.iter().enumerate() {
            steps::step();
            let at = value_at.map(|value| (value, index));
            let text = once(&self.members_of_values, at, || self.text(value));
            let Some(value) = text else {
                return false;
            };
            let times = named.entry(value).or_default();
            *times = times.saturating_add(1);
        }
        // Both are in the order of the options where a program followed the table; a value written in
        // another order names the same items, so each item is taken off the values left. A name may be
        // one item's export value and be shown for another, so each kind of name is asked for all of
        // them before the two are mixed.
        let first = |names: &[Text]| names.first().copied().into_iter().collect();
        let shown = |names: &[Text]| names.last().copied().into_iter().collect();
        let kinds: [&NamesOf; 3] = [&first, &shown, &<[Text]>::to_vec];
        kinds.iter().any(|kind| {
            let mut left = named.clone();
            items.iter().all(|names| {
                steps::step();
                kind(names).iter().any(|name| {
                    left.get_mut(name)
                        .filter(|times| **times > 0)
                        .map(|times| *times = times.saturating_sub(1))
                        .is_some()
                })
            })
        })
    }

    /// Whether `field` is a rich text field whose rich text string says another text than its value.
    ///
    /// Its style is the widget's to change at level 3, and its words are the form's (ADR 10435).
    pub(super) fn says_another_text(&self, field: &Dictionary) -> bool {
        self.is_rich(field) && !self.says_the_value(field)
    }

    /// Whether `field` has the `RichText` flag, without which Table 228's `/RV` is no text of it.
    fn is_rich(&self, field: &Dictionary) -> bool {
        inherited(self.document, field, "Ff")
            .as_integer()
            .unwrap_or(0)
            & RICH_TEXT
            != 0
    }

    /// The octets of a text a field holds, nothing for one it lacks; `None` for what is no text.
    fn octets(&self, stated: &Object) -> Option<Cow<'static, [u8]>> {
        match stated {
            Object::Null => Some(Cow::Borrowed(&[])),
            Object::String(bytes) => Some(Cow::Owned(bytes.to_vec())),
            Object::Stream(stream) => self
                .document
                .decoded_stream_data(stream)
                .map(|data| Cow::Owned(data.to_vec())),
            _ => None,
        }
    }

    /// Whether the rich text string of `field` says what its value says, or both are gone.
    ///
    /// ISO 32000-2 Table 231, of the `RichText` flag: "If the field has a value, the RV entry of the
    /// field dictionary" ... "shall specify the rich text string". So one that says another text is not
    /// that value's: a reader that draws the field from it (§12.7.4.3 has it "regenerated each time the
    /// value is changed") shows words the value does not hold. White space is where the two may differ,
    /// since a paragraph is an element in one and a line end in the other.
    fn says_the_value(&self, field: &Dictionary) -> bool {
        let bare = |text: &str| -> Text {
            let text: String = text.split_whitespace().collect();
            digest(text.as_bytes())
        };
        let (value, at) = self.stated(field, "V");
        let value = once(&self.plain, at, || {
            let value = self.octets(&value)?;
            Some((digest(&value), bare(&text_string(&value))))
        });
        let (rich, at) = self.stated(field, "RV");
        let rich = once(&self.marked, at, || {
            let rich = self.octets(&rich)?;
            // XML is UTF-8 where it says nothing (XML 1.0 section 4.3.3), and a text string is not.
            let readings = [
                std::str::from_utf8(&rich).ok().map(Cow::Borrowed),
                Some(Cow::Owned(text_string(&rich))),
            ];
            let words = readings
                .into_iter()
                .flatten()
                .filter_map(|rich| words(&rich).map(|rich| bare(&rich)));
            Some((digest(&rich), words.collect()))
        });
        let (Some((value, words)), Some((rich, readings))) = (value, rich) else {
            return false;
        };
        value == rich || readings.contains(&words)
    }

    /// The kids of field `number`, which is `field`, that name it as their parent (§12.7.4.1).
    fn kids(&self, number: u32, field: &Dictionary) -> Vec<(u32, Dictionary)> {
        let (kids, at) = self.stated(field, "Kids");
        let kids: Kids = once(&self.kids, at, || {
            let mut by_parent: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
            for kid in kids.as_array().unwrap_or_default() {
                steps::step();
                if let Some(kid) = kid.as_reference()
                    && let Object::Dictionary(dict) = self.document.get(kid)
                    && let Some(parent) = dict.get("Parent").and_then(Object::as_reference)
                {
                    by_parent
                        .entry(parent.number)
                        .or_default()
                        .insert(kid.number);
                }
            }
            Rc::new(by_parent)
        });
        kids.get(&number)
            .into_iter()
            .flatten()
            .filter_map(|&kid| {
                steps::step();
                match self.document.get(self.document.defined_id(kid)) {
                    Object::Dictionary(dict) => Some((kid, dict)),
                    _ => None,
                }
            })
            .collect()
    }

    /// The widgets of field `number`, which is `field`: its kids that have no name of their own
    /// (§12.7.4.1), or itself where it has none.
    pub(super) fn widgets(&self, number: u32, field: &Dictionary) -> Vec<(u32, Dictionary)> {
        let mut own = self.kids(number, field);
        own.retain(|(_, kid)| kid.get("T").is_none());
        if own.is_empty() {
            return vec![(number, field.clone())];
        }
        own
    }

    /// The fields below field `number` that take their value from it or from one above it (Table 226's
    /// `/V` is inheritable): its kids that have a name of their own and state none.
    fn below(&self, number: u32) -> Vec<u32> {
        let Object::Dictionary(field) = self.document.get(self.document.defined_id(number)) else {
            return Vec::new();
        };
        self.kids(number, &field)
            .into_iter()
            .filter(|(_, kid)| kid.get("T").is_some() && kid.get("V").is_none())
            .map(|(kid, _)| kid)
            .collect()
    }

    /// What of field `number` shows another answer than its value: each widget that is in another
    /// state, and the field itself where none of them is in the one its value names.
    ///
    /// ISO 32000-2 §12.7.5.2.4: "The parent field's V entry holds a name object corresponding to the
    /// appearance state of whichever child field is currently in the on state". One radio button is off
    /// beside the one that is chosen, whose state may have its name too (Table 229's `RadiosInUnison`),
    /// so a set is asked whether one of it is on, and a check box is asked alone.
    ///
    /// A value that no button has a state for is an answer that the form holds and no button shows. That
    /// is said of the field that states the value: a box of a name of its own that takes it from above
    /// is one of several it may speak of. An empty name is no answer. A button that states no `/AS` shows
    /// the state of the value where it has one (ADR 9798).
    fn shown_otherwise(&self, number: u32) -> BTreeSet<Otherwise> {
        /// Table 229's Radio, bit 16, and Pushbutton, bit 17.
        const RADIO: i64 = 1 << 15;
        const PUSHBUTTON: i64 = 1 << 16;
        let mut found = BTreeSet::new();
        let Object::Dictionary(field) = self.document.get(self.document.defined_id(number)) else {
            return found;
        };
        let flags = inherited(self.document, &field, "Ff")
            .as_integer()
            .unwrap_or(0);
        let is_a_button = matches!(
            inherited(self.document, &field, "FT"),
            Object::Name(kind) if kind.as_bytes() == b"Btn"
        );
        if !is_a_button || flags & PUSHBUTTON != 0 {
            return found;
        }
        let Some((value, state_of_it)) = self.name(self.inherited(&field, "V")) else {
            return found;
        };
        let off = digest(OFF);
        // Whether a button has the state of the value, one is in it, and one states what it is in.
        let (mut offers, mut is_on, mut is_shown) = (false, false, false);
        for (number, widget) in self.widgets(number, &field) {
            let state = self.stated(&widget, "AS");
            if state.0.is_null() {
                is_on |= self.has_the_state(&widget, &value, &state_of_it);
            }
            if !matches!(state.0, Object::Name(_)) {
                continue;
            }
            let Some((state, _)) = self.name(state) else {
                continue;
            };
            is_shown = true;
            if state == value {
                is_on = true;
            } else if state != off {
                found.insert(Otherwise::Widget(number));
            } else if self.has_the_state(&widget, &value, &state_of_it) {
                offers = true;
                if flags & RADIO == 0 {
                    found.insert(Otherwise::Widget(number));
                }
            }
        }
        let is_of_none = is_shown
            && !offers
            && value != off
            && !state_of_it.is_empty()
            && field.get("V").is_some();
        if !is_on && (is_of_none || offers && flags & RADIO != 0) {
            found.insert(Otherwise::Set);
        }
        found
    }

    /// The name that `stated` is, or stands for: a button's value, or its widget's state. Both default
    /// to `Off`. `None` for what is no name.
    fn name(&self, (stated, at): (Object, Option<At>)) -> State {
        once(&self.states, at, || {
            let name: Rc<[u8]> = match stated {
                Object::Name(name) => name.as_bytes().into(),
                Object::String(name) => text_string(&name).into_bytes().into(),
                Object::Null => OFF.into(),
                _ => return None,
            };
            Some((digest(&name), name))
        })
    }

    /// Whether the normal appearance of `widget` has the state `state`, `value` being what stands for
    /// that name.
    fn has_the_state(&self, widget: &Dictionary, value: &Text, state: &[u8]) -> bool {
        let (shown, shown_at) = self.stated(widget, "AP");
        let Object::Dictionary(shown) = shown else {
            return false;
        };
        let (states, states_at) = self.stated(&shown, "N");
        let at = match (states_at, shown_at) {
            (Some(at), _) => Some(at),
            (None, Some(At::Object(shown))) => Some(At::In(shown)),
            _ => None,
        };
        once(&self.has, at.map(|at| (at, *value)), || {
            // Looking up reads no more of a name than those of the dictionary are long, and one that a
            // widget writes itself is as long as the widget.
            if at.is_some() {
                steps::steps(state.len());
            }
            states
                .as_dict()
                .is_some_and(|states| states.get_bytes(state).is_some())
        })
    }
}

/// What of a field shows another answer than its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Otherwise {
    /// This widget is in another state.
    Widget(u32),
    /// None of its buttons is in the state its value names.
    Set,
}

/// Whether an update that moved the entries `moved` of a field of type `field`, `was` in the signed
/// state and `now` in the current one, filled it in and did nothing else to it.
pub(super) fn is_filling<'k>(
    evidence: &Evidence<'_>,
    field: &str,
    (was, now): (&Dictionary, &Dictionary),
    moved: impl Iterator<Item = &'k [u8]> + Clone,
) -> bool {
    let (before, after) = (&evidence.fields_before, &evidence.fields_after);
    // An entry that says the value again was written with it, or changes what stood.
    let with_a_value = moved.clone().any(|key| key == b"V");
    moved.into_iter().all(|key| {
        // An appearance written there is one (§12.5.5), as one of its own object is asked to be.
        if key == b"AP" {
            return match now.get("AP") {
                None | Some(Object::Reference(_)) => true,
                Some(shown) => is_an_appearance(shown, 0),
            };
        }
        // Of two items with one export value the other is chosen by `/I` alone (Table 234), where it
        // named what the value names and still does.
        let chooses = || {
            after.names_the_items(now)
                && (with_a_value
                    || !evidence.current.get_key(now, "I").is_null() && before.names_the_items(was))
        };
        named_in(&FILLING_WRITES, key)
            || match (field, key) {
                ("Ch", b"I") => chooses(),
                ("Ch", b"TI") => {
                    with_a_value
                        && matches!(
                            evidence.current.get_key(now, "TI"),
                            Object::Null | Object::Integer(0..)
                        )
                }
                ("Tx", b"RV") => with_a_value && after.is_rich(now) && after.says_the_value(now),
                _ => false,
            }
    })
}

/// The character data of the XML document `markup`, in its order; `None` where it is none, or
/// declares a document type.
fn words(markup: &str) -> Option<String> {
    let mut words = String::new();
    let (mut depth, mut elements) = (0_usize, 0_usize);
    for token in xmlparser::Tokenizer::from(markup) {
        steps::step();
        match token.ok()? {
            xmlparser::Token::DtdStart { .. } | xmlparser::Token::EmptyDtd { .. } => return None,
            xmlparser::Token::ElementStart { .. } => {
                depth = depth.saturating_add(1);
                elements = elements.saturating_add(1);
            }
            xmlparser::Token::ElementEnd {
                end: xmlparser::ElementEnd::Empty | xmlparser::ElementEnd::Close(..),
                ..
            } => depth = depth.checked_sub(1)?,
            xmlparser::Token::Text { text } => unescape(text.as_str(), &mut words),
            xmlparser::Token::Cdata { text, .. } => words.push_str(text.as_str()),
            _ => {}
        }
    }
    (depth == 0 && elements > 0).then_some(words)
}

/// [`super::Comparison::shows_another_state`].
///
/// A radio button's widgets are its field's `/Kids`, and an update may write the value or the widgets,
/// so a changed object is asked as a field and with the field it names as its parent, each once. An
/// annotation modified is asked too: a button whose rectangle moved is one.
pub(super) fn shows_another_state(evidence: &Evidence<'_>, claims: &Claims) -> bool {
    let mut asked = BTreeSet::new();
    let differs = |field: u32, what: &dyn Fn(&Otherwise) -> bool| {
        let mut now = evidence.fields_after.shown_otherwise(field);
        now.retain(what);
        !now.is_empty() && !now.is_subset(&evidence.fields_before.shown_otherwise(field))
    };
    // Each field once, and with it those that take their value from it.
    let mut ask = |field: u32| {
        let mut waiting = vec![field];
        while let Some(field) = waiting.pop() {
            if !asked.insert(field) {
                continue;
            }
            if differs(field, &|_| true) {
                return true;
            }
            waiting.extend(evidence.fields_after.below(field));
        }
        false
    };
    claims.objects().any(|(number, claim)| {
        if !matches!(
            claim.kind,
            Kind::FieldFilledIn | Kind::FieldDrawnAgain | Kind::Annotation
        ) {
            return false;
        }
        if claim.stands == Stands::As(Part::Value) {
            return evidence.reached.named_by(number).any(&mut ask);
        }
        let Object::Dictionary(dict) = evidence.after(number) else {
            return false;
        };
        // A widget with no name of its own is one of its field's.
        let above = dict
            .get("Parent")
            .and_then(Object::as_reference)
            .filter(|_| dict.get("T").is_none())
            .map(|field| field.number);
        match above {
            // The widget by itself says nothing of the others of its set.
            Some(field) => differs(number, &|what| *what != Otherwise::Set) || ask(field),
            None => ask(number),
        }
    })
}
