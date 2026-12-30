//! ISO 32000-2 §12.7.6.2's submission: the names and values, composed here and transmitted by
//! whoever has a network.
//!
//! > Upon invocation of a submit-form action, an interactive PDF processor shall transmit the
//! > names and values of selected interactive form fields to a specified uniform resource
//! > locator (URL).
//!
//! That sentence has two halves and this crate can do one of them. *Which* names and values,
//! in *which* format, to *which* URL by *which* method are all functions of the document, of
//! Tables 239 and 240, and of what a person has entered since the file opened — every one of
//! which is state this crate holds. *Transmitting* is a network request, and a crate that runs
//! under principle 3's sandbox has no network and is not going to be given one. So [`compose`]
//! produces the request whole — URL, method, media type, body — and hands it up as a value; a
//! host is what sends it, under a policy the host supplies, or declines it and says so. The
//! division is ADR 1062's, and it is the same one §12.6.4.8's URI and §12.7.6.4's import already
//! sit on: the core decides what the document asked for, the host decides whether this machine
//! does it.
//!
//! # The four formats, and which are composed
//!
//! §12.7.6.2 lists four — "HTML Form format", "Forms Data Format (FDF)", "XFDF, a version of FDF
//! based on XML as defined by ISO 19444-1", and "PDF (in this case, the entire document shall be
//! submitted rather than individual fields and values)". All four are composed:
//!
//! - **FDF** is §12.7.8's own structure and this crate already reads it; `fdf` writes the same
//!   thing — a `%FDF-` header, one catalog object, a trailer naming it — with the fields as
//!   Table 249's dictionaries, nested down `/Kids` exactly as §12.7.4.2's qualified names nest.
//! - **HTML Form format** is "described in the HTML 4.01 Specification", whose section 17.13.4
//!   defines both of the content types a form is submitted with: section 17.13.4.1's
//!   `application/x-www-form-urlencoded`, which `urlencoded` is, and section 17.13.4.2's
//!   `multipart/form-data`, which `multipart` is. The second is §12.7.5.3's, required of any
//!   submission holding a file-select control, and it is why [`Submission::media_type`] is a
//!   string rather than [`Format::content_type`]'s constant. That specification is not a document
//!   this tree holds a copy of; it is a free W3C Recommendation at
//!   <https://www.w3.org/TR/html401/interact/forms.html>, and the quotations below were taken
//!   from it rather than from any reader's behaviour.
//! - **XFDF** is that same field tree in ISO 19444-1's XML; `xfdf` writes it and
//!   [`crate::xfdf`] reads one back. That standard is a licensed text and this tree holds a
//!   preview of it, so the comments here cite its sections and paraphrase rather than quote
//!   (`doc/third-party-data.md`); ADR 1108 is the argument for what is built from it and what is
//!   not.
//! - **PDF** is the document with §7.5.6's update appended, which is what
//!   [`crate::view::ViewState::save`] already produces.
//!
//! # What is composed and what is owed, by flag
//!
//! Every flag of Table 240 is read, and each is either applied or named on
//! [`Submission::owed`], because a submission that silently dropped a flag the document set
//! would be trap 5's silence inside a feature otherwise built:
//!
//! | bit | name | here |
//! |---|---|---|
//! | 1 | `Include/Exclude` | applied, with Table 239's `/Fields` |
//! | 2 | `IncludeNoValueFields` | applied |
//! | 3 | `ExportFormat` | applied: HTML Form format against FDF, and §12.7.5.3 decides which of that format's two content types |
//! | 4 | `GetMethod` | applied; owed where set against a clear bit 3, which the table forbids, and where §12.7.5.3's body leaves a GET nowhere to put it |
//! | 5 | `SubmitCoordinates` | applied from the click, where there was one |
//! | 6 | `XFDF` | applied: `xfdf` writes the body, and it outranks bit 3 because bit 3 is meaningful only where it is clear |
//! | 7 | `IncludeAppendSaves` | applied: Table 246's `/Differences` holds what the update appended |
//! | 8 | `IncludeAnnotations` | applied: §12.7.8.3.4's annotation dictionaries, with Table 254's `/Page` |
//! | 9 | `SubmitPDF` | applied, by POST: beside bit 4 the document is still sent, and the reader told that bit 4's GET carries field names and values, not a document |
//! | 10 | `CanonicalFormat` | applied by `canonical_dates` to a field whose format or keystroke script is one of the library's date calls, the code its NOTE 1 names; owed by name for one that does not parse, states no year, or whose script is not one call |
//! | 11 | `ExclNonUserAnnots` | owed: the name it narrows by is the *server*'s, so bit 8's annotations are withheld whole rather than sent past the narrowing |
//! | 12 | `ExclFKey` | applied: it is what bit 14's `/F` is written against |
//! | 14 | `EmbedForm` | applied: §7.11.4's embedded file stream, minus the path Table 43 asks for and this crate has none of |
//!
//! **One is reported rather than applied and the table is why it cannot be**: bit 11's user name
//! is the *server*'s. Bit 10's dates are known only to ECMAScript, and the one-call scripts
//! `crate::aform` reads are that ECMAScript, so a date the library's call states is converted and
//! one a longer script states is named (ADR 1796). Every other row is
//! applied on the path the table makes it meaningful on — and where a document sets one the table
//! puts aside in the format it asked for, it is named on [`Submission::owed`] by its bit number
//! rather than obeyed or dropped. `excluded_by_xfdf` does that for bit 6's path and `Carried`
//! for the FDF one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

mod body;

use self::body::Body;
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use crate::action::{ResetTarget, SubmitForm};
use crate::appearance::{FLAG_FILE_SELECT, FLAG_NO_EXPORT, FLAG_REQUIRED, Field, FieldKind};
use crate::forms_data::MAX_FIELD_DEPTH;
use crate::view::{ViewState, widgets_by_field_name, widgets_under};

/// The request a submit-form action composes, ready for a host to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    /// Where to: Table 239's `/F`, with the form data appended as a query for an HTTP GET.
    pub url: String,
    /// How: Table 240 bit 4.
    pub method: Method,
    /// What the body is.
    pub format: Format,
    /// The media type a host puts on the request, which is the one to send.
    ///
    /// [`Format::content_type`] is the *format's* type and this is the *submission's*, and
    /// §12.7.5.3 is why the two are not always one string: a form holding a file-select control
    /// "shall use the MIME content type multipart / form-data", which carries RFC 2046 section
    /// 5.1.1's required `boundary` parameter and so cannot be a constant. Everywhere else this
    /// is exactly `format.content_type()`.
    pub media_type: String,
    /// The body. Empty for a GET, whose data is in [`Self::url`].
    pub body: Vec<u8>,
    /// How many fields the body names.
    pub fields: usize,
    /// What the action asked for that this composition does not do, one sentence each.
    ///
    /// A host prints these beside the request, because a person who pressed a button is owed
    /// the difference between what the document asked for and what was made.
    pub owed: Vec<String>,
}

/// Table 240 bit 4: "If set, field names and values shall be submitted using an HTTP GET request.
/// If clear, they shall be submitted using a POST request."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// An HTTP GET: the data is in the URL's query and the body is empty.
    Get,
    /// An HTTP POST: the data is the body.
    Post,
}

/// Which of §12.7.6.2's formats the body is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// "Forms Data Format (FDF), which is described in 12.7.8".
    Fdf,
    /// "HTML Form format (described in the HTML 4.01 Specification)".
    HtmlForm,
    /// "XFDF, a version of FDF based on XML as defined by ISO 19444-1", which
    /// [`crate::xfdf`] reads and `xfdf` writes.
    Xfdf,
    /// "PDF (in this case, the entire document shall be submitted rather than individual fields
    /// and values)".
    Pdf,
    /// XFA 3.3 page 859's `xdp`: a hybrid form's own event asked for its packets as chapter 23's
    /// XDP document, which [`compose_packaged`] writes.
    Xdp,
    /// XFA 3.3 page 859's `xml`: a hybrid form's own event asked for its data as page 149 unloads
    /// it, which [`compose_packaged`] writes.
    Xml,
}

impl Format {
    /// The media type of a body written in this format alone.
    ///
    /// [`Submission::media_type`] is what a host actually sends, and the two differ for one
    /// reason: §12.7.5.3 makes a form holding a file-select control `multipart/form-data`, whose
    /// RFC 2046 section 5.1.1 `boundary` parameter is a function of the body rather than of the
    /// format.
    ///
    /// Table 240 bit 9 states the third — "the MIME media type application/pdf as defined by
    /// Internet RFC 8118" — and HTML 4.01 section 17.13.4 states the second. ISO 32000-2 states
    /// FDF's itself, in §12.7.8.1:
    ///
    /// > FDF shall use the MIME media type application/vnd.fdf.
    ///
    /// so that is what is sent, although IANA also lists `application/fdf` for the same bytes:
    /// the specification is the source of truth, and a registry is evidence beside it (ADR 1291).
    /// ISO 32000-2 states none for XFDF, whose `application/xfdf` is the registry's — its
    /// registration names ISO Technical Committee 171, Sub-Committee 2, Working Group 8 as the
    /// body that standardizes XFDF, and makes `application/vnd.adobe.xfdf` a "\[d]eprecated
    /// alias".
    #[must_use]
    pub const fn content_type(self) -> &'static str {
        match self {
            Self::Fdf => "application/vnd.fdf",
            Self::HtmlForm => "application/x-www-form-urlencoded",
            Self::Xfdf => "application/xfdf",
            Self::Pdf => "application/pdf",
            Self::Xdp => "application/vnd.adobe.xdp+xml",
            Self::Xml => "text/xml",
        }
    }
}

/// Why a submission could not be composed at all.
#[derive(Debug, thiserror::Error)]
pub enum Refusal {
    /// Table 240 bit 9 asks for the document, and §7.5.6's update cannot be appended to it.
    #[error(
        "SubmitForm: the form asks for the whole document to be sent, and it cannot be written \
         (Table 240 bit 9 asks for the whole document, which cannot be written: {0})"
    )]
    Unsavable(#[from] crate::view::SaveError),
    /// §12.7.5.3's multipart body has no delimiter its own parts do not contain.
    ///
    /// HTML 4.01 section 17.13.4.2 requires that "\[p]art boundaries should not occur in any of
    /// the data" and says outright that "how this is done lies outside the scope of this
    /// specification". `MAX_BOUNDARY_TRIES` is how far this composition looks; a body that
    /// contains every delimiter it would try is one no server could split back into parts, and
    /// writing it anyway would hand over a request that silently means something else.
    #[error(
        "SubmitForm: the form cannot be sent, because no mark could be found to keep its parts \
         apart (§12.7.5.3's multipart/form-data body contains every delimiter this composition \
         can form, so no part boundary would separate it)"
    )]
    Undelimitable,
    /// An XFA `submit`'s `xdp` or `xml` body cannot be written from the document a save writes,
    /// for the reason it carries.
    #[error("the XFA form's {format} packaging (XFA 3.3 page 859) cannot be written: {why}")]
    Unpackaged {
        /// `xdp` or `xml`.
        format: &'static str,
        /// Why.
        why: String,
    },
}

/// The click that invoked the action, for Table 240 bit 5.
///
/// Two things and not three: the cursor in default user space, and the annotation it was over.
/// The rectangle the bit measures from is read here rather than passed in, because the bit
/// names a *particular* one — "the field's widget annotation rectangle" — where §12.6.4.8's
/// `/IsMap` names "the annotation with which the URI action is associated". The two are the
/// same annotation whenever a widget was pressed and different when a `/Link` carries the
/// action, and a caller handing over one rectangle for both would be answering the second
/// clause's question under the first clause's name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Click {
    /// The cursor, in default user space.
    pub point: (f32, f32),
    /// The annotation that was pressed, where the caller knows which.
    ///
    /// `None` for an action raised with no annotation under the pointer — an outline item, a
    /// navigation node — which Table 240 bit 5 has no rectangle to measure from and which
    /// [`Submission::owed`] therefore names.
    pub widget: Option<ObjectId>,
}

/// One field as it goes into the body.
struct Entry {
    /// §12.7.4.2's fully qualified name.
    name: String,
    /// Table 226's `/V`, resolved, or `None` for a field submitted "by name only".
    value: Option<Object>,
    /// The file this entry carries, where §12.7.5.3's `FileSelect` makes it a file-select
    /// control and this document holds the file it names.
    file: Option<SelectedFile>,
    /// Table 228's `/RV`, the rich text string of `value`, where the field states one that
    /// [`stated_rich`] lets travel beside it.
    rich: Option<String>,
    /// Whether the field is a multi-line text field, Table 231 bit 13, whose line ends XFDF
    /// writes in a way of its own.
    multiline: bool,
    /// Table 249's `/AP`, where the field is a push-button: [`submitted_appearance`], still
    /// naming this document's objects.
    appearance: Option<Dictionary>,
}

/// §12.7.5.3's file-select control, with the file the field's value names.
///
/// Table 231 bit 21 says "the text entered in the field represents the pathname of a file whose
/// contents shall be submitted as the value of the field", and the clause under it says what
/// *identifies* that file: "a file specification (7.11, "File specifications") identifying the
/// selected file". §7.11.1 gives a specification two forms, and only one of them carries the file
/// along — §7.11.4's embedded file stream, reached through Table 43's `/EF`. That is the one this
/// crate can read, and it is the only one: a specification in the string form names a path on a
/// filesystem `CLAUDE.md` principle 3 gives this process none of, and [`Submission::owed`] says
/// so by field name rather than submitting the pathname as though it were the contents.
struct SelectedFile {
    /// The specification's own name, for HTML 4.01 section 17.13.4.2's `filename` parameter —
    /// "\[t]he user agent should attempt to supply a file name for each submitted file".
    name: Option<String>,
    /// Table 44's `/Subtype`, the embedded file stream's own media type.
    ///
    /// HTML 4.01 section 17.13.4.2 asks for one and names the fallback: "the file input should be
    /// identified by the appropriate content type (e.g., "application/octet-stream")".
    media_type: String,
    /// §7.11.4's contents, decoded.
    bytes: Vec<u8>,
}

