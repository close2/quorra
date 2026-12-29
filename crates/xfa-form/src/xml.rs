//! One XFA packet as a tree of elements, each carrying the byte ranges it occupies.
//!
//! The ranges are the point. RFC 0011 section 5's second step writes a `datasets` packet in which
//! the values a person changed are new and every other byte is the producer's, so the writer
//! splices into the packet's own text rather than serialising a tree of its own: a value it never
//! touched cannot come back reformatted, re-namespaced or re-escaped. The prolog is read by
//! `xmlparser`, the tokenizer XMP and XFDF already use, and the root element by `tokens`, which
//! accepts what `xmlparser` accepts and reads each character once (ADR 4211); both under the depth
//! and element budgets below, because a packet is a stream's decoded bytes and as hostile as any
//! (principle 3).

mod tokens;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;
use std::sync::Arc;

use tokens::Token;

use crate::packet::MAX_PACKET_BYTES;

/// The deepest element nesting this module follows.
///
/// XFA 3.3 states no limit. The deepest packet of the census RFC 0011 section 4 took — a
/// government form's template of 1.6 MB — nests a few dozen elements, so this is a bound on a
/// hostile file and not a reading.
pub(crate) const MAX_DEPTH: usize = 256;

/// The most elements this module keeps of one packet; the same kind of bound as [`MAX_DEPTH`].
pub(crate) const MAX_ELEMENTS: usize = 1 << 20;

/// The most attributes one start tag may state.
///
/// XFA 3.3 states no limit, and XML 1.0 none either; it is a bound on a hostile file, not a
/// reading. The template grammar's syntax for `field` names 22 attributes, and a packet's `xmlns`
/// declarations add a handful, so 128 is several times past what a producer writes. It also bounds the cost of [`parse`]'s check that no attribute is stated
/// twice, which compares each attribute with the tag's earlier ones.
pub(crate) const MAX_ATTRIBUTES: usize = 128;

/// The most processing instructions one element keeps; the rest are dropped, so that a packet of
/// a million of them costs a counter and not their text.
pub(crate) const MAX_INSTRUCTIONS: usize = 16;

/// Why a packet could not be read as XML.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum XmlError {
    /// XFA 3.3 writes its packets in UTF-8, and this one is not; the cause says where its bytes
    /// stop being UTF-8.
    #[error("the packet is not UTF-8: {0}")]
    NotUtf8(std::str::Utf8Error),
    /// The tokenizer refused the text, or an element was left open or closed unopened.
    #[error("the packet's XML is malformed: {0}")]
    Malformed(String),
    /// The packet nests elements deeper than this reader's depth bound.
    #[error("the packet nests elements deeper than {MAX_DEPTH}")]
    TooDeep,
    /// The packet holds more elements than this reader's element bound.
    #[error("the packet holds more than {MAX_ELEMENTS} elements")]
    TooMany,
    /// The packet is longer than [`MAX_PACKET_BYTES`], and was not read.
    #[error("the packet is {bytes} bytes, past this reader's {MAX_PACKET_BYTES}-byte bound")]
    TooLarge {
        /// Its length.
        bytes: usize,
    },
    /// A start tag states more attributes than this reader's attribute bound.
    #[error("a start tag states more than {MAX_ATTRIBUTES} attributes")]
    TooManyAttributes,
    /// A start tag states one attribute name twice, which XML 1.0 section 3.1's well-formedness
    /// constraint *Unique Att Spec* refuses, and which section 1.2 makes a fatal error.
    #[error("the attribute {0} is stated twice in one start tag")]
    RepeatedAttribute(String),
}

/// An element's or an attribute's name, one allocation shared by every place in a packet that
/// spells it the same way.
///
/// A packet spells few names many times: `xfa_dhl_shipment`'s 4.3 MB template has 26 615 elements
/// and 32 647 attributes. An owned string for each local name, qualified name and attribute name
/// was 86 000 of the 150 000 allocations its parse made; one per distinct spelling, handed out by
/// [`parse`]'s table, took 3.4 MiB off that read's anonymous high-water and 5 % of its
/// instructions (ADR 4107).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Name(Arc<str>);

impl Name {
    /// The name as the packet spells it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        *self.0 == *other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        *self.0 == **other
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        *self.0 == **other
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// How many names [`Names`] keeps at hand in front of its table.
const RECENT: usize = 64;

/// The names one [`parse`] has handed out, by spelling; dropped with the parse.
///
/// A packet spells the same few names over and over, so a name is first looked for in a small
/// array of the names last handed out, at a slot chosen from its length and its first and last
/// bytes, and compared there; only a name not found there is hashed. The table keeps its
/// hasher's resistance to a packet built so that its names collide, which a cheaper hash would
/// give up; the array costs a comparison instead (ADR 4211).
struct Names<'text> {
    /// Every name handed out, by spelling.
    table: HashMap<&'text str, Name>,
    /// The name last handed out at each slot.
    recent: [Option<Name>; RECENT],
}

impl Default for Names<'_> {
    fn default() -> Self {
        Self {
            table: HashMap::new(),
            recent: [const { None }; RECENT],
        }
    }
}

impl<'text> Names<'text> {
    /// The one [`Name`] spelled `spelling`.
    fn get(&mut self, spelling: &'text str) -> Name {
        let bytes = spelling.as_bytes();
        let first = bytes.first().map_or(0, |&byte| usize::from(byte));
        let last = bytes.last().map_or(0, |&byte| usize::from(byte));
        let slot = spelling
            .len()
            .wrapping_mul(31)
            .wrapping_add(first.wrapping_mul(7))
            ^ last;
        let Some(recent) = self.recent.get_mut(slot % RECENT) else {
            return Self::held(&mut self.table, spelling);
        };
        if let Some(name) = recent.as_ref().filter(|name| name.as_str() == spelling) {
            return name.clone();
        }
        let name = Self::held(&mut self.table, spelling);
        *recent = Some(name.clone());
        name
    }

    /// The table's [`Name`] spelled `spelling`, made the first time it is asked for.
    fn held(table: &mut HashMap<&'text str, Name>, spelling: &'text str) -> Name {
        table
            .entry(spelling)
            .or_insert_with(|| Name(Arc::from(spelling)))
            .clone()
    }
}

