//! ISO 19444-1's XML Forms Data Format: §12.7.8's data, spelled in XML.
//!
//! ISO 32000-2 names this format three times and defines it nowhere. §12.7.6.2's Table 240 bit 6
//! says "field names and values shall be submitted as XFDF"; §12.7.6.4's Table 243 makes `/F`
//! "\[t]he FDF, XFDF or any other data format file from which to import the data"; and the list of
//! submission formats calls it "XFDF, a version of FDF based on XML as defined by ISO 19444-1".
//! So the grammar is that standard's, and this module is written against it: the second edition,
//! `doc/md/ISO-19444-1-2019-preview.md`, whose divisions are cited here as ISO 19444-1 section
//! 5.6.3 and never with a `§`, which in this tree means ISO 32000-2 and nothing else.
//!
//! # What XFDF is, in the standard's own division of it
//!
//! ISO 19444-1:2019 section 5.4.1 draws the boundary this module works inside. XFDF is a subset of
//! FDF holding forms and annotations, and the section names exactly four FDF dictionary entries it
//! has an equivalent for: `/Annots`, `/Fields`, `/F` and `/ID`. The other seven of Table 246 —
//! `/Status`, `/Encoding`, `/JavaScript`, `/EmbeddedFDFs`, `/Differences`, `/Target` and `/Pages`
//! — have none, which the section says in as many words.
//!
//! (**Paraphrase throughout, with the section cited.** ISO 19444-1 is a licensed text like ISO
//! 16684-1's and ISO 15076-1's previews, and this tree's rule for those is to cite and paraphrase
//! and never to quote in committed source. Nothing below is verbatim; where the exact words matter,
//! read the section. `doc/third-party-data.md` carries the rule and the provenance.)
//!
//! Four entries, and [`read`] answers all four into the very same [`FormsData`] that
//! [`FormsData::read`] fills from an FDF file — `<f>` into its `source`, `<ids>` into its
//! `identifier`, `<fields>` into its `fields`, `<annots>` into its `annotations`. That is the
//! point of returning that type rather than one of this module's own: §12.7.6.4's import has one
//! meaning, `ViewState::import` applies it once, and a second path into it could disagree with the
//! first about what a fully qualified name is or where an annotation goes.
//!
//! **`<annots>` is read from the text ISO 19444-1 was made from**, Adobe's *XML Forms Data Format
//! Specification* 3.0, held whole at `doc/XFDF_Spec_3.0.pdf`, because the preview this module's
//! field half is written against stops before the annotation elements. ISO 19444-1:2019 section
//! 5.7.1 is why they are owed — an import may create a *new* annotation, the one thing it says a
//! form import may not do — and the private `annotations` module is the mapping, with the
//! places ISO 32000-2 overrides the text named there and in ADR 1297.
//!
//! # The grammar, as far as this reads it
//!
//! ISO 19444-1:2019 section 5.5.2 requires the file to be UTF-8, requires the namespace to be
//! `http://ns.adobe.com/xfdf/` — [`NAMESPACE`] here — requires `xml:space="preserve"`, and states
//! the two lines an XFDF document begins with. Section 5.4.1 adds that XFDF conforms to the XML
//! standard, which is what makes XML 1.0's five predefined entities and its numeric character
//! references the escaping here — [`crate::xmp`]'s reader already expands exactly those, for a
//! packet that is XML for the same reason.
//!
//! A form's field data is sections 5.6.2 and 5.6.3, and the two examples differ in one way that
//! decides the whole reader: a flat form writes `<field name="Street"><value>…</value></field>`,
//! and a hierarchical one nests the elements. Section 5.6.3 says that hierarchical field names are
//! conventionally written in a dot notation and that XFDF represents them as nested `field`
//! elements. So a `<field>`'s
//! fully qualified name is its ancestors' `name` attributes joined with §12.7.4.2's full stop,
//! which is the same name [`FormsData::read`] builds by concatenating `/T` down `/Kids`. The two
//! formats meet at that string and nowhere earlier.
//!
//! # What an import may and may not do, which the format states itself
//!
//! Section 5.6.1, and it is why nothing here creates a field: importing XFDF updates the values of
//! form fields the target document already has, and the section states outright that XFDF can
//! neither create a form field nor change anything about an existing one except its value.
//!
//! That is §12.7.8.3.2's "replace" with a narrower reach: an FDF field may also carry `/Ff`,
//! `/SetF` and the rest, and an XFDF field carries a value. [`FdfField::flags`] and
//! [`FdfField::annotation_flags`] therefore come back [`FlagChange::Unchanged`] from this reader,
//! which is not a gap — it is the sentence above.
//!
//! # Writing one
//!
//! [`crate::submission`] writes the same grammar for Table 240 bit 6, from the same field tree it
//! writes an FDF from, and the round trip through [`read`] is what the tests here and there
//! check together.

mod annotations;

use crate::forms_data::{Encoding, FdfField, FlagChange, FormsData, MAX_FIELD_DEPTH, MAX_FIELDS};

/// How deep one annotation element's own children are followed.
///
/// The deepest the text's content models go is an annotation, its `<inklist>` and a `<gesture>`
/// inside that; rich text is not captured as elements. Sixteen is room for that and for a file
/// nesting an element the text does not define, and it is what bounds a hostile nesting.
const MAX_ANNOTATION_DEPTH: usize = 16;