/// Composes §12.7.6.2's submission for one action over one document as this view shows it.
///
/// The clause's selection rules, in the order they bind:
///
/// > The NoExport flag in the field dictionary's Ff entry … takes precedence over the action's
/// > Fields array and Include/ Exclude flag. Fields whose NoExport flag is set shall not be
/// > included in a submit-form action.
///
/// > If the Include/Exclude flag is clear, the submission consists of all fields listed in the
/// > Fields array, along with any descendants of those fields in the field hierarchy. If the
/// > Include/Exclude flag is set, the submission shall consist of all fields in the document's
/// > interactive form except those listed in the Fields array.
///
/// > Fields with no value (that is, whose field dictionary does not contain a V entry) are
/// > ordinarily not included in the submission. The submit-form action's IncludeNoValueFields flag
/// > may override this behaviour. If this flag is set, such valueless fields shall be included in
/// > the submission by name only, with no associated value.
///
/// > For push-button fields submitted in FDF, the value submitted shall be that of the AP entry in
/// > the field's widget annotation dictionary. If the submit-form action dictionary contains no
/// > Fields entry, such pushbutton fields shall not be submitted.
///
/// A push-button of an action that states `/Fields` goes into an FDF with Table 249's `/AP`, its
/// appearance streams and what they reach copied as objects of that file (ADR 9913). The value of
/// every other field is "specified by the V entry" — whichever of the four statements about it this view holds
/// current, which is why this takes a [`ViewState`] and not a document alone.
///
/// # Errors
///
/// [`Refusal::Unsavable`] where Table 240 bit 9 asks for the document and the update cannot be
/// appended to it, and [`Refusal::Undelimitable`] where no delimiter tried is absent from a
/// multipart body.
pub fn compose(
    document: &Document,
    view: &ViewState,
    action: &SubmitForm,
    click: Option<&Click>,
) -> Result<Submission, Refusal> {
    let flags = action.flags;
    let mut owed = Vec::new();
    let table = widgets_by_field_name(document);
    xfa_validations(document, view, &table, &mut owed);

    // Table 240 bit 9: "If set, the document shall be submitted as PDF … If set, all other
    // flags shall be ignored except GetMethod." Read before bit 6 for that reason.
    if flags.submit_pdf() {
        return whole_document(document, view, action, owed);
    }
    let format = format_of(flags);
    let (xfdf_format, html) = (format == Format::Xfdf, format == Format::HtmlForm);
    if xfdf_format {
        excluded_by_xfdf(flags, &mut owed);
    }

    let chosen = chosen(document, view, action, format, &table, &mut owed);
    let mut entries = if flags.canonical_format() {
        canonical_dates(document, &table, chosen.entries, &mut owed)
    } else {
        chosen.entries
    };
    if !html {
        refuse_names_past_the_nesting(&mut entries, &mut owed);
    }
    let fields = entries.len();
    let (url, method, body, media_type) = if html {
        html_body(
            document,
            action,
            &table,
            click,
            chosen.file_select,
            &entries,
            &mut owed,
        )?
    } else if xfdf_format {
        (
            action.url.clone(),
            Method::Post,
            xfdf(document, &entries, &mut owed),
            format.content_type().to_owned(),
        )
    } else {
        let carried = Carried::read(document, view, action, &mut owed);
        (
            action.url.clone(),
            Method::Post,
            fdf(document, &entries, &carried, &mut owed),
            format.content_type().to_owned(),
        )
    };
    Ok(Submission {
        url,
        method,
        format,
        media_type,
        body,
        fields,
        owed,
    })
}

/// XFA 3.3's validations of a hybrid form, run where the form asks for them before a submit and
/// named on `owed` (ADR 2475).
///
/// Page 1340's `validate` option lists the activities a form validates before, `preSubmit` alone
/// by default, and page 447's standard submit processing runs the null test and the format test
/// over the whole form whatever the submit carries, so every field the form holds is tested, by
/// the value this view shows. The datatype test (page 386) is implied by the
/// field's value type and runs with them.
///
/// **They are named and not enforced.** Page 1340 has an error cancel the submit and a warning let
/// it go ahead, but nothing in §12.7.6.2 tells a processor to abandon a submit, and a refusal a
/// host cannot turn into a question is what `CLAUDE.md` principle 3 warns against: the same
/// shape as Table 227 bit 2's Required in [`chosen`], decided where the host's submit policy
/// can be told (ADR 1198). One entry per message the person is shown, as page 386's
/// `validationMessaging` groups them. A form this program does not lay out (the dynamic half,
/// Table 29's `/NeedsRendering`) is named as not validated rather than passed.
fn xfa_validations(
    document: &Document,
    view: &ViewState,
    table: &crate::view::FieldTable,
    owed: &mut Vec<String>,
) {
    let Some(stated) = crate::xfa::stated(document).filter(|stated| stated.resource) else {
        return;
    };
    let not_run = |why: &str| {
        format!("the document's XFA validations were not run before this submit: {why}")
    };
    if stated.needs_rendering {
        owed.push(not_run(
            "it asks to be regenerated when opened (Table 29's /NeedsRendering), so its XFA form \
             is a dynamic one",
        ));
        return;
    }
    let resource = match crate::xfa::Resource::read(document) {
        Some(Ok(resource)) => resource,
        Some(Err(error)) => {
            owed.push(not_run(&error.to_string()));
            return;
        }
        None => return,
    };
    if let Some(why) = resource.template.dynamic() {
        owed.push(not_run(&format!("its XFA form is a dynamic one: {why}")));
        return;
    }
    let fields = xfa_fields(document, view, table);
    owed.extend(
        resource
            .before_submit(&fields)
            .into_iter()
            .map(|message| message.join("; ")),
    );
}

/// Every field of `table` by its PDF name, with the value this view shows in the terms an XFA data
/// value needs: what XFA 3.3's validations before a submit or a print test (ADRs 2475, 7182).
pub(crate) fn xfa_fields(
    document: &Document,
    view: &ViewState,
    table: &crate::view::FieldTable,
) -> Vec<(String, crate::xfa::Change)> {
    table
        .iter()
        .filter_map(|(name, widgets)| {
            let widget = *widgets.first()?;
            let object = document.value_of(widget);
            let field = Field::read(document, object.as_dict()?, view.annotation(widget).value);
            if field.cyclic {
                return None;
            }
            Some((
                name.to_string(),
                xfa_change(document, field.value.as_ref())?,
            ))
        })
        .collect()
}

/// A field's `/V` in the terms an XFA data value needs, as the body would carry it: a button's
/// state is its name (§7.3.5), which is all the validations ask of one — whether it is empty.
fn xfa_change(document: &Document, value: Option<&Object>) -> Option<crate::xfa::Change> {
    use crate::xfa::Change;
    let text = |object: &Object| match document.resolve(object) {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    };
    let Some(value) = value else {
        return Some(Change::Cleared);
    };
    Some(match document.resolve(value) {
        Object::Null => Change::Cleared,
        Object::String(bytes) => Change::Text(pdf_syntax::text_string(&bytes)),
        Object::Array(items) => Change::Choices(items.iter().map(text).collect::<Option<_>>()?),
        Object::Name(state) if state.as_bytes() == crate::appearance::OFF => Change::Off,
        Object::Name(state) => Change::On(String::from_utf8_lossy(state.as_bytes()).into_owned()),
        _ => return None,
    })
}

/// §12.7.6.2's Table 240 bit 10, `CanonicalFormat`, over the entries a submission carries.
///
/// > (PDF 1.4) If set, any submitted field values representing dates shall be converted to the
/// > standard format described in 7.9.4, "Dates".
///
/// The bit's NOTE 1 says where a date is stated: "\[t]he interpretation of a form field as a date
/// is not specified explicitly in the field itself but only in the ECMAScript code that processes
/// it". That code is the field's Table 199 `/F` or `/K` script, and where it is one call of
/// `AFDate_Format`, `AFDate_FormatEx`, `AFDate_Keystroke` or `AFDate_KeystrokeEx` its picture says
/// that the field holds a date and how to read it — the same picture `crate::aform` formats the
/// field's display with. The format's picture is asked first, because it is the one that reads the
/// value to show it.
///
/// The value is written to the precision the picture states, field by field from the year, because
/// §7.9.4 lets a date stop early: "the year field (YYYY) shall be present and all other fields may
/// be present but only if all of their preceding fields are also present". No offset from UT is
/// written, since the field states none, and the clause's own reading of that absence — "the
/// relationship of the specified time to UT shall be considered to be GMT" — is said where the
/// picture states a time.
///
/// Named on `owed` by field rather than converted: a value its picture does not read, a picture
/// with no year, and a field whose script is longer than one call, whose ECMAScript this tier does
/// not interpret and which may or may not hold a date (trap 5). ADR 1796.
fn canonical_dates(
    document: &Document,
    table: &crate::view::FieldTable,
    entries: Vec<Entry>,
    owed: &mut Vec<String>,
) -> Vec<Entry> {
    let mut zoneless = false;
    let mut converted = Vec::with_capacity(entries.len());
    for mut entry in entries {
        let widget = table
            .get(&entry.name)
            .and_then(|widgets| widgets.first())
            .and_then(|widget| document.value_of(*widget).as_dict().cloned());
        let (picture, not_run) = match widget {
            Some(widget) => date_picture(document, &widget),
            None => (None, false),
        };
        if not_run {
            owed.push(format!(
                "a date is sent as it was typed and not in the form's own order (Table 240 bit \
                 10's CanonicalFormat: {}'s format or keystroke script is not one call of the \
                 library, so whether it holds a date is not read and its value is sent as it is)",
                entry.name
            ));
        }
        if let (Some(picture), Some(Object::String(bytes))) = (picture, entry.value.as_ref()) {
            let text = pdf_syntax::text_string(bytes);
            let stated = crate::aform::stated_date_fields(&picture);
            let moment = crate::aform::parse_date(&text, &picture);
            match moment {
                // An empty value states no date, and a field with none is sent as it is.
                _ if text.trim().is_empty() => {}
                _ if stated == 0 => owed.push(format!(
                    "a date is sent as it was typed and not in the form's own order (Table 240 \
                     bit 10's CanonicalFormat: {}'s picture {picture:?} states no year, which \
                     §7.9.4 requires of a date, so its value is sent as it is)",
                    entry.name
                )),
                Some(moment) => match pdf_date(moment, stated) {
                    Some(date) => {
                        zoneless |= stated > 3;
                        entry.value = Some(Object::String(
                            pdf_syntax::text_string::encode_text_string(&date).into(),
                        ));
                    }
                    None => owed.push(format!(
                        "a date is sent as it was typed and not in the form's own order (Table \
                         240 bit 10's CanonicalFormat: {}'s year is outside §7.9.4's four digits, \
                         so its value is sent as it is)",
                        entry.name
                    )),
                },
                None => owed.push(format!(
                    "a date is sent as it was typed and not in the form's own order (Table 240 \
                     bit 10's CanonicalFormat: {}'s value {text:?} is not a date under its \
                     picture {picture:?}, so it is sent as it is)",
                    entry.name
                )),
            }
        }
        converted.push(entry);
    }
    if zoneless {
        owed.push(
            "a date is sent with a time and without its time zone (Table 240 bit 10's \
             CanonicalFormat: a converted date states a time and no offset from UT, because the \
             field states none, and §7.9.4 reads a date with no UT information as GMT)"
                .to_owned(),
        );
    }
    converted
}

/// The date picture a field's `/F` or `/K` script states, and whether either is a script
/// `crate::aform` does not run.
fn date_picture(document: &Document, widget: &Dictionary) -> (Option<String>, bool) {
    use crate::aform::Trigger;
    use crate::aform::site::{Site, of_widget};
    let mut not_run = false;
    for trigger in [Trigger::Format, Trigger::Keystroke] {
        match of_widget(document, widget, trigger) {
            Site::Library(call) => {
                if let Some(picture) = call.date_picture() {
                    return (Some(picture), false);
                }
            }
            Site::NotRun(_) => not_run = true,
            Site::Absent => {}
        }
    }
    (None, not_run)
}

/// §7.9.4's `D:YYYYMMDDHHmmSS`, cut after the `fields` leading fields a picture states.
///
/// `None` for a year outside the four digits the clause gives it.
fn pdf_date(moment: crate::aform::DateTime, fields: usize) -> Option<String> {
    if !(0..=9999).contains(&moment.year) {
        return None;
    }
    let parts = [
        format!("{:04}", moment.year),
        format!("{:02}", moment.month),
        format!("{:02}", moment.day),
        format!("{:02}", moment.hour),
        format!("{:02}", moment.minute),
        format!("{:02}", moment.second),
    ];
    let stated: String = parts.iter().take(fields).map(String::as_str).collect();
    Some(format!("D:{stated}"))
}

/// An entry with the name an HTML form carries for it: Table 226's `/TM` where its field states
/// one, §12.7.4.2's fully qualified name where it does not.
struct Exported<'a> {
    /// The name written.
    name: String,
    /// The entry, whose own name is still the one reports use.
    entry: &'a Entry,
}

/// §12.7.6.2's "HTML Form format (described in the HTML 4.01 Specification)", composed.
///
/// A function of its own rather than a branch, because that specification's section 17.13.4 gives
/// the format *two* content types and §12.7.5.3 decides between them — so this is where three
/// clauses meet, and the arithmetic of which flag loses to which is theirs rather than
/// [`compose`]'s.
///
/// # Errors
///
/// [`Refusal::Undelimitable`], where no part boundary separates a multipart body.
fn html_body(
    document: &Document,
    action: &SubmitForm,
    table: &crate::view::FieldTable,
    click: Option<&Click>,
    file_select: bool,
    entries: &[Entry],
    owed: &mut Vec<String>,
) -> Result<(String, Method, Vec<u8>, String), Refusal> {
    let flags = action.flags;
    let format = Format::HtmlForm;
    if let Some(charset) = action
        .charset
        .as_deref()
        .filter(|charset| !charset.eq_ignore_ascii_case("utf-8"))
    {
        owed.push(format!(
            "the form is sent in the letters this program always writes (UTF-8), not the ones it \
             asks for (Table 239's /CharSet {charset} is not applied; names and values are \
             written in UTF-8)"
        ));
    }
    let placed = flags
        .submit_coordinates()
        .then(|| coordinates(document, table, click, owed))
        .flatten();
    // Table 226's `/TM`, "\[t]he mapping name that shall be used when exporting interactive form
    // field data from the document": the name an HTML form carries where the field states one.
    // The field is still *selected* by §12.7.4.2's name, which is what Table 239's `/Fields`
    // speaks (ADR 2965).
    let exported: Vec<Exported<'_>> = entries
        .iter()
        .map(|entry| Exported {
            name: table
                .get(&entry.name)
                .and_then(|widgets| widgets.first())
                .and_then(|widget| document.value_of(*widget).as_dict().cloned())
                .and_then(|widget| mapping_name(document, &widget))
                // not a repair: Table 226 makes `/TM` optional, and a field stating none is
                // exported under the name it is selected by, its fully qualified name (§12.7.4.2).
                .unwrap_or_else(|| entry.name.clone()),
            entry,
        })
        .collect();
    // §12.7.5.3: "For fields submitted in HTML Form format, the submission shall use the
    // MIME content type multipart / form-data, as described in Internet RFC 2045." The
    // condition is a file-select control being in the submission, not its file being
    // readable, so this is `Chosen::file_select` rather than a look at the entries.
    Ok(if file_select {
        // Two `shall`s the document has asked for at once, and they cannot both be met: an
        // HTTP GET carries its data in the URL and has no entity body for a media type to
        // describe. The specific one wins — bit 4 speaks about "field names and values" in
        // general and §12.7.5.3 about the control whose file is the reason there is a body
        // — and the general one goes to the host as a sentence.
        if flags.get_method() {
            owed.push(
                "the form carries a file, so it is sent in the way that can carry one (Table 240 \
                 bit 4's GetMethod asks for an HTTP GET, whose data is a URL query with no body; \
                 §12.7.5.3's file-select control requires a multipart/form-data body, so this is \
                 composed as a POST)"
                    .to_owned(),
            );
        }
        let (boundary, body) = multipart(document, &exported, placed.as_ref(), owed)?;
        (
            action.url.clone(),
            Method::Post,
            body,
            format!("multipart/form-data; boundary={boundary}"),
        )
    } else {
        let mut query = urlencoded(document, &exported, owed);
        if let Some(placed) = &placed {
            if !query.is_empty() {
                query.push('&');
            }
            // The name is escaped and the full stop the table puts after it is not: the
            // PERIOD is the format's punctuation rather than a character of the name.
            let mut prefix = String::new();
            if let Some(named) = &placed.named {
                escape(named.as_bytes(), &mut prefix);
                prefix.push('.');
            }
            let (across, down) = (placed.across, placed.down);
            let _ = write!(query, "{prefix}x={across}&{prefix}y={down}");
        }
        if flags.get_method() {
            (
                with_query(&action.url, &query),
                Method::Get,
                Vec::new(),
                format.content_type().to_owned(),
            )
        } else {
            (
                action.url.clone(),
                Method::Post,
                query.into_bytes(),
                format.content_type().to_owned(),
            )
        }
    })
}

