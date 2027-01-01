//! What Annex K's two entries say a document is, so that a reader can be told what is not done.
//!
//! This program does not implement XFA's dynamic half, its schema-driven page generation, on the
//! permission ISO 32000-2 §K.1 grants in as many words:
//!
//! > The implementation of such a schema driven page generation involves considerable effort
//! > beyond that for a simple PDF viewer and therefore a PDF processor may choose to not
//! > implement this feature.
//!
//! Its static half, a form whose pages the producer wrote, is in scope (`CLAUDE.md`'s XFA entry,
//! `doc/questions/A639`, RFC 0011), and declining the dynamic half is safe for the form a reader
//! fills because §K.2 binds the writer of a hybrid file:
//!
//! > The other entries in the interactive form dictionary shall be consistent with the information
//! > in the XFA resource.
//!
//! so the `AcroForm` this tree reads is the form. What declining costs is everything only the XFA
//! resource states, and on a document whose catalog asks for its pages to be regenerated, the
//! pages themselves. A reader who is not told that sees a notice page, or a form whose
//! calculations never run, with nothing saying why — trap 5's shape. So this module answers one
//! question, *does this document carry an XFA form, and of which kind*, and `viewer-core` says the
//! answer once when the document reports on itself; the presence of the entries is the whole of
//! what that sentence needs (RFC 0009 §4.4, ADR 1932).
//!
//! [`Resource`] is the other thing it answers, and it is a writer's question. §K.2 binds a writer
//! of a hybrid file:
//!
//! > The XFA field values shall be consistent with the corresponding V entries of the PDF field
//! > objects.
//!
//! so a save that writes a `/V` reads the template and the `datasets` packet far enough to write
//! the data value that field binds: in its canonical form, written out by its `bind` picture and
//! passed by its `validate` picture's format test (RFC 0011 section 5's steps 1 to 3 and step 4's
//! format test; ADRs 2396, 2414, 2434).
//!
//! **What reads the packets is `xfa-form`'s, and names no PDF type** (`doc/questions/A1607`, ADR
//! 4277): the XML tree, the template, the `datasets`, `config` and `localeSet` packets, the picture
//! clauses and the merge live there, below this crate. What stays here is what a PDF decides —
//! where the packets are in the document (§K.2's stream or array), the decoding of their streams,
//! the recording of what their reading noted as repair classes at the stream it read, and the
//! submission, the scripts and the redaction that act on the document — and the types a caller
//! names are re-exported here unchanged.

use pdf_syntax::{Document, Object, ObjectId};

/// What a document's catalog and interactive form dictionary state of Annex K.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stated {
    /// Table 224's `/XFA` is present in the interactive form dictionary as one of the two forms
    /// §K.2 allows: "either a stream containing the entire XFA resource or an array specifying
    /// individual packets that together make up the XFA resource".
    ///
    /// An entry of any other type is not an XFA resource under that sentence and is not counted,
    /// as every reader of the entry in this module declines it: they read it through one
    /// function, so this answer and theirs cannot differ.
    pub resource: bool,
    /// Table 29's `/NeedsRendering` is `true` in the catalog: "It specifies whether the document
    /// shall be regenerated when the document is first opened."
    ///
    /// The table's default is `false`, and a value that is not a boolean states nothing.
    pub needs_rendering: bool,
}

/// Whether the document states either of Annex K's entries; `None` where it states neither.
///
/// A catalog lookup and, where the catalog names one, an interactive form dictionary lookup —
/// no field tree, no stream decoded — so asking costs a document with no form nothing it would
/// notice.
#[must_use]
pub fn stated(document: &Document) -> Option<Stated> {
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    //   `/AcroForm`; nothing is read in its place, and the catalog's own failure is recorded
    //   where the page tree reads it (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    let needs_rendering = matches!(
        document.get_key(&catalog, "NeedsRendering"),
        Object::Boolean(true)
    );
    let resource = entry(document).is_some();
    (resource || needs_rendering).then_some(Stated {
        resource,
        needs_rendering,
    })
}

pub mod bmp;
mod calculate;
pub mod form_fonts;
pub mod generated;
pub mod gif;
mod package;
mod redaction;
mod submit;
pub mod tiff;
mod validate;

pub use calculate::{
    Activation, Calculation, Ended, Event, EventError, Exited, Form, FormAnswers, FormError,
    FormLanguage, FormSubmit, Invalid, Level, Limits, MAX_SUBMITS, Occurrence, Overridden,
    PathError, Ran, Replaced, Runner, Scalar, Step, Stimulus, Test, Typing, Validity,
};
pub use package::{Packaged, Packaging};
pub use redaction::{Redacted, Rewritten, Unclearable, redacted};
pub use submit::FormBody;
pub use xfa_form::config::Config;
pub use xfa_form::datasets::{Change, Datasets, Kept};
pub use xfa_form::locale::LocaleSet;
pub use xfa_form::merge::{
    Declined, FormDom, MAX_FORM_NODES, Matched, MergeError, MergeMode, MergeOptions,
};
pub use xfa_form::template::{Class, Content, Language, Override, Presence, Template};
pub use xfa_form::xml::XmlError;
pub use xfa_form::{MAX_PACKET_BYTES, PacketError};

use xfa_form::template::Noted;
use xfa_form::xml;

/// §K.2's XFA resource, read into the template and the data — RFC 0011 section 5's first step,
/// as far as its second needs (ADR 2396).
///
/// §K.2 allows the entry two forms, "either a stream containing the entire XFA resource or an
/// array specifying individual packets that together make up the XFA resource". Both are read:
/// the stream as one `xdp:xdp` document holding a `template` and a `datasets` element, the array
/// by its packet names, each packet parsed alone.
#[derive(Debug, Clone)]
pub struct Resource {
    /// The template's containers.
    pub template: Template,
    /// The `datasets` packet.
    pub datasets: Datasets,
    /// The `localeSet` packet's locales and the `config` packet's default locale, which a
    /// field's picture clauses are read in (XFA 3.3 pages 153 and 158; ADR 2414).
    pub locales: LocaleSet,
    /// The `config` packet's extended mapping rules and validation options (XFA 3.3 chapter 15,
    /// pages 386 and 1340; ADR 2450); its defaults where the resource holds no `config`.
    pub config: Config,
    /// The stream whose text [`Datasets::keep`] splices: the `datasets` packet's in §K.2's array
    /// form, the whole resource's in the stream form. A save replaces this one object, which is
    /// §7.5.6's "objects that have been changed, replaced, or deleted". Object 0, the head of
    /// §7.5.4's free list and so no object at all, where [`Self::datasets_stated`] is
    /// [`DatasetsStated::NoPacket`].
    pub datasets_stream: ObjectId,
    /// Whether the file states that packet.
    pub datasets_stated: DatasetsStated,
}

