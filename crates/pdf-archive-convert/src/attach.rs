//! `preserve` by attachment — the producer's own bytes kept as an embedded file.
//!
//! # What this is, and where it is available
//!
//! `doc/rfc/0007` section 4.6.1's second mechanism, beside [`super::preserve`]'s appended page.
//! The six targets differ about what may be *attached* rather than about what may be a page: ISO
//! 19005-2 section 6.8 and ISO 19005-4 section 6.9 require an embedded file to conform to a part
//! of ISO 19005, and Annex A lifts that for PDF/A-4f and Annex B for PDF/A-4e. So bytes that are
//! not a PDF can stay inside the archive at those two targets and nowhere else, which is why
//! [`super::config`] refuses the answer at the other four rather than quietly giving a page.
//!
//! # What is attached, and what is claimed about it
//!
//! Three sites, and the bytes are the producer's at each: the XMP packet
//! [`super::rewrite::Rewrite::FreshMetadataPacket`] replaces, the XFA resource
//! [`super::rewrite::Rewrite::XfaRemoved`] takes out of the interactive form dictionary, and the
//! signed source itself, whose signatures no rewrite can carry (ISO 32000-2 §12.8.1; ADR 9166).
//! None is re-encoded, re-indented or re-parsed on the way in — `CLAUDE.md`'s provenance fence is
//! what makes this remedy `preserve` rather than authoring.
//!
//! A fourth file is not bytes the producer wrote as one: the XFDF file ISO 19005-4 section 6.4.1
//! has a processor keep a form's values in, which [`super::xfdf`] writes out of the producer's own
//! field names and values (`doc/adr/9407`). It states its own media type and relationship.
//!
//! A fifth is the transfer functions a graphics state's removal took, written by
//! [`super::transfer`] as the producer's own objects in clause 7's syntax (`doc/adr/9431`): a
//! format this converter chose, holding nothing but what the producer stated.
//!
//! A sixth is what the three halftone rows' removals took — the names, the halftones a graphics
//! state stops naming, the origins — written by [`super::halftones`] as the entries each object
//! stated, in the same syntax and by the same choice (`doc/adr/9447`, `doc/adr/9471`).
//!
//! **The media type is the standard's own, and it is a `shall` rather than a choice.** §14.13.2
//! states both halves of it for an embedded file used as an associated file:
//!
//! > The embedded file stream dictionary shall include a valid MIME type value for the Subtype
//! > key. If the MIME type is not known, the value " application/octet-stream " shall be used.
//!
//! The bytes here arrive from a site whose whole subject is that this program could not read them
//! — a packet that broke ISO 16684-1's grammar, a resource this program has no engine for — so
//! the type is not known, and the clause says what to write when it is not. [`MEDIA_TYPE`] is
//! that value. `doc/adr/1270`. The signed source is the one file whose type *is* known — it is the
//! file this conversion read as a PDF — and it states [`SIGNED_ORIGINAL_MEDIA_TYPE`] (ADR 9166).
//!
//! # What the file says about the attachment
//!
//! §7.11.4's embedded file stream and §7.11.3's file specification are written by
//! [`pdf_model::attachment::filing`], which is the one writer of both in this tree (ADR 0814) and
//! the one writer of §7.9.6's `/Names` node (ADR 1211). What this module adds beside them is
//! Table 43's `/AFRelationship` and §14.13.3's catalog `/AF` — see [`RELATIONSHIP`] and
//! [`Attached::associated`].

use std::collections::BTreeSet;
use std::time::SystemTime;

use pdf_model::attachment::filing;
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::decision::Because;
use super::prepare::Spare;

/// The media type every file this module attaches states.
///
/// §14.13.2's own value for the case this module is always in:
///
/// > If the MIME type is not known, the value " application/octet-stream " shall be used.
///
/// The bytes come from a site whose subject is that this program could not read them, so the
/// type is not known and the clause states what stands in its place. Nothing here is a choice.
pub(super) const MEDIA_TYPE: &str = "application/octet-stream";

/// The media type the source states, attached whole, signed or not.
///
/// §14.13.2's first sentence, which [`MEDIA_TYPE`] answers for bytes nobody read:
///
/// > The embedded file stream dictionary shall include a valid MIME type value for the Subtype
/// > key.
///
/// The signed source is not such bytes: it is the file this conversion opened as a PDF and
/// verified each signature over, so its type is known, and the value ISO 32000-2 itself names for
/// a document submitted "as PDF, using the MIME media type application/pdf as defined by Internet
/// RFC 8118" (§12.7.6.2, Table 240) is the one it states (ADR 9166).
pub(super) const SIGNED_ORIGINAL_MEDIA_TYPE: &str = "application/pdf";

