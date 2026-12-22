//! The interactive form's values, written as XFDF for ISO 19005-4 section 6.4.1's route.
//!
//! # What the clause asks, and what the held text lets it be
//!
//! ISO 19005-4 section 6.4.1 forbids the `/A` key in a widget annotation or field dictionary, and
//! names where a processor that removes the actions and still keeps a form's values or logic
//! keeps them: an XFDF embedded file, filed in the `EmbeddedFiles` name tree, whose file
//! specification states an `/AFRelationship` of `FormData`. ISO 19444-1 is the XFDF standard and
//! is not held (`doc/questions/A97`); what is held is Adobe's *XML Forms Data Format
//! Specification*, version 3.0, the document that became it, and everything below is read from
//! that text, cited by section and paraphrased under ADR 0187's discipline.
//!
//! **The held text has an element for a field's value and none for an action on a widget or a
//! field.** Its section 1's *Understanding Annotations* table lists `Widget` among the
//! annotations XFDF does not represent; its *PDF, FDF and XFDF* section says the FDF dictionary's
//! `JavaScript` entry has no XFDF equivalent; the `field` element's content model in section 2's
//! *Form Field Elements* is child fields or values and nothing else; and the one `Action` element
//! section 2 defines is a child of a `link` annotation's `OnActivation`, holding only `URI`,
//! `Launch`, `GoTo`, `GoToR` or `Named`. Writing a widget's `URI` action there would describe a
//! `Link` annotation the producer never wrote, which an import would create — `CLAUDE.md`'s
//! authoring line, crossed in a file rather than on a page. So this module writes the half of the
//! clause's *values or logic* the held text can carry: every named field and the value it states.
//! The actions go, and the report says so (`doc/adr/9407`).
//!
//! # The document it writes
//!
//! Section 2's `xfdf` element, with the required `xml:space="preserve"` and the namespace every
//! example in section 1 states, holding one `fields` element. Neither `f` nor `ids` is written:
//! `f` names by path the PDF the data was exported from, and the file this one is embedded in has
//! no path a reader could resolve; `ids` identifies "the source or target file designated by the
//! `f` element", which is then none.
//!
//! **Every byte of the value text is the producer's.** A field's `/T` becomes its `name`
//! attribute and its `/V` and `/RV` become `value` and `value-richtext`, with no value computed,
//! formatted or defaulted: a field stating no value is written with none, and a value this module
//! cannot read as text is counted in [`FormData::unread`], so that the report never says of it that
//! it was kept.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::{Document, FilterRefusal, StreamRefusal};

use super::decision::Because;

/// The name the XFDF file is filed under, §7.9.6's key and §7.11.2's file name.
pub(super) const FILE_NAME: &str = "form-data.xfdf";

/// The media type the XFDF file's stream states.
///
/// ISO 32000-2 §14.13.2 requires a valid MIME type in the stream's `/Subtype` and names the
/// value for one not known:
///
/// > If the MIME type is not known, the value " application/octet-stream " shall be used.
///
/// Neither the held XFDF text nor ISO 32000-2 states a media type for XFDF, so none is known from
/// the texts this tree reads, and the clause's own value stands in.
pub(super) const MEDIA_TYPE: &str = "application/octet-stream";

/// The sentence a person is owed where the actions went and the form's values were kept as XFDF.
///
/// Unlike [`super::attach::PRESERVED_AS_AN_ATTACHMENT`], **this one states a loss**: what the
/// operator's `preserve` keeps is the form's values, and the actions it was asked about are not in
/// the file, because the held XFDF text has no element for them (`doc/adr/9407`).
pub const PRESERVED_AS_XFDF: &str = "the actions on this document's widgets and fields are \
     removed and stop working; the form's field values are kept as an XFDF file embedded in the \
     archive with the relationship FormData, as ISO 19005-4 section 6.4.1 has a processor do, and \
     the actions are not in it, because XFDF has no element for an action on a widget or a field; \
     a value that could not be read as text is not in it either, and the file's description counts \
     any there were";

/// Why a document with no interactive form has no XFDF to keep.
pub(super) const NO_FORM: &str = "ISO 19005-4 section 6.4.1 keeps a form's values as XFDF, and \
     this document's catalog states no interactive form dictionary with a Fields array (ISO \
     32000-2 §12.7.3), so there is no form whose values a file could keep";