/// How much of its `datasets` packet a resource states, and so what a save has to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatasetsStated {
    /// The packet is in the file.
    Packet,
    /// The stream form's whole resource holds no `datasets` element: the text read is the
    /// stream's with an empty one put in ([`Datasets::within`]).
    NotInTheStream,
    /// The array form names no `datasets` packet, and a save gives the array one (ADR 10535).
    NoPacket,
}

impl Resource {
    /// The messages of the validations a save runs, where the form's `config` asks for them before
    /// one (XFA 3.3 pages 396, 506 and 1340): one `Vec` per message the person is shown, as page
    /// 386's `validationMessaging` groups them, each holding one sentence per field one of its
    /// tests fails — the `validate` element's null test and the datatype test its `value`
    /// implies. `fields` are every field of the form by its PDF name, with the value the save
    /// leaves in its `/V` (ADRs 2450, 2474).
    #[must_use]
    pub fn before_save(&self, fields: &[(String, Change)]) -> Vec<Vec<String>> {
        self.validations(validate::Occasion::Save, fields)
    }

    /// The messages of the validations a submit runs, where the form's `config` asks for them
    /// before one (page 1340's `preSubmit`, the default; page 447's standard submit processing):
    /// the null test, the datatype test and the format test, over every field of the form
    /// whatever the submit carries. `fields` are every field of the form by its PDF name, with the
    /// value the submit carries from its `/V` (ADR 2475).
    #[must_use]
    pub fn before_submit(&self, fields: &[(String, Change)]) -> Vec<Vec<String>> {
        self.validations(validate::Occasion::Submit, fields)
    }

    /// What the validations a print runs found, where the form's `config` asks for them before
    /// one (page 1340's `prePrint`): the null, datatype and format tests over every field of the
    /// form, and whether one failed at the level `error`. `fields` are every field of the form by
    /// its PDF name, with the value the view shows (ADR 7182).
    #[must_use]
    pub fn before_print(&self, fields: &[(String, Change)]) -> PrintValidations {
        let (messages, erring) =
            validate::before_print((&self.template, &self.locales, &self.config), fields);
        PrintValidations { messages, erring }
    }

    fn validations(
        &self,
        occasion: validate::Occasion,
        fields: &[(String, Change)],
    ) -> Vec<Vec<String>> {
        validate::before(
            occasion,
            (&self.template, &self.locales, &self.config),
            fields,
        )
    }

    /// The resource of `document`'s interactive form dictionary; `None` where it states none in
    /// either of §K.2's forms.
    ///
    /// # Errors
    ///
    /// [`PacketError`], whose variants are the reasons.
    pub fn read(document: &Document) -> Option<Result<Self, PacketError>> {
        Some(match entry(document)? {
            Entry::Stream(id) => Self::from_stream(document, id),
            Entry::Packets(packets) => Self::from_packets(document, &packets),
        })
    }

    fn from_stream(document: &Document, id: ObjectId) -> Result<Self, PacketError> {
        let (text, tree) = packet(document, id, "XDP")?;
        let template = stream_template(&tree).ok_or(PacketError::Missing("template"))?;
        let datasets_stated = if tree.first("datasets").is_some() {
            DatasetsStated::Packet
        } else {
            DatasetsStated::NotInTheStream
        };
        let locale_set = tree.first("localeSet").map(|at| (&tree, at));
        let config = tree.first("config").is_some().then_some(&tree);
        let locales = noted(document, id, LocaleSet::read(locale_set, config));
        let config = Config::read(&tree);
        let template = read_template(document, id, &tree, template, config.views());
        Ok(Self {
            template,
            locales,
            config,
            datasets: with_its_data(text, tree, "XDP")?,
            datasets_stream: id,
            datasets_stated,
        })
    }

    /// §K.2's array: "an array specifying individual packets", each a name and a stream, which
    /// its EXAMPLE 1 writes as a text string followed by a reference.
    fn from_packets(document: &Document, packets: &[Object]) -> Result<Self, PacketError> {
        let named = |wanted: &str| named_packet(packets, wanted);
        let template_id = named("template").ok_or(PacketError::Missing("template"))?;
        // Read first, for the views the template is read in (XFA 3.3 pages 69 and 170).
        let config = config_tree(document, named("config"));
        let settings = config.as_ref().map_or_default(Config::read);
        // The template's tree is dropped once its containers are read, before the `datasets`
        // packet is parsed (ADR 4107). Its repairs are recorded, and a template element it lacks
        // refused, only after the datasets packet has parsed, the order in which they were when
        // both trees were held together.
        let read = {
            let tree = packet_tree(document, template_id, "template")?;
            tree.first("template")
                .map(|root| Template::read_in_views(&tree, root, settings.views()))
        };
        let (datasets, datasets_stream, datasets_stated) = if let Some(id) = named("datasets") {
            let (text, tree) = packet(document, id, "datasets")?;
            tree.first("datasets")
                .ok_or(PacketError::Missing("datasets"))?;
            (
                with_its_data(text, tree, "datasets")?,
                id,
                DatasetsStated::Packet,
            )
        } else {
            let empty = Datasets::empty().map_err(|error| PacketError::Xml {
                packet: "datasets",
                error,
            })?;
            (empty, ObjectId::new(0, u16::MAX), DatasetsStated::NoPacket)
        };
        let (template, noted) = read.ok_or(PacketError::Missing("template"))?;
        record_template_repairs(document, template_id, noted);
        Ok(Self {
            template,
            datasets,
            datasets_stream,
            datasets_stated,
            locales: Self::locales(document, named("localeSet"), config.as_ref()),
            config: settings,
        })
    }