/// Most elements captured under one file's `<annots>`, over all its annotations.
///
/// An ink annotation's gestures are the largest honest count, one per stroke.
const MAX_ANNOTATION_ELEMENTS: usize = 1 << 18;

/// How deep the file's elements are read, counted from the root; deeper ones are cut, by name.
///
/// XFDF 3.0 nests `<field>` to give a field its fully qualified name, and `MAX_FIELD_DEPTH` bounds
/// that name; but an unnamed `<fields>` or `<field>` adds nothing to the name, so the name's bound
/// never saw a file nesting a million of them (review 2496, B12). Four times the name's bound is
/// room for a path at that bound with an unnamed element around every part and an annotation
/// beside it, and past it every element is read as one this reader does not know (ADR 4328).
const MAX_ELEMENT_DEPTH: usize = 4 * MAX_FIELD_DEPTH;

/// What [`read`] owes where a reference names no entity: XML 1.0's Entity Declared constraint
/// refuses one in a document with no type declaration, and this reader keeps it as the characters
/// it is written in rather than refuse the import or delete what the file wrote (ADR 3795).
const KEPT_REFERENCE: &str =
    "an entity reference XML does not define is kept as the characters it is written in";

/// The namespace ISO 19444-1:2019 section 5.5.2 requires of an XFDF document.
pub const NAMESPACE: &str = "http://ns.adobe.com/xfdf/";

/// Why an XFDF file could not be read at all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum XfdfError {
    /// The bytes are not UTF-8, which ISO 19444-1:2019 section 5.5.2 requires of an XFDF file.
    #[error("the file is not UTF-8, which ISO 19444-1 section 5.5.2 requires of XFDF")]
    NotUtf8,
    /// The XML is malformed, with what the tokenizer could not get past.
    #[error("the file is not well-formed XML, which ISO 19444-1 section 5.4.1 requires: {0}")]
    Malformed(String),
    /// No `<xfdf>` element, which is how a file handed to this function identifies itself as one
    /// — the same position [`crate::forms_data::FormsDataError::NotFormsData`] takes for FDF.
    #[error("the file states no <xfdf> element, so it is not XML Forms Data Format")]
    NotXfdf,
}

/// Reads one XFDF file's `<xfdf>` element and everything under it.
///
/// The result is a [`FormsData`] so that §12.7.6.4's two named formats reach
/// [`crate::view::ViewState::import`] through one value: what this fills is `source`, `identifier`
/// and `fields`, and what it leaves at their empty defaults is everything ISO 19444-1 section
/// 5.4.1 says XFDF has no equivalent for.
///
/// # Errors
///
/// [`XfdfError::NotUtf8`] for bytes section 5.5.2 forbids, [`XfdfError::Malformed`] for XML the
/// tokenizer refuses, and [`XfdfError::NotXfdf`] for well-formed XML that is some other document.
pub fn read(bytes: &[u8]) -> Result<FormsData, XfdfError> {
    let text = std::str::from_utf8(bytes).map_err(|_| XfdfError::NotUtf8)?;
    let mut reader = Reader::default();
    for token in xmlparser::Tokenizer::from(text) {
        // A malformed file stops here rather than keeping what was read, which is the opposite of
        // `popup::rich_text`'s choice and for the opposite reason: that one is a window's text and
        // half of it is better than none, and this one replaces the values of a form. Half an
        // import is a form that says something nobody wrote.
        let token = token.map_err(|error| XfdfError::Malformed(error.to_string()))?;
        reader.token(&token);
    }
    // `xmlparser` is a tokenizer and not a parser: it will hand back the tokens of a truncated
    // file without complaint, so a document that stops in the middle of its `<fields>` reaches
    // here looking like a short one. A partial import is a form saying something nobody wrote, so
    // the balance is checked here — it is the one well-formedness rule this reader needs and the
    // one the tokenizer does not enforce.
    if !reader.open.is_empty() || reader.unbalanced {
        return Err(XfdfError::Malformed(
            "an element is left open or closed without being opened".to_owned(),
        ));
    }
    if !reader.saw_xfdf {
        return Err(XfdfError::NotXfdf);
    }
    Ok(reader.finish(text))
}

/// One element the walk is inside, by local name.
///
/// The prefix is dropped deliberately: ISO 19444-1 section 5.5.2 states the namespace and not a
/// prefix for it, and its own examples bind it as the default. A file that binds it to `xfdf:`
/// instead spells the same document, so the local name is what this matches on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Element {
    /// The `<xfdf>` root.
    Xfdf,
    /// `<fields>`, and every `<field>` under it.
    Field,
    /// `<value>`, whose character content is the field's value.
    Value,
    /// `<f>`, whose `href` names the document the fields came from.
    File,
    /// `<ids>`, whose two attributes are §14.4's file identifier.
    Ids,
    /// `<annots>`, whose children are the annotations.
    Annots,
    /// An annotation element or one of its children, captured whole into [`Reader::capture`].
    Captured,
    /// Anything inside a `<contents-richtext>`: its rich text is taken as markup rather than read
    /// as elements.
    RichText,
    /// A field's `<value-richtext>`, whose content is Table 249's `/RV`.
    ValueRichText,
    /// Anything inside a `<value-richtext>`: markup of the rich text string, not field data.
    ValueRichTextInner,
    /// Anything else. Its children are `Other` too, so nothing inside an element this reader does
    /// not know can be mistaken for field data.
    Other,
}

