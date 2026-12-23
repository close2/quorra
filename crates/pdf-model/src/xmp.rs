//! ISO 32000-2 §14.3.2's metadata streams: XMP, read.
//!
//! > The contents of a metadata stream shall be the metadata represented in Extensible Markup
//! > Language (XML) and the grammar of the XML representing the metadata shall be defined
//! > according to the extensible metadata platform specification (ISO 16684-1).
//!
//! That sentence is why this module exists, and why it needed a decision before it was written:
//! reading it is an XML parser over untrusted bytes, which is a dependency decision rather than a
//! reading. ADR 0186 takes it. `xmlparser` is a pull tokenizer with no
//! dependencies at all, `#![forbid(unsafe_code)]`, that resolves no entity and opens no file — so
//! the two attacks XML is famous for, the billion-laughs expansion and the external entity, have
//! nothing to work with. What is left to bound is this module's own stack and allocation, which
//! the four constants below do.
//!
//! # What a metadata stream is, structurally
//!
//! An XMP packet is RDF/XML narrowed to one shape. Properties live on or under `rdf:Description`
//! elements, and ISO 16684-1 section 7.5 gives a simple property two spellings that mean the same
//! thing — an attribute on the description, or a child element:
//!
//! ```xml
//! <rdf:Description rdf:about="" pdf:Producer="An exporter"/>
//! <rdf:Description rdf:about=""><pdf:Producer>An exporter</pdf:Producer></rdf:Description>
//! ```
//!
//! and three container forms, `rdf:Alt`, `rdf:Seq` and `rdf:Bag`, whose items are `rdf:li`
//! elements. A language alternative is an `rdf:Alt` whose items carry `xml:lang`; `x-default` is
//! ISO 16684-1 section 8.2.2.4's name for the one to show when nothing better is known, and it is
//! what §12.2's `/DisplayDocTitle` ends up asking for.
//!
//! # A prefix is not a name
//!
//! `dc:title` is not a name; `{http://purl.org/dc/elements/1.1/}title` is. XML lets a document
//! bind any prefix to any namespace, and XMP packets in the wild do — `<pdfaid:part>` and
//! `<pdfaId:part>` are the same property. So every element and attribute name here is resolved
//! through the `xmlns` bindings in scope before it is compared with anything, and [`Xmp::text`]
//! takes a namespace **URI**. The prefixes are constants ([`DC`], [`PDF`], [`XMP`]) so that a
//! caller never spells one.
//!
//! # What is read and what is deliberately not
//!
//! Simple properties in both spellings, and all three containers. A property whose value is a
//! *structure* — ISO 16684-1 section 7.6, an `rdf:parseType="Resource"` or a nested
//! `rdf:Description` — is recorded as [`Value::Structure`]: the property is reported as present and
//! its value is reported as uninterpreted, which is the difference between a gap and a silence.
//! Nothing in clause 12 or 14 asks for one; `xmpMM:DerivedFrom` and `xmpTPg:MaxPageSize` are the
//! common ones and neither reaches a pixel.
//!
//! **A caller that needs the fields asks for them.** [`Xmp::parse_detail`] walks the same grammar
//! and keeps everything, as [`Detail`] rather than [`Value`]: ISO 19005-2's extension schema
//! container is a bag of structures whose fields are sequences of structures, so a validator
//! cannot work from a value that says only *structure*. It is a second entry point rather than a
//! richer [`Value`] because the two readings have different callers — nothing that draws a page
//! wants the larger one, and the packet is untrusted bytes whose parsed size this module bounds.
//!
//! Qualifiers other than `xml:lang` are dropped, which is the same statement: ISO 16684-1 section
//! 7.8 writes a value that has them as a description whose `rdf:value` is the value and whose other
//! fields are the qualifiers, so [`Value`] is what `rdf:value` states and loses the annotation on
//! it. [`Detail`] keeps the description as it is written.

use pdf_syntax::{Dictionary, Document};

mod serialisation;

pub use serialisation::{RdfDeparture, RdfSerialisation};

/// The Dublin Core namespace, which carries `dc:title`, `dc:creator` and `dc:description`.
pub const DC: &str = "http://purl.org/dc/elements/1.1/";
/// Adobe's PDF schema: `pdf:Producer`, `pdf:Keywords`, `pdf:Trapped`.
pub const PDF: &str = "http://ns.adobe.com/pdf/1.3/";
/// The XMP basic schema: `xmp:CreatorTool`, `xmp:CreateDate`, `xmp:ModifyDate`.
pub const XMP: &str = "http://ns.adobe.com/xap/1.0/";
/// The RDF syntax namespace, whose `Description`, `Alt`, `Seq`, `Bag` and `li` are the grammar.
///
/// Public because ISO 16684-1 section 6.2 makes it a namespace a *property* may not be in, save
/// for `rdf:type`, and a validator asking that has to spell the URI the same way this reader
/// resolved it to.
pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// The XML namespace, bound to the `xml` prefix by the XML specification itself and never
/// declared. Its `lang` attribute is what makes an `rdf:Alt` a language alternative.
///
/// Public for [`RDF`]'s reason: section 6.2 restricts it in the same sentence.
pub const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// The XMP Media Management namespace, whose `History` property records what was done to a file.
///
/// Public because [`record`] writes into that property and a caller that reads the result back
/// — `pdf_archive` is the one here — has to spell the same URI rather than the same prefix.
pub const XMP_MM: &str = "http://ns.adobe.com/xap/1.0/mm/";

/// The field namespace of ISO 16684-1's `ResourceEvent` value type.
///
/// `xmpMM:History` is an ordered array of `ResourceEvent` structures, and the fields an
/// [`Event`] states — `action`, `parameters`, `when` — are that value type's rather than any
/// one schema's, which is why they are in a namespace of their own.
pub const RESOURCE_EVENT: &str = "http://ns.adobe.com/xap/1.0/sType/ResourceEvent#";

/// The extension schema container schema's namespace, ISO 19005-2 section 6.6.2.3.3.
///
/// Its own `pdfaExtension:schemas` property is the bag of descriptions a file carries, and the
/// four namespaces below are the field namespaces its tables give the value types it nests.
pub const EXTENSION: &str = "http://www.aiim.org/pdfa/ns/extension/";

/// The Schema value type's field namespace, whose required prefix is `pdfaSchema`.
pub const EXTENSION_SCHEMA: &str = "http://www.aiim.org/pdfa/ns/schema#";

/// The Property value type's field namespace, whose required prefix is `pdfaProperty`.
pub const EXTENSION_PROPERTY: &str = "http://www.aiim.org/pdfa/ns/property#";

/// The `ValueType` value type's field namespace, whose required prefix is `pdfaType`.
pub const EXTENSION_TYPE: &str = "http://www.aiim.org/pdfa/ns/type#";

/// The Field value type's field namespace, whose required prefix is `pdfaField`.
pub const EXTENSION_FIELD: &str = "http://www.aiim.org/pdfa/ns/field#";

/// The PDF/UA identification schema's namespace, ISO 14289-1 clause 5 and ISO 14289-2 clause 5.
///
/// One URI for both parts: part 2 keeps part 1's "for compatibility reasons", and its required
/// prefix is `pdfuaid`. [`crate::pdfua`] reads and removes it.
pub const PDFUAID: &str = "http://www.aiim.org/pdfua/ns/id/";

/// The largest metadata stream this module will look at, decoded.
///
/// The clause states no limit and a stream is arbitrary compressed data, so this is a
/// decompression-bomb bound rather than a reading (principle 3). Measured: the largest of the
/// 319 corpus streams decodes to 78 121 bytes, so 8 MiB is a hundred times the largest packet
/// anyone here writes.
const MAX_BYTES: usize = 8 << 20;

/// The deepest element nesting this module will follow.
///
/// The tokenizer is iterative, so this bounds *this* module's stack vector rather than the
/// parser's. XMP's own grammar is five deep at its worst — `rdf:RDF`, `rdf:Description`, a
/// property, a container, an `rdf:li` — and a structured value adds two.
const MAX_DEPTH: usize = 64;

/// Most properties one packet may state.
const MAX_PROPERTIES: usize = 4096;

/// Most items one container may hold.
const MAX_ITEMS: usize = 4096;

/// Most bytes one property value may carry.
///
/// `dc:description` is prose and `pdf:Keywords` can be a paragraph, so this is generous; what it
/// refuses is a packet that spends a megabyte on one string.
const MAX_VALUE_BYTES: usize = 1 << 20;

/// Why a metadata stream could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum XmpError {
    /// The stream would not decode — a filter this tree refuses, or a missing decryption key.
    #[error("the metadata stream would not decode")]
    Undecodable,
    /// The packet is larger than `MAX_BYTES`.
    #[error("the metadata stream is {bytes} bytes, past this reader's {MAX_BYTES}-byte bound")]
    TooLarge {
        /// What the stream decoded to.
        bytes: usize,
    },
    /// The bytes are not text in any of the three encodings ISO 16684-1 section 7.1 names.
    #[error("the metadata stream is not UTF-8, UTF-16 or UTF-32 text")]
    NotText,
    /// The XML is malformed, at a line and column of the decoded packet.
    #[error("malformed XML at {line}:{column}: {detail}")]
    Malformed {
        /// The line the tokenizer stopped on, counting from one.
        line: u32,
        /// The column it stopped at, counting from one.
        column: u32,
        /// What it said.
        detail: String,
    },
    /// A close tag names an element other than the one it closes, or an element is never closed.
    ///
    /// A separate variant because it is a separate reader's finding: `xmlparser` is a
    /// *tokenizer*, so it checks a tag's syntax and not the document's tree, and nothing but
    /// this module notices that `<a></b>` is not XML.
    #[error("unbalanced XML: {detail}")]
    Unbalanced {
        /// Which element, and what closed it.
        detail: String,
    },
    /// One of this module's four budgets was reached.
    #[error("the packet exceeds this reader's bound on {what}")]
    TooMuch {
        /// Which bound: `"nesting depth"`, `"properties"`, `"array items"`, `"value length"`.
        what: &'static str,
    },
}

/// A property's value, in the three shapes ISO 16684-1 gives one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A simple property: one string, whatever the spelling it arrived in.
    Text(String),
    /// `rdf:Alt`, whose items are alternatives and whose first is the default.
    ///
    /// Each is its `xml:lang` and its text. A language alternative that states no `xml:lang` is
    /// legal RDF and gets `None`, and [`Xmp::text`] treats it as the default.
    Alt(Vec<(Option<String>, String)>),
    /// `rdf:Seq`, an ordered array.
    Seq(Vec<String>),
    /// `rdf:Bag`, an unordered array. Kept distinct from [`Value::Seq`] because the file said so.
    Bag(Vec<String>),
    /// ISO 16684-1 section 7.6's structured value, present and not interpreted. See the module
    /// comment.
    Structure,
}

/// A property's value with everything the packet states about it, [`Value::Structure`] included.
///
/// [`Value`] is what a *viewer* needs: one string to show, or a list of them. This is what a
/// *validator* needs, and it exists because ISO 19005-2 section 6.6.2.3.3's extension schema
/// container schema is a bag of structures whose fields are themselves sequences of structures — a
/// reader that reported only that a structure was *present* could not check one field of it. Read
/// with [`Xmp::parse_detail`], which a caller asks for deliberately: building this costs a second
/// representation of the packet, and nothing that draws a page wants one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    /// A simple property: one string, as [`Value::Text`].
    Text(String),
    /// `rdf:Alt`, each item with its `xml:lang` where it states one.
    Alt(Vec<(Option<String>, Detail)>),
    /// `rdf:Seq`, an ordered array.
    Seq(Vec<Detail>),
    /// `rdf:Bag`, an unordered array.
    Bag(Vec<Detail>),
    /// ISO 16684-1 section 7.6's structured value, with its fields in the order stated.
    Structure(Vec<Property>),
}

impl Detail {
    /// The text of a simple value, and nothing for any other shape.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text.as_str()),
            _ => None,
        }
    }

    /// A structure's fields, in the order the packet states them.
    #[must_use]
    pub fn fields(&self) -> Option<&[Property]> {
        match self {
            Self::Structure(fields) => Some(fields.as_slice()),
            _ => None,
        }
    }

    /// One field of a structure, by namespace URI and local name.
    #[must_use]
    pub fn field(&self, namespace: &str, local: &str) -> Option<&Property> {
        self.fields()?
            .iter()
            .find(|field| field.name.namespace == namespace && field.name.local == local)
    }

    /// The items of an `rdf:Seq` or an `rdf:Bag`, and nothing for any other shape.
    ///
    /// An `rdf:Alt`'s items are [`Self::alternatives`] instead, because dropping their languages
    /// here would make the two arrays look interchangeable when they are not.
    #[must_use]
    pub fn array(&self) -> Option<&[Detail]> {
        match self {
            Self::Seq(items) | Self::Bag(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// An `rdf:Alt`'s items, each with the `xml:lang` it states.
    #[must_use]
    pub fn alternatives(&self) -> Option<&[(Option<String>, Detail)]> {
        match self {
            Self::Alt(items) => Some(items.as_slice()),
            _ => None,
        }
    }
}

/// One property or field as a packet states it, for [`Xmp::parse_detail`].
///
/// The prefix is here because a prefix is *usually* not a name — see the module comment — and twice
/// in ISO 19005 it is: ISO 19005-2 section 6.6.2.3.3 requires the fields of its four value types to
/// be spelled with the prefixes its tables name, and section 6.6.2.2 says a prefix means nothing
/// *except* where one is identified as required. A reader that resolved the prefix away could
/// not answer that requirement, so it is kept beside the resolved name rather than instead of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    /// The resolved name: a namespace URI and a local name.
    pub name: Name,
    /// The prefix the packet spelled it with, empty where it used none.
    pub prefix: String,
    /// The value.
    pub value: Detail,
}

/// A resolved property name: a namespace URI and a local name, never a prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    /// The namespace URI the element's prefix was bound to, empty for an unqualified name.
    pub namespace: String,
    /// The local part.
    pub local: String,
}

/// One document's or object's XMP, as a list of properties in the order the packet states them.
///
/// A list rather than a map: a packet may state one property twice — two `rdf:Description`
/// elements about the same subject is the ordinary way to split schemas — and a map would drop
/// the second silently. Lookup is linear over a few dozen entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Xmp {
    properties: Vec<(Name, Value)>,
}

impl Xmp {
    /// Reads the `/Metadata` stream of a catalog, page, or any of Table 348's other components.
    ///
    /// `None` where the dictionary states no `/Metadata` — the entry is optional everywhere it
    /// appears. Table 347's `/Type /Metadata` and `/Subtype /XML` are *required* entries, and a
    /// stream that omits them is still read: the requirement binds a writer, and refusing to read
    /// a packet whose bytes are plainly XMP because its dictionary is short of a name would be
    /// this reader inventing a rule. Measured, and the measurement is why the sentence is short:
    /// all 319 corpus streams state both entries correctly, so nothing here depends on it.
    ///
    /// # Errors
    ///
    /// [`XmpError`] where the stream is present and could not be read, which is the case worth
    /// reporting: a document that carries metadata this program cannot parse should say so.
    ///
    /// A reference the packet's XML does not define is kept as written and logged, at the stream
    /// (ADR 3752).
    pub fn read(document: &Document, dictionary: &Dictionary) -> Option<Result<Self, XmpError>> {
        let object = document.get_key(dictionary, "Metadata");
        let stream = object.as_stream()?;
        Some(match document.decoded_stream_data(stream) {
            Some(bytes) => Self::parse_noting(&bytes).map(|(xmp, kept)| {
                if kept {
                    let at = dictionary
                        .get("Metadata")
                        .and_then(pdf_syntax::Object::as_reference)
                        .map_or(pdf_syntax::Site::WholeFile, pdf_syntax::Site::Object);
                    document.record_repair(&crate::repair::XMP_REFERENCE_UNDEFINED, at);
                }
                xmp
            }),
            None => Err(XmpError::Undecodable),
        })
    }

    /// The document-level packet, from the catalog's `/Metadata` (§7.7.2, Table 29).
    ///
    /// # Errors
    ///
    /// As [`Xmp::read`].
    pub fn document(document: &Document) -> Option<Result<Self, XmpError>> {
        // not a repair: an unreadable catalog declines (None), the answer for a document with no
        // such entry; nothing is read in its place, and the catalog's own failure is recorded
        // where the page tree reads it (CATALOG_UNREADABLE).
        let catalog = document.catalog().ok()?;
        Self::read(document, &catalog)
    }

    /// Parses a packet's bytes.
    ///
    /// # Errors
    ///
    /// [`XmpError`] for a packet that is too large, is not text, is not well-formed XML, or
    /// exceeds one of this module's four budgets.
    ///
    /// A caller holding the document reads through [`Xmp::read`], which logs what this reads past.
    pub fn parse(bytes: &[u8]) -> Result<Self, XmpError> {
        Self::parse_noting(bytes).map(|(xmp, _)| xmp)
    }

    /// [`Xmp::parse`], answering as well whether a reference was kept as written ([`unescape_noting`]).
    fn parse_noting(bytes: &[u8]) -> Result<(Self, bool), XmpError> {
        let text = text_of(bytes)?;
        let read = Reader::new(false).run(&text)?;
        Ok((
            Self {
                properties: read.properties,
            },
            read.references_kept.get(),
        ))
    }

    /// Parses a packet's bytes, keeping the structure fields [`Value`] drops.
    ///
    /// Every property in the order the packet states them, as [`Detail`] rather than [`Value`].
    /// The two readings are the same walk over the same grammar and differ only in what they
    /// keep, so a caller that wants both parses twice deliberately rather than paying for the
    /// larger one everywhere.
    ///
    /// # Errors
    ///
    /// As [`Xmp::parse`].
    pub fn parse_detail(bytes: &[u8]) -> Result<Vec<Property>, XmpError> {
        let text = text_of(bytes)?;
        Ok(Reader::new(true).run(&text)?.details)
    }

    /// How many top-level `rdf:RDF` elements a packet's bytes state.
    ///
    /// ISO 16684-1 section 7.1 requires a single XMP packet to be serialised using a single
    /// `rdf:RDF` element, and neither [`Self::parse`] nor [`Self::parse_detail`] can be asked
    /// how many there were: both hand back the properties, which two roots would merge into one
    /// list. A validator has to be able to tell those apart, so the count is its own reading of
    /// the same walk rather than a field on [`Xmp`] — an [`Xmp`] built by
    /// [`Self::from_properties`] never saw a packet and could only lie about it.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn rdf_elements(bytes: &[u8]) -> Result<usize, XmpError> {
        let text = text_of(bytes)?;
        Ok(Reader::new(false).run(&text)?.rdf_elements)
    }

    /// Every element of a packet that carries character data where none is permitted.
    ///
    /// ISO 16684-1 section 7.2 closes by confining non-white character data to the element
    /// content of the leaf elements that stand for simple XMP values; everything else in a
    /// packet — the `rdf:RDF`, a description, one of the three containers, a property whose
    /// value some child element carries — may hold white space, markup and nothing besides.
    /// Neither [`Self::parse`] nor [`Self::parse_detail`] can be asked about it, for
    /// [`Self::rdf_elements`]'s reason: both hand back the values, and the text a packet put
    /// where no value could hold it is gone from those by construction.
    ///
    /// Each element is named as the packet spelled its tag, in the order the elements closed, and
    /// an element is named once however many runs of character data it held. The list is
    /// **not** a rule about which elements are leaves in some other sense: an element this reader
    /// does not interpret, and anything above the packet's `rdf:RDF`, are passed over rather than
    /// reported, so what comes back under-reports and never over-reports.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn stray_character_data(bytes: &[u8]) -> Result<Vec<String>, XmpError> {
        let text = text_of(bytes)?;
        Ok(Reader::new(false).run(&text)?.strays)
    }

    /// Every namespace prefix a packet uses on an element or an attribute that no declaration in
    /// scope binds to a namespace, each named once, in the order the packet first uses it.
    ///
    /// ISO 16684-1 section 7.1 requires serialised XMP to be well-formed XML and well-formed RDF,
    /// and the RDF/XML Syntax Specification (section 6) does not take a document that fails to
    /// conform to Namespaces in XML. That recommendation's section 5 requires every prefix but
    /// `xml` and `xmlns` to have been declared on the element using it or on one of its
    /// ancestors, and its section 3 forbids declaring a prefix to an empty namespace name — so a
    /// prefix that resolves to no namespace here breaks one of the two, whichever it is.
    ///
    /// [`Self::parse`] reads such a packet anyway, with the name in no namespace, because a
    /// viewer showing a title is better served by the bytes than by a refusal; a validator has
    /// to be able to ask, for [`Self::rdf_elements`]'s reason, and this is the question.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn undeclared_prefixes(bytes: &[u8]) -> Result<Vec<String>, XmpError> {
        let text = text_of(bytes)?;
        Ok(Reader::new(false).run(&text)?.undeclared)
    }

    /// Every property, in the order the packet states them.
    #[must_use]
    pub fn properties(&self) -> &[(Name, Value)] {
        &self.properties
    }

    /// The packet a caller already holds the properties of.
    ///
    /// [`Self::properties`]'s inverse, and it exists because a packet read in one process is
    /// needed in another: `viewer-confined` carries a confined viewer's `/Metadata` to its host,
    /// and without this the host would have the properties and no [`Xmp`] to ask
    /// [`Self::title`] of. A reader that can do something no caller can ask for is the failure
    /// `doc/todo/01`'s fifth sweep looks for.
    ///
    /// **The parser's bounds are not this constructor's.** [`Self::parse`] refuses a packet that
    /// states more properties, deeper nesting or longer values than its budgets allow, because
    /// those bound what *hostile bytes* can make this reader build; a caller assembling a list it
    /// already holds is not that, and the transport that does it bounds its own message.
    #[must_use]
    pub fn from_properties(properties: Vec<(Name, Value)>) -> Self {
        Self { properties }
    }

    /// The value of one property, by namespace URI and local name.
    #[must_use]
    pub fn value(&self, namespace: &str, local: &str) -> Option<&Value> {
        self.properties
            .iter()
            .find(|(name, _)| name.namespace == namespace && name.local == local)
            .map(|(_, value)| value)
    }

    /// One property as the single string a caller wants to show.
    ///
    /// A simple property gives its text. A language alternative gives `x-default` where the
    /// packet states one, and otherwise its first item — which is the order ISO 16684-1
    /// Section 8.2.2.4 puts them in, its first item being the default. An array gives its first
    /// item; a structure gives nothing, because it has no single string to give.
    #[must_use]
    pub fn text(&self, namespace: &str, local: &str) -> Option<&str> {
        match self.value(namespace, local)? {
            Value::Text(text) => Some(text.as_str()),
            Value::Alt(items) => items
                .iter()
                .find(|(lang, _)| {
                    lang.as_deref()
                        .is_some_and(|lang| same_language(lang, "x-default"))
                })
                .or_else(|| items.first())
                .map(|(_, text)| text.as_str()),
            Value::Seq(items) | Value::Bag(items) => items.first().map(String::as_str),
            Value::Structure => None,
        }
    }

    /// One property in a particular language, where it is a language alternative that has it.
    ///
    /// The match is on the `xml:lang` the packet wrote, not on RFC 4647's lookup: a fallback
    /// from `en-GB` to `en` is a policy a *host* has, and inventing one here would put it out of
    /// that host's reach. Case is `same_language`'s business rather than the tag's.
    #[must_use]
    pub fn text_in(&self, namespace: &str, local: &str, language: &str) -> Option<&str> {
        match self.value(namespace, local)? {
            Value::Alt(items) => items
                .iter()
                .find(|(lang, _)| {
                    lang.as_deref()
                        .is_some_and(|lang| same_language(lang, language))
                })
                .map(|(_, text)| text.as_str()),
            _ => None,
        }
    }

    /// One property's items, where it is an array.
    #[must_use]
    pub fn items(&self, namespace: &str, local: &str) -> Option<&[String]> {
        match self.value(namespace, local)? {
            Value::Seq(items) | Value::Bag(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// `dc:title`, which is what §12.2's `/DisplayDocTitle` names.
    ///
    /// > A flag specifying whether the window's title bar should display the document title taken
    /// > from the `dc:title` element of the XMP metadata stream (see 14.3.2, "Metadata streams").
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.text(DC, "title")
    }

    /// `dc:creator`, the XMP counterpart Table 349's NOTE gives `/Author`.
    ///
    /// A `Seq` in XMP against one string in the dictionary, which is §14.3.1's whole argument for
    /// the stream: "a document's authors can be represented as a list".
    #[must_use]
    pub fn authors(&self) -> Option<&[String]> {
        self.items(DC, "creator")
    }

    /// `dc:description`, the counterpart of `/Subject`.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.text(DC, "description")
    }

    /// `pdf:Producer`, the counterpart of `/Producer`.
    #[must_use]
    pub fn producer(&self) -> Option<&str> {
        self.text(PDF, "Producer")
    }

    /// `pdf:Keywords`, the counterpart of `/Keywords`.
    #[must_use]
    pub fn keywords(&self) -> Option<&str> {
        self.text(PDF, "Keywords")
    }

    /// `xmp:CreatorTool`, the counterpart of `/Creator`.
    #[must_use]
    pub fn creator_tool(&self) -> Option<&str> {
        self.text(XMP, "CreatorTool")
    }

    /// `xmp:CreateDate`, the counterpart of `/CreationDate`.
    ///
    /// The string as written. XMP dates are ISO 8601 and §7.9.4's are not, so this is *not* a
    /// [`pdf_syntax::Date`] and is deliberately not converted into one: they are two grammars,
    /// and a reader that silently reshaped one into the other would be answering a question
    /// about the file with a guess.
    #[must_use]
    pub fn created(&self) -> Option<&str> {
        self.text(XMP, "CreateDate")
    }

    /// `xmp:ModifyDate`, the counterpart of `/ModDate`. As [`Xmp::created`].
    #[must_use]
    pub fn modified(&self) -> Option<&str> {
        self.text(XMP, "ModifyDate")
    }

    /// Whether the packet stated nothing this reader understood.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
    }
}

/// A schema's properties, to be stated in a packet as ISO 16684-1 section 7.5's simple values.
///
/// One namespace and one prefix rather than a property list of arbitrary names, because that is
/// what a *schema* is and what the one caller writes: an identification schema is a fixed set of
/// scalar properties in one namespace whose prefix its own subclause makes required.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema<'a> {
    /// The namespace URI the properties belong to.
    pub namespace: &'a str,
    /// The prefix to spell them with.
    pub prefix: &'a str,
    /// The properties, as local name and value, in the order they are to be written.
    pub properties: &'a [(&'a str, String)],
}