/// Why a field tree nested past [`MAX_DEPTH`] is not written.
pub(super) const TOO_DEEP: &str = "the interactive form's field hierarchy nests deeper than this \
     converter follows, so its values are not written as XFDF rather than written in part";

/// Why a field tree naming one field twice is not written.
pub(super) const CYCLE: &str = "the interactive form's field hierarchy reaches one field \
     dictionary twice, which ISO 32000-2 §12.7.4.1's tree does not, so its values are not written \
     as XFDF rather than written twice";

/// Why a form whose values are past [`MOST_BYTES`] is not written.
pub(super) const PAST_THE_BOUND: &str = "the interactive form's fields and values, each written \
     under every field that states or inherits it, are larger than the XFDF file this conversion \
     writes (16 777 216 bytes read and written together), so they are not written as XFDF rather \
     than written in part";

/// The bytes one form may cost, those read for its names and values and those written into the
/// file counted together.
///
/// A bound rather than a reading (`CLAUDE.md`'s third principle). ISO 32000-2 §12.7.4.1's Table 226
/// makes `/V` inheritable and any two fields may name one stream, so what an honest reading writes
/// is a product of two sizes the file states, and only its total can be bounded. Read bytes are
/// charged as well as written ones because a stream decodes to more than the file holds, and
/// because what is read and then not written would otherwise cost nothing.
const MOST_BYTES: usize = 1 << 24;

/// How deep a field hierarchy is followed.
///
/// §12.7.4.1 states no limit. This one is the resource budget `CLAUDE.md`'s third principle asks
/// for, against a hostile tree of directly nested `/Kids` that a visited set cannot catch, and it
/// is far past any form a person fills in.
const MAX_DEPTH: usize = 64;

/// The XFDF file of a form's values, and what it holds, for the report.
pub(super) struct FormData {
    /// The file, UTF-8 as the held text's *Double byte characters* section states XFDF is.
    pub(super) bytes: Vec<u8>,
    /// The fields written, each named by its `/T`.
    pub(super) fields: usize,
    /// The `value` and `value-richtext` elements written among them.
    pub(super) values: usize,
    /// The field dictionaries passed over for stating no `/T`, so naming nothing a `field`
    /// element could carry.
    pub(super) unnamed: usize,
    /// The values stated and not written, because they are of a type §12.7.5 gives no field's
    /// value or are streams whose data does not decode.
    pub(super) unread: usize,
    /// The values written whose stream is damaged, each as far as its data goes.
    pub(super) cut_short: usize,
}

/// The values of the interactive form `catalog` states, as an XFDF file.
///
/// # Errors
///
/// [`NO_FORM`] where the catalog states no `/AcroForm` with a `/Fields` array, [`CYCLE`] and
/// [`TOO_DEEP`] where the field hierarchy is not a tree this module will walk, and
/// [`PAST_THE_BOUND`] where the form costs more than [`MOST_BYTES`].
pub(super) fn of_the_form(
    document: &Document,
    catalog: Option<&Dictionary>,
) -> Result<FormData, Because> {
    let form = catalog.map(|catalog| document.get_key(catalog, "AcroForm"));
    let fields = form
        .as_ref()
        .and_then(Object::as_dict)
        .map(|form| document.get_key(form, "Fields"));
    let Some(roots) = fields.as_ref().and_then(Object::as_array) else {
        return Err(Because::NotBuiltYet(NO_FORM));
    };
    let mut writer = Writer {
        document,
        out: String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <xfdf xmlns=\"http://ns.adobe.com/xfdf/\" xml:space=\"preserve\">\n<fields>\n",
        ),
        seen: BTreeSet::new(),
        fields: 0,
        values: 0,
        unnamed: 0,
        unread: 0,
        cut_short: 0,
        left: MOST_BYTES,
    };
    for root in roots {
        writer.field(root, &Inherited::default(), 0)?;
    }
    writer.out.push_str("</fields>\n</xfdf>\n");
    Ok(FormData {
        bytes: writer.out.into_bytes(),
        fields: writer.fields,
        values: writer.values,
        unnamed: writer.unnamed,
        unread: writer.unread,
        cut_short: writer.cut_short,
    })
}

/// What a field takes from its ancestors.
///
/// ISO 32000-2 §12.7.4.1's Table 226 marks `/FT` and `/V` inheritable, so a terminal field stating
/// neither has its parent's; Table 228's `/RV` is not marked so and is read from the field alone.
#[derive(Default, Clone)]
struct Inherited {
    /// `/FT`, whose one value read here is `Sig`.
    signature: bool,
    /// `/V`, as the nearest ancestor states it.
    value: Option<Object>,
}