/// One element the walk is inside.
struct Frame {
    /// Which element it is.
    element: Element,
    /// Whether it pushed a partial name onto [`Reader::path`].
    named: bool,
    /// Where the innermost recorded [`FdfField`] at or above it sits in [`Reader::fields`].
    ///
    /// Carried down from the parent as each element opens, and replaced by a `<field>` that
    /// records one, so the field a `<value>` belongs to is read from its own frame rather than
    /// searched for through every open element (review 2496, B12).
    field: Option<usize>,
}

/// The walk's state: what is open, what has been named, and what the file owes.
#[derive(Default)]
struct Reader {
    /// Whether an `<xfdf>` element was seen at all.
    saw_xfdf: bool,
    /// The elements currently open, innermost last.
    open: Vec<Frame>,
    /// The `name` attributes of the `<field>` elements currently open, for section 5.6.3's
    /// nesting.
    path: Vec<String>,
    /// Character content collected since the innermost `<value>` opened.
    value: Option<String>,
    /// ISO 19444-1:2019 section 5.6.2's `<f href>`: the PDF document holding the form fields.
    source: Option<String>,
    /// `<ids original modified>`, which section 5.4.1 maps to the FDF `/ID` entry.
    ids: [Option<Vec<u8>>; 2],
    /// The fields, in the order the file states them.
    fields: Vec<FdfField>,
    /// The annotation element being captured and its open children, outermost first.
    capture: Vec<annotations::Node>,
    /// Every annotation element captured whole, in the order the file states them.
    captured: Vec<annotations::Node>,
    /// How many elements have been captured, against [`MAX_ANNOTATION_ELEMENTS`].
    elements: usize,
    /// What this file states and this reader does not apply, in the order it was first met.
    ///
    /// A list rather than a flag apiece because each entry is a sentence for a person and not a
    /// condition anything branches on; [`Self::owe`] is what keeps one file from saying the same
    /// thing twice.
    owed: Vec<&'static str>,
    /// Whether a close tag arrived with nothing open, which is the other half of [`read`]'s
    /// balance check.
    unbalanced: bool,
    /// The `<value-richtext>` being read, if one is open.
    rich_value: Option<RichValue>,
    /// Every `<value-richtext>` read, resolved against the file's text by [`Self::finish`].
    rich_values: Vec<RichValue>,
}

/// One field's `<value-richtext>`, as offsets into the file and the characters inside it.
struct RichValue {
    /// Which of [`Reader::fields`] it belongs to.
    field: usize,
    /// Where its content begins and ends in the file.
    markup: (usize, usize),
    /// Whether any element opened inside it: rich text, where plain characters are a value.
    has_elements: bool,
    /// Its character content, for one that holds plain text.
    text: String,
}

impl Reader {
    /// One token of the walk.
    fn token(&mut self, token: &xmlparser::Token<'_>) {
        match *token {
            xmlparser::Token::ElementStart { local, .. } => self.start(local.as_str()),
            xmlparser::Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => {
                // Namespace declarations and the `xml:` attributes are the document's XML, not
                // its data.
                if !matches!(prefix.as_str(), "xmlns" | "xml") && local.as_str() != "xmlns" {
                    self.attribute(local.as_str(), value.as_str());
                }
            }
            xmlparser::Token::ElementEnd { end, span } => match end {
                xmlparser::ElementEnd::Open => self.opened(span.end()),
                // An empty element opens and closes at once: `<field name="x"/>` is a field with
                // no value, which §12.7.8.3.2's "replace" makes a value removed.
                xmlparser::ElementEnd::Empty => {
                    self.opened(span.end());
                    self.close(span.end());
                }
                xmlparser::ElementEnd::Close(..) => self.close(span.start()),
            },
            // Character content, collected while a `<value>` is open or an annotation is being
            // captured. CDATA carries no entity references by definition, which is why only the
            // first is unescaped.
            xmlparser::Token::Text { text } => {
                if let Some(into) = self.characters()
                    && crate::xmp::unescape_noting(text.as_str(), into)
                {
                    self.owe(KEPT_REFERENCE);
                }
            }
            xmlparser::Token::Cdata { text, .. } => {
                if let Some(into) = self.characters() {
                    into.push_str(text.as_str());
                }
            }
            _ => {}
        }
    }

    /// Where character content goes at this point of the walk, if anywhere.
    fn characters(&mut self) -> Option<&mut String> {
        if self.value.is_some() {
            return self.value.as_mut();
        }
        match self.open.last().map(|frame| frame.element) {
            Some(Element::Captured | Element::RichText) => {
                self.capture.last_mut().map(|node| &mut node.text)
            }
            Some(Element::ValueRichText | Element::ValueRichTextInner) => {
                self.rich_value.as_mut().map(|rich| &mut rich.text)
            }
            _ => None,
        }
    }