/// Why a packet could not be written.
///
/// Separate from [`XmpError`] because the two say different things: that one is a packet this
/// tree cannot *read*, and these are all reasons a packet cannot be *edited* while leaving the
/// rest of it exactly as its producer wrote it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WriteError {
    /// The packet is not UTF-8, and this writer edits a packet's own bytes.
    #[error("the packet is not UTF-8 text, and this writer edits a packet's own bytes")]
    NotUtf8,
    /// The packet's XML does not parse, so no span in it can be trusted.
    #[error("the packet's XML does not parse: {detail}")]
    Malformed {
        /// What the tokenizer said.
        detail: String,
    },
    /// The packet holds no `rdf:RDF` element a description can go inside.
    ///
    /// Exactly one, with a close tag of its own, is what this writer needs: a packet stating two
    /// leaves no answer to which of them the schema belongs in, and a self-closing one has no
    /// inside at all.
    #[error(
        "the packet states {found} rdf:RDF elements and none this writer can put a description \
         inside"
    )]
    NoPlaceForADescription {
        /// How many were found.
        found: usize,
    },
    /// The packet states an `xmpMM:History` this writer cannot append an event to.
    ///
    /// Never *replaced*: a history is the record of what was done to a file before this
    /// conversion, and overwriting it would lose exactly the provenance the subclause that asks
    /// for the new entry exists to keep. So a packet whose history is not one `rdf:Seq` this
    /// writer can find the end of leaves the packet untouched and the caller saying so.
    #[error(
        "the packet states {found} xmpMM:History properties and none this writer can append an \
         event to"
    )]
    NoPlaceForAnEvent {
        /// How many were found.
        found: usize,
    },
    /// A prefix a standard requires already means another namespace in this packet.
    ///
    /// [`respell`]'s own refusal. Taking the prefix over would change what every name spelled
    /// with it means, which is the opposite of an edit that leaves the packet saying what its
    /// producer said. Reported for a name in the required namespace carrying no prefix at all
    /// as well, where there is no token to move.
    #[error("the prefix {prefix} already means {namespace} in this packet")]
    PrefixMeansSomethingElse {
        /// The prefix the standard requires.
        prefix: String,
        /// What the packet binds it to instead.
        namespace: String,
    },
    /// The packet does not describe a value type a field is to be added to in a form
    /// [`describe_fields`] can extend.
    ///
    /// Exactly one description of the type in the packet, with a close tag of its own and at most
    /// one `pdfaType:field` that is a single `rdf:Seq` with one, is what that writer needs: a type
    /// described twice leaves no answer to which description the field belongs in, and one written
    /// as a self-closing element has no inside to put it.
    #[error(
        "the packet describes the value type {type_name} {found} times in a form this writer can \
         add a field to, and it needs exactly one"
    )]
    NoPlaceForAField {
        /// The `pdfaType:type` the field was to be added to.
        type_name: String,
        /// How many descriptions of it this writer could extend.
        found: usize,
    },
    /// [`describe_properties`] found no one description of the namespace it could add a property
    /// to: none, more than one, or one it cannot extend (self-closing, or stating
    /// `pdfaSchema:property` more than once or not as a sequence). `found` counts every
    /// description of the namespace, so a caller tells "none" from "not one it can extend".
    #[error(
        "the packet states {found} descriptions of the schema {namespace} this writer can add a \
         property to, and it needs exactly one"
    )]
    NoPlaceForAProperty {
        /// The `pdfaSchema:namespaceURI` the property was to be added to.
        namespace: String,
        /// How many descriptions of it the packet states.
        found: usize,
    },
    /// The packet does not state the extension schema container in a form
    /// [`describe_into_container`] can extend.
    ///
    /// Exactly one `pdfaExtension:schemas` property whose value is one `rdf:Bag` with a close tag
    /// of its own is what that writer needs: two leave no answer to which of them a schema belongs
    /// in, and an empty or attribute-form one has no bag to add an item to.
    #[error(
        "the packet states {found} extension schema containers in a form this writer can add a \
         schema to, and it needs exactly one"
    )]
    NoPlaceForASchema {
        /// How many containers this writer could extend.
        found: usize,
    },
    /// A value to be written holds a character XML 1.0's `Char` production excludes.
    ///
    /// The production (XML 1.0 section 2.2) admits no C0 control but tab, line feed and carriage
    /// return, and neither U+FFFE nor U+FFFF — not even as a character reference — so a packet
    /// holding one is not well-formed, and no escaping can make it so. The writer refuses rather
    /// than write it: every caller passes through here, and a packet that does not parse is one
    /// no later edit and no reader can use (ISO 19005-4 section 6.7.2.1 asks a well-formed one).
    #[error(
        "the value of {property} holds U+{code:04X}, a character XML 1.0 admits nowhere in a \
         document",
        code = u32::from(*character)
    )]
    NotXmlText {
        /// The property, as prefix and local name, whose value holds it.
        property: String,
        /// The first such character in the value.
        character: char,
    },
    /// The packet nests deeper than `MAX_DEPTH`.
    #[error("the packet nests deeper than this writer follows")]
    TooDeep,
    /// The packet is larger than `MAX_BYTES`.
    #[error("the packet is {bytes} bytes, past this writer's bound")]
    TooLarge {
        /// What the packet holds.
        bytes: usize,
    },
}

/// A fresh packet stating exactly `schema`'s properties and nothing else.
///
/// The wrapper is the one ISO 32000-2 §14.3.2's own EXAMPLE prints — the `<?xpacket>` header with
/// its identifier, `x:xmpmeta`, and one `rdf:RDF` — so nothing here is a convention read off
/// another producer's file. What goes inside is one `rdf:Description` whose subject is the empty
/// string, which is that example's spelling of "this document".
///
/// For a document that *has* a packet, [`restate`] is the function: this one would throw the
/// producer's metadata away.
#[must_use]
pub fn packet(schema: &Schema<'_>) -> Vec<u8> {
    let mut out = String::new();
    out.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    out.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    out.push_str("<rdf:RDF xmlns:rdf=\"");
    escaped(RDF, &mut out);
    out.push_str("\">\n");
    description(schema, &mut out);
    out.push_str("</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    out.into_bytes()
}

/// A fresh packet stating no property at all.
///
/// The wrapper [`packet`] writes, with one `rdf:Description` whose subject is the empty string
/// and which declares nothing but RDF itself. What it is for is the metadata stream whose packet
/// a reader cannot use and whose properties therefore cannot be carried across: an object's own
/// packet rather than the document's, where composing properties for it would mean stating
/// metadata nobody wrote. The stream stays in the file, so every reference to it still resolves,
/// and what it says is nothing rather than something invented.
#[must_use]
pub fn empty_packet() -> Vec<u8> {
    let mut out = String::new();
    out.push_str("<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n");
    out.push_str("<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n");
    out.push_str("<rdf:RDF xmlns:rdf=\"");
    escaped(RDF, &mut out);
    out.push_str("\">\n<rdf:Description rdf:about=\"\"></rdf:Description>\n");
    out.push_str("</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>");
    out.into_bytes()
}

/// `bytes` with every property in `namespaces` removed and `schema`'s stated in their place.
///
/// **Every other byte of the packet crosses unchanged**, which is the whole point of doing this
/// by span surgery rather than by parsing to a value and printing it again. This module's reader
/// keeps neither an `rdf:about` subject nor a qualifier other than `xml:lang`
/// (ISO 16684-1 section 7.7), so a writer built on the reading would silently drop what the
/// reading drops. A producer's packet is metadata somebody wrote deliberately; the only thing a
/// conversion has any business changing in it is the schema it was asked to change.
///
/// `namespaces` is a list rather than one URI because a schema can be printed with more than one
/// spelling of its own namespace, and a property left behind under the other spelling would be a
/// second claim beside the one just written.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched: a caller that cannot
/// write is expected to say so rather than to write something else. A value XML cannot carry is
/// [`WriteError::NotXmlText`] ([`xml_admits`]).
pub fn restate(
    bytes: &[u8],
    namespaces: &[&str],
    schema: &Schema<'_>,
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    for (local, value) in schema.properties {
        writable(schema.prefix, local, value)?;
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(text, Cut::Namespaces(namespaces))?;
    let Some(at) = edit.inside_rdf else {
        return Err(WriteError::NoPlaceForADescription {
            found: edit.rdf_elements,
        });
    };

    // The cuts, then the one insertion, taken in the order they occur in the packet — so that a
    // property stated *after* the `rdf:RDF` this writes into is still removed.
    let mut out = String::with_capacity(text.len());
    let mut cut = 0usize;
    let mut written = false;
    let copy = |out: &mut String, from: usize, to: usize| {
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(from..to).unwrap_or_default());
    };
    for (from, to) in edit.deletions {
        if from < cut {
            continue;
        }
        if !written && at <= from {
            copy(&mut out, cut, at);
            description(schema, &mut out);
            cut = at;
            written = true;
        }
        copy(&mut out, cut, from);
        cut = to;
    }
    if !written {
        copy(&mut out, cut, at);
        description(schema, &mut out);
        cut = at;
    }
    copy(&mut out, cut, text.len());
    Ok(out.into_bytes())
}

/// `bytes` with each of `properties` gone, and every other byte of the packet unchanged.
///
/// The population is *properties of the packet* rather than every element that happens to carry
/// one of these names: ISO 16684-1 section 7.4 puts a property directly inside an
/// `rdf:Description` inside the packet's `rdf:RDF`, and a field of some structured value deeper
/// down belongs to that value rather than to the document. Both of section 7.5's spellings go —
/// the property element, and the attribute of the description standing for a simple value —
/// because both state the same property.
///
/// **Removing a property is a loss, and this function does not decide that it is allowed.** It is
/// the mechanism `doc/pdf-a-conversion-limits.md` section 3.9 chooses between three routes, two of
/// which are closed; the caller is what asks whether it may be used.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. `Ok` with nothing removed
/// is not an error here: a caller that has to know whether the properties are gone reads the
/// result back, which is what the packet says rather than what this writer intended.
pub fn remove(bytes: &[u8], properties: &[Name]) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(text, Cut::Properties(properties))?;
    let mut out = String::with_capacity(text.len());
    let mut cut = 0usize;
    for (from, to) in edit.deletions {
        // A deletion inside one already taken is covered by it; `Opened::removing` keeps nested
        // elements from recording one, and this is the same rule for two properties that overlap
        // in no other way than by the packet being malformed.
        if from < cut {
            continue;
        }
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(cut..from).unwrap_or_default());
        cut = to;
    }
    out.push_str(text.get(cut..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with the items at `positions` gone from the array one property of the packet holds,
/// and every other byte of the packet unchanged.
///
/// The property is found as [`remove`] finds one, directly inside an `rdf:Description` inside the
/// packet's `rdf:RDF`; its value is the `rdf:Bag`, `rdf:Seq` or `rdf:Alt` directly inside it, which
/// is ISO 16684-1 section 7.7's array form, and an item is one `rdf:li` of that array, counted
/// from zero in the order the packet writes them. The rest of the array, and the property itself,
/// stay — an array left with no items is an empty array, which is a value and not an absence.
///
/// **Removing an item is a loss, and this function does not decide that it is allowed**, for
/// [`remove`]'s reason.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A position past the last
/// item removes nothing, and a property stated as an attribute has no items to remove: as with
/// [`remove`], the caller reads the result back.
pub fn remove_items(
    bytes: &[u8],
    property: &Name,
    positions: &[usize],
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(
        text,
        Cut::Items {
            property,
            positions,
        },
    )?;
    let mut out = String::with_capacity(text.len());
    let mut cut = 0usize;
    for (from, to) in edit.deletions {
        if from < cut {
            continue;
        }
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(cut..from).unwrap_or_default());
        cut = to;
    }
    out.push_str(text.get(cut..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with the value of `property` written as an ordered array where the packet states it as
/// an unordered array of one item, and every other byte of the packet unchanged.
///
/// ISO 16684-1 section 7.7 spells an array `rdf:Bag` where its items are unordered and `rdf:Seq`
/// where they are ordered, and the items of an array of one have one order and no other — so the
/// two spellings state the same value, and renaming the array's element in its start and its
/// close tag restates it without adding or taking anything. An array of two or more items is not
/// touched: ordering its items would state something its producer did not (ADR 4610). The
/// property is found as [`remove_items`] finds one.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A property that is absent,
/// stated as an attribute, or holds anything but a one-item `rdf:Bag` with a close tag of its own
/// comes back unchanged; the caller reads the result back.
pub fn one_item_bag_as_seq(bytes: &[u8], property: &Name) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(
        text,
        Cut::Items {
            property,
            positions: &[],
        },
    )?;
    Ok(renamed(
        text,
        &edit.arrays,
        |array| array.local == "Bag" && array.items == 1,
        "Seq",
    ))
}

/// `bytes` with the value of `property` written as an unordered array where the packet states it
/// as an ordered one, and every other byte of the packet unchanged.
///
/// [`one_item_bag_as_seq`]'s rename the other way, for a property whose value type a clause fixes
/// as a bag: ISO 19005-2 section 6.6.2.3.2 gives `pdfaExtension:schemas` the type `Bag Schema`,
/// so an `rdf:Seq` there states the same items under the one claim the type does not admit, that
/// their order means something. The items, their order in the packet and their content stay; the
/// array's element is renamed in its start and its close tag. An `rdf:Alt` is not touched: it
/// states its items are alternatives to one another, which is a claim about what they mean rather
/// than about their order, and dropping it is not a rename. The property is found as
/// [`remove_items`] finds one.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A property that is absent,
/// stated as an attribute, or holds anything but an `rdf:Seq` with a close tag of its own comes
/// back unchanged; the caller reads the result back.
pub fn seq_as_bag(bytes: &[u8], property: &Name) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(
        text,
        Cut::Items {
            property,
            positions: &[],
        },
    )?;
    Ok(renamed(
        text,
        &edit.arrays,
        |array| array.local == "Seq",
        "Bag",
    ))
}

/// `text` with the local name of each array `chosen` picks spelled `to`, in its start and its
/// close tag; `to` has the three letters every array's local name has (`Bag`, `Seq`, `Alt`).
fn renamed(
    text: &str,
    arrays: &[ArraySpan],
    chosen: impl Fn(&ArraySpan) -> bool,
    to: &str,
) -> Vec<u8> {
    let renames = arrays
        .iter()
        .filter(|array| chosen(array))
        .flat_map(|array| [array.at.0, array.at.1])
        .collect();
    renamed_at(text, renames, to)
}

/// `text` with the array's local name at each of `renames` spelled `to`, on [`renamed`]'s terms.
fn renamed_at(text: &str, mut renames: Vec<usize>, to: &str) -> Vec<u8> {
    renames.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0usize;
    for at in renames {
        // not a repair: a slice bound of a position this program found in the text, not a value
        // the file states.
        out.push_str(text.get(copied..at).unwrap_or_default());
        out.push_str(to);
        copied = at.saturating_add(to.len());
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    out.into_bytes()
}

/// `bytes` with the simple value of `property` replaced by what `restate` returns for it, wherever
/// it returns something, and every other byte of the packet unchanged.
///
/// The property is found as [`remove_items`] finds one, directly inside an `rdf:Description`, or
/// as an attribute of one (ISO 16684-1 section 7.5's two spellings of a simple value). `restate`
/// is given the value as the packet writes it, and a value holding a reference or markup is not
/// offered at all: its written form is not the value, and a restatement written over it would
/// have to be escaped back by rules this writer does not apply. A restatement holding a character
/// that would need escaping is not written either. What a restatement may change is the caller's
/// to decide; this writer decides only where the value is (ADR 4717).
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A property that is absent,
/// or holds an array or a structure, comes back unchanged; the caller reads the result back.
pub fn restate_simple_value(
    bytes: &[u8],
    property: &Name,
    restate: impl Fn(&str) -> Option<String>,
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(
        text,
        Cut::Items {
            property,
            positions: &[],
        },
    )?;
    Ok(restated_spans(text, edit.values, restate).into_bytes())
}

/// `bytes` with every simple item of the array `property` holds replaced by what `restate` returns
/// for it, wherever it returns something, and every other byte of the packet unchanged.
///
/// The property and its array are found as [`remove_items`] finds them: the `rdf:Bag`, `rdf:Seq`
/// or `rdf:Alt` directly inside the property element is ISO 16684-1 section 7.7's array form, and
/// each `rdf:li` of it is an item. An item's text is offered on [`restate_simple_value`]'s terms
/// and for its reasons: a text holding a reference or markup is not offered, and a restatement
/// holding a character that would need escaping is not written. What a restatement may change is
/// the caller's to decide; this writer decides only where the items are (ADR 6374).
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A property that is absent,
/// or that holds no array, comes back unchanged; the caller reads the result back.
pub fn restate_array_items(
    bytes: &[u8],
    property: &Name,
    restate: impl Fn(&str) -> Option<String>,
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(
        text,
        Cut::Items {
            property,
            positions: &[],
        },
    )?;
    Ok(restated_spans(text, edit.item_values, restate).into_bytes())
}

/// `text` with the text of each span replaced by what `restate` returns for it, wherever it returns
/// something: the one way [`restate_simple_value`] and [`restate_array_items`] write a value back.
fn restated_spans(
    text: &str,
    mut spans: Vec<(usize, usize)>,
    restate: impl Fn(&str) -> Option<String>,
) -> String {
    spans.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0usize;
    for (from, to) in spans {
        // not a repair: slice bounds of a span this program's tokenizer found in the text, not a
        // value the file states.
        let written = text.get(from..to).unwrap_or_default();
        if from < copied || written.contains(['&', '<', '>']) {
            continue;
        }
        let Some(restated) =
            restate(written).filter(|restated| !restated.contains(['&', '<', '>', '"', '\'']))
        else {
            continue;
        };
        // not a repair: a slice bound of a position this program found in the text, not a value
        // the file states.
        out.push_str(text.get(copied..from).unwrap_or_default());
        out.push_str(&restated);
        copied = to;
    }
    // not a repair: the same, from the last position found to the packet's end.
    out.push_str(text.get(copied..).unwrap_or_default());
    out
}

/// `bytes` with every simple value of the field `name` replaced by what `restate` returns for it,
/// wherever in the packet the field stands, and every other byte of the packet unchanged.
///
/// [`restate_simple_value`] reaches a property of the packet's own descriptions, and a field of a
/// structure stands deeper: inside an array's item, written either as an element whose text is
/// the value or as an attribute of the element standing for the structure (ISO 16684-1 section
/// 7.6's spellings of a structure's fields, the counterpart of section 7.5's for a property).
/// This finds both wherever a name with that namespace and local name stands, because an XMP name
/// is its namespace URI and its local name wherever it is written (section 6.2) — so a caller
/// asking for a field its own namespace defines reaches exactly that field, at any depth.
///
/// The value is offered as the packet writes it, on [`restate_simple_value`]'s terms and for its
/// reasons: a value holding a reference or markup is not offered, an element holding elements is
/// a structure or an array rather than a simple value and is not offered either, and a
/// restatement holding a character that would need escaping is not written (ADR 4813).
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched: a packet past this
/// module's size bound, one that is not UTF-8, one whose XML the tokenizer refuses or that nests
/// past this module's depth bound, or one leaving an element open.
pub fn restate_field_values(
    bytes: &[u8],
    name: &Name,
    restate: impl Fn(&str) -> Option<String>,
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let mut values = FieldValues::run(text, name)?.found;
    values.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0usize;
    for (from, to) in values {
        // not a repair: slice bounds of a span this program's tokenizer found in the text, not a
        // value the file states.
        let written = text.get(from..to).unwrap_or_default();
        if from < copied || written.contains(['&', '<', '>']) {
            continue;
        }
        let Some(restated) =
            restate(written).filter(|restated| !restated.contains(['&', '<', '>', '"', '\'']))
        else {
            continue;
        };
        // not a repair: a slice bound of a position this program found in the text.
        out.push_str(text.get(copied..from).unwrap_or_default());
        out.push_str(&restated);
        copied = to;
    }
    // not a repair: the same, from the last position found to the packet's end.
    out.push_str(text.get(copied..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with the value of the field `name` written as an ordered array wherever the packet
/// states it as an unordered one, at any depth, and every other byte of the packet unchanged.
///
/// [`seq_as_bag`]'s rename the other way and one structure deeper, for a field whose value type a
/// clause fixes as an ordered array: ISO 19005-2 section 6.6.2.3.3's Tables 3 and 5 type
/// `pdfaSchema:property`, `pdfaSchema:valueType` and `pdfaType:field` so. The items stay as and
/// where they are written, and the order they then state is the order the packet already had them
/// in. The field is found as [`restate_field_values`] finds one, and only an `rdf:Bag` directly
/// inside it is renamed: an array of an item's own field is another value (ADR 9654).
///
/// # Errors
///
/// [`restate_field_values`]'s, every one of which leaves the packet untouched. A field that is
/// absent, or holds anything but an `rdf:Bag`, comes back unchanged; the caller reads the result
/// back.
pub fn field_bag_as_seq(bytes: &[u8], name: &Name) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    Ok(renamed_at(text, FieldValues::run(text, name)?.bags, "Seq"))
}

/// One element [`FieldValues`] holds open.
struct OpenElement {
    /// How many bindings its own attributes pushed, taken off again when it closes.
    bindings: usize,
    /// Whether the element is the field asked for.
    is_field: bool,
    /// Whether an element has opened inside it, which makes it no simple value.
    holds_elements: bool,
    /// Whether the element is an `rdf:Bag` directly inside the field.
    is_its_bag: bool,
    /// The text spans it holds directly.
    texts: Vec<(usize, usize)>,
}

/// The walk [`restate_field_values`] and [`field_bag_as_seq`] make: where each simple value of one
/// field stands, and each unordered array it holds.
struct FieldValues<'a> {
    /// The field asked for.
    name: &'a Name,
    /// Prefix-to-URI bindings, innermost last, as [`Reader`] keeps them and for its reason.
    bindings: Vec<(String, String)>,
    /// The elements open, innermost last.
    stack: Vec<OpenElement>,
    /// The value spans found, attribute values and element texts alike.
    found: Vec<(usize, usize)>,
    /// Where the local name of each `rdf:Bag` the field holds is written, in a start and in a
    /// close tag alike.
    bags: Vec<usize>,
}

impl<'a> FieldValues<'a> {
    /// Walks the packet once.
    fn run(text: &str, name: &'a Name) -> Result<Self, WriteError> {
        let mut walk = Self {
            name,
            bindings: Vec::new(),
            stack: Vec::new(),
            found: Vec::new(),
            bags: Vec::new(),
        };
        // An element's own prefix may be bound by an attribute of that same element, so nothing
        // is resolved until its attributes have all arrived — [`Reader::run`]'s shape.
        let mut pending: Option<(String, String, usize)> = None;
        let mut attributes: Vec<(String, String, String, usize, usize)> = Vec::new();
        for token in xmlparser::Tokenizer::from(text) {
            let token = token.map_err(|error| WriteError::Malformed {
                detail: error.to_string(),
            })?;
            match token {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    if let Some(parent) = walk.stack.last_mut() {
                        parent.holds_elements = true;
                    }
                    pending = Some((prefix.to_string(), local.to_string(), local.start()));
                    attributes.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => attributes.push((
                    prefix.to_string(),
                    local.to_string(),
                    value.to_string(),
                    value.start(),
                    value.end(),
                )),
                xmlparser::Token::Text { text } => {
                    if let Some(open) = walk.stack.last_mut()
                        && open.is_field
                    {
                        open.texts.push((text.start(), text.end()));
                    }
                }
                xmlparser::Token::ElementEnd { end, .. } => match end {
                    xmlparser::ElementEnd::Open => {
                        let Some(open) = pending.take() else { continue };
                        walk.open(&open, &attributes)?;
                    }
                    xmlparser::ElementEnd::Empty => {
                        let Some(open) = pending.take() else { continue };
                        walk.open(&open, &attributes)?;
                        walk.close(None);
                    }
                    xmlparser::ElementEnd::Close(_, local) => walk.close(Some(local.start())),
                },
                _ => {}
            }
        }
        if !walk.stack.is_empty() {
            return Err(WriteError::Malformed {
                detail: "an element is never closed".to_owned(),
            });
        }
        Ok(walk)
    }

    /// Opens an element: installs its bindings, records each attribute stating the field, and
    /// notes whether the element itself is the field.
    fn open(
        &mut self,
        (prefix, local, at): &(String, String, usize),
        attributes: &[(String, String, String, usize, usize)],
    ) -> Result<(), WriteError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(WriteError::TooDeep);
        }
        let mut bindings = 0usize;
        for (prefix, local, value, ..) in attributes {
            match (prefix.as_str(), local.as_str()) {
                ("", "xmlns") => self.bindings.push((String::new(), value.clone())),
                ("xmlns", _) => self.bindings.push((local.clone(), value.clone())),
                _ => continue,
            }
            bindings = bindings.saturating_add(1);
        }
        for (prefix, local, _, from, to) in attributes {
            // An unprefixed attribute is in no namespace, so it is no field of one.
            if prefix.is_empty() || prefix == "xmlns" {
                continue;
            }
            if *local == self.name.local && self.namespace(prefix) == self.name.namespace {
                self.found.push((*from, *to));
            }
        }
        let is_field = *local == self.name.local && self.namespace(prefix) == self.name.namespace;
        let is_its_bag = local == "Bag"
            && self.namespace(prefix) == RDF
            && self.stack.last().is_some_and(|parent| parent.is_field);
        if is_its_bag {
            self.bags.push(*at);
        }
        self.stack.push(OpenElement {
            bindings,
            is_field,
            holds_elements: false,
            is_its_bag,
            texts: Vec::new(),
        });
        Ok(())
    }

    /// Closes the innermost element, keeping its text as a value where it was the field and held
    /// no element, and where its close tag names it where it was an array of the field.
    fn close(&mut self, named_at: Option<usize>) {
        let Some(closed) = self.stack.pop() else {
            return;
        };
        if closed.is_its_bag {
            self.bags.extend(named_at);
        }
        if closed.is_field && !closed.holds_elements {
            self.found.extend(closed.texts);
        }
        let kept = self.bindings.len().saturating_sub(closed.bindings);
        self.bindings.truncate(kept);
    }

    /// Resolves a prefix against the bindings in scope, innermost first.
    fn namespace(&self, prefix: &str) -> &str {
        if prefix == "xml" {
            return XML;
        }
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map_or("", |(_, uri)| uri.as_str())
    }
}

/// One namespace, and the prefix a standard requires a packet to spell it with.
///
/// A prefix is usually not a name — this module's own opening says so — and this type is for the
/// exception: where a standard names the prefix a namespace is to be written with, the spelling
/// becomes load-bearing and a packet can be wrong about it while meaning exactly the right thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequiredPrefix<'a> {
    /// The namespace URI, which is what an XMP name is actually made of.
    pub namespace: &'a str,
    /// The prefix the standard requires that namespace to be spelled with.
    pub prefix: &'a str,
}

/// `bytes` with every name in one of `required`'s namespaces respelled with the prefix it names.
///
/// **Only the prefix tokens move.** Each name keeps the namespace URI its prefix was bound to and
/// keeps its local name, so the packet means afterwards exactly what it meant before: what changes
/// is the spelling, which is the whole of what a standard requiring a prefix is about. The
/// declaration that bound the old prefix is respelled in place, so the packet gains no attribute
/// and loses none.
///
/// Every other byte of the packet is the producer's, [`remove`]'s rule and for its reason.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched.
/// [`WriteError::PrefixMeansSomethingElse`] is this writer's own: a required prefix already bound
/// to another namespace cannot be taken over, because doing so would change what names spelled
/// with it mean. A name in a required namespace carrying no prefix at all — a default namespace
/// declaration — is the same refusal, since there is no prefix token to move.
pub fn respell(bytes: &[u8], required: &[RequiredPrefix<'_>]) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let mut speller = Speller::run(text, required)?;
    speller.edits.sort_unstable_by_key(|(from, ..)| *from);
    let mut out = String::with_capacity(text.len());
    let mut cut = 0usize;
    for (from, to, prefix) in speller.edits {
        if from < cut {
            continue;
        }
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(cut..from).unwrap_or_default());
        out.push_str(prefix);
        cut = to;
    }
    out.push_str(text.get(cut..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with the character data [`Xmp::stray_character_data`] names taken out, and every other
/// byte of the packet unchanged.
///
/// ISO 16684-1 section 7.2 confines character data that is not white space to the element content
/// of a leaf standing for a simple value, so a run anywhere else expresses no XMP value: the
/// properties [`Xmp::parse`] reads from the result are the ones it read before. Every text and
/// `CDATA` token of each element the reader names is cut whole, white space included, because the
/// token is the span the tokenizer gives and the white space between elements carries nothing
/// either. The elements this reader passes over — above the packet's `rdf:RDF`, or not
/// interpreted — keep theirs, exactly as the reading under-reports them.
///
/// **What the cut costs is the caller's to say.** The bytes are the producer's even where they
/// mean nothing, so a caller reporting what it changed has this function's input to read them
/// from.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched: a packet that is not
/// UTF-8 (a byte-order mark aside), or whose XML the reader refuses.
pub fn remove_stray_character_data(bytes: &[u8]) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let whole = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    // The reader is handed the text after a byte-order mark, as `decode` hands it, so the spans
    // it records are offsets into that text and the mark is carried across in front of them.
    let (mark, text) = whole
        .strip_prefix('\u{feff}')
        .map_or(("", whole), |rest| ("\u{feff}", rest));
    let mut reader = Reader::new(false);
    reader.keep_spans = true;
    let read = reader.run(text).map_err(|error| WriteError::Malformed {
        detail: error.to_string(),
    })?;
    let mut spans = read.stray_spans;
    spans.sort_unstable();
    let mut out = String::with_capacity(whole.len());
    out.push_str(mark);
    let mut cut = 0usize;
    for (from, to) in spans {
        if from < cut {
            continue;
        }
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(cut..from).unwrap_or_default());
        cut = to;
    }
    out.push_str(text.get(cut..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// One element while [`respell`] walks the packet, and what it bound.
#[derive(Debug)]
struct Spelling {
    /// The prefix and local name as the packet spelled them, to check a close tag against.
    tag: (String, String),
    /// How many namespace bindings this element declared, popped when it closes.
    bindings: usize,
}

/// The prefix tokens one pass over a packet found, and where each goes.
struct Speller<'a> {
    /// What a name in each namespace is to be spelled with.
    required: &'a [RequiredPrefix<'a>],
    /// Prefix-to-URI bindings, innermost last, as [`Editor`] keeps them and for its reason.
    bindings: Vec<(String, String)>,
    stack: Vec<Spelling>,
    /// The prefix tokens to replace: the span of the old one, and the new one.
    edits: Vec<(usize, usize, &'a str)>,
}

impl<'a> Speller<'a> {
    /// Walks the packet, recording every prefix token that is spelled wrongly.
    fn run(text: &'a str, required: &'a [RequiredPrefix<'a>]) -> Result<Self, WriteError> {
        let mut speller = Self {
            required,
            bindings: Vec::new(),
            stack: Vec::new(),
            edits: Vec::new(),
        };
        // An element's own prefix may be bound by an attribute of that same element, so nothing
        // is resolved until the element's attributes have all arrived — [`Editor::run`] takes the
        // same shape for the same reason.
        let mut pending: Option<(xmlparser::StrSpan<'a>, xmlparser::StrSpan<'a>)> = None;
        let mut attributes: Vec<Attribute<'a>> = Vec::new();
        for token in xmlparser::Tokenizer::from(text) {
            let token = token.map_err(|error| WriteError::Malformed {
                detail: error.to_string(),
            })?;
            match token {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    pending = Some((prefix, local));
                    attributes.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => attributes.push(Attribute {
                    prefix,
                    local,
                    value,
                }),
                xmlparser::Token::ElementEnd { end, span } => match end {
                    xmlparser::ElementEnd::Open => {
                        let Some(open) = pending.take() else { continue };
                        speller.open(open, &attributes)?;
                    }
                    xmlparser::ElementEnd::Empty => {
                        let Some(open) = pending.take() else { continue };
                        speller.open(open, &attributes)?;
                        speller.close(&(open.0.to_string(), open.1.to_string()), None)?;
                    }
                    xmlparser::ElementEnd::Close(prefix, local) => {
                        speller.spell(prefix)?;
                        speller.close(&(prefix.to_string(), local.to_string()), Some(span))?;
                    }
                },
                _ => {}
            }
        }
        if let Some(open) = speller.stack.last() {
            return Err(WriteError::Malformed {
                detail: format!("<{}> is never closed", spelled(&open.tag)),
            });
        }
        Ok(speller)
    }

    /// Resolves a prefix against the bindings in scope, innermost first.
    fn namespace(&self, prefix: &str) -> &str {
        if prefix == "xml" {
            return XML;
        }
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map_or("", |(_, uri)| uri.as_str())
    }

    /// What a namespace is required to be spelled with, where a caller named it.
    fn wanted(&self, namespace: &str) -> Option<&'a str> {
        self.required
            .iter()
            .find(|it| it.namespace == namespace)
            .map(|it| it.prefix)
    }

    /// Records the prefix of one name, where the namespace it resolves to wants another.
    fn spell(&mut self, prefix: xmlparser::StrSpan<'a>) -> Result<(), WriteError> {
        let namespace = self.namespace(prefix.as_str()).to_owned();
        let Some(wanted) = self.wanted(&namespace) else {
            return Ok(());
        };
        if prefix.as_str() == wanted {
            return Ok(());
        }
        // A name in a required namespace and spelled with no prefix at all is inside a default
        // namespace declaration, and there is no token to move: respelling it would mean writing
        // a prefix onto a name the producer wrote without one, which is an edit of a different
        // kind from this one.
        if prefix.as_str().is_empty() {
            return Err(WriteError::PrefixMeansSomethingElse {
                prefix: wanted.to_owned(),
                namespace,
            });
        }
        self.edits.push((prefix.start(), prefix.end(), wanted));
        Ok(())
    }

    /// Opens an element: installs its bindings, then respells it and its attributes.
    fn open(
        &mut self,
        (prefix, local): (xmlparser::StrSpan<'a>, xmlparser::StrSpan<'a>),
        attributes: &[Attribute<'a>],
    ) -> Result<(), WriteError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(WriteError::TooDeep);
        }
        let mut bindings = 0usize;
        for attribute in attributes {
            let bound = match (attribute.prefix.as_str(), attribute.local.as_str()) {
                ("", "xmlns") => String::new(),
                ("xmlns", name) => name.to_owned(),
                _ => continue,
            };
            // A required prefix already meaning something else may not be taken over: names
            // spelled with it would change namespace, which is the one thing this writer exists
            // not to do.
            if let Some(it) = self
                .required
                .iter()
                .find(|it| it.prefix == bound && it.namespace != attribute.value.as_str())
            {
                return Err(WriteError::PrefixMeansSomethingElse {
                    prefix: it.prefix.to_owned(),
                    namespace: attribute.value.to_string(),
                });
            }
            self.bindings.push((bound, attribute.value.to_string()));
            bindings = bindings.saturating_add(1);
        }
        // The declarations are respelled first, so that the prefix each use is about to be given
        // is one the packet declares. One declaration per namespace is enough and no more than one
        // may be touched: an element declaring the required prefix already, or declaring the same
        // namespace twice, would end up stating one attribute twice — and every use resolves to
        // the required prefix through whichever declaration carries it.
        let mut taken: Vec<&str> = Vec::new();
        for attribute in attributes {
            let ("xmlns", name) = (attribute.prefix.as_str(), attribute.local.as_str()) else {
                continue;
            };
            let Some(wanted) = self.wanted(attribute.value.as_str()) else {
                continue;
            };
            if name == wanted
                || taken.contains(&wanted)
                || attributes
                    .iter()
                    .any(|other| other.prefix.as_str() == "xmlns" && other.local.as_str() == wanted)
            {
                taken.push(wanted);
                continue;
            }
            taken.push(wanted);
            self.edits
                .push((attribute.local.start(), attribute.local.end(), wanted));
        }
        self.spell(prefix)?;
        for attribute in attributes {
            if attribute.prefix.as_str().is_empty() || attribute.prefix.as_str() == "xmlns" {
                continue;
            }
            self.spell(attribute.prefix)?;
        }
        self.stack.push(Spelling {
            tag: (prefix.to_string(), local.to_string()),
            bindings,
        });
        Ok(())
    }

    /// Closes an element, popping what it bound.
    ///
    /// `at` is the close tag's span, and `None` for a self-closing element — whose tag this
    /// writer wrote itself and therefore does not check against what the packet holds.
    fn close(
        &mut self,
        tag: &(String, String),
        at: Option<xmlparser::StrSpan<'a>>,
    ) -> Result<(), WriteError> {
        let Some(open) = self.stack.pop() else {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes nothing", spelled(tag)),
            });
        };
        if at.is_some() && open.tag != *tag {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes <{}>", spelled(tag), spelled(&open.tag)),
            });
        }
        for _ in 0..open.bindings {
            self.bindings.pop();
        }
        Ok(())
    }
}