/// The §7.9.6 key and §7.11.2 file name the signed original is filed under.
///
/// A name this converter chooses, and a convention rather than a declaration: the media type is
/// where the claim about the bytes is ([`SIGNED_ORIGINAL_MEDIA_TYPE`]). One source is attached
/// per conversion, so no object number is needed to make it unique; a document that already
/// files something under it is refused by [`NAME_ALREADY_FILED`] rather than renamed.
pub(super) const SIGNED_ORIGINAL_NAME: &str = "signed-original.pdf";

/// The name the source is filed under where the permissions' `preserve` asks it attached and the
/// signatures' does not: the same convention as [`SIGNED_ORIGINAL_NAME`], for a source that need
/// not be signed (ADR 9167).
pub(super) const ORIGINAL_NAME: &str = "original.pdf";

/// The relationship every file this module attaches states.
///
/// §7.11.3's Table 43 defines the value, and the definition is the reason it is the right one:
///
/// > Source shall be used if this file specification is the original source material for the
/// > associated content.
///
/// What is attached is in every case the producer's original of something this conversion
/// replaced — the packet a fresh one stands in for, the XFA resource the `AcroForm` now stands
/// for, the signed file the whole archive was converted from — so `Source` is what the
/// relationship is. Table 43's NOTE 2 is why `Unspecified` would be
/// wrong: "Unspecified is to be used only when no other value correctly reflects the
/// relationship."
pub(super) const RELATIONSHIP: &str = "Source";

/// The relationship the XFDF file of a form's values states.
///
/// Not a reading of Table 43 but the clause's own word: ISO 19005-4 section 6.4.1 has the file
/// that keeps a form's values or logic state a relationship of `FormData`, which Table 43 lists.
pub(super) const FORM_DATA: &str = "FormData";

/// The sentence a person is owed when content is kept as a file rather than lost.
///
/// **Deliberately not an apology**, for [`super::preserve::PRESERVED_AS_A_PAGE`]'s reason:
/// nothing is lost and nothing is invented, and what changes is *where* the content is and what a
/// reader has to do to get at it (`doc/rfc/0007` section 2.1). A reader of the archive meets the
/// packet as a file to open rather than as metadata a tool reads.
pub const PRESERVED_AS_AN_ATTACHMENT: &str = "this content is the document's own, kept as a file \
     embedded in the archive because the target would not hold it where it was";

/// The `xmpMM:History` parameters recording every file attached, where any were.
///
/// `doc/questions/A55`'s rule read one mechanism over: what an archive carries that its producer
/// did not put there belongs in the *file* rather than only in a report somebody may not have
/// kept. The sentence is [`PRESERVED_AS_AN_ATTACHMENT`] verbatim, followed by what was kept and
/// the name it is filed under.
pub(super) fn attached_history(rows: &[AttachedFile]) -> Option<String> {
    use std::fmt::Write as _;
    if rows.is_empty() {
        return None;
    }
    let mut out = format!("{PRESERVED_AS_AN_ATTACHMENT}: ");
    for (index, row) in rows.iter().enumerate() {
        if index > 0 {
            out.push_str("; ");
        }
        let _ = write!(out, "{}, filed as {}", row.description, row.name);
    }
    if let Some(date) = rows
        .iter()
        .find_map(|row| row.dated_by_the_file_system.as_ref())
    {
        let _ = write!(
            out,
            "; dated {date}, when the file system says the source was last written, because the \
             source states no modification date"
        );
    }
    Some(out)
}

/// Why an attachment cannot be filed.
pub(super) const NO_SPARE_OBJECT: &str = "no unused object number could be found for the embedded \
     file this remedy attaches, so the objects §7.11.4 needs for it cannot be numbered";

/// Why a document that states no modification date cannot have its bytes attached.
pub(super) const NO_MODIFICATION_DATE: &str = "ISO 32000-2 §7.11.4.1's Table 45 makes an \
     embedded file stream's /Params /ModDate \"( Optional, required in the case of an embedded \
     file stream used as an associated file )\", and §14.13.2 makes it \"the latest modification \
     date of the source file\"; the source of these bytes is this document, whose document \
     information dictionary states no ModDate in §7.9.4's grammar and whose metadata stream states \
     no xmp:ModifyDate naming an instant, which Table 349's NOTE 8 makes the other place the date \
     is written, no file system was asked when it last wrote the source, and a date this converter \
     chose would be one nobody stated";