    /// The array form's `localeSet` and `config` packets, each optional. A packet that is stated
    /// and does not read leaves the form without locales and says why, rather than refusing the
    /// fields that need none.
    fn locales(
        document: &Document,
        locale_set: Option<ObjectId>,
        config: Option<&xml::Tree>,
    ) -> LocaleSet {
        let Some(id) = locale_set else {
            return LocaleSet::read(None, config);
        };
        match packet_tree(document, id, "localeSet") {
            Ok(tree) => match tree.first("localeSet") {
                Some(at) => noted(document, id, LocaleSet::read(Some((&tree, at)), config)),
                None => LocaleSet::unreadable(
                    "its localeSet packet holds no localeSet element".to_owned(),
                ),
            },
            Err(error) => LocaleSet::unreadable(error.to_string()),
        }
    }
}

/// The `datasets` packet of `text`, whose parse `tree` is, with an empty `xfa:data` where it states
/// none.
fn with_its_data(
    text: String,
    tree: xml::Tree,
    packet: &'static str,
) -> Result<Datasets, PacketError> {
    Datasets::within(text, tree).map_err(|error| PacketError::Xml { packet, error })
}

/// The array §K.2 states a resource's packets in, with a `datasets` packet in stream `id`.
///
/// > Each packet represents a complete XML element, with the exception of the first and last
/// > packet, which specify begin and end tags for the xdp:xdp element
///
/// so the new element goes before the last packet, whatever that packet is called: the clause
/// makes it the end tag by its position, and its EXAMPLE 1 alone names it `/xdp:xdp`. An array
/// whose first and last packets are not those two tags is not the array the sentence describes, and
/// no place in it is known to be inside the element, so it gets none (ADR 10535).
///
/// # Errors
///
/// Why the array has no place for the packet, as the rest of a sentence after "because".
pub(crate) fn with_datasets_packet(
    document: &Document,
    packets: &[Object],
    id: ObjectId,
) -> Result<Object, &'static str> {
    if packets.as_chunks::<2>().0.iter().any(
        |[name, _]| matches!(name, Object::String(name) if pdf_syntax::text_string(name) == "datasets"),
    ) {
        return Err("the XFA resource's array names a datasets packet that is no stream");
    }
    if !enclosed(document, packets) {
        return Err(
            "the first and last packets of the XFA resource's array are not the begin and end \
             tags of its xdp:xdp element, so no place in it is known to be inside that element",
        );
    }
    let mut packets = packets.to_vec();
    let at = packets.len().saturating_sub(2);
    packets.splice(
        at..at,
        [
            Object::String(b"datasets"[..].into()),
            Object::Reference(id),
        ],
    );
    Ok(Object::Array(packets.into()))
}

/// Whether the first and last packets of `packets` "specify begin and end tags for the xdp:xdp
/// element" (§K.2), read from their texts: an element put between the two is a child of that
/// root. Their names say nothing about it.
fn enclosed(document: &Document, packets: &[Object]) -> bool {
    let (pairs, odd) = packets.as_chunks::<2>();
    let [
        [Object::String(_), Object::Reference(first)],
        ..,
        [Object::String(_), Object::Reference(last)],
    ] = pairs
    else {
        return false;
    };
    let text = |id: ObjectId| {
        let object = document.value_of(id);
        // not a repair: a tag that does not decode is no tag, and the caller says what is owed.
        decoded_within_bound(document, object.as_stream()?, MAX_PACKET_BYTES, "XDP").ok()
    };
    let (Some(first), Some(last)) = (text(*first), text(*last)) else {
        return false;
    };
    odd.is_empty() && xfa_form::encloses(&first, &last)
}

/// What XFA 3.3's validations before a print found (page 1340's `prePrint`; ADR 7182).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrintValidations {
    /// One `Vec` per message the person is shown, as page 386's `validationMessaging` groups them,
    /// each holding one sentence per failure; a validation that could not be run is named here
    /// too.
    pub messages: Vec<Vec<String>>,
    /// Whether a test failed at the level `error`. Page 1340 has such a failure cancel every
    /// pending action but a save, and a warning let it go ahead; a print is the reader's own, so a
    /// host asserts [`crate::restriction::Restriction::PrintInvalid`] against
    /// [`crate::restriction::Operation::Print`] and lets the reader's level decide (`CLAUDE.md`
    /// principle 3).
    pub erring: bool,
}

/// The validations `document`'s XFA form asks for before a print (XFA 3.3 page 1340's `prePrint`),
/// over every field by the value `view` shows; nothing where the document states no XFA resource
/// or the form does not list `prePrint`.
///
/// A form this program does not lay out — Table 29's `/NeedsRendering`, or page 333's test on its
/// template — is the dynamic half's, and where it asks for its validations before a print they
/// are named as not run rather than passed, as a submit names them. A resource that does not read
/// cannot say whether it asks, and that is named too (ADR 7182).
#[must_use]
pub fn before_print(document: &Document, view: &crate::view::ViewState) -> PrintValidations {
    let not_run = |why: String| PrintValidations {
        messages: vec![vec![format!(
            "the document's XFA validations were not run before this print: {why}"
        )]],
        erring: false,
    };
    let Some(stated) = stated(document).filter(|stated| stated.resource) else {
        return PrintValidations::default();
    };
    let resource = match Resource::read(document) {
        Some(Ok(resource)) => resource,
        Some(Err(error)) => {
            return not_run(format!(
                "its XFA resource does not read, so whether its form asks for them (XFA 3.3 page \
                 1340's prePrint) is not known: {error}"
            ));
        }
        None => return PrintValidations::default(),
    };
    if !resource.config.validates_on_print() {
        return PrintValidations::default();
    }
    if stated.needs_rendering {
        return not_run(
            "it asks to be regenerated when opened (Table 29's /NeedsRendering), so its XFA form \
             is a dynamic one"
                .to_owned(),
        );
    }
    if let Some(why) = resource.template.dynamic() {
        return not_run(format!("its XFA form is a dynamic one: {why}"));
    }
    let table = crate::view::widgets_by_field_name(document);
    let fields = crate::submission::xfa_fields(document, view, &table);
    resource.before_print(&fields)
}