/// One attribute of an element being opened, with the spans its name occupies.
#[derive(Debug, Clone, Copy)]
struct Attribute<'a> {
    /// The prefix token, empty where the attribute carries none.
    prefix: xmlparser::StrSpan<'a>,
    /// The local name token.
    local: xmlparser::StrSpan<'a>,
    /// The attribute's value.
    value: xmlparser::StrSpan<'a>,
}

/// One action recorded in `xmpMM:History`.
///
/// The three fields ISO 19005-2 section 6.6.6 names of a recorded action. ISO 19005-4 section
/// 6.7.5 requires two of them and demotes `parameters` to a recommendation, so an event stating
/// all three satisfies both parts and neither part's reader has to know which wrote it.
///
/// The strings are the caller's: this module writes what it is given, escaped, and decides
/// nothing about what an action is called or when it happened. [`instant`] is what turns a
/// [`std::time::SystemTime`] into the `when` field's form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event<'a> {
    /// What was done, in one word — the `stEvt:action` field.
    pub action: &'a str,
    /// What it was done with or to — the `stEvt:parameters` field.
    pub parameters: &'a str,
    /// When, as [`instant`] writes it — the `stEvt:when` field.
    pub when: &'a str,
}

/// `bytes` with one more event appended to the packet's `xmpMM:History`.
///
/// **Appended, never replaced.** A history the producer wrote is a record of what happened to
/// the file before this program saw it, and an entry added to the end is the only edit that
/// leaves that record intact. Where the packet states no history at all, one is created holding
/// this single event; where it states one this writer cannot find the end of, nothing is written
/// and the caller is told — [`WriteError::NoPlaceForAnEvent`].
///
/// Every other byte of the packet crosses unchanged, for [`restate`]'s reason and by the same
/// means: the spans are found by one pass of the tokenizer and the text is copied around them.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched; a field XML cannot carry
/// is [`WriteError::NotXmlText`] ([`xml_admits`]).
pub fn record(bytes: &[u8], event: &Event<'_>) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    for (local, value) in [
        ("action", event.action),
        ("parameters", event.parameters),
        ("when", event.when),
    ] {
        writable("stEvt", local, value)?;
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(text, Cut::Namespaces(&[]))?;
    // A history whose sequence this writer found: the event goes at the end of that sequence,
    // after every entry already in it.
    let (at, whole) = match (edit.history_seq_end, edit.history_elements) {
        (Some(at), 1) => (at, false),
        (_, 0) => (
            edit.inside_rdf.ok_or(WriteError::NoPlaceForADescription {
                found: edit.rdf_elements,
            })?,
            true,
        ),
        (_, found) => return Err(WriteError::NoPlaceForAnEvent { found }),
    };
    let mut out = String::with_capacity(text.len().saturating_add(512));
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(..at).unwrap_or_default());
    if whole {
        history(event, &mut out);
    } else {
        item(event, &mut out);
    }
    // not a repair: the same position, as above.
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// One extension schema, as ISO 19005-2 section 6.6.2.3.3's Schema value type states one.
///
/// The strings are the caller's throughout: this module writes what it is given, escaped, and
/// decides nothing about what a schema is called or what a property means. Which of these fields
/// a document states and which a converter chose is the caller's to know and to report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaDescription<'a> {
    /// `pdfaSchema:schema` — the schema's human-readable name.
    pub name: &'a str,
    /// `pdfaSchema:namespaceURI`.
    pub namespace: &'a str,
    /// `pdfaSchema:prefix`.
    pub prefix: &'a str,
    /// `pdfaSchema:property` — the properties it defines, in the order they are to be written.
    pub properties: &'a [PropertyDescription<'a>],
    /// `pdfaSchema:valueType` — the custom value types its properties name, written only where
    /// there is one: Table 2 makes the field optional.
    pub value_types: &'a [ValueTypeDescription<'a>],
}

/// One custom value type of an extension schema, as ISO 19005-2 section 6.6.2.3.3's Table 5 states
/// one: the strings are the caller's, for [`SchemaDescription`]'s reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTypeDescription<'a> {
    /// `pdfaType:type` — the name a property's or a field's value type selects it by.
    pub name: &'a str,
    /// `pdfaType:namespaceURI` — the namespace its fields are named in.
    pub namespace: &'a str,
    /// `pdfaType:prefix`.
    pub prefix: &'a str,
    /// `pdfaType:description` — what the type is, in one sentence for a person.
    pub description: &'a str,
    /// `pdfaType:field` — its fields, each written as Table 6 states one; a field's `type_name`
    /// and `type_namespace` are this type's and are not written again.
    pub fields: &'a [FieldDescription<'a>],
}

/// One property of an extension schema, as Table 4's Property value type states one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyDescription<'a> {
    /// `pdfaProperty:name` — the property's local name.
    pub name: &'a str,
    /// `pdfaProperty:valueType` — the XMP value type it carries.
    pub value_type: &'a str,
    /// `pdfaProperty:category` — `internal` or `external`.
    pub category: &'a str,
    /// `pdfaProperty:description` — what it means, in one sentence for a person.
    pub description: &'a str,
}

/// `bytes` with one `pdfaExtension:schemas` property describing `schemas`.
///
/// **Written as a description of its own, never merged into one the producer wrote.** A packet
/// already stating `pdfaExtension:schemas` would then state it twice, which ISO 16684-1 clause 6
/// forbids — a property name is unique within its packet — so a caller holding such a packet
/// calls [`describe_into_container`] instead, and this writer does not check for it. Every other
/// byte of the packet crosses unchanged, for [`restate`]'s reason and by the same means.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched.
pub fn describe(bytes: &[u8], schemas: &[SchemaDescription<'_>]) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(text, Cut::Namespaces(&[]))?;
    let at = edit.inside_rdf.ok_or(WriteError::NoPlaceForADescription {
        found: edit.rdf_elements,
    })?;
    let mut out = String::with_capacity(text.len().saturating_add(1024));
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(..at).unwrap_or_default());
    container(schemas, &mut out);
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with `schemas` described as items of the `pdfaExtension:schemas` container the packet
/// already states.
///
/// **Written into the producer's own container, and nowhere else**, for [`describe`]'s reason
/// turned round: a packet stating the property once has to keep stating it once (ISO 16684-1
/// clause 6), and ISO 19005-2 section 6.6.2.3.3's Table 1 makes its value a bag of schemas, so a
/// schema is described by one more item of that bag. Each item declares the bindings it uses,
/// for [`describe_fields`]' reason, so that the producer's choice of prefixes elsewhere in the
/// packet changes nothing it means; every other byte of the packet crosses unchanged (ADR 3339).
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched;
/// [`WriteError::NoPlaceForASchema`] where the packet does not state exactly one container this
/// writer can extend.
pub fn describe_into_container(
    bytes: &[u8],
    schemas: &[SchemaDescription<'_>],
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let (containers, bags) = container_bags(text)?;
    let at = match (containers, bags.as_slice()) {
        (1, [at]) => *at,
        _ => {
            return Err(WriteError::NoPlaceForASchema {
                found: bags.len().min(containers),
            });
        }
    };
    let mut out = String::with_capacity(text.len().saturating_add(1024));
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(..at).unwrap_or_default());
    for schema in schemas {
        schema_item(schema, true, &mut out);
    }
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// How many `pdfaExtension:schemas` elements `text` states, and the offset of the close tag of
/// each `rdf:Bag` directly inside one, with every prefix resolved through the bindings in scope.
fn container_bags(text: &str) -> Result<(usize, Vec<usize>), WriteError> {
    // Per open element: its namespace and local name, and how many bindings it declared.
    let mut stack: Vec<(String, String, usize)> = Vec::new();
    let mut bindings: Vec<(String, String)> = Vec::new();
    let mut pending: Option<(String, String)> = None;
    let mut attributes: Vec<(String, String, String)> = Vec::new();
    let mut containers = 0usize;
    let mut bags = Vec::new();
    for token in xmlparser::Tokenizer::from(text) {
        let token = token.map_err(|error| WriteError::Malformed {
            detail: error.to_string(),
        })?;
        match token {
            xmlparser::Token::ElementStart { prefix, local, .. } => {
                pending = Some((prefix.to_string(), local.to_string()));
                attributes.clear();
            }
            xmlparser::Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => attributes.push((prefix.to_string(), local.to_string(), value.to_string())),
            xmlparser::Token::ElementEnd { end, span } => {
                let close_at = match end {
                    xmlparser::ElementEnd::Open | xmlparser::ElementEnd::Empty => {
                        let Some((prefix, local)) = pending.take() else {
                            continue;
                        };
                        if stack.len() >= MAX_DEPTH {
                            return Err(WriteError::TooDeep);
                        }
                        let mut declared = 0usize;
                        for (prefix, local, value) in &attributes {
                            match (prefix.as_str(), local.as_str()) {
                                ("", "xmlns") => bindings.push((String::new(), value.clone())),
                                ("xmlns", _) => bindings.push((local.clone(), value.clone())),
                                _ => continue,
                            }
                            declared = declared.saturating_add(1);
                        }
                        let namespace = bindings
                            .iter()
                            .rev()
                            .find(|(bound, _)| *bound == prefix)
                            .map_or_else(String::new, |(_, uri)| uri.clone());
                        if namespace == EXTENSION && local == "schemas" {
                            containers = containers.saturating_add(1);
                        }
                        stack.push((namespace, local, declared));
                        if matches!(end, xmlparser::ElementEnd::Open) {
                            continue;
                        }
                        None
                    }
                    xmlparser::ElementEnd::Close(..) => Some(span.start()),
                };
                let Some((namespace, local, declared)) = stack.pop() else {
                    return Err(WriteError::Malformed {
                        detail: "a close tag with no element open".to_owned(),
                    });
                };
                bindings.truncate(bindings.len().saturating_sub(declared));
                let in_container = stack
                    .last()
                    .is_some_and(|(parent, name, _)| parent == EXTENSION && name == "schemas");
                if let (Some(at), true) = (close_at, in_container)
                    && namespace == RDF
                    && local == "Bag"
                {
                    bags.push(at);
                }
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(WriteError::Malformed {
            detail: "an element is never closed".to_owned(),
        });
    }
    Ok((containers, bags))
}

/// One field of a custom value type, as ISO 19005-2 section 6.6.2.3.3's Table 6 states one.
///
/// The strings are the caller's throughout, for [`SchemaDescription`]'s reason: this module
/// writes what it is given and decides nothing about what a field means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDescription<'a> {
    /// The `pdfaType:type` of the value type the field is added to.
    pub type_name: &'a str,
    /// That value type's `pdfaType:namespaceURI`, which a description of it has to state too.
    pub type_namespace: &'a str,
    /// `pdfaField:name` — the field's local name.
    pub name: &'a str,
    /// `pdfaField:valueType` — the XMP value type it carries.
    pub value_type: &'a str,
    /// `pdfaField:description` — what it means, in one sentence for a person.
    pub description: &'a str,
}

/// `bytes` with each of `fields` described in the value type it names.
///
/// **Written into the producer's own description of the type, and nowhere else.** Table 5 gives a
/// value type one `pdfaType:field`, a sequence of Table 6 structures, so a field is described by an
/// item of that sequence: appended to the end of the one the type states, or, where it states none,
/// in a `pdfaType:field` of its own just before the description's close tag. Every element written
/// declares the bindings it uses, for `supplements`' reason, and every other byte of the packet
/// crosses unchanged, for [`remove`]'s reason and by the same means — insertions only, and no other
/// edit.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched;
/// [`WriteError::NoPlaceForAField`] where a type is not described exactly once in a form this
/// writer can extend.
pub fn describe_fields(
    bytes: &[u8],
    fields: &[FieldDescription<'_>],
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let sites = DescriptionSites::run(text, &VALUE_TYPE)?;
    let mut insertions: Vec<(usize, String)> = Vec::new();
    let mut done: Vec<(&str, &str)> = Vec::new();
    for wanted in fields {
        let kind = (wanted.type_name, wanted.type_namespace);
        if done.contains(&kind) {
            continue;
        }
        done.push(kind);
        let group: Vec<&FieldDescription<'_>> = fields
            .iter()
            .filter(|other| (other.type_name, other.type_namespace) == kind)
            .collect();
        let found: Vec<&DescriptionSite> = sites
            .iter()
            .filter(|site| site.name == wanted.type_name && site.namespace == wanted.type_namespace)
            .collect();
        let place = match found.as_slice() {
            [site] => match (site.content_ends, site.lists_stated, site.list_seq_ends) {
                (Some(at), 0, _) => Some((at, true)),
                (Some(_), 1, Some(at)) => Some((at, false)),
                _ => None,
            },
            _ => None,
        };
        let Some((at, whole)) = place else {
            return Err(WriteError::NoPlaceForAField {
                type_name: wanted.type_name.to_owned(),
                found: found
                    .iter()
                    .filter(|site| site.content_ends.is_some())
                    .count(),
            });
        };
        let mut written = String::new();
        if whole {
            written.push_str("<pdfaType:field xmlns:rdf=\"");
            escaped(RDF, &mut written);
            written.push_str("\" xmlns:pdfaType=\"");
            escaped(EXTENSION_TYPE, &mut written);
            written.push_str("\"><rdf:Seq>\n");
        }
        for field_of in &group {
            field_item(field_of, &mut written);
        }
        if whole {
            written.push_str("</rdf:Seq></pdfaType:field>\n");
        }
        insertions.push((at, written));
    }
    insertions.sort_by_key(|(at, _)| *at);
    let extra: usize = insertions.iter().map(|(_, written)| written.len()).sum();
    let mut out = String::with_capacity(text.len().saturating_add(extra));
    let mut from = 0usize;
    for (at, written) in &insertions {
        // not a repair: a slice bound of a position this program found in the text, not a value the
        // file states.
        out.push_str(text.get(from..*at).unwrap_or_default());
        out.push_str(written);
        from = *at;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// `bytes` with each of `properties` described in the producer's own description of the schema
/// whose `pdfaSchema:namespaceURI` is `namespace`.
///
/// [`describe_fields`]' construction one table up: Table 2 gives a schema one `pdfaSchema:property`,
/// a sequence of Table 4 structures, so a property is described by an item appended to the end of
/// that sequence, or, where the description states none, in a `pdfaSchema:property` of its own
/// just before the description's close tag. A second description of the same namespace beside the first would describe the
/// property too, and ISO 19005-2 section 6.6.2.3 says nothing either way about how many
/// descriptions one namespace may have; one is unambiguous under every reading, so the item goes
/// into the description already there (`doc/adr/5942`). Every item declares the bindings it uses,
/// and every other byte of the packet crosses unchanged — insertions only.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched;
/// [`WriteError::NoPlaceForAProperty`] where the namespace is not described exactly once in a form
/// this writer can extend.
pub fn describe_properties(
    bytes: &[u8],
    namespace: &str,
    properties: &[PropertyDescription<'_>],
) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let sites = DescriptionSites::run(text, &SCHEMA)?;
    let found: Vec<&DescriptionSite> = sites.iter().filter(|site| site.name == namespace).collect();
    let place = match found.as_slice() {
        [site] => match (site.content_ends, site.lists_stated, site.list_seq_ends) {
            (Some(at), 0, _) => Some((at, true)),
            (Some(_), 1, Some(at)) => Some((at, false)),
            _ => None,
        },
        _ => None,
    };
    let Some((at, whole)) = place else {
        return Err(WriteError::NoPlaceForAProperty {
            namespace: namespace.to_owned(),
            found: found.len(),
        });
    };
    let mut written = String::new();
    if whole {
        written.push_str("<pdfaSchema:property xmlns:rdf=\"");
        escaped(RDF, &mut written);
        written.push_str("\" xmlns:pdfaSchema=\"");
        escaped(EXTENSION_SCHEMA, &mut written);
        written.push_str("\"><rdf:Seq>\n");
    }
    for property in properties {
        property_item(property, true, &mut written);
    }
    if whole {
        written.push_str("</rdf:Seq></pdfaSchema:property>\n");
    }
    let mut out = String::with_capacity(text.len().saturating_add(written.len()));
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(..at).unwrap_or_default());
    out.push_str(&written);
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// One Table 6 structure, as an item of a `pdfaType:field` sequence declaring its own bindings.
fn field_item(described: &FieldDescription<'_>, out: &mut String) {
    out.push_str("<rdf:li xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:pdfaField=\"");
    escaped(EXTENSION_FIELD, out);
    out.push_str("\" rdf:parseType=\"Resource\">\n");
    for (local, value) in [
        ("name", described.name),
        ("valueType", described.value_type),
        ("description", described.description),
    ] {
        field("pdfaField", local, value, out);
    }
    out.push_str("</rdf:li>\n");
}

/// Which of ISO 19005-2 section 6.6.2.3.3's descriptions [`DescriptionSites`] finds, and the
/// sequence in each that a new item is appended to.
struct Shape {
    /// The field namespace of the description's own fields.
    namespace: &'static str,
    /// The field naming the description, which a site is found by.
    name: &'static str,
    /// A second field read with it, where a caller matches that too.
    also: Option<&'static str>,
    /// The field holding the sequence of items.
    list: &'static str,
}

/// Table 5's value type: named by `pdfaType:type` and `pdfaType:namespaceURI`, its fields in
/// `pdfaType:field`.
const VALUE_TYPE: Shape = Shape {
    namespace: EXTENSION_TYPE,
    name: "type",
    also: Some("namespaceURI"),
    list: "field",
};

/// Table 2's schema: named by `pdfaSchema:namespaceURI`, its properties in `pdfaSchema:property`.
const SCHEMA: Shape = Shape {
    namespace: EXTENSION_SCHEMA,
    name: "namespaceURI",
    also: None,
    list: "property",
};

impl Shape {
    /// Files one of the description's own fields, `local` holding `value`, into `site`.
    fn read(&self, local: &str, value: &str, site: &mut DescriptionSite) {
        if local == self.name {
            value.clone_into(&mut site.name);
        } else if self.also == Some(local) {
            value.clone_into(&mut site.namespace);
        }
    }
}

/// One description a [`Shape`] names, found by its naming field.
#[derive(Debug, Default)]
struct DescriptionSite {
    /// The naming field's value: `pdfaType:type`, or `pdfaSchema:namespaceURI`.
    name: String,
    /// The second field's value, empty where the shape reads none or the description states none.
    namespace: String,
    /// The offset of the description's close tag, `None` for a self-closing one.
    content_ends: Option<usize>,
    /// How many elements of the shape's list field the description states.
    lists_stated: usize,
    /// The offset of the close tag of the `rdf:Seq` inside its one list field, where there is one.
    list_seq_ends: Option<usize>,
}

/// One open element, while [`DescriptionSites`] walks a packet.
#[derive(Debug, Default)]
struct DescriptionFrame {
    /// The prefix and local name as the packet spelled them, for [`Opened::tag`]'s reason.
    tag: (String, String),
    /// The element's namespace, resolved.
    namespace: String,
    /// How many namespace bindings it declared.
    bindings: usize,
    /// Its character data, unescaped, where it has no element inside it.
    text: String,
    /// Whether an element opened inside it.
    has_children: bool,
    /// The site this element describes, once a `pdfaType:type` inside it or on it names one.
    site: DescriptionSite,
    /// Whether this element is the shape's list field.
    is_list: bool,
    /// Whether this element is the `rdf:Seq` directly inside the list field.
    is_list_seq: bool,
}

/// Every description of one [`Shape`] a packet states.
struct DescriptionSites;

impl DescriptionSites {
    /// Walks the packet and returns each element the shape's naming field names, in packet order.
    fn run(text: &str, shape: &Shape) -> Result<Vec<DescriptionSite>, WriteError> {
        let mut bindings: Vec<(String, String)> = Vec::new();
        let mut stack: Vec<DescriptionFrame> = Vec::new();
        let mut out = Vec::new();
        let mut pending: Option<(String, String)> = None;
        let mut attributes: Vec<(String, String, String)> = Vec::new();
        for token in xmlparser::Tokenizer::from(text) {
            let token = token.map_err(|error| WriteError::Malformed {
                detail: error.to_string(),
            })?;
            match token {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    pending = Some((prefix.to_string(), local.to_string()));
                    attributes.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => attributes.push((prefix.to_string(), local.to_string(), value.to_string())),
                xmlparser::Token::Text { text } => {
                    if let Some(open) = stack.last_mut() {
                        // not a repair here: a reference kept as written is logged where the
                        // packet itself is read (`Xmp::parse_noting`), and these sites are that
                        // packet's.
                        let _kept = unescape_noting(text.as_str(), &mut open.text);
                    }
                }
                xmlparser::Token::ElementEnd { end, span } => match end {
                    xmlparser::ElementEnd::Open => {
                        let Some(tag) = pending.take() else { continue };
                        Self::open(shape, tag, &attributes, &mut bindings, &mut stack)?;
                    }
                    xmlparser::ElementEnd::Empty => {
                        let Some(tag) = pending.take() else { continue };
                        let closing = tag.clone();
                        Self::open(shape, tag, &attributes, &mut bindings, &mut stack)?;
                        Self::close(shape, &closing, None, &mut bindings, &mut stack, &mut out)?;
                    }
                    xmlparser::ElementEnd::Close(prefix, local) => {
                        let tag = (prefix.to_string(), local.to_string());
                        Self::close(
                            shape,
                            &tag,
                            Some(span.start()),
                            &mut bindings,
                            &mut stack,
                            &mut out,
                        )?;
                    }
                },
                _ => {}
            }
        }
        if let Some(open) = stack.last() {
            return Err(WriteError::Malformed {
                detail: format!("<{}> is never closed", spelled(&open.tag)),
            });
        }
        Ok(out)
    }

    /// Opens an element: installs its bindings, and reads a description named in attribute form.
    fn open(
        shape: &Shape,
        tag: (String, String),
        attributes: &[(String, String, String)],
        bindings: &mut Vec<(String, String)>,
        stack: &mut Vec<DescriptionFrame>,
    ) -> Result<(), WriteError> {
        if stack.len() >= MAX_DEPTH {
            return Err(WriteError::TooDeep);
        }
        let mut declared = 0usize;
        for (prefix, local, value) in attributes {
            match (prefix.as_str(), local.as_str()) {
                ("", "xmlns") => bindings.push((String::new(), value.clone())),
                ("xmlns", _) => bindings.push((local.clone(), value.clone())),
                _ => continue,
            }
            declared = declared.saturating_add(1);
        }
        let resolve = |prefix: &str| -> String {
            if prefix == "xml" {
                return XML.to_owned();
            }
            bindings
                .iter()
                .rev()
                .find(|(bound, _)| bound == prefix)
                .map_or_else(String::new, |(_, uri)| uri.clone())
        };
        let namespace = resolve(&tag.0);
        let mut frame = DescriptionFrame {
            namespace,
            bindings: declared,
            ..DescriptionFrame::default()
        };
        // ISO 16684-1's attribute form of a structure field: `pdfaType:type="…"` on the element
        // that is the structure.
        for (prefix, local, value) in attributes {
            if prefix.is_empty() || resolve(prefix) != shape.namespace {
                continue;
            }
            let mut read = String::new();
            // not a repair here: logged where the packet itself is read (`Xmp::parse_noting`).
            let _kept = unescape_noting(value, &mut read);
            shape.read(local, read.trim(), &mut frame.site);
        }
        if let Some(parent) = stack.last_mut() {
            parent.has_children = true;
            if frame.namespace == shape.namespace && tag.1 == shape.list {
                parent.site.lists_stated = parent.site.lists_stated.saturating_add(1);
                frame.is_list = true;
            }
            if parent.is_list && frame.namespace == RDF && tag.1 == "Seq" {
                frame.is_list_seq = true;
            }
        }
        frame.tag = tag;
        stack.push(frame);
        Ok(())
    }

    /// Closes an element, handing what it named to the element it sits in.
    fn close(
        shape: &Shape,
        tag: &(String, String),
        content_ends: Option<usize>,
        bindings: &mut Vec<(String, String)>,
        stack: &mut Vec<DescriptionFrame>,
        out: &mut Vec<DescriptionSite>,
    ) -> Result<(), WriteError> {
        let Some(mut frame) = stack.pop() else {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes nothing", spelled(tag)),
            });
        };
        if content_ends.is_some() && frame.tag != *tag {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes <{}>", spelled(tag), spelled(&frame.tag)),
            });
        }
        for _ in 0..frame.bindings {
            bindings.pop();
        }
        if let Some(parent) = stack.last_mut() {
            if frame.namespace == shape.namespace && !frame.has_children {
                shape.read(&frame.tag.1, frame.text.trim(), &mut parent.site);
            }
            if frame.is_list_seq {
                parent.site.list_seq_ends = content_ends;
            }
            if frame.is_list {
                parent.site.list_seq_ends = frame.site.list_seq_ends;
            }
        }
        if !frame.site.name.is_empty() {
            frame.site.content_ends = content_ends;
            out.push(frame.site);
        }
        Ok(())
    }
}

/// Which of ISO 16684-1's shapes one supplemented property is written in.
///
/// A property's shape is part of its definition rather than a choice a writer makes:
/// §14.3.3's Table 349 NOTE 1 names `dc:title` as `/Title`'s counterpart and NOTE 2 names
/// `dc:creator` as `/Author`'s, and §14.3.3's own EXAMPLE prints the first as an `rdf:Alt` of
/// `rdf:li` elements and the second as an `rdf:Seq` of them. Everything else Table 349's NOTEs
/// name is a simple value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// ISO 16684-1 section 7.5's simple value: one element holding the text.
    Simple,
    /// A language alternative: an `rdf:Alt` whose one item carries `xml:lang="x-default"`.
    ///
    /// `x-default` is ISO 16684-1 section 8.2.2.4's name for the alternative to show when nothing
    /// better is known, which is the whole of what a single-language value can say.
    Alternative,
    /// An ordered array: an `rdf:Seq` whose one item holds the text.
    Ordered,
}

/// One property to add to a packet that does not already state it.
///
/// The prefix is carried beside the namespace because the description this writes declares its
/// own binding — `description`'s rule — so the spelling has to come from somewhere, and the
/// spelling a caller wants is the conventional one for the schema it is writing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplement<'a> {
    /// The namespace URI the property belongs to.
    pub namespace: &'a str,
    /// The prefix to spell it with.
    pub prefix: &'a str,
    /// Its local name.
    pub local: &'a str,
    /// Its value.
    pub value: String,
    /// Which of ISO 16684-1's shapes to write it in.
    pub form: Form,
    /// For [`Form::Alternative`], the language the value is written in, where somebody stated
    /// one: the value is then written twice, under `x-default` and under this language, which is
    /// ISO 16684-1 section 8.2.2.4's shape for a default that is also a specific language. `None`
    /// writes `x-default` alone; a simple or ordered value ignores it.
    pub language: Option<String>,
}