/// Why a catalog this conversion cannot read stops an attachment.
pub(super) const NO_CATALOG: &str = "the attachment is filed in the name tree §7.7.4 puts in the \
     document catalog, and this document states no catalog this conversion can read";

/// Why a file specification that is not a dictionary stops an attachment.
///
/// §7.11.3 makes a file specification a dictionary and [`filing::file_specification`] writes one,
/// so nothing reaches this. It is a refusal rather than a comment claiming the case away, which
/// is what the rest of this verb does with an impossible shape.
pub(super) const NOT_A_SPECIFICATION: &str = "the file specification this remedy wrote for the \
     attachment is not a dictionary, which §7.11.3 makes it, so the attachment is refused rather \
     than filed under something no reader can follow";

/// Why a name tree longer than one walk reads stops an attachment (ADR 9894).
pub(super) const TREE_PAST_BOUND: &str = "the document's /EmbeddedFiles name tree (ISO 32000-2 \
     §7.9.6) holds more than one walk of it reads, and the tree this remedy would write from what \
     was read would lose the files past that point";

/// Why a name the document already files something under stops an attachment.
pub(super) const NAME_ALREADY_FILED: &str = "the §7.9.6 name this remedy would file the \
     producer's bytes under is already a key in this document's EmbeddedFiles tree, and a tree \
     stating one key twice is not a tree. The name carries the object number the bytes came from, \
     so a document reaching this has filed an attachment under a name of exactly that shape";

/// One thing to keep as an embedded file.
pub(super) struct Keeping<'a> {
    /// The requirement whose refusal this answers.
    pub(super) site: &'static str,
    /// The §7.9.6 key and §7.11.2 file name, which are the same string.
    pub(super) name: String,
    /// What the bytes are, in the words the report and Table 43's `/Desc` both use.
    pub(super) description: String,
    /// The bytes, the producer's own.
    pub(super) bytes: &'a [u8],
    /// The media type §14.13.2 has the stream state: [`MEDIA_TYPE`] for bytes this program did
    /// not read, [`SIGNED_ORIGINAL_MEDIA_TYPE`] for the source it did.
    pub(super) media_type: &'static str,
    /// Table 43's `/AFRelationship`: [`RELATIONSHIP`] for the producer's original of something
    /// replaced, [`FORM_DATA`] for the form's values ISO 19005-4 section 6.4.1 keeps.
    pub(super) relationship: &'static str,
}

/// One file the document already holds, filed in the name tree because what named it is removed.
///
/// ISO 19005-4 section 6.3.1's `FileAttachment` annotation at PDF/A-4 and PDF/A-4e: the annotation
/// goes and the file specification its `/FS` names stays, as the value of a `/EmbeddedFiles` key
/// (`doc/adr/2067` section 4). Nothing is written for it but the key: the specification and its
/// stream are the producer's objects, carried as they are.
pub(super) struct Filing {
    /// The requirement whose refusal this answers.
    pub(super) site: &'static str,
    /// The annotation that named it, for the report.
    pub(super) annotation: ObjectId,
    /// That annotation's §12.5.6.1 subtype, for the report.
    pub(super) subtype: &'static str,
    /// The file's own name, §7.11.3's `/UF` or `/F` as the specification states it.
    pub(super) name: String,
    /// The annotation's `/FS` value: a reference to the specification, or the dictionary itself.
    pub(super) specification: Object,
}

/// One file this conversion filed in the name tree, for the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptAttachment {
    /// The requirement whose refusal it answers.
    pub site: &'static str,
    /// The key it is filed under in the `/EmbeddedFiles` tree.
    pub name: String,
    /// The annotation that named it, which the output no longer holds.
    pub annotation: String,
}

impl KeptAttachment {
    /// One kept attachment as JSON.
    pub(super) fn to_json(&self) -> pdf_transform::json::Value {
        pdf_transform::json::Value::Object(vec![
            (
                "requirement".to_owned(),
                pdf_transform::json::Value::text(self.site.to_owned()),
            ),
            (
                "name".to_owned(),
                pdf_transform::json::Value::text(self.name.clone()),
            ),
            (
                "annotation".to_owned(),
                pdf_transform::json::Value::text(self.annotation.clone()),
            ),
        ])
    }
}