/// The Form DOM of `document`'s XFA resource: its template merged with its `datasets` packet, or
/// an empty merge where the resource holds none (XFA 3.3 chapter 4 page 172; ADR 3917). `None`
/// where the document states no resource in either of §K.2's forms.
///
/// Nothing on the launch path calls this, because the layout that would read it is not built
/// (ADR 4120): page one's cost of it is `doc/todo/78` section 6's measurement and ADRs 4099 and
/// 4119's, and the launch gate's `PDFVIEWER_LAUNCH_XFA_READ` forces it beside the open.
///
/// # Errors
///
/// [`MergeError`]: a template packet that will not read, or a merge that refuses.
pub fn merged(document: &Document) -> Option<Result<FormDom, MergeError>> {
    merged_reading(document, false).map(|merged| merged.map(|(_, form, _)| form))
}

/// [`merged`], with the template the Form DOM was merged from and the locales its fields are
/// displayed in (XFA 3.3 page 164, Rule 3; page 1153), which the layout reads beside it
/// ([`generated::page_one`]). The locales cost the array form's `localeSet` packet read, which
/// [`merged`] pays only where the form states a bind picture to read its data by.
///
/// # Errors
///
/// As [`merged`].
pub fn merged_with_template(
    document: &Document,
) -> Option<Result<(Template, FormDom, LocaleSet), MergeError>> {
    merged_reading(document, true)
}

/// The XFA resource's `config` packet alone, read without the template or the data: what ISO
/// 14289-1 section 7.15 asks of a form claiming PDF/UA-1 is one element of it.
///
/// `None` where the interactive form dictionary states no XFA resource in either of §K.2's
/// forms. A resource with no `config` packet states page 1340's and page 509's defaults; one whose
/// `config` does not read is recorded at its stream, as [`Resource::read`] records it, and read
/// as those defaults too, which is the answer a reader that cannot locate the element has.
#[must_use]
pub fn config(document: &Document) -> Option<Config> {
    let stated = match entry(document)? {
        Entry::Stream(id) => Some((id, "XDP")),
        Entry::Packets(packets) => named_packet(&packets, "config").map(|id| (id, "config")),
    };
    let Some((id, name)) = stated else {
        return Some(Config::default());
    };
    if let Ok(tree) = packet_tree(document, id, name) {
        return Some(Config::read(&tree));
    }
    document.record_repair(
        &crate::repair::XFA_CONFIG_UNREADABLE,
        pdf_syntax::Site::Object(id),
    );
    Some(Config::default())
}

/// The form's `template` element in the stream form's one tree, read the same way by
/// [`Resource::read`] and [`merged`].
///
/// The `template` packet is a child of the `xdp:xdp` root. A `config` packet before it holds a
/// `template` element of its own, the configuration's (XFA 3.3 page 1335), which is not the
/// form's (ADR 2482). Only a stream whose root has no `template` child falls back to any depth:
/// it is not the shape §K.2 gives, and a configuration's `template` can be picked there.
fn stream_template(tree: &xml::Tree) -> Option<usize> {
    tree.child(0, "template").or_else(|| tree.first("template"))
}

/// The form's `datasets` element as its bytes: the whole data of its packet where the array names one (§K.2),
/// and the element taken out of the one stream that is the whole resource otherwise, with the namespace
/// declarations it took from around it. `None` where the resource holds none this reader can read.
#[must_use]
pub fn datasets_element(document: &Document) -> Option<Vec<u8>> {
    match entry(document)? {
        Entry::Stream(id) => {
            // not a repair: a resource that cannot be read has no element to hand out (None), which the caller says.
            let (text, tree) = packet(document, id, "XDP").ok()?;
            let at = tree.first("datasets")?;
            tree.extracted(&text, at).map(String::into_bytes)
        }
        Entry::Packets(packets) => {
            let id = named_packet(&packets, "datasets")?;
            // not a repair: a packet that cannot be read has no element to hand out (None), which the caller says.
            let (bytes, tree) = decoded_packet(document, id, "datasets").ok()?;
            tree.first("datasets")?;
            Some(bytes.to_vec())
        }
    }
}

/// §K.2's two forms of the interactive form dictionary's `/XFA` entry: "either a stream
/// containing the entire XFA resource or an array specifying individual packets that together
/// make up the XFA resource".
enum Entry {
    /// The stream holding the whole resource.
    Stream(ObjectId),
    /// The array of packets, as written.
    Packets(std::sync::Arc<[Object]>),
}

/// The document's `/XFA` entry in one of §K.2's two forms, the one place this module reads it;
/// `None` where the catalog names no interactive form dictionary, the dictionary states no
/// entry, or the entry is of neither form.
fn entry(document: &Document) -> Option<Entry> {
    // not a repair: an unreadable catalog declines (None), the answer for a document with no
    //   `/AcroForm`; nothing is read in its place, and the catalog's own failure is recorded
    //   where the page tree reads it (CATALOG_UNREADABLE).
    let catalog = document.catalog().ok()?;
    let form = document.get_key(&catalog, "AcroForm");
    let form = form.as_dict()?;
    match form.get("XFA")?.clone() {
        Object::Reference(id) => match document.value_of(id) {
            Object::Stream(_) => Some(Entry::Stream(id)),
            Object::Array(packets) => Some(Entry::Packets(packets)),
            _ => None,
        },
        Object::Array(packets) => Some(Entry::Packets(packets)),
        _ => None,
    }
}

/// The stream §K.2's array names `wanted`, where it names one: its EXAMPLE 1 writes each packet
/// as a text string followed by a reference.
fn named_packet(packets: &[Object], wanted: &str) -> Option<ObjectId> {
    packets
        .as_chunks::<2>()
        .0
        .iter()
        .find_map(|pair| match pair {
            [Object::String(name), Object::Reference(id)]
                if pdf_syntax::text_string(name) == wanted =>
            {
                Some(*id)
            }
            _ => None,
        })
}

/// A merge's template and Form DOM, with the locales where they were asked for or the merge read
/// data in them.
type MergedForm = (Template, FormDom, LocaleSet);