/// Which of §12.7.6.2's four formats these flags ask for, with bit 9's already answered.
///
/// The table ranks them itself and this is that ranking, not a preference: bit 6's XFDF "shall be
/// used only if the `SubmitPDF` flags are clear", and bit 3's HTML Form format is "\[m]eaningful only
/// if the `SubmitPDF` and XFDF flags are clear" — so a document setting both 6 and 3 has asked for
/// XFDF, and [`excluded_by_xfdf`] is where it is told which of its bits the table put aside.
fn format_of(flags: crate::action::SubmitFlags) -> Format {
    if flags.xfdf() {
        Format::Xfdf
    } else if flags.export_format() {
        Format::HtmlForm
    } else {
        Format::Fdf
    }
}

/// Table 240 bit 9's whole document, which "shall be submitted rather than individual fields and
/// values".
///
/// §7.5.6's update over the file as it stands, which is `ViewState::save`'s — the same bytes a
/// person saving the document would get, and the reason the bit says every other flag is ignored:
/// there are no field names in this body to select between.
///
/// # Errors
///
/// [`Refusal::Unsavable`], where the update cannot be appended.
fn whole_document(
    document: &Document,
    view: &ViewState,
    action: &SubmitForm,
    mut owed: Vec<String>,
) -> Result<Submission, Refusal> {
    let written = view.save(document)?;
    // §12.7.5.3's Table 231 bit 14 keeps a password out of the file this writes, so the
    // submission carries less than the form holds; a person is owed that sentence.
    for name in written.withheld {
        owed.push(format!(
            "field {name}: it is a password and is left out of the document that is sent (ISO \
             32000-2: a Table 231 bit 14 password, whose value is not written into the document \
             submitted)"
        ));
    }
    // Bit 9 keeps bit 4 — "all other flags shall be ignored except GetMethod" — but bit 4 says only
    // how "field names and values" go by GET, and a whole document is neither: a GET carries its
    // data in the URL and has no body to carry `application/pdf` in. So the document goes by POST,
    // the one request that carries it, and the reader is told why (ADR 7697).
    if action.flags.get_method() {
        owed.push(
            "the whole document is sent in the way that can carry one (Table 240 bit 9 with bit 4 \
             (GetMethod): the document is sent by POST, because bit 4 defines a GET only for \
             field names and values and a GET has no body to carry a PDF)"
                .to_owned(),
        );
    }
    Ok(Submission {
        url: action.url.clone(),
        method: Method::Post,
        format: Format::Pdf,
        media_type: Format::Pdf.content_type().to_owned(),
        body: written.bytes,
        fields: 0,
        owed,
    })
}

/// Composes the body of a hybrid form's `submit` asking for XFA 3.3 page 859's `xdp` or `xml`
/// packaging (ADR 2771).
///
/// Page 447's note runs the validations "for the entire form, regardless of the actual content
/// submitted", so they are reported as for any submit-form action. The data is the document
/// [`ViewState::save`] writes — the one place §K.2's consistency of the `datasets` packet with the
/// `/V` entries is kept — and [`crate::xfa::Packaging`] writes the body from that file read back,
/// so the packets sent are the packets a person saving the form would get. A password field's
/// value, which the save keeps out, and a field the save could not write into the packet are named
/// as they are for a whole-document submission. Always a POST: page 858's element "describes how
/// to submit data to a host, using an HTTP POST operation".
///
/// # Errors
///
/// [`Refusal::Unsavable`] where the update cannot be appended, and [`Refusal::Unpackaged`] where
/// the saved document does not read back or holds no body this packaging can write.
pub fn compose_packaged(
    document: &Document,
    view: &ViewState,
    packaged: &crate::xfa::Packaged,
) -> Result<Submission, Refusal> {
    let (format, name) = match packaged.packaging {
        crate::xfa::Packaging::Xdp { .. } => (Format::Xdp, "xdp"),
        crate::xfa::Packaging::Xml => (Format::Xml, "xml"),
    };
    let mut owed = Vec::new();
    let table = widgets_by_field_name(document);
    xfa_validations(document, view, &table, &mut owed);
    let written = view.save(document)?;
    for name in &written.withheld {
        owed.push(format!(
            "field {name}: it is a password and is not sent (ISO 32000-2: a Table 231 bit 14 \
             password, whose value is not written into the data submitted)"
        ));
    }
    for (name, why) in &written.xfa_unkept {
        let shown = shown_name(document, &table, name);
        owed.push(format!(
            "field {shown}: its value is not in the XFA data submitted: {why}"
        ));
    }
    let unpackaged = |why: String| Refusal::Unpackaged { format: name, why };
    let saved = Document::open(written.bytes.clone()).map_err(|error| {
        unpackaged(format!(
            "the document a save writes does not read back: {error}"
        ))
    })?;
    let body = packaged
        .packaging
        .body(&saved, &written.bytes, &mut owed)
        .map_err(unpackaged)?;
    Ok(Submission {
        url: packaged.url.clone(),
        method: Method::Post,
        format,
        media_type: format.content_type().to_owned(),
        body: body.into_bytes(),
        // Like the whole document's, this body names no fields to count: it is the form's data.
        fields: 0,
        owed,
    })
}

/// What [`chosen`] read out of the form: the entries, and whether a file-select control is
/// among them.
///
/// The second is not derivable from the first. §12.7.5.3's media-type sentence is about the
/// *submission*, so a file-select field whose file this document does not carry still decides
/// what the body is written as while contributing no entry to it.
#[derive(Default)]
struct Chosen {
    /// The fields that go into the body, in the order [`selected_names`] gives them.
    entries: Vec<Entry>,
    /// Whether any selected field sets Table 231 bit 21.
    file_select: bool,
}

/// The fields that go into the body, with the values this view shows for them.
///
/// [`selected_names`] applies Table 239's array and Table 240 bit 1; this applies everything the
/// clause says about a field rather than about the action — `NoExport`, the push-button sentence,
/// the valueless-field sentence, and §12.7.5.3's file-select control.
fn chosen(
    document: &Document,
    view: &ViewState,
    action: &SubmitForm,
    format: Format,
    table: &crate::view::FieldTable,
    owed: &mut Vec<String>,
) -> Chosen {
    let flags = action.flags;
    let selected = selected_names(document, action, table);
    let mut chosen = Chosen::default();

    for name in &selected {
        let Some(widget) = table.get(name).and_then(|widgets| widgets.first()) else {
            continue;
        };
        let object = document.value_of(*widget);
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let field = Field::read(document, dict, view.annotation(*widget).value);
        // `name` addresses the field in what is submitted; `shown` is what a sentence to the
        // person calls it.
        let shown = &shown_name(document, table, name);
        if field.cyclic {
            owed.push(format!(
                "field {shown}: it is not sent, because the file does not say clearly what it \
                 belongs to (ISO 32000-2: its /Parent chain returns to a field it has already \
                 passed, so it is no hierarchy, §12.7.4.1's inheritance cannot be resolved and \
                 neither its flags nor its value are known)"
            ));
            continue;
        }
        if field.flags & FLAG_NO_EXPORT != 0 {
            continue;
        }
        if matches!(field.kind, Some(FieldKind::Button { toggling: false })) {
            if action.fields.is_some() && format == Format::Fdf {
                let appearance =
                    submitted_appearance(document, view.annotation(*widget), dict, shown, owed);
                if appearance.is_some() || flags.include_no_value_fields() {
                    chosen.entries.push(Entry {
                        name: name.clone(),
                        value: None,
                        file: None,
                        rich: None,
                        multiline: false,
                        appearance,
                    });
                }
            }
            continue;
        }
        // §12.7.5.3, under Table 231 bit 21: "If the FileSelect flag (PDF 1.4) is set, the field
        // shall function as a file-select control. In this case, the field's text represents the
        // pathname of a file whose contents shall be submitted as the field's value".
        //
        // Read here rather than beside the value, because the flag decides the HTML-form body's
        // media type whether or not there is a value behind it: the sentence that states the
        // media type is about the *submission*, and its condition is the flag.
        let file_select =
            matches!(field.kind, Some(FieldKind::Text)) && field.flags & FLAG_FILE_SELECT != 0;
        chosen.file_select |= file_select;
        let value = field
            .value
            .as_ref()
            .map(|value| resolved(document, shown, value, owed));
        // A stream that would not decode is a field whose value this reader does not know, which
        // is not the same as a field that has none: it is left out even where bit 2 is set.
        if matches!(value, Some(None)) {
            continue;
        }
        let value = value.flatten();
        // A cleared field — `FieldValue::Edited` with no value — and a field stating no `/V`
        // are the same thing to this clause: "whose field dictionary does not contain a V
        // entry".
        let Some(value) = value else {
            // §12.7.4.1's Table 227 bit 2, whose whole sentence is about this moment:
            //
            // > If set, the field shall have a value at the time it is exported by a submit-form
            // > action (see 12.7.6.2, "Submit-form action").
            //
            // The export is happening and the condition does not hold, so the clause is broken
            // by the file or by what a person has filled in, and this is the one place that can
            // see it. It is named rather than refused: nothing in the clause tells a processor
            // to abandon the submission, and a refusal a host cannot turn into a question is
            // what `CLAUDE.md` principle 3 warns against — `viewer_host::policy::may_submit` is
            // where a reader decides, and it decides better told (ADR 1198).
            // The flag as the document's own script last set it, over the file's (ADR 2980).
            let required = view
                .script_required(name)
                // not a repair: the script's flag, when it set one, stands over the file's; viewer
                // state, not a file value.
                .unwrap_or(field.flags & FLAG_REQUIRED != 0);
            if required {
                owed.push(format!(
                    "field {shown}: it must be filled in before the form is sent, and it is empty \
                     (Table 227 bit 2 makes it Required, so it shall have a value at the time it \
                     is exported, and it has none)"
                ));
            }
            if flags.include_no_value_fields() {
                chosen.entries.push(Entry {
                    name: name.clone(),
                    value: None,
                    file: None,
                    rich: None,
                    multiline: false,
                    appearance: None,
                });
            }
            continue;
        };
        if file_select {
            let selected = selected_file(document, view, (name, shown), &value, owed);
            file_entry(format, (name, shown), selected, &mut chosen.entries, owed);
            continue;
        }
        let widgets = table.get(name).map_or(&[][..], Vec::as_slice);
        let rich = stated_rich(document, dict, &value, shown, owed);
        chosen.entries.push(Entry {
            name: name.clone(),
            value: Some(exported(document, view, widgets, &field, value)),
            file: None,
            rich,
            multiline: matches!(field.kind, Some(FieldKind::Text)) && field.is_multiline(),
            appearance: None,
        });
    }

    chosen
}

/// The `/AP` a push-button submits: its widget's, or the one an FDF file imported in its place.
///
/// ISO 32000-2 §12.7.6.2:
///
/// > For push-button fields submitted in FDF, the value submitted shall be that of the AP entry in
/// > the field's widget annotation dictionary.
///
/// Table 249 has "the values of the N , R , and D entries shall all be streams", so an entry that
/// is a subdictionary of states, which a push-button has none of, is left out and named. `None`,
/// said on `owed`, where nothing is left.
fn submitted_appearance(
    document: &Document,
    annotation: crate::view::AnnotationView<'_>,
    widget: &Dictionary,
    shown: &str,
    owed: &mut Vec<String>,
) -> Option<Dictionary> {
    let stated = document.get_key(widget, "AP");
    let mut out = Dictionary::new();
    if let Some(appearance) = annotation.imported_appearance.or_else(|| stated.as_dict()) {
        for state in ["N", "R", "D"] {
            let Some(value) = appearance.get(state) else {
                continue;
            };
            match document.resolve(value) {
                Object::Stream(_) => {
                    out.insert(Name::new(state.as_bytes()), value.clone());
                }
                Object::Null => {}
                _ => owed.push(format!(
                    "push-button {shown}: this button is not sent (ISO 32000-2: its /AP's \
                     /{state} is not a stream, which Table 249 requires, so it is not submitted)"
                )),
            }
        }
    }
    if out.is_empty() {
        owed.push(format!(
            "push-button {shown}: this button is not sent (ISO 32000-2: its submitted value is \
             its /AP appearance streams, and it states none)"
        ));
        return None;
    }
    Some(out)
}

/// The field's Table 228 `/RV`, where it may travel beside `value`.
///
/// Table 249 gives an FDF field dictionary the same `/RV`, "\[a] rich text string", and §12.7.8.3.2
/// has importing a field replace "the corresponding entries in the field with the same fully
/// qualified name in the target document"; XFDF 3.0's *The value and value-richtext elements in
/// fields* (page 31) maps `<value-richtext>` onto the same entry. So a field's formatting crosses
/// either format only if it is written here, and the importers already read it back.
///
/// **It travels only where it is still the value's.** Table 231 bit 26 makes the rich text
/// string the value's formatted text, and a person's edit replaces `/V` and leaves the `/RV` the
/// file stated: sending that `/RV` would replace the target's with formatting of text the field no
/// longer holds. The comparison is the one the layout uses (`rich_text::same_characters`, ADR
/// 1635). A string that is not well formed is not sent either, because XFDF carries the markup as
/// elements and a reading that had to repair it does not know what it says. Each case is said in
/// `owed`. `/RV` is local to the terminal field (§12.7.4.1, ADR 2979), so it is read through
/// [`crate::inheritance::Inherited`].
fn stated_rich(
    document: &Document,
    widget: &Dictionary,
    value: &Object,
    shown: &str,
    owed: &mut Vec<String>,
) -> Option<String> {
    let stated = crate::inheritance::Inherited::of(document, widget).get(document, "RV");
    if stated.is_null() {
        return None;
    }
    let plain = text_of(value)?;
    let Some(markup) = crate::variable_text::value_text(document, &stated) else {
        owed.push(format!(
            "field {shown}: it is sent without its formatting (ISO 32000-2: its /RV is neither \
             the text string nor the text stream Table 228 requires, so its rich text is not \
             sent)"
        ));
        return None;
    };
    match crate::rich_text::well_formed_characters(&markup) {
        Some(characters) if crate::rich_text::same_characters(&characters, &plain) => Some(markup),
        Some(_) => {
            owed.push(format!(
                "field {shown}: it is sent without its formatting (ISO 32000-2: its /RV, Table \
                 228's rich text string, states other characters than the value sent, so the \
                 value goes without its formatting)"
            ));
            None
        }
        None => {
            owed.push(format!(
                "field {shown}: it is sent without its formatting (ISO 32000-2: its /RV is not \
                 well-formed rich text, so its formatting is not sent)"
            ));
            None
        }
    }
}