/// `bytes` with each of `properties` added, and every property the packet already states left
/// exactly as its producer wrote it.
///
/// **Additive, and that is the whole of the contract.** ISO 32000-2 §14.3.4 states when a
/// processor may write a value into one of a document's two metadata sources from the other, and
/// it is only where the other source is silent:
///
/// > When writing modifications to an existing PDF document, if the PDF document contains time
/// > and date of creation only in the document information dictionary or in the document's
/// > metadata stream but not both, a PDF processor may add the information to the other, as long
/// > as both are fully equivalent.
///
/// Where both speak and disagree the clause is equally plain, and this writer obeys it by having
/// no way to do otherwise:
///
/// > When writing modifications to an existing PDF document, if the PDF document already contains
/// > time and date of creation in both the document information dictionary and in the document's
/// > metadata stream, and the two are not equivalent, a PDF processor should leave the
/// > inconsistent values unchanged.
///
/// So a supplement whose property the packet already states is dropped, whatever the two values
/// are, and the caller is told nothing was written by reading the packet back.
///
/// [`restate`] is the wrong function for this and not a near miss: it *removes* every property in
/// a namespace before writing its own, which for `dc:` or `xmp:` would throw away the producer's
/// metadata in order to add one entry to it.
///
/// Every other byte of the packet crosses unchanged, for [`remove`]'s reason and by the same
/// means: one insertion just before the packet's `</rdf:RDF>`, and no other edit.
///
/// # Errors
///
/// [`WriteError`], every variant of which leaves the packet untouched. A packet whose properties
/// this module cannot read is [`WriteError::Malformed`]: what the packet already states is the
/// question this writer has to answer before it may write anything. A value holding a character
/// XML cannot carry is [`WriteError::NotXmlText`], whether or not the packet already states the
/// property: the value is the caller's to answer for ([`xml_admits`]), and whether it would have
/// been written is not a reason to hand it over.
pub fn supplement(bytes: &[u8], properties: &[Supplement<'_>]) -> Result<Vec<u8>, WriteError> {
    if bytes.len() > MAX_BYTES {
        return Err(WriteError::TooLarge { bytes: bytes.len() });
    }
    for property in properties {
        writable(property.prefix, property.local, &property.value)?;
    }
    let stated = Xmp::parse(bytes).map_err(|error| match error {
        XmpError::NotText => WriteError::NotUtf8,
        XmpError::TooLarge { bytes } => WriteError::TooLarge { bytes },
        other => WriteError::Malformed {
            detail: other.to_string(),
        },
    })?;
    let wanted: Vec<&Supplement<'_>> = properties
        .iter()
        .filter(|property| stated.value(property.namespace, property.local).is_none())
        .collect();
    if wanted.is_empty() {
        return Ok(bytes.to_vec());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| WriteError::NotUtf8)?;
    let edit = Editor::run(text, Cut::Namespaces(&[]))?;
    let at = edit.inside_rdf.ok_or(WriteError::NoPlaceForADescription {
        found: edit.rdf_elements,
    })?;
    let mut out = String::with_capacity(text.len().saturating_add(512));
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(..at).unwrap_or_default());
    // One description per namespace, which is the shape §14.3.3's own EXAMPLE prints: its packet
    // states `xmp:`, `pdf:` and `dc:` in three `rdf:Description` elements about the same subject.
    let mut written: Vec<&str> = Vec::new();
    for property in &wanted {
        if written.contains(&property.namespace) {
            continue;
        }
        written.push(property.namespace);
        let group: Vec<&&Supplement<'_>> = wanted
            .iter()
            .filter(|other| other.namespace == property.namespace)
            .collect();
        supplements(property.prefix, property.namespace, &group, &mut out);
    }
    // not a repair: a slice bound of a position this program found in the text, not a value the
    // file states.
    out.push_str(text.get(at..).unwrap_or_default());
    Ok(out.into_bytes())
}

/// One namespace's supplemented properties, in a description declaring its own two bindings.
///
/// Declared rather than inherited, for [`description`]'s reason: what a prefix is bound to where
/// this is inserted is the producer's business, and an element carrying its own bindings means
/// the same thing wherever it is put.
fn supplements(prefix: &str, namespace: &str, properties: &[&&Supplement<'_>], out: &mut String) {
    out.push_str("<rdf:Description rdf:about=\"\" xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:");
    out.push_str(prefix);
    out.push_str("=\"");
    escaped(namespace, out);
    out.push_str("\">\n");
    for property in properties {
        out.push('<');
        out.push_str(prefix);
        out.push(':');
        out.push_str(property.local);
        out.push('>');
        match property.form {
            Form::Simple => escaped(&property.value, out),
            Form::Alternative => {
                out.push_str("<rdf:Alt><rdf:li xml:lang=\"x-default\">");
                escaped(&property.value, out);
                out.push_str("</rdf:li>");
                if let Some(language) = &property.language {
                    out.push_str("<rdf:li xml:lang=\"");
                    escaped(language, out);
                    out.push_str("\">");
                    escaped(&property.value, out);
                    out.push_str("</rdf:li>");
                }
                out.push_str("</rdf:Alt>");
            }
            Form::Ordered => {
                out.push_str("<rdf:Seq><rdf:li>");
                escaped(&property.value, out);
                out.push_str("</rdf:li></rdf:Seq>");
            }
        }
        out.push_str("</");
        out.push_str(prefix);
        out.push(':');
        out.push_str(property.local);
        out.push_str(">\n");
    }
    out.push_str("</rdf:Description>\n");
}

/// §7.9.4's date spelled the way ISO 16684-1 spells one.
///
/// The two texts spell an instant differently: §7.9.4's `D:YYYYMMDDHHmmSSOHH'mm` against
/// ISO 8601's `YYYY-MM-DDThh:mm:ss` with an offset. Every field §7.9.4 leaves out has a default
/// the clause itself states — the month and the day are 01 and the rest are zero — and since
/// Errata Collection 3's Issue #251 (approved) so has the zone: "the missing timezone offset
/// shall be assumed to be the same as Greenwich Mean Time's timezone offset (+0'00)". So a date
/// stating no `O HH'mm` is written at UTC, `Z`, which is what makes the packet's value the same
/// instant as the dictionary's (§14.3.4's "fully equivalent") and one of the XMP Specification's
/// profiles of ISO 8601, all six of which carry a designator once a time is present (ADR 3720).
///
/// A stated zone is [`pdf_syntax::Date`]'s `Display`, one implementation in the crate that owns
/// the type; only the absent zone differs from what a viewer shows, which is the date as written.
#[must_use]
pub fn spelled_date(date: &pdf_syntax::Date) -> String {
    pdf_syntax::Date {
        // not a repair: Issue #251's +0'00 is the clause's own value for an absent zone.
        offset: Some(date.offset.unwrap_or(0)),
        ..*date
    }
    .to_string()
}

/// The whole container, in its own description, with the three prefixes it uses declared on it.
///
/// Declared rather than inherited, for [`description`]'s reason — and the three are the ones
/// ISO 19005-2 section 6.6.2.3.3's tables *require*, since section 6.6.2.2 makes a prefix
/// binding wherever one is identified as required.
fn container(schemas: &[SchemaDescription<'_>], out: &mut String) {
    out.push_str("<rdf:Description rdf:about=\"\" xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:pdfaExtension=\"");
    escaped(EXTENSION, out);
    out.push_str("\" xmlns:pdfaSchema=\"");
    escaped(EXTENSION_SCHEMA, out);
    out.push_str("\" xmlns:pdfaProperty=\"");
    escaped(EXTENSION_PROPERTY, out);
    out.push_str("\">\n<pdfaExtension:schemas><rdf:Bag>\n");
    for schema in schemas {
        schema_item(schema, false, out);
    }
    out.push_str("</rdf:Bag></pdfaExtension:schemas>\n</rdf:Description>\n");
}

/// One Schema structure, as an item of a container's bag; with `declare`, the item states the
/// three bindings it uses itself, as an item written into a producer's container has to.
fn schema_item(schema: &SchemaDescription<'_>, declare: bool, out: &mut String) {
    out.push_str("<rdf:li");
    if declare {
        out.push_str(" xmlns:rdf=\"");
        escaped(RDF, out);
        out.push_str("\" xmlns:pdfaSchema=\"");
        escaped(EXTENSION_SCHEMA, out);
        out.push_str("\" xmlns:pdfaProperty=\"");
        escaped(EXTENSION_PROPERTY, out);
        out.push('"');
    }
    out.push_str(" rdf:parseType=\"Resource\">\n");
    for (local, value) in [
        ("schema", schema.name),
        ("namespaceURI", schema.namespace),
        ("prefix", schema.prefix),
    ] {
        field("pdfaSchema", local, value, out);
    }
    out.push_str("<pdfaSchema:property><rdf:Seq>\n");
    for property in schema.properties {
        property_item(property, false, out);
    }
    out.push_str("</rdf:Seq></pdfaSchema:property>\n");
    if !schema.value_types.is_empty() {
        out.push_str("<pdfaSchema:valueType><rdf:Seq>\n");
        for kind in schema.value_types {
            value_type_item(kind, out);
        }
        out.push_str("</rdf:Seq></pdfaSchema:valueType>\n");
    }
    out.push_str("</rdf:li>\n");
}

/// One Table 5 structure, as an item of a `pdfaSchema:valueType` sequence, declaring the
/// `pdfaType` binding it uses itself: the container's own description binds only the three
/// prefixes every container needs. Its fields are [`field_item`]s, each declaring its own.
fn value_type_item(kind: &ValueTypeDescription<'_>, out: &mut String) {
    out.push_str("<rdf:li xmlns:pdfaType=\"");
    escaped(EXTENSION_TYPE, out);
    out.push_str("\" rdf:parseType=\"Resource\">\n");
    for (local, value) in [
        ("type", kind.name),
        ("namespaceURI", kind.namespace),
        ("prefix", kind.prefix),
        ("description", kind.description),
    ] {
        field("pdfaType", local, value, out);
    }
    if !kind.fields.is_empty() {
        out.push_str("<pdfaType:field><rdf:Seq>\n");
        for described in kind.fields {
            field_item(described, out);
        }
        out.push_str("</rdf:Seq></pdfaType:field>\n");
    }
    out.push_str("</rdf:li>\n");
}

/// One Table 4 structure, as an item of a `pdfaSchema:property` sequence; with `declare`, the
/// item states the two bindings it uses itself, as an item written into a producer's description
/// has to.
fn property_item(property: &PropertyDescription<'_>, declare: bool, out: &mut String) {
    out.push_str("<rdf:li");
    if declare {
        out.push_str(" xmlns:rdf=\"");
        escaped(RDF, out);
        out.push_str("\" xmlns:pdfaProperty=\"");
        escaped(EXTENSION_PROPERTY, out);
        out.push('"');
    }
    out.push_str(" rdf:parseType=\"Resource\">\n");
    for (local, value) in [
        ("name", property.name),
        ("valueType", property.value_type),
        ("category", property.category),
        ("description", property.description),
    ] {
        field("pdfaProperty", local, value, out);
    }
    out.push_str("</rdf:li>\n");
}

/// One simple field of a structured value, spelled with the prefix its table requires.
fn field(prefix: &str, local: &str, value: &str, out: &mut String) {
    out.push('<');
    out.push_str(prefix);
    out.push(':');
    out.push_str(local);
    out.push('>');
    escaped(value, out);
    out.push_str("</");
    out.push_str(prefix);
    out.push(':');
    out.push_str(local);
    out.push_str(">\n");
}

/// One whole `xmpMM:History`, in its own description, for a packet that states none.
fn history(event: &Event<'_>, out: &mut String) {
    out.push_str("<rdf:Description rdf:about=\"\" xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:xmpMM=\"");
    escaped(XMP_MM, out);
    out.push_str("\">\n<xmpMM:History><rdf:Seq>\n");
    item(event, out);
    out.push_str("</rdf:Seq></xmpMM:History>\n</rdf:Description>\n");
}

/// One `rdf:li` holding one `ResourceEvent`, with the two prefixes it uses declared on it.
///
/// Declared rather than inherited, for [`description`]'s reason: what `rdf` and `stEvt` are bound
/// to where this is inserted is the producer's business, and an element carrying its own bindings
/// means the same thing wherever it is put.
fn item(event: &Event<'_>, out: &mut String) {
    out.push_str("<rdf:li rdf:parseType=\"Resource\" xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:stEvt=\"");
    escaped(RESOURCE_EVENT, out);
    out.push_str("\">\n");
    for (local, value) in [
        ("action", event.action),
        ("parameters", event.parameters),
        ("when", event.when),
    ] {
        out.push_str("<stEvt:");
        out.push_str(local);
        out.push('>');
        escaped(value, out);
        out.push_str("</stEvt:");
        out.push_str(local);
        out.push_str(">\n");
    }
    out.push_str("</rdf:li>\n");
}

/// How many seconds a day holds on the clock `SystemTime` reports, which counts no leap second.
const SECONDS_A_DAY: u64 = 86_400;

/// The days from 1970-01-01 to 2000-03-01, the epoch the civil-date arithmetic below counts from.
///
/// Shifting the epoch to the day after a leap day makes February the last month of the year, so
/// the leap day is the last day of it and no month length depends on the leap rule.
const DAYS_TO_2000_03_01: i64 = 11_017;

/// One instant as the `when` field of an [`Event`] states it.
///
/// ISO 16684-1 gives a date the form of a subset of ISO 8601, and `Z` is that form's spelling of
/// UTC — which is what this writes, because a converter has no business claiming a time zone the
/// file says nothing about. Seconds are whole: the field records when an action happened, and a
/// fraction of a second is precision nobody asked for.
///
/// `None` for an instant before 1970, which a system clock reports only when it is wrong; a
/// caller that gets one writes no event rather than a date it made up.
#[must_use]
pub fn instant(at: std::time::SystemTime) -> Option<String> {
    // not a repair: the system clock and a count of days this program derived, not values the file
    // states.
    let seconds = at.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let (days, rest) = (seconds / SECONDS_A_DAY, seconds % SECONDS_A_DAY);
    let (hour, minute, second) = (rest / 3_600, (rest / 60) % 60, rest % 60);
    let (year, month, day) = civil(i64::try_from(days).ok()?);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"
    ))
}

/// The Gregorian year, month and day `days` after 1970-01-01.
///
/// Howard Hinnant's `civil_from_days`, whose whole trick is the epoch shift [`DAYS_TO_2000_03_01`]
/// names: with March first, the four hundred year cycle divides evenly and the arithmetic is
/// exact integer division with no table of month lengths and no leap-year branch.
///
/// `days` is a whole number of days since 1970-01-01 and its one caller derives it from a
/// `u64` count of seconds, so it is non-negative and at most `u64::MAX / 86 400`, which is under
/// 2.2 × 10¹⁴. Every product below is bounded by that: `era` is at most that over 146 097,
/// `day_of_era` is under 146 097 by construction, `year_of_era` is under 400 and `day_of_year`
/// under 366 — so the largest value any expression here takes is `era * 400`, eleven decimal
/// digits inside `i64`.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every term is bounded by the caller's range, stated in the paragraph above"
)]
fn civil(days: i64) -> (i64, i64, i64) {
    let shifted = days - DAYS_TO_2000_03_01;
    // The 400-year cycle holds 146 097 days, and `div_euclid` keeps that true before 2000 too.
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    // The year within the era, by removing the leap days a 4-, 100- and 400-year rule adds.
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // March is month 0 in this frame, and the 153-day five-month pattern gives the rest exactly.
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2) + 2_000;
    (year, month, day)
}

/// One `rdf:Description` stating a schema's properties, with both prefixes it uses declared on it.
///
/// Declared rather than inherited: what a prefix is bound to at the point this is inserted is the
/// producer's business, and an element that carries its own bindings means the same thing wherever
/// it is put.
fn description(schema: &Schema<'_>, out: &mut String) {
    out.push_str("<rdf:Description rdf:about=\"\" xmlns:rdf=\"");
    escaped(RDF, out);
    out.push_str("\" xmlns:");
    out.push_str(schema.prefix);
    out.push_str("=\"");
    escaped(schema.namespace, out);
    out.push_str("\">\n");
    for (local, value) in schema.properties {
        out.push('<');
        out.push_str(schema.prefix);
        out.push(':');
        out.push_str(local);
        out.push('>');
        escaped(value, out);
        out.push_str("</");
        out.push_str(schema.prefix);
        out.push(':');
        out.push_str(local);
        out.push_str(">\n");
    }
    out.push_str("</rdf:Description>\n");
}

/// Text with XML's three markup characters replaced by their entities, and the carriage return
/// by a character reference.
///
/// The carriage return is the one character [`xml_admits`] lets through that a reader would not
/// give back: XML 1.0 section 2.11 has a processor read a carriage return, alone or before a line
/// feed, as one line feed before it parses anything — but a character reference is not a line
/// end, so `&#xD;` is read as the carriage return it names. A Table 349 value (ISO 32000-2
/// §14.3.3) is a text string, which may hold one, and the packet is to state that same text.
fn escaped(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            other => out.push(other),
        }
    }
}

/// Whether XML 1.0's `Char` production (section 2.2) admits every character of `text`.
///
/// It excludes every C0 control but tab, line feed and carriage return, and U+FFFE and U+FFFF;
/// the surrogates it also excludes are no `char` at all. A text holding one cannot be written into
/// a packet in any spelling — a character reference to one is not well-formed either — so this is
/// the question to ask before offering a value to [`supplement`], [`restate`] or [`record`], each
/// of which refuses one with [`WriteError::NotXmlText`].
#[must_use]
pub fn xml_admits(text: &str) -> bool {
    first_excluded(text).is_none()
}

/// The first character of `text` XML 1.0's `Char` production excludes ([`xml_admits`]).
fn first_excluded(text: &str) -> Option<char> {
    text.chars().find(|&character| {
        !(matches!(character, '\t' | '\n' | '\r')
            || (character >= ' ' && !matches!(character, '\u{FFFE}' | '\u{FFFF}')))
    })
}

/// `Ok` where `value` is text a packet can hold, and [`WriteError::NotXmlText`] naming
/// `prefix:local` where it is not.
fn writable(prefix: &str, local: &str, value: &str) -> Result<(), WriteError> {
    match first_excluded(value) {
        None => Ok(()),
        Some(character) => Err(WriteError::NotXmlText {
            property: format!("{prefix}:{local}"),
            character,
        }),
    }
}

/// One open element, while the spans are being collected.
#[derive(Debug)]
struct Opened {
    /// The prefix and local name as the packet spelled them, kept so that a close tag can be
    /// checked against the tag it closes — a mismatch means every span after it is untrustworthy.
    tag: (String, String),
    /// How many namespace bindings this element declared, popped when it closes.
    bindings: usize,
    /// The byte offset of this element's `<`, where this element is the one being removed.
    ///
    /// `None` for an element that stays and for one inside an element already being removed:
    /// a nested deletion inside a deletion would record a range the outer one already covers.
    removing: Option<usize>,
    /// Whether this element or an ancestor is being removed.
    doomed: bool,
    /// Which of the three elements a writer has to find this one is, where it is one of them.
    landmark: Landmark,
    /// How many `rdf:li` items have opened directly inside this element so far, which is the
    /// position the next one has — counted only where this is [`Landmark::ItemsArray`].
    items: usize,
    /// Where the local name of this element's start tag begins, kept for an
    /// [`Landmark::ItemsArray`] that [`one_item_bag_as_seq`] may rename.
    local_at: Option<usize>,
}

/// An array [`Landmark::ItemsArray`] found, closed by a tag of its own.
struct ArraySpan {
    /// Its local name, `Bag`, `Seq` or `Alt`.
    local: String,
    /// Where that name begins in the start tag, and where in the close tag.
    at: (usize, usize),
    /// How many `rdf:li` items it held.
    items: usize,
}

/// An element one of the writers has to be able to find again, by its resolved name.
///
/// One field rather than three flags because they are mutually exclusive: no element is both the
/// packet's `rdf:RDF` and a property of the media management schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landmark {
    /// Any other element, which is almost all of them.
    Ordinary,
    /// The packet's `rdf:RDF`, inside which a fresh `rdf:Description` goes.
    Rdf,
    /// An `rdf:Description` directly inside one, which is where ISO 16684-1 section 7.4 puts the
    /// packet's own properties — so an element inside it is a property and one deeper is not.
    Description,
    /// An `xmpMM:History` property.
    History,
    /// The `rdf:Seq` that is one's value, at the end of which an event goes.
    HistorySeq,
    /// The property [`remove_items`] takes items out of.
    ItemsProperty,
    /// The array directly inside it, whose `rdf:li` children are the items.
    ItemsArray,
    /// One of those `rdf:li` children, whose text is the value of a simple item.
    ItemsItem,
}

/// Whether one of the properties named for removal is this namespace and local name.
///
/// ISO 16684-1 section 6.2's own equivalence: two XMP names are the same when their namespace URI
/// and their local name are identical, with no case folding and no normalisation.
fn listed(properties: &[Name], namespace: &str, local: &str) -> bool {
    properties
        .iter()
        .any(|wanted| wanted.namespace == namespace && wanted.local == local)
}

/// Which of a packet's properties an edit takes out.
///
/// Two populations rather than one predicate, because the two writers want genuinely different
/// things: [`restate`] replaces a *schema*, so everything in its namespace goes wherever it sits,
/// and [`remove`] takes named properties out of a schema that stays, so a field sharing a name
/// with one deeper inside somebody else's value is not it.
#[derive(Debug, Clone, Copy)]
enum Cut<'a> {
    /// Every element and attribute whose namespace is one of these, at any depth.
    Namespaces(&'a [&'a str]),
    /// Exactly these properties of the packet, and nothing nested inside another value.
    Properties(&'a [Name]),
    /// The items at these positions of the array one property of the packet holds.
    Items {
        /// The property, found as [`Self::Properties`] finds one.
        property: &'a Name,
        /// The zero-based positions of the `rdf:li` elements to take out.
        positions: &'a [usize],
    },
}