    /// An element's name has been read; its attributes have not.
    fn start(&mut self, local: &str) {
        let parent = self.open.last().map(|frame| frame.element);
        let field = self.open.last().and_then(|frame| frame.field);
        if self.open.len() >= MAX_ELEMENT_DEPTH {
            self.owe("elements nested deeper than this reader walks, and they were cut");
            self.open.push(Frame {
                element: Element::Other,
                named: false,
                field,
            });
            return;
        }
        let element = match parent {
            // Each child of `<annots>` is one annotation, and it and everything under it are
            // captured whole and read by `annotations::read` once the file is done (ADR 1297).
            Some(Element::Annots | Element::Captured) => self.capture_element(local),
            Some(Element::RichText) => Element::RichText,
            Some(Element::ValueRichText | Element::ValueRichTextInner) => {
                if let Some(rich) = self.rich_value.as_mut() {
                    rich.has_elements = true;
                }
                Element::ValueRichTextInner
            }
            // Nothing below an unread element is read, whatever it is called.
            Some(Element::Other) => Element::Other,
            _ => match local {
                "xfdf" => {
                    self.saw_xfdf = true;
                    Element::Xfdf
                }
                "fields" | "field" => Element::Field,
                "value" if parent == Some(Element::Field) => Element::Value,
                // XFDF 3.0's *value-richtext* (page 36) makes the element the field's value as a
                // rich text string and the counterpart of the variable text field's `/RV`, which
                // is Table 249's entry; it is read whole as markup, as `<contents-richtext>` is.
                "value-richtext" if parent == Some(Element::Field) => Element::ValueRichText,
                "f" => Element::File,
                "ids" => Element::Ids,
                "annots" => Element::Annots,
                _ => Element::Other,
            },
        };
        self.open.push(Frame {
            element,
            named: false,
            field,
        });
    }

    /// One element under `<annots>`, opened as a captured node where the bounds allow.
    fn capture_element(&mut self, local: &str) -> Element {
        if let Some(node) = self.capture.last_mut()
            && node.name == "contents-richtext"
        {
            node.has_elements = true;
            return Element::RichText;
        }
        if self.capture.len() >= MAX_ANNOTATION_DEPTH || self.elements >= MAX_ANNOTATION_ELEMENTS {
            self.owe("<annots>: more or deeper elements than this reader walks, and they were cut");
            return Element::Other;
        }
        self.elements = self.elements.saturating_add(1);
        self.capture.push(annotations::Node {
            name: local.to_owned(),
            ..annotations::Node::default()
        });
        Element::Captured
    }

    /// One attribute of the element that is being opened.
    fn attribute(&mut self, local: &str, value: &str) {
        if self.open.is_empty() {
            return;
        }
        let mut text = String::with_capacity(value.len());
        let kept = crate::xmp::unescape_noting(value, &mut text);
        if kept {
            self.owe(KEPT_REFERENCE);
        }
        let Some(frame) = self.open.last_mut() else {
            return;
        };
        if frame.element == Element::Captured {
            if let Some(node) = self.capture.last_mut() {
                node.attributes.push((local.to_owned(), text));
            }
            return;
        }
        match (frame.element, local) {
            // ISO 19444-1:2019 section 5.6.2 explains this attribute as pointing at the PDF
            // document holding the form fields. A name for a person, never a path this crate
            // opens — exactly the position Table 246's `/F` takes in `forms_data`.
            (Element::File, "href") => {
                self.source.get_or_insert(text);
            }
            // Section 5.4.1 maps `<ids original modified>` onto the FDF `/ID` array, whose
            // elements are §14.4's byte strings written here as hexadecimal.
            (Element::Ids, "original") => self.ids[0] = hex(&text),
            (Element::Ids, "modified") => self.ids[1] = hex(&text),
            (Element::Field, "name") => {
                frame.named = true;
                self.path.push(text);
            }
            _ => {}
        }
    }

    /// The element's attributes are done and its content begins.
    ///
    /// A `<field>` becomes a [`FdfField`] here rather than at its close, so that a field stating
    /// no value is recorded exactly once and in the order the file writes it — the same order
    /// `forms_data::read_fields` records an FDF's `/Kids` in.
    fn opened(&mut self, offset: usize) {
        let Some(frame) = self.open.last() else {
            return;
        };
        match frame.element {
            Element::Captured => {
                if let Some(node) = self.capture.last_mut() {
                    node.markup = Some((offset, offset));
                }
            }
            Element::Value => self.value = Some(String::new()),
            Element::ValueRichText => {
                self.rich_value = frame.field.map(|field| RichValue {
                    field,
                    markup: (offset, offset),
                    has_elements: false,
                    text: String::new(),
                });
            }
            Element::Field if frame.named => {
                if let Some(index) = self.record()
                    && let Some(frame) = self.open.last_mut()
                {
                    frame.field = Some(index);
                }
            }
            _ => {}
        }
    }