/// A field's value in the terms it is exported in, for every format a submission composes.
///
/// Two clauses give a value an export form distinct from what `/V` holds:
///
/// - §12.7.5.4 makes a two-element `/Opt` entry's first element "a text string representing the
///   export value that shall be used when exporting interactive form field data from the
///   document", while `/V` names the second, the displayed text — so a choice is exported by
///   [`choice_export`];
/// - Table 230's `/Opt` for a check box or a radio button is "an array of text strings
///   representing the export value of each annotation in the field", while `/V` is the
///   appearance-state name — so a button that is on is exported by [`button_export`], from the
///   widget the view shows on.
///
/// Every other value is exported as it stands.
fn exported(
    document: &Document,
    view: &ViewState,
    widgets: &[ObjectId],
    field: &Field,
    value: Object,
) -> Object {
    match field.kind {
        Some(FieldKind::Choice { .. }) => {
            let edited = widgets
                .first()
                .and_then(|widget| match view.annotation(*widget).value {
                    crate::view::FieldValue::Edited { indices, .. } => {
                        indices.map(<[usize]>::to_vec)
                    }
                    _ => None,
                });
            let indices = edited.or_else(|| stated_indices(document, field));
            choice_export(
                document,
                &crate::form::options(document, field),
                &value,
                indices.as_deref(),
            )
        }
        Some(FieldKind::Button { toggling: true }) => {
            let on = widgets.iter().position(|widget| {
                let object = document.value_of(*widget);
                object.as_dict().is_some_and(|dict| {
                    Field::read(document, dict, view.annotation(*widget).value)
                        .is_on(document, dict)
                })
            });
            let options = field
                .chain()
                .into_iter()
                .map(|source| document.get_key(source, "Opt"))
                .find(|options| options.as_array().is_some())
                // not a repair: no field in the chain states /Opt, so there are no options to map
                // from, an absent entry.
                .unwrap_or(Object::Null);
            button_export(document, &options, on).map_or(value, |export| {
                Object::String(pdf_syntax::text_string::encode_text_string(&export).into())
            })
        }
        _ => value,
    }
}

/// Table 234's `/I` as the field states it, up §12.7.4.1's chain: the selected options' indices.
fn stated_indices(document: &Document, field: &Field) -> Option<Vec<usize>> {
    let stated = field
        .chain()
        .into_iter()
        .map(|source| document.get_key(source, "I"))
        .find(|entry| entry.as_array().is_some())?;
    let read: Option<Vec<usize>> = stated
        .as_array()?
        .iter()
        .map(|index| {
            document
                .integer(&document.resolve(index), pdf_syntax::Site::WholeFile)
                .and_then(|index| usize::try_from(index).ok())
        })
        .collect();
    // Table 234 makes `/I` an array of zero-based indices; one holding anything else is read as
    // absent, the selection then taken from `/V`, and logged as `FIELD_ENTRY_UNUSABLE`.
    if read.is_none() {
        crate::form::field_entry_unusable(document);
    }
    read
}

/// §12.7.5.4: a choice field's `/V` — one text string or an array of them — with each displayed
/// label turned into its option's export value.
///
/// Table 234's `/I` is "the zero-based indices in the Opt array of the currently selected option
/// items", and "\[i]f the items identified by this entry differ from those in the V entry of the
/// field dictionary … the V entry shall be used". So an option `/I` names is exported where its
/// label is the value's, which is how two options sharing a label export their own values, and
/// otherwise the first option carrying the label stands for it. A label no option carries is an
/// editable combo box's typed text, which has no export value but itself.
pub(crate) fn choice_export(
    document: &Document,
    options: &[crate::form::Choice],
    value: &Object,
    indices: Option<&[usize]>,
) -> Object {
    // not a repair: the caller's own optional list of indices, not an entry the file states.
    let named: Vec<&crate::form::Choice> = indices
        .unwrap_or_default()
        .iter()
        .filter_map(|index| options.get(*index))
        .collect();
    let export = |label: &str, position: usize| -> Option<String> {
        let option = named
            .get(position)
            .filter(|option| option.label == label)
            .or_else(|| named.iter().find(|option| option.label == label))
            .copied()
            .or_else(|| options.iter().find(|option| option.label == label))?;
        option.export.clone()
    };
    let one = |item: &Object, position: usize| -> Object {
        let resolved = document.resolve(item);
        let Some(bytes) = resolved.as_string() else {
            return resolved;
        };
        match export(&pdf_syntax::text_string(bytes), position) {
            Some(export) => {
                Object::String(pdf_syntax::text_string::encode_text_string(&export).into())
            }
            None => resolved,
        }
    };
    match document.resolve(value) {
        Object::Array(items) => Object::Array(
            items
                .iter()
                .enumerate()
                .map(|(position, item)| one(item, position))
                .collect(),
        ),
        other => one(&other, 0),
    }
}

/// Table 230: the export value of the check box or radio button that is on — the `/Opt` element
/// at that widget's position among the field's widgets, which is the order §12.7.5.2.4's `/Kids`
/// gives them — or `None` where the field states no `/Opt`, no widget is on, or the element is no
/// text string, and the state name is then its own export value.
pub(crate) fn button_export(
    document: &Document,
    options: &Object,
    on: Option<usize>,
) -> Option<String> {
    let options = document.resolve(options);
    let option = document.resolve(options.as_array()?.get(on?)?);
    option.as_string().map(pdf_syntax::text_string)
}

/// §12.7.5.3's file-select control, written the way the format it is going into can carry it.
///
/// Three formats and three answers, each the clause's rather than a preference: an FDF may carry
/// §7.11.4's stream or name the file, HTML Form format carries the contents in a part, and ISO
/// 19444-1 section 5.4.1 gives XFDF no equivalent for either. A function of its own so that the
/// three sit beside each other and the one that cannot is visible as such.
fn file_entry(
    format: Format,
    (name, shown): (&str, &str),
    selected: Selected,
    entries: &mut Vec<Entry>,
    owed: &mut Vec<String>,
) {
    match format {
        // "For Forms Data Format (FDF) submission, the value of the V entry in the FDF
        // field dictionary … shall be a file specification (7.11, "File specifications")
        // identifying the selected file."
        Format::Fdf => match selected {
            // §7.11.1's dictionary form carrying §7.11.4's stream: an FDF has a body to
            // put an indirect stream in, so the contents travel rather than the name of
            // a file the server has no copy of.
            Selected::Carried(file) => entries.push(Entry {
                name: name.to_owned(),
                value: None,
                file: Some(file),
                rich: None,
                multiline: false,
                appearance: None,
            }),
            // §7.11.1's string form, "just the name of the target file in a standard
            // format". The pathname a person typed is written as typed: §7.11.2's
            // platform-independent spelling of a path is a host's knowledge of its own
            // filesystem, which this crate has none of. A choice, recorded.
            Selected::Elsewhere(pathname) => entries.push(Entry {
                name: name.to_owned(),
                value: Some(Object::String(pathname.into())),
                file: None,
                rich: None,
                multiline: false,
                appearance: None,
            }),
            Selected::Nothing => {}
        },
        // "For fields submitted in HTML Form format, the submission shall use the MIME
        // content type multipart / form-data, as described in Internet RFC 2045" — whose
        // part carries the file's *contents*, which is what `multipart` writes.
        Format::HtmlForm => match selected {
            Selected::Carried(file) => entries.push(Entry {
                name: name.to_owned(),
                value: None,
                file: Some(file),
                rich: None,
                multiline: false,
                appearance: None,
            }),
            // A pathname and no file. Submitting the pathname as the value would be the
            // wrong value under the right name — the clause asks for the contents — so
            // the field is named rather than guessed at.
            Selected::Elsewhere(pathname) => owed.push(format!(
                "field {shown}: a file-select control naming {}, a file outside this \
                 document, whose contents multipart/form-data would carry and this \
                 process has no filesystem to read",
                pdf_syntax::text_string(&pathname)
            )),
            Selected::Nothing => {}
        },
        // ISO 19444-1 section 5.4.1 gives XFDF equivalents for four FDF keys and none of
        // them is a place to put §7.11.4's stream, so neither of the two shapes an FDF
        // writes reaches this format. The entry still travels — [`xfdf`] names the field
        // rather than dropping it — and a pathname naming a file outside this document
        // is named here, where the same sentence is owed for the HTML form.
        Format::Xfdf => match selected {
            Selected::Carried(file) => entries.push(Entry {
                name: name.to_owned(),
                value: None,
                file: Some(file),
                rich: None,
                multiline: false,
                appearance: None,
            }),
            Selected::Elsewhere(pathname) => owed.push(format!(
                "field {shown}: it names a file outside this document, and that file is not sent \
                 (ISO 32000-2: a file-select control naming {}, a file outside this document, \
                 whose contents §12.7.5.3 submits as the field's value and this process has no \
                 filesystem to read)",
                pdf_syntax::text_string(&pathname)
            )),
            Selected::Nothing => {}
        },
        // None of these reaches this function: [`compose`] returns before choosing fields for
        // the whole document, and the two XFA packagings are [`compose_packaged`]'s.
        Format::Pdf | Format::Xdp | Format::Xml => {}
    }
}

/// What a file-select control's `/V` turned out to name.
///
/// §7.11.1 gives a file specification two forms, and this is the difference between them stated
/// where it decides what a submission can carry: the dictionary form may hold the file, and the
/// string form can only name it.
enum Selected {
    /// §7.11.4's embedded file stream the specification carries — the contents themselves.
    Carried(SelectedFile),
    /// A specification naming a file outside this document, with the bytes that name it.
    Elsewhere(Vec<u8>),
    /// No file specification, or one whose stream this reader could not decode. Whoever
    /// produced this has already put the sentence on [`Submission::owed`].
    Nothing,
}

/// Reads a file-select control's value as §7.11's file specification.
///
/// > A simple file specification shall give just the name of the target file in a standard format
/// > … It shall take the form of either a string or a dictionary.
///
/// Two forms and no third, which is why a `/V` that is a name or a number is [`Selected::Nothing`]
/// here although [`text_bytes`] would give characters for it: a name is not a file specification,
/// and submitting one as though it were would name a file the field never selected.
fn selected_file(
    document: &Document,
    view: &ViewState,
    (name, shown): (&str, &str),
    value: &Object,
    owed: &mut Vec<String>,
) -> Selected {
    // §12.7.5.3 wants the file's *contents* and §7.11.1's string form only names it, so the one
    // thing that can close the gap is a person having chosen the file and something outside this
    // crate having read it: `ViewState::choose_file` is where those bytes are, keyed by the same
    // fully qualified name this submission is composing under (ADR 1216).
    if let Some(chosen) = view.chosen_file(name) {
        return Selected::Carried(SelectedFile {
            name: Some(chosen.pathname.clone()),
            media_type: chosen
                .media_type
                .clone()
                // not a repair: HTML 4.01 section 17.13.4.2 names application/octet-stream where
                // no type is given, the same fallback an embedded file stream stating no Table 44
                // `/Subtype` gets below.
                .unwrap_or_else(|| "application/octet-stream".to_owned()),
            bytes: chosen.bytes.clone(),
        });
    }
    match document.resolve(value) {
        Object::String(bytes) => Selected::Elsewhere(bytes.to_vec()),
        Object::Dictionary(dict) => {
            let specification = crate::file_spec::FileSpec::from_dictionary(document, &dict);
            let Some(attachment) = crate::attachment::read(document, &dict, String::new()) else {
                if let Some(bytes) = specification.bytes {
                    return Selected::Elsewhere(bytes);
                }
                // Table 43 makes `/F` "[r]equired if the DOS, Mac, and Unix entries are all
                // absent", so a dictionary with none of them and no `/EF` identifies nothing.
                owed.push(format!(
                    "field {shown}: a file-select control whose value is a file specification \
                     naming no file at all, so nothing is submitted for it"
                ));
                return Selected::Nothing;
            };
            match document.decoded_stream_data_reported(&attachment.stream) {
                Ok(decoded) => Selected::Carried(SelectedFile {
                    name: specification.display_name(),
                    // Table 44's `/Subtype` is the stream's own media type where it states one.
                    // not a repair: HTML 4.01 section 17.13.4.2 names application/octet-stream
                    // where no type is given.
                    media_type: attachment
                        .media_type
                        .unwrap_or_else(|| "application/octet-stream".to_owned()),
                    bytes: decoded.data.to_vec(),
                }),
                // Trap 5: an embedded file that would not decode is a file whose contents this
                // reader does not know, which is not the same as a file of no bytes.
                Err(refusal) => {
                    owed.push(format!(
                        "field {shown}: a file-select control whose embedded file stream this \
                         reader could not decode ({refusal:?}), so the field is not submitted at \
                         all rather than submitted empty"
                    ));
                    Selected::Nothing
                }
            }
        }
        other => {
            owed.push(format!(
                "field {shown}: it names no file, so none is sent (ISO 32000-2: a file-select \
                 control whose value is {}, which §7.11.1 makes no file specification, so no file \
                 is submitted for it)",
                other.type_name()
            ));
            Selected::Nothing
        }
    }
}

/// The name a sentence to the person calls a field: [`crate::view::FieldName::shown`]'s, which
/// is Table 226's `/TU` where the field states one and `qualified` where it does not.
///
/// ISO 32000-2 §14.9.3: the alternative name "shall be used in place of the actual field name
/// when an interactive PDF processor identifies the field in a user-interface", and
/// [`Submission::owed`] is read by the person deciding whether to send. What is *submitted* keeps
/// the qualified name, which addresses the field for the program receiving it.
fn shown_name(document: &Document, table: &crate::view::FieldTable, qualified: &str) -> String {
    let alternative = table
        .get(qualified)
        .and_then(|widgets| widgets.first())
        .and_then(|widget| crate::view::alternative_name(document, *widget));
    // not a repair: ISO 32000-2 §14.9.3, as the doc comment says: the name shown is /TU where
    //   there is one, else the field's own name.
    alternative.unwrap_or_else(|| qualified.to_owned())
}

/// The fully qualified names the action selects, before `NoExport` and before values.
///
/// [`ResetTarget::Name`] is a prefix test, because a descendant's fully qualified name is its
/// ancestor's with `.` and more appended (§12.7.4.2); [`ResetTarget::Field`] is a walk down
/// `/Kids` to the widgets and back to their names, because a reference names a field that may
/// have several.
fn selected_names(
    document: &Document,
    action: &SubmitForm,
    table: &crate::view::FieldTable,
) -> Vec<String> {
    let Some(fields) = &action.fields else {
        return table.keys().map(ToString::to_string).collect();
    };
    // Each widget's field by its place in the table, so that the names are made as text only
    // for the fields the submit carries.
    let by_widget: BTreeMap<ObjectId, usize> = table
        .iter()
        .enumerate()
        .flat_map(|(index, (_, widgets))| widgets.iter().map(move |widget| (*widget, index)))
        .collect();
    let mut named: BTreeSet<usize> = table
        .at_or_below(fields.iter().filter_map(ResetTarget::name))
        .into_iter()
        .collect();
    named.extend(
        widgets_under(document, fields.iter().filter_map(ResetTarget::field))
            .iter()
            .filter_map(|widget| by_widget.get(widget).copied()),
    );
    table
        .keys()
        .enumerate()
        .filter(|(index, _)| named.contains(index) != action.flags.exclude())
        .map(|(_, name)| name.to_string())
        .collect()
}

/// A value with every reference followed, so that the body carries objects and not identities.
///
/// A stream is §12.7.5.3's "beginning with PDF 1.5, a stre am" form of a text value, and goes in
/// as the text it holds: an FDF has no object of this document's to refer to.
///
/// A stream this reader cannot decode — an unsupported filter, or one over the document's own
/// budget — is `None` and **not** an empty string. The two are different values and the second
/// one lies: it submits the field as though the person had left it blank, which is trap 5's
/// silence. Inside §12.7.5.4's array of selected values the same refusal drops that element and
/// keeps the others, because an array is a list of independent choices and the rest of them are
/// still what the person chose; either way the sentence goes on [`Submission::owed`], so a
/// shorter list is reported rather than merely shorter.
///
/// That array is one level deep, and an item that is itself an array is left out and named: it is
/// not the text string the clause makes an item, and an array may hold itself (ADR 9536).
fn resolved(
    document: &Document,
    shown: &str,
    value: &Object,
    owed: &mut Vec<String>,
) -> Option<Object> {
    let items = match document.resolve(value) {
        Object::Array(items) => items,
        stated => return stated_value(document, shown, stated, owed),
    };
    let mut nested = 0_usize;
    let mut sent = Vec::with_capacity(items.len());
    for item in items.iter() {
        match document.resolve(item) {
            // Counted here and said once: an array may name one such item as often as it likes.
            Object::Array(_) => nested = nested.saturating_add(1),
            stated => sent.extend(stated_value(document, shown, stated, owed)),
        }
    }
    if nested > 0 {
        owed.push(format!(
            "field {shown}: some of its choices could not be read and are not sent (ISO 32000-2: \
             {nested} of the {} items of its value are themselves arrays, where §12.7.5.4 makes \
             each a text string, so they are not submitted)",
            items.len()
        ));
    }
    Some(Object::Array(sent.into()))
}