/// One element of a packet.
#[derive(Debug, Clone)]
pub struct Element {
    /// The local name, the prefix dropped: XFA 3.3 names a template's containers and a data
    /// node by it, and a packet may bind its namespace to any prefix.
    pub local: Name,
    /// The name as the start tag spells it, for an end tag this module writes.
    pub qualified: Name,
    /// Every attribute, by local name, its value with XML's references expanded.
    pub(crate) attributes: Vec<(Name, String)>,
    /// The element's own child elements, in document order.
    pub children: Vec<usize>,
    /// The element's direct character data, references expanded and CDATA taken as written.
    pub text: String,
    /// The `<` that begins the start tag.
    pub start: usize,
    /// The `>` or `/>` that ends the start tag.
    pub start_end: Range<usize>,
    /// Just past the end tag, or past the `/>` of an empty-element tag: with [`Self::start`],
    /// the element's whole text.
    pub end: usize,
    /// The namespace declarations its start tag makes, each its prefix (empty for the default
    /// namespace) and its name — what an element taken out of the packet still needs where it
    /// uses a prefix an ancestor declared ([`Tree::extracted`]).
    pub(crate) declarations: Vec<(String, String)>,
    /// What lies between the start tag and the end tag; `None` for an empty-element tag.
    pub content: Option<Range<usize>>,
    /// The processing instructions among its content, each its target and what follows it, at
    /// most [`MAX_INSTRUCTIONS`] — XFA 3.3's `originalXFAVersion` is one (page 393).
    pub(crate) instructions: Vec<(String, String)>,
}

impl Element {
    /// The value of every attribute, in the order the start tag states them, XML's references
    /// expanded.
    pub fn attribute_values(&self) -> impl Iterator<Item = &str> {
        self.attributes.iter().map(|(_, value)| value.as_str())
    }

    /// An element whose start tag begins with `span` (`<` and the name `spelled`), before its
    /// attributes, children and end are read.
    fn opened<'text>(
        local: &'text str,
        spelled: &'text str,
        span: &Range<usize>,
        names: &mut Names<'text>,
    ) -> Self {
        let local = names.get(local);
        // The local name is the end of the qualified one, so a name of the same length is the
        // same name: an unprefixed element, every element of a template, is one lookup and not
        // two, 3 to 5 % of a template read's instructions (ADR 4107).
        let qualified = if spelled.len() == local.len() {
            local.clone()
        } else {
            names.get(spelled)
        };
        Self {
            local,
            qualified,
            attributes: Vec::new(),
            children: Vec::new(),
            text: String::new(),
            start: span.start,
            start_end: span.end..span.end,
            end: span.end,
            declarations: Vec::new(),
            content: None,
            instructions: Vec::new(),
        }
    }

    /// The value of the attribute of this local name.
    #[must_use]
    pub fn attribute(&self, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(name, _)| name == local)
            .map(|(_, value)| value.as_str())
    }
}

/// A packet's elements, in document order.
#[derive(Debug, Clone, Default)]
pub struct Tree {
    /// Every element; an element's index is its position in document order.
    pub elements: Vec<Element>,
    /// Whether a reference no entity defines was kept as the characters it is written in
    /// ([`unescape_noting`]), for the reader holding the document to log (ADR 3795).
    pub kept_reference: bool,
    /// Every attribute that is spelled with a prefix, in document order. Kept here rather than
    /// on each element because almost no attribute has one, and an element's size is
    /// a template read's memory (ADR 4107); what reads it is the data loader's document range,
    /// which a namespace decides (XFA 3.3 pages 134–135, ADR 7437).
    pub(crate) prefixed: Vec<Prefixed>,
    /// The content of every `exData` element that holds elements, as its packet writes it, markup
    /// and references unread: where in [`Self::foreign`] it lies, by the element's index. Rich
    /// text is read from the original XML and not from the tree, which keeps only an element's
    /// direct character data (XFA 3.3 pages 218 and 220), and kept here rather than on each
    /// element for [`Self::prefixed`]'s reason: almost no element is one.
    pub(crate) markup: HashMap<usize, Range<usize>>,
    /// The content of each `exData` that holds elements and is inside no other, one after
    /// another. An `exData` inside one is a range of its text and no copy, so that nesting them
    /// asks for no more than the packet's own bytes (ADR 9613).
    foreign: String,
}

/// An attribute spelled with a prefix, and the namespace the prefix names where it stands.
#[derive(Debug, Clone)]
pub(crate) struct Prefixed {
    /// Its element's index.
    element: usize,
    /// Its position among that element's attributes.
    at: usize,
    prefix: Name,
    /// The name of the nearest declaration of the prefix on the element or an ancestor
    /// (Namespaces in XML 1.0 section 6.1), looked up once as the element is read (ADR 9613);
    /// `None` where nothing declares it.
    namespace: Option<Name>,
}

impl Tree {
    /// The tree of `elements`, read from the packet `text`.
    fn of(
        elements: Vec<Element>,
        text: &str,
        prefixed: Vec<Prefixed>,
        kept_reference: bool,
    ) -> Self {
        let (markup, foreign) = markup_of(&elements, text);
        Self {
            elements,
            kept_reference,
            prefixed,
            markup,
            foreign,
        }
    }

    /// The content of the `exData` element at `at` as its packet writes it, markup included, or
    /// its character data where it holds no element (page 708); `None` where `at` is no `exData`
    /// element of this tree or is empty.
    #[must_use]
    pub fn markup(&self, at: usize) -> Option<&str> {
        if let Some(range) = self.markup.get(&at) {
            return self.foreign.get(range.clone());
        }
        let element = self.get(at).filter(|element| element.local == "exData")?;
        (element.content.is_some() || !element.text.is_empty()).then_some(element.text.as_str())
    }

