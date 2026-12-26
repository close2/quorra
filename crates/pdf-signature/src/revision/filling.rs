//! What filling a field in writes, by the type of the field (ISO 32000-2 §12.8.2.2.2, Table 257's
//! "filling in forms").
//!
//! Four entries are any field's ([`FILLING_WRITES`]). Two types of field have their value said a
//! second time by an entry of their own, which the standard then requires: the items chosen in a list
//! (Table 234's `/I`) and the text of a rich text field (Table 228's `/RV`). Each is filling in where
//! it came with the value and says what the value says (ADR 10435).
//!
//! Any number of fields may name one value, one list of options or one array of kids (§7.3.10), and
//! each may be as long as the file. [`Fields`] therefore asks what is an object of its own once, and
//! keeps the answer and not the text (ADR 10468).

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pdf_syntax::{Dictionary, Document, Object, ObjectId, text_string};

use super::claim::Claims;
use super::defaults::inherited;
use super::part::is_an_appearance;
use super::{Evidence, FILLING_WRITES, Kind, MAX_FIELD_ANCESTRY, named_in, steps};
use crate::cms::Digest;
use crate::xml::unescape;

/// Table 231's `RichText`, bit 26.
const RICH_TEXT: i64 = 1 << 25;

/// The digest of a text, which stands for it: a file may name one long text from every field, and
/// what is kept of each object asked is as long as this.
type Text = Vec<u8>;

/// What a field's value says: its octets, and its words.
type Plain = Option<(Text, Text)>;

/// What a rich text string says: its octets, and its words in each encoding it may be in.
type Marked = Option<(Text, Vec<Text>)>;

/// Which names of an item are asked for.
type NamesOf = dyn Fn(&[Text]) -> Vec<Text>;

/// The kids of an array by the field each names as its `/Parent`.
type Kids = Rc<BTreeMap<u32, BTreeSet<u32>>>;

/// The objects a choice is stated in: the items chosen, the value, and the options where they are one.
type Choice = (ObjectId, ObjectId, Option<ObjectId>);

/// The fields of one state of the document, and what has been asked of the objects they share.
pub(super) struct Fields<'d> {
    /// The state.
    document: &'d Document,
    /// The text of each string asked.
    texts: RefCell<BTreeMap<ObjectId, Option<Text>>>,
    /// Whether the items an `/I` identifies are those a `/V` names, of the options.
    chosen: RefCell<BTreeMap<Choice, bool>>,
    /// What each value and each rich text string says.
    plain: RefCell<BTreeMap<ObjectId, Plain>>,
    /// The same of rich text strings.
    marked: RefCell<BTreeMap<ObjectId, Marked>>,
    /// The arrays of kids.
    kids: RefCell<BTreeMap<ObjectId, Kids>>,
}

/// The answer `kept` has for `at`, found by `find` where it has none; found each time for what is
/// written where it stands, whose length is its field's own.
fn once<T: Clone>(
    kept: &RefCell<BTreeMap<ObjectId, T>>,
    at: Option<ObjectId>,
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
    Digest::Sha256.compute(&[text])
}

impl<'d> Fields<'d> {
    /// The fields of `document`, of which nothing has been asked.
    pub(super) fn of(document: &'d Document) -> Self {
        Self {
            document,
            texts: RefCell::default(),
            chosen: RefCell::default(),
            plain: RefCell::default(),
            marked: RefCell::default(),
            kids: RefCell::default(),
        }
    }

    /// The object at `key` of `field`, and its number where it has one.
    fn stated(&self, field: &Dictionary, key: &str) -> (Object, Option<ObjectId>) {
        (
            self.document.get_key(field, key),
            field.get(key).and_then(Object::as_reference),
        )
    }

    /// The options of `field`, its own or those of the nearest field above it, and the object that
    /// has them where it is not `field`.
    fn options(&self, field: &Dictionary) -> (Object, Option<ObjectId>) {
        let (mut here, mut holder) = (field.clone(), None);
        for _ in 0..MAX_FIELD_ANCESTRY {
            steps::step();
            let (options, own) = self.stated(&here, "Opt");
            if !options.is_null() {
                return (options, own.or(holder));
            }
            let (above, at) = self.stated(&here, "Parent");
            let Object::Dictionary(above) = above else {
                break;
            };
            (here, holder) = (above, at.or(holder));
        }
        (Object::Null, None)
    }

    /// The text of a string, as one encoding of it, so that two writings of one text are one.
    fn text(&self, object: &Object) -> Option<Text> {
        once(&self.texts, object.as_reference(), || {
            match self.document.resolve(object) {
                Object::String(bytes) => Some(digest(text_string(&bytes).as_bytes())),
                _ => None,
            }
        })
    }

    /// The names of an option: its export value and the one shown, or the one text that is both.
    fn names(&self, option: &Object) -> Vec<Text> {
        match self.document.resolve(option) {
            // Table 234: "an array consisting of two text strings".
            Object::Array(pair) => pair
                .iter()
                .take(2)
                .filter_map(|name| self.text(name))
                .collect(),
            _ => self.text(option).into_iter().collect(),
        }
    }