/// One value [`resolved`] has followed to its object, which is no array.
fn stated_value(
    document: &Document,
    shown: &str,
    stated: Object,
    owed: &mut Vec<String>,
) -> Option<Object> {
    Some(match stated {
        Object::Stream(stream) => match document.decoded_stream_data_reported(&stream) {
            Ok(decoded) => Object::String(decoded.data.to_vec().into()),
            Err(refusal) => {
                owed.push(format!(
                    "field {shown}: its value is a stream this reader could not decode \
                     ({refusal:?}), so the field is not submitted at all rather than submitted empty"
                ));
                return None;
            }
        },
        other => other,
    })
}

/// The characters of a resolved value, as UTF-8, for a body that carries text rather than
/// objects. `None` for a value that is not text and not a name.
fn text_bytes(document: &Document, value: &Object) -> Option<Vec<u8>> {
    match document.resolve(value) {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes).into_bytes()),
        // A check box's or radio button's value is §12.7.5.2.3's appearance-state name, and
        // §7.3.5 makes a name's bytes the thing it is.
        Object::Name(name) => Some(name.as_bytes().to_vec()),
        _ => None,
    }
}

/// Most markup annotations one submission carries, which is what this program's own reader takes.
///
/// [`crate::forms_data::MAX_ANNOTATIONS`] is where an FDF this program *reads* stops, so writing
/// past it would compose a file this program would not read back whole. Trap 38's question has no
/// other answer here: ISO 32000-2 states no bound on Table 246's `/Annots`.
const MAX_ANNOTATIONS: usize = crate::forms_data::MAX_ANNOTATIONS;

/// How deep an annotation's own entries are examined for a reference into this document.
///
/// Table 172 and Table 166 nest two levels at most — `/BS`, `/BE`, `/ExData`, an `/AP` with its
/// `/N` subdictionary — so a value deeper than this is a file doing something the tables do not
/// describe, and it is treated as unportable rather than walked further.
const MAX_ENTRY_DEPTH: usize = 8;

/// §12.5.6.2's markup annotations, which Table 171's third column names one at a time.
///
/// The eighteen types whose `Markup` column says `Yes`, and Table 246's `/Annots` note is
/// consistent with them: the six subtypes it excludes — "Link, Movie, Widget, `PrinterMark`,
/// Screen, and `TrapNet`" — say `No` in that column.
const MARKUP: [&str; 18] = [
    "Text",
    "FreeText",
    "Line",
    "Square",
    "Circle",
    "Polygon",
    "PolyLine",
    "Highlight",
    "Underline",
    "Squiggly",
    "StrikeOut",
    "Caret",
    "Stamp",
    "Ink",
    "FileAttachment",
    "Sound",
    "Redact",
    "Projection",
];

/// What Table 240's bits 7, 8, 11, 12 and 14 put into an FDF beside its fields.
///
/// Every one of the three this carries is a reading of the *document*, which is why none of them
/// needed the network the whole clause was refused for: bit 7's `/Differences` and bit 14's
/// embedded file are both [`ViewState::save`]'s §7.5.6 update, and bit 8's annotations are
/// dictionaries the file already states.
///
/// **Bit 11 is the one that is genuinely somebody else's**, and §12.7.6.2's Table 240 says
/// whose:
///
/// > If set, it shall include only those markup annotations whose T entry … matches the name of
/// > the current user, as determined by the remote server to which the form is being submitted.
///
/// The name is *the server's* determination, and this program has none of its own either —
/// [`ViewState::add_markup`] writes no `/T` for exactly that reason. So the predicate cannot be
/// evaluated here, and of the two ways to be wrong about it only one breaks a `shall`: sending an
/// annotation that does not match breaks bit 11's *only*, and sending none breaks nothing the
/// clause states, since bit 11 is itself the narrowing of bit 8. The narrowing is therefore
/// applied to the whole set, and the sentence saying so goes to the host that has the server.
#[derive(Default)]
struct Carried {
    /// Table 246's `/Differences`, for bit 7.
    differences: Option<Vec<u8>>,
    /// The file itself, for bit 14's embedded file stream.
    embedded: Option<Vec<u8>>,
    /// Table 246's `/Annots`, for bit 8.
    annotations: Vec<Object>,
}

impl Carried {
    /// Reads every Table 240 flag an FDF submission answers past its field list.
    ///
    /// Bits 4 and 5 are here too and carry nothing: each "shall be used only when the
    /// `ExportFormat` flag is set", which in this branch it is not, so what they get is a sentence.
    fn read(
        document: &Document,
        view: &ViewState,
        action: &SubmitForm,
        owed: &mut Vec<String>,
    ) -> Self {
        let flags = action.flags;
        let mut carried = Self::default();
        if flags.get_method() {
            owed.push(
                "the form asks to be sent in a way that does not fit together (Table 240 bit 4's \
                 GetMethod is set against a clear ExportFormat, which the table forbids (\"if \
                 ExportFormat is clear, this flag shall also be clear\"); the FDF is sent by \
                 POST)"
                    .to_owned(),
            );
        }
        if flags.submit_coordinates() {
            owed.push(
                "the form asks to be sent in a way that does not fit together (Table 240 bit 5's \
                 SubmitCoordinates \"shall be used only when the ExportFormat flag is set\", and \
                 it is clear; no coordinates are written into the FDF)"
                    .to_owned(),
            );
        }
        carried.save(document, view, action, owed);
        carried.mark_up(document, view, action, owed);
        carried
    }

    /// Bits 7 and 14, which are one save between them.
    ///
    /// Table 246's `/Differences` row states the save as a requirement rather than as a
    /// convenience — "\[a]n incremental update shall be automatically performed just before the
    /// submission takes place, in order to capture all changes made to the document" — and bit
    /// 14's embedded file is "the PDF file from which the FDF is being submitted", which after
    /// that sentence is the same bytes. So [`ViewState::save`] runs once and both read it.
    fn save(
        &mut self,
        document: &Document,
        view: &ViewState,
        action: &SubmitForm,
        owed: &mut Vec<String>,
    ) {
        let flags = action.flags;
        // Bit 14 against bit 12 asks for an entry the same table forbids, and the forbidding one
        // wins: an `/F` written past "the submitted FDF shall exclude the F entry" would be the
        // one flag of the two that this composition chose to disobey.
        let embed = flags.embed_form() && !flags.exclude_f_key();
        if flags.embed_form() && flags.exclude_f_key() {
            owed.push(
                "the form asks to be sent in a way that does not fit together (Table 240 bit 14's \
                 EmbedForm asks that \"the F entry of the submitted FDF shall be a file \
                 specification containing an embedded file stream\" and bit 12's ExclFKey says \
                 \"the submitted FDF shall exclude the F entry\"; the exclusion is applied and \
                 the document is not embedded)"
                    .to_owned(),
            );
        }
        if !flags.include_append_saves() && !embed {
            return;
        }
        let written = match view.save(document) {
            Ok(written) => written,
            Err(why) => {
                owed.push(format!(
                    "what was changed in the document cannot be sent along (Table 240 bits 7 and \
                     14 need §7.5.6's update, which this document cannot be given: {why})"
                ));
                return;
            }
        };
        // §12.7.5.3's Table 231 bit 14 keeps a password out of what `save` writes, so an FDF
        // carrying that file carries less than the form holds — the same sentence
        // [`whole_document`] owes, for the same bytes.
        for name in &written.withheld {
            owed.push(format!(
                "field {name}: it is a password and is not in the document that is sent (ISO \
                 32000-2: a Table 231 bit 14 password, whose value is not in the document bytes \
                 this FDF carries)"
            ));
        }
        if flags.include_append_saves() {
            // "A stream containing all the bytes in all incremental updates made to the
            // underlying PDF document since it was opened" — so the file as it was opened is
            // where the stream starts, and everything `save` appended to it is the stream.
            let opened = document.bytes().len();
            match written.bytes.get(opened..) {
                Some(appended) if !appended.is_empty() => {
                    self.differences = Some(appended.to_vec());
                }
                _ => owed.push(
                    "nothing was changed in the document, so no change is sent (Table 240 bit 7's \
                     IncludeAppendSaves: the save appended nothing to the file as it was opened, \
                     so there is no /Differences stream to write)"
                        .to_owned(),
                ),
            }
        }
        if embed {
            // The gap [`embedded_file_spec`] argues, said out loud: the specification carries the
            // file and cannot name it.
            owed.push(
                "the document is sent along without a name (Table 240 bit 14's EmbedForm: the /F \
                 written carries the document as §7.11.4's embedded file stream and states no \
                 name for it, because Table 43's own /F is \"[a] file specification string of the \
                 form described in 7.11.2\" — a path on this machine, which this crate has none \
                 of)"
                .to_owned(),
            );
            self.embedded = Some(written.bytes);
        }
    }

    /// Bits 8 and 11, which decide between them whether any annotation goes.
    fn mark_up(
        &mut self,
        document: &Document,
        view: &ViewState,
        action: &SubmitForm,
        owed: &mut Vec<String>,
    ) {
        let flags = action.flags;
        match (
            flags.include_annotations(),
            flags.exclude_non_user_annotations(),
        ) {
            // Bit 8: "all markup annotations in the underlying PDF document".
            (true, false) => self.annotations = annotations(document, view, owed),
            (true, true) => owed.push(
                "none of your notes are sent, because which of them are yours is known to the \
                 server alone (Table 240 bit 11's ExclNonUserAnnots narrows bit 8's annotations \
                 to those whose /T \"matches the name of the current user, as determined by the \
                 remote server to which the form is being submitted\", and no part of this \
                 program knows that name; the narrowing is applied to all of them, so this FDF \
                 carries none)"
                    .to_owned(),
            ),
            (false, true) => owed.push(
                "the form asks to be sent in a way that does not fit together (Table 240 bit 11's \
                 ExclNonUserAnnots shall be used only when \"the IncludeAnnotations flag is \
                 set\", and bit 8 is clear; no annotations are written)"
                    .to_owned(),
            ),
            (false, false) => {}
        }
    }
}

/// Table 246's `/Annots` for Table 240 bit 8: every §12.5.6.2 markup annotation this document
/// holds, as §12.7.8.3.4 asks for them.
///
/// > Each annotation dictionary in an FDF file shall have a Page entry … that shall indicate the
/// > page of the source document to which the annotation is attached.
///
/// Table 254 gives that entry its origin — "\[t]he ordinal page number on which this annotation
/// shall appear, where page 0 is the first page" — which is the page *index*, not §7.7.3.3's
/// label and not the object number.
///
/// **The annotations a person added in this viewing session are here too**, and that follows from
/// the save above rather than from a preference: Table 246 has the update performed "just before
/// the submission takes place", so by the time this FDF names the document, the document contains
/// them. Leaving them out would submit a marked-up file beside an FDF that says it is unmarked.
/// For the same reason one a person deleted is not here, and one they moved or rewrote is here as
/// it is now ([`ViewState::as_saved`], ADR 10036). And the pages are those the save writes, the ones
/// an import added after the document's own ([`ViewState::pages_of`]), whose fields go with the
/// form's.
fn annotations(document: &Document, view: &ViewState, owed: &mut Vec<String>) -> Vec<Object> {
    let pages = view.pages_of(document);
    let mut ordinals: BTreeMap<ObjectId, usize> = BTreeMap::new();
    let mut out = Vec::new();
    let mut dropped = BTreeSet::new();
    let mut truncated = false;
    for ordinal in 0..pages.len() {
        let Some(page) = pages.get(ordinal) else {
            continue;
        };
        if let Some(id) = page.id {
            ordinals.insert(id, ordinal);
        }
        let listed = crate::annotation::page_annots(document, &page.dict);
        let Some(items) = listed.as_array() else {
            continue;
        };
        for item in items {
            let resolved = document.resolve(item);
            let Some(dict) = resolved.as_dict() else {
                continue;
            };
            if !is_markup(document, dict) {
                continue;
            }
            let Some(saved) = view.as_saved(document, item.as_reference(), dict) else {
                continue;
            };
            if out.len() >= MAX_ANNOTATIONS {
                truncated = true;
                break;
            }
            out.push(fdf_annotation(document, &saved, ordinal, &mut dropped));
        }
    }
    for added in view.additions() {
        if !is_markup(document, &added.dict) {
            continue;
        }
        let Some(&ordinal) = ordinals.get(&added.page) else {
            owed.push(
                "a note is not sent, because its page is not in this document (Table 240 bit 8: \
                 an annotation this reader added belongs to a page this document does not hold, \
                 so §12.7.8.3.4's required /Page could not be stated for it and it is not \
                 written)"
                    .to_owned(),
            );
            continue;
        };
        if out.len() >= MAX_ANNOTATIONS {
            truncated = true;
            break;
        }
        let saved = view.addition_as_saved(document, added);
        // What a script set on it is written over it by the save, as over one the file states.
        let Some(saved) = view.as_saved(document, Some(added.id), &saved) else {
            continue;
        };
        out.push(fdf_annotation(document, &saved, ordinal, &mut dropped));
    }
    if truncated {
        owed.push(format!(
            "there are too many notes to send them all (Table 240 bit 8: this document holds more \
             than {MAX_ANNOTATIONS} markup annotations, which is where the reader of an FDF in \
             this program stops, so the rest are not written)"
        ));
    }
    if !dropped.is_empty() {
        let keys: Vec<String> = dropped.into_iter().map(|key| format!("/{key}")).collect();
        owed.push(format!(
            "some of what the notes carry is not sent (Table 240 bit 8: {} left out of the \
             annotations written, because each names an object of this document and an FDF has no \
             object space of this document's)",
            keys.join(", ")
        ));
    }
    out
}

/// Whether Table 171's `Markup` column says `Yes` of this dictionary's `/Subtype`.
#[must_use]
pub fn is_markup(document: &Document, annotation: &Dictionary) -> bool {
    document
        .get_key(annotation, "Subtype")
        .as_name()
        .is_some_and(|subtype| MARKUP.iter().any(|markup| subtype == markup))
}

/// One annotation as §12.7.8.3.4 writes it: its own entries, and Table 254's `/Page`.
///
/// Table 166's `/P` is left out rather than carried, and the two entries are why: `/P` is "\[a]n
/// indirect reference to the page object with which this annotation is associated", where
/// `/Page` is an ordinal. An FDF that kept the reference would name an object of a file it is not
/// part of. `/StructParent` is left out for the same reason: it is a key into this document's
/// parent tree (§14.7.5.4), and the file it would arrive in has another or none (ADR 10366).
fn fdf_annotation(
    document: &Document,
    annotation: &Dictionary,
    ordinal: usize,
    dropped: &mut BTreeSet<String>,
) -> Object {
    let mut out = Dictionary::new();
    for (key, value) in annotation.iter() {
        if matches!(key.as_bytes(), b"P" | b"StructParent") {
            continue;
        }
        match portable(document, value) {
            Some(portable) => {
                out.insert(key.clone(), portable);
            }
            None => {
                dropped.insert(key.escaped());
            }
        }
    }
    out.insert(
        // not a repair: an ordinal this reader counted, widened to the integer a dictionary holds,
        // not a file value.
        Name::new(&b"Page"[..]),
        Object::Integer(i64::try_from(ordinal).unwrap_or(i64::MAX)),
    );
    Object::Dictionary(out)
}