/// The spans one pass over a packet found.
struct Editor {
    /// Prefix-to-URI bindings, innermost last, as [`Reader`] keeps them and for its reason.
    bindings: Vec<(String, String)>,
    stack: Vec<Opened>,
    /// The ranges to cut, ordered by where they start.
    deletions: Vec<(usize, usize)>,
    /// The offset just before the packet's `</rdf:RDF>`, where exactly one was found.
    inside_rdf: Option<usize>,
    /// How many `rdf:RDF` elements the packet stated.
    rdf_elements: usize,
    /// The offset just before the `</rdf:Seq>` of the packet's one `xmpMM:History`.
    ///
    /// `None` where the packet states none, states more than one, or states one whose value is
    /// not a single `rdf:Seq` with a close tag of its own — [`record`] tells those three apart by
    /// reading [`Self::history_elements`] beside this.
    history_seq_end: Option<usize>,
    /// How many `xmpMM:History` properties the packet stated.
    history_elements: usize,
    /// The arrays the property [`Cut::Items`] names holds, each closed by a tag of its own.
    arrays: Vec<ArraySpan>,
    /// Where each text the property [`Cut::Items`] names holds directly begins and ends, and the
    /// value of each attribute stating it on a description: ISO 16684-1 section 7.5's two
    /// spellings of a simple value, which [`restate_simple_value`] may rewrite.
    values: Vec<(usize, usize)>,
    /// Where each text an item of that property's array holds directly begins and ends: the value
    /// of a simple item, which [`restate_array_items`] may rewrite.
    item_values: Vec<(usize, usize)>,
}

impl Editor {
    /// Walks the packet, recording what to cut and where to insert.
    fn run(text: &str, cut: Cut<'_>) -> Result<Self, WriteError> {
        let mut editor = Self {
            bindings: Vec::new(),
            stack: Vec::new(),
            deletions: Vec::new(),
            inside_rdf: None,
            rdf_elements: 0,
            history_seq_end: None,
            history_elements: 0,
            arrays: Vec::new(),
            values: Vec::new(),
            item_values: Vec::new(),
        };
        // An element's own prefix may be bound by an attribute of that same element, so nothing
        // is resolved until the element's attributes have all arrived — [`Reader::run`] takes
        // the same shape for the same reason.
        let mut pending: Option<(String, String, usize)> = None;
        let mut local_at = 0usize;
        let mut attributes: Vec<(String, String, String, usize, usize)> = Vec::new();
        let mut attribute_values: Vec<(usize, usize)> = Vec::new();
        for token in xmlparser::Tokenizer::from(text) {
            let token = token.map_err(|error| WriteError::Malformed {
                detail: error.to_string(),
            })?;
            match token {
                xmlparser::Token::ElementStart {
                    prefix,
                    local,
                    span,
                } => {
                    pending = Some((prefix.to_string(), local.to_string(), span.start()));
                    local_at = local.start();
                    attributes.clear();
                    attribute_values.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    span,
                } => {
                    attributes.push((
                        prefix.to_string(),
                        local.to_string(),
                        value.to_string(),
                        span.start(),
                        span.end(),
                    ));
                    attribute_values.push((value.start(), value.end()));
                }
                xmlparser::Token::Text { text } => {
                    match editor.stack.last().map(|opened| opened.landmark) {
                        Some(Landmark::ItemsProperty) => {
                            editor.values.push((text.start(), text.end()));
                        }
                        Some(Landmark::ItemsItem) => {
                            editor.item_values.push((text.start(), text.end()));
                        }
                        _ => {}
                    }
                }
                xmlparser::Token::ElementEnd { end, span } => match end {
                    xmlparser::ElementEnd::Open => {
                        let Some(open) = pending.take() else { continue };
                        editor.open(&open, &attributes, cut)?;
                        editor.attribute_values(&attributes, &attribute_values, cut);
                        if let Some(opened) = editor.stack.last_mut()
                            && opened.landmark == Landmark::ItemsArray
                        {
                            opened.local_at = Some(local_at);
                        }
                    }
                    xmlparser::ElementEnd::Empty => {
                        let Some(open) = pending.take() else { continue };
                        let tag = (open.0.clone(), open.1.clone());
                        editor.open(&open, &attributes, cut)?;
                        editor.attribute_values(&attributes, &attribute_values, cut);
                        // A self-closing element has no inside, so an `rdf:RDF` written this way
                        // is not a place a description can go: `closed` is told so.
                        editor.close(&tag, span.end(), None, None)?;
                    }
                    xmlparser::ElementEnd::Close(prefix, local) => {
                        let tag = (prefix.to_string(), local.to_string());
                        editor.close(&tag, span.end(), Some(span.start()), Some(local.start()))?;
                    }
                },
                _ => {}
            }
        }
        if let Some(open) = editor.stack.last() {
            return Err(WriteError::Malformed {
                detail: format!("<{}> is never closed", spelled(&open.tag)),
            });
        }
        editor.deletions.sort_unstable();
        Ok(editor)
    }

    /// Records the value of each attribute of the element just opened that states the property
    /// [`Cut::Items`] names, where that element is a description: section 7.5's attribute
    /// spelling of a simple value. Asked after [`Self::open`], so the element's own bindings
    /// resolve its attributes' prefixes.
    fn attribute_values(
        &mut self,
        attributes: &[(String, String, String, usize, usize)],
        spans: &[(usize, usize)],
        cut: Cut<'_>,
    ) {
        let Cut::Items { property, .. } = cut else {
            return;
        };
        if self
            .stack
            .last()
            .is_none_or(|opened| opened.landmark != Landmark::Description)
        {
            return;
        }
        for ((prefix, local, ..), span) in attributes.iter().zip(spans) {
            if !prefix.is_empty()
                && *local == property.local
                && self.namespace(prefix) == property.namespace
            {
                self.values.push(*span);
            }
        }
    }

    /// Resolves a prefix against the bindings in scope, innermost first.
    fn namespace(&self, prefix: &str) -> &str {
        if prefix == "xml" {
            return XML;
        }
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map_or("", |(_, uri)| uri.as_str())
    }

    /// Opens an element: installs its bindings, and decides whether it or any of its attributes
    /// state a property of one of the namespaces being restated.
    fn open(
        &mut self,
        (prefix, local, start): &(String, String, usize),
        attributes: &[(String, String, String, usize, usize)],
        cut: Cut<'_>,
    ) -> Result<(), WriteError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(WriteError::TooDeep);
        }
        let mut bindings = 0usize;
        for (prefix, local, value, ..) in attributes {
            match (prefix.as_str(), local.as_str()) {
                ("", "xmlns") => self.bindings.push((String::new(), value.clone())),
                ("xmlns", _) => self.bindings.push((local.clone(), value.clone())),
                _ => continue,
            }
            bindings = bindings.saturating_add(1);
        }

        let inherited = self.stack.last().is_some_and(|open| open.doomed);
        let namespace = self.namespace(prefix).to_owned();
        let under = self.stack.last().map(|open| open.landmark);
        // A property is what sits directly inside a description; an attribute form sits *on* one.
        let describes = namespace == RDF && local == "Description" && under == Some(Landmark::Rdf);
        // An item's position is the count of `rdf:li` elements its array has opened before it,
        // which the array keeps: an element of another name inside it is not an item and moves
        // no count.
        let position = (under == Some(Landmark::ItemsArray) && namespace == RDF && local == "li")
            .then(|| {
                self.stack.last_mut().map(|array| {
                    let position = array.items;
                    array.items = array.items.saturating_add(1);
                    position
                })
            })
            .flatten();
        let own = match cut {
            Cut::Namespaces(namespaces) => namespaces.contains(&namespace.as_str()),
            Cut::Properties(properties) => {
                under == Some(Landmark::Description) && listed(properties, &namespace, local)
            }
            Cut::Items { positions, .. } => {
                position.is_some_and(|position| positions.contains(&position))
            }
        };
        let holds_the_items = matches!(cut, Cut::Items { property, .. }
            if under == Some(Landmark::Description)
                && property.namespace == namespace
                && property.local == *local);
        let rdf = namespace == RDF && local == "RDF";
        if rdf {
            self.rdf_elements = self.rdf_elements.saturating_add(1);
        }
        // ISO 16684-1 gives an ordered array the `rdf:Seq` spelling, so the sequence directly
        // inside the property element is the one an event is appended to. A `Seq` deeper than
        // that belongs to a field of some entry rather than to the history.
        let in_history = under == Some(Landmark::History);
        let landmark = if rdf {
            Landmark::Rdf
        } else if describes {
            Landmark::Description
        } else if holds_the_items {
            // Before the history's own landmark: a cut naming `xmpMM:History` is about its items,
            // and the landmark `record` appends by would leave them out of every count.
            Landmark::ItemsProperty
        } else if namespace == XMP_MM && local == "History" {
            self.history_elements = self.history_elements.saturating_add(1);
            Landmark::History
        } else if in_history && namespace == RDF && local == "Seq" {
            Landmark::HistorySeq
        } else if under == Some(Landmark::ItemsProperty)
            && namespace == RDF
            && matches!(local.as_str(), "Bag" | "Seq" | "Alt")
        {
            Landmark::ItemsArray
        } else if position.is_some() {
            Landmark::ItemsItem
        } else {
            Landmark::Ordinary
        };
        if !inherited && !own {
            // ISO 16684-1 section 7.5's other spelling: a property stated as an attribute of the
            // description it belongs to. Removing the attribute removes the property, and the
            // element it sat on is somebody else's.
            for (prefix, local, _, from, to) in attributes {
                if prefix.is_empty() {
                    continue;
                }
                let attribute = self.namespace(prefix);
                let matched = match cut {
                    Cut::Namespaces(namespaces) => namespaces.contains(&attribute),
                    Cut::Properties(properties) => {
                        describes && listed(properties, attribute, local)
                    }
                    // An attribute states a simple value, which has no items.
                    Cut::Items { .. } => false,
                };
                if matched {
                    self.deletions.push((*from, *to));
                }
            }
        }
        self.stack.push(Opened {
            tag: (prefix.clone(), local.clone()),
            bindings,
            removing: (own && !inherited).then_some(*start),
            doomed: own || inherited,
            landmark,
            items: 0,
            local_at: None,
        });
        Ok(())
    }

    /// Closes an element, ending a deletion where this element began one.
    ///
    /// `content_ends` is where the close tag starts, and `None` for a self-closing element;
    /// `close_local` is where the close tag's local name starts.
    fn close(
        &mut self,
        tag: &(String, String),
        end: usize,
        content_ends: Option<usize>,
        close_local: Option<usize>,
    ) -> Result<(), WriteError> {
        let Some(open) = self.stack.pop() else {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes nothing", spelled(tag)),
            });
        };
        if content_ends.is_some() && open.tag != *tag {
            return Err(WriteError::Malformed {
                detail: format!("</{}> closes <{}>", spelled(tag), spelled(&open.tag)),
            });
        }
        for _ in 0..open.bindings {
            self.bindings.pop();
        }
        if let Some(from) = open.removing {
            self.deletions.push((from, end));
        }
        if let (Some(opened), Some(closed)) = (open.local_at, close_local) {
            self.arrays.push(ArraySpan {
                local: open.tag.1.clone(),
                at: (opened, closed),
                items: open.items,
            });
        }
        if open.landmark == Landmark::Rdf {
            self.inside_rdf = match (self.rdf_elements, content_ends) {
                (1, Some(at)) => Some(at),
                _ => None,
            };
        }
        if open.landmark == Landmark::HistorySeq {
            // The one history, with the one sequence in it, and neither written self-closing:
            // anything else leaves this `None` and [`record`] refuses rather than guessing which
            // of two sequences an event belongs at the end of.
            self.history_seq_end = match (self.history_elements, self.history_seq_end, content_ends)
            {
                (1, None, Some(at)) => Some(at),
                _ => None,
            };
        }
        Ok(())
    }
}

/// Whether two `xml:lang` values name the same language.
///
/// ISO 16684-1 section 6.4 requires every comparison of `xml:lang` values to be
/// case-insensitive, and it says so by way of IETF RFC 3066, whose tags are ASCII throughout —
/// so an ASCII fold is the whole of the rule rather than an approximation of it. An exact
/// comparison would make a packet writing `X-Default` or `EN-GB` a packet whose title this reader
/// could not find.
fn same_language(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

/// A packet's bytes as text, refusing one past [`MAX_BYTES`] before decoding it.
fn text_of(bytes: &[u8]) -> Result<String, XmpError> {
    if bytes.len() > MAX_BYTES {
        return Err(XmpError::TooLarge { bytes: bytes.len() });
    }
    decode(bytes)
}

/// The packet's bytes as text, in whichever of the three encodings ISO 16684-1 section 7.1 names
/// — UTF-8, UTF-16 or UTF-32. Paraphrased; the clause's own words are in
/// `doc/md/ISO-16684-1-2012.md`.
///
/// **Section 7.1 puts the choice between the three beyond its own scope** and leaves it to
/// whichever standard embeds the packet, and §14.3.2 is that standard for PDF: Errata Collection
/// 3's Issue #296 adds to it a producer's requirement that all XMP metadata in PDF be encoded as
/// UTF-8 (paraphrased, since the caret's text is not in `doc/md/`). UTF-8 is what every one of the
/// 319 corpus streams uses, and what the `<?xpacket>` header's `begin` attribute signals by
/// carrying U+FEFF in the packet's own encoding.
///
/// **Decoding the other two is a departure from that stated encoding, taken deliberately**: the
/// requirement is the producer's, a reader that decodes what a producer was told not to write
/// loses nothing, and refusing the packet would cost a document its metadata for no requirement
/// a reader is under. ADR 1004 and §14.3.2's ledger row record it.
fn decode(bytes: &[u8]) -> Result<String, XmpError> {
    // A byte-order mark decides between them; the clause's own signalling is exactly this.
    match bytes {
        [0xFF, 0xFE, 0x00, 0x00, rest @ ..] => decode_32(rest, u32::from_le_bytes),
        [0x00, 0x00, 0xFE, 0xFF, rest @ ..] => decode_32(rest, u32::from_be_bytes),
        [0xFF, 0xFE, rest @ ..] => decode_16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => decode_16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => {
            String::from_utf8(rest.to_vec()).map_err(|_| XmpError::NotText)
        }
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| XmpError::NotText),
    }
}

/// UTF-16, either byte order, with the surrogate pairs joined.
fn decode_16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, XmpError> {
    if !bytes.len().is_multiple_of(2) {
        return Err(XmpError::NotText);
    }
    let units = bytes.as_chunks::<2>().0.iter().copied().map(unit);
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| XmpError::NotText)
}

/// UTF-32, either byte order.
fn decode_32(bytes: &[u8], unit: fn([u8; 4]) -> u32) -> Result<String, XmpError> {
    if !bytes.len().is_multiple_of(4) {
        return Err(XmpError::NotText);
    }
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&quad| char::from_u32(unit(quad)).ok_or(XmpError::NotText))
        .collect()
}

/// What an element is, decided when it opens from what its parent is.
///
/// The grammar is shallow enough that this is the whole of it: RDF/XML's generality is not
/// reachable from a packet ISO 16684-1 describes, so an element that is not one of these is one
/// whose content this reader does not interpret.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// Anything above `rdf:RDF` — `x:xmpmeta`, or the packet's own root.
    Outside,
    /// `rdf:RDF`.
    Rdf,
    /// `rdf:Description`.
    Description,
    /// A property element, directly under a description.
    ///
    /// `structured` is ISO 16684-1 section 7.6's `rdf:parseType="Resource"`, which says the value
    /// is a structure *before* any child arrives — and saying so up front is the only way a
    /// self-closing structured property is distinguishable from an empty simple one.
    Property { name: Name, structured: bool },
    /// A field of a structured value: the same element shape as [`Kind::Property`], belonging to
    /// the structure that contains it rather than to the packet.
    ///
    /// Kept apart from a property for exactly that reason — a field recorded at the top level
    /// would make `xmpMM:History`'s `stEvt:action` look like a property of the document.
    Field { name: Name, structured: bool },
    /// `rdf:Alt`, `rdf:Seq` or `rdf:Bag` under a property, a field or an item.
    Container { ordered: Container },
    /// `rdf:li` under a container.
    Item {
        language: Option<String>,
        structured: bool,
    },
    /// An `rdf:Description` nested inside a property, a field or an item.
    ///
    /// ISO 16684-1 section 7.6's other spelling of a structured value: the fields are the
    /// description's children and its attributes rather than the property element's.
    Nested,
    /// An element whose content is not interpreted, and what to record for it.
    Uninterpreted,
}

/// Which of ISO 16684-1's three array forms a container is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Container {
    Alt,
    Seq,
    Bag,
}

/// One open element.
#[derive(Debug)]
struct Frame {
    /// The prefix and local name as the file spelled them, kept only so that a close tag can be
    /// checked against the tag it closes — see [`XmpError::Unbalanced`].
    tag: (String, String),
    kind: Kind,
    /// How many namespace bindings this element declared, popped when it closes.
    bindings: usize,
    /// The character content seen so far, unescaped.
    text: String,
    /// A property's value, where a child element has already decided it.
    value: Option<Value>,
    /// What an `rdf:value` inside this element states, which is the element's value whatever
    /// stands beside it: its siblings are qualifiers (ISO 16684-1 section 7.8).
    qualified: Option<Value>,
    /// The same as `value`, in the shape [`Detail`] keeps. `None` throughout unless detail is
    /// wanted.
    detail: Option<Detail>,
    /// A container's items so far.
    items: Vec<(Option<String>, String)>,
    /// The same items as [`Detail`], empty unless detail is wanted.
    item_details: Vec<(Option<String>, Detail)>,
    /// The fields of a structured value, empty unless detail is wanted.
    fields: Vec<Property>,
    /// Whether a child this reader does not interpret has closed inside this element, which
    /// makes the value a structure whatever else it holds.
    opaque: bool,
    /// How many child elements have opened inside this one.
    ///
    /// An element with a child is not a leaf, and ISO 16684-1 section 7.2's restriction on where
    /// character data may appear turns on exactly that — see [`Xmp::stray_character_data`]. A
    /// count rather than a flag because it costs the same and reads as what it is.
    children: usize,
    /// Where each text and `CDATA` token inside this element lies in the packet's text, which
    /// [`remove_stray_character_data`] cuts where [`carries_stray_character_data`] says so.
    text_spans: Vec<(usize, usize)>,
}

/// The walk over one packet.
struct Reader {
    stack: Vec<Frame>,
    /// Prefix-to-URI bindings, innermost last. A prefix rebound in a child shadows its parent's,
    /// which is why this is a stack searched backwards rather than a map.
    bindings: Vec<(String, String)>,
    properties: Vec<(Name, Value)>,
    /// Whether to build [`Reader::details`] as well, which is [`Xmp::parse_detail`]'s reading.
    detailed: bool,
    details: Vec<Property>,
    /// How many fields of structured values have been kept, against [`MAX_PROPERTIES`].
    ///
    /// A separate count from the properties': a packet's fields are unbounded in a way its
    /// properties are not, and bounding them together would make [`Xmp::parse`] refuse packets
    /// it accepts today.
    fields: usize,
    /// How many top-level `rdf:RDF` elements the packet stated, for [`Xmp::rdf_elements`].
    rdf_elements: usize,
    /// The elements that carried character data where ISO 16684-1 section 7.2 allows none.
    ///
    /// Built by every walk rather than by a third entry point, because it costs a conforming
    /// packet nothing: the vector stays empty, and what fills it is one comparison per element
    /// over character content this reader has already accumulated.
    strays: Vec<String>,
    /// Where the character data of the elements [`Reader::strays`] names lies in the text, every
    /// token of every such element and without [`MAX_PROPERTIES`]'s bound, because a cut that
    /// stopped short would leave the packet failing what it was cut for.
    stray_spans: Vec<(usize, usize)>,
    /// Whether to record [`Frame::text_spans`] at all, which only
    /// [`remove_stray_character_data`] reads: every other walk, the viewer's title on the launch
    /// path among them, allocates nothing for the cut.
    keep_spans: bool,
    /// The prefixes used where no binding in scope declares them, for
    /// [`Xmp::undeclared_prefixes`], built by every walk for the reason [`Reader::strays`] is.
    undeclared: Vec<String>,
    /// Whether a reference was kept as written, [`unescape_noting`]'s answer over the packet; a
    /// cell, because [`Reader::classify`] reads an attribute through `&self`.
    references_kept: std::cell::Cell<bool>,
}

impl Reader {
    fn new(detailed: bool) -> Self {
        Self {
            stack: Vec::new(),
            bindings: Vec::new(),
            properties: Vec::new(),
            detailed,
            details: Vec::new(),
            fields: 0,
            rdf_elements: 0,
            strays: Vec::new(),
            stray_spans: Vec::new(),
            keep_spans: false,
            undeclared: Vec::new(),
            references_kept: std::cell::Cell::new(false),
        }
    }

    /// Notes a prefix the bindings in scope do not declare, once, within [`MAX_PROPERTIES`].
    ///
    /// The empty prefix is not one: an unprefixed name is in the default namespace or in none,
    /// and both are namespace-well-formed. `xml` is bound by the recommendation itself and
    /// `xmlns` names the declarations, so neither is ever declared.
    fn note_undeclared(&mut self, prefix: &str) {
        if prefix.is_empty() || prefix == "xml" || prefix == "xmlns" {
            return;
        }
        let declared = self
            .bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .is_some_and(|(_, uri)| !uri.is_empty());
        if !declared
            && self.undeclared.len() < MAX_PROPERTIES
            && !self.undeclared.iter().any(|seen| seen == prefix)
        {
            self.undeclared.push(prefix.to_owned());
        }
    }

    fn run(mut self, text: &str) -> Result<Self, XmpError> {
        // Attributes arrive as their own tokens between `ElementStart` and `ElementEnd`, so an
        // element's name cannot be resolved until they have all been seen: a namespace an
        // element uses may be declared by that same element.
        let mut pending: Option<(String, String)> = None;
        let mut attributes: Vec<(String, String, String)> = Vec::new();

        for token in xmlparser::Tokenizer::from(text) {
            let token = token.map_err(|error| {
                let at = error.pos();
                XmpError::Malformed {
                    line: at.row,
                    column: at.col,
                    detail: error.to_string(),
                }
            })?;
            match token {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    pending = Some((prefix.to_string(), local.to_string()));
                    attributes.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => {
                    attributes.push((prefix.to_string(), local.to_string(), value.to_string()));
                }
                xmlparser::Token::ElementEnd { end, .. } => match end {
                    xmlparser::ElementEnd::Open => {
                        let Some(name) = pending.take() else { continue };
                        self.open(name, &attributes)?;
                    }
                    xmlparser::ElementEnd::Empty => {
                        let Some(name) = pending.take() else { continue };
                        let tag = name.clone();
                        self.open(name, &attributes)?;
                        self.close(&tag)?;
                    }
                    xmlparser::ElementEnd::Close(prefix, local) => {
                        self.close(&(prefix.to_string(), local.to_string()))?;
                    }
                },
                xmlparser::Token::Text { text } | xmlparser::Token::Cdata { text, .. } => {
                    // A `CDATA` section's token is its content; the section is cut whole, from
                    // its `<![CDATA[` to its `]]>`, so the span is the one the content lies in,
                    // widened to the markup around it.
                    let span = match token {
                        xmlparser::Token::Cdata { span, .. } => (span.start(), span.end()),
                        _ => (text.start(), text.end()),
                    };
                    if let Some(frame) = self.stack.last_mut() {
                        if self.keep_spans {
                            frame.text_spans.push(span);
                        }
                        if frame.text.len() > MAX_VALUE_BYTES {
                            return Err(XmpError::TooMuch {
                                what: "value length",
                            });
                        }
                        if unescape_noting(text.as_str(), &mut frame.text) {
                            self.references_kept.set(true);
                        }
                    }
                }
                // A declaration, a processing instruction (`<?xpacket>` is one), a comment and
                // the DTD carry no property. An `<!ENTITY>` declaration arriving here and being
                // dropped is the billion-laughs defence, stated: nothing substitutes it.
                _ => {}
            }
        }
        if let Some(frame) = self.stack.last() {
            return Err(XmpError::Unbalanced {
                detail: format!("<{}> is never closed", spelled(&frame.tag)),
            });
        }
        Ok(self)
    }

    /// Resolves a prefix against the bindings in scope, innermost first.
    fn namespace(&self, prefix: &str) -> String {
        if prefix == "xml" {
            return XML.to_owned();
        }
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map_or_else(String::new, |(_, uri)| uri.clone())
    }