/// The walk over the field tree, writing as it goes.
struct Writer<'a> {
    document: &'a Document,
    out: String,
    seen: BTreeSet<ObjectId>,
    fields: usize,
    values: usize,
    unnamed: usize,
    unread: usize,
    cut_short: usize,
    /// What is left of [`MOST_BYTES`].
    left: usize,
}

impl Writer<'_> {
    /// Takes `bytes` from what the form may still cost.
    fn charge(&mut self, bytes: usize) -> Result<(), Because> {
        self.left = self
            .left
            .checked_sub(bytes)
            .ok_or(Because::NotBuiltYet(PAST_THE_BOUND))?;
        Ok(())
    }

    /// Writes markup or escaped text, charged before it is written.
    fn push(&mut self, written: &str) -> Result<(), Because> {
        self.charge(written.len())?;
        self.out.push_str(written);
        Ok(())
    }

    /// Writes `object` and the fields below it.
    fn field(&mut self, object: &Object, above: &Inherited, depth: usize) -> Result<(), Because> {
        if depth > MAX_DEPTH {
            return Err(Because::NotBuiltYet(TOO_DEEP));
        }
        if let Some(at) = object.as_reference()
            && !self.seen.insert(at)
        {
            return Err(Because::NotBuiltYet(CYCLE));
        }
        let resolved = self.document.resolve(object);
        let Some(dict) = resolved.as_dict() else {
            return Ok(());
        };
        // `name` is section 2's one required attribute of `field`, and Table 226's `/T` is what
        // it corresponds to and makes required. A node stating none is a widget annotation among
        // a terminal field's `/Kids` (Table 226's `Kids`), which is no field of its own; one that
        // is no widget breaks Table 226 and has no name to write, and is counted for the report.
        let name = self.document.get_key(dict, "T");
        let Some(name) = name.as_string() else {
            if self
                .document
                .get_key(dict, "Subtype")
                .as_name()
                .map(pdf_syntax::object::Name::as_bytes)
                != Some(b"Widget".as_slice())
            {
                self.unnamed = self.unnamed.saturating_add(1);
            }
            return Ok(());
        };
        let mut here = above.clone();
        if let Some(kind) = self.document.get_key(dict, "FT").as_name() {
            here.signature = kind.as_bytes() == b"Sig";
        }
        let own = self.document.get_key(dict, "V");
        if !matches!(own, Object::Null) {
            here.value = Some(own);
        }
        let kids = self.document.get_key(dict, "Kids");
        // One array may be the `/Kids` of many fields, so looking through it is charged each time.
        self.charge(kids.as_array().map_or(0, <[Object]>::len))?;
        let children: Vec<Object> = kids
            .as_array()
            .into_iter()
            .flatten()
            .filter(|kid| {
                self.document
                    .resolve(kid)
                    .as_dict()
                    .is_some_and(|kid| kid.get("T").is_some())
            })
            .cloned()
            .collect();
        self.fields = self.fields.saturating_add(1);
        self.charge(name.len())?;
        self.push("<field name=\"")?;
        self.push(&escape(&text(name)))?;
        self.push("\">")?;
        if children.is_empty() {
            self.values_of(dict, &here)?;
        } else {
            // Section 2's content model makes a `field` hold child fields or values, never both:
            // a value stated above a terminal field is that field's by Table 226's inheritance,
            // and is written there.
            self.push("\n")?;
            for child in &children {
                self.field(child, &here, depth.saturating_add(1))?;
            }
        }
        self.push("</field>\n")
    }

    /// Writes a terminal field's `value` and `value-richtext` elements.
    fn values_of(&mut self, dict: &Dictionary, here: &Inherited) -> Result<(), Because> {
        // Section 2's `value`: "Signature fields do not export a value", in the held text's
        // words paraphrased — a signature dictionary is no text a field element holds.
        if here.signature {
            return Ok(());
        }
        match here
            .value
            .as_ref()
            .map(|value| self.document.resolve(value))
        {
            Some(Object::Array(items)) => {
                self.charge(items.len())?;
                for item in items.iter() {
                    self.value(&self.document.resolve(item), "value")?;
                }
            }
            Some(value) => self.value(&value, "value")?,
            None => {}
        }
        // Table 228's `/RV`, a text string or a text stream, is section 2's `value-richtext`.
        let rich = self.document.get_key(dict, "RV");
        self.value(&rich, "value-richtext")
    }

    /// Writes one value as an `element`, or counts it as unread; a null states none (§7.3.9).
    fn value(&mut self, value: &Object, element: &str) -> Result<(), Because> {
        if matches!(value, Object::Null) {
            return Ok(());
        }
        let Some(text) = self.text_of(value)? else {
            self.unread = self.unread.saturating_add(1);
            return Ok(());
        };
        self.values = self.values.saturating_add(1);
        self.push("<")?;
        self.push(element)?;
        self.push(">")?;
        self.push(&escape(&lines(&text)))?;
        self.push("</")?;
        self.push(element)?;
        self.push(">")
    }

    /// One value as text: a string (§7.9.2.2), a text stream (§7.9.3), which §12.7.5.3 lets a text
    /// field's `/V` be and Table 228 its `/RV`, or a name (a check box's or radio button's state,
    /// §12.7.5.2.3); `None` for an object of any other type and a stream that does not decode.
    fn text_of(&mut self, value: &Object) -> Result<Option<String>, Because> {
        match value {
            Object::Name(name) => {
                self.charge(name.as_bytes().len())?;
                Ok(Some(name_text(name.as_bytes())))
            }
            Object::Stream(stream) => match self.document.decoded_within(stream, self.left) {
                Ok(decoded) => {
                    self.charge(decoded.data.len())?;
                    if decoded.damage.is_some() {
                        self.cut_short = self.cut_short.saturating_add(1);
                    }
                    Ok(Some(text(&decoded.data)))
                }
                Err(StreamRefusal::Filter {
                    why: FilterRefusal::TooLarge { .. },
                    ..
                }) => Err(Because::NotBuiltYet(PAST_THE_BOUND)),
                Err(_) => Ok(None),
            },
            other => {
                let Some(bytes) = other.as_string() else {
                    return Ok(None);
                };
                self.charge(bytes.len())?;
                Ok(Some(text(bytes)))
            }
        }
    }
}