    /// The element at an index this tree handed out.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&Element> {
        self.elements.get(index)
    }

    /// Where the value of the attribute at position `at` of element `element` lies in `text`, the
    /// text the tree was parsed from: the characters between its quotes, as written, references
    /// unexpanded. What a writer splices to change one attribute and leave every other byte of
    /// the start tag the producer's.
    ///
    /// The start tag was well-formed when it was parsed, so it is `<`, the name, then each
    /// attribute as a name, `=` with optional white space around it, and a value in quotes that
    /// cannot hold its own quote (XML 1.0 section 3.1's `STag` and section 2.3's `AttValue`); the
    /// tree keeps the attributes in the order spelled, so the `at`-th value found is the one.
    /// `None` where `text` is not the text this tree was parsed from.
    #[must_use]
    pub(crate) fn attribute_value_span(
        &self,
        text: &str,
        element: usize,
        at: usize,
    ) -> Option<Range<usize>> {
        let element = self.get(element)?;
        let bytes = text.as_bytes();
        let end = element.start_end.start;
        let is_space = |b: u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r');
        let mut position = element.start.checked_add(1)?;
        // The element's name: everything up to the first white space or the tag's end.
        while position < end && !is_space(*bytes.get(position)?) {
            position = position.checked_add(1)?;
        }
        let mut found = 0usize;
        loop {
            while position < end && is_space(*bytes.get(position)?) {
                position = position.checked_add(1)?;
            }
            if position >= end {
                return None;
            }
            while position < end && !matches!(*bytes.get(position)?, b'=') {
                position = position.checked_add(1)?;
            }
            position = position.checked_add(1)?;
            while position < end && is_space(*bytes.get(position)?) {
                position = position.checked_add(1)?;
            }
            let quote = *bytes.get(position)?;
            if !matches!(quote, b'"' | b'\'') {
                return None;
            }
            let from = position.checked_add(1)?;
            let to = from.checked_add(bytes.get(from..end)?.iter().position(|&b| b == quote)?)?;
            if found == at {
                return Some(from..to);
            }
            found = found.checked_add(1)?;
            position = to.checked_add(1)?;
        }
    }

    /// The prefix the attribute at position `at` of element `element` is spelled with, if any.
    #[must_use]
    pub(crate) fn attribute_prefix(&self, element: usize, at: usize) -> Option<&str> {
        self.prefixed(element, at)
            .map(|found| found.prefix.as_str())
    }

    /// The namespace name the prefix of the attribute at position `at` of element `element` is
    /// bound to there (Namespaces in XML 1.0 section 6.1); `None` where it has no prefix, or
    /// one nothing declares.
    #[must_use]
    pub(crate) fn attribute_namespace(&self, element: usize, at: usize) -> Option<&str> {
        self.prefixed(element, at)?.namespace.as_deref()
    }

    /// What is kept of an attribute that is spelled with a prefix.
    fn prefixed(&self, element: usize, at: usize) -> Option<&Prefixed> {
        // not a repair: an attribute missing from the list was spelled without a prefix, which is
        //   the answer `None` gives; nothing is put in place of a value.
        let found = self
            .prefixed
            .binary_search_by(|kept| (kept.element, kept.at).cmp(&(element, at)))
            .ok()?;
        self.prefixed.get(found)
    }

    /// Each element's parent, by index; `None` for the root.
    #[must_use]
    pub(crate) fn parents(&self) -> Vec<Option<usize>> {
        let mut parents = vec![None; self.elements.len()];
        for (index, element) in self.elements.iter().enumerate() {
            for &child in &element.children {
                if let Some(slot) = parents.get_mut(child) {
                    *slot = Some(index);
                }
            }
        }
        parents
    }

    /// The first child of `parent` with this local name.
    #[must_use]
    pub fn child(&self, parent: usize, local: &str) -> Option<usize> {
        self.get(parent)?.children.iter().copied().find(|&child| {
            self.get(child)
                .is_some_and(|element| element.local == local)
        })
    }

    /// The text of the element at `at`, out of the packet `text` this tree was parsed from, with
    /// every namespace declaration an ancestor makes, and the element and its own do not, written
    /// into its start tag: an element taken out of its packet keeps the names it was read with
    /// (Namespaces in XML 1.0 section 6.1's scope, which ends with the element that declares).
    /// `None` where `at` is not an element of this tree or `text` is not its packet.
    #[must_use]
    pub fn extracted(&self, text: &str, at: usize) -> Option<String> {
        let element = self.get(at)?;
        let mut inherited: Vec<(&str, &str)> = Vec::new();
        // Elements are in document order, so an ancestor is an earlier element whose text
        // encloses this one's, and the outermost comes first.
        for ancestor in self.elements.get(..at)? {
            if ancestor.start <= element.start && element.end <= ancestor.end {
                let declared = ancestor.declarations.iter();
                inherited.extend(declared.map(|(prefix, name)| (prefix.as_str(), name.as_str())));
            }
        }
        // The nearest declaration of a prefix is the last, and the element's own nearer still.
        let own = element.declarations.iter();
        let mut nearer: HashSet<&str> = own.map(|(prefix, _)| prefix.as_str()).collect();
        inherited.reverse();
        inherited.retain(|(prefix, _)| nearer.insert(prefix));
        inherited.reverse();
        let name_end = element
            .start
            .checked_add(1)?
            .checked_add(element.qualified.len())?;
        let mut out = String::with_capacity(element.end.saturating_sub(element.start));
        out.push_str(text.get(element.start..name_end)?);
        for (prefix, name) in inherited {
            let quoted = escape(name).replace('"', "&quot;");
            if prefix.is_empty() {
                let _ = write!(out, " xmlns=\"{quoted}\"");
            } else {
                let _ = write!(out, " xmlns:{prefix}=\"{quoted}\"");
            }
        }
        out.push_str(text.get(name_end..element.end)?);
        Some(out)
    }

    /// The first element of this local name, at any depth — how an XDP document's `datasets`
    /// packet is found inside its `xdp:xdp` (XFA 3.3 chapter 1's packaging), and its `template`
    /// only where no child of the root is one.
    #[must_use]
    pub fn first(&self, local: &str) -> Option<usize> {
        self.elements
            .iter()
            .position(|element| element.local == local)
    }
}