/// One entry's value, resolved, or `None` where it is or contains something only this document
/// can resolve.
///
/// One hop and no more. Resolving keeps `/Contents 20 0 R` — a string somebody wrote in an
/// indirect object — and refuses `/AP`, whose value resolves to a dictionary of streams that
/// exist nowhere but this file. Following further would mean copying an object graph into a file
/// that has no room for one, and `/Popup` makes that concrete: its `/Parent` points back at the
/// annotation being written.
fn portable(document: &Document, value: &Object) -> Option<Object> {
    let resolved = document.resolve(value);
    (!names_an_object(&resolved, 0)).then_some(resolved)
}

/// Whether this value is, or holds anywhere inside it, something this document alone can resolve.
fn names_an_object(value: &Object, depth: usize) -> bool {
    if depth >= MAX_ENTRY_DEPTH {
        return true;
    }
    match value {
        Object::Reference(_) | Object::Stream(_) => true,
        Object::Array(items) => items
            .iter()
            .any(|item| names_an_object(item, depth.saturating_add(1))),
        Object::Dictionary(dict) => dict
            .iter()
            .any(|(_, value)| names_an_object(value, depth.saturating_add(1))),
        _ => false,
    }
}

/// One node of Table 249's `/Kids` tree, on the way to being written.
#[derive(Default)]
struct Node {
    /// Table 249's `/V`, where this node is a field with one.
    value: Option<Object>,
    /// §12.7.5.3's selected file, where this node is a file-select control and the document
    /// carries the file it names. Written as `/V`, a §7.11.3 specification around §7.11.4's
    /// embedded file stream, in place of the `value` above.
    file: Option<SelectedFile>,
    /// Table 249's `/RV`, beside `value`, where [`stated_rich`] let it travel.
    rich: Option<String>,
    /// [`Entry::multiline`].
    multiline: bool,
    /// [`Entry::appearance`].
    appearance: Option<Dictionary>,
    /// Whether this node is a field the submission names, as against an ancestor it passes
    /// through on the way to one.
    named: bool,
    /// Children, in first-seen order, by partial name.
    kids: Vec<(String, Node)>,
    /// Where in `kids` each partial name stands, so that finding one does not search its siblings.
    places: HashMap<String, usize>,
}

impl Node {
    /// The child with this partial name, made if absent.
    fn kid(&mut self, partial: &str) -> &mut Self {
        let index = if let Some(index) = self.places.get(partial) {
            *index
        } else {
            let index = self.kids.len();
            self.places.insert(partial.to_owned(), index);
            self.kids.push((partial.to_owned(), Self::default()));
            index
        };
        &mut self.kids[index].1
    }

    /// Table 249's dictionary for this node, allocating an object in `body` for any stream it
    /// needs.
    ///
    /// The body is written to rather than returned from because a file-select control's `/V` is
    /// "a file specification (7.11, "File specifications") identifying the selected file", and a
    /// specification that carries its file carries §7.11.4's *stream* — which §7.3.8 makes an
    /// indirect object, so the tree cannot hold it inline. A push-button's `/AP` is the same case;
    /// one that is not copied is named on `owed` and its field goes by name.
    fn dictionary(self, partial: &str, body: &mut Body<'_>, owed: &mut Vec<String>) -> Dictionary {
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"T"[..]),
            Object::String(pdf_syntax::text_string::encode_text_string(partial).into()),
        );
        if let Some(file) = self.file {
            let id = body.add(stream(
                embedded_file_dictionary(file.bytes.len(), &file.media_type),
                file.bytes,
            ));
            dict.insert(
                Name::new(&b"V"[..]),
                embedded_file_spec(id, file.name.as_deref()),
            );
        } else if let Some(value) = self.value {
            dict.insert(Name::new(&b"V"[..]), value);
            if let Some(rich) = self.rich {
                dict.insert(
                    Name::new(&b"RV"[..]),
                    Object::String(pdf_syntax::text_string::encode_text_string(&rich).into()),
                );
            }
        }
        if let Some(appearance) = &self.appearance {
            match body.copy(appearance) {
                Ok(copied) => {
                    dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(copied));
                }
                Err(why) => owed.push(format!(
                    "push-button {partial}: its picture is not sent (ISO 32000-2: its /AP \
                     appearance is not submitted: {})",
                    why.sentence()
                )),
            }
        }
        if !self.kids.is_empty() {
            dict.insert(
                Name::new(&b"Kids"[..]),
                Object::Array(
                    self.kids
                        .into_iter()
                        .map(|(name, kid)| Object::Dictionary(kid.dictionary(&name, body, owed)))
                        .collect(),
                ),
            );
        }
        dict
    }
}

/// §12.7.8's file, holding these fields and whatever Table 240 asked be carried with them.
///
/// §12.7.8.2.2's header, §12.7.8.2.3's body — Table 245's catalog with its Required `/FDF`,
/// holding Table 246's `/Fields` and, where this document's trailer states one, its `/ID`, plus
/// one indirect object for each stream [`Carried`] holds — §7.5.4's cross-reference table, and
/// §12.7.8.2.4's trailer, "\[t]he only required key is Root". The header's version is `1.2`, and
/// that is the only number available rather than a choice between several: the `application/fdf`
/// registration, written by ISO TC 171/SC 2, states that "\[o]nly a single version of FDF has ever
/// been defined, which is version 1.2 that was introduced with PDF 1.2".
///
/// **The cross-reference table is written even though §12.7.8.2.1 calls it optional**, and Table
/// 240 bits 7 and 14 are why: both put a stream in the body, bit 14's holds an entire PDF file,
/// and the bytes of that file contain `obj` and `endobj` of its own. A consumer that has to find
/// this file's objects by scanning would find those, so the optional table is what makes the body
/// unambiguous. `startxref` goes with it, since a table nothing points at is a table nobody
/// finds.
fn fdf(
    document: &Document,
    entries: &[Entry],
    carried: &Carried,
    owed: &mut Vec<String>,
) -> Vec<u8> {
    let root = tree(entries, owed);
    // Written to first by the field tree, whose file-select controls each need §7.11.4's stream
    // and whose push-buttons need their appearances.
    let mut body = Body::new(document);
    let mut fdf = Dictionary::new();
    fdf.insert(
        Name::new(&b"Fields"[..]),
        Object::Array(
            root.kids
                .into_iter()
                .map(|(name, kid)| Object::Dictionary(kid.dictionary(&name, &mut body, owed)))
                .collect(),
        ),
    );
    // Table 246's `/ID`: "taken from the ID entry in the file's trailer dictionary", where that
    // trailer states §14.4's pair of strings.
    if let Some(identifier) = pdf_syntax::serialize::file_identifier(document) {
        fdf.insert(
            Name::new(&b"ID"[..]),
            Object::Array(
                identifier
                    .into_iter()
                    .map(|stated| Object::String(stated.into()))
                    .collect(),
            ),
        );
    }
    if !carried.annotations.is_empty() {
        fdf.insert(
            Name::new(&b"Annots"[..]),
            Object::Array(carried.annotations.clone().into()),
        );
    }

    if let Some(differences) = &carried.differences {
        let id = body.add(stream(Dictionary::new(), differences.clone()));
        fdf.insert(Name::new(&b"Differences"[..]), Object::Reference(id));
    }
    if let Some(file) = &carried.embedded {
        let id = body.add(stream(
            embedded_file_dictionary(file.len(), "application/pdf"),
            file.clone(),
        ));
        fdf.insert(Name::new(&b"F"[..]), embedded_file_spec(id, None));
    }

    let mut out = b"%FDF-1.2\n".to_vec();
    let mut offsets = Vec::with_capacity(body.objects.len().saturating_add(1));
    for (index, object) in std::iter::once(&Object::Dictionary({
        let mut catalog = Dictionary::new();
        catalog.insert(Name::new(&b"FDF"[..]), Object::Dictionary(fdf));
        catalog
    }))
    .chain(body.objects.iter())
    .enumerate()
    {
        offsets.push(out.len());
        let mut header = String::new();
        let _ = writeln!(header, "{} 0 obj", index.saturating_add(1));
        out.extend_from_slice(header.as_bytes());
        let start = out.len();
        if let Err(refused) = pdf_syntax::write::object(object, &mut out) {
            // A §7.3.10 null in the object's place, said, rather than a number nobody stated.
            out.truncate(start);
            out.extend_from_slice(b"null");
            owed.push(format!(
                "object {} of the file is sent as null: {refused}",
                index.saturating_add(1)
            ));
        }
        out.extend_from_slice(b"\nendobj\n");
    }
    let table_at = out.len();
    let size = offsets.len().saturating_add(1);
    let mut tail = String::new();
    // §7.5.4: the first entry of the first subsection "shall be the one with object number 0",
    // "shall always have a generation number of 65,535" and "shall be the head of the linked list
    // of free objects".
    let _ = write!(tail, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(tail, "{offset:010} 00000 n ");
    }
    let _ = write!(
        tail,
        "trailer\n<< /Root 1 0 R /Size {size} >>\nstartxref\n{table_at}\n%%EOF\n"
    );
    out.extend_from_slice(tail.as_bytes());
    out
}

/// Takes out of `entries`, naming each on `owed`, the fields whose names have more partial names
/// than [`MAX_FIELD_DEPTH`].
///
/// ISO 32000-2 §12.7.4.2 states no most, and both data formats nest one dictionary or element for
/// each partial name, so a name is as deep as the file cares to write it and a writer or a reader
/// of the body recurses that far. The bound is the one this program's own FDF and XFDF importers
/// follow a field tree to, so what is sent is what they read back (ADR 9538).
fn refuse_names_past_the_nesting(entries: &mut Vec<Entry>, owed: &mut Vec<String>) {
    /// How much of a refused name its sentence carries: the name is as long as the file likes.
    const SHOWN: usize = 40;
    entries.retain(|entry| {
        let parts = entry.name.split('.').count();
        if parts <= MAX_FIELD_DEPTH {
            return true;
        }
        let start: String = entry.name.chars().take(SHOWN).collect();
        owed.push(format!(
            "field {start}…: its name is {parts} partial names, past the {MAX_FIELD_DEPTH} this \
             program nests in a data file, so the field is not submitted"
        ));
        false
    });
}

/// §12.7.4.2's qualified names split back into the tree the two data formats both write.
///
/// Both of them nest: an FDF nests Table 249 dictionaries down `/Kids`, and ISO 19444-1:2019
/// section 5.6.3 nests `<field>` elements, over the same dot notation. So the splitting is one
/// function and the spelling is two, which is what keeps [`fdf`] and [`xfdf`] from disagreeing
/// about which field is whose child. No name here has more than [`MAX_FIELD_DEPTH`] partial names
/// ([`refuse_names_past_the_nesting`]), which is what the recursions over the tree are bounded by.
fn tree(entries: &[Entry], owed: &mut Vec<String>) -> Node {
    let mut root = Node::default();
    for entry in entries {
        let mut node = &mut root;
        for partial in entry.name.split('.') {
            node = node.kid(partial);
        }
        if node.named {
            owed.push(format!(
                "field {}: named twice by the field table, written once",
                entry.name
            ));
            continue;
        }
        node.named = true;
        node.value.clone_from(&entry.value);
        node.rich.clone_from(&entry.rich);
        node.multiline = entry.multiline;
        node.appearance.clone_from(&entry.appearance);
        node.file = entry.file.as_ref().map(|file| SelectedFile {
            name: file.name.clone(),
            media_type: file.media_type.clone(),
            bytes: file.bytes.clone(),
        });
    }
    root
}

/// ISO 19444-1's file, holding these fields. Table 240 bit 6.
///
/// ISO 19444-1:2019 section 5.5.2 states the prologue as three requirements — UTF-8, the
/// namespace, and `xml:space="preserve"` — and settles the first two lines of an XFDF document
/// between them, which are the two written here. Section 5.6.2 is the rest of the shape: `<f
/// href>`, `<ids>`, `<fields>`, and a `<field name>` per field carrying a `<value>`.
///
/// **`<f>` is not written and nothing is owed for it.** Section 5.6.2 explains its `href` as
/// pointing at the PDF document holding the form fields; it states no requirement to write one,
/// and section 5.6.3's own worked example of a form exported from a PDF has no `<f>` at all — so
/// a file without one is a shape that standard sets out rather than one invented here. What
/// identifies the document in this format is the `<ids>` pair section 5.4.1 maps onto the FDF
/// `/ID`, which is written above. The name itself is one this process has not got either:
/// `CLAUDE.md` principle 3 gives it no filesystem, and Table 240 bit 14's route for carrying the
/// document is one the table restricts to FDF.
///
/// **A file-select control's file cannot travel in this format**, and that is section 5.4.1's
/// sentence rather than a limit of this writer: XFDF has equivalents for four FDF keys and a
/// `<value>` is text, so there is nowhere in it for §7.11.4's embedded file stream that
/// [`fdf`] writes. The field is named on `owed` instead of being sent under a value nobody wrote.
fn xfdf(document: &Document, entries: &[Entry], owed: &mut Vec<String>) -> Vec<u8> {
    let root = tree(entries, owed);
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <xfdf xmlns=\"",
    );
    out.push_str(crate::xfdf::NAMESPACE);
    out.push_str("\" xml:space=\"preserve\">\n");
    // ISO 19444-1:2019 section 5.4.1 maps the `ids` element's two attributes onto the FDF `/ID`
    // entry, which Table 246 in turn takes "from the ID entry in the file's trailer dictionary" —
    // the same pair, the same condition and the same §14.4 meaning as the `/ID` [`fdf`] writes.
    if let Some([original, modified]) = pdf_syntax::serialize::file_identifier(document) {
        let _ = writeln!(
            out,
            "  <ids original=\"{}\" modified=\"{}\"/>",
            hexadecimal(&original),
            hexadecimal(&modified)
        );
    }
    out.push_str("  <fields>\n");
    for (name, kid) in root.kids {
        element(&name, kid, 2, owed, &mut out);
    }
    out.push_str("  </fields>\n</xfdf>\n");
    out.into_bytes()
}