    /// The innermost element closes, its close tag beginning at `offset`.
    fn close(&mut self, offset: usize) {
        let Some(frame) = self.open.pop() else {
            self.unbalanced = true;
            return;
        };
        if frame.element == Element::Captured
            && let Some(mut node) = self.capture.pop()
        {
            node.markup = node.markup.map(|(start, _)| (start, offset.max(start)));
            match self.capture.last_mut() {
                Some(parent) => parent.children.push(node),
                None => self.captured.push(node),
            }
        }
        if frame.element == Element::Value
            && let Some(text) = self.value.take()
        {
            // The value belongs to the nearest enclosing `<field>`, which is the one whose name
            // is innermost on the path, and which the frame carried down.
            if let Some(field) = frame.field.and_then(|index| self.fields.get_mut(index)) {
                let value = pdf_syntax::Object::String(
                    pdf_syntax::text_string::encode_text_string(&text).into(),
                );
                field.value = Some(selected(field.value.take(), value));
            }
        }
        if frame.element == Element::ValueRichText
            && let Some(mut rich) = self.rich_value.take()
        {
            rich.markup.1 = offset.max(rich.markup.0);
            self.rich_values.push(rich);
        }
        if frame.named {
            self.path.pop();
        }
    }

    /// Records the open `<field>` under §12.7.4.2's fully qualified name, with no value yet: one
    /// that holds no `<value>` states none, and an import of it replaces none (ADR 3965).
    ///
    /// `None` where the bounds `forms_data` sets for an FDF file are reached, which is the same
    /// pair of numbers for the same reason: a file claiming more fields or deeper nesting than
    /// these is making a reader work rather than describing a form.
    fn record(&mut self) -> Option<usize> {
        if self.fields.len() >= MAX_FIELDS || self.path.len() > MAX_FIELD_DEPTH {
            self.owe("the field list is longer than this reader walks and was cut");
            return None;
        }
        let index = self.fields.len();
        self.fields.push(FdfField {
            name: self.path.join("."),
            value: None,
            // ISO 19444-1:2019 section 5.6.1 allows an import to change nothing about an existing
            // field except its value, so there are no flag entries in XFDF to read.
            flags: FlagChange::Unchanged,
            annotation_flags: FlagChange::Unchanged,
            options: None,
            // The same section, and the same sentence: an icon fit dictionary is not a value, so
            // XFDF states no element for one. Nor an appearance, nor an action — a change to
            // either is a change to something other than the field's value.
            icon_fit: None,
            appearance: None,
            appearance_reference: Vec::new(),
            actions: None,
            rich_value: None,
            owed: Vec::new(),
        });
        Some(index)
    }

    /// One `<value-richtext>`, onto the field it belongs to.
    ///
    /// XFDF 3.0's *The value and value-richtext elements in fields* (page 31) maps the element to
    /// the `/RV` entry, and plain text inside it to the `/V` entry; its *value-richtext* (page 36)
    /// says the element holds the field's value formatted as rich text. So markup becomes Table
    /// 249's `/RV`, and the value the field takes where the file states no `<value>` beside it is
    /// that string's characters — §12.7.5.3's text, which Table 231 bit 26 has the `/RV` specify.
    /// A `<value>` stated beside it stands, and the layout draws the `/RV` only where its
    /// characters are that value's (ADR 1635). ADR 1648.
    fn rich_value(&mut self, rich: RichValue, source: &str) {
        let Some(field) = self.fields.get_mut(rich.field) else {
            return;
        };
        let value = if rich.has_elements {
            // not a repair: a slice at offsets this reader's own parse found, not a value the
            //   file states.
            let markup = source
                .get(rich.markup.0..rich.markup.1)
                .unwrap_or_default()
                .trim();
            field.rich_value = Some(markup.to_owned());
            crate::rich_text::characters(markup)
        } else {
            Some(rich.text)
        };
        if field.value.is_none()
            && let Some(value) = value
        {
            field.value = Some(pdf_syntax::Object::String(
                pdf_syntax::text_string::encode_text_string(&value).into(),
            ));
        }
    }

    /// Records one sentence about what this file states and this reader does not apply.
    ///
    /// Once per kind, however many elements of that kind the file holds: a person reading the
    /// list wants to know that annotations were not read, not how many times to be told.
    fn owe(&mut self, what: &'static str) {
        if !self.owed.contains(&what) {
            self.owed.push(what);
        }
    }

    /// The file, with what it states this program does not apply named on `owed`.
    ///
    /// `source` is the file's text, which a `<contents-richtext>`'s markup is taken from.
    fn finish(mut self, source: &str) -> FormsData {
        let annotations = annotations::read(&self.captured, source, &mut self.owed);
        for rich in std::mem::take(&mut self.rich_values) {
            self.rich_value(rich, source);
        }
        let identifier = match self.ids {
            [Some(original), Some(modified)] => Some([original, modified]),
            // Half an identifier compared against a whole one would answer, which is
            // `forms_data::identifier`'s rule and is this one for the same reason.
            _ => None,
        };
        FormsData {
            // The IANA registration of `application/xfdf`, written by the committee that owns ISO
            // 19444-1, states the reason there is no number to read: "XFDF does not define an
            // explicitly encoded version number for XFDF into the XML data."
            version: None,
            conforms_to: None,
            source: self.source,
            identifier,
            fields: self.fields,
            // Section 5.4.1: there is no XFDF equivalent for the Status, Encoding, Target,
            // Pages or EmbeddedFDFs keys, so their absence here is that sentence rather than a
            // gap — the format states no element carrying another XFDF file inside one.
            status: None,
            // Section 5.5.2 makes the file UTF-8, so its values arrive as characters rather than
            // as bytes in some registered character set; the reader stores each as a text
            // string, and `TextStrings` is the entry that says so.
            encoding: Encoding::TextStrings,
            annotations,
            pages: Vec::new(),
            target: None,
            embedded: Vec::new(),
            // XFDF's `javascript` element is not read into this program's model of a form file.
            scripts: crate::forms_data::FdfScripts::default(),
            owed: self.owed,
        }
    }
}