/// Reads a packet's bytes into a [`Tree`].
///
/// # Errors
///
/// [`XmlError`], whose variants are the reasons.
pub fn parse(bytes: &[u8]) -> Result<Tree, XmlError> {
    let Some((text, root)) = rooted(bytes)? else {
        return Ok(Tree::default());
    };
    let mut elements: Vec<Element> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    // Where the content of each open element starts, beside `open`.
    let mut content_from: Vec<usize> = Vec::new();
    let unbalanced = || XmlError::Malformed("an element is closed without being opened".to_owned());
    let mut kept_reference = false;
    let mut names = Names::default();
    // The open start tag's attributes, moved into its element at the tag's end in one allocation
    // of their number: pushed onto the element one by one, each list took four slots or more
    // where the template's average is under two: 3.0 MiB of `xfa_dhl_shipment`'s template read
    // where 1.2 are used (ADR 4107).
    let mut attributes: Vec<(Name, String)> = Vec::new();
    let mut tag = Tag::default();
    for token in tokens::Tokens::from_root(text, root) {
        let token = token.map_err(|error| XmlError::Malformed(error.to_string()))?;
        match token {
            Token::ElementStart {
                local,
                qualified,
                span,
            } => {
                if elements.len() >= MAX_ELEMENTS {
                    return Err(XmlError::TooMany);
                }
                if open.len() >= MAX_DEPTH {
                    return Err(XmlError::TooDeep);
                }
                let index = elements.len();
                if let Some(parent) = open.last().and_then(|&parent| elements.get_mut(parent)) {
                    parent.children.push(index);
                }
                elements.push(Element::opened(local, qualified, &span, &mut names));
                open.push(index);
                content_from.push(span.end);
            }
            Token::Attribute {
                prefix,
                local,
                value,
                references,
            } => {
                let element = open
                    .last()
                    .and_then(|&index| elements.get_mut(index))
                    .ok_or_else(unbalanced)?;
                let mut expanded = String::with_capacity(value.len());
                kept_reference |= expand(&attribute_spaces(value), references, &mut expanded);
                if let Some(declared) = declared(prefix, local) {
                    tag.scopes.declare(element, open.len(), declared, &expanded);
                }
                unique(&mut tag.spelled, prefix, local)?;
                attributes.push((names.get(local), expanded));
            }
            Token::Open { span } => {
                let index = *open.last().ok_or_else(unbalanced)?;
                let element = elements.get_mut(index).ok_or_else(unbalanced)?;
                element.attributes = tag.moved(index, &mut attributes, &mut names);
                if let Some(from) = content_from.last_mut() {
                    *from = span.end;
                }
                element.start_end = span;
            }
            Token::Empty { span } => {
                let index = open.pop().ok_or_else(unbalanced)?;
                content_from.pop();
                let element = elements.get_mut(index).ok_or_else(unbalanced)?;
                element.attributes = tag.moved(index, &mut attributes, &mut names);
                // `open` no longer holds the element, whose declarations were made inside it.
                tag.scopes.leave(open.len());
                element.end = span.end;
                element.start_end = span;
            }
            Token::Close {
                prefix,
                local,
                span,
            } => {
                let index = open.pop().ok_or_else(unbalanced)?;
                let from = content_from.pop().ok_or_else(unbalanced)?;
                tag.scopes.leave(open.len());
                let element = elements.get_mut(index).ok_or_else(unbalanced)?;
                closed_by(&element.qualified, prefix, local)?;
                // Nothing is added to an element's text once it is closed, and its text
                // grew by doubling as its pieces were met: a script's or an image's text
                // held up to twice its length (ADR 4107).
                element.text.shrink_to_fit();
                element.content = Some(from..span.start);
                element.end = span.end;
            }
            other => {
                kept_reference |= content(
                    open.last().and_then(|&index| elements.get_mut(index)),
                    &other,
                );
            }
        }
    }
    // The tokens of a truncated packet end without complaint, as `xmlparser`'s do (the same
    // reason `xfdf::read` checks its balance).
    if !open.is_empty() {
        return Err(XmlError::Malformed("an element is left open".to_owned()));
    }
    Ok(Tree::of(elements, text, tag.prefixed, kept_reference))
}

/// What becomes [`Tree::markup`] and [`Tree::foreign`]: the content of each `exData` of
/// `elements` that holds elements, out of the packet `text` they were read from.
///
/// Page 708: the element "may enclose foreign data which is PCDATA that represents the actual
/// data content of the specified content type". Content that holds no element is such character
/// data, and its characters — a CDATA section taken as written, references expanded — are the
/// document of that type, markup and all (ADR 8521), which the element's own text is; content
/// that holds elements is the markup as the packet writes it.
fn markup_of(elements: &[Element], text: &str) -> (HashMap<usize, Range<usize>>, String) {
    let mut markup = HashMap::new();
    let mut foreign = String::new();
    // The outermost `exData` last met: its content's range in the packet, and where it is held.
    let mut outermost = (0..0, 0);
    let holding = elements
        .iter()
        .enumerate()
        .filter(|(_, element)| element.local == "exData" && !element.children.is_empty());
    for (at, element) in holding {
        let Some(content) = element.content.clone() else {
            continue;
        };
        // Elements are in document order and nest, so one that ends inside the last outermost
        // one's content is inside it.
        if content.end > outermost.0.end {
            let Some(written) = text.get(content.clone()) else {
                continue;
            };
            outermost = (content.clone(), foreign.len());
            foreign.push_str(written);
        }
        let from = content.start.saturating_sub(outermost.0.start);
        let from = outermost.1.saturating_add(from);
        markup.insert(at, from..from.saturating_add(content.len()));
    }
    (markup, foreign)
}

/// Whether an end tag of `prefix` and `local` closes the element whose start tag spelled
/// `qualified`. Compared in place rather than spelled out first: an allocation for every end tag
/// is 26 615 of them in `xfa_dhl_shipment`'s template.
fn closes(qualified: &str, prefix: &str, local: &str) -> bool {
    if prefix.is_empty() {
        qualified == local
    } else {
        qualified
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix(':'))
            .is_some_and(|rest| rest == local)
    }
}

/// Refuses an end tag of `prefix` and `local` that does not close `qualified`.
///
/// The tokenizer does not pair end tags with start tags; a mismatch is a packet whose structure
/// is not the one its text claims, and a splice into it would land somewhere nobody meant.
fn closed_by(qualified: &Name, prefix: &str, local: &str) -> Result<(), XmlError> {
    if closes(qualified, prefix, local) {
        return Ok(());
    }
    let closing = if prefix.is_empty() {
        local.to_owned()
    } else {
        format!("{prefix}:{local}")
    };
    Err(XmlError::Malformed(format!(
        "<{qualified}> is closed by </{closing}>"
    )))
}

/// A prefix as the key its declarations are kept under.
///
/// A type of its own so that a test build counts every comparison of one prefix with another:
/// what a scan of the declarations in scope would do for each of them, and a map for the one.
#[derive(Debug, Clone, Eq)]
struct Prefix<'a>(&'a str);

impl PartialEq for Prefix<'_> {
    fn eq(&self, other: &Self) -> bool {
        #[cfg(test)]
        COMPARED.with(|count| count.set(count.get().saturating_add(1)));
        self.0 == other.0
    }
}

impl std::hash::Hash for Prefix<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

/// The namespace declarations in scope as [`parse`] reads: each prefix with its declarations on
/// the open elements, the nearest last, so that a prefix is resolved by one lookup whatever the
/// elements above declare (ADR 9613).
#[derive(Default)]
struct Scopes<'text> {
    by_prefix: HashMap<Prefix<'text>, Vec<Name>>,
    /// Every declaration in scope, in document order: how many elements were open where it was
    /// made, its own among them, and its prefix.
    made: Vec<(usize, &'text str)>,
}

impl<'text> Scopes<'text> {
    /// Adds the declaration of `prefix` as `namespace` that `element`, the innermost of `open`
    /// elements, makes.
    fn declare(&mut self, element: &mut Element, open: usize, prefix: &'text str, namespace: &str) {
        let declaration = (prefix.to_owned(), namespace.to_owned());
        element.declarations.push(declaration);
        let names = self.by_prefix.entry(Prefix(prefix)).or_default();
        names.push(Name(Arc::from(namespace)));
        self.made.push((open, prefix));
    }

    /// Forgets the declarations of an element just closed, `open` being left open.
    fn leave(&mut self, open: usize) {
        while let Some((_, prefix)) = self.made.pop_if(|(made, _)| *made > open) {
            if let Some(names) = self.by_prefix.get_mut(&Prefix(prefix)) {
                names.pop();
            }
        }
    }