/// The merge of [`merged`], with the locales where `locales` asks for them.
fn merged_reading(document: &Document, locales: bool) -> Option<Result<MergedForm, MergeError>> {
    Some(match entry(document)? {
        Entry::Stream(id) => merged_stream(document, id),
        Entry::Packets(packets) => merged_packets(document, &packets, locales),
    })
}

fn merged_stream(document: &Document, id: ObjectId) -> Result<MergedForm, MergeError> {
    let (text, tree) = packet(document, id, "XDP")?;
    // As `Resource::from_stream` reads them, from the one tree the stream holds.
    let locales = {
        let locale_set = tree.first("localeSet").map(|at| (&tree, at));
        let config = tree.first("config").is_some().then_some(&tree);
        noted(document, id, LocaleSet::read(locale_set, config))
    };
    let template = stream_template(&tree).ok_or(PacketError::Missing("template"))?;
    // XFA 3.3 page 172's `mergeMode` and the config's extended mapping rules (ADR 7181).
    let config = Config::read(&tree);
    let options = MergeOptions::new(MergeMode::read(&tree, template), &config, locales);
    let template = read_template(document, id, &tree, template, config.views());
    let datasets = tree
        .first("datasets")
        .map(|at| Datasets::new(text, tree, at));
    let form = FormDom::merge(&template, datasets.as_ref(), &options)?;
    Ok((template, form, options.locales))
}

fn merged_packets(
    document: &Document,
    packets: &[Object],
    locales: bool,
) -> Result<MergedForm, MergeError> {
    let named = |wanted: &str| named_packet(packets, wanted);
    let template_id = named("template").ok_or(PacketError::Missing("template"))?;
    // As `Resource::from_packets` reads them, `config` first.
    let config = config_tree(document, named("config"));
    let settings = config.as_ref().map_or_default(Config::read);
    // The template's tree is dropped once its containers are read, before the `datasets` packet
    // is parsed, so that the two trees are never held together (ADR 4107).
    let (template, mode) = {
        let tree = packet_tree(document, template_id, "template")?;
        let root = tree
            .first("template")
            .ok_or(PacketError::Missing("template"))?;
        (
            read_template(document, template_id, &tree, root, settings.views()),
            MergeMode::read(&tree, root),
        )
    };
    let datasets = match named("datasets") {
        Some(id) => {
            let (text, tree) = packet(document, id, "datasets")?;
            tree.first("datasets")
                .map(|at| Datasets::new(text, tree, at))
        }
        None => None,
    };
    // A bind picture reads the data in the form's locales (XFA 3.3 page 176); a form stating none
    // needs them only to be displayed.
    let read_by_picture = !settings.bind_pictures().is_empty() || template.states_a_bind_picture();
    let locales = (locales || read_by_picture)
        .then(|| Resource::locales(document, named("localeSet"), config.as_ref()));
    let options = MergeOptions::new(mode, &settings, locales.unwrap_or_default());
    let form = FormDom::merge(&template, datasets.as_ref(), &options)?;
    Ok((template, form, options.locales))
}

/// Logs what reading the `localeSet` packet in stream `id` read past: a `locale` with no `name`,
/// which XFA 3.3 page 954 says "must be supplied", is not kept, and is logged as
/// `XFA_LOCALE_NAME_ABSENT` at the stream.
fn noted(document: &Document, id: ObjectId, locales: LocaleSet) -> LocaleSet {
    if locales.unnamed {
        document.record_repair(
            &crate::repair::XFA_LOCALE_NAME_ABSENT,
            pdf_syntax::Site::Object(id),
        );
    }
    locales
}

/// The whole resource as one XDP document (§K.2: "\[t]he format of an XFA resource is described in
/// the XML Data Package (XDP) Specification"): the stream of the first form, or the packets of the
/// second in the array's order, whose first and last "specify begin and end tags for the xdp:xdp
/// element", so that their texts together are the document. An array whose first packet is neither
/// that begin tag ([`enclosed`]) nor named as it still names the packets the resource is made of, and they are read inside the
/// root page 1041 of XFA 3.3 names, declared as its page 1035 asks — a reading of a file §K.2's
/// sentence does not describe, so that its form is still submitted whole. `None` where the form
/// dictionary states no resource. The whole is held to [`MAX_PACKET_BYTES`].
fn resource_text(document: &Document) -> Option<Result<(String, xml::Tree), PacketError>> {
    let packets = match entry(document)? {
        Entry::Stream(id) => return Some(packet(document, id, "XDP")),
        Entry::Packets(packets) => packets,
    };
    let rooted = matches!(packets.first(), Some(Object::String(name)) if pdf_syntax::text_string(name) == "xdp:xdp")
        || enclosed(document, &packets);
    let mut whole = Vec::new();
    if !rooted {
        whole.extend_from_slice(b"<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">");
    }
    let ids = packet_streams(&packets);
    for id in ids {
        let object = document.value_of(id);
        let Some(stream) = object.as_stream() else {
            return Some(Err(PacketError::Undecodable("XDP")));
        };
        // Each packet decodes within what the whole has left, so the concatenation is bounded
        // while it is decoded, not after.
        let room = MAX_PACKET_BYTES.saturating_sub(whole.len());
        let bytes = match decoded_within_bound(document, stream, room, "XDP") {
            Ok(bytes) => bytes,
            Err(error) => return Some(Err(error)),
        };
        if whole.len().saturating_add(bytes.len()) > MAX_PACKET_BYTES {
            return Some(Err(PacketError::TooLarge {
                packet: "XDP",
                bytes: whole.len().saturating_add(bytes.len()),
            }));
        }
        whole.extend_from_slice(&bytes);
    }
    if !rooted {
        whole.extend_from_slice(b"</xdp:xdp>");
    }
    Some(
        xml::parse(&whole)
            .inspect(|tree| {
                // The packets are read as one text, so a reference is placed at no one of them.
                if tree.kept_reference {
                    document.record_repair(
                        &crate::repair::XFA_REFERENCE_UNDEFINED,
                        pdf_syntax::Site::WholeFile,
                    );
                }
            })
            .map(|tree| (String::from_utf8_lossy(&whole).into_owned(), tree))
            .map_err(|error| PacketError::Xml {
                packet: "XDP",
                error,
            }),
    )
}

/// The streams of §K.2's array, in its order: the second of each name-and-stream pair.
fn packet_streams(packets: &[Object]) -> Vec<ObjectId> {
    packets
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|pair| match pair {
            [_, Object::Reference(id)] => Some(*id),
            _ => None,
        })
        .collect()
}

