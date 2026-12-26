//! What filling a field in writes, by the type of the field (ISO 32000-2 §12.8.2.2.2, Table 257's
//! "filling in forms").
//!
//! Four entries are any field's ([`FILLING_WRITES`]). Two types of field have their value said a
//! second time by an entry of their own, which the standard then requires: the items chosen in a list
//! (Table 234's `/I`) and the text of a rich text field (Table 228's `/RV`). Each is filling in where
//! it came with the value and says what the value says (ADR 10435).

use std::borrow::Cow;

use pdf_syntax::{Dictionary, Document, Object, text_string};

use super::claim::Claims;
use super::defaults::inherited;
use super::part::is_an_appearance;
use super::{Evidence, FILLING_WRITES, Kind, named_in, steps};
use crate::xml::unescape;

/// Table 231's `RichText`, bit 26.
const RICH_TEXT: i64 = 1 << 25;

/// Whether an update that moved the entries `moved` of a field of type `field`, which is now `now`,
/// filled it in and did nothing else to it.
pub(super) fn is_filling<'k>(
    current: &Document,
    field: &str,
    now: &Dictionary,
    moved: impl Iterator<Item = &'k [u8]> + Clone,
) -> bool {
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
            || with_a_value
                && match (field, key) {
                    ("Ch", b"I") => names_the_items(current, now),
                    ("Ch", b"TI") => matches!(
                        current.get_key(now, "TI"),
                        Object::Null | Object::Integer(0..)
                    ),
                    ("Tx", b"RV") => is_rich(current, now) && says_the_value(current, now),
                    _ => false,
                }
    })
}

/// Whether the items `/I` identifies are those the value names, or it identifies none and is gone.
///
/// ISO 32000-2 Table 234 has `/I` be "an array of integers, sorted in ascending order, representing
/// the zero-based indices in the Opt array of the currently selected option items". An item's name is
/// the second of its two strings where it has two, and programs write its export value, the first,
/// as often; either names it.
fn names_the_items(current: &Document, field: &Dictionary) -> bool {
    let chosen = match current.get_key(field, "I") {
        Object::Null => return true,
        Object::Array(chosen) => chosen,
        _ => return false,
    };
    let value = current.get_key(field, "V");
    let values: Vec<Vec<u8>> = match &value {
        Object::Null => Vec::new(),
        Object::Array(several) => match several.iter().map(|one| text(current, one)).collect() {
            Some(values) => values,
            None => return false,
        },
        one => match text(current, one) {
            Some(value) => vec![value],
            None => return false,
        },
    };
    let options = inherited(current, field, "Opt");
    let options = options.as_array().unwrap_or_default();
    if chosen.len() != values.len() {
        return false;
    }
    let mut last = None;
    // Both are in the order of the options where a program followed the table; a value written in
    // another order names the same items, so each item is looked for among the values left.
    let mut left = values;
    chosen.iter().all(|index| {
        steps::step();
        let index = current.resolve(index).as_integer();
        let Some(index) = index.and_then(|index| usize::try_from(index).ok()) else {
            return false;
        };
        if last.replace(index).is_some_and(|last| last >= index) {
            return false;
        }
        let Some(option) = options.get(index) else {
            return false;
        };
        let names: Vec<Vec<u8>> = match current.resolve(option) {
            Object::Array(pair) => pair.iter().filter_map(|name| text(current, name)).collect(),
            one => text(current, &one).into_iter().collect(),
        };
        let found = left.iter().position(|value| {
            steps::step();
            names.contains(value)
        });
        found.map(|at| left.swap_remove(at)).is_some()
    })
}

/// The text of a string, as one encoding of it, so that two writings of one text are one.
fn text(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match document.resolve(object) {
        Object::String(bytes) => Some(text_string(&bytes).into_bytes()),
        _ => None,
    }
}

/// Whether `field` is a rich text field whose rich text string says another text than its value.
///
/// Its style is the widget's to change at level 3, and its words are the form's (ADR 10435).
pub(super) fn says_another_text(current: &Document, field: &Dictionary) -> bool {
    is_rich(current, field) && !says_the_value(current, field)
}

/// Whether `field` has the `RichText` flag, without which Table 228's `/RV` is no text of it.
fn is_rich(current: &Document, field: &Dictionary) -> bool {
    inherited(current, field, "Ff").as_integer().unwrap_or(0) & RICH_TEXT != 0
}