    /// The namespace name `prefix` is bound to.
    fn namespace(&self, prefix: &str) -> Option<Name> {
        self.by_prefix.get(&Prefix(prefix))?.last().cloned()
    }
}

/// The names of the start tag being read, and the prefixes of every tag's attributes so far.
#[derive(Default)]
struct Tag<'text> {
    /// Each attribute's prefix and local name as spelled, which [`unique`] compares with.
    spelled: Vec<(&'text str, &'text str)>,
    /// What becomes [`Tree::prefixed`].
    prefixed: Vec<Prefixed>,
    scopes: Scopes<'text>,
}

impl<'text> Tag<'text> {
    /// Everything in `scratch`, moved into a list of its own allocated at their number, for the
    /// element at `index`; `scratch` keeps its capacity for the next start tag (ADR 4107), the
    /// prefix of each attribute spelled with one is noted, and the names are emptied for the
    /// next tag.
    fn moved(
        &mut self,
        index: usize,
        scratch: &mut Vec<(Name, String)>,
        names: &mut Names<'text>,
    ) -> Vec<(Name, String)> {
        for (at, &(prefix, _)) in self.spelled.iter().enumerate() {
            if !prefix.is_empty() {
                self.prefixed.push(Prefixed {
                    element: index,
                    at,
                    prefix: names.get(prefix),
                    namespace: self.scopes.namespace(prefix),
                });
            }
        }
        self.spelled.clear();
        let mut kept = Vec::with_capacity(scratch.len());
        kept.append(scratch);
        kept
    }
}

/// The prefix an attribute declares a namespace for — empty for `xmlns` itself, the default — or
/// `None` where it declares none (Namespaces in XML 1.0 section 3).
fn declared<'text>(prefix: &str, local: &'text str) -> Option<&'text str> {
    if prefix == "xmlns" {
        Some(local)
    } else if prefix.is_empty() && local == "xmlns" {
        Some("")
    } else {
        None
    }
}

/// Adds what a token of content holds to the open `element`: character data, references
/// expanded and CDATA taken as written, and a processing instruction, up to
/// [`MAX_INSTRUCTIONS`]. Any other token adds nothing. Answers whether a reference no entity
/// defines was kept as written.
fn content(element: Option<&mut Element>, token: &Token<'_>) -> bool {
    let Some(element) = element else {
        return false;
    };
    match token {
        Token::Text { text, references } => {
            return expand(&line_ends(text), *references, &mut element.text);
        }
        Token::Cdata(text) => element.text.push_str(&line_ends(text)),
        Token::Instruction { target, content } if element.instructions.len() < MAX_INSTRUCTIONS => {
            element.instructions.push((
                (*target).to_owned(),
                content.map_or_else(String::new, str::to_owned),
            ));
        }
        _ => {}
    }
    false
}

/// `written` as XML 1.0 section 2.11 hands it to the application: "translating both the
/// two-character sequence #xD #xA and any #xD that is not followed by #xA to a single #xA
/// character". A carriage return written as the reference `&#xD;` is not a line end and stays,
/// because the references are expanded after this. Text with no carriage return, all but every
/// packet, is not copied.
fn line_ends(written: &str) -> Cow<'_, str> {
    if written.contains('\r') {
        Cow::Owned(written.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(written)
    }
}

/// An attribute's value as XML 1.0 section 3.3.3 normalises it, before its references are
/// expanded: its line ends as section 2.11 reads them, then "\[f]or a white space character
/// (#x20, #xD, #xA, #x9), append a space character (#x20) to the normalized value". A packet
/// declares no attribute types, so every value is CDATA and nothing further is trimmed or
/// collapsed; a tab or a line feed written as a reference stays, as for line ends.
fn attribute_spaces(written: &str) -> Cow<'_, str> {
    if written.contains(['\t', '\n', '\r']) {
        Cow::Owned(
            written
                .replace("\r\n", " ")
                .replace(['\t', '\n', '\r'], " "),
        )
    } else {
        Cow::Borrowed(written)
    }
}

/// Appends `written` to `out` with XML's references expanded, answering whether one no entity
/// defines was kept as written. Text the tokenizer saw no `&` in is copied without a second look
/// for one (ADR 4211).
fn expand(written: &str, references: bool, out: &mut String) -> bool {
    if references {
        unescape_noting(written, out)
    } else {
        out.push_str(written);
        false
    }
}

/// A packet's bytes as text, and where its root element starts; `None` where it holds none.
///
/// Refused before a byte is read where they pass [`MAX_PACKET_BYTES`], because [`parse`] is the
/// crate's entry for bytes nobody has checked and the bound is the decompression-bomb bound a host
/// holds while it decodes (2489-Z08); then UTF-8, which XFA 3.3 writes its packets in.
fn rooted(bytes: &[u8]) -> Result<Option<(&str, usize)>, XmlError> {
    if bytes.len() > MAX_PACKET_BYTES {
        return Err(XmlError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(XmlError::NotUtf8)?;
    Ok(root(text)?.map(|root| (text, root)))
}

/// Adds the attribute `prefix:local` to the open start tag's names `spelled`, refusing a tag past
/// [`MAX_ATTRIBUTES`] and a name already stated: XML 1.0 section 3.1's *Unique Att Spec* is a
/// well-formedness constraint, which section 1.2 makes a fatal error (2489-Z09).
fn unique<'text>(
    spelled: &mut Vec<(&'text str, &'text str)>,
    prefix: &'text str,
    local: &'text str,
) -> Result<(), XmlError> {
    if spelled.len() >= MAX_ATTRIBUTES {
        return Err(XmlError::TooManyAttributes);
    }
    if spelled.contains(&(prefix, local)) {
        let name = if prefix.is_empty() {
            local.to_owned()
        } else {
            format!("{prefix}:{local}")
        };
        return Err(XmlError::RepeatedAttribute(name));
    }
    spelled.push((prefix, local));
    Ok(())
}

/// Expands the entity references XML defines, appending to `out`, and answers whether one was
/// kept as written.
///
/// Five predefined general entities and numeric character references, which is everything a
/// packet may use where the tokenizer resolves nothing and a *declared* entity is dropped with
/// its declaration. An undefined reference is kept verbatim, because dropping it would silently
/// delete text a producer wrote and erroring would refuse a whole packet over one ampersand. It
/// is not XML: XML 1.0's well-formedness constraints Entity Declared and Legal Character each
/// refuse it. So keeping it is a repair, and `true` is the answer that lets a reader holding the
/// document log it — XMP's `model/xmp-reference-undefined`, XFA's
/// `model/xfa-reference-undefined` — which is why every XML reader of this workspace calls this
/// one function.
pub fn unescape_noting(text: &str, out: &mut String) -> bool {
    let mut kept = false;
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return true;
        };
        let reference = &rest[1..end];
        match reference {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                if let Some(character) = numeric(reference) {
                    out.push(character);
                } else {
                    kept = true;
                    out.push_str(&rest[..=end]);
                }
            }
        }
        rest = &rest[end.saturating_add(1)..];
    }
    out.push_str(rest);
    kept
}

