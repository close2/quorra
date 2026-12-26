//! An XMP packet as the set of properties it states, for putting two states of one beside each
//! other.
//!
//! ISO 32000-2 §14.3.2 has a metadata stream hold XML by the grammar of ISO 16684-1. Two packets
//! that state the same properties may be written with other prefixes, with a property as an
//! attribute or as an element, and with other padding, so they are compared by what they state and
//! not by their bytes. `pdf_model::xmp` reads a packet for a person and drops what it has no use
//! for; a comparison may drop nothing it does not name. So this reader has one answer for
//! everything it does not follow, which is that it has read no packet: a comment, another
//! processing instruction than the packet's own, a document type declaration, a property stated
//! twice, a description of another subject, an entity nobody defined, or more than its bounds
//! (ADR 10342).
//!
//! What it does leave out says nothing of the document: the packet's `<?xpacket?>` wrapper and its
//! padding, and `x:xmptk`, the name of the library that wrote the packet.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::policy_rules::canonical_xml::{
    XML_NAMESPACE, declaration_is_admitted, is_xml_space, line_breaks, normalised,
};

/// The longest packet that is read, far past what programs write. A comparison is made for each
/// signature of a file, and each reads the packet again.
pub(super) const MOST_OCTETS: usize = 1 << 20;

/// The most elements and attributes of one packet.
const MOST_ENTRIES: usize = 1 << 16;

/// How deep the elements of one may nest, which also bounds the recursion that compares and drops
/// their values.
const MOST_LEVELS: usize = 64;

/// The longest namespace name that is read. Every element holds its own reference to one, and
/// comparing two costs their length.
const LONGEST_NAMESPACE: usize = 1024;

/// The RDF syntax namespace.
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// The namespace of the element that may enclose the RDF.
const WRAPPER: &str = "adobe:ns:meta/";
/// The XMP basic schema, whose dates these are.
const XMP: &str = "http://ns.adobe.com/xap/1.0/";
/// The properties of that schema that say when the document and its metadata were last changed.
const DATES: [&str; 2] = ["ModifyDate", "MetadataDate"];

/// A name with the namespace its prefix stood for.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Name {
    namespace: Rc<str>,
    local: String,
}

impl Name {
    fn is(&self, namespace: &str, local: &str) -> bool {
        &*self.namespace == namespace && self.local == local
    }
}

/// What an element holds, or an attribute that states the same.
#[derive(Debug, Default, PartialEq, Eq)]
struct Value {
    attributes: BTreeMap<Name, String>,
    children: Vec<(Name, Value)>,
    /// Its character data; the white space between child elements is none.
    text: String,
}

/// The properties one packet states.
#[derive(Debug)]
pub(super) struct Packet {
    /// The subject its descriptions are about.
    about: String,
    properties: BTreeMap<Name, Value>,
}

impl Packet {
    /// Reads `octets`; `None` where anything in them is not followed.
    pub(super) fn read(octets: &[u8]) -> Option<Self> {
        let (name, root) = root(octets)?;
        let (name, rdf) = if name.is(WRAPPER, "xmpmeta") {
            let is_wrapper = |name: &Name| name.is(WRAPPER, "xmptk");
            if !root.attributes.keys().all(is_wrapper) || !is_blank(&root.text) {
                return None;
            }
            let [only] = <[(Name, Value); 1]>::try_from(root.children).ok()?;
            only
        } else {
            (name, root)
        };
        if !name.is(RDF, "RDF") || !rdf.attributes.is_empty() || !is_blank(&rdf.text) {
            return None;
        }
        let mut subject: Option<String> = None;
        let mut properties = BTreeMap::new();
        for (name, description) in rdf.children {
            if !name.is(RDF, "Description") || !is_blank(&description.text) {
                return None;
            }
            let mut about = String::new();
            for (name, text) in description.attributes {
                if name.is(RDF, "about") {
                    about = text;
                    continue;
                }
                // Every other attribute the XML and RDF namespaces give an element says something
                // of all its properties at once.
                if [RDF, XML_NAMESPACE].contains(&&*name.namespace) {
                    return None;
                }
                let value = Value {
                    text,
                    ..Value::default()
                };
                state(&mut properties, name, value)?;
            }
            // ISO 16684-1 has all the descriptions of one packet about one resource.
            if subject.get_or_insert_with(|| about.clone()) != &about {
                return None;
            }
            for (name, value) in description.children {
                state(&mut properties, name, value)?;
            }
        }
        Some(Self {
            about: subject.unwrap_or_default(),
            properties,
        })
    }