/// The array form's `config` packet, stream `id`, where the array names one. One that does not
/// read leaves the form without its configured locale and with page 509's and page 1340's defaults
/// and every view, rather than refusing the fields that need none of them, and is recorded at its
/// stream (review 2489-Z11).
fn config_tree(document: &Document, id: Option<ObjectId>) -> Option<xml::Tree> {
    let id = id?;
    packet_tree(document, id, "config")
        .inspect_err(|_| {
            document.record_repair(
                &crate::repair::XFA_CONFIG_UNREADABLE,
                pdf_syntax::Site::Object(id),
            );
        })
        .ok()
}

/// The template under `root` of the packet stream `id`, every repair its reading made recorded at
/// that stream (ADR 3621); `views` are those its configuration lists.
fn read_template(
    document: &Document,
    id: ObjectId,
    tree: &xml::Tree,
    root: usize,
    views: &[String],
) -> Template {
    let (template, noted) = Template::read_in_views(tree, root, views);
    record_template_repairs(document, id, noted);
    template
}

/// Records at the packet stream `id` every repair reading its template made, each as its class.
fn record_template_repairs(document: &Document, id: ObjectId, noted: Vec<Noted>) {
    for noted in noted {
        let class = match noted {
            Noted::AttributeUnusable => &crate::repair::XFA_TEMPLATE_ATTRIBUTE_UNUSABLE,
            Noted::ContentAreaSizeAbsent => &crate::repair::XFA_CONTENT_AREA_SIZE_ABSENT,
        };
        document.record_repair(class, pdf_syntax::Site::Object(id));
    }
}

/// One packet's stream, decoded under [`MAX_PACKET_BYTES`] and parsed, with its text: what a
/// reader that splices into the packet ([`Datasets`], the redaction's writer) holds.
fn packet(
    document: &Document,
    id: ObjectId,
    name: &'static str,
) -> Result<(String, xml::Tree), PacketError> {
    let (bytes, tree) = decoded_packet(document, id, name)?;
    // `parse` has already refused bytes that are not UTF-8.
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok((text, tree))
}

/// One packet's stream, decoded under [`MAX_PACKET_BYTES`] and parsed, its text not kept.
///
/// A packet read only for what its elements say — the template, `config`, `localeSet` — needs no
/// copy of its text: the template's containers keep what they read. Not copying it is a template's
/// whole size less at the read's high-water, 4.0 MiB of `xfa_dhl_shipment`'s 4.3 MB template
/// (ADR 4107).
fn packet_tree(
    document: &Document,
    id: ObjectId,
    name: &'static str,
) -> Result<xml::Tree, PacketError> {
    decoded_packet(document, id, name).map(|(_, tree)| tree)
}

/// A packet stream's decoded bytes, the decode itself stopped past `most` bytes.
///
/// [`MAX_PACKET_BYTES`] is a decompression-bomb bound (principle 3), so it is held while the
/// stream inflates: a decode run to the document's own stream bound, a gibibyte by default, and
/// measured afterwards would have spent what the bound exists to refuse. A decode stopped there is
/// [`PacketError::DecodesPastBound`]; any other refusal is [`PacketError::Undecodable`], as it
/// was when the whole decode was asked for. Damage is not a refusal: the bytes that came out are
/// the packet, and the XML reader judges them (ADR 7141).
fn decoded_within_bound(
    document: &Document,
    stream: &pdf_syntax::Stream,
    most: usize,
    name: &'static str,
) -> Result<std::sync::Arc<[u8]>, PacketError> {
    match document.decoded_within(stream, most) {
        Ok(decoded) => Ok(decoded.data),
        Err(pdf_syntax::StreamRefusal::Filter {
            why: pdf_syntax::filter::FilterRefusal::TooLarge { .. },
            ..
        }) => Err(PacketError::DecodesPastBound { packet: name }),
        // not a repair: a decline — the packet is refused by name, nothing stands in for it.
        Err(_) => Err(PacketError::Undecodable(name)),
    }
}

/// One packet's decoded bytes, held to [`MAX_PACKET_BYTES`], and the tree parsed from them.
fn decoded_packet(
    document: &Document,
    id: ObjectId,
    name: &'static str,
) -> Result<(std::sync::Arc<[u8]>, xml::Tree), PacketError> {
    let object = document.value_of(id);
    let stream = object.as_stream().ok_or(PacketError::Undecodable(name))?;
    let bytes = decoded_within_bound(document, stream, MAX_PACKET_BYTES, name)?;
    // A decode the document's memo already held is handed out whole, whatever its length
    // (`Document::decoded_within`), so the length is still checked.
    if bytes.len() > MAX_PACKET_BYTES {
        return Err(PacketError::TooLarge {
            packet: name,
            bytes: bytes.len(),
        });
    }
    let tree = xml::parse(&bytes).map_err(|error| PacketError::Xml {
        packet: name,
        error,
    })?;
    if tree.kept_reference {
        document.record_repair(
            &crate::repair::XFA_REFERENCE_UNDEFINED,
            pdf_syntax::Site::Object(id),
        );
    }
    Ok((bytes, tree))
}

/// What the tests of this module and its submodules build documents with.
#[cfg(test)]
pub(crate) mod tests_support {
    use pdf_syntax::Document;

    /// Builds a document from object bodies numbered from 1; object 1 is the catalog.
    pub(crate) fn document(objects: &[&str]) -> Document {
        use std::fmt::Write as _;
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let _ = write!(
            out,
            "xref\n0 {}\n0000000000 65535 f \n",
            objects.len().saturating_add(1)
        );
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
            objects.len().saturating_add(1)
        );
        Document::open(out.into_bytes()).expect("a valid file")
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::document;
    use super::{Stated, stated};

    const PAGES: &str = "<< /Type /Pages /Kids [] /Count 0 >>";
    const PACKET: &str = "<< /Length 9 >>\nstream\n<xdp:xdp>\nendstream";