/// `#x41` or `#65`, where it is XML 1.0 section 4.1's `CharRef` and names a character its
/// *Legal Character* constraint admits.
///
/// The production is `'&#' [0-9]+ ';' | '&#x' [0-9a-fA-F]+ ';'`: digits and nothing else, so
/// neither a sign nor an upper-case `X`, both of which Rust's integer parsing would take.
fn numeric(reference: &str) -> Option<char> {
    let written = reference.strip_prefix('#')?;
    let (digits, radix) = written
        .strip_prefix('x')
        .map_or((written, 10), |hex| (hex, 16));
    if digits.is_empty() || !digits.chars().all(|digit| digit.is_digit(radix)) {
        return None;
    }
    // not a repair: a reference that is no `CharRef`, or names no legal character, is `None`,
    // which `unescape_noting` keeps as written and answers for.
    let value = u32::from_str_radix(digits, radix).ok()?;
    char::from_u32(value).filter(|&character| legal(character))
}

/// XML 1.0 section 2.2's `Char`: `#x9 | #xA | #xD | [#x20-#xD7FF] | [#xE000-#xFFFD] |
/// [#x10000-#x10FFFF]`. A `char` is never a surrogate, so the range across them is one test.
fn legal(character: char) -> bool {
    matches!(character, '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{FFFD}' | '\u{10000}'..)
}

/// Where the root element's `<` is, the prolog before it read by `xmlparser`, which refuses a
/// malformed one: an XML declaration, a document type declaration, comments and processing
/// instructions (XML 1.0 section 2.8). `None` where the text holds no element.
fn root(text: &str) -> Result<Option<usize>, XmlError> {
    for token in xmlparser::Tokenizer::from(text) {
        let token = token.map_err(|error| XmlError::Malformed(error.to_string()))?;
        if let xmlparser::Token::ElementStart { span, .. } = token {
            return Ok(Some(span.start()));
        }
    }
    Ok(None)
}

/// `text` as XML character data: the three characters markup reserves, and the carriage return,
/// which XML's end-of-line handling would otherwise turn into a line feed on the next read
/// (XML 1.0 section 2.11) — a host's value may hold one as a line break of its own, so it is
/// written as a reference and survives.
pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            other => out.push(other),
        }
    }
    out
}

/// `text` as an attribute value, between either kind of quote: [`escape`]'s characters, both
/// quotes, and the tab and the line feed as well as the carriage return, because XML 1.0
/// section 3.3.3 normalises each white space character of an attribute value to a space on the
/// next read and only a character reference survives it.
pub(crate) fn escape_attribute(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            other => out.push(other),
        }
    }
    out
}

/// The first character of `text` that XML 1.0 cannot carry, which no escaping writes either.
///
/// XML 1.0 section 2.2's `Char` production admits the tab, the line feed, the carriage return and
/// the ranges U+0020 to U+D7FF, U+E000 to U+FFFD and U+10000 to U+10FFFF. XFA 3.3 page 417 restates
/// it and draws the consequence: a value holding any other character can be neither loaded from nor
/// saved to an XML data document. A character reference is held to the same production (XML 1.0's
/// well-formedness constraint on legal characters, which the page cites), and page 126 forbids NUL
/// as text or as a reference, so such a value has no spelling in a `datasets` packet at all. A
/// Rust `char` is never a surrogate, so the production's gap at U+D800 to U+DFFF cannot occur here.
pub(crate) fn first_unwritable(text: &str) -> Option<char> {
    text.chars().find(|&character| {
        !matches!(
            character,
            '\u{9}' | '\u{A}' | '\u{D}' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..
        )
    })
}

/// Whether `name` can be written as an element's tag without escaping, which a data node's name
/// taken from a template must be before this module writes one (XML 1.0 section 2.3's `Name`, its
/// ASCII part, and any character past it, which that production admits nearly whole).
pub(crate) fn is_name(name: &str) -> bool {
    let mut characters = name.chars();
    let starts = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_' || !first.is_ascii());
    starts
        && characters.all(|next| {
            next.is_ascii_alphanumeric() || matches!(next, '_' | '-' | '.') || !next.is_ascii()
        })
}