/// One `<field>` element and everything under it, indented `depth` steps.
///
/// The `<value>` is written on one line with nothing added inside it, which
/// `xml:space="preserve"` makes load-bearing: whitespace this writer laid out for a reader's eye
/// would be part of the value.
///
/// XFDF 3.0's *value* element has each line end of a multi-line text field written as one LINE
/// FEED. Any other text crosses as it is held, a CARRIAGE RETURN as a character reference
/// ([`crate::xfdf::escape`]), and what no XML file can carry is said (ADR 9799).
fn element(partial: &str, node: Node, depth: usize, owed: &mut Vec<String>, out: &mut String) {
    let pad = "  ".repeat(depth);
    out.push_str(&pad);
    out.push_str("<field name=\"");
    if let Some(left_out) = crate::xfdf::escape(partial, true, out) {
        owed.push(uncarried(partial, "name", left_out));
    }
    out.push_str("\">\n");
    if node.file.is_some() {
        owed.push(format!(
            "field {partial}: it is to hold a file, and this way of sending a form cannot carry \
             one (ISO 32000-2: a file-select control, whose contents §12.7.5.3 submits as the \
             field's value and which ISO 19444-1 section 5.4.1 gives XFDF no equivalent for)"
        ));
    } else if let Some(value) = node.value {
        match values_of(&value) {
            Some(texts) => {
                let single = texts.len() == 1;
                for text in texts {
                    out.push_str(&pad);
                    out.push_str("  <value>");
                    let text = if node.multiline {
                        text.replace("\r\n", "\n").replace('\r', "\n")
                    } else {
                        text
                    };
                    if let Some(left_out) = crate::xfdf::escape(&text, false, out) {
                        owed.push(uncarried(partial, "value", left_out));
                    }
                    out.push_str("</value>\n");
                }
                // The content model's `(value? & value-richtext?)`: one value, and its rich text
                // beside it as the markup it is.
                if let Some(rich) = node.rich.as_deref().filter(|_| single) {
                    out.push_str(&pad);
                    out.push_str("  <value-richtext>");
                    out.push_str(without_declaration(rich));
                    out.push_str("</value-richtext>\n");
                }
            }
            // A signature's `/V` is a dictionary, and XFDF 3.0's `value` element says "Signature
            // fields do not export a value"; any other shape has no `<value>` spelling either. The
            // field is written under its name with no value and the difference is said out loud.
            None => owed.push(format!(
                "field {partial}: its value is not a string, a name or an array of strings, which \
                 are the shapes an XFDF <value> element carries"
            )),
        }
    }
    for (name, kid) in node.kids {
        element(&name, kid, depth.saturating_add(1), owed, out);
    }
    out.push_str(&pad);
    out.push_str("</field>\n");
}

/// What is owed for a field whose `part` holds a character XML 1.0 has no spelling for.
fn uncarried(partial: &str, part: &str, left_out: char) -> String {
    format!(
        "field {}: its {part} holds U+{:04X}, a character XML 1.0 section 2.2 lets no file carry, \
         and is written without it",
        partial.escape_debug(),
        u32::from(left_out)
    )
}

/// A rich text string without the XML declaration it may open with.
///
/// XML 1.0 section 2.8 allows a declaration only at the very start of a document, and a
/// `<value-richtext>` is in the middle of one; what the element holds is the string's `<body>`,
/// which XFDF 3.0's *value-richtext* (page 36) describes as its content.
fn without_declaration(rich: &str) -> &str {
    let trimmed = rich.trim_start();
    if trimmed.starts_with("<?xml")
        && let Some(end) = trimmed.find("?>")
    {
        // not a repair: `end` is where "?>" begins, found in this same string, so the slice
        // after it is within the string; `get` answers `None` for nothing that can happen here.
        return trimmed
            .get(end.saturating_add(2)..)
            .unwrap_or(trimmed)
            .trim_start();
    }
    rich
}

/// A field value as the `<value>` elements XFDF writes for it: one for a string or a name, one for
/// each item of a multiple-selection choice's array.
///
/// XFDF 3.0's `field` element (`doc/XFDF_Spec_3.0.pdf`, page 36) has the content model
/// `( field* | value* | (value? & value-richtext?) )`,
/// and ISO 32000-2 §12.7.5.4 makes the `/V` of a choice field with several items selected an array
/// of text strings, so each string is one `<value>`, in the array's order. `None` where any item is
/// not one [`text_of`] reads: half a selection written would be a different selection.
fn values_of(value: &Object) -> Option<Vec<String>> {
    match value {
        Object::Array(items) => items.iter().map(text_of).collect(),
        other => text_of(other).map(|text| vec![text]),
    }
}

/// A field value as the characters ISO 19444-1's `<value>` element holds.
///
/// Two of Table 226's value shapes and no more. A string is §7.9.2.2's text string, which is what
/// a text field holds; a name is what a check box's `/V` is, and ISO 19444-1:2019 section 5.4.1's
/// rule that an XFDF element or attribute maps straight onto a key of some PDF dictionary is what
/// makes its characters the value rather than some spelling of a name object. Everything else is
/// `None`.
fn text_of(value: &Object) -> Option<String> {
    match value {
        Object::String(bytes) => Some(pdf_syntax::text_string(bytes)),
        Object::Name(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
        _ => None,
    }
}

/// §14.4's identifier bytes as the uppercase hexadecimal ISO 19444-1 section 5.6.2 sets them in.
fn hexadecimal(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        let _ = write!(out, "{byte:02X}");
    }
    out
}