    /// Whether `now` states what this packet states, but for the dates of the last change, each of
    /// which it states as a date where it states it otherwise.
    pub(super) fn is_dated_alone(&self, now: &Self) -> bool {
        self.about == now.about
            && self
                .properties
                .keys()
                .chain(now.properties.keys())
                .all(|name| {
                    let stated = now.properties.get(name);
                    self.properties.get(name) == stated
                        || DATES.iter().any(|date| name.is(XMP, date))
                            && stated.is_some_and(|value| {
                                value.attributes.is_empty()
                                    && value.children.is_empty()
                                    && is_a_date(&value.text)
                            })
                })
    }
}

/// Adds a property; `None` where it has no namespace, or is stated already: which of two statements
/// a program shows is its own choice.
fn state(properties: &mut BTreeMap<Name, Value>, name: Name, value: Value) -> Option<()> {
    (!name.namespace.is_empty() && properties.insert(name, value).is_none()).then_some(())
}

fn is_blank(text: &str) -> bool {
    text.chars().all(is_xml_space)
}

/// An element whose end has not been read.
struct Open {
    prefix: String,
    local: String,
    /// The attributes of its start tag, by prefix and local name, until the tag ends and every
    /// declaration in it is known.
    written: Vec<(String, String, String)>,
    /// The prefixes it declares: a set, as one element may declare as many as the packet has entries
    /// and each is asked against those before it.
    declared: HashSet<String>,
    /// Its name, once its start tag has ended.
    name: Option<Name>,
    value: Value,
}

/// The one element at the top of `octets`, with all it holds.
fn root(octets: &[u8]) -> Option<(Name, Value)> {
    use xmlparser::{ElementEnd, Token};

    if octets.len() > MOST_OCTETS {
        return None;
    }
    let text = std::str::from_utf8(octets.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(octets)).ok()?;
    let mut left = MOST_ENTRIES;
    let mut bound: HashMap<String, Vec<Rc<str>>> = HashMap::new();
    let mut open: Vec<Open> = Vec::new();
    let mut root = None;
    for token in xmlparser::Tokenizer::from(text) {
        match token.ok()? {
            Token::Declaration { encoding, .. } => {
                if encoding.is_some_and(|name| !name.as_str().eq_ignore_ascii_case("UTF-8")) {
                    return None;
                }
            }
            Token::ProcessingInstruction { target, .. } => {
                if target.as_str() != "xpacket" || !open.is_empty() {
                    return None;
                }
            }
            Token::ElementStart { prefix, local, .. } => {
                left = left.checked_sub(1)?;
                if open.len() >= MOST_LEVELS || open.is_empty() && root.is_some() {
                    return None;
                }
                open.push(Open {
                    prefix: prefix.as_str().to_owned(),
                    local: local.as_str().to_owned(),
                    written: Vec::new(),
                    declared: HashSet::new(),
                    name: None,
                    value: Value::default(),
                });
            }
            Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => {
                left = left.checked_sub(1)?;
                let element = open.last_mut()?;
                let value = normalised(value.as_str(), true).ok()?;
                let (prefix, local) = (prefix.as_str(), local.as_str());
                let declares = match (prefix, local) {
                    ("xmlns", declared) => Some(declared),
                    ("", "xmlns") => Some(""),
                    _ => None,
                };
                if let Some(declared) = declares {
                    declaration_is_admitted(declared, &value).ok()?;
                    super::steps::step();
                    if value.len() > LONGEST_NAMESPACE
                        || !element.declared.insert(declared.to_owned())
                    {
                        return None;
                    }
                    let values = bound.entry(declared.to_owned()).or_default();
                    values.push(Rc::from(value));
                } else {
                    let written = (prefix.to_owned(), local.to_owned(), value);
                    element.written.push(written);
                }
            }
            Token::ElementEnd { end, .. } => {
                match end {
                    ElementEnd::Open | ElementEnd::Empty => named(open.last_mut()?, &bound)?,
                    ElementEnd::Close(prefix, local) => {
                        let element = open.last()?;
                        if element.prefix != prefix.as_str() || element.local != local.as_str() {
                            return None;
                        }
                    }
                }
                if !matches!(end, ElementEnd::Open) {
                    let closed = closed(open.pop()?, &mut bound)?;
                    match open.last_mut() {
                        Some(parent) => parent.value.children.push(closed),
                        None => root = Some(closed),
                    }
                }
            }
            Token::Text { text } => match open.last_mut() {
                Some(element) => {
                    let text = normalised(text.as_str(), false).ok()?;
                    element.value.text.push_str(&text);
                }
                None if is_blank(text.as_str()) => {}
                None => return None,
            },
            Token::Cdata { text, .. } => {
                let element = open.last_mut()?;
                element.value.text.push_str(&line_breaks(text.as_str()));
            }
            // A comment, and everything of a document type declaration.
            _ => return None,
        }
    }
    root.filter(|_| open.is_empty())
}