    /// §K.2's two forms of the entry — a stream, and an array of packets as its EXAMPLE 1 spells
    /// it — are each an XFA resource, and the catalog states nothing about regeneration.
    #[test]
    fn a_stream_or_an_array_of_packets_is_an_xfa_resource() {
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            PACKET,
        ]);
        let as_packets = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>",
            PAGES,
            PACKET,
            "<< /Fields [] /XFA [(xdp:xdp) 3 0 R (/xdp:xdp) 3 0 R] >>",
        ]);
        let hybrid = Some(Stated {
            resource: true,
            needs_rendering: false,
        });
        assert_eq!(stated(&as_stream), hybrid);
        assert_eq!(stated(&as_packets), hybrid);
    }

    /// The stream form's two readers, [`super::Resource::read`] and [`super::merged`], read the
    /// form's `template` and not the one a `config` packet before it holds (XFA 3.3 page 1335).
    #[test]
    fn the_stream_form_s_readers_pick_the_same_template() {
        use super::{Resource, merged};
        let text = format!(
            "{XDP_OPEN}<config xmlns=\"http://www.xfa.org/schema/xci/3.1/\"><template>\
             <base>x</base></template></config>{TEMPLATE}{DATASETS}</xdp:xdp>"
        );
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &stream(&text),
        ]);
        let resource = Resource::read(&as_stream)
            .expect("a resource")
            .expect("it reads");
        assert!(resource.template.resolve("form1.A").is_some());
        let form = merged(&as_stream).expect("a resource").expect("it merges");
        assert_eq!(form.bound(), 4);
    }

    fn stream(text: &str) -> String {
        format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len())
    }

    const XDP_OPEN: &str = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\">";
    const TEMPLATE: &str = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\">\
         <subform name=\"form1\"><field name=\"A\"/>\
         <subform name=\"S\"><field name=\"B\"/></subform></subform></template>";
    const DATASETS: &str = "<xfa:datasets xmlns:xfa=\"http://www.xfa.org/schema/xfa-data/1.0/\"><xfa:data>\
         <form1><A>one</A><S><B>two</B></S></form1></xfa:data></xfa:datasets>";

    /// The array form's merge, which drops the template's tree before it parses the `datasets`
    /// packet (ADR 4107), builds the Form DOM the stream form of the same resource builds, and
    /// the one a merge over what `Resource::read` read builds.
    #[test]
    fn the_array_form_merges_as_the_stream_form_does() {
        use super::{FormDom, MergeOptions, Resource, merged};
        let as_packets = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            PAGES,
            "<< /Fields [] /XFA [(xdp:xdp) 4 0 R (template) 5 0 R (datasets) 6 0 R \
             (</xdp:xdp>) 7 0 R] >>",
            &stream(XDP_OPEN),
            &stream(TEMPLATE),
            &stream(DATASETS),
            &stream("</xdp:xdp>"),
        ]);
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &stream(&format!("{XDP_OPEN}{TEMPLATE}{DATASETS}</xdp:xdp>")),
        ]);
        let resource = Resource::read(&as_packets)
            .expect("a resource")
            .expect("it reads");
        let outline = |form: FormDom| form.outline(&resource.template);
        let alone = FormDom::merge(
            &resource.template,
            Some(&resource.datasets),
            &MergeOptions::default(),
        )
        .expect("merges");
        let from_packets = merged(&as_packets).expect("a resource").expect("merges");
        let from_stream = merged(&as_stream).expect("a resource").expect("merges");
        assert_eq!(from_packets.bound(), 4);
        assert_eq!(outline(from_packets.clone()), outline(alone));
        assert_eq!(outline(from_packets), outline(from_stream));
    }

    /// XFA 3.3 page 847 lists `consumeData` and `matchTemplate` for a root subform's
    /// `mergeMode`; a value outside them names no method, and the document's merge is refused by
    /// name in both of §K.2's forms rather than built as either (ADR 7181).
    #[test]
    fn a_root_subform_stating_an_unlisted_merge_mode_is_refused_by_name() {
        use super::{MergeError, merged};
        let template = TEMPLATE.replace(
            "<subform name=\"form1\">",
            "<subform name=\"form1\" mergeMode=\"both\">",
        );
        let as_packets = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            PAGES,
            "<< /Fields [] /XFA [(xdp:xdp) 4 0 R (template) 5 0 R (datasets) 6 0 R \
             (</xdp:xdp>) 7 0 R] >>",
            &stream(XDP_OPEN),
            &stream(&template),
            &stream(DATASETS),
            &stream("</xdp:xdp>"),
        ]);
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &stream(&format!("{XDP_OPEN}{template}{DATASETS}</xdp:xdp>")),
        ]);
        for document in [as_packets, as_stream] {
            assert_eq!(
                merged(&document).expect("a resource").err(),
                Some(MergeError::MergeMode("both".to_owned()))
            );
        }
    }

    /// XFA 3.3 page 531: a config packet's `record` element nominates the data groups that are
    /// records, read from either form of the resource and followed (ADR 7501): the root subform
    /// binds the record `S` whatever the two are named (page 182), `A` finds nothing in it, and
    /// `B` binds by an ancestor match (page 185).
    #[test]
    fn a_config_that_nominates_records_is_followed() {
        use super::merged;
        let config = "<config xmlns=\"http://www.xfa.org/schema/xci/3.1/\"><present><common>\
                      <data><record>S</record></data></common></present></config>";
        let as_packets = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            PAGES,
            "<< /Fields [] /XFA [(xdp:xdp) 4 0 R (config) 5 0 R (template) 6 0 R \
             (datasets) 7 0 R (</xdp:xdp>) 8 0 R] >>",
            &stream(XDP_OPEN),
            &stream(config),
            &stream(TEMPLATE),
            &stream(DATASETS),
            &stream("</xdp:xdp>"),
        ]);
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &stream(&format!("{XDP_OPEN}{config}{TEMPLATE}{DATASETS}</xdp:xdp>")),
        ]);
        for document in [as_packets, as_stream] {
            let form = merged(&document).expect("a resource").expect("merges");
            assert_eq!(form.bound(), 2);
            assert_eq!(form.roots().len(), 1);
            assert_eq!(form.declined(), &[]);
        }
    }

    /// XFA 3.3 pages 69 and 170, in both of §K.2's forms and in [`Resource::read`]'s two readings: a
    /// subform whose `relevant` excludes the view the `config` packet lists is in neither the
    /// template nor the form, and is in both where the packet lists another.
    #[test]
    fn a_container_outside_the_configured_view_is_not_in_the_form() {
        use super::{Resource, merged};
        let template = TEMPLATE.replace(
            "<subform name=\"S\"",
            "<subform name=\"S\" relevant=\"-print\"",
        );
        assert_ne!(template, TEMPLATE);
        for (view, held) in [("print", false), ("screen", true)] {
            let config = format!(
                "<config xmlns=\"http://www.xfa.org/schema/xci/3.1/\"><present><common><template>\
                 <relevant>{view}</relevant></template></common></present></config>"
            );
            let as_packets = document(&[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
                PAGES,
                "<< /Fields [] /XFA [(xdp:xdp) 4 0 R (config) 5 0 R (template) 6 0 R \
                 (datasets) 7 0 R (</xdp:xdp>) 8 0 R] >>",
                &stream(XDP_OPEN),
                &stream(&config),
                &stream(&template),
                &stream(DATASETS),
                &stream("</xdp:xdp>"),
            ]);
            let as_stream = document(&[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
                PAGES,
                &stream(&format!("{XDP_OPEN}{config}{template}{DATASETS}</xdp:xdp>")),
            ]);
            for document in [as_packets, as_stream] {
                let resource = Resource::read(&document)
                    .expect("a resource")
                    .expect("it reads");
                assert_eq!(
                    resource.template.container_count(),
                    if held { 4 } else { 2 }
                );
                let form = merged(&document).expect("a resource").expect("merges");
                let outline = form.outline(&resource.template);
                assert_eq!(outline.contains("two"), held, "{outline}");
            }
        }
    }

    /// A stream of `inflated` bytes of XML whitespace, compressed and written in hexadecimal so the
    /// builder's text holds it: a small stream whose decode is large.
    fn bomb(inflated: usize) -> String {
        use std::fmt::Write as _;
        use std::io::Write as _;
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        let chunk = vec![b' '; 1 << 16];
        let mut left = inflated;
        while left > 0 {
            let take = left.min(chunk.len());
            encoder
                .write_all(chunk.get(..take).unwrap_or_default())
                .expect("a Vec takes every write");
            left = left.saturating_sub(take);
        }
        let compressed = encoder.finish().expect("a Vec takes every write");
        let mut hex = String::with_capacity(compressed.len().saturating_mul(2).saturating_add(1));
        for byte in &compressed {
            let _ = write!(hex, "{byte:02x}");
        }
        hex.push('>');
        format!(
            "<< /Length {} /Filter [/ASCIIHexDecode /FlateDecode] >>\nstream\n{hex}\nendstream",
            hex.len()
        )
    }

    /// `MAX_PACKET_BYTES` bounds the decode itself: a planted packet of a few kilobytes that
    /// inflates past it is refused as decoding past the bound, a refusal only the bounded decode
    /// gives, in both of §K.2's forms; and a packet of half the bound in the stream form decodes
    /// and reaches the XML reader, the control (review 2318's X02). Half, because the bound is the
    /// filter chain's and charges the hexadecimal stage's output as well as the inflated bytes.
    #[test]
    fn a_packet_that_inflates_past_the_bound_is_stopped_while_it_decodes() {
        use super::{MAX_PACKET_BYTES, PacketError, Resource};
        let past = bomb(MAX_PACKET_BYTES.saturating_add(1));
        assert!(
            past.len() < 200_000,
            "the planted stream is small: {}",
            past.len()
        );
        let as_stream = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &past,
        ]);
        let as_packets = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>",
            PAGES,
            "<< /Fields [] /XFA [(template) 4 0 R] >>",
            &past,
        ]);
        let stopped = |packet| Some(Err(PacketError::DecodesPastBound { packet }));
        assert_eq!(
            Resource::read(&as_stream).map(|read| read.map(drop)),
            stopped("XDP")
        );
        assert_eq!(
            super::resource_text(&as_packets).map(|read| read.map(drop)),
            stopped("XDP")
        );

        let inside = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            &bomb(MAX_PACKET_BYTES / 2),
        ]);
        // Whitespace is no element: the decode came out whole and the reader found no template.
        assert_eq!(
            Resource::read(&inside).map(|read| read.map(drop)),
            Some(Err(PacketError::Missing("template")))
        );
    }

    /// Table 29's flag is read where the catalog states it `true`, with or without a resource
    /// beside it, and its default `false` states nothing.
    #[test]
    fn needs_rendering_is_read_only_where_it_is_true() {
        let dynamic = document(&[
            "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true \
             /AcroForm << /Fields [] /XFA 3 0 R >> >>",
            PAGES,
            PACKET,
        ]);
        assert_eq!(
            stated(&dynamic),
            Some(Stated {
                resource: true,
                needs_rendering: true,
            })
        );
        let flag_alone = document(&[
            "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true >>",
            PAGES,
        ]);
        assert_eq!(
            stated(&flag_alone),
            Some(Stated {
                resource: false,
                needs_rendering: true,
            })
        );
        let default = document(&[
            "<< /Type /Catalog /Pages 2 0 R /NeedsRendering false >>",
            PAGES,
        ]);
        assert_eq!(stated(&default), None);
    }

    /// A form with no `/XFA`, and an `/XFA` of a type §K.2 does not allow, state no XFA form;
    /// a document with no form at all states nothing.
    #[test]
    fn an_acroform_alone_or_a_malformed_entry_states_no_xfa_form() {
        let plain = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> >>",
            PAGES,
        ]);
        let malformed = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA (template) >> >>",
            PAGES,
        ]);
        let none = document(&["<< /Type /Catalog /Pages 2 0 R >>", PAGES]);
        assert_eq!(stated(&plain), None);
        assert_eq!(stated(&malformed), None);
        assert_eq!(stated(&none), None);
    }
}