/// The bits Table 240 restricts to a submission that is *not* XFDF, named where one is.
///
/// Five of them say it in the same words — each "shall be used only when the form is being
/// submitted in Forms Data Format (that is, when both the XFDF and `ExportFormat` flags are
/// clear)"
/// — and three more reach the same place by the chain bit 3 starts: bit 3 is "\[m]eaningful only if
/// the `SubmitPDF` and XFDF flags are clear", and bits 4 and 5 are meaningful only when bit 3 is
/// set. A document setting one of them beside bit 6 has asked for something the table forbids, so
/// what it gets is a sentence rather than a silence. Bit 10 is not among them: no format restricts
/// it, and [`canonical_dates`] applies it on all three paths.
fn excluded_by_xfdf(flags: crate::action::SubmitFlags, owed: &mut Vec<String>) {
    for (set, why) in [
        (
            flags.export_format(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 3's \
             ExportFormat is \"[m]eaningful only if the SubmitPDF and XFDF flags are clear\", and \
             bit 6 is set; the body is XFDF rather than HTML Form format)",
        ),
        (
            flags.get_method(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 4's \
             GetMethod is \"meaningful only when the ExportFormat flag is set\", which bit 6 \
             makes it not; the XFDF is sent by POST)",
        ),
        (
            flags.submit_coordinates(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 5's \
             SubmitCoordinates \"shall be used only when the ExportFormat flag is set\", which \
             bit 6 makes it not; no coordinates are written into the XFDF)",
        ),
        (
            flags.include_append_saves(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 7's \
             IncludeAppendSaves \"shall be used only when the form is being submitted in Forms \
             Data Format\"; an XFDF has no /Differences entry to carry the update in)",
        ),
        (
            flags.include_annotations(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 8's \
             IncludeAnnotations \"shall be used only when the form is being submitted in Forms \
             Data Format\"; this XFDF states field data and no <annots>)",
        ),
        (
            flags.exclude_non_user_annotations(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 11's \
             ExclNonUserAnnots \"shall be used only when the form is being submitted in Forms \
             Data Format\" and with bit 8 set; neither holds here)",
        ),
        (
            flags.exclude_f_key(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 12's \
             ExclFKey \"shall be used only when the form is being submitted in Forms Data \
             Format\"; no <f> element is written either way)",
        ),
        (
            flags.embed_form(),
            "the form asks to be sent in a way that does not fit together (Table 240 bit 14's \
             EmbedForm \"shall be used only when the form is being submitted in Forms Data \
             Format\"; an XFDF has no file specification to embed the document in)",
        ),
    ] {
        if set {
            owed.push(why.to_owned());
        }
    }
}

/// One indirect stream object, with the `/Length` §7.3.8.2 makes required of one.
///
/// > The number of bytes from the beginning of the line following the keyword stream to the
/// > last byte just before the keyword endstream .
///
/// No `/Filter`: what these two streams carry is a PDF file and part of one, and compressing a
/// body that a server is about to read is a trade nobody here has measured.
fn stream(mut dict: Dictionary, data: Vec<u8>) -> Object {
    dict.insert(
        // not a repair: a length of data this reader holds, widened to the integer a dictionary
        // holds.
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(Arc::new(Stream {
        dict,
        data: pdf_syntax::SharedBytes::from(data),
        decryption_failed: false,
    }))
}

/// A §7.11.3 file specification around §7.11.4's embedded file stream, for the two entries that
/// ask for one.
///
/// Table 240 bit 14's `/F` is "a file specification containing an embedded file stream
/// representing the PDF file from which the FDF is being submitted", and §12.7.5.3's file-select
/// control's `/V` is "a file specification (7.11, "File specifications") identifying the selected
/// file". One shape answers both.
///
/// §7.11.3's dictionary form, with Table 43's `/Type` — "\[r]equired if an EF, EP or RF entry is
/// present" — and the `/EF` dictionary whose value "shall be an embedded file stream (see 7.11.4,
/// "Embedded file streams") containing the corresponding file".
///
/// **Table 43's own `/F` is written only where the caller knows a name**, and the two callers
/// differ for a reason rather than by omission. The entry is "\[r]equired if the DOS, Mac, and Unix
/// entries are all absent", and it is "\[a] file specification string of the form described in
/// 7.11.2" — a *path*. For bit 14 that path is the machine this program is running on and this
/// crate has none: `pdf_syntax::FileBytes` keeps the bytes and not the name it read them under,
/// deliberately, because `viewer_core`'s rule 2 gives the layers above no filesystem either, and
/// [`Carried::save`] owes the sentence. For a file-select control the name is the *document's* —
/// what its own specification said the selected file is called — so it is carried on rather than
/// invented. `/UF` goes with it, which Table 43 requires a reader prefer.
fn embedded_file_spec(stream: ObjectId, name: Option<&str>) -> Object {
    let mut embedded = Dictionary::new();
    embedded.insert(Name::new(&b"F"[..]), Object::Reference(stream));
    let mut spec = Dictionary::new();
    spec.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Filespec"[..])),
    );
    if let Some(name) = name {
        spec.insert(
            Name::new(&b"F"[..]),
            Object::String(pdf_syntax::text_string::encode_text_string(name).into()),
        );
        spec.insert(
            Name::new(&b"UF"[..]),
            Object::String(pdf_syntax::text_string::encode_text_string(name).into()),
        );
    }
    spec.insert(Name::new(&b"EF"[..]), Object::Dictionary(embedded));
    Object::Dictionary(spec)
}

/// Table 44's entries for the stream that `/EF` names.
///
/// `/Subtype` is the media type, which the table requires be one: "\[t]he value of this entry
/// shall conform to the MIME media type names defined in Internet RFC 2046, with the provision
/// that characters not permitted in names shall use the 2-character hexadecimal code format
/// described in 7.3.5". Table 240 bit 9 states PDF's own — `application/pdf` — and a file-select
/// control's file states whatever its own `/Subtype` said; §7.3.5 is what turns a SOLIDUS into
/// `#2F`, inside `Name::escaped` rather than here.
///
/// Table 45's `/Size` is "\[t]he size of the uncompressed embedded file, in bytes", which is the
/// data's own length because nothing here writes a `/Filter`.
fn embedded_file_dictionary(size: usize, media_type: &str) -> Dictionary {
    let mut params = Dictionary::new();
    params.insert(
        // not a repair: a size of data this reader holds, widened to the integer a dictionary
        // holds.
        Name::new(&b"Size"[..]),
        Object::Integer(i64::try_from(size).unwrap_or(i64::MAX)),
    );
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"EmbeddedFile"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(media_type.as_bytes())),
    );
    dict.insert(Name::new(&b"Params"[..]), Object::Dictionary(params));
    dict
}

/// HTML 4.01 section 17.13.4's `application/x-www-form-urlencoded`, over these fields.
///
/// That definition, which §12.7.6.2 points at by naming the specification. It writes each
/// literal between a GRAVE ACCENT and an APOSTROPHE, and they are rustdoc code spans here — the
/// same substitution of markup this project's own quotation checker makes on both sides:
///
/// 1. "Control names and values are escaped. Space characters are replaced by `+`, and then
///    reserved characters are escaped as described in \[RFC1738], section 2.2: Non-alphanumeric
///    characters are replaced by `%HH`, a percent sign and two hexadecimal digits representing
///    the ASCII code of the character. Line breaks are represented as "CR LF" pairs (i.e.,
///    `%0D%0A`)."
/// 2. "The control names/values are listed in the order they appear in the document. The name is
///    separated from the value by `=` and name/value pairs are separated from each other by `&`."
///
/// The bytes escaped are UTF-8, which is Table 239's `/CharSet` default and the one value of it
/// this writes. The order is the field table's — §12.7.4.2's names, sorted — rather than the
/// document's, which is a choice recorded as one: the clause states no order and HTML's is about
/// a page's controls, which a field tree does not have.
///
/// A field with several values — §12.7.5.4's multiple selection, an array — is written as one
/// pair per value under the same name. **This is a choice and nothing more.** §12.7.6.2 states
/// nothing about it, and the specification it names states the encoding of a *control* without
/// saying what a control with several chosen values contributes; repeating the name is the only
/// shape the encoding above leaves available, since it has no syntax for a list.
fn urlencoded(document: &Document, entries: &[Exported<'_>], owed: &mut Vec<String>) -> String {
    let mut out = String::new();
    for Exported { name, entry } in entries {
        let values: Vec<Vec<u8>> = match &entry.value {
            None => vec![Vec::new()],
            Some(Object::Array(items)) => items
                .iter()
                .filter_map(|item| text_bytes(document, item))
                .collect(),
            Some(value) => {
                if let Some(bytes) = text_bytes(document, value) {
                    vec![bytes]
                } else {
                    owed.push(format!(
                        "field {}: its value is {}, which no field type gives a text value, so it \
                         is not written",
                        entry.name,
                        value.type_name()
                    ));
                    continue;
                }
            }
        };
        for value in values {
            if !out.is_empty() {
                out.push('&');
            }
            escape(name.as_bytes(), &mut out);
            out.push('=');
            escape(&value, &mut out);
        }
    }
    out
}

/// HTML 4.01 section 17.13.4's escaping of one name or value, appended.
fn escape(bytes: &[u8], out: &mut String) {
    for byte in with_line_breaks_as_pairs(bytes) {
        match byte {
            b'0'..=b'9' | b'A'..=b'Z' | b'a'..=b'z' => out.push(char::from(byte)),
            b' ' => out.push('+'),
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
}

/// `text` with every line break the two octets CR LF.
///
/// HTML 4.01 section 17.13.4.1 has "\[l]ine breaks … represented as "CR LF" pairs" in a urlencoded
/// body, and a multipart text part, whose content type section 17.13.4.2 defaults to `text/plain`,
/// is held to RFC 2046 section 4.1.1, where a line break is that pair and neither octet stands
/// without the other. A PDF text value breaks its lines with any of the three §7.9.2.2 leaves it, a
/// lone CARRIAGE RETURN as commonly as any, so each of them is one break (ADR 10536).
fn with_line_breaks_as_pairs(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut previous = 0u8;
    for &byte in text {
        match byte {
            b'\n' if previous == b'\r' => {}
            b'\r' | b'\n' => out.extend_from_slice(b"\r\n"),
            _ => out.push(byte),
        }
        previous = byte;
    }
    out
}

/// How many delimiters this composition tries before it refuses to write a multipart body.
///
/// HTML 4.01 section 17.13.4.2 leaves the choice open — "\[p]art boundaries should not occur in
/// any of the data; how this is done lies outside the scope of this specification" — so the bound
/// is this program's and is written down as one. Each candidate is a distinct string, so a body
/// that defeats all of them is a body constructed to; the alternative to a bound is scanning the
/// whole body once per candidate, which a document could make quadratic by embedding a file.
const MAX_BOUNDARY_TRIES: u32 = 1024;

/// §12.7.5.3's body for a form holding a file-select control, with the delimiter it was written
/// with.
///
/// > For fields submitted in HTML Form format, the submission shall use the MIME content type
/// > multipart / form-data, as described in Internet RFC 2045.
///
/// ISO 32000-2 names RFC 2045 and stops there; what says how a *form* uses that media type is the
/// specification §12.7.6.2 names for the format itself, "HTML Form format (described in the HTML
/// 4.01 Specification)". Its section 17.13.4.2 defines the body as a series of parts, "each
/// representing a successful control", sent "in the same order the corresponding controls appear
/// in the document stream" — which here is the order [`chosen`] read the fields in.
///
/// Each part carries "a "Content-Disposition" header whose value is "form-data"" and "a name
/// attribute specifying the control name of the corresponding control"; a part carrying a file
/// adds the section's `filename` parameter — "\[t]he user agent should attempt to supply a file
/// name for each submitted file" — and its content type, since "the file input should be
/// identified by the appropriate content type". RFC 2046 section 5.1.1 supplies the delimiter
/// line: "two hyphen characters … followed by the boundary parameter value … and a terminating
/// CRLF", with the last one followed by two more hyphens. Lines are CRLF throughout, which
/// section 17.13.4.2 states outright: "As with all MIME transmissions, "CR LF" … is used to
/// separate lines of data."
///
/// **No `Content-Transfer-Encoding` and no `charset`.** The section makes both optional — a part
/// "may be encoded and the "Content-Transfer-Encoding" header supplied if the value of that part
/// does not conform to the default (7BIT) encoding" — and this body is handed to a host as bytes
/// over a transport that carries bytes, so encoding them into a subset and back would lose the
/// exactness the file's own `/EF` stream has. A text part's bytes are the UTF-8 the rest of this
/// module writes, which Table 239's `/CharSet` sentence on [`compose`] already reports.
///
/// # Errors
///
/// [`Refusal::Undelimitable`], for a body that contains every delimiter [`MAX_BOUNDARY_TRIES`]
/// would try.
fn multipart(
    document: &Document,
    entries: &[Exported<'_>],
    placed: Option<&Placed>,
    owed: &mut Vec<String>,
) -> Result<(String, Vec<u8>), Refusal> {
    let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
    for Exported { name, entry } in entries {
        let Some(name) = header_quoted(name) else {
            owed.push(format!(
                "field {}: its name holds a line break, which no part header can carry, so the \
                 field is left out of the multipart body rather than renamed",
                entry.name
            ));
            continue;
        };
        if let Some(file) = &entry.file {
            let filename = match file.name.as_deref().map(header_quoted) {
                Some(Some(filename)) => format!("; filename=\"{filename}\""),
                // §7.11.3's specification need not name the file it carries, and HTML 4.01
                // section 17.13.4.2's file name is a `should` rather than a requirement.
                Some(None) | None => String::new(),
            };
            parts.push((
                format!(
                    "Content-Disposition: form-data; name=\"{name}\"{filename}\r\nContent-Type: \
                     {}\r\n",
                    file.media_type
                ),
                file.bytes.clone(),
            ));
            continue;
        }
        let values: Vec<Vec<u8>> = match &entry.value {
            None => vec![Vec::new()],
            Some(Object::Array(items)) => items
                .iter()
                .filter_map(|item| text_bytes(document, item))
                .collect(),
            Some(value) => {
                let Some(bytes) = text_bytes(document, value) else {
                    owed.push(format!(
                        "field {}: its value is {}, which no field type gives a text value, so it \
                         is not written",
                        entry.name,
                        value.type_name()
                    ));
                    continue;
                };
                vec![bytes]
            }
        };
        for value in values {
            parts.push((
                format!("Content-Disposition: form-data; name=\"{name}\"\r\n"),
                with_line_breaks_as_pairs(&value),
            ));
        }
    }
    if let Some(placed) = placed {
        for (suffix, coordinate) in [("x", placed.across), ("y", placed.down)] {
            let name = match &placed.named {
                Some(named) => format!("{named}.{suffix}"),
                None => suffix.to_owned(),
            };
            match header_quoted(&name) {
                Some(name) => parts.push((
                    format!("Content-Disposition: form-data; name=\"{name}\"\r\n"),
                    coordinate.to_string().into_bytes(),
                )),
                None => owed.push(
                    "the form asks where it was clicked, and that is not sent (Table 240 bit 5's \
                     SubmitCoordinates: the name it writes the coordinates under holds a line \
                     break, which no part header can carry)"
                        .to_owned(),
                ),
            }
        }
    }

    let boundary = boundary(&parts).ok_or(Refusal::Undelimitable)?;
    let mut body = Vec::new();
    for (headers, data) in &parts {
        body.extend_from_slice(b"--");
        body.extend_from_slice(boundary.as_bytes());
        body.extend_from_slice(b"\r\n");
        body.extend_from_slice(headers.as_bytes());
        body.extend_from_slice(b"\r\n");
        body.extend_from_slice(data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");
    Ok((boundary, body))
}

/// A delimiter none of the parts contains, or `None` where every candidate occurs in one.
///
/// Deterministic, because a body that differs run to run is a body no test can hold to anything.
/// The characters are RFC 2046 section 5.1.1's `bcharsnospace`, and the longest candidate is far
/// inside that section's `0*69<bchars> bcharsnospace`.
fn boundary(parts: &[(String, Vec<u8>)]) -> Option<String> {
    (0..MAX_BOUNDARY_TRIES).find_map(|attempt| {
        let candidate = format!("quorra-form-data-{attempt}");
        let delimiter = format!("--{candidate}");
        let occurs = parts.iter().any(|(headers, data)| {
            headers.contains(&delimiter)
                || data
                    .windows(delimiter.len())
                    .any(|window| window == delimiter.as_bytes())
        });
        (!occurs).then_some(candidate)
    })
}

/// One name as a quoted string, or `None` for text no header field can hold.
///
/// RFC 2045 section 5.1 writes a parameter value as `value := token / quoted-string` and lists
/// the REVERSE SOLIDUS and the QUOTATION MARK among the `tspecials` that "\[m]ust be in
/// quoted-string, to use within parameter values"; the quoted string itself is RFC 822's, where a
/// `quoted-pair` is a REVERSE SOLIDUS before the character it protects. So both are escaped that
/// way. A carriage return, a line feed or a NUL is not escapable at all — a header field ends at
/// the line break — so a name holding one is reported by its caller rather than silently
/// shortened into a different name.
fn header_quoted(text: &str) -> Option<String> {
    if text.contains(['\r', '\n', '\0']) {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        if character == '\\' || character == '"' {
            out.push('\\');
        }
        out.push(character);
    }
    Some(out)
}

/// Table 240 bit 5's coordinates, appended to the query. §12.7.6.2 states the whole rule:
///
/// > If set, the coordinates of the mouse click that caused the submit-form action shall be
/// > transmitted as part of the form data. The coordinate values are relative to the upper-left
/// > corner of the field's widget annotation rectangle. They shall be represented in the data in
/// > the format name . x = xval & name . y = yval where name is the field's mapping name ( TM in
/// > the field dictionary) if present; otherwise, name is the field name. If the value of the TM
/// > entry is a single ASCII SPACE (20h) character, both the name and the ASCII PERIOD (2Eh)
/// > following it shall be suppressed, resulting in the format x = xval & y = yval
///
/// Rounded to integers the way §12.6.4.8's `/IsMap` coordinates are, and for the same reason: the
/// table states no precision and a pixel is the unit a click has.
///
/// The two pairs come back rather than a piece of query string, because the format the table
/// states — `name.x=xval&name.y=yval` — is *two name/value pairs* and the `&` and `=` are how
/// HTML 4.01 section 17.13.4.1's `application/x-www-form-urlencoded` writes a pair down. The same
/// two pairs are two parts in a multipart body, and neither caller should have to unpick the
/// other's punctuation to get at them.
fn coordinates(
    document: &Document,
    table: &crate::view::FieldTable,
    click: Option<&Click>,
    owed: &mut Vec<String>,
) -> Option<Placed> {
    let Some(click) = click else {
        owed.push(
            "the form asks where it was clicked, and that is not sent (Table 240 bit 5's \
             SubmitCoordinates: the action was not invoked by a click, so there are no \
             coordinates to transmit)"
                .to_owned(),
        );
        return None;
    };
    let (x, y) = click.point;
    // "the field's widget annotation rectangle", read from the annotation the click was over
    // rather than taken from the caller: §12.6.4.8's `/IsMap` measures from a different one.
    let rect = click
        .widget
        .and_then(|widget| document.value_of(widget).as_dict().cloned())
        .and_then(|dict| crate::annotation::rectangle(document, &dict, "Rect"));
    let Some([llx, _, _, ury]) = rect else {
        owed.push(
            "the form asks where it was clicked, and that is not sent (Table 240 bit 5's \
             SubmitCoordinates: the click was over no widget annotation with a /Rect, so there is \
             no rectangle to measure the coordinates from)"
                .to_owned(),
        );
        return None;
    };
    let across = (x - llx).round();
    let down = (ury - y).round();
    if !across.is_finite() || !down.is_finite() {
        owed.push(
            "the form asks where it was clicked, and that is not sent (Table 240 bit 5's \
             SubmitCoordinates: the click names no finite position)"
                .to_owned(),
        );
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounded and finite, and a page is bounded by §14.11.2's 14 400 units"
    )]
    let (across, down) = (across as i64, down as i64);

    // The terminal field's mapping name, which Table 226 does not make inheritable.
    let widget = click.widget;
    let field_name = widget
        .and_then(|widget| table.field_of(widget))
        .map(|(name, _)| name.to_string());
    let mapping = widget
        .and_then(|widget| document.value_of(widget).as_dict().cloned())
        .and_then(|dict| mapping_name(document, &dict));
    let named = match (mapping, field_name) {
        // "If the value of the TM entry is a single ASCII SPACE (20h) character, both the name
        // and the ASCII PERIOD (2Eh) following it shall be suppressed".
        (Some(mapping), _) if mapping == " " => None,
        (Some(mapping), _) => Some(mapping),
        (None, Some(name)) => Some(name),
        (None, None) => {
            owed.push(
                "where the form was clicked is sent without a name (Table 240 bit 5's \
                 SubmitCoordinates: the widget pressed belongs to no named field, so the \
                 coordinates are written without a name)"
                    .to_owned(),
            );
            None
        }
    };
    Some(Placed {
        named,
        across,
        down,
    })
}

/// Table 240 bit 5's click, as the two name/value pairs the table's format states.
struct Placed {
    /// What goes before the full stop, `x` and `y`: the mapping name or the field name, or
    /// `None` where the table's single-space `/TM` suppresses "both the name and the ASCII
    /// PERIOD (2Eh) following it". Unescaped, because each body writes a name its own way.
    named: Option<String>,
    /// `xval`, across from the widget rectangle's left edge.
    across: i64,
    /// `yval`, down from its upper edge.
    down: i64,
}

/// Table 226's `/TM`, "\[t]he mapping name that shall be used when exporting interactive form
/// field data from the document", as the terminal field `widget` belongs to states it.
///
/// **Not inherited.** Table 226 marks the entries a field takes from its parent — `/FT`, `/Ff`,
/// `/V`, `/DV` "inheritable" — and `/TM` is not among them, so a mapping name above the
/// terminal field names a non-terminal field's export and nobody else's (§12.7.4.1, ADR 2965).
/// The terminal field is the widget itself where §12.7.4.1's two dictionaries "may be merged
/// into a single dictionary containing entries that pertain to both a field and an annotation",
/// which a `/T` on the widget shows, and the widget's `/Parent` where it is a kid of its field.
fn mapping_name(document: &Document, widget: &Dictionary) -> Option<String> {
    let field = if widget.get("T").is_none() {
        let parent = document.get_key(widget, "Parent");
        if let Some(parent) = parent.as_dict() {
            parent.clone()
        } else {
            // A widget with no `/Parent` is its own field, the merged dictionary §12.7.4.1
            // permits; a `/Parent` that is no dictionary is read as absent.
            if !parent.is_null() {
                crate::form::field_entry_unusable(document);
            }
            widget.clone()
        }
    } else {
        widget.clone()
    };
    match document.get_key(&field, "TM") {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    }
}

/// The URL with the query appended, for an HTTP GET.
///
/// **A deliberate departure from the specification §12.7.6.2 names, in one case only.** HTML 4.01
/// section 17.13.3 says the user agent "takes the value of action, appends a `?` to it, then
/// appends the form data set" — unconditionally, so an action that already carries a query would
/// get a second `?`. RFC 3986 section 3.4 says a URI has one query and that it is "indicated by
/// the first question mark ("?") character", so that second `?` is data inside the first query
/// rather than a separator, and the server reads the field names of a submission as part of a
/// value. The form data is joined with `&` instead, which is the separator the same encoding uses
/// between its own pairs and which leaves every name a name. Table 239 types `/F` as a URL and
/// says nothing about whether it may carry a query, so this is a choice about malformed-adjacent
/// input rather than a rule either document states.
///
/// The query goes before a fragment, which begins at the URL's first NUMBER SIGN and is its last
/// component (RFC 3986 sections 3.4 and 3.5): a query is "terminated by a number sign ("#")
/// character or by the end of the URI", and what follows that sign is not sent to the server. A
/// question mark after it is the fragment's own (ADR 10536).
fn with_query(url: &str, query: &str) -> String {
    if query.is_empty() {
        return url.to_owned();
    }
    // not a repair: a URL with no fragment is all before it.
    let (before, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let joiner = match before.split_once('?') {
        None => "?",
        Some((_, stated)) if stated.is_empty() || stated.ends_with('&') => "",
        Some(_) => "&",
    };
    format!("{before}{joiner}{query}{fragment}")
}

#[cfg(test)]
mod tests {
    use super::{escape, with_query};

    /// HTML 4.01 section 17.13.4, character class by character class.
    #[test]
    fn html_forms_escaping_keeps_alphanumerics_and_replaces_the_rest() {
        let mut out = String::new();
        escape("a b&c=d\né\r\n".as_bytes(), &mut out);
        assert_eq!(out, "a+b%26c%3Dd%0D%0A%C3%A9%0D%0A");
    }

    #[test]
    fn a_query_joins_an_existing_one_rather_than_starting_a_second() {
        assert_eq!(with_query("https://h/p", "a=1"), "https://h/p?a=1");
        assert_eq!(with_query("https://h/p?k=v", "a=1"), "https://h/p?k=v&a=1");
        assert_eq!(with_query("https://h/p", ""), "https://h/p");
        assert_eq!(with_query("https://h/p?", "a=1"), "https://h/p?a=1");
    }

    /// RFC 3986 section 3.4's query ends at the NUMBER SIGN, and section 3.5's fragment after it is
    /// not sent: the form's data stands before the fragment, whatever the fragment holds.
    #[test]
    fn a_get_submission_puts_the_query_before_the_fragment() {
        assert_eq!(with_query("http://h/p#x", "a=b"), "http://h/p?a=b#x");
        assert_eq!(
            with_query("http://h/p?k=v#x", "a=b"),
            "http://h/p?k=v&a=b#x"
        );
        assert_eq!(
            with_query("http://h/p#x?y#z", "a=b"),
            "http://h/p?a=b#x?y#z"
        );
        assert_eq!(with_query("http://h/p#x", ""), "http://h/p#x");
    }

    /// HTML 4.01 section 17.13.4.1's pair, from each of the three line breaks a text value may
    /// hold, and two of one kind beside each other are two breaks.
    #[test]
    fn every_line_break_of_a_value_is_one_pair() {
        for (value, written) in [
            ("a\rb", "a%0D%0Ab"),
            ("a\nb", "a%0D%0Ab"),
            ("a\r\nb", "a%0D%0Ab"),
            ("a\r\rb", "a%0D%0A%0D%0Ab"),
            ("a\n\r\nb\r", "a%0D%0A%0D%0Ab%0D%0A"),
        ] {
            let mut out = String::new();
            escape(value.as_bytes(), &mut out);
            assert_eq!(out, written, "{value:?}");
        }
    }
}