/// Names `element` and its attributes at the end of its start tag; `None` where a prefix stands for
/// nothing or an attribute is stated twice.
fn named(element: &mut Open, bound: &HashMap<String, Vec<Rc<str>>>) -> Option<()> {
    let namespace = |prefix: &str| -> Option<Rc<str>> {
        match bound.get(prefix).and_then(|values| values.last()) {
            Some(namespace) => Some(Rc::clone(namespace)),
            None if prefix.is_empty() => Some(Rc::from("")),
            None => (prefix == "xml").then(|| Rc::from(XML_NAMESPACE)),
        }
    };
    element.name = Some(Name {
        namespace: namespace(&element.prefix)?,
        local: element.local.clone(),
    });
    for (prefix, local, value) in std::mem::take(&mut element.written) {
        // An attribute without a prefix is in no namespace, whatever the default one is.
        let namespace = if prefix.is_empty() {
            Rc::from("")
        } else {
            namespace(&prefix)?
        };
        let name = Name { namespace, local };
        if element.value.attributes.insert(name, value).is_some() {
            return None;
        }
    }
    Some(())
}

/// `element` at its end, its declarations taken back; `None` where it holds both elements and
/// characters, which no value of ISO 16684-1 does.
fn closed(element: Open, bound: &mut HashMap<String, Vec<Rc<str>>>) -> Option<(Name, Value)> {
    for prefix in &element.declared {
        bound.get_mut(prefix)?.pop();
    }
    let mut value = element.value;
    if !value.children.is_empty() {
        if !is_blank(&value.text) {
            return None;
        }
        value.text.clear();
    }
    Some((element.name?, value))
}

/// Whether `text` is a date as ISO 16684-1 has one written: `YYYY`, `YYYY-MM`, `YYYY-MM-DD`, or the
/// last with `Thh:mm`, `Thh:mm:ss` or `Thh:mm:ss.s`, and then `Z`, `+hh:mm`, `-hh:mm` or nothing.
///
/// A person is shown what stands here, so what is no date is no change of a date.
fn is_a_date(text: &str) -> bool {
    let (day, time) = match text.split_once('T') {
        Some((day, time)) => (day, Some(time)),
        None => (text, None),
    };
    let mut fields = day.split('-');
    let year = fields
        .next()
        .is_some_and(|year| is_a_number(year, 4, 0, 9999));
    let month = fields.next().map(|month| is_a_number(month, 2, 1, 12));
    let of_the_month = fields.next().map(|day| is_a_number(day, 2, 1, 31));
    if !year || month == Some(false) || of_the_month == Some(false) || fields.next().is_some() {
        return false;
    }
    let Some(time) = time else {
        return true;
    };
    let (clock, zone) = time
        .find(['Z', '+', '-'])
        .map_or((time, ""), |at| time.split_at(at));
    let is_a_zone = match zone.split_at_checked(1) {
        None | Some(("Z", "")) => true,
        Some(("+" | "-", offset)) => is_a_clock(offset),
        Some(_) => false,
    };
    let (minutes, seconds) = match clock.split_at_checked(5) {
        Some((minutes, "")) => (minutes, None),
        Some((minutes, seconds)) => (minutes, seconds.strip_prefix(':').or(Some(""))),
        None => return false,
    };
    let are_seconds = seconds.is_none_or(|seconds| {
        let (whole, part) = seconds.split_once('.').unwrap_or((seconds, "0"));
        is_a_number(whole, 2, 0, 59)
            && (1..=9).contains(&part.len())
            && part.bytes().all(|digit| digit.is_ascii_digit())
    });
    of_the_month.is_some() && is_a_zone && is_a_clock(minutes) && are_seconds
}

/// Whether `text` is `hh:mm`.
fn is_a_clock(text: &str) -> bool {
    text.split_once(':').is_some_and(|(hours, minutes)| {
        is_a_number(hours, 2, 0, 23) && is_a_number(minutes, 2, 0, 59)
    })
}

/// Whether `text` is `digits` digits that say a number from `least` to `most`.
fn is_a_number(text: &str, digits: usize, least: u16, most: u16) -> bool {
    text.len() == digits
        && text.bytes().all(|digit| digit.is_ascii_digit())
        && text
            .parse::<u16>()
            .is_ok_and(|number| (least..=most).contains(&number))
}