/// A field's value once one more `<value>` has been read inside it.
///
/// XFDF 3.0's `field` element (`doc/XFDF_Spec_3.0.pdf`, page 36) has the content model
/// `( field* | value* | (value? & value-richtext?) )`,
/// so a field may hold several `<value>` elements, and each is one of the text strings ISO 32000-2
/// §12.7.5.4 makes the `/V` of a choice field with several items selected an array of. The first
/// value is a string, as a text field's or a single choice's is; the second makes it an array of
/// the two, and each later one is appended in document order.
fn selected(before: Option<pdf_syntax::Object>, value: pdf_syntax::Object) -> pdf_syntax::Object {
    match before {
        None => value,
        Some(pdf_syntax::Object::Array(items)) => {
            pdf_syntax::Object::Array(items.iter().cloned().chain([value]).collect())
        }
        Some(first) => pdf_syntax::Object::Array([first, value].into()),
    }
}

/// An `<ids>` attribute's hexadecimal, as the bytes §14.4's identifier is made of.
///
/// `None` for anything that is not an even number of hexadecimal digits: section 5.4.1's example
/// writes each as 32 of them against an FDF `/ID` of two 16-byte strings, and half a byte is not
/// an identifier to compare with.
fn hex(text: &str) -> Option<Vec<u8>> {
    let digits: &[u8] = text.as_bytes();
    if digits.is_empty() || !digits.len().is_multiple_of(2) {
        return None;
    }
    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16)?;
            let low = (pair[1] as char).to_digit(16)?;
            // not a repair: two hexadecimal digits make at most 255, so the conversion cannot
            //   fail.
            u8::try_from(high.saturating_mul(16).saturating_add(low)).ok()
        })
        .collect()
}