    /// Opens an element: installs its namespace bindings, decides what it is, and — for a
    /// description — reads ISO 16684-1 section 7.5's attribute spelling of a simple property.
    fn open(
        &mut self,
        name: (String, String),
        attributes: &[(String, String, String)],
    ) -> Result<(), XmpError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(XmpError::TooMuch {
                what: "nesting depth",
            });
        }

        // Bindings first: an element may declare the namespace its own prefix uses.
        let mut bindings: usize = 0;
        for (prefix, local, value) in attributes {
            match (prefix.as_str(), local.as_str()) {
                ("", "xmlns") => {
                    self.bindings.push((String::new(), value.clone()));
                    bindings = bindings.saturating_add(1);
                }
                ("xmlns", _) => {
                    self.bindings.push((local.clone(), value.clone()));
                    bindings = bindings.saturating_add(1);
                }
                _ => {}
            }
        }

        // After the bindings, because an element may declare the prefix it is itself spelled
        // with; see `Xmp::undeclared_prefixes` for the rule.
        self.note_undeclared(&name.0);
        for (prefix, _, _) in attributes {
            self.note_undeclared(prefix);
        }

        let namespace = self.namespace(&name.0);
        let local = name.1.as_str();
        let parent = self.stack.last().map(|frame| &frame.kind);
        let kind = self.classify(&namespace, local, attributes, parent);
        if kind == Kind::Rdf {
            self.rdf_elements = self.rdf_elements.saturating_add(1);
        }

        // §7.5's attribute form: every attribute of a description that is neither a namespace
        // declaration nor RDF's own is a simple property of it — of the packet where the
        // description is a top-level one, and of the structure where it is nested inside a value.
        // The same attributes on a property, a field or an item are the fields of the structure
        // that element's value is, which `Reader::attribute_form` argues.
        let mut fields = Vec::new();
        let mut qualified = None;
        if matches!(
            kind,
            Kind::Description
                | Kind::Nested
                | Kind::Property {
                    structured: true,
                    ..
                }
                | Kind::Field {
                    structured: true,
                    ..
                }
                | Kind::Item {
                    structured: true,
                    ..
                }
        ) {
            for (prefix, local, value) in attributes {
                if prefix == "xmlns" || (prefix.is_empty() && local == "xmlns") {
                    continue;
                }
                let namespace = self.namespace(prefix);
                if namespace == RDF && local == "value" && kind != Kind::Description {
                    qualified = Some(Value::Text(self.unescaped(value)));
                    continue;
                }
                if namespace == RDF || namespace == XML || prefix.is_empty() {
                    continue;
                }
                let stated = Name {
                    namespace,
                    local: local.clone(),
                };
                // An attribute value is no more unescaped than character content is.
                let text = self.unescaped(value);
                if kind == Kind::Description {
                    let detail = self.detailed.then(|| Detail::Text(text.clone()));
                    self.record(stated, prefix.clone(), Value::Text(text), detail)?;
                } else if self.detailed {
                    self.keep_field(
                        &mut fields,
                        Property {
                            name: stated,
                            prefix: prefix.clone(),
                            value: Detail::Text(text),
                        },
                    )?;
                }
            }
        }

        if let Some(parent) = self.stack.last_mut() {
            parent.children = parent.children.saturating_add(1);
        }
        self.stack.push(Frame {
            tag: name,
            kind,
            bindings,
            text: String::new(),
            value: None,
            qualified,
            detail: None,
            items: Vec::new(),
            item_details: Vec::new(),
            fields,
            opaque: false,
            children: 0,
            text_spans: Vec::new(),
        });
        Ok(())
    }

    /// An attribute's value with its references expanded, noting one kept as written.
    fn unescaped(&self, value: &str) -> String {
        let mut text = String::with_capacity(value.len());
        if unescape_noting(value, &mut text) {
            self.references_kept.set(true);
        }
        text
    }

    /// What an element is, from its resolved name and what contains it.
    fn classify(
        &self,
        namespace: &str,
        local: &str,
        attributes: &[(String, String, String)],
        parent: Option<&Kind>,
    ) -> Kind {
        let rdf = namespace == RDF;
        match parent {
            None | Some(Kind::Outside) => {
                if rdf && local == "RDF" {
                    Kind::Rdf
                } else {
                    Kind::Outside
                }
            }
            Some(Kind::Rdf) => {
                if rdf && local == "Description" {
                    Kind::Description
                } else {
                    Kind::Uninterpreted
                }
            }
            Some(Kind::Description) => Kind::Property {
                name: named(namespace, local),
                structured: self.resource(attributes) || self.attribute_form(attributes),
            },
            // A property, a field and an item hold a value, so the same three things may open
            // inside each: an array, a nested description, or — where the element has already
            // said its value is a structure — a field of it.
            Some(
                Kind::Property { structured, .. }
                | Kind::Field { structured, .. }
                | Kind::Item { structured, .. },
            ) => match (rdf, local) {
                (true, "Alt") => Kind::Container {
                    ordered: Container::Alt,
                },
                (true, "Seq") => Kind::Container {
                    ordered: Container::Seq,
                },
                (true, "Bag") => Kind::Container {
                    ordered: Container::Bag,
                },
                (true, "Description") => Kind::Nested,
                _ if *structured => Kind::Field {
                    name: named(namespace, local),
                    structured: self.resource(attributes) || self.attribute_form(attributes),
                },
                _ => Kind::Uninterpreted,
            },
            Some(Kind::Nested) => Kind::Field {
                name: named(namespace, local),
                structured: self.resource(attributes) || self.attribute_form(attributes),
            },
            Some(Kind::Container { .. }) => {
                if rdf && local == "li" {
                    let language = attributes
                        .iter()
                        .find(|(prefix, local, _)| self.namespace(prefix) == XML && local == "lang")
                        .map(|(_, _, value)| self.unescaped(value));
                    Kind::Item {
                        language,
                        structured: self.resource(attributes) || self.attribute_form(attributes),
                    }
                } else {
                    Kind::Uninterpreted
                }
            }
            Some(Kind::Uninterpreted) => Kind::Uninterpreted,
        }
    }

    /// Whether a property, a field or an item element carries property attributes, which makes
    /// its value a structure whose fields are those attributes.
    ///
    /// W3C's RDF/XML Syntax Specification (Revised, 2004) section 7.2.21 reads an empty property
    /// element with property attributes as a blank node, each attribute one of its properties
    /// (its section 2.5), and the XMP Specification of September 2005 (p. 21) admits any valid RDF
    /// shorthand in a packet. An attribute that is a namespace declaration, RDF's own or `xml:`'s
    /// is not one of them, and an element stating `rdf:resource` names its object rather than
    /// describing one.
    fn attribute_form(&self, attributes: &[(String, String, String)]) -> bool {
        let mut properties = false;
        for (prefix, local, _) in attributes {
            if prefix == "xmlns" || prefix.is_empty() {
                continue;
            }
            let namespace = self.namespace(prefix);
            if namespace == RDF {
                if local == "resource" {
                    return false;
                }
                continue;
            }
            if namespace != XML {
                properties = true;
            }
        }
        properties
    }

    /// Whether an element states ISO 16684-1 section 7.6's `rdf:parseType="Resource"`.
    fn resource(&self, attributes: &[(String, String, String)]) -> bool {
        attributes.iter().any(|(prefix, local, value)| {
            self.namespace(prefix) == RDF && local == "parseType" && value == "Resource"
        })
    }

    /// Closes the innermost element, handing its value to whatever contains it.
    fn close(&mut self, tag: &(String, String)) -> Result<(), XmpError> {
        let Some(frame) = self.stack.pop() else {
            return Err(XmpError::Unbalanced {
                detail: format!("</{}> closes nothing", spelled(tag)),
            });
        };
        if frame.tag != *tag {
            return Err(XmpError::Unbalanced {
                detail: format!("<{}> is closed by </{}>", spelled(&frame.tag), spelled(tag)),
            });
        }
        self.bindings
            .truncate(self.bindings.len().saturating_sub(frame.bindings));
        if carries_stray_character_data(&frame) {
            if self.strays.len() < MAX_PROPERTIES {
                self.strays.push(spelled(&frame.tag));
            }
            self.stray_spans.extend_from_slice(&frame.text_spans);
        }

        let detailed = self.detailed;
        let text = trimmed(&frame.text);
        let decided = frame.qualified.or(frame.value);
        match frame.kind {
            Kind::Item {
                language,
                structured,
            } => {
                let detail = detailed
                    .then(|| settle(frame.detail, frame.fields, frame.opaque, structured, &text));
                // An array's items are strings here, so an item that is a structure or an array
                // is its own character content, which is none.
                let text = match decided {
                    Some(Value::Text(stated)) => stated,
                    _ => text,
                };
                self.push_item(language, text, detail)?;
            }
            Kind::Container { ordered } => {
                let value = array_of(ordered, frame.items);
                let items = frame.item_details;
                let detail = detailed.then(|| match ordered {
                    Container::Alt => Detail::Alt(items),
                    Container::Seq => {
                        Detail::Seq(items.into_iter().map(|(_, detail)| detail).collect())
                    }
                    Container::Bag => {
                        Detail::Bag(items.into_iter().map(|(_, detail)| detail).collect())
                    }
                });
                self.decide(value, detail);
            }
            Kind::Property { name, structured } => {
                let value = settled(decided, structured, &text);
                let prefix = frame.tag.0;
                let detail = detailed
                    .then(|| settle(frame.detail, frame.fields, frame.opaque, structured, &text));
                self.record(name, prefix, value, detail)?;
            }
            Kind::Field { name, structured } => {
                if name.namespace == RDF
                    && name.local == "value"
                    && let Some(qualifies) = self.stack.last_mut()
                {
                    qualifies.qualified = Some(settled(decided, structured, &text));
                }
                if detailed {
                    if self.fields >= MAX_PROPERTIES {
                        return Err(XmpError::TooMuch { what: "properties" });
                    }
                    let field = Property {
                        name,
                        prefix: frame.tag.0,
                        value: settle(frame.detail, frame.fields, frame.opaque, structured, &text),
                    };
                    if let Some(structure) = self.stack.last_mut() {
                        structure.fields.push(field);
                        self.fields = self.fields.saturating_add(1);
                    }
                }
            }
            // A nested description is the other spelling of a structured value, or of a qualified
            // one where it holds an `rdf:value`; an uninterpreted element under a value-holder is
            // one this reader does not read into. Without an `rdf:value` both make the value a
            // structure, which is the difference between a gap and a silence.
            Kind::Nested => {
                let detail = detailed.then_some(Detail::Structure(frame.fields));
                // not a repair: a description with no `rdf:value` is a structure.
                self.decide(decided.unwrap_or(Value::Structure), detail);
            }
            Kind::Uninterpreted => {
                if let Some(property) = self.stack.last_mut()
                    && matches!(
                        property.kind,
                        Kind::Property { .. } | Kind::Field { .. } | Kind::Item { .. }
                    )
                {
                    property.value = Some(Value::Structure);
                    property.opaque = true;
                }
            }
            Kind::Outside | Kind::Rdf | Kind::Description => {}
        }
        Ok(())
    }

    fn record(
        &mut self,
        name: Name,
        prefix: String,
        value: Value,
        detail: Option<Detail>,
    ) -> Result<(), XmpError> {
        if self.properties.len() >= MAX_PROPERTIES {
            return Err(XmpError::TooMuch { what: "properties" });
        }
        if let Some(detail) = detail {
            self.details.push(Property {
                name: name.clone(),
                prefix,
                value: detail,
            });
        }
        self.properties.push((name, value));
        Ok(())
    }

    /// Hands a closing child's value to the property, field or item that contains it.
    fn decide(&mut self, value: Value, detail: Option<Detail>) {
        if let Some(property) = self.stack.last_mut() {
            property.value = Some(value);
            if detail.is_some() {
                property.detail = detail;
            }
        }
    }

    /// Hands a closing `rdf:li`'s value to the container that holds it.
    fn push_item(
        &mut self,
        language: Option<String>,
        text: String,
        detail: Option<Detail>,
    ) -> Result<(), XmpError> {
        if let Some(container) = self.stack.last_mut() {
            if container.items.len() >= MAX_ITEMS {
                return Err(XmpError::TooMuch {
                    what: "array items",
                });
            }
            container.items.push((language.clone(), text));
            if let Some(detail) = detail {
                container.item_details.push((language, detail));
            }
        }
        Ok(())
    }

    /// Keeps one field of a structured value, against [`MAX_PROPERTIES`].
    fn keep_field(&mut self, fields: &mut Vec<Property>, field: Property) -> Result<(), XmpError> {
        if self.fields >= MAX_PROPERTIES {
            return Err(XmpError::TooMuch { what: "properties" });
        }
        self.fields = self.fields.saturating_add(1);
        fields.push(field);
        Ok(())
    }
}