#[cfg(test)]
thread_local! {
    /// How many prefixes this thread has compared with another, which is what the test of a
    /// prefix's cost counts.
    static COMPARED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::{XmlError, escape, parse};
    use std::sync::Arc;

    /// XML 1.0 section 3.1: an attribute's value is found between its quotes, either kind, with
    /// white space around `=`, by its position among the element's attributes.
    #[test]
    fn an_attributes_value_is_found_between_its_quotes() {
        let text = "<a><b x=\"1\"  y = 'two' z=\"\"/></a>";
        let tree = parse(text.as_bytes()).expect("well-formed");
        let spans: Vec<Option<&str>> = (0..4)
            .map(|at| {
                tree.attribute_value_span(text, 1, at)
                    .and_then(|span| text.get(span))
            })
            .collect();
        assert_eq!(spans, [Some("1"), Some("two"), Some(""), None]);
        assert_eq!(super::escape_attribute("a\"b'\tc"), "a&quot;b&apos;&#x9;c");
    }

    /// An attribute's prefix is kept beside the tree, and resolves through the nearest
    /// declaration of it on the element or an ancestor (Namespaces in XML 1.0 section 6.1).
    #[test]
    fn an_attributes_prefix_resolves_to_its_namespace() {
        let tree = parse(
            b"<a xmlns:q=\"urn:outer\"><b plain=\"1\" q:x=\"2\"/>\
                           <c xmlns:q=\"urn:inner\" q:y=\"3\"/>\
                           <d undeclared:z=\"4\" q:x=\"5\"/></a>",
        )
        .expect("XML");
        assert_eq!(tree.attribute_prefix(1, 0), None);
        assert_eq!(tree.attribute_prefix(1, 1), Some("q"));
        assert_eq!(tree.attribute_namespace(1, 1), Some("urn:outer"));
        // `c`'s own declaration is its attribute 0, prefixed `xmlns`; its `q:y` is attribute 1.
        assert_eq!(tree.attribute_prefix(2, 0), Some("xmlns"));
        assert_eq!(tree.attribute_prefix(2, 1), Some("q"));
        assert_eq!(tree.attribute_namespace(2, 1), Some("urn:inner"));
        assert_eq!(tree.attribute_namespace(3, 0), None);
        // `c`'s declaration ended with it.
        assert_eq!(tree.attribute_namespace(3, 1), Some("urn:outer"));
    }

    /// A start tag's end and an element's content are the ranges a splice needs, and an
    /// empty-element tag has no content range.
    #[test]
    fn ranges_are_the_text_they_name() {
        let text = "<a x=\"1&amp;2\"><b>one &lt;two&gt;</b><c/></a>";
        let tree = parse(text.as_bytes()).expect("well formed");
        let a = tree.get(0).expect("a");
        assert_eq!(a.attribute("x"), Some("1&2"));
        let b = tree.get(1).expect("b");
        assert_eq!(b.text, "one <two>");
        let content = b.content.clone().expect("content");
        assert_eq!(&text[content], "one &lt;two&gt;");
        let c = tree.get(2).expect("c");
        assert!(c.content.is_none());
        assert_eq!(&text[c.start_end.clone()], "/>");
    }

    /// A packet that is not UTF-8 says where its bytes stop being UTF-8.
    #[test]
    fn a_packet_that_is_not_utf8_says_where_it_stops() {
        let Err(XmlError::NotUtf8(cause)) = parse(b"<a>\xC0</a>") else {
            panic!("a packet that is not UTF-8 is refused as such");
        };
        assert_eq!(cause.valid_up_to(), 3);
    }

    /// A mismatched end tag and a truncated packet are refused rather than read as a shorter one.
    /// A reference no entity defines, in content or in an attribute, is kept as written and
    /// answered for (ADR 3795); one inside CDATA is characters, and the five XML defines read.
    #[test]
    fn a_reference_no_entity_defines_is_kept_and_answered_for() {
        let tree = parse(b"<a x=\"&y;\"><b>&z; &amp;</b></a>").expect("well formed");
        assert!(tree.kept_reference);
        let b = tree.child(0, "b").and_then(|index| tree.get(index));
        assert_eq!(b.map(|element| element.text.as_str()), Some("&z; &"));
        assert_eq!(
            tree.get(0).and_then(|element| element.attribute("x")),
            Some("&y;")
        );
        let tree = parse(b"<a><![CDATA[&z;]]>&lt;</a>").expect("well formed");
        assert!(!tree.kept_reference);
    }

    #[test]
    fn unbalanced_packets_are_refused() {
        assert!(matches!(
            parse(b"<a><b></a></b>"),
            Err(XmlError::Malformed(_))
        ));
        assert!(matches!(parse(b"<a><b>"), Err(XmlError::Malformed(_))));
    }

    /// One allocation stands for every spelling of a name (ADR 4107): an element's local name,
    /// an unprefixed element's qualified name and an attribute's name are each shared, a
    /// prefixed element keeps its prefix, and an end tag must still spell its start tag's name.
    #[test]
    fn a_name_is_held_once_however_often_it_is_spelled() {
        let tree = parse(b"<x:a xmlns:x=\"u\"><b n=\"1\"/><b n=\"2\"><x:b/></b></x:a>")
            .expect("well formed");
        let element = |index: usize| tree.get(index).expect("an element");
        assert_eq!(element(0).local, "a");
        assert_eq!(element(0).qualified, "x:a");
        assert_eq!(element(3).qualified, "x:b");
        assert!(Arc::ptr_eq(&element(1).local.0, &element(2).local.0));
        assert!(Arc::ptr_eq(&element(2).local.0, &element(3).local.0));
        assert!(Arc::ptr_eq(&element(1).local.0, &element(1).qualified.0));
        let name = |index: usize| {
            element(index)
                .attributes
                .first()
                .map(|(name, _)| name.clone())
        };
        let (first, second) = (name(1).expect("n"), name(2).expect("n"));
        assert!(Arc::ptr_eq(&first.0, &second.0));
        assert_eq!(element(2).attribute("n"), Some("2"));
        for mismatched in [
            &b"<x:a></y:a>"[..],
            b"<x:a></a>",
            b"<a></x:a>",
            b"<x:ab></x:a>",
        ] {
            assert!(matches!(parse(mismatched), Err(XmlError::Malformed(_))));
        }
        assert!(parse(b"<x:a></x:a>").is_ok());
    }

    /// XML 1.0 section 2.11: a CRLF and a lone CR in character data, CDATA included, reach the
    /// reader as one line feed; a carriage return written as `&#xD;` is a character and stays.
    #[test]
    fn line_ends_are_normalised_on_read() {
        let tree = parse(b"<a>x\r\ny\rz<b><![CDATA[p\r\nq]]></b><c>r&#xD;\r\ns</c></a>")
            .expect("well formed");
        let text = |at: usize| tree.get(at).expect("an element").text.clone();
        assert_eq!(text(0), "x\ny\nz");
        assert_eq!(text(1), "p\nq");
        assert_eq!(text(2), "r\r\ns");
    }

    /// XML 1.0 section 3.3.3: a tab, a line feed, a carriage return and a CRLF in an attribute's
    /// value each read as one space, and nothing is trimmed (every value of a packet is CDATA);
    /// written as references they stay the characters they name.
    #[test]
    fn attribute_whitespace_is_normalised() {
        let tree = parse(b"<a v=\" x\ty\nz\r\nw \" r=\"&#x9;&#xA;\"/>").expect("well formed");
        let a = tree.get(0).expect("a");
        assert_eq!(a.attribute("v"), Some(" x y z w "));
        assert_eq!(a.attribute("r"), Some("\t\n"));
    }

    /// An element holds its attributes, in their order, in a list of their number, and its text,
    /// once it is closed, in a string of its length (ADR 4107).
    #[test]
    fn an_element_holds_no_spare_capacity() {
        let tree = parse(b"<a p=\"1\" q=\"2\" r=\"3\"><b s=\"4\"/>one &amp; two<c/>three</a>")
            .expect("well formed");
        let a = tree.get(0).expect("a");
        let spelled: Vec<(&str, &str)> = a
            .attributes
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(spelled, [("p", "1"), ("q", "2"), ("r", "3")]);
        assert_eq!(a.attributes.capacity(), 3);
        assert_eq!(tree.get(1).map(|b| b.attributes.capacity()), Some(1));
        assert_eq!(tree.get(2).map(|c| c.attributes.capacity()), Some(0));
        assert_eq!(a.text, "one & twothree");
        assert_eq!(a.text.capacity(), a.text.len());
    }

    /// A carriage return survives a write and a read: XML would normalise a literal one away.
    #[test]
    fn a_carriage_return_is_written_as_a_reference() {
        let written = format!("<v>{}</v>", escape("one\rtwo & <three>"));
        let tree = parse(written.as_bytes()).expect("well formed");
        assert_eq!(tree.get(0).expect("v").text, "one\rtwo & <three>");
    }

    /// Namespaces in XML 1.0 section 6.1: a declaration is in scope in the element that makes it
    /// and its descendants, unless one of them redeclares the prefix. An element taken out keeps
    /// the declarations of its ancestors it does not make itself, the innermost winning, and the
    /// rest of its text byte for byte; an empty-element tag is whole too.
    #[test]
    fn an_element_taken_out_keeps_the_namespaces_in_scope_around_it() {
        let text = "<r xmlns:x=\"urn:outer\" xmlns=\"urn:default\"><s xmlns:x=\"urn:inner\">\
                    <form1 x:dataNode=\"dataGroup\" xmlns=\"urn:own\"><a>1</a></form1><e/></s></r>";
        let tree = parse(text.as_bytes()).expect("well formed");
        assert_eq!(
            tree.extracted(text, 2).as_deref(),
            Some(
                "<form1 xmlns:x=\"urn:inner\" x:dataNode=\"dataGroup\" xmlns=\"urn:own\"><a>1</a></form1>"
            )
        );
        assert_eq!(
            tree.extracted(text, 4).as_deref(),
            Some("<e xmlns=\"urn:default\" xmlns:x=\"urn:inner\"/>")
        );
        assert_eq!(tree.extracted(text, 9), None);
    }

    /// The crate's entry for unchecked bytes holds its own bound (2489-Z08): a packet past
    /// [`crate::MAX_PACKET_BYTES`] is refused by name before a byte of it is read, where a
    /// packet of spaces was read as one that holds no element.
    #[test]
    fn a_packet_past_the_bound_is_refused_before_it_is_read() {
        let bytes = vec![b' '; crate::MAX_PACKET_BYTES + 1];
        assert!(matches!(parse(&bytes), Err(XmlError::TooLarge { .. })));
        assert!(parse(&bytes[1..]).is_ok());
    }

    /// XML 1.0 section 3.1's *Unique Att Spec* refuses a start tag that states an attribute name
    /// twice, and section 1.2 makes that a fatal error, so the packet is refused by name rather
    /// than read as the first value or the last (2489-Z09). A name repeated with another prefix
    /// is another name; and a start tag past the attribute bound is refused.
    #[test]
    fn a_duplicate_attribute_is_refused_or_noted() {
        use std::fmt::Write as _;
        let repeated = parse(b"<a presence=\"visible\" presence=\"hidden\"/>");
        assert!(
            matches!(repeated, Err(XmlError::RepeatedAttribute(ref name)) if name == "presence"),
            "{repeated:?}"
        );
        let prefixed = parse(b"<a xmlns:x=\"urn:x\" x:presence=\"a\" presence=\"b\"/>");
        assert!(prefixed.is_ok(), "{prefixed:?}");
        let crowded = |count: usize| {
            let names = (0..count).fold(String::new(), |mut names, at| {
                let _ = write!(names, " a{at}=\"\"");
                names
            });
            parse(format!("<a{names}/>").as_bytes())
        };
        assert!(crowded(super::MAX_ATTRIBUTES).is_ok());
        assert!(matches!(
            crowded(super::MAX_ATTRIBUTES + 1),
            Err(XmlError::TooManyAttributes)
        ));
    }

    /// XML 1.0 section 4.1's `CharRef` is digits alone, so `&#+65;` is none; and its *Legal
    /// Character* constraint refuses `&#0;`, `&#1;` and `&#xFFFE;`, which section 2.2's `Char`
    /// does not hold. Each is kept as written and answered for, as an undefined reference is
    /// (2489-Z09), and `&#X41;` with its upper-case `X` is no `CharRef` either.
    #[test]
    fn a_reference_to_no_legal_character_is_kept_and_answered_for() {
        for written in [
            "&#0;", "&#+65;", "&#1;", "&#xFFFE;", "&#X41;", "&#x;", "&#;",
        ] {
            let tree = parse(format!("<a>{written}</a>").as_bytes()).expect("well formed");
            let a = tree.get(0).expect("a");
            assert_eq!(a.text, written);
            assert!(tree.kept_reference, "{written}");
        }
        let tree = parse(b"<a>&#65;&#x41;&#x9;&#x10FFFF;</a>").expect("well formed");
        assert_eq!(tree.get(0).expect("a").text, "AA\t\u{10FFFF}");
        assert!(!tree.kept_reference);
    }

    /// An `exData` inside another adds no copy of its content: what the tree holds of the nested
    /// ones is at most what the packet writes.
    #[test]
    fn nested_ex_data_is_held_once() {
        let mut text = "x".repeat(1000);
        for _ in 0..10 {
            text = format!("<exData>{text}</exData>");
        }
        let tree = parse(text.as_bytes()).expect("well formed");
        assert!(
            tree.foreign.len() < 2 * text.len(),
            "{} bytes held of a packet of {}",
            tree.foreign.len(),
            text.len()
        );
        // The outermost holds markup, and each holds what lies between its own tags.
        let inner = format!("{}</exData>", "x".repeat(1000));
        assert!(tree.markup(0).expect("markup").ends_with("</exData>"));
        assert!(tree.markup(8).expect("markup").ends_with(&inner));
        assert_eq!(tree.markup(9), Some("x".repeat(1000).as_str()));
    }

    /// An attribute's prefix is resolved once an element and not once an attribute: the
    /// declarations looked at do not grow with the attributes that share a prefix.
    #[test]
    fn a_prefix_is_resolved_without_a_scan_of_every_declaration() {
        use std::fmt::Write as _;
        let mut text = String::new();
        for level in 0..100 {
            let _ = write!(text, "<a{level}");
            for at in 0..100 {
                let _ = write!(text, " xmlns:p{level}q{at}=\"urn:{level}:{at}\"");
            }
            text.push('>');
        }
        for _ in 0..100 {
            text.push_str("<e");
            for at in 0..100 {
                let _ = write!(text, " p0q0:a{at}=\"\"");
            }
            text.push_str("/>");
        }
        for level in (0..100).rev() {
            let _ = write!(text, "</a{level}>");
        }
        let before = super::COMPARED.with(std::cell::Cell::get);
        let tree = parse(text.as_bytes()).expect("well formed");
        for element in 100..200 {
            for at in 0..100 {
                assert_eq!(tree.attribute_namespace(element, at), Some("urn:0:0"));
            }
        }
        let compared = super::COMPARED.with(std::cell::Cell::get) - before;
        // One comparison takes back each of the 10 000 declarations and one finds each of the
        // 10 000 attributes' prefixes; a scan is a hundred times the second. A map compares a few
        // hundred more where two hashes agree in part, another number with each run's seed, so the
        // bound stands a tenth of the way to a scan's 1 000 000.
        assert!(compared <= 100_000, "{compared} prefixes compared");
    }
}