/// One file this conversion attached, for the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFile {
    /// The requirement whose refusal it answers.
    pub site: &'static str,
    /// The name it is filed under, in the `/EmbeddedFiles` tree and in `/F` and `/UF`.
    pub name: String,
    /// What it holds, in the same words `/Desc` states.
    pub description: String,
    /// How many bytes, which is what Table 45's `/Size` states.
    pub size: usize,
    /// The media type its stream states.
    pub media_type: &'static str,
    /// The relationship its specification states.
    pub relationship: &'static str,
    /// The date its stream states, where that is the file system's word for when the source was
    /// last written, the source itself stating none ([`super::ArchivePlan::source_modified`]).
    pub dated_by_the_file_system: Option<String>,
}

impl AttachedFile {
    /// One attachment as JSON.
    pub(super) fn to_json(&self) -> pdf_transform::json::Value {
        pdf_transform::json::Value::Object(vec![
            (
                "requirement".to_owned(),
                pdf_transform::json::Value::text(self.site.to_owned()),
            ),
            (
                "name".to_owned(),
                pdf_transform::json::Value::text(self.name.clone()),
            ),
            (
                "description".to_owned(),
                pdf_transform::json::Value::text(self.description.clone()),
            ),
            (
                "size".to_owned(),
                pdf_transform::json::Value::count(self.size),
            ),
            (
                "media_type".to_owned(),
                pdf_transform::json::Value::text(self.media_type.to_owned()),
            ),
            (
                "relationship".to_owned(),
                pdf_transform::json::Value::text(self.relationship.to_owned()),
            ),
            (
                "dated_by_the_file_system".to_owned(),
                self.dated_by_the_file_system
                    .as_ref()
                    .map_or(pdf_transform::json::Value::Null, |date| {
                        pdf_transform::json::Value::text(date.clone())
                    }),
            ),
        ])
    }
}

/// What attaching decided: the objects to add, where the tree goes, and what to report.
#[derive(Debug)]
pub(super) struct Attached {
    /// The objects this conversion adds, in the *source's* numbering.
    ///
    /// Two per attachment — §7.11.4's stream and §7.11.3's specification — and one `/Names` node
    /// for the whole tree, ready for [`super::prepare::Prepared::added`] to hand to the walk.
    pub(super) written: Vec<(ObjectId, Object)>,
    /// The `/EmbeddedFiles` name tree's new root node.
    pub(super) tree: ObjectId,
    /// The specifications §14.13.3's catalog `/AF` array gains.
    ///
    /// > One or more files may be associated with the PDF document as a whole by including a file
    /// > specification dictionary (7.11.3, "File specification dictionaries") for each file as one
    /// > of the members of the array value of the AF key in the document catalog (7.7.2, "Document
    /// > catalog dictionary").
    ///
    /// The attachment is about the document rather than about any page of it — a packet is the
    /// document's metadata, an XFA resource is the document's form — so the catalog is where
    /// §14.13.3 puts the association.
    pub(super) associated: Vec<ObjectId>,
    /// What was attached, for the report.
    pub(super) rows: Vec<AttachedFile>,
    /// What the document already held and is now filed in the tree, for the report.
    pub(super) kept: Vec<KeptAttachment>,
}