    /// Whether the items `/I` identifies are those the value names, or it identifies none and is
    /// gone.
    ///
    /// ISO 32000-2 Table 234 has `/I` be "an array of integers, sorted in ascending order, representing
    /// the zero-based indices in the Opt array of the currently selected option items". An item's name
    /// is the second of its two strings where it has two, and programs write its export value, the
    /// first, as often; either names it.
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
                several = [value_at.map_or_else(|| one.clone(), Object::Reference)];
                &several
            }
        };
        let (options, options_at) = self.options(field);
        let options = options.as_array().unwrap_or_default();
        // Where one of the two is written in the field, both are as long as what is written there.
        if chosen.len() != values.len() {
            return false;
        }
        let find = || self.are_the_items(&chosen, values, options);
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

    /// Whether the indices `chosen` ascend and name each of `values` once, as many as they are.
    fn are_the_items(&self, chosen: &[Object], values: &[Object], options: &[Object]) -> bool {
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
            items.push(self.names(option));
        }
        let mut named: BTreeMap<Text, usize> = BTreeMap::new();
        for value in values {
            steps::step();
            let Some(value) = self.text(value) else {
                return false;
            };
            let times = named.entry(value).or_default();
            *times = times.saturating_add(1);
        }
        // Both are in the order of the options where a program followed the table; a value written in
        // another order names the same items, so each item is taken off the values left. A name may be
        // one item's export value and be shown for another, so each kind of name is asked for all of
        // them before the two are mixed.
        let first = |names: &[Text]| names.first().cloned().into_iter().collect();
        let shown = |names: &[Text]| names.last().cloned().into_iter().collect();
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

    /// The widgets of field `number`, which is `field`: its kids that name it as their parent and
    /// have no name of their own (§12.7.4.1), or itself where it has none.
    fn widgets(&self, number: u32, field: &Dictionary) -> Vec<(u32, Dictionary)> {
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
        let own: Vec<(u32, Dictionary)> = kids
            .get(&number)
            .into_iter()
            .flatten()
            .filter_map(|&kid| {
                steps::step();
                match self.document.get(self.document.defined_id(kid)) {
                    Object::Dictionary(dict) if dict.get("T").is_none() => Some((kid, dict)),
                    _ => None,
                }
            })
            .collect();
        if own.is_empty() {
            return vec![(number, field.clone())];
        }
        own
    }

    /// The widgets of field `number` whose `/AS` is another state than its value has them in, where it
    /// is a check box or a radio button.
    ///
    /// A radio button is off beside the one that is chosen, whose state may have its name too (Table
    /// 229's `RadiosInUnison`), so only a check box is asked for having the state its value names.
    fn shown_otherwise(&self, number: u32) -> BTreeSet<u32> {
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
        // Both the value and the state default to `Off`.
        let value = match inherited(self.document, &field, "V") {
            Object::Name(value) => value.as_bytes().to_vec(),
            Object::String(value) => text_string(&value).into_bytes(),
            Object::Null => b"Off".to_vec(),
            _ => return found,
        };
        for (number, widget) in self.widgets(number, &field) {
            let Object::Name(state) = self.document.get_key(&widget, "AS") else {
                continue;
            };
            if state.as_bytes() == value {
                continue;
            }
            if state.as_bytes() != b"Off"
                || flags & RADIO == 0 && self.has_the_state(&widget, &value)
            {
                found.insert(number);
            }
        }
        found
    }

    /// Whether the normal appearance of `widget` has the state `state`.
    fn has_the_state(&self, widget: &Dictionary, state: &[u8]) -> bool {
        self.document
            .get_key(widget, "AP")
            .as_dict()
            .map_or(Object::Null, |shown| self.document.get_key(shown, "N"))
            .as_dict()
            .is_some_and(|states| states.get_bytes(state).is_some())
    }
}

/// Whether an update that moved the entries `moved` of a field of type `field`, which is now `now`,
/// filled it in and did nothing else to it.
pub(super) fn is_filling<'k>(
    evidence: &Evidence<'_>,
    field: &str,
    now: &Dictionary,
    moved: impl Iterator<Item = &'k [u8]> + Clone,
) -> bool {
    let after = &evidence.fields_after;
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
        named_in(&FILLING_WRITES, key)
            || match (field, key) {
                ("Ch", b"I") => with_a_value && after.names_the_items(now),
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
/// so a changed object is asked as a field and with the field it names as its parent, each once.
pub(super) fn shows_another_state(evidence: &Evidence<'_>, claims: &Claims) -> bool {
    let mut asked = BTreeSet::new();
    claims.objects().any(|(number, claim)| {
        if !matches!(claim.kind, Kind::FieldFilledIn | Kind::FieldDrawnAgain) {
            return false;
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
        [Some(number), above].into_iter().flatten().any(|field| {
            asked.insert(field) && {
                let now = evidence.fields_after.shown_otherwise(field);
                !now.is_empty() && !now.is_subset(&evidence.fields_before.shown_otherwise(field))
            }
        })
    })
}