/// A container's [`Value`]: its items in the order they closed, with their languages where the
/// container is one of alternatives.
fn array_of(ordered: Container, items: Vec<(Option<String>, String)>) -> Value {
    let texts = |items: Vec<(Option<String>, String)>| {
        items.into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    match ordered {
        Container::Alt => Value::Alt(items),
        Container::Seq => Value::Seq(texts(items)),
        Container::Bag => Value::Bag(texts(items)),
    }
}

/// What a property's or a field's [`Value`] is once its element has closed: what a child decided,
/// or a structure where the element said so, or its character content.
fn settled(decided: Option<Value>, structured: bool, text: &str) -> Value {
    // not a repair: the packet's own markup read as a structure or as text when nothing nested
    // settled it, which is the parse and no default.
    decided.unwrap_or_else(|| {
        if structured {
            Value::Structure
        } else {
            Value::Text(text.to_owned())
        }
    })
}

/// What a property, a field or an item's value is once its element has closed.
///
/// A child element that decided it wins; otherwise the element is a structure where it said so,
/// where it holds fields, or where something this reader does not interpret closed inside it, and
/// is its character content in every other case.
fn settle(
    decided: Option<Detail>,
    fields: Vec<Property>,
    opaque: bool,
    structured: bool,
    text: &str,
) -> Detail {
    // not a repair: the packet's own markup read as a structure or as text when nothing nested
    // settled it, which is the parse and no default.
    decided.unwrap_or_else(|| {
        if structured || opaque || !fields.is_empty() {
            Detail::Structure(fields)
        } else {
            Detail::Text(text.to_owned())
        }
    })
}

/// A resolved name from its two halves.
fn named(namespace: &str, local: &str) -> Name {
    Name {
        namespace: namespace.to_owned(),
        local: local.to_owned(),
    }
}

/// A tag as the file spelled it, for an error message.
fn spelled(tag: &(String, String)) -> String {
    if tag.0.is_empty() {
        tag.1.clone()
    } else {
        format!("{}:{}", tag.0, tag.1)
    }
}

/// Whether one element held character data ISO 16684-1 section 7.2 gives it no room for.
///
/// That subclause's last sentence confines non-white character data to the element content of
/// leaf elements standing for simple XMP values. Two of the three tests it needs are structural
/// and need no further clause: an element with a child element is not a leaf, and RDF's own
/// grammar elements stand for a description or one of clause 6.3.4's arrays rather than for a
/// simple value. The third is the packet's own declaration — section 7.6's
/// `rdf:parseType="Resource"` says the value is a structure before any child arrives.
///
/// **Two kinds are passed over deliberately**, and each would need a clause this project does not
/// hold to report: an element above the packet's `rdf:RDF`, whose subject is section 7.3, and one
/// whose content this reader does not interpret, which it therefore cannot call a leaf simple
/// value either. Under-reporting is the standing direction of error.
fn carries_stray_character_data(frame: &Frame) -> bool {
    if frame.text.chars().all(is_xml_white_space) {
        return false;
    }
    match &frame.kind {
        Kind::Outside | Kind::Uninterpreted => false,
        Kind::Rdf | Kind::Description | Kind::Nested | Kind::Container { .. } => true,
        Kind::Property { structured, .. }
        | Kind::Field { structured, .. }
        | Kind::Item { structured, .. } => *structured || frame.children > 0,
    }
}

/// White space as ISO 16684-1 clause 3 defines it: a space, a carriage return, a line feed or a
/// tab, and nothing else.
///
/// Narrower than [`str::trim`]'s Unicode notion on purpose — a no-break space is character data
/// that standard's own definition does not excuse, and trimming it away would lose the finding.
fn is_xml_white_space(character: char) -> bool {
    matches!(character, ' ' | '\r' | '\n' | '\t')
}

/// A simple property's text, with the white space a pretty-printer added taken off.
///
/// ISO 16684-1 section 7.4 makes an element's character content the value, and every XMP writer
/// indents. Trimming the outside and keeping the inside is what the Adobe toolkit does and what
/// a `<dc:title>\n  Report\n</dc:title>` plainly means; a value whose leading space matters
/// cannot be expressed either way, which is a property of the format rather than a choice here.
fn trimmed(text: &str) -> String {
    text.trim().to_owned()
}

/// Expands the entity references XML defines, appending to `out`, and answers whether one was
/// kept as written; for XMP, keeping one is the repair `model/xmp-reference-undefined`.
///
/// XML 1.0's reference expansion is written once, in the XML reader of `xfa-form`, the crate
/// below this one that the XFA packets' reader lives in (ADR 4277): the XMP, XFDF and rich-text
/// readers here and the XFA packets there read the same five entities and character references.
pub(crate) use xfa_form::xml::unescape_noting;

#[cfg(test)]
mod tests {
    use super::{
        DC, Detail, EXTENSION, Event, Form, Name, PDF, PropertyDescription, RDF, RESOURCE_EVENT,
        RequiredPrefix, Schema, SchemaDescription, Supplement, Value, ValueTypeDescription,
        WriteError, XMP, XMP_MM, Xmp, XmpError, describe, empty_packet, field_bag_as_seq, instant,
        one_item_bag_as_seq, packet, record, remove, remove_items, remove_stray_character_data,
        respell, restate, restate_array_items, restate_simple_value, spelled_date, supplement,
    };
    use super::{
        EXTENSION_FIELD, EXTENSION_PROPERTY, EXTENSION_SCHEMA, EXTENSION_TYPE, FieldDescription,
        describe_fields, restate_field_values,
    };

    /// A packet stating no property parses, states one `rdf:RDF`, and takes a description.
    ///
    /// What it is for is the metadata stream this tree cannot read, whose properties therefore
    /// cannot be carried across (`doc/adr/1245`): the stream stays in the file so that every
    /// reference to it resolves, and what it says is nothing rather than something invented.
    #[test]
    fn an_empty_packet_is_readable_and_still_takes_a_schema() {
        let bytes = empty_packet();
        assert_eq!(Xmp::parse(&bytes).expect("it parses").properties(), &[]);
        assert_eq!(Xmp::rdf_elements(&bytes).expect("it parses"), 1);

        let schema = Schema {
            namespace: "http://www.aiim.org/pdfa/ns/id/",
            prefix: "pdfaid",
            properties: &[("part", "2".to_owned())],
        };
        let restated = restate(&bytes, &["http://www.aiim.org/pdfa/ns/id/"], &schema)
            .expect("the identification schema goes into it");
        let read = Xmp::parse(&restated).expect("and the result parses");
        assert_eq!(read.properties().len(), 1, "{:?}", read.properties());
    }

    /// A container describes what its caller gave it, and the packet reads back as XMP.
    ///
    /// ISO 19005-2 section 6.6.2.3.3's Schema and Property value types, with the three prefixes
    /// its tables require declared on the description this writes.
    #[test]
    fn a_container_states_the_schema_and_its_properties_and_reads_back() {
        let properties = [PropertyDescription {
            name: "BatchNumber",
            value_type: "Text",
            category: "external",
            description: "described by the converter",
        }];
        let schemas = [SchemaDescription {
            name: "an extension schema",
            namespace: "http://acme.example/ns/1.0/",
            prefix: "acme",
            properties: &properties,
            value_types: &[],
        }];
        let written = describe(&empty_packet(), &schemas).expect("it is written");
        let read = Xmp::parse_detail(&written).expect("and the result parses");
        let container = read
            .iter()
            .find(|property| property.name.namespace == EXTENSION)
            .expect("the container property");
        assert_eq!(container.name.local, "schemas");
        assert_eq!(
            Xmp::rdf_elements(&written).expect("it parses"),
            1,
            "written into the packet's own rdf:RDF rather than beside it"
        );
    }

    /// A schema stating a custom value type carries it as Table 2's `pdfaSchema:valueType`, a
    /// sequence of Table 5 structures whose `pdfaType:field` holds Table 6's, and reads back.
    #[test]
    fn a_container_states_a_custom_value_type_and_its_fields_and_reads_back() {
        let properties = [PropertyDescription {
            name: "Groups",
            value_type: "Seq GroupsItem",
            category: "external",
            description: "described by the converter",
        }];
        let fields = [FieldDescription {
            type_name: "GroupsItem",
            type_namespace: "http://acme.example/g/",
            name: "groupName",
            value_type: "Text",
            description: "a field",
        }];
        let types = [ValueTypeDescription {
            name: "GroupsItem",
            namespace: "http://acme.example/g/",
            prefix: "acmeG",
            description: "named by the converter",
            fields: &fields,
        }];
        let schemas = [SchemaDescription {
            name: "an extension schema",
            namespace: "http://acme.example/ns/1.0/",
            prefix: "acme",
            properties: &properties,
            value_types: &types,
        }];
        let written = describe(&empty_packet(), &schemas).expect("it is written");
        let read = Xmp::parse_detail(&written).expect("and the result parses");
        let container = read
            .iter()
            .find(|property| property.name.namespace == EXTENSION)
            .expect("the container property");
        let schema = container
            .value
            .array()
            .and_then(<[Detail]>::first)
            .expect("one schema");
        let kind = schema
            .field(EXTENSION_SCHEMA, "valueType")
            .and_then(|field| field.value.array())
            .and_then(<[Detail]>::first)
            .expect("one value type");
        let text = |namespace: &str, local: &str| {
            kind.field(namespace, local)
                .and_then(|field| field.value.text())
                .map(str::to_owned)
        };
        assert_eq!(text(EXTENSION_TYPE, "type").as_deref(), Some("GroupsItem"));
        assert_eq!(text(EXTENSION_TYPE, "prefix").as_deref(), Some("acmeG"));
        let field_name = kind
            .field(EXTENSION_TYPE, "field")
            .and_then(|field| field.value.array())
            .and_then(<[Detail]>::first)
            .and_then(|field| field.field(EXTENSION_FIELD, "name"))
            .and_then(|name| name.value.text());
        assert_eq!(field_name, Some("groupName"));
    }

    /// ISO 19005-2 section 6.6.2.3.3's Table 3 namespace, and the prefix it requires.
    ///
    /// Here only as *a* namespace with a required prefix: nothing in this module knows what an
    /// extension schema container is.
    const SCHEMA: RequiredPrefix<'static> = RequiredPrefix {
        namespace: "http://www.aiim.org/pdfa/ns/schema#",
        prefix: "pdfaSchema",
    };

    /// One packet holding a description whose prefix for [`SCHEMA`] is the caller's to choose.
    fn container(prefix: &str, declared: &str) -> String {
        format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"{RDF}\">\
             <rdf:Description rdf:about=\"\" xmlns:{declared}=\"{}\">\
             <{prefix}:schema>Custom</{prefix}:schema>\
             </rdf:Description></rdf:RDF></x:xmpmeta>",
            SCHEMA.namespace
        )
    }

    #[test]
    fn a_name_spelled_with_another_prefix_is_respelled_declaration_and_all() {
        let packet = container("nonpdfaSchema", "nonpdfaSchema");
        let out = respell(packet.as_bytes(), &[SCHEMA]).expect("a packet this writer can edit");
        let out = String::from_utf8(out).expect("still UTF-8");
        assert!(out.contains("xmlns:pdfaSchema="), "{out}");
        assert!(
            out.contains("<pdfaSchema:schema>Custom</pdfaSchema:schema>"),
            "{out}"
        );
        assert!(!out.contains("nonpdfaSchema"), "{out}");
        // The reader agrees the name still resolves to the same namespace and local name.
        let read = Xmp::parse_detail(out.as_bytes()).expect("the respelled packet parses");
        assert_eq!(read.len(), 1);
        assert_eq!(read[0].name.namespace, SCHEMA.namespace);
        assert_eq!(read[0].name.local, "schema");
        assert_eq!(read[0].prefix, "pdfaSchema");
    }

    /// Trap 13's control: an instrument that answers for a packet it must not touch.
    #[test]
    fn a_packet_already_spelling_it_correctly_is_returned_byte_for_byte() {
        let packet = container("pdfaSchema", "pdfaSchema");
        let out = respell(packet.as_bytes(), &[SCHEMA]).expect("a packet this writer can edit");
        assert_eq!(out, packet.as_bytes());
    }

    #[test]
    fn a_required_prefix_already_meaning_something_else_refuses() {
        // The packet binds `pdfaSchema` to somebody else's namespace and uses another prefix for
        // the required one; taking the prefix over would change what the first name means.
        let packet = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"{RDF}\">\
             <rdf:Description rdf:about=\"\" xmlns:pdfaSchema=\"http://example.invalid/other#\" \
             xmlns:other=\"{}\">\
             <other:schema>Custom</other:schema>\
             </rdf:Description></rdf:RDF></x:xmpmeta>",
            SCHEMA.namespace
        );
        assert!(matches!(
            respell(packet.as_bytes(), &[SCHEMA]),
            Err(WriteError::PrefixMeansSomethingElse { .. })
        ));
    }

    #[test]
    fn a_required_namespace_carried_by_a_default_declaration_refuses() {
        let packet = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"{RDF}\">\
             <rdf:Description rdf:about=\"\">\
             <schema xmlns=\"{}\">Custom</schema>\
             </rdf:Description></rdf:RDF></x:xmpmeta>",
            SCHEMA.namespace
        );
        assert!(matches!(
            respell(packet.as_bytes(), &[SCHEMA]),
            Err(WriteError::PrefixMeansSomethingElse { .. })
        ));
    }

    #[test]
    fn a_prefix_rebound_deeper_keeps_what_it_means_there() {
        // The outer prefix is the required namespace's; the same spelling is rebound inside to
        // another namespace, and the name under it must not move.
        let packet = format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"{RDF}\">\
             <rdf:Description rdf:about=\"\" xmlns:p=\"{}\">\
             <p:schema>Custom</p:schema>\
             <rdf:Description xmlns:p=\"http://example.invalid/other#\"><p:schema>Other</p:schema>\
             </rdf:Description>\
             </rdf:Description></rdf:RDF></x:xmpmeta>",
            SCHEMA.namespace
        );
        let out = respell(packet.as_bytes(), &[SCHEMA]).expect("a packet this writer can edit");
        let out = String::from_utf8(out).expect("still UTF-8");
        assert!(
            out.contains("<pdfaSchema:schema>Custom</pdfaSchema:schema>"),
            "{out}"
        );
        assert!(out.contains("<p:schema>Other</p:schema>"), "{out}");
        assert!(
            out.contains("xmlns:p=\"http://example.invalid/other#\""),
            "{out}"
        );
    }

    /// The identification namespace, spelled as ISO 19005-4 section 6.7.3 prints it. Used here
    /// only as *a* namespace to restate: nothing in this module knows what PDF/A is.
    const IDENTIFICATION: &str = "https://www.aiim.org/pdfa/ns/id/";
    /// The same namespace with the scheme ISO 19005-2 section 6.6.4 prints, which is why
    /// [`restate`] takes a list.
    const OLD_IDENTIFICATION: &str = "http://www.aiim.org/pdfa/ns/id/";

    /// The schema the tests below write.
    fn identification(part: &str) -> Vec<(&'static str, String)> {
        vec![("part", part.to_owned()), ("rev", "2020".to_owned())]
    }

    /// The event the tests below record.
    const CONVERTED: Event<'static> = Event {
        action: "converted",
        parameters: "a DeviceN DefaultCMYK stating ISO 32000-2 10.4.2.5's transform",
        when: "2026-09-10T11:22:33Z",
    };

    /// The three fields of the one entry a packet's history holds, in that entry's order.
    fn recorded(bytes: &[u8]) -> Vec<Vec<(String, String)>> {
        let properties = Xmp::parse_detail(bytes).expect("the packet parses");
        let mut out = Vec::new();
        for property in &properties {
            if property.name.namespace != XMP_MM || property.name.local != "History" {
                continue;
            }
            for entry in property.value.array().unwrap_or_default() {
                out.push(
                    entry
                        .fields()
                        .unwrap_or_default()
                        .iter()
                        .map(|field| {
                            (
                                field.name.local.clone(),
                                field.value.text().unwrap_or_default().to_owned(),
                            )
                        })
                        .collect(),
                );
            }
        }
        out
    }

    #[test]
    fn a_packet_with_no_history_gains_one_holding_the_event() {
        let before = packet(&Schema {
            namespace: IDENTIFICATION,
            prefix: "pdfaid",
            properties: &identification("2"),
        });
        let after = record(&before, &CONVERTED).expect("a packet this module wrote takes an event");
        let entries = recorded(&after);
        assert_eq!(entries.len(), 1, "one entry: {entries:?}");
        assert_eq!(
            entries[0],
            vec![
                ("action".to_owned(), CONVERTED.action.to_owned()),
                ("parameters".to_owned(), CONVERTED.parameters.to_owned()),
                ("when".to_owned(), CONVERTED.when.to_owned()),
            ]
        );
        // The identification schema the packet already stated is untouched by the recording.
        let read = Xmp::parse(&after).expect("the packet parses");
        assert_eq!(read.text(IDENTIFICATION, "part"), Some("2"));
        assert_eq!(Xmp::rdf_elements(&after), Ok(1));
        let fields = Xmp::parse_detail(&after).expect("the packet parses");
        assert!(
            fields.iter().any(|property| property
                .value
                .array()
                .and_then(|items| items.first())
                .and_then(|entry| entry.field(RESOURCE_EVENT, "when"))
                .is_some()),
            "the fields are in the ResourceEvent namespace"
        );
    }

    /// ISO 19005-2 section 6.6.5's whole point: a history is the record of what happened before,
    /// so an event is appended to it and the producer's entries stay where they were.
    #[test]
    fn an_event_is_appended_after_the_entries_a_producer_wrote() {
        let before = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"
 xmlns:stEvt="http://ns.adobe.com/xap/1.0/sType/ResourceEvent#">
<xmpMM:History><rdf:Seq>
<rdf:li rdf:parseType="Resource">
<stEvt:action>created</stEvt:action>
<stEvt:parameters>by hand</stEvt:parameters>
<stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when>
</rdf:li>
</rdf:Seq></xmpMM:History>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
        let after = record(before, &CONVERTED).expect("a history takes another entry");
        let entries = recorded(&after);
        assert_eq!(entries.len(), 2, "both entries: {entries:?}");
        assert_eq!(entries[0][0].1, "created", "the producer's entry is first");
        assert_eq!(entries[1][0].1, "converted", "and ours is after it");
        assert!(
            String::from_utf8_lossy(&after).contains("2016-04-05T13:19:21+01:00"),
            "the producer's own bytes cross unchanged"
        );
    }

    /// A packet stating two histories is one this writer cannot append to without choosing which,
    /// and choosing would be inventing where the event belongs.
    #[test]
    fn a_packet_stating_two_histories_is_refused_rather_than_edited() {
        let before = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/">
<xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>
</rdf:Description>
<rdf:Description rdf:about="" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/">
<xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
        assert_eq!(
            record(before, &CONVERTED),
            Err(WriteError::NoPlaceForAnEvent { found: 2 })
        );
    }

    /// The `when` field's form, at four instants the calendar's own rules pick out.
    #[test]
    fn an_instant_is_the_utc_calendar_date_of_the_seconds_since_the_epoch() {
        let at = |seconds| {
            instant(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .expect("an instant after the epoch")
        };
        assert_eq!(at(0), "1970-01-01T00:00:00Z");
        // 2000-02-29, the leap day the four-hundred-year rule keeps.
        assert_eq!(at(951_782_400), "2000-02-29T00:00:00Z");
        // 2100 is a century that is not a leap year, so February ends on the 28th: the
        // hundred-year rule takes that leap day away where the four-year rule would give it.
        assert_eq!(at(4_107_542_399), "2100-02-28T23:59:59Z");
        assert_eq!(at(1_767_225_599), "2025-12-31T23:59:59Z");
        assert_eq!(
            instant(std::time::UNIX_EPOCH - std::time::Duration::from_secs(1)),
            None,
            "a clock reporting a time before the epoch is one nothing here writes a date from"
        );
    }

    #[test]
    fn a_fresh_packet_states_the_schema_and_reads_back() {
        let properties = identification("4");
        let written = packet(&Schema {
            namespace: IDENTIFICATION,
            prefix: "pdfaid",
            properties: &properties,
        });
        let read = Xmp::parse(&written).expect("the packet this module wrote parses");
        assert_eq!(read.text(IDENTIFICATION, "part"), Some("4"));
        assert_eq!(read.text(IDENTIFICATION, "rev"), Some("2020"));
        assert_eq!(
            Xmp::rdf_elements(&written),
            Ok(1),
            "one rdf:RDF element, which is what ISO 19005 requires of a packet"
        );
    }

    #[test]
    fn restating_replaces_the_schema_and_leaves_every_other_property_alone() {
        let before = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
 xmlns:pdfaid="http://www.aiim.org/pdfa/ns/id/" pdfaid:conformance="B">
<pdf:Producer>Somebody's exporter</pdf:Producer>
<pdfaid:part>2</pdfaid:part>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
        let properties = identification("4");
        let after = restate(
            before,
            &[IDENTIFICATION, OLD_IDENTIFICATION],
            &Schema {
                namespace: IDENTIFICATION,
                prefix: "pdfaid",
                properties: &properties,
            },
        )
        .expect("a packet this writer can edit");
        let read = Xmp::parse(&after).expect("the edited packet parses");
        assert_eq!(
            read.text(PDF, "Producer"),
            Some("Somebody's exporter"),
            "the producer's own property crosses untouched"
        );
        assert_eq!(
            read.text(IDENTIFICATION, "part"),
            Some("4"),
            "the new claim"
        );
        assert_eq!(
            read.text(OLD_IDENTIFICATION, "conformance"),
            None,
            "the attribute spelling of the old claim is gone with the element spelling"
        );
        assert_eq!(read.text(IDENTIFICATION, "rev"), Some("2020"));
        assert!(
            String::from_utf8_lossy(&after).contains("<?xpacket end=\"w\"?>"),
            "the wrapper is the producer's, byte for byte"
        );
    }

    /// A packet stating a property twice — once as an element and once as an attribute — and a
    /// field of a structured value that shares one of their local names.
    const TWO_SPELLINGS: &[u8] = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
 xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/" pdf:Keywords="one two">
<pdf:Producer>Somebody's exporter</pdf:Producer>
<xmpMM:History><rdf:Seq><rdf:li rdf:parseType="Resource">
<pdf:Producer>a field that is not a property</pdf:Producer>
</rdf:li></rdf:Seq></xmpMM:History>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;

    #[test]
    fn a_named_property_goes_in_both_its_spellings_and_a_field_of_that_name_stays() {
        let after = remove(
            TWO_SPELLINGS,
            &[
                Name {
                    namespace: PDF.to_owned(),
                    local: "Producer".to_owned(),
                },
                Name {
                    namespace: PDF.to_owned(),
                    local: "Keywords".to_owned(),
                },
            ],
        )
        .expect("a packet this writer can edit");
        let read = Xmp::parse(&after).expect("the edited packet parses");
        assert_eq!(
            read.text(PDF, "Producer"),
            None,
            "the element spelling is cut"
        );
        assert_eq!(
            read.text(PDF, "Keywords"),
            None,
            "and so is the attribute spelling of a simple value"
        );
        let history = recorded(&after);
        assert_eq!(
            history.len(),
            1,
            "the history entry stays: a field of a structured value is not a property of the \
             packet, whatever it is called"
        );
        assert!(
            String::from_utf8_lossy(&after).contains("a field that is not a property"),
            "and neither is its value"
        );
    }

    /// A bag of three structured items, and a sequence of the same name nested inside the first
    /// of them, which is a field of that item rather than the property.
    const THREE_ITEMS: &[u8] = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:subject><rdf:Bag>
<rdf:li rdf:parseType="Resource"><dc:subject><rdf:Bag><rdf:li>inner</rdf:li></rdf:Bag></dc:subject></rdf:li>
<rdf:li>second</rdf:li>
<rdf:li>third</rdf:li>
</rdf:Bag></dc:subject>
</rdf:Description>
</rdf:RDF>"#;

    #[test]
    fn an_item_goes_by_its_position_and_its_neighbours_and_their_fields_stay() {
        let subject = Name {
            namespace: DC.to_owned(),
            local: "subject".to_owned(),
        };
        let after = remove_items(THREE_ITEMS, &subject, &[1]).expect("a packet this writer edits");
        let text = String::from_utf8_lossy(&after);
        assert!(
            !text.contains("second"),
            "the item at position 1 is cut: {text}"
        );
        assert!(text.contains("third"), "the one after it stays: {text}");
        assert!(
            text.contains("inner"),
            "and the first, whose own field of the same name is no item of the property: {text}"
        );
        let all = remove_items(THREE_ITEMS, &subject, &[0, 1, 2]).expect("editable");
        let text = String::from_utf8_lossy(&all);
        assert!(
            text.contains("<dc:subject><rdf:Bag>") && !text.contains("rdf:li"),
            "every item cut leaves the property as an empty bag: {text}"
        );
        assert_eq!(
            remove_items(THREE_ITEMS, &subject, &[3]).expect("editable"),
            THREE_ITEMS,
            "a position past the last item cuts nothing"
        );
    }

    /// ADR 8501: `xmpMM:History`'s items are cut by position like any other property's, although
    /// the history is the one property `record` keeps a landmark of its own for.
    #[test]
    fn a_history_entry_goes_by_its_position_and_the_others_stay() {
        let packet = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/" xmlns:stEvt="http://ns.adobe.com/xap/1.0/sType/ResourceEvent#">
<xmpMM:History><rdf:Seq>
<rdf:li rdf:parseType="Resource"><stEvt:action>created</stEvt:action></rdf:li>
<rdf:li rdf:parseType="Resource"><stEvt:action>saved</stEvt:action></rdf:li>
</rdf:Seq></xmpMM:History>
</rdf:Description>
</rdf:RDF>"#;
        let history = Name {
            namespace: XMP_MM.to_owned(),
            local: "History".to_owned(),
        };
        let after = remove_items(packet, &history, &[0]).expect("a packet this writer edits");
        let text = String::from_utf8_lossy(&after);
        assert!(
            !text.contains("created"),
            "the entry at position 0 is cut: {text}"
        );
        assert!(text.contains("saved"), "the one after it stays: {text}");
    }

    /// ADR 4610: an unordered array of one item is renamed an ordered one in both its tags, under
    /// whatever prefix the packet binds the RDF namespace to; one of two items, a nested array of
    /// the same name and another property are left byte for byte.
    #[test]
    fn an_unordered_array_of_one_is_restated_as_ordered_and_nothing_else_moves() {
        let creator = Name {
            namespace: DC.to_owned(),
            local: "creator".to_owned(),
        };
        let one: &[u8] = br#"<r:RDF xmlns:r="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<r:Description r:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:creator><r:Bag><r:li>Ada Writer</r:li></r:Bag></dc:creator>
<dc:subject><r:Bag><r:li>kept</r:li></r:Bag></dc:subject>
</r:Description>
</r:RDF>"#;
        let after = one_item_bag_as_seq(one, &creator).expect("a packet this writer edits");
        let text = String::from_utf8_lossy(&after);
        assert!(
            text.contains("<dc:creator><r:Seq><r:li>Ada Writer</r:li></r:Seq></dc:creator>"),
            "{text}"
        );
        assert!(
            text.contains("<dc:subject><r:Bag><r:li>kept</r:li></r:Bag></dc:subject>"),
            "another property stays: {text}"
        );
        assert_eq!(after.len(), one.len(), "two names of three letters each");
        let subject = Name {
            namespace: DC.to_owned(),
            local: "subject".to_owned(),
        };
        assert_eq!(
            one_item_bag_as_seq(THREE_ITEMS, &subject).expect("editable"),
            THREE_ITEMS,
            "three items have no order of their own, and the one-item bag inside the first is a \
             field of that item rather than the property"
        );
    }

    /// ADR 4717: a simple value is restated where it is written, in either of section 7.5's
    /// spellings; the same local name in another namespace, a value the closure declines, and a
    /// value written with a reference are left byte for byte.
    #[test]
    fn a_simple_value_is_restated_in_either_spelling_and_nothing_else_moves() {
        let modify = Name {
            namespace: XMP.to_owned(),
            local: "ModifyDate".to_owned(),
        };
        let packet: &[u8] = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:o="urn:other">
<xmp:ModifyDate>2025-01-15T02:23:57+0100</xmp:ModifyDate>
<o:ModifyDate>2025-01-15T02:23:57+0100</o:ModifyDate>
</rdf:Description>
<rdf:Description rdf:about="" xmlns:x2="http://ns.adobe.com/xap/1.0/" x2:ModifyDate="2025-01-16T00:00:00+0100"/>
<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/">
<xmp:ModifyDate>2025&#45;01-17T00:00:00+0100</xmp:ModifyDate>
</rdf:Description>
</rdf:RDF>"#;
        let colon = |value: &str| value.strip_suffix("00").map(|head| format!("{head}:00"));
        let after =
            restate_simple_value(packet, &modify, colon).expect("a packet this writer edits");
        let text = String::from_utf8_lossy(&after);
        assert!(
            text.contains("<xmp:ModifyDate>2025-01-15T02:23:57+01:00</xmp:ModifyDate>"),
            "{text}"
        );
        assert!(
            text.contains(r#"x2:ModifyDate="2025-01-16T00:00:00+01:00""#),
            "the attribute spelling, under another prefix for the same namespace: {text}"
        );
        assert!(
            text.contains("<o:ModifyDate>2025-01-15T02:23:57+0100</o:ModifyDate>"),
            "another namespace's property of the same local name stays: {text}"
        );
        assert!(
            text.contains("2025&#45;01-17T00:00:00+0100"),
            "a value written with a reference is not offered: {text}"
        );
        assert_eq!(
            restate_simple_value(packet, &modify, |_| None).expect("editable"),
            packet,
            "a value the closure declines is left as it was"
        );
    }

    /// ADR 6374: an item of a property's array is restated where it is written; the property's
    /// text outside its array, an item of another property's array, an item the closure declines
    /// and an item written with a reference are left byte for byte.
    #[test]
    fn an_array_item_is_restated_and_nothing_else_moves() {
        let bits = Name {
            namespace: "http://ns.adobe.com/tiff/1.0/".to_owned(),
            local: "BitsPerSample".to_owned(),
        };
        let packet: &[u8] = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:tiff="http://ns.adobe.com/tiff/1.0/">
<tiff:BitsPerSample> <rdf:Seq> <rdf:li>8</rdf:li> <rdf:li>8.0</rdf:li> <rdf:li>16&#46;0</rdf:li> </rdf:Seq> </tiff:BitsPerSample>
<tiff:YCbCrSubSampling> <rdf:Seq> <rdf:li>2.0</rdf:li> </rdf:Seq> </tiff:YCbCrSubSampling>
</rdf:Description>
</rdf:RDF>"#;
        let whole = |value: &str| value.strip_suffix(".0").map(str::to_owned);
        let after = restate_array_items(packet, &bits, whole).expect("a packet this writer edits");
        let expected = String::from_utf8_lossy(packet).replacen(
            "<rdf:li>8.0</rdf:li>",
            "<rdf:li>8</rdf:li>",
            1,
        );
        assert_eq!(String::from_utf8_lossy(&after), expected);
        assert_eq!(
            restate_array_items(packet, &bits, |_| None).expect("editable"),
            packet,
            "an item the closure declines is left as it was"
        );
    }

    /// ADR 4813: a structure's field is restated at any depth in either of section 7.6's
    /// spellings; a field of another namespace, an element holding elements, and a value written
    /// with a reference are left byte for byte.
    #[test]
    fn a_field_is_restated_at_any_depth_in_either_spelling_and_nothing_else_moves() {
        let category = Name {
            namespace: EXTENSION_PROPERTY.to_owned(),
            local: "category".to_owned(),
        };
        let packet: &[u8] = br#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:pdfaProperty="http://www.aiim.org/pdfa/ns/property#" xmlns:o="urn:other">
<o:list><rdf:Seq>
<rdf:li rdf:parseType="Resource"><pdfaProperty:category>Internal</pdfaProperty:category></rdf:li>
<rdf:li pdfaProperty:category="EXTERNAL"/>
<rdf:li rdf:parseType="Resource"><o:category>Internal</o:category></rdf:li>
<rdf:li rdf:parseType="Resource"><pdfaProperty:category>Intern&#97;l</pdfaProperty:category></rdf:li>
<rdf:li rdf:parseType="Resource"><pdfaProperty:category><rdf:Bag/></pdfaProperty:category></rdf:li>
</rdf:Seq></o:list>
</rdf:Description>
</rdf:RDF>"#;
        let lower = |value: &str| {
            let folded = value.to_ascii_lowercase();
            (folded != value).then_some(folded)
        };
        let after = restate_field_values(packet, &category, lower).expect("editable");
        let text = String::from_utf8_lossy(&after);
        assert!(
            text.contains("<pdfaProperty:category>internal</pdfaProperty:category>"),
            "{text}"
        );
        assert!(
            text.contains(r#"pdfaProperty:category="external""#),
            "the attribute spelling on an array item: {text}"
        );
        assert!(
            text.contains("<o:category>Internal</o:category>"),
            "another namespace's field of the same local name stays: {text}"
        );
        assert!(
            text.contains("Intern&#97;l"),
            "a value written with a reference is not offered: {text}"
        );
        assert_eq!(
            restate_field_values(packet, &category, |_| None).expect("editable"),
            packet,
            "a value the closure declines is left as it was"
        );
    }

    #[test]
    fn a_property_no_packet_states_leaves_every_byte_alone() {
        let after = remove(
            TWO_SPELLINGS,
            &[Name {
                namespace: DC.to_owned(),
                local: "title".to_owned(),
            }],
        )
        .expect("a packet this writer can edit");
        assert_eq!(
            after, TWO_SPELLINGS,
            "nothing named, nothing cut, and no byte rewritten on the way through"
        );
    }

    #[test]
    fn a_packet_whose_tags_do_not_nest_is_refused_rather_than_cut() {
        assert!(matches!(
            remove(
                b"<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                  <a></b></rdf:RDF>",
                &[]
            ),
            Err(WriteError::Malformed { .. })
        ));
    }

    #[test]
    fn a_packet_with_no_place_for_a_description_is_refused_rather_than_replaced() {
        assert_eq!(
            restate(
                b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>",
                &[IDENTIFICATION],
                &Schema {
                    namespace: IDENTIFICATION,
                    prefix: "pdfaid",
                    properties: &[],
                },
            ),
            Err(WriteError::NoPlaceForADescription { found: 0 })
        );
    }

    #[test]
    fn a_packet_whose_tags_do_not_match_is_refused_rather_than_edited() {
        let broken =
            b"<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><a></b></rdf:RDF>";
        assert!(
            matches!(
                restate(
                    broken,
                    &[IDENTIFICATION],
                    &Schema {
                        namespace: IDENTIFICATION,
                        prefix: "pdfaid",
                        properties: &[],
                    },
                ),
                Err(WriteError::Malformed { .. })
            ),
            "a span in a packet whose tags do not nest is not a span this writer trusts"
        );
    }

    #[test]
    fn a_value_carrying_markup_is_escaped() {
        let properties = vec![("part", "4 < 5 & true".to_owned())];
        let written = packet(&Schema {
            namespace: IDENTIFICATION,
            prefix: "pdfaid",
            properties: &properties,
        });
        let read = Xmp::parse(&written).expect("the packet parses");
        assert_eq!(read.text(IDENTIFICATION, "part"), Some("4 < 5 & true"));
    }

    /// A packet in the shape Adobe's own writer produces, with all three property spellings.
    const PACKET: &str = r#"<?xpacket begin="﻿" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
      xmlns:dc="http://purl.org/dc/elements/1.1/"
      xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
      xmlns:xmp="http://ns.adobe.com/xap/1.0/"
      pdf:Producer="An exporter"
      xmp:CreateDate="2014-03-14T12:42:11+01:00">
   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Annual &amp; final report</rdf:li>
     <rdf:li xml:lang="de-DE">Jahresbericht</rdf:li>
    </rdf:Alt>
   </dc:title>
   <dc:creator><rdf:Seq><rdf:li>John Doe</rdf:li><rdf:li>Jane Roe</rdf:li></rdf:Seq></dc:creator>
   <pdf:Keywords>annual, report</pdf:Keywords>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;

    /// The three spellings ISO 16684-1 gives a property, and the two §12.2 and Table 349 name.
    #[test]
    fn a_packet_states_its_properties_in_three_shapes_and_all_three_are_read() {
        let xmp = Xmp::parse(PACKET.as_bytes()).expect("the fixture is well-formed XMP");

        // The attribute spelling, §7.5.
        assert_eq!(xmp.producer(), Some("An exporter"));
        assert_eq!(xmp.created(), Some("2014-03-14T12:42:11+01:00"));
        // The element spelling.
        assert_eq!(xmp.keywords(), Some("annual, report"));
        // A language alternative, whose default is `x-default` and not its first item (ISO
        // 16684-1 section 8.2.2.4) — and whose `&amp;` is expanded, because the tokenizer
        // expands nothing.
        assert_eq!(xmp.title(), Some("Annual & final report"));
        assert_eq!(xmp.text_in(DC, "title", "de-DE"), Some("Jahresbericht"));
        assert_eq!(xmp.text_in(DC, "title", "fr-FR"), None);
        // An ordered array, which is §14.3.1's whole argument for the stream over the
        // dictionary: "a document's authors can be represented as a list".
        assert_eq!(
            xmp.authors(),
            Some(["John Doe".to_owned(), "Jane Roe".to_owned()].as_slice())
        );
        assert!(!xmp.is_empty());
    }

    /// A prefix is not a name: the same packet with every prefix renamed reads the same.
    #[test]
    fn a_property_is_its_namespace_uri_and_not_the_prefix_a_file_chose() {
        let renamed = PACKET
            .replace("rdf:", "r:")
            .replace("xmlns:rdf=", "xmlns:r=")
            .replace("dc:", "DublinCore:")
            .replace("xmlns:dc=", "xmlns:DublinCore=")
            .replace("pdf:", "p:")
            .replace("xmlns:pdf=", "xmlns:p=");
        let xmp = Xmp::parse(renamed.as_bytes()).expect("renaming prefixes changes no name");
        assert_eq!(xmp.title(), Some("Annual & final report"));
        assert_eq!(xmp.producer(), Some("An exporter"));
        assert_eq!(xmp.keywords(), Some("annual, report"));
    }

    /// ISO 16684-1 section 7.6's structured value is reported as present and uninterpreted, which
    /// is the whole difference between a gap and a silence.
    #[test]
    fn a_structured_value_is_recorded_rather_than_mistaken_for_text() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:xmpTPg="http://ns.adobe.com/xap/1.0/t/pg/"
                                        xmlns:stDim="http://ns.adobe.com/xap/1.0/sType/Dimensions#">
            <xmpTPg:MaxPageSize>
              <rdf:Description stDim:w="595" stDim:h="842" stDim:unit="Points"/>
            </xmpTPg:MaxPageSize>
          </rdf:Description>
        </rdf:RDF>"#;
        let xmp = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(
            xmp.value("http://ns.adobe.com/xap/1.0/t/pg/", "MaxPageSize"),
            Some(&Value::Structure),
            "the property is present; its value is not interpreted"
        );
        assert_eq!(
            xmp.text("http://ns.adobe.com/xap/1.0/t/pg/", "MaxPageSize"),
            None,
            "and a structure has no single string to show"
        );
    }

    /// The two attacks XML is famous for, and what makes each inert here.
    #[test]
    fn neither_an_entity_bomb_nor_an_external_entity_does_anything() {
        // The billion laughs. Nothing substitutes a declared entity, so `&lol9;` stays as the
        // eight bytes a producer wrote and the packet costs its own length.
        let bomb = r#"<?xml version="1.0"?>
        <!DOCTYPE lolz [
          <!ENTITY lol "lol">
          <!ENTITY lol1 "&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;&lol;">
          <!ENTITY lol2 "&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;&lol1;">
        ]>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/">
            <pdf:Producer>&lol2;</pdf:Producer>
          </rdf:Description>
        </rdf:RDF>"#;
        let xmp = Xmp::parse(bomb.as_bytes()).expect("a DTD is tokenised and dropped");
        assert_eq!(
            xmp.producer(),
            Some("&lol2;"),
            "an undefined reference is kept verbatim rather than expanded or deleted"
        );

        // The external entity. `SYSTEM` names a file; nothing here opens one, and the reference
        // to it is text like any other.
        let external = r#"<?xml version="1.0"?>
        <!DOCTYPE r [ <!ENTITY xxe SYSTEM "file:///etc/passwd"> ]>
        <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/">
            <pdf:Producer>&xxe;</pdf:Producer>
          </rdf:Description>
        </rdf:RDF>"#;
        let xmp = Xmp::parse(external.as_bytes()).expect("an external identifier is inert");
        assert_eq!(xmp.producer(), Some("&xxe;"));
    }

    /// Every budget refuses rather than allocating, and the refusal names which one.
    #[test]
    fn the_four_budgets_refuse_and_say_which() {
        let deep = format!(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">{}{}</rdf:RDF>",
            "<a>".repeat(200),
            "</a>".repeat(200)
        );
        assert_eq!(
            Xmp::parse(deep.as_bytes()),
            Err(XmpError::TooMuch {
                what: "nesting depth"
            })
        );

        assert!(matches!(
            Xmp::parse(&vec![b' '; (8 << 20) + 1]),
            Err(XmpError::TooLarge { .. })
        ));

        // Not text in any of the three encodings the clause permits.
        assert_eq!(Xmp::parse(&[0xC3, 0x28]), Err(XmpError::NotText));

        // Malformed XML is a report and not a panic — and the two shapes it takes are two
        // different readers noticing. A tag whose *syntax* is wrong is the tokenizer's finding;
        // a tag that closes the wrong element is this module's, because `xmlparser` checks
        // tokens and never builds a tree.
        assert!(matches!(
            Xmp::parse(b"<rdf:RDF <"),
            Err(XmpError::Malformed { .. })
        ));
        assert!(matches!(
            Xmp::parse(b"<rdf:RDF><unclosed>"),
            Err(XmpError::Unbalanced { .. })
        ));
        assert!(matches!(
            Xmp::parse(b"<a></b>"),
            Err(XmpError::Unbalanced { .. })
        ));
    }

    /// UTF-16 is one of the three encodings ISO 16684-1 section 7.1 names, leaving the choice
    /// among them to other standards, so it is read.
    #[test]
    fn the_other_encodings_the_clause_permits_are_decoded_rather_than_refused() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
                           pdf:Producer="Ünicode"/></rdf:RDF>"#;
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in packet.encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(
            Xmp::parse(&utf16).expect("UTF-16 is text").producer(),
            Some("Ünicode")
        );

        let mut utf32 = vec![0x00, 0x00, 0xFE, 0xFF];
        for character in packet.chars() {
            utf32.extend_from_slice(&(character as u32).to_be_bytes());
        }
        assert_eq!(
            Xmp::parse(&utf32).expect("UTF-32 is text").producer(),
            Some("Ünicode")
        );
    }

    /// A packet stating nothing this reader understands is empty rather than an error, and a
    /// property stated twice keeps both — which is why the store is a list.
    #[test]
    fn a_property_stated_twice_keeps_both_statements() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
                                 xmlns:pdf="http://ns.adobe.com/pdf/1.3/">
          <rdf:Description rdf:about="" pdf:Producer="First"/>
          <rdf:Description rdf:about="" pdf:Producer="Second"/>
        </rdf:RDF>"#;
        let xmp = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(xmp.properties().len(), 2);
        assert_eq!(
            xmp.producer(),
            Some("First"),
            "lookup answers with the first statement, and the second is not lost"
        );

        assert!(
            Xmp::parse(b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>")
                .expect("well-formed")
                .is_empty()
        );
    }

    /// ISO 16684-1 section 7.8 writes a value with a qualifier other than `xml:lang` as a
    /// description whose `rdf:value` is the value, in each of the three spellings a structure has,
    /// so the value read is that one. A description without one stays a structure.
    #[test]
    fn a_qualified_value_is_the_value_its_rdf_value_states() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"
              xmlns:q="urn:q">
            <dc:creator>
              <rdf:Seq>
                <rdf:li rdf:parseType="Resource">
                  <rdf:value>Ada</rdf:value>
                  <q:role>editor</q:role>
                </rdf:li>
                <rdf:li>
                  <rdf:Description>
                    <q:role>author</q:role>
                    <rdf:value>Grace</rdf:value>
                  </rdf:Description>
                </rdf:li>
                <rdf:li q:role="author" rdf:value="Edsger"/>
                <rdf:li>Barbara</rdf:li>
              </rdf:Seq>
            </dc:creator>
            <dc:source rdf:parseType="Resource">
              <rdf:value>a book</rdf:value>
              <q:edition>2</q:edition>
            </dc:source>
            <dc:relation rdf:parseType="Resource">
              <q:edition>2</q:edition>
            </dc:relation>
          </rdf:Description>
        </rdf:RDF>"#;
        let read = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(
            read.authors(),
            Some(&["Ada", "Grace", "Edsger", "Barbara"].map(str::to_owned)[..])
        );
        assert_eq!(read.text(DC, "source"), Some("a book"));
        assert_eq!(read.value(DC, "relation"), Some(&Value::Structure));
    }

    /// The nested reading keeps what the flat one drops, and the flat one is unchanged by it.
    ///
    /// The packet is ISO 19005-2 section 6.6.2.3.3's extension schema container in miniature: a bag
    /// whose items are structures, one of whose fields is a sequence of structures. Nothing but
    /// [`Xmp::parse_detail`] can see past the outermost of those.
    #[test]
    fn a_structure_is_read_to_its_fields_when_a_caller_asks_for_them() {
        const EXTENSION: &str = "http://www.aiim.org/pdfa/ns/extension/";
        const SCHEMA: &str = "http://www.aiim.org/pdfa/ns/schema#";
        const PROPERTY: &str = "http://www.aiim.org/pdfa/ns/property#";
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about=""
              xmlns:pdfaExtension="http://www.aiim.org/pdfa/ns/extension/"
              xmlns:pdfaSchema="http://www.aiim.org/pdfa/ns/schema#"
              xmlns:pdfaProperty="http://www.aiim.org/pdfa/ns/property#">
            <pdfaExtension:schemas>
              <rdf:Bag>
                <rdf:li rdf:parseType="Resource">
                  <pdfaSchema:namespaceURI>http://example.test/ns/</pdfaSchema:namespaceURI>
                  <pdfaSchema:prefix>ex</pdfaSchema:prefix>
                  <pdfaSchema:property>
                    <rdf:Seq>
                      <rdf:li rdf:parseType="Resource">
                        <pdfaProperty:name>Serial</pdfaProperty:name>
                      </rdf:li>
                    </rdf:Seq>
                  </pdfaSchema:property>
                </rdf:li>
              </rdf:Bag>
            </pdfaExtension:schemas>
          </rdf:Description>
        </rdf:RDF>"#;

        // The flat reading has the bag and one empty item where the schema description is: an
        // array item is a string there, and a structure has no string to be.
        let flat = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(
            flat.value(EXTENSION, "schemas"),
            Some(&Value::Bag(vec![String::new()]))
        );

        let detailed = Xmp::parse_detail(packet.as_bytes()).expect("well-formed");
        let [schemas] = detailed.as_slice() else {
            panic!("the packet states one property, and a field is not a property");
        };
        assert_eq!(schemas.prefix, "pdfaExtension");
        let [schema] = schemas.value.array().expect("an rdf:Bag") else {
            panic!("the bag holds one schema description");
        };
        assert_eq!(
            schema
                .field(SCHEMA, "namespaceURI")
                .and_then(|field| field.value.text()),
            Some("http://example.test/ns/")
        );
        let properties = schema
            .field(SCHEMA, "property")
            .expect("the description states its properties");
        let [property] = properties.value.array().expect("an rdf:Seq") else {
            panic!("one property is described");
        };
        assert_eq!(
            property
                .field(PROPERTY, "name")
                .and_then(|field| field.value.text()),
            Some("Serial")
        );
        assert_eq!(
            property.field(PROPERTY, "valueType"),
            None,
            "a field the packet does not state is absent rather than empty"
        );
    }

    /// The other spelling of a structure, and the qualifiers an `rdf:Alt` keeps.
    #[test]
    fn a_nested_description_is_a_structure_and_an_alt_keeps_its_languages() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"
                           xmlns:xmpTPg="http://ns.adobe.com/xap/1.0/t/pg/"
                           xmlns:stDim="http://ns.adobe.com/xap/1.0/sType/Dimensions#">
            <xmpTPg:MaxPageSize>
              <rdf:Description stDim:w="595" stDim:h="842"/>
            </xmpTPg:MaxPageSize>
            <dc:title><rdf:Alt>
              <rdf:li xml:lang="x-default">Report</rdf:li>
              <rdf:li>Bericht</rdf:li>
            </rdf:Alt></dc:title>
          </rdf:Description>
        </rdf:RDF>"#;
        let detailed = Xmp::parse_detail(packet.as_bytes()).expect("well-formed");
        let size = &detailed
            .iter()
            .find(|property| property.name.local == "MaxPageSize")
            .expect("stated")
            .value;
        assert_eq!(
            size.field("http://ns.adobe.com/xap/1.0/sType/Dimensions#", "w")
                .and_then(|field| field.value.text()),
            Some("595"),
            "a nested description's attributes are the structure's fields"
        );
        let title = &detailed
            .iter()
            .find(|property| property.name.local == "title")
            .expect("stated")
            .value;
        let items = title.alternatives().expect("an rdf:Alt");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].0.as_deref(), Some("x-default"));
        assert_eq!(items[0].1.text(), Some("Report"));
        assert_eq!(
            items[1].0, None,
            "an item that states no language is reported without one rather than dropped"
        );
    }

    /// ISO 16684-1 section 6.4 makes every comparison of `xml:lang` values case-insensitive.
    #[test]
    fn a_language_tag_is_matched_without_regard_to_case() {
        let packet = PACKET
            .replace("x-default", "X-Default")
            .replace("de-DE", "DE-de");
        let xmp = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(
            xmp.title(),
            Some("Annual & final report"),
            "the default alternative is found whatever case the packet wrote it in"
        );
        assert_eq!(xmp.text_in(DC, "title", "de-de"), Some("Jahresbericht"));
        assert_eq!(
            xmp.text_in(DC, "title", "fr"),
            None,
            "and nothing is invented"
        );
    }

    /// ISO 16684-1 section 7.1 serialises one packet as one `rdf:RDF` element, and a validator
    /// has to be able to see how many a stream states.
    #[test]
    fn the_rdf_roots_of_a_packet_are_counted() {
        assert_eq!(
            Xmp::rdf_elements(PACKET.as_bytes()).expect("well-formed"),
            1
        );

        let two = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"/>\
             </x:xmpmeta>";
        assert_eq!(Xmp::rdf_elements(two.as_bytes()).expect("well-formed"), 2);

        let none = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"/>";
        assert_eq!(Xmp::rdf_elements(none.as_bytes()).expect("well-formed"), 0);
    }

    /// ISO 16684-1 section 7.2 keeps non-white character data out of everything but a leaf
    /// element standing for a simple value, and a validator has to be able to see where it sat.
    #[test]
    fn character_data_outside_a_simple_value_is_named() {
        assert!(
            Xmp::stray_character_data(PACKET.as_bytes())
                .expect("well-formed")
                .is_empty(),
            "a conforming packet indents freely and reports nothing"
        );

        // One run of text in each of the four places a packet has no room for it: the RDF root,
        // a description, a container, and a property whose value a child element carries.
        let stray = PACKET
            .replace("<dc:title>", "<dc:title>lost")
            .replace("<rdf:Alt>", "<rdf:Alt>lost")
            .replace("</rdf:Description>", "lost</rdf:Description>")
            .replace("</rdf:RDF>", "lost</rdf:RDF>");
        let found = Xmp::stray_character_data(stray.as_bytes()).expect("well-formed");
        assert_eq!(
            found,
            vec![
                "rdf:Alt".to_owned(),
                "dc:title".to_owned(),
                "rdf:Description".to_owned(),
                "rdf:RDF".to_owned(),
            ],
            "each element is named once, in the order the elements closed"
        );
    }

    /// The cut takes exactly the runs the reading names, the CDATA markup with its content, and
    /// leaves the properties, the leaf values and the byte-order mark as the packet stated them.
    #[test]
    fn stray_character_data_is_cut_and_nothing_else_moves() {
        let stray = PACKET
            .replace("<dc:title>", "<dc:title>lost")
            .replace("<rdf:Alt>", "<rdf:Alt><![CDATA[lost]]>")
            .replace("</rdf:Description>", "lost &amp; found</rdf:Description>");
        let marked = format!("\u{feff}{stray}");
        let cut = remove_stray_character_data(marked.as_bytes()).expect("well-formed");
        let cut = String::from_utf8(cut).expect("UTF-8 in, UTF-8 out");
        assert!(cut.starts_with('\u{feff}'), "the mark is carried across");
        assert!(!cut.contains("lost"), "{cut}");
        assert!(!cut.contains("CDATA"), "{cut}");
        assert_eq!(
            Xmp::stray_character_data(cut.as_bytes()).expect("well-formed"),
            Vec::<String>::new(),
            "nothing stray is left"
        );
        assert_eq!(
            Xmp::parse(cut.as_bytes())
                .expect("well-formed")
                .properties(),
            Xmp::parse(PACKET.as_bytes())
                .expect("well-formed")
                .properties(),
            "the packet states the properties it stated before"
        );
        assert_eq!(
            remove_stray_character_data(PACKET.as_bytes()).expect("well-formed"),
            PACKET.as_bytes(),
            "a packet with nothing stray crosses byte for byte"
        );
    }

    /// The two structural halves of the same sentence, apart from each other.
    #[test]
    fn a_leaf_simple_value_may_hold_text_and_a_structure_may_not() {
        let leaves = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\
             <pdf:Keywords>annual, report</pdf:Keywords>\
             </rdf:Description></rdf:RDF>";
        assert_eq!(
            Xmp::stray_character_data(leaves.as_bytes()).expect("well-formed"),
            [] as [String; 0]
        );

        // Section 7.6's structured spelling: the element says its value is a structure before any
        // field arrives, so its own character content stands for nothing.
        let structured = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\
             <pdf:Keywords rdf:parseType=\"Resource\">annual</pdf:Keywords>\
             </rdf:Description></rdf:RDF>";
        assert_eq!(
            Xmp::stray_character_data(structured.as_bytes()).expect("well-formed"),
            vec!["pdf:Keywords".to_owned()]
        );
    }

    /// Namespaces in XML section 5's Prefix Declared constraint, which ISO 16684-1 section 7.1's
    /// well-formed RDF carries: a packet that writes `dc:` with no `xmlns:dc` in scope is read,
    /// and the prefix is named.
    #[test]
    fn a_prefix_no_declaration_binds_is_named() {
        assert!(
            Xmp::undeclared_prefixes(PACKET.as_bytes())
                .expect("well-formed")
                .is_empty(),
            "a packet declaring every prefix it uses names none"
        );

        // The shape of pdf.js's issue20453: the description declares `pdf` and writes `dc`.
        let undeclared = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\
             <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">t</rdf:li></rdf:Alt></dc:title>\
             <dc:description/><pdf:Producer>p</pdf:Producer>\
             </rdf:Description></rdf:RDF></x:xmpmeta>";
        assert!(
            Xmp::parse(undeclared.as_bytes()).is_ok(),
            "a viewer still reads it"
        );
        assert_eq!(
            Xmp::undeclared_prefixes(undeclared.as_bytes()).expect("well-formed"),
            vec!["dc".to_owned()],
            "named once however often it is used, and xml: is bound by the recommendation"
        );

        // An attribute's prefix is held to the same constraint, and a binding on an ancestor or on
        // the element itself counts while one on a sibling does not.
        let attribute = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" pdf:Producer=\"p\"/>\
             <rdf:Description rdf:about=\"\" xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
             xmp:CreatorTool=\"c\"/>\
             <rdf:Description rdf:about=\"\" xmp:Label=\"l\"/></rdf:RDF>";
        assert_eq!(
            Xmp::undeclared_prefixes(attribute.as_bytes()).expect("well-formed"),
            vec!["pdf".to_owned(), "xmp".to_owned()]
        );

        // Section 3 forbids a prefix declared to an empty namespace name.
        let emptied = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             <rdf:Description rdf:about=\"\" xmlns:pdf=\"\"><pdf:Producer>p</pdf:Producer>\
             </rdf:Description></rdf:RDF>";
        assert_eq!(
            Xmp::undeclared_prefixes(emptied.as_bytes()).expect("well-formed"),
            vec!["pdf".to_owned()]
        );
    }

    /// White space is ISO 16684-1 clause 3's four characters, and a no-break space is not one.
    #[test]
    fn a_no_break_space_is_character_data() {
        let packet = "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
             \u{a0}<rdf:Description rdf:about=\"\"/></rdf:RDF>";
        assert_eq!(
            Xmp::stray_character_data(packet.as_bytes()).expect("well-formed"),
            vec!["rdf:RDF".to_owned()]
        );
    }

    /// §14.3.3's own EXAMPLE, which prints the packet beside the information dictionary it is
    /// reconciled with — the one place the standard shows `dc:title` and `dc:creator` written out.
    const EXAMPLE_14_3_3: &str = r#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="My XMP Tool Kit v3.7">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/">