/// Text as XML 1.0 carries it, and the first character of it that XML cannot carry, which is left
/// out with every other such one.
///
/// Section 2.4's markup characters become its predefined entities. The two places XFDF puts text
/// need different sets of them — an attribute value must not carry the delimiter it is quoted with
/// — so `quotes` says which is being written. The apostrophe is left alone: attribute values here
/// are written with QUOTATION MARK, and a character that is not markup in the context it appears
/// in is not escaped in it.
///
/// A white space character a reader would change is written as a character reference, which no
/// reader changes: the CARRIAGE RETURN, which section 2.11 has every reader give back as a LINE
/// FEED, and in an attribute the tab and the LINE FEED too, which section 3.3.3 has it give back
/// as a SPACE.
///
/// Section 2.2's `Char` admits no other control character below SPACE and neither U+FFFE nor
/// U+FFFF, as itself or by reference, so a file holding one is not XML and nothing in it is read.
/// XFDF 3.0's octal escape is for strings whose encoding is unknown, which a name and a value are
/// not, and its reader would give back the four characters of the escape (ADR 9799).
pub(crate) fn escape(text: &str, quotes: bool, out: &mut String) -> Option<char> {
    let mut left_out = None;
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if quotes => out.push_str("&quot;"),
            '\r' => out.push_str("&#xD;"),
            '\n' if quotes => out.push_str("&#xA;"),
            '\t' if quotes => out.push_str("&#x9;"),
            '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {
                left_out = left_out.or(Some(character));
            }
            other => out.push(other),
        }
    }
    left_out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat form in the shape ISO 19444-1:2019 section 5.6.2 lays out: the prologue section
    /// 5.5.2 requires, then `<f>`, `<ids>` and `<fields>` in that order, with one `<value>` to a
    /// `<field>`.
    ///
    /// The *shape* is the specification's and the content is this test's. Every element and
    /// attribute here is the format's grammar, which is what the reader is being calibrated
    /// against; the names and values the standard's own figure uses are its expression, and this
    /// tree cites that text rather than copying it (`doc/third-party-data.md`).
    const FLAT_FORM: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
        <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n\
        <f href=\"invoices/march.pdf\"/>\n\
        <ids original=\"0F1E2D3C4B5A69788796A5B4C3D2E1F0\" \
        modified=\"00112233445566778899AABBCCDDEEFF\"/>\n\
        <fields>\n\
        <field name=\"Name\">\n\
        <value>Ada Lovelace</value>\n\
        </field>\n\
        <field name=\"Street\">\n\
        <value>12 Dorset Street</value>\n\
        </field>\n\
        <field name=\"CityState\">\n\
        <value>London, W1U</value>\n\
        </field>\n\
        </fields>\n\
        </xfdf>\n";

    /// The text of one field's value, as a target document would read it.
    fn value(data: &FormsData, name: &str) -> Option<String> {
        let field = data.fields.iter().find(|field| field.name == name)?;
        let bytes = field.value.as_ref()?.as_string()?;
        Some(pdf_syntax::text_string(bytes))
    }

    /// Section 5.6.2's three parts, read: the `<f href>`, the `<ids>` pair and three flat fields.
    #[test]
    fn a_simple_form_states_its_file_its_identifier_and_its_fields() {
        let data = read(FLAT_FORM.as_bytes()).expect("a form in section 5.6.2's shape");
        assert_eq!(data.source.as_deref(), Some("invoices/march.pdf"));
        assert_eq!(data.fields.len(), 3);
        assert_eq!(value(&data, "Name").as_deref(), Some("Ada Lovelace"));
        assert_eq!(value(&data, "Street").as_deref(), Some("12 Dorset Street"));
        assert_eq!(value(&data, "CityState").as_deref(), Some("London, W1U"));
        // Section 5.4.1 maps the two attributes onto the FDF `/ID` array's two byte strings, which
        // §14.4 makes sixteen bytes apiece written as thirty-two hexadecimal digits.
        let identifier = data.identifier.expect("the <ids> element");
        assert_eq!(identifier[0][0], 0x0f);
        assert_eq!(identifier[0].len(), 16);
        assert_eq!(identifier[1].len(), 16);
    }

    /// XFDF 3.0's `field` content model allows `value*`, and each `<value>` of a multiple-selection
    /// list box is one selected item: two make §12.7.5.4's array of two text strings, a third is
    /// appended, and a field with one stays a string.
    #[test]
    fn values_of_a_multiple_selection_import_as_an_array() {
        let file = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
            <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n\
            <fields>\n\
            <field name=\"two\"><value>A</value><value>C</value></field>\n\
            <field name=\"three\"><value>A</value><value>B</value><value>C</value></field>\n\
            <field name=\"one\"><value>B</value></field>\n\
            </fields>\n\
            </xfdf>\n";
        let data = read(file.as_bytes()).expect("a well-formed XFDF file");
        let items = |name: &str| -> Vec<String> {
            let field = data.fields.iter().find(|field| field.name == name);
            let value = field.and_then(|field| field.value.as_ref());
            value
                .and_then(pdf_syntax::Object::as_array)
                .map_or_else(Vec::new, |items| {
                    items
                        .iter()
                        .filter_map(pdf_syntax::Object::as_string)
                        .map(pdf_syntax::text_string)
                        .collect()
                })
        };
        assert_eq!(items("two"), ["A", "C"]);
        assert_eq!(items("three"), ["A", "B", "C"]);
        assert_eq!(value(&data, "one").as_deref(), Some("B"));
    }

    /// A reference no entity defines, in a value and in an attribute, is kept as written and
    /// owed once (ADR 3795); the five XML defines and a numeric one are read.
    #[test]
    fn a_reference_no_entity_defines_is_kept_and_owed() {
        let file = FLAT_FORM
            .replace("Ada Lovelace", "Ada &bogus; &amp; &#76;ovelace")
            .replace("name=\"Street\"", "name=\"St&reet;\"");
        let data = read(file.as_bytes()).expect("well formed but for the references");
        assert_eq!(
            value(&data, "Name").as_deref(),
            Some("Ada &bogus; & Lovelace")
        );
        assert!(data.fields.iter().any(|field| field.name == "St&reet;"));
        assert_eq!(data.owed, [KEPT_REFERENCE]);
        let plain = read(FLAT_FORM.as_bytes()).expect("the form");
        assert!(plain.owed.is_empty(), "{:?}", plain.owed);
    }

    /// ISO 19444-1:2019 section 5.6.3, which represents a hierarchical field name — conventionally
    /// written with full stops — as nested `field` elements.
    ///
    /// The same three fields as [`FLAT_FORM`] under one parent, and the assertion is §12.7.4.2's
    /// name rather than the nesting: what a target document is matched against is `Address.Name`,
    /// so a reader that walked the nesting and did not join it would import nothing and report no
    /// error.
    #[test]
    fn a_hierarchical_form_names_its_fields_with_the_full_stop() {
        let data = read(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n\
             <fields>\n\
             <field name=\"Address\">\n\
             <field name=\"Name\"><value>Ada Lovelace</value></field>\n\
             <field name=\"Street\"><value>12 Dorset Street</value></field>\n\
             <field name=\"CityState\"><value>London, W1U</value></field>\n\
             </field>\n\
             </fields>\n\
             </xfdf>\n"
                .as_bytes(),
        )
        .expect("a form in section 5.6.3's shape");
        let names: Vec<&str> = data
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "Address",
                "Address.Name",
                "Address.Street",
                "Address.CityState"
            ],
            "section 5.6.3's nesting is §12.7.4.2's dot notation, and the ancestor is a field of \
             its own exactly as an FDF /Kids node with a /T is"
        );
        assert_eq!(
            value(&data, "Address.Street").as_deref(),
            Some("12 Dorset Street")
        );
    }

    /// ISO 19444-1:2019 section 5.4.1 makes XFDF conform to the XML standard, so XML 1.0's
    /// predefined entities are the escaping — a value carrying an ampersand arrives as one
    /// character.
    #[test]
    fn a_values_entities_are_expanded_and_its_cdata_is_not() {
        let data = read(
            "<xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><fields>\
             <field name=\"a\"><value>Smith &amp; Sons &#65;</value></field>\
             <field name=\"b\"><value><![CDATA[raw &amp; <kept>]]></value></field>\
             </fields></xfdf>"
                .as_bytes(),
        )
        .expect("well-formed XFDF");
        assert_eq!(value(&data, "a").as_deref(), Some("Smith & Sons A"));
        assert_eq!(value(&data, "b").as_deref(), Some("raw &amp; <kept>"));
    }

    /// A `<field>` with no `<value>` states no value. XFDF 3.0's `field` element has the content
    /// model `( field* | value* | (value? & value-richtext?) )`, and its `value` "corresponds to
    /// the V key in the FDF field dictionary"; Table 249 makes that key optional and
    /// §12.7.8.3.2 replaces only "the values of the entries in the FDF field dictionary". So the
    /// field is read with no value, which an import reads as leaving the target's standing —
    /// the same answer an FDF `<< /T (name) >>` gives (ADR 3965).
    #[test]
    fn a_field_with_no_value_states_none_and_replaces_none() {
        let data = read(
            "<xfdf xmlns=\"http://ns.adobe.com/xfdf/\"><fields><field name=\"empty\"/>\
             </fields></xfdf>"
                .as_bytes(),
        )
        .expect("well-formed XFDF");
        assert_eq!(data.fields.len(), 1);
        assert_eq!(data.fields[0].name, "empty");
        assert!(data.fields[0].value.is_none());
    }

    /// Annotations and field data are read side by side: `<annots>` into the same
    /// [`FormsData::annotations`] an FDF file's `/Annots` fills, `<fields>` into its fields, and
    /// the markup inside a `<contents-richtext>` taken whole as Table 172's `/RC` rather than read
    /// as elements of the file (ADR 1297).
    #[test]
    fn annotations_are_read_beside_the_field_data() {
        let data = read(
            "<xfdf xmlns=\"http://ns.adobe.com/xfdf/\">\
             <annots><text page=\"0\" rect=\"1,2,3,4\"><contents-richtext>\
             <body xmlns=\"http://www.w3.org/1999/xhtml\"><p>rich &amp; <i>set</i></p></body>\
             </contents-richtext></text>\
             <highlight page=\"1\" rect=\"0,0,5,5\" coords=\"0,5,5,5,0,0,5,0\"/></annots>\
             <fields><field name=\"a\"><value>x</value></field></fields></xfdf>"
                .as_bytes(),
        )
        .expect("well-formed XFDF");
        assert_eq!(data.fields.len(), 1, "the field data is still imported");
        assert!(data.owed.is_empty(), "{:?}", data.owed);
        assert_eq!(data.annotations.len(), 2);
        assert_eq!(data.annotations[1].page, Some(1));
        let note = data.annotations[0]
            .dictionary
            .as_ref()
            .expect("a dictionary");
        let rich = note
            .get("RC")
            .and_then(pdf_syntax::Object::as_string)
            .map(pdf_syntax::text_string)
            .expect("/RC");
        // The markup as the file wrote it, entity reference and all: `/RC` is itself XML.
        assert_eq!(
            rich,
            "<body xmlns=\"http://www.w3.org/1999/xhtml\"><p>rich &amp; <i>set</i></p></body>"
        );
    }

    /// The two ways a file is not this format, told apart: XML that is some other document, and
    /// bytes that are not XML at all.
    #[test]
    fn a_file_that_is_not_xfdf_says_which_way_it_is_not() {
        assert_eq!(
            read(b"<html><body>no</body></html>"),
            Err(XfdfError::NotXfdf)
        );
        // `xmlparser` tokenizes a truncated file without complaint, so this is the case
        // [`read`]'s own balance check exists for: two elements opened and neither closed.
        assert!(matches!(
            read(b"<xfdf><fields>"),
            Err(XfdfError::Malformed(_))
        ));
        assert!(matches!(
            read(b"<xfdf><fields</xfdf>"),
            Err(XfdfError::Malformed(_))
        ));
        assert_eq!(read(&[0xff, 0xfe, 0x00]), Err(XfdfError::NotUtf8));
    }

    /// XML 1.0 section 2.4's markup characters, both ways round: escaped on the way out and
    /// expanded on the way back, so a value holding them survives a submission and an import.
    #[test]
    fn markup_characters_survive_being_written_and_read_again() {
        let mut written = String::new();
        assert_eq!(escape("a < b & c > d \"q\"", false, &mut written), None);
        assert_eq!(written, "a &lt; b &amp; c &gt; d \"q\"");
        let mut attribute = String::new();
        assert_eq!(escape("a \"b\"", true, &mut attribute), None);
        assert_eq!(attribute, "a &quot;b&quot;");
    }

    /// XML 1.0 sections 2.11 and 3.3.3 change white space a file writes bare, and section 2.2
    /// admits no other control character at all.
    #[test]
    fn white_space_a_reader_would_change_is_written_by_reference() {
        let mut written = String::new();
        assert_eq!(escape("a\rb\nc\td", false, &mut written), None);
        assert_eq!(written, "a&#xD;b\nc\td");
        let mut attribute = String::new();
        assert_eq!(escape("a\rb\nc\td", true, &mut attribute), None);
        assert_eq!(attribute, "a&#xD;b&#xA;c&#x9;d");
        let mut without = String::new();
        assert_eq!(
            escape("a\u{1}b\u{FFFF}c", false, &mut without),
            Some('\u{1}')
        );
        assert_eq!(without, "abc");
    }
}