/// §7.9.2.2's text string, decoded.
fn text(bytes: &[u8]) -> String {
    pdf_syntax::text_string::text_string(bytes)
}

/// A name's bytes as text.
///
/// Read as UTF-8 where they are a UTF-8 sequence. Bytes that are not are text of an unknown
/// encoding, and the held XFDF text's *String encoding conventions* recommend ISO-Latin1 for
/// exactly such bytes.
fn name_text(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&byte| char::from(byte)).collect(),
    }
}

/// A multi-line field's line ends as the held text's section 2 `value` element states them: each
/// newline in the PDF field becomes one line feed.
fn lines(value: &str) -> String {
    value.replace("\r\n", "\n").replace('\r', "\n")
}

/// Text escaped by the held XFDF text's *String encoding conventions*.
///
/// The tab, line feed and carriage return become character references, every other character
/// below U+0020 and those from U+007F to U+009F become a PDF literal string's octal escape, and
/// the four XML delimiters the convention lists become their named entities. Everything else is
/// written as itself, in UTF-8.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            control if control < '\u{20}' || ('\u{7f}'..='\u{9f}').contains(&control) => {
                // Writing into a `String` cannot fail, so the `write!` result is discarded deliberately.
                let _ = write!(out, "\\{:03o}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use pdf_syntax::Document;

    use super::{Because, FormData, MOST_BYTES, PAST_THE_BOUND, escape, lines, name_text};

    /// The XFDF of a form whose `/Fields` array holds `fields`, over `objects` from object 3 on.
    fn form(fields: &str, objects: &[String]) -> Result<FormData, Because> {
        use std::fmt::Write as _;
        let mut file = format!(
            "%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{fields}] \
             >> >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n"
        );
        for (number, object) in (3..).zip(objects) {
            let _ = write!(file, "{number} 0 obj\n{object}\nendobj\n");
        }
        file.push_str("trailer\n<< /Root 1 0 R >>\n");
        let document = Document::open(file.into_bytes()).expect("the fixture opens");
        super::of_the_form(&document, document.catalog().ok().as_ref())
    }

    /// The markup a form's file holds.
    fn markup(form: &FormData) -> &str {
        std::str::from_utf8(&form.bytes).expect("XFDF is UTF-8")
    }

    fn is_past_the_bound(written: &Result<FormData, Because>) -> bool {
        matches!(written, Err(Because::NotBuiltYet(why)) if *why == PAST_THE_BOUND)
    }

    /// Review 3185's K01: Table 226 makes `/V` inheritable, so 64 kids below one 1 MiB value are
    /// 64 MiB of file, which is past the bound and is refused by name; two are within it.
    #[test]
    fn an_inherited_value_is_charged_once_for_each_field_that_writes_it() {
        let value = "v".repeat(1 << 20);
        let under = |kids: usize| {
            let kids = "<< /T (a) >> ".repeat(kids);
            form(
                &format!("<< /T (p) /FT /Tx /V ({value}) /Kids [{kids}] >>"),
                &[],
            )
        };
        assert!(is_past_the_bound(&under(64)));
        let two = under(2).expect("two copies are within the bound");
        assert_eq!((two.fields, two.values), (3, 2));
        assert!(two.bytes.len() < MOST_BYTES);
    }

    /// One stream under many fields' `/RV` is decoded for each of them, and each is charged.
    #[test]
    fn a_shared_rich_value_is_charged_once_for_each_field_that_reads_it() {
        let stream = format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            1 << 20,
            "r".repeat(1 << 20)
        );
        let fields = "<< /T (a) /FT /Tx /RV 3 0 R >> ".repeat(64);
        assert!(is_past_the_bound(&form(&fields, &[stream])));
    }

    /// Items that are no value write nothing, and reading them once for every field that
    /// inherits their array is charged all the same.
    #[test]
    fn an_inherited_array_of_nothing_written_is_charged_for_the_reading() {
        let items = "0 ".repeat(1 << 20);
        let kids = "<< /T (a) >> ".repeat(64);
        let written = form(
            &format!("<< /T (p) /FT /Ch /V [{items}] /Kids [{kids}] >>"),
            &[],
        );
        assert!(is_past_the_bound(&written));
    }

    /// Review 3185's K02: a text field's `/V` may be a text stream (§7.9.3), and is written as a
    /// string is.
    #[test]
    fn a_value_stated_as_a_text_stream_is_written() {
        let stream = "<< /Length 13 >>\nstream\nstreamed text\nendstream".to_owned();
        let form = form("<< /T (long) /FT /Tx /V 3 0 R /RV 3 0 R >>", &[stream])
            .expect("the form is written");
        assert!(
            markup(&form).contains(
                "<field name=\"long\"><value>streamed text</value>\
                 <value-richtext>streamed text</value-richtext></field>"
            ),
            "{}",
            markup(&form)
        );
        assert_eq!((form.values, form.unread, form.cut_short), (2, 0, 0));
    }

    /// A value that is not text, or whose stream does not decode, is counted and not written.
    #[test]
    fn a_value_that_cannot_be_read_is_counted() {
        let stream = "<< /Filter /NoSuchDecode /Length 2 >>\nstream\nhi\nendstream".to_owned();
        let form = form(
            "<< /T (a) /FT /Tx /V 3 0 R >> << /T (b) /FT /Tx /V (kept) /RV 3 0 R >> \
             << /T (c) /FT /Tx /V 7 >> << /T (d) /FT /Tx >>",
            &[stream],
        )
        .expect("the form is written");
        assert_eq!((form.fields, form.values, form.unread), (4, 1, 3));
    }

    #[test]
    fn the_conventions_escapes_are_the_held_texts_table() {
        // The held XFDF text's *String encoding conventions* table, row by row.
        assert_eq!(escape("\t\n\r"), "&#x9;&#xA;&#xD;");
        assert_eq!(escape("\u{0}\u{8}\u{1f}"), "\\000\\010\\037");
        assert_eq!(escape("\u{7f}\u{9f}"), "\\177\\237");
        assert_eq!(escape("\"&<>"), "&quot;&amp;&lt;&gt;");
        assert_eq!(escape("Grüße あ"), "Grüße あ");
    }

    #[test]
    fn a_newline_in_a_field_becomes_one_line_feed() {
        assert_eq!(lines("a\r\nb\rc\nd"), "a\nb\nc\nd");
    }

    #[test]
    fn a_name_that_is_no_utf8_sequence_is_read_as_latin1() {
        assert_eq!(name_text(b"Yes"), "Yes");
        assert_eq!(name_text(b"Ja\xe4"), "Ja\u{e4}");
    }
}