<xmp:CreateDate>2014-03-14T12:42:11+01:00</xmp:CreateDate>
<xmp:ModifyDate>2014-09-24T21:23:03+02:00</xmp:ModifyDate>
<xmp:CreatorTool>My Word Processor v10.7</xmp:CreatorTool>
<xmp:MetadataDate>2014-09-24T21:23:03+02:00</xmp:MetadataDate>
</rdf:Description>
<rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/">
<pdf:Producer>My Word Processor PDF Exporter Module v2.1</pdf:Producer>
</rdf:Description>
<rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/">
<dc:format>application/pdf</dc:format>
<dc:title>
<rdf:Alt>
<rdf:li xml:lang="x-default">Annual report 2014</rdf:li>
<rdf:li xml:lang="en">Annual report 2014</rdf:li>
<rdf:li xml:lang="de">Jahresbericht 2014</rdf:li>
</rdf:Alt>
</dc:title>
<dc:creator>
<rdf:Seq>
<rdf:li>John Doe</rdf:li>
<rdf:li>Mary Miller</rdf:li>
</rdf:Seq>
</dc:creator>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;

    /// §14.3.4: a value the packet already states is left as its producer wrote it, whatever the
    /// other source says.
    #[test]
    fn a_supplement_never_overwrites_what_the_packet_already_states() {
        let after = supplement(
            EXAMPLE_14_3_3.as_bytes(),
            &[
                Supplement {
                    namespace: DC,
                    prefix: "dc",
                    local: "title",
                    value: "Something else entirely".to_owned(),
                    form: Form::Alternative,
                    language: None,
                },
                Supplement {
                    namespace: XMP,
                    prefix: "xmp",
                    local: "CreateDate",
                    value: "1999-01-01T00:00:00Z".to_owned(),
                    form: Form::Simple,
                    language: None,
                },
            ],
        )
        .expect("a packet this writer can read");
        assert_eq!(
            after,
            EXAMPLE_14_3_3.as_bytes(),
            "both properties are stated already, so not one byte moves"
        );
    }

    /// The three shapes Table 349's NOTEs and §14.3.3's EXAMPLE put the counterparts in.
    #[test]
    fn a_supplement_writes_each_shape_the_example_prints() {
        let before = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
<rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/">
<pdf:Producer>Somebody's exporter</pdf:Producer>
</rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
        let after = supplement(
            before,
            &[
                Supplement {
                    namespace: DC,
                    prefix: "dc",
                    local: "title",
                    value: "Annual report 2014".to_owned(),
                    form: Form::Alternative,
                    language: None,
                },
                Supplement {
                    namespace: DC,
                    prefix: "dc",
                    local: "creator",
                    value: "John Doe".to_owned(),
                    form: Form::Ordered,
                    language: None,
                },
                Supplement {
                    namespace: XMP,
                    prefix: "xmp",
                    local: "CreateDate",
                    value: "2014-03-14T12:42:11+01:00".to_owned(),
                    form: Form::Simple,
                    language: None,
                },
                Supplement {
                    namespace: PDF,
                    prefix: "pdf",
                    local: "Producer",
                    value: "Not this one".to_owned(),
                    form: Form::Simple,
                    language: None,
                },
            ],
        )
        .expect("a packet this writer can read");
        let read = Xmp::parse(&after).expect("the supplemented packet parses");
        assert_eq!(read.text(DC, "title"), Some("Annual report 2014"));
        assert_eq!(
            read.value(DC, "creator"),
            Some(&Value::Seq(vec!["John Doe".to_owned()])),
            "dc:creator is the ordered array the EXAMPLE prints"
        );
        assert!(
            matches!(read.value(DC, "title"), Some(Value::Alt(items)) if items.len() == 1),
            "dc:title is the language alternative the EXAMPLE prints"
        );
        assert_eq!(
            read.text(XMP, "CreateDate"),
            Some("2014-03-14T12:42:11+01:00")
        );
        assert_eq!(
            read.text(PDF, "Producer"),
            Some("Somebody's exporter"),
            "the producer's own value stands"
        );
        assert_eq!(
            Xmp::rdf_elements(&after),
            Ok(1),
            "one rdf:RDF element, which is what ISO 19005 requires of a packet"
        );
    }

    /// A packet with no `dc:` property, for the tests of what a value may hold.
    const BARE: &[u8] = br#"<?xpacket begin="" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
</rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;

    /// A Table 349 value holding a carriage return comes back holding it, through XML 1.0 section
    /// 2.11's end-of-line handling.
    ///
    /// The handling is applied here by hand to the bytes written — every carriage return, alone or
    /// before a line feed, read as one line feed — so the test does not rest on whether this
    /// module's own reader applies it: a reader that does is given the packet a reader sees.
    #[test]
    fn a_carriage_return_in_a_value_survives_end_of_line_handling() {
        let title = "First line\rsecond line\r\nthird line";
        let after = supplement(
            BARE,
            &[Supplement {
                namespace: DC,
                prefix: "dc",
                local: "title",
                value: title.to_owned(),
                form: Form::Alternative,
                language: None,
            }],
        )
        .expect("a value XML admits is written");
        assert!(
            !after.contains(&b'\r'),
            "no carriage return reaches the packet raw"
        );
        let text = String::from_utf8(after).expect("the packet is UTF-8");
        assert!(text.contains("First line&#xD;second line&#xD;\nthird line"));
        let normalised = text.replace("\r\n", "\n").replace('\r', "\n");
        let read = Xmp::parse(normalised.as_bytes()).expect("the packet parses");
        assert_eq!(read.text(DC, "title"), Some(title));
    }

    /// A value XML 1.0's `Char` production excludes is refused by name, by each writer that takes
    /// a caller's text, and the packet is not written.
    #[test]
    fn a_value_xml_cannot_hold_is_refused_by_each_writer() {
        let refused = |property: &str, character: char| {
            Err(WriteError::NotXmlText {
                property: property.to_owned(),
                character,
            })
        };
        let title = Supplement {
            namespace: DC,
            prefix: "dc",
            local: "title",
            value: "A\u{0}title".to_owned(),
            form: Form::Alternative,
            language: None,
        };
        assert_eq!(supplement(BARE, &[title]), refused("dc:title", '\0'));
        let properties = vec![("part", "4\u{FFFE}".to_owned())];
        let schema = Schema {
            namespace: IDENTIFICATION,
            prefix: "pdfaid",
            properties: &properties,
        };
        assert_eq!(
            restate(BARE, &[IDENTIFICATION], &schema),
            refused("pdfaid:part", '\u{FFFE}')
        );
        let event = Event {
            action: "converted",
            parameters: "bell \u{7}",
            when: "2026-11-20T00:00:00Z",
        };
        assert_eq!(record(BARE, &event), refused("stEvt:parameters", '\u{7}'));
        assert_eq!(
            WriteError::NotXmlText {
                property: "dc:title".to_owned(),
                character: '\0',
            }
            .to_string(),
            "the value of dc:title holds U+0000, a character XML 1.0 admits nowhere in a document"
        );
        assert!(super::xml_admits("tab\tline\ncarriage\rend"));
        assert!(!super::xml_admits("\u{FFFF}"));
    }

    /// §7.9.4's grammar against ISO 8601's, field by field, including the zone that is not there.
    #[test]
    fn a_date_is_spelled_the_way_iso_16684_1_spells_one() {
        let cases = [
            ("D:20140314124211+01'00", "2014-03-14T12:42:11+01:00"),
            ("D:20140924212303-05'30", "2014-09-24T21:23:03-05:30"),
            ("D:19990101000000Z", "1999-01-01T00:00:00Z"),
            // Every field §7.9.4 leaves out has the default the clause states, the zone's +0'00
            // under Issue #251.
            ("D:2001", "2001-01-01T00:00:00Z"),
            ("D:20250102030405", "2025-01-02T03:04:05Z"),
        ];
        for (pdf, expected) in cases {
            let date = pdf_syntax::Date::parse(pdf).expect("§7.9.4's grammar");
            assert_eq!(spelled_date(&date), expected, "{pdf}");
        }
    }

    /// The packet's spelling and the viewer's are one spelling over every zone §7.9.4 can state
    /// — `Z`, east, west — and a date stating none is spelled as the same date at `Z` (Issue
    /// #251), whatever fields it left out.
    #[test]
    fn the_packet_spells_a_date_exactly_as_the_viewer_shows_it() {
        let year_only = pdf_syntax::Date::parse("D:2001").expect("§7.9.4's grammar");
        assert_eq!(spelled_date(&year_only), "2001-01-01T00:00:00Z");
        let mut dates = vec![year_only];
        for offset in [None, Some(0), Some(-330), Some(-1439), Some(60), Some(840)] {
            for (year, month, day, hour, minute, second) in [
                (1999, 1, 1, 0, 0, 0),
                (2014, 3, 14, 12, 42, 11),
                (2024, 2, 29, 23, 59, 59),
                (9, 12, 31, 7, 5, 3),
            ] {
                dates.push(pdf_syntax::Date {
                    year,
                    month,
                    day,
                    hour,
                    minute,
                    second,
                    offset,
                });
            }
        }
        for date in &dates {
            let at_utc = pdf_syntax::Date {
                // not a repair: Issue #251's +0'00, the expected value.
                offset: Some(date.offset.unwrap_or(0)),
                ..*date
            };
            assert_eq!(
                spelled_date(date).as_bytes(),
                at_utc.to_string().as_bytes(),
                "{date:?}"
            );
            assert_eq!(spelled_date(date), spelled_date(&at_utc), "{date:?}");
        }
    }

    /// The `xmp:` accessors name the properties Table 349's NOTEs pair with the dictionary.
    #[test]
    fn the_accessors_are_the_properties_table_349_names() {
        let xmp = Xmp::parse(PACKET.as_bytes()).expect("well-formed");
        assert_eq!(xmp.text(PDF, "Producer"), xmp.producer());
        assert_eq!(xmp.text(XMP, "CreateDate"), xmp.created());
        assert_eq!(xmp.modified(), None, "the fixture states no xmp:ModifyDate");
        assert_eq!(xmp.creator_tool(), None);
        assert_eq!(xmp.description(), None);
    }

    /// A packet describing one custom value type, `T` in `http://example.test/t/`, with `fields`
    /// as the inside of its description after `pdfaType:namespaceURI`.
    fn typed_packet(fields: &str) -> String {
        format!(
            "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"{RDF}\">\
             <rdf:Description rdf:about=\"\" xmlns:pdfaExtension=\"{EXTENSION}\" \
             xmlns:pdfaSchema=\"{EXTENSION_SCHEMA}\" xmlns:pdfaType=\"{EXTENSION_TYPE}\" \
             xmlns:pdfaField=\"{EXTENSION_FIELD}\">\
             <pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
             <pdfaSchema:valueType><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
             <pdfaType:type>T</pdfaType:type>\
             <pdfaType:namespaceURI>http://example.test/t/</pdfaType:namespaceURI>{fields}\
             </rdf:li></rdf:Seq></pdfaSchema:valueType></rdf:li></rdf:Bag></pdfaExtension:schemas>\
             </rdf:Description></rdf:RDF></x:xmpmeta>"
        )
    }

    /// The `pdfaField:name` of every item of the one value type's `pdfaType:field`.
    fn described_field_names(bytes: &[u8]) -> Vec<String> {
        let properties = Xmp::parse_detail(bytes).expect("the packet parses");
        let container = properties
            .iter()
            .find(|property| property.name.local == "schemas")
            .expect("the container is there");
        let schema = &container.value.array().expect("a bag")[0];
        let kind = &schema
            .field(EXTENSION_SCHEMA, "valueType")
            .and_then(|types| types.value.array())
            .expect("a sequence of value types")[0];
        kind.field(EXTENSION_TYPE, "field")
            .and_then(|field| field.value.array())
            .unwrap_or_default()
            .iter()
            .filter_map(|item| item.field(EXTENSION_FIELD, "name"))
            .filter_map(|name| name.value.text().map(str::to_owned))
            .collect()
    }

    /// One field of the fixture's value type, described in one sentence.
    fn one_field(name: &str) -> FieldDescription<'_> {
        FieldDescription {
            type_name: "T",
            type_namespace: "http://example.test/t/",
            name,
            value_type: "Text",
            description: "a sentence",
        }
    }

    /// ISO 19005-2 section 6.6.2.3.3's Table 5: a type stating no `pdfaType:field` gains one, a
    /// sequence of one Table 6 structure, and every byte the producer wrote is still there.
    #[test]
    fn a_type_stating_no_field_gains_a_field_sequence() {
        let original = typed_packet("");
        let written =
            describe_fields(original.as_bytes(), &[one_field("f1")]).expect("it is written");
        assert_eq!(described_field_names(&written), ["f1"]);
        let text = std::str::from_utf8(&written).expect("UTF-8");
        let mut left = text.to_owned();
        let at = left.find("<pdfaType:field").expect("inserted");
        let end = left.find("</pdfaType:field>\n").expect("closed") + "</pdfaType:field>\n".len();
        left.replace_range(at..end, "");
        assert_eq!(left, original, "an insertion and nothing else");
    }

    /// A type that already states a sequence of fields keeps them, and the new one goes after.
    #[test]
    fn a_type_stating_fields_gains_one_at_the_end() {
        let original = typed_packet(
            "<pdfaType:field><rdf:Seq><rdf:li rdf:parseType=\"Resource\">\
             <pdfaField:name>f0</pdfaField:name><pdfaField:valueType>Text</pdfaField:valueType>\
             <pdfaField:description>d</pdfaField:description></rdf:li></rdf:Seq></pdfaType:field>",
        );
        let written = describe_fields(original.as_bytes(), &[one_field("f1"), one_field("f2")])
            .expect("it is written");
        assert_eq!(described_field_names(&written), ["f0", "f1", "f2"]);
    }

    /// A type described twice leaves no answer to which description the field belongs in.
    #[test]
    fn a_type_described_twice_is_refused_and_the_packet_untouched() {
        let twice = typed_packet(
            "</rdf:li><rdf:li rdf:parseType=\"Resource\"><pdfaType:type>T</pdfaType:type>\
             <pdfaType:namespaceURI>http://example.test/t/</pdfaType:namespaceURI>",
        );
        assert_eq!(
            describe_fields(twice.as_bytes(), &[one_field("f1")]),
            Err(WriteError::NoPlaceForAField {
                type_name: "T".to_owned(),
                found: 2
            })
        );
        let elsewhere = FieldDescription {
            type_namespace: "http://example.test/other/",
            ..one_field("f1")
        };
        assert!(matches!(
            describe_fields(typed_packet("").as_bytes(), &[elsewhere]),
            Err(WriteError::NoPlaceForAField { found: 0, .. })
        ));
    }

    /// W3C's RDF/XML Syntax Specification (Revised) section 7.2.21: an empty `rdf:li` with
    /// property attributes is a blank node whose properties are those attributes — the spelling
    /// an image's `xmpMM:Ingredients` items take — while `xml:lang` and `rdf:resource` are not
    /// fields.
    #[test]
    fn an_item_with_property_attributes_is_a_structure_of_them() {
        let packet = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
          <rdf:Description rdf:about="" xmlns:xmpMM="http://ns.adobe.com/xap/1.0/mm/"
              xmlns:stRef="http://ns.adobe.com/xap/1.0/sType/ResourceRef#">
            <xmpMM:Ingredients><rdf:Bag>
              <rdf:li stRef:filePath="x"/>
              <rdf:li xml:lang="en">plain</rdf:li>
              <rdf:li rdf:resource="http://example.test/" stRef:filePath="y"/>
            </rdf:Bag></xmpMM:Ingredients>
            <xmpMM:DerivedFrom stRef:documentID="d"/>
          </rdf:Description>
        </rdf:RDF>"#;
        let detailed = Xmp::parse_detail(packet.as_bytes()).expect("well-formed");
        let [ingredients, derived] = detailed.as_slice() else {
            panic!("the packet states two properties");
        };
        let [structure, plain, named] = ingredients.value.array().expect("an rdf:Bag") else {
            panic!("the bag holds three items");
        };
        let [field] = structure.fields().expect("a structure") else {
            panic!("one property attribute, one field");
        };
        assert_eq!(field.name.local, "filePath");
        assert_eq!(field.prefix, "stRef");
        assert_eq!(field.value.text(), Some("x"));
        assert_eq!(plain.text(), Some("plain"));
        assert_eq!(named.fields(), None);
        assert_eq!(
            derived
                .value
                .fields()
                .and_then(|fields| fields.first())
                .and_then(|field| field.value.text()),
            Some("d")
        );

        let flat = Xmp::parse(packet.as_bytes()).expect("well-formed");
        assert_eq!(
            flat.value("http://ns.adobe.com/xap/1.0/mm/", "DerivedFrom"),
            Some(&Value::Structure)
        );
    }

    /// ISO 16684-1 section 7.7's array forms, one structure down: a bag directly inside the field
    /// is renamed wherever the field stands and however it is closed, and nothing else is.
    #[test]
    fn a_fields_bag_is_renamed_and_a_bag_inside_its_items_is_not() {
        let packet = |form: &str| {
            format!(
                "<rdf:RDF xmlns:rdf=\"{RDF}\" xmlns:a=\"urn:a\" xmlns:b=\"urn:b\"><a:list>\
                 <rdf:{form}><rdf:li><b:list><rdf:Bag/></b:list><rdf:Bag/></rdf:li></rdf:{form} >\
                 </a:list><b:list><rdf:Bag></rdf:Bag><a:list><rdf:{form}/></a:list></b:list>\
                 </rdf:RDF>"
            )
        };
        let name = Name {
            namespace: "urn:a".to_owned(),
            local: "list".to_owned(),
        };
        let restated = field_bag_as_seq(packet("Bag").as_bytes(), &name).expect("it is edited");
        assert_eq!(String::from_utf8_lossy(&restated), packet("Seq"));
        let again = field_bag_as_seq(&restated, &name).expect("it is edited");
        assert_eq!(again, restated);
    }
}