/// Files each of `keeps` as an embedded file, or the reason none can be.
///
/// **Nothing is attached for a document that asks for none**: the caller reaches here only where
/// the operator's configuration named an attaching `preserve` whose requirement this document
/// failed, which is `doc/adr/0947`'s first rule applied to a remedy.
pub(super) fn attach(
    document: &Document,
    catalog: Option<&Dictionary>,
    (keeps, filings): (&[Keeping<'_>], &[Filing]),
    source_modified: Option<SystemTime>,
    spare: &mut Spare,
) -> Result<Attached, Because> {
    let Some(catalog) = catalog else {
        return Err(Because::NotBuiltYet(NO_CATALOG));
    };
    // The tree as the document states it now: every key the producer filed, kept so that the one
    // `/Names` node this writes holds them all. §7.9.6 permits the single-node shape outright —
    // "[i]f the root node has a Names entry, it shall be the only node in the tree" — and ADR
    // 1211 is why this tree has exactly one writer of it.
    let existing = filing::Tree::read(document, catalog, &|id| document.get(id));
    if let Some(cut) = existing.cut {
        document.record_cut(cut);
        return Err(Because::NotBuiltYet(TREE_PAST_BOUND));
    }
    let (modified, by_the_file_system) = dated(document, source_modified);
    // Every kept file is associated with the catalog, so each one's stream needs the date.
    if !keeps.is_empty() && modified.is_none() {
        return Err(Because::NotBuiltYet(NO_MODIFICATION_DATE));
    }
    let mut entries = existing.entries.clone();
    let mut written = Vec::new();
    let mut associated = Vec::new();
    let mut rows = Vec::new();
    let mut taken: BTreeSet<Vec<u8>> = existing
        .entries
        .iter()
        .map(|(key, _)| key.clone())
        .collect();
    for keep in keeps {
        // The key is the name tree's text string and the specification's `/F` and `/UF`
        // (`file_specification`): §7.9.2.2's encoding, as the existing keys are compared.
        let key = pdf_syntax::text_string::encode_text_string(&keep.name);
        if !taken.insert(key.clone()) {
            return Err(Because::NotBuiltYet(NAME_ALREADY_FILED));
        }
        let stream = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        let specification = spare
            .take(document)
            .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
        // Table 45's `/ModDate`, required of an associated file's stream, answered from the file
        // rather than from a clock: §14.13.2 makes it "the latest modification date of the source
        // file", and the source of these bytes is this document, whose own latest modification
        // date §14.3.3's Table 349 states, or the file system does where the document does not (ADR
        // 10225). Table 45's `/CreationDate` is left out: it is "[t]he
        // date and time when the embedded file was created" and nothing in the document says when
        // a packet it happened to hold came into being.
        written.push((
            stream,
            filing::embedded_file_stream_dated(keep.bytes, Some(keep.media_type), None, modified),
        ));
        let Object::Dictionary(mut dict) =
            filing::file_specification(&key, stream, Some(&keep.description))
        else {
            return Err(Because::NotBuiltYet(NOT_A_SPECIFICATION));
        };
        // Table 43's `/AFRelationship`, which ISO 19005-4 section 6.9 requires of every embedded
        // file's specification. `filing.rs` does not write it, and rightly: nothing it is told
        // about a caller's file says what the relationship is. Here each keeping states its own
        // — [`RELATIONSHIP`] or [`FORM_DATA`].
        dict.insert(
            Name::new(&b"AFRelationship"[..]),
            Object::Name(Name::new(keep.relationship.as_bytes())),
        );
        written.push((specification, Object::Dictionary(dict)));
        entries.push((key, Object::Reference(specification)));
        associated.push(specification);
        rows.push(AttachedFile {
            site: keep.site,
            name: keep.name.clone(),
            description: keep.description.clone(),
            size: keep.bytes.len(),
            media_type: keep.media_type,
            relationship: keep.relationship,
            dated_by_the_file_system: by_the_file_system.clone(),
        });
    }
    // A file the document already holds keeps its own name where no key is filed under it yet;
    // where one is, the object number of the specification's annotation makes it unique, the
    // same rule [`filed_as`] states for this module's own names.
    let mut kept = Vec::new();
    for filed in filings {
        // A specification the tree already files is kept already: the annotation and the tree
        // named the same object, and a second key for it would list one file twice.
        if filed.specification.as_reference().is_some_and(|at| {
            existing
                .entries
                .iter()
                .any(|(_, value)| value.as_reference() == Some(at))
        }) {
            continue;
        }
        let mut name = filed.name.clone();
        if taken.contains(&pdf_syntax::text_string::encode_text_string(&name)) {
            name = format!(
                "{} ({} {})",
                filed.name, filed.annotation.number, filed.annotation.generation
            );
        }
        let key = pdf_syntax::text_string::encode_text_string(&name);
        if !taken.insert(key.clone()) {
            return Err(Because::NotBuiltYet(NAME_ALREADY_FILED));
        }
        entries.push((key, filed.specification.clone()));
        kept.push(KeptAttachment {
            site: filed.site,
            name,
            annotation: format!(
                "the {} annotation in object {} {}",
                filed.subtype, filed.annotation.number, filed.annotation.generation
            ),
        });
    }
    let tree = spare
        .take(document)
        .ok_or(Because::NotBuiltYet(NO_SPARE_OBJECT))?;
    written.push((tree, filing::tree_root(entries)));
    Ok(Attached {
        written,
        tree,
        associated,
        rows,
        kept,
    })
}

/// The document's own latest modification date, where it states one.
///
/// What §14.13.2 asks an associated file's `/ModDate` to carry is "the latest modification date
/// of the source file", and for bytes taken out of this document the source file is this
/// document. Table 349's `/ModDate` is where it says so, in §7.9.4's grammar, which is the
/// grammar Table 45's entry is written in too — so nothing is converted and nothing is guessed.
///
/// Where the dictionary has no `/ModDate` entry, the document-level packet's `xmp:ModifyDate` is
/// read: ISO 32000-2 §14.3.3's Table 349 names it as the other place the same date is written —
///
/// > NOTE 8 The xmp:ModifyDate entry in the document's metadata stream can be used to represent
/// > the date and time the document was most recently modified.
///
/// — and it is the producer's statement as much as the dictionary's is (`doc/adr/9487`). It is
/// taken only where it names an instant, its zone stated: ISO 16684-1 leaves a date with no zone
/// unknown, while §7.9.4 reads the same fields as Greenwich time, so writing it would state an
/// instant the producer did not (`doc/adr/4145`). A dictionary entry that is present and not a
/// date is not passed over for the packet: the producer wrote a date there and it cannot be read.
///
/// `None` where neither states one. Table 45 makes the entry "( Optional, required in the case
/// of an embedded file stream used as an associated file )", so [`attach`] then attaches nothing
/// rather than write a stream without it (`doc/adr/2820`). The dictionary's date is read as the
/// text string §7.9.4 makes it, in whichever of §7.9.2.2's encodings it is written
/// (`doc/adr/2358`).
fn modification_date(document: &Document) -> Option<pdf_syntax::Date> {
    let info = document.get_key(document.trailer(), "Info");
    if let Some(stated) = info.as_dict().and_then(|info| info.get("ModDate")) {
        let text = document.resolve(stated);
        return pdf_syntax::Date::parse(&pdf_syntax::text_string::text_string(text.as_string()?));
    }
    // not a repair: a packet this reader cannot parse states no date it can read, and the
    // caller refuses by name (NO_MODIFICATION_DATE); nothing is read in its place.
    let packet = pdf_model::xmp::Xmp::document(document)?.ok()?;
    crate::prepare::xmp_date(packet.modified()?).filter(|date| date.offset.is_some())
}

/// The date of a file made of this document's bytes, and the same date in words where it is the
/// file system's: the document's own where it states one, and else when the file system says the
/// source was last written (`doc/adr/10225`).
fn dated(
    document: &Document,
    source_modified: Option<SystemTime>,
) -> (Option<pdf_syntax::Date>, Option<String>) {
    if let Some(stated) = modification_date(document) {
        return (Some(stated), None);
    }
    let kept = source_modified.and_then(file_system_date);
    (kept, kept.map(|date| date.to_string()))
}

/// Whether a file made of this document's bytes can be dated.
pub(super) fn is_dated(document: &Document, source_modified: Option<SystemTime>) -> bool {
    dated(document, source_modified).0.is_some()
}

/// The date `modified` is in §7.9.4's grammar, in Greenwich time.
fn file_system_date(modified: SystemTime) -> Option<pdf_syntax::Date> {
    crate::prepare::xmp_date(&pdf_model::xmp::instant(modified)?)
}

/// The name one attachment is filed under: what it is, the object it came from, and an extension.
///
/// **The object number is what makes it unique**, which a name a converter chooses otherwise is
/// not: two metadata streams replaced in one document would file two attachments, and §7.9.6
/// compares keys "on a simple byte-by-byte basis". The extension is a convention rather than a
/// declaration — the media type is where a claim about the bytes would be, and [`MEDIA_TYPE`] is
/// what this converter has to say there.
pub(super) fn filed_as(stem: &str, at: ObjectId, extension: &str) -> String {
    format!("{stem}-{}-{}.{extension}", at.number, at.generation)
}

/// The XFA resource's bytes, as the interactive form dictionary states them.
///
/// §12.7.3's Table 224 makes the entry "\[a] stream or array containing an XFA resource", and
/// Annex K says what the array is: "\[a] packet is a pair of a string and stream. The string
/// contains the name of the XML element and the stream contains the complete text of this XML
/// element. Each packet represents a complete XML element, with the exception of the first and
/// last packet, which specify begin and end tags for the xdp:xdp element". So the resource is the
/// streams in the order the array states them, end to end, and nothing between them: the first
/// opens the document element and the last closes it.
///
/// # Errors
///
/// [`XFA_NOT_READABLE`] where the entry is neither shape, where an array is not wholly pairs of a
/// string and a stream, or where a stream will not decode: there is then no whole resource to
/// keep, and part of one is not attached (ADR 2997). [`XFA_TOO_LONG`] where the packets together
/// are longer than this reader holds of one stream: an array may name one stream any number of
/// times, and the file attached is one stream of the output (ADR 9596).
pub(super) fn xfa_resource(document: &Document, form: &Dictionary) -> Result<Vec<u8>, Because> {
    let unreadable = || Because::NotBuiltYet(XFA_NOT_READABLE);
    let most = document.limits().max_stream_len;
    let entry = document.get_key(form, "XFA");
    if let Some(stream) = entry.as_stream() {
        return document
            .decoded_stream_data(stream)
            .map(|bytes| bytes.to_vec())
            .ok_or_else(unreadable);
    }
    let packets = entry.as_array().ok_or_else(unreadable)?;
    if packets.is_empty() || !packets.len().is_multiple_of(2) {
        return Err(unreadable());
    }
    let mut out = Vec::new();
    for [name, packet] in packets.as_chunks::<2>().0 {
        if !matches!(document.resolve(name), Object::String(_)) {
            return Err(unreadable());
        }
        let packet = document.resolve(packet);
        let data = packet
            .as_stream()
            .and_then(|stream| document.decoded_stream_data(stream))
            .ok_or_else(unreadable)?;
        if out.len().saturating_add(data.len()) > most {
            return Err(Because::NotBuiltYet(XFA_TOO_LONG));
        }
        out.extend_from_slice(&data);
    }
    if out.is_empty() {
        return Err(unreadable());
    }
    Ok(out)
}

/// Why an XFA resource that cannot be read whole is not kept as a file.
const XFA_NOT_READABLE: &str = "this configuration keeps the XFA resource as an embedded file, \
     and §12.7.3's Table 224 makes the entry a stream or an array of packets whose streams are \
     the resource end to end. This document's XFA is neither shape, or one of its streams will \
     not decode — so what could be attached is part of a resource rather than the resource, and \
     the removal beside it does not happen either";

/// Why an XFA resource longer than one stream may be is not kept as a file.
const XFA_TOO_LONG: &str = "this configuration keeps the XFA resource as an embedded file, and the \
     packets this document's XFA array names are together longer than this reader holds of one \
     stream, which the file would be; what could be attached is part of a resource rather than the \
     resource, and the removal beside it does not happen either";

#[cfg(test)]
mod tests {
    use pdf_syntax::object::Object;
    use pdf_syntax::{Document, Limits};

    use super::xfa_resource;

    /// ADR 9596: Annex K's array may name one stream many times, so the resource it states is
    /// longer than the file by whatever the array says; past what this reader holds of one stream
    /// it is refused rather than built.
    #[test]
    fn an_xfa_array_naming_one_packet_a_thousand_times_is_bounded_as_one_stream_is() {
        const PACKET: usize = 1000;
        let packets = "(template) 2 0 R ".repeat(1000);
        let bytes = format!(
            "%PDF-1.7\n1 0 obj\n<< /Type /Catalog /AcroForm << /XFA [{packets}] >> >>\nendobj\n\
             2 0 obj\n<< /Length {PACKET} >>\nstream\n{}\nendstream\nendobj\n\
             trailer\n<< /Size 3 /Root 1 0 R >>\n",
            "x".repeat(PACKET)
        );
        let kept = |most: usize| {
            let limits = Limits {
                max_stream_len: most,
                ..Limits::DEFAULT
            };
            let document = Document::open_with_limits(bytes.clone().into_bytes(), limits)
                .expect("the fixture opens");
            let catalog = document.catalog().expect("a catalog");
            let Object::Dictionary(form) = document.get_key(&catalog, "AcroForm") else {
                panic!("a form");
            };
            xfa_resource(&document, &form).map_or(0, |resource| resource.len())
        };
        assert_eq!(
            kept(PACKET * 1000),
            PACKET * 1000,
            "at the bound it is whole"
        );
        assert_eq!(kept(PACKET * 999), 0, "and past it nothing is kept");
    }
}