/// Whether the rich text string of `field` says what its value says, or both are gone.
///
/// ISO 32000-2 Table 231, of the `RichText` flag: "If the field has a value, the RV entry of the field
/// dictionary" ... "shall specify the rich text string". So one that says another text is not that
/// value's: a reader that draws the field from it (§12.7.4.3 has it "regenerated each time the value
/// is changed") shows words the value does not hold. White space is where the two may differ, since
/// a paragraph is an element in one and a line end in the other.
fn says_the_value(current: &Document, field: &Dictionary) -> bool {
    let octets = |key: &str| match current.get_key(field, key) {
        Object::Null => Some(Cow::Borrowed(&[][..])),
        Object::String(bytes) => Some(Cow::Owned(bytes.to_vec())),
        Object::Stream(stream) => current
            .decoded_stream_data(&stream)
            .map(|data| Cow::Owned(data.to_vec())),
        _ => None,
    };
    let (Some(value), Some(rich)) = (octets("V"), octets("RV")) else {
        return false;
    };
    if value == rich {
        return true;
    }
    let bare = |text: &str| -> String { text.split_whitespace().collect() };
    let value = bare(&text_string(&value));
    // XML is UTF-8 where it says nothing (XML 1.0 section 4.3.3), and a text string is not.
    let readings = [
        std::str::from_utf8(&rich).ok().map(Cow::Borrowed),
        Some(Cow::Owned(text_string(&rich))),
    ];
    readings
        .into_iter()
        .flatten()
        .any(|rich| words(&rich).is_some_and(|rich| bare(&rich) == value))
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
/// A radio button's widgets are its field's `/Kids`, and an update that writes the value alone leaves
/// them as they were, so the kids of a changed field are asked with it.
pub(super) fn shows_another_state(evidence: &Evidence<'_>, claims: &Claims) -> bool {
    let differ = |number: u32| {
        let holds = |document: &Document| match document.get(document.defined_id(number)) {
            Object::Dictionary(dict) => is_in_another_state(document, &dict),
            _ => false,
        };
        holds(evidence.current) && !holds(evidence.signed)
    };
    claims.objects().any(|(number, claim)| {
        if !matches!(claim.kind, Kind::FieldFilledIn | Kind::FieldDrawnAgain) {
            return false;
        }
        let Object::Dictionary(dict) = evidence.after(number) else {
            return false;
        };
        let kids = evidence.current.get_key(&dict, "Kids");
        differ(number)
            || kids.as_array().unwrap_or_default().iter().any(|kid| {
                steps::step();
                kid.as_reference().is_some_and(|kid| differ(kid.number))
            })
    })
}

/// Whether `widget` is a check box's or a radio button's and its `/AS` is another state than its
/// field's value has it in.
///
/// A radio button is off beside the one that is chosen, whose state may have its name too (Table 229's
/// `RadiosInUnison`), so only a check box is asked for having the state its value names.
fn is_in_another_state(document: &Document, widget: &Dictionary) -> bool {
    /// Table 229's Radio, bit 16, and Pushbutton, bit 17.
    const RADIO: i64 = 1 << 15;
    const PUSHBUTTON: i64 = 1 << 16;
    let flags = inherited(document, widget, "Ff").as_integer().unwrap_or(0);
    let is_a_button = matches!(inherited(document, widget, "FT"), Object::Name(kind) if kind.as_bytes() == b"Btn");
    if !is_a_button || flags & PUSHBUTTON != 0 {
        return false;
    }
    let Object::Name(state) = document.get_key(widget, "AS") else {
        return false;
    };
    // Both default to `Off`.
    let value = match inherited(document, widget, "V") {
        Object::Name(value) => value.as_bytes().to_vec(),
        Object::String(value) => text_string(&value).into_bytes(),
        Object::Null => b"Off".to_vec(),
        _ => return false,
    };
    if state.as_bytes() == value {
        return false;
    }
    if state.as_bytes() != b"Off" {
        return true;
    }
    let shown = document.get_key(widget, "AP");
    let normal = shown
        .as_dict()
        .map_or(Object::Null, |shown| document.get_key(shown, "N"));
    flags & RADIO == 0
        && normal
            .as_dict()
            .is_some_and(|states| states.iter().any(|(name, _)| name.as_bytes() == value))
}
