//! ISO 32000-2 §7.11.4's embedded files, reached through §7.7.4's name dictionary.
//!
//! §7.11 is refused by architecture: a file specification "refers to a file external to the PDF
//! file" and this renderer has no filesystem to open one (principle 3, ADR 0014). §7.11.4 is the
//! one part of the family that asks for no filesystem at all — the bytes are *inside* the
//! document — and the clause says why they are there: embedding "makes the PDF file a
//! self-contained unit that can be stored or transmitted as a single entity".
//!
//! # What this reads and what it deliberately does not do
//!
//! It reads the *list*: each attachment's name, its description, its MIME subtype and Table 45's
//! parameters, and the stream object the bytes are in. It does **not** decode the bytes and it
//! does not write anything anywhere. Two reasons, and only the first is about principle 3:
//!
//! - Writing a file is the one thing the sandbox exists to prevent, and an attachment is
//!   arbitrary data a document controls. Extracting one is a person's decision, taken in a
//!   viewer that can ask.
//! - Decoding eagerly would inflate every attachment of every document that has one, on the
//!   path that opens a document. A 200 MB spreadsheet is a legal attachment.
//!
//! `Attachment::stream` is what a caller that *has* asked hands to `Document::decoded_stream_data`.
//!
//! # Where the two routes meet
//!
//! §7.11.4.1 gives an embedded file two homes — "\[a]ny file specification dictionary in the
//! document may have an EF entry", and "\[e]mbedded file streams may be associated with the
//! document as a whole through the `EmbeddedFiles` entry in the PDF file's name dictionary".
//! [`attachments`] walks the second, which is a *list* a panel shows; [`of_annotation`] reads
//! the first as §12.5.6.15's file attachment annotation states it, which is a file a person
//! reaches by clicking the paperclip on the page. Without the second route the corpus's one file
//! attachment annotation — and the six in ISO 32000-2's own PDF — would embed files no part of
//! this program could reach (ADR 0295).
//!
//! # §14.13's associated files are the same specifications, reached from elsewhere
//!
//! An associated file is a file specification carrying an `/AFRelationship`, named by an `/AF`
//! array on the object it belongs to. §14.13.1 lists **eight** objects that may carry one — the
//! catalog, a page, a graphics object, a structure element, an `XObject`, a `DPart`, an
//! annotation, and a metadata stream, which is the one it gives no subclause of its own.
//! [`associated`] reads such an array from any dictionary, which is sound for seven of them
//! because the clause says the same sentence about each: "\[t]he relationship that the associated
//! files have to the … is supplied by the `AFRelationship` key in each file specification
//! dictionary".
//!
//! **The graphics object is the exception and it is not a small one**: §14.13.5 puts the array
//! in a marked-content property list under `/MCAF` rather than in a dictionary under `/AF`, so
//! [`associated_in_property_list`] exists and this module has two readers rather than one. A
//! reader that believed the "same sentence about every one" summary would state seven sites and
//! find six.
//!
//! **And an associated file has two forms rather than one.** §14.13.2: "\[t]he file specification
//! for an associated file represents either a file external to the PDF file or an embedded file
//! stream … within the PDF file", with NOTE 1 recommending the second rather than requiring it.
//! [`associated`] answers the recommended form and [`external_associated`] the other: a
//! specification with no `/EF` is still read, because §7.11.1's refusal is about *following* a
//! file rather than about naming one. ADR 0918.
//!
//! [`attachments`] asks the catalog and the document parts, which is what a panel can afford when
//! a document opens. What pages, annotations, `XObject`s, marked content and structure elements
//! carry is [`linked`]'s, and [`everywhere`] puts all of it in one list for a caller that goes
//! through the whole document (ADR 11625).
//!
//! `witness_census --pdfjs AF` counts the documents that state one, and
//! `associated_file_census` splits them by form; each site's own share is in that subclause's
//! ledger row.
//!
//! 10 of the 974 corpus documents carry a `/Names /EmbeddedFiles` tree, holding 23 files
//! between them — mostly `application/mathml+xml` fragments from a LaTeX producer, one
//! `foo.txt`, and two attached PDFs. Two of the 23 refuse to decode, and correctly: they are in
//! documents whose `/Encrypt` this reader has no password for, and §7.6.6 puts the refusal on
//! the stream whose key is missing rather than on the file.

use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Object, Stream, tree};

pub mod everywhere;
pub mod filing;
pub mod linked;
pub mod rich_media;

/// Most attachments listed from one document.
///
/// A `/EmbeddedFiles` tree is a list a person scrolls; a document naming a million files is one
/// making a reader work.
///
/// Where one stops here, the document's log says so (`model/listed-files`) and a window
/// tells the person: a list that ends is otherwise read as the whole of what the file holds.
pub const MAX_ATTACHMENTS: usize = 4096;

/// Most bytes the names of one specification's related files take together: 256 for each of
/// [`MAX_ATTACHMENTS`], which is what a file system lets one be.
///
/// §7.3.4 bounds no string, and [`related`] copies each pair's name, so one long string that every pair
/// names by reference would be copied as often as it is named (ADR 10604).
const MAX_RELATED_NAME_BYTES: usize = MAX_ATTACHMENTS * 256;

/// Records that a list of files ended at [`MAX_ATTACHMENTS`] with more behind it.
fn say_the_list_is_cut(document: &Document) {
    document.record_cut(crate::repair::cut(
        &crate::repair::LISTED_FILES,
        pdf_syntax::Site::WholeFile,
        MAX_ATTACHMENTS.saturating_add(1),
        MAX_ATTACHMENTS,
    ));
}

/// The pairs of the name tree under `root`, and a record in the document's log where the walk
/// stopped short of its end, so that what is listed from them is not taken for all it holds.
pub(crate) fn pairs_of(document: &Document, root: &Dictionary) -> Vec<(Vec<u8>, Object)> {
    let resolve = |object: &Object| document.resolve(object);
    let walked = tree::name_pairs_within(root, &resolve, tree::MAX_TREE_PAIRS);
    if let Some(cut) = walked.cut {
        document.record_cut(cut);
    }
    walked.pairs
}

/// One embedded file: §7.11.3's file specification with §7.11.4's stream behind it.
#[derive(Debug, Clone)]
pub struct Attachment {
    /// The name the `/EmbeddedFiles` tree filed it under, or the file specification's own name.
    ///
    /// §7.11.4.1 makes the `/EmbeddedFiles` tree map strings to file specifications, and its NOTE
    /// says that before PDF 1.6 a document-level embedded file had to be identified by the string
    /// the name dictionary filed it under. So the tree's key is a name and not necessarily a file
    /// name, which is why [`Self::file_name`] is a separate answer.
    ///
    /// **Both halves are prose rather than quotation.** The NOTE prints *name string*, and Errata
    /// Collection 3's Issue #214 (`/State` `Review` `Completed`) replaces that term with *string*
    /// wherever ISO 32000-2:2020 states it — one `Text` note carrying the instruction and a handful
    /// of illustrative strikes, five of them on §7.7.4's own Table 32. Nothing is struck at this
    /// clause, so `doc/md/` keeps the published wording and no sweep can reach a quotation of it;
    /// what the key *is* does not move under either printing.
    ///
    /// The first half's source sentence — "shall map name strings to file specifications" — is one
    /// Errata Collection 3 replaces outright, with the two bullets it came from (Issue #481,
    /// `/State` `Review` `Completed`, ADR 0254), and the replacement says the same thing about
    /// this tree while adding §7.11.2's `/RF` beside `/EF` as the second place an embedded file
    /// stream may be specified. Nothing here changes: the tree is walked
    /// for its keys either way.
    pub name: String,
    /// Table 43's `/UF`, or `/F` where the file states no Unicode form.
    ///
    /// `/UF` first because Table 43 says so — it is "\[a] Unicode text string that provides file
    /// specification", and the clause's own note is that `/F` is a byte string in a
    /// platform-dependent encoding. Neither is a path this program will open; what they are for
    /// here is telling a person which file this is.
    pub file_name: Option<String>,
    /// Table 43's `/Desc`, which since PDF 1.6 "should be used to provide a textual description
    /// of the embedded file, which can be displayed in the user interface".
    pub description: Option<String>,
    /// Table 44's `/Subtype`: the embedded file's MIME media type, as the file spells it.
    ///
    /// Kept as written. The clause makes it a *name* whose value is a MIME media type spelled so
    /// that a PDF name can carry it — `#2F` for the solidus, which the name lexer has already
    /// undone by the time this is read, leaving the media type.
    ///
    /// **Errata Collection 3 narrows what a producer may put here** (Issue #155, `/State`
    /// `Review` `Completed`, ADR 0254): "the MIME media type names defined in Internet RFC
    /// 2046, with the provision that characters not permitted in names" becomes a subset of
    /// RFC 2046 section 2 — the top-level type and its description separated by a solidus, with no
    /// `;`, `=`, `#`, parameters or sub-parameters. Every requirement in it is on the writer,
    /// and a reader that answered only the types the amended clause permits would drop the
    /// value of every file written before it, so this still keeps what the document wrote.
    pub media_type: Option<String>,
    /// Table 45's `/Size`: "the size of the uncompressed embedded file, in bytes".
    ///
    /// The document's claim rather than a measurement — nothing here inflates the stream to
    /// check it, and a caller that decodes the bytes learns the truth.
    pub size: Option<i64>,
    /// Table 45's `/CreationDate` and `/ModDate`, as the §7.9.4 date strings the file wrote.
    ///
    /// The file's own bytes, with [`Attachment::created_date`] and [`Attachment::modified_date`]
    /// beside them for the parse — see [`pdf_signature::signature::Signature::signed_at`] for why both.
    pub created: Option<String>,
    /// The modification date, likewise.
    pub modified: Option<String>,
    /// Table 45's `/CheckSum`: "a 16-byte string that is the checksum of the bytes of the
    /// uncompressed embedded file", by MD5.
    ///
    /// Carried rather than checked *here*, because checking means inflating: the clause's
    /// subject is "the bytes of the uncompressed embedded file", so the question cannot be asked
    /// until somebody has decoded the stream. [`Self::checksum_matches`] is what asks it, and
    /// the one caller that has the bytes anyway is extraction.
    ///
    /// The clause is explicit about what an answer is worth: "\[t]his is strictly a checksum, and
    /// is not used for security purposes."
    pub checksum: Option<Vec<u8>>,
    /// Table 43's `/AFRelationship`, **default `Unspecified`**, which is §14.13's whole point.
    pub relationship: Relationship,
    /// Table 43's `/Thumb`: "\[a] stream object defining the thumbnail image for the file
    /// specification", **undecoded**.
    ///
    /// The stream rather than the picture, and `CLAUDE.md` principle 2 is why: listing a
    /// document's attachments is a cheap walk of a name tree, and inflating a miniature for every
    /// file in it would put an image decode on a path that only wanted names.
    /// [`crate::thumbnail::of_file_spec`] is what a caller that has decided to show one calls,
    /// and this field is how it knows there is one to show.
    ///
    /// 11 file specifications state one across the corpora on this disk, five of them in one
    /// Acrobat portfolio — which is the construction the entry is for.
    pub thumbnail: Option<Arc<Stream>>,
    /// Table 43's `/EP`, §7.6.7's encrypted payload dictionary, where this attachment is one.
    ///
    /// `Some` means the file says this attachment is a whole PDF encrypted with a security
    /// handler the standard does not define, and names the filter that would open it. Nothing
    /// here opens it; naming it is the answer §7.6.7 expects from a processor that has no such
    /// handler — see [`crate::file_spec::EncryptedPayload`].
    pub payload: Option<crate::file_spec::EncryptedPayload>,
    /// The stream the bytes are in, for a caller that has decided to extract them.
    pub stream: Arc<Stream>,
    /// Table 43's `/RF` as the specification states it, unread; [`Self::related_files`] reads it.
    ///
    /// Unread because a listing is made while a document opens and shows none of it, and nothing
    /// bounds how many specifications share one array: read here, a small file's listing would
    /// hold the product of the two counts (ADR 9697).
    pub related: Option<Object>,
}

impl Attachment {
    /// §7.11.4.2's related files array: the files of a set this file is one of, each named and
    /// with its own embedded file stream. Empty where `/RF` states none.
    ///
    /// The clause makes them one file with this one — a DCS 1.0 image is "the set of five files"
    /// — so a caller that extracts this file extracts them beside it. The array may be the whole
    /// set: the clause's EXAMPLE lists the file the specification itself names as its first pair,
    /// so a caller passes over the pair under this file's name. Many pairs may name one stream, so
    /// a caller that decodes them bounds their total.
    #[must_use]
    pub fn related_files(&self, document: &Document) -> Vec<(String, Arc<Stream>)> {
        self.related
            .as_ref()
            .map_or_else(Vec::new, |stated| related_in(document, stated))
    }

    /// Whether the decoded bytes are the ones Table 45's `/CheckSum` describes.
    ///
    /// ISO 32000-2 §7.11.4.1, Table 45:
    ///
    /// > A 16-byte string that is the checksum of the bytes of the uncompressed embedded file.
    /// > The checksum shall be calculated by applying the standard MD5 message-digest algorithm
    /// > (defined in Internet RFC 1321 ) to the bytes of the embedded file stream.
    ///
    /// `None` where the file states none, which is not a failure and is most of them: this is an
    /// *optional* entry, and a document that omits it has said nothing to disagree with.
    ///
    /// **A mismatch is worth reporting and is not worth refusing on.** The clause says in the
    /// same paragraph that it "is strictly a checksum, and is not used for security purposes",
    /// so a file whose digest differs is a file whose producer made a mistake, and handing over
    /// the bytes with a sentence beside them says more than withholding them.
    ///
    /// A `/CheckSum` that is not sixteen bytes is not what the clause describes, and answers
    /// `Some(false)` rather than `None`: the file stated a checksum and stated it wrongly, which
    /// is a different thing from stating none.
    #[must_use]
    pub fn checksum_matches(&self, bytes: &[u8]) -> Option<bool> {
        checksum_matches(self.checksum.as_deref(), bytes)
    }

    /// `/CreationDate` parsed as §7.9.4's date, where the producer wrote a conforming one.
    #[must_use]
    pub fn created_date(&self) -> Option<pdf_syntax::Date> {
        pdf_syntax::Date::parse(self.created.as_deref()?)
    }

    /// `/ModDate` parsed as §7.9.4's date, likewise.
    #[must_use]
    pub fn modified_date(&self) -> Option<pdf_syntax::Date> {
        pdf_syntax::Date::parse(self.modified.as_deref()?)
    }
}

/// Table 45's `/CheckSum` against bytes somebody has decoded, without an [`Attachment`] beside it.
///
/// ISO 32000-2 §7.11.4.1, Table 45:
///
/// > A 16-byte string that is the checksum of the bytes of the uncompressed embedded file. The
/// > checksum shall be calculated by applying the standard MD5 message-digest algorithm (defined
/// > in Internet RFC 1321 ) to the bytes of the embedded file stream.
///
/// [`Attachment::checksum_matches`] is this with the checksum taken from the file specification,
/// and it is the ordinary caller. **This spelling exists because a host may hold the two halves
/// apart**: `viewer_confined::Attachment` lists an embedded file without its stream, and the bytes
/// arrive later in `viewer_core::Event::Extracted` — so the question is asked with a checksum from
/// one message and a payload from another, and a rule with no way to ask it is `doc/todo/01`'s
/// fifth sweep in miniature.
///
/// `None` where the file states no checksum, which is not a failure and is most of them.
/// `Some(false)` for one that is not sixteen bytes: the file stated a checksum and stated it
/// wrongly, which is a different thing from stating none.
#[must_use]
pub fn checksum_matches(stated: Option<&[u8]>, bytes: &[u8]) -> Option<bool> {
    let stated = stated?;
    let digest = <md5::Md5 as md5::Digest>::digest(bytes);
    Some(stated == digest.as_slice())
}

/// ISO 32000-2 §12.3.5, Table 155's `CompressedSize` of an embedded file stream: "the length of
/// the embedded file stream, as identified by the Length entry in the embedded file stream
/// dictionary".
///
/// The direct `/Length` where the stream dictionary states one; otherwise — an indirect
/// `/Length`, already resolved when the stream was read — the length of the bytes the stream
/// holds, which is what that `/Length` delimited.
///
/// Here rather than in the panel that shows it, because two processes ask: a window that holds the
/// stream, and a confined worker that answers for a window that never sees it (ADR 5301).
#[must_use]
pub fn compressed_size(stream: &Stream) -> i64 {
    match stream.dict.get("Length") {
        Some(Object::Integer(length)) => *length,
        // not a repair: §7.3.8.2, an indirect `/Length` was resolved when the stream was read and
        // these are the bytes it delimited; a length past `i64::MAX` is one no memory holds.
        _ => i64::try_from(stream.data.len()).unwrap_or(i64::MAX),
    }
}

/// Table 43's `/AFRelationship`: what an associated file is *to* the object that names it.
///
/// The clause is careful about what this is for, and it is not processing: "\[t]he value of
/// `AFRelationship` does not explicitly provide any processing instructions for a PDF processor.
/// It is provided for information and semantic purposes for those processors that are able to
/// use such additional information."
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Relationship {
    /// `Source`: "the original source material for the associated content".
    Source,
    /// `Data`: "information used to derive a visual presentation — such as for a table or a
    /// graph".
    Data,
    /// `Alternative`: "an alternative representation of content, for example audio".
    Alternative,
    /// `Supplement`: "a supplemental representation of the original source or data that may be
    /// more easily consumable (e.g., A `MathML` version of an equation)". The corpus's commonest.
    Supplement,
    /// `EncryptedPayload`: an encrypted payload document, which §7.6.7's unencrypted wrapper
    /// names and which this reader has no cryptographic filter for.
    EncryptedPayload,
    /// `FormData`: "the data associated with the `AcroForm` … of this PDF".
    FormData,
    /// `Schema`: "a schema definition for the associated object".
    Schema,
    /// `Unspecified`, the default, "used when the relationship is not known or cannot be
    /// described using one of the other values".
    #[default]
    Unspecified,
    /// A second-class name a producer registered for a relationship the table does not define,
    /// which is what Annex E asks it to do rather than reusing `Unspecified`.
    Other(String),
}

impl Relationship {
    /// Table 43's own name for this relationship, which is what a person is shown.
    ///
    /// A registered second-class name is given back as the producer spelled it, for the reason
    /// [`Self::Other`] exists: the table's NOTE 2 says `Unspecified` "is to be used only when no
    /// other value correctly reflects the relationship", so flattening a registered name into it
    /// would throw away a fact the file states.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Source => "Source",
            Self::Data => "Data",
            Self::Alternative => "Alternative",
            Self::Supplement => "Supplement",
            Self::EncryptedPayload => "EncryptedPayload",
            Self::FormData => "FormData",
            Self::Schema => "Schema",
            Self::Unspecified => "Unspecified",
            Self::Other(name) => name.as_str(),
        }
    }

    /// Reads Table 43's name, defaulting as the table states.
    fn read(document: &Document, specification: &Dictionary) -> Self {
        let stated = document.get_key(specification, "AFRelationship");
        let Some(name) = stated.as_name() else {
            return Self::Unspecified;
        };
        match name.as_bytes() {
            b"Source" => Self::Source,
            b"Data" => Self::Data,
            b"Alternative" => Self::Alternative,
            b"Supplement" => Self::Supplement,
            b"EncryptedPayload" => Self::EncryptedPayload,
            b"FormData" => Self::FormData,
            b"Schema" => Self::Schema,
            b"Unspecified" => Self::Unspecified,
            other => Self::Other(String::from_utf8_lossy(other).into_owned()),
        }
    }
}

/// One §14.13 associated file whose specification names a file *outside* the document.
///
/// The half of §14.13.2 an attachment list cannot hold: there is no stream, so there are no bytes,
/// no `/Params` and no media type — what a producer stated is a name and a relationship, and both
/// are worth saying to a person deciding whether they are looking at the whole thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalAssociatedFile {
    /// The file's own name, as §7.11.2's file specification spells it.
    ///
    /// Empty where the specification states no name at all, which is a specification that names
    /// nothing and is kept rather than dropped, because its relationship is still a fact about
    /// the document.
    pub name: String,
    /// Table 43's `/AFRelationship`, the relationship the producer asserted.
    pub relationship: Relationship,
}

/// §14.13's `/AF` array on any object that may carry one.
///
/// One function for all seven places the clause lists, because it states the same sentence about
/// each of them and the entry has the same shape in every one: an array of file specification
/// dictionaries. The name each attachment gets is its own `/UF` or `/F`, since an `/AF` array —
/// unlike §7.7.4's tree — files nothing under a key.
///
/// Empty where the object states no `/AF`. A specification with no `/EF` is not an attachment and
/// is not returned here — it is the *other* of §14.13.2's two forms, and [`external_associated`]
/// is what reads it.
///
/// **That skip used to be justified as "§7.11.1's refusal, which this program has no filesystem to
/// lift", and it was two claims in one coat.** §7.11's own row states the distinction the sentence
/// elided: following a file this program has no filesystem for is refused by architecture, while
/// *naming* one needs no filesystem at all — and the clause states both forms in its first
/// sentence, "\[t]he file specification for an associated file represents either a file external to
/// the PDF file or an embedded file stream … within the PDF file". So an external associated file
/// is read and named rather than dropped in silence, and only its bytes are refused. ADR 0918.
#[must_use]
pub fn associated(document: &Document, dict: &Dictionary) -> Vec<Attachment> {
    associated_under(document, dict, "AF")
}

/// §14.13's associated files whose specification carries no `/EF` — the external form.
///
/// §14.13.2 gives an associated file two forms and prefers one of them: "\[b]oth types are allowed
/// for associated files but the embedded form is recommended". The recommended one is
/// [`associated`]; this is the other, and what it can answer is what an external specification
/// actually carries — the file's own name and the relationship the producer asserted. The bytes
/// are not here and are not reachable: `CLAUDE.md` principle 3 gives the renderer no filesystem
/// and no network, which is §7.11.1's refusal and is about *opening* the file.
///
/// Empty for the overwhelmingly common case, which is measured rather than assumed:
/// `cargo run --release -p pdf-model --example associated_file_census -- --pdfjs` counts the
/// forms over a corpus, and the numbers each population gives are in §14.13.2's ledger row.
#[must_use]
pub fn external_associated(document: &Document, dict: &Dictionary) -> Vec<ExternalAssociatedFile> {
    external_associated_under(document, dict, "AF")
}

/// §14.13.5's `/AF` on a *marked-content section*, whose property list names the array differently.
///
/// **The one `/AF` site whose key is not `AF`, and it took an erratum to say so.** §14.13.5's 2020
/// sentence never named the property list's key at all — it said only that the property list
/// "shall specify an array of file specification dictionaries", words Errata Collection 3 has
/// since struck, and §14.13.10's EXAMPLE 3 writes
/// `/AF /NamedAF BDC` without showing what `/NamedAF` resolves to, so under that printing `AF`
/// is only an inference from the tag operand.
///
/// Errata Collection 3 states the key: Issue #374, `/State` `Review` `Completed`, whose caret puts
/// "a dictionary with an MCAF entry defining" in front of that sentence and makes the following
/// one read "\[t]he named resource in the Property List … shall specify this dictionary", against
/// "Table 409a - Property list entries for associated files". `doc/md/` carries the table, under
/// its `Issue #374` heading, though not the caret (ADR 0253): its one row is `MCAF`, an optional
/// PDF 2.0 array of file specification dictionaries, each with an `AFRelationship`, denoting the
/// marked-content sequence's associated files, and the erratum's EXAMPLE writes `/AF /MF1 BDC`
/// over a property list holding `/MCAF`. So the tag stays `AF` and the key is `MCAF`, verified
/// against this project's copy of the standard.
///
/// Both keys are read, `MCAF` first. Table 409a defines `MCAF` and forbids no other key, and the
/// 2020 printing named none, so a file whose property list carries the array as `AF` — the
/// inference the tag operand invites — is a file whose associated files are otherwise dropped
/// for no requirement a reader is under; reading `AF` after `MCAF` costs a conforming file
/// nothing, since a conforming file states `MCAF` and is answered by it.
#[must_use]
pub fn associated_in_property_list(document: &Document, dict: &Dictionary) -> Vec<Attachment> {
    let mcaf = associated_under(document, dict, "MCAF");
    if mcaf.is_empty() {
        associated_under(document, dict, "AF")
    } else {
        mcaf
    }
}

/// §14.13.5's named resource when it *is* the array, rather than a dictionary holding one.
///
/// > The named resource in the
///
/// Issues #14 and #374 (published on pdf-issues.pdfa.org) write the rest as *property list (see
/// 14.6.2, "Property lists") shall specify this dictionary to which the content is associated*,
/// the dictionary being the one with an `MCAF` entry defining the array of file specification
/// dictionaries. The array read here is the printed text's plainest sense, and it is the form
/// §14.13.10's EXAMPLE 2 writes: `/Properties <</NamedAF [12 0 R]>>` with `/AF /NamedAF BDC`
/// in the stream. The dictionary form is [`associated_in_property_list`]'s; a section whose
/// resource is this array is the same association written the way the clause's own example
/// writes it (ADR 1461).
#[must_use]
pub fn associated_in_array(document: &Document, items: &[Object]) -> Vec<Attachment> {
    let mut out = Vec::new();
    if items.len() > MAX_ATTACHMENTS {
        say_the_list_is_cut(document);
    }
    for item in items.iter().take(MAX_ATTACHMENTS) {
        let resolved = document.resolve(item);
        let Some(specification) = resolved.as_dict() else {
            continue;
        };
        let name = shown_name(document, specification);
        if let Some(attachment) = read(document, specification, name) {
            out.push(attachment);
        }
    }
    out
}

/// The array under one key, read as §14.13's file specifications.
fn associated_under(document: &Document, dict: &Dictionary, key: &str) -> Vec<Attachment> {
    let array = document.get_key(dict, key);
    array
        .as_array()
        .map_or_else(Vec::new, |items| associated_in_array(document, items))
}

/// The array under one key, read as the specifications that carry no embedded stream.
///
/// The mirror of [`associated_under`], and deliberately the same walk with the test inverted, so
/// that one array cannot be two populations: every item either becomes an [`Attachment`] there or
/// an [`ExternalAssociatedFile`] here, and an item that is not a dictionary at all is neither.
fn external_associated_under(
    document: &Document,
    dict: &Dictionary,
    key: &str,
) -> Vec<ExternalAssociatedFile> {
    let array = document.get_key(dict, key);
    let Some(items) = array.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items.iter().take(MAX_ATTACHMENTS) {
        let resolved = document.resolve(item);
        let Some(specification) = resolved.as_dict() else {
            continue;
        };
        if read(document, specification, String::new()).is_some() {
            continue;
        }
        out.push(ExternalAssociatedFile {
            name: shown_name(document, specification),
            relationship: Relationship::read(document, specification),
        });
    }
    out
}

/// Every attachment §7.7.4's `/EmbeddedFiles` tree names, in the tree's own order — and then the
/// associated files of §14.13's two carriers that stand for the document rather than for a mark on
/// a page: §14.13.3's catalog, for the embedded file a document associates with itself without
/// filing it under any name, and §14.13.8's `DPart` dictionaries.
///
/// The second population is deduplicated against the first by the embedded stream, because a
/// producer that states one payload both ways — an `/EmbeddedFiles` entry *and* a catalog `/AF`
/// array naming the same file specification, which is how PDF/A-3 writers do it — has filed one
/// file twice, not two files. **The `/AF` half is here because [`associated`] had no caller
/// outside its own tests**: the reading existed, §14.13.3's row called it implemented, and a
/// document whose only route to a payload was the catalog's `/AF` carried a file no panel could
/// list and no host could extract — the same shape as §12.5.6.15's `/FS` (ADR 0295), one clause
/// family over.
///
/// Empty for a document that states neither — which is not an error, and is most of the corpus.
#[must_use]
pub fn attachments(document: &Document) -> Vec<Attachment> {
    listed(document, &[])
}

/// [`attachments`] without the entries `gone` takes out of the tree, one for each key
/// ([`filing::split`]).
///
/// The second population is deduplicated against what is *left* of the first, so a file taken out of
/// the tree that the catalog's `/AF` still names stays in the list: it is still in the document.
#[must_use]
pub(crate) fn listed(document: &Document, gone: &[Vec<u8>]) -> Vec<Attachment> {
    let Ok(catalog) = document.catalog() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let names = document.get_key(&catalog, "Names");
    if let Some(names) = names.as_dict() {
        let embedded = document.get_key(names, "EmbeddedFiles");
        if let Some(embedded) = embedded.as_dict() {
            let pairs = pairs_of(document, embedded);
            for (bytes, value) in filing::split(pairs, gone).1 {
                if out.len() >= MAX_ATTACHMENTS {
                    say_the_list_is_cut(document);
                    break;
                }
                let resolved = document.resolve(&value);
                let Some(specification) = resolved.as_dict() else {
                    continue;
                };
                if let Some(attachment) =
                    read(document, specification, pdf_syntax::text_string(&bytes))
                {
                    out.push(attachment);
                }
            }
        }
    }

    // §14.13.3's catalog `/AF`, and then §14.13.8's on every node of §14.12.2's document part
    // hierarchy. The second walk is the same argument as the first, one clause further on: "[o]ne
    // or more files may be associated with any DPart", and a `DPart` is reachable only from
    // `/DPartRoot`, so until `document_part::hierarchy` existed a document whose only route to a
    // payload was a part's `/AF` carried a file no panel could list and no host could extract.
    // A document that states no `/DPartRoot` — which is every document in every corpus on this
    // disk — pays one absent lookup in the catalog for it.
    let parts =
        crate::document_part::hierarchy(document).map_or_default(|hierarchy| hierarchy.parts);
    let carriers = std::iter::once(catalog).chain(parts.into_iter().map(|part| part.dictionary));
    for carrier in carriers {
        for attachment in associated(document, &carrier) {
            // One payload filed both ways is one file. The streams share an `Arc` because the
            // document caches resolved objects by identity, which the test with both routes pins.
            if out
                .iter()
                .any(|seen| Arc::ptr_eq(&seen.stream, &attachment.stream))
            {
                continue;
            }
            if out.len() >= MAX_ATTACHMENTS {
                say_the_list_is_cut(document);
                break;
            }
            out.push(attachment);
        }
    }
    out
}

/// The entry §7.7.4's `/EmbeddedFiles` tree files under `key`, and no other file.
///
/// Table 205's `/N` is "\[t]he name of the file in the `EmbeddedFiles` name tree" and Table 153's
/// `/D` "identifies an entry in the `EmbeddedFiles` name tree", so both are looked up here, by the
/// tree's key, rather than in [`attachments`]: that list also holds §14.13's associated files
/// under the names their specifications show, and a file whose `/UF` happens to equal a key is
/// not the entry the key names (ADR 4033).
///
/// **`key` is the string as the file spells it**, compared as bytes: §7.9.6 orders a name tree's
/// keys "in lexical order" of their bytes, so a key and the tree's `/Limits` decide which branch
/// holds it, and the lookup descends to that one leaf rather than walking the tree. Nothing caps
/// it: `MAX_ATTACHMENTS` bounds a list a person scrolls, and a lookup lists nothing (review
/// 2471's M06, ADR 9204). Two keys whose bytes differ name two entries, however alike they read.
///
/// `None` where the tree has no such key, or where the entry it names carries no embedded file
/// stream.
#[must_use]
pub fn named(document: &Document, key: &[u8]) -> Option<Attachment> {
    // not a repair: a lookup answering "no such entry" where there is no catalog to hold a tree;
    // the catalog's own absence is said where the document is opened.
    let catalog = document.catalog().ok()?;
    let names = document.get_key(&catalog, "Names");
    let embedded = document.get_key(names.as_dict()?, "EmbeddedFiles");
    let value = tree::lookup(embedded.as_dict()?, &tree::TreeKey::Name(key), &|object| {
        document.resolve(object)
    })?;
    read(document, value.as_dict()?, pdf_syntax::text_string(key))
}

/// [`named`], for a caller that holds the key only as text: §12.3.5's collection reads its keys
/// and Table 153's `/D` as text strings, and they cross to a host as text.
///
/// The first entry in the tree's own order whose key reads as `key` is the one answered, so two
/// keys that read alike — one in `PDFDocEncoding`, one in UTF-16BE — resolve to the one sorted
/// first: a choice, since text holds no more than that. Every pair the tree holds is read, up to
/// `pdf_syntax::tree::MAX_TREE_PAIRS`, the bound on any walk of a tree, and not `MAX_ATTACHMENTS`,
/// which bounds a list (ADR 9204).
#[must_use]
pub fn named_text(document: &Document, key: &str) -> Option<Attachment> {
    // not a repair: a lookup answering "no such entry" where there is no catalog to hold a tree;
    // the catalog's own absence is said where the document is opened.
    let catalog = document.catalog().ok()?;
    let names = document.get_key(&catalog, "Names");
    let embedded = document.get_key(names.as_dict()?, "EmbeddedFiles");
    let (bytes, value) = pairs_of(document, embedded.as_dict()?)
        .into_iter()
        .find(|(bytes, _)| pdf_syntax::text_string(bytes) == key)?;
    let resolved = document.resolve(&value);
    read(
        document,
        resolved.as_dict()?,
        pdf_syntax::text_string(&bytes),
    )
}

/// The embedded file §12.5.6.15's file attachment annotation names, with its own description.
///
/// ISO 32000-2 §12.5.6.15:
///
/// > A file attachment annotation ( PDF 1.3 ) contains a reference to a file, which typically
/// > shall be embedded in the PDF file (see 7.11.4, "Embedded file streams").
///
/// Table 187 makes `/FS` **required**, and it is the second of the two homes §7.11.4.1 gives an
/// embedded file: "\[a]ny file specification dictionary in the document may have an EF entry",
/// beside the document-wide `/EmbeddedFiles` tree [`attachments`] walks. A document may use
/// either, and the corpus's own file attachment annotation uses the one the tree cannot reach —
/// as do the six in ISO 32000-2's own PDF, counted by
/// `crates/pdf-model/examples/file_attachment_census.rs`.
///
/// `None` where the annotation states no `/FS`, or where the specification it names carries no
/// `/EF`: that is §7.11.1's file outside the document, which this program has no filesystem to
/// open (principle 3).
///
/// # The description is the annotation's, and that is the clause's one `shall`
///
/// ISO 32000-2 §12.5.6.15 again, and it is the only requirement the clause puts on a processor:
///
/// > The Contents entry of the annotation dictionary may specify descriptive text relating to
/// > the attached file. Interactive PDF processors shall use this entry rather than the optional
/// > Desc entry ( PDF 1.6 ) in the file specification dictionary (see "Table 43 -Entries in a
/// > file specification dictionary") identified by the annotation's FS entry.
///
/// So [`Attachment::description`] is Table 166's `/Contents` where the annotation states one, the
/// empty string included.
/// Where it states none there is no "this entry" to use instead, and §7.11.4.1's `/Desc` keeps
/// its own clause's meaning — "a textual description of the embedded file, which can be
/// displayed in the user interface" — which is what [`read`] already put there.
///
/// The name is the specification's own — Table 43's `/UF` or `/F` — because an annotation files
/// its file under no key, where §7.7.4's tree does.
#[must_use]
pub fn of_annotation(document: &Document, annotation: &Dictionary) -> Option<Attachment> {
    let specification = document.get_key(annotation, "FS");
    let specification = specification.as_dict()?;
    let name = shown_name(document, specification);
    let mut attachment = read(document, specification, name)?;
    // Present is the condition, not non-empty: the empty string is a text string the annotation
    // states, and the clause's "rather than" leaves `/Desc` nothing to say beside it (ADR 2814).
    if let Object::String(bytes) = document.get_key(annotation, "Contents") {
        attachment.description = Some(pdf_syntax::text_string(&bytes));
    }
    Some(attachment)
}

/// §7.11.4.2's related files: the pairs of the set the specification names one file of, that
/// file's own pair among them where the array states it, as the clause's EXAMPLE does.
///
/// > In some circumstances, a PDF file can refer to a group of related files, such as the set of
/// > five files that make up a DCS 1.0 colour-separated image. The file specification explicitly
/// > names only one of the files; the rest shall be identified by some systematic variation of
/// > that file name (such as by altering the extension).
///
/// `/RF` is a *dictionary keyed like `/EF`* — `/F`, `/UF` and the platform keys — whose values
/// are arrays of `2 × n` elements pairing a name with an embedded file stream. So this returns
/// the pairs behind whichever key the caller's own attachment came from, and it uses `/UF`
/// before `/F` for the reason [`read`] does.
///
/// Empty for a specification with no `/RF`, which is every one in the corpus: measured, and it
/// is why this is written from §7.11.4.2's own EXAMPLE.
#[must_use]
pub fn related(document: &Document, specification: &Dictionary) -> Vec<(String, Arc<Stream>)> {
    specification
        .get("RF")
        .map_or_else(Vec::new, |stated| related_in(document, stated))
}

/// [`related`], from the specification's `/RF` as it states it.
fn related_in(document: &Document, stated: &Object) -> Vec<(String, Arc<Stream>)> {
    let related = document.resolve(stated);
    let Some(related) = related.as_dict() else {
        return Vec::new();
    };
    let array = ["UF", "F", "DOS", "Mac", "Unix"].iter().find_map(|key| {
        document
            .get_key(related, key)
            .as_array()
            .map(<[Object]>::to_vec)
    });
    let Some(array) = array else {
        return Vec::new();
    };
    let (pairs, _) = array.as_chunks::<2>();
    if pairs.len() > MAX_ATTACHMENTS {
        say_the_list_is_cut(document);
    }
    let mut left = MAX_RELATED_NAME_BYTES;
    pairs
        .iter()
        .take(MAX_ATTACHMENTS)
        .filter_map(|pair| {
            // "The first element of each pair shall be a string giving the name of one of the
            // related files; the second element shall be an embedded file stream holding the
            // file's contents." A pair whose halves are the wrong types is a file that has not
            // stated a related file, and is dropped rather than half-read.
            let Object::String(name) = document.resolve(pair.first()?) else {
                return None;
            };
            let stream = document.resolve(pair.get(1)?);
            let stream = stream.as_stream()?;
            let Some(rest) = left.checked_sub(name.len()) else {
                document.record_cut(crate::repair::cut(
                    &crate::repair::RELATED_NAME_BYTES,
                    pdf_syntax::Site::WholeFile,
                    MAX_RELATED_NAME_BYTES.saturating_add(name.len()),
                    MAX_RELATED_NAME_BYTES,
                ));
                return None;
            };
            left = rest;
            Some((pdf_syntax::text_string(&name), Arc::clone(stream)))
        })
        .collect()
}

/// The name a file specification shows: Table 43's `/UF`, or else its `/F`.
///
/// Table 43 makes `/F` "Required if the DOS, Mac, and Unix entries are all absent". A
/// specification in which none of the five holds a string names no file, is shown with the empty
/// name, and is logged; one that states the empty string has named its file so, and is not.
fn shown_name(document: &Document, specification: &Dictionary) -> String {
    crate::file_spec::FileSpec::from_dictionary(document, specification)
        .display_name()
        .unwrap_or_else(|| {
            let states_one = ["UF", "F", "DOS", "Mac", "Unix"]
                .into_iter()
                .any(|key| matches!(document.get_key(specification, key), Object::String(_)));
            if !states_one {
                document.record_repair(
                    &crate::repair::FILE_SPECIFICATION_ENTRY_UNUSABLE,
                    pdf_syntax::Site::WholeFile,
                );
            }
            String::new()
        })
}

/// Reads one §7.11.3 file specification that carries an embedded file.
///
/// `None` where it carries none: `/EF` is what makes a file specification an *attachment*, and
/// a specification without one names a file outside the document, which §7.11.1 puts beyond
/// this program by architecture.
///
/// Table 43's `/EF` is a dictionary keyed the same way as `/F` and `/UF` — the clause says its
/// entries "shall be the same as those in the file specification dictionary" — so `/UF` is
/// preferred there too, for the same reason.
#[must_use]
pub fn read(document: &Document, specification: &Dictionary, name: String) -> Option<Attachment> {
    let files = document.get_key(specification, "EF");
    let files = files.as_dict()?;
    let stream = ["UF", "F", "DOS", "Mac", "Unix"]
        .into_iter()
        .find_map(|key| document.get_key(files, key).as_stream().cloned())?;

    // Table 44 types `/Params` a dictionary; one of another type is read as absent, and logged.
    let parameters = document.get_key(&stream.dict, "Params");
    let parameters = parameters.as_dict().cloned().unwrap_or_else(|| {
        if !matches!(parameters, Object::Null) {
            document.record_repair(
                &crate::repair::FILE_SPECIFICATION_ENTRY_UNUSABLE,
                pdf_syntax::Site::WholeFile,
            );
        }
        Dictionary::new()
    });
    let text = |dict: &Dictionary, key: &str| match document.get_key(dict, key) {
        Object::String(bytes) => {
            let text = pdf_syntax::text_string(&bytes);
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    };

    Some(Attachment {
        name,
        relationship: Relationship::read(document, specification),
        thumbnail: document
            .get_key(specification, "Thumb")
            .as_stream()
            .cloned(),
        payload: crate::file_spec::EncryptedPayload::read(document, specification),
        file_name: crate::file_spec::FileSpec::from_dictionary(document, specification)
            .display_name(),
        description: text(specification, "Desc"),
        media_type: document
            .get_key(&stream.dict, "Subtype")
            .as_name()
            .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned()),
        size: document.integer_key(&parameters, "Size"),
        created: text(&parameters, "CreationDate"),
        modified: text(&parameters, "ModDate"),
        checksum: match document.get_key(&parameters, "CheckSum") {
            Object::String(bytes) => Some(bytes.to_vec()),
            _ => None,
        },
        related: specification.get("RF").cloned(),
        stream,
    })
}

#[cfg(test)]
mod tests {
    use super::{attachments, of_annotation, related};
    use pdf_syntax::Document;

    fn document(objects: &[&str]) -> Document {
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

    /// Review 2471's M06, ADR 9204: a key is looked up in the tree, not in the listing, so the
    /// 4097th entry of a valid tree is found although the listing stops at 4096.
    #[test]
    fn a_key_past_the_listing_s_cap_is_found() {
        use std::fmt::Write as _;
        let mut pairs = String::new();
        for at in 0..=4096 {
            let _ = write!(pairs, "(f{at:04}) 3 0 R ");
        }
        let names = format!("<< /Names [{pairs}] >>");
        let doc = document(&[
            "<< /Type /Catalog /Names << /EmbeddedFiles 2 0 R >> >>",
            &names,
            "<< /Type /Filespec /F (x.txt) /EF << /F 4 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 1 >>\nstream\nx\nendstream",
        ]);
        assert!(super::named(&doc, b"f4096").is_some());
        assert!(super::named(&doc, b"f4097").is_none());
    }

    /// Review 2471's M06, ADR 9204: §7.9.6's keys are bytes, so `(a.pdf)` and the same name in
    /// UTF-16BE are two entries, and each spelling names its own file.
    #[test]
    fn two_keys_that_read_alike_name_their_own_files() {
        let doc = document(&[
            "<< /Type /Catalog /Names << /EmbeddedFiles 2 0 R >> >>",
            "<< /Names [(a.pdf) 3 0 R <FEFF0061002E007000640066> 4 0 R] >>",
            "<< /Type /Filespec /F (a.pdf) /Desc (first) /EF << /F 5 0 R >> >>",
            "<< /Type /Filespec /F (a.pdf) /Desc (second) /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 1 >>\nstream\nx\nendstream",
        ]);
        let utf16 = [0xFE, 0xFF, 0, b'a', 0, b'.', 0, b'p', 0, b'd', 0, b'f'];
        let described = |key: &[u8]| super::named(&doc, key).and_then(|file| file.description);
        assert_eq!(described(b"a.pdf").as_deref(), Some("first"));
        assert_eq!(described(&utf16).as_deref(), Some("second"));
    }

    /// §7.7.4's `/EmbeddedFiles` tree, with §7.11.4's stream and Table 45's parameters.
    ///
    /// The fixture is the shape §7.11.4.1 describes: a name tree mapping a string to a file
    /// specification "that refer[s] to embedded file streams through their EF entries". The tree
    /// key and the file name differ on purpose, because the clause makes them different things —
    /// before PDF 1.6 the key was how a document-level attachment was identified at all.
    ///
    /// `/UF` is written as §7.9.2.2's UTF-16BE with its byte order marker, which is what a
    /// producer writes and what makes it "a Unicode text string"; the same characters written
    /// as literal UTF-8 bytes would be read as `PDFDocEncoding` and come back mojibake, which
    /// is the clause working rather than the reader failing.
    #[test]
    fn an_embedded_file_is_read_with_its_parameters() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /Names [(the first one) 5 0 R] >>",
            "<< /Type /Filespec /F (data.csv) /UF <FEFF0064006F006E006E00E900650073002E006300730076> /Desc (last quarter) \
             /EF << /F 6 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fcsv /Length 5 \
             /Params << /Size 5 /ModDate (D:20260731120000Z) \
             /CheckSum <0123456789abcdef0123456789abcdef> >> >>\nstream\na,b,c\nendstream",
        ]);
        let attachments = attachments(&doc);
        let [attachment] = attachments.as_slice() else {
            panic!("one attachment, got {attachments:?}");
        };
        assert_eq!(attachment.name, "the first one", "the tree's key");
        assert_eq!(
            attachment.file_name.as_deref(),
            Some("données.csv"),
            "/UF wins over /F, which Table 43 makes the platform-encoded one"
        );
        assert_eq!(attachment.description.as_deref(), Some("last quarter"));
        assert_eq!(
            attachment.media_type.as_deref(),
            Some("text/csv"),
            "the name's #2F is the solidus §7.3.5 says it is"
        );
        assert_eq!(attachment.size, Some(5));
        assert_eq!(attachment.modified.as_deref(), Some("D:20260731120000Z"));
        assert_eq!(attachment.checksum.as_ref().map(Vec::len), Some(16));
        assert_eq!(
            doc.decoded_stream_data(&attachment.stream)
                .as_deref()
                .map(<[u8]>::to_vec),
            Some(b"a,b,c".to_vec()),
            "the bytes are reachable and were not decoded until now"
        );
    }

    /// Table 45's `/CheckSum` is checked against the bytes, and a file with none says nothing.
    ///
    /// The digest is the clause's: "the standard MD5 message-digest algorithm (described in
    /// Internet RFC 1321) … applied to the bytes of the embedded file stream". `a,b,c` hashes to
    /// `a44c56c8177e32d3613988f4dba7962e`, taken from `md5sum` rather than from this code, which
    /// is what makes it a check on the reader and not on itself.
    #[test]
    fn a_stated_checksum_is_answered_against_the_bytes() {
        let with = |checksum: &str| {
            document(&[
                "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /Unused true >>",
                "<< /Names [(one) 5 0 R] >>",
                "<< /Type /Filespec /F (data.csv) /EF << /F 6 0 R >> >>",
                &format!(
                    "<< /Type /EmbeddedFile /Length 5 /Params << {checksum} >> >>\n\
                     stream\na,b,c\nendstream"
                ),
            ])
        };
        let only = |doc: &Document| {
            let files = attachments(doc);
            let [file] = files.as_slice() else {
                panic!("one attachment, got {files:?}");
            };
            file.clone()
        };

        let right = with("/CheckSum <a44c56c8177e32d3613988f4dba7962e>");
        assert_eq!(only(&right).checksum_matches(b"a,b,c"), Some(true));
        let wrong = with("/CheckSum <0123456789abcdef0123456789abcdef>");
        assert_eq!(only(&wrong).checksum_matches(b"a,b,c"), Some(false));
        // An optional entry the file omits is not a disagreement.
        let silent = with("/Size 5");
        assert_eq!(only(&silent).checksum_matches(b"a,b,c"), None);
        // Stated, and not what the clause describes: sixteen bytes is part of the definition.
        let short = with("/CheckSum <0123>");
        assert_eq!(
            only(&short).checksum_matches(b"a,b,c"),
            Some(false),
            "a checksum that is not 16 bytes is a wrong statement, not an absent one"
        );
    }

    /// A file specification with no `/EF` names a file outside the document and is not listed.
    ///
    /// §7.11.1: the file "is considered external to the PDF file in either case", and without an
    /// `/EF` there is nothing inside the document to list — opening the named file is what this
    /// program has no filesystem for.
    #[test]
    fn a_specification_without_an_embedded_stream_is_not_an_attachment() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /Names [(external) 5 0 R] >>",
            "<< /Type /Filespec /F (/etc/passwd) >>",
        ]);
        assert!(attachments(&doc).is_empty());
    }

    /// §14.13.3: a file the catalog's `/AF` associates with the document, filed under no name.
    ///
    /// Table 29 gives the catalog an `/AF` and §7.7.4's name tree is a different entry, so a
    /// document may state the association without the filing — and until this test's function
    /// listed them, such a file was one no host could see: `associated` had no caller outside
    /// this module's tests, while §14.13.3's ledger row read `implemented`.
    #[test]
    fn a_file_associated_with_the_catalog_is_listed_without_a_name_tree() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [3 0 R] >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /Filespec /F (invoice.xml) /AFRelationship /Source /EF << /F 4 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\nxml\nendstream",
        ]);
        let listed = attachments(&doc);
        let [attachment] = listed.as_slice() else {
            panic!("one attachment, got {listed:?}");
        };
        assert_eq!(attachment.name, "invoice.xml", "named by its own /F");
        assert_eq!(attachment.relationship, super::Relationship::Source);
    }

    /// One payload filed both ways — an `/EmbeddedFiles` entry and a catalog `/AF` naming the
    /// same file specification, which is PDF/A-3's shape — is one file, under the tree's name.
    ///
    /// Which name the listing shows where the tree's key and the specification's own `/F`
    /// disagree is this program's choice: §7.11.4.1 maps the key to the specification and names
    /// no winner. The key is the name the document filed the file under.
    #[test]
    fn a_file_filed_in_the_tree_and_associated_with_the_catalog_is_one_attachment() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 3 0 R >> /AF [4 0 R] >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Names [(source data) 4 0 R] >>",
            "<< /Type /Filespec /F (invoice.xml) /AFRelationship /Source /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\nxml\nendstream",
        ]);
        let listed = attachments(&doc);
        let [attachment] = listed.as_slice() else {
            panic!("one attachment, got {listed:?}");
        };
        assert_eq!(attachment.name, "source data", "the tree's key wins");
    }

    /// §14.13's `/AF`, read from the two places the corpus puts it and the one it does not.
    ///
    /// The clause lists seven objects that may carry the array and says the same sentence about
    /// each; the corpus states 6 on catalogs and 30 on structure elements, and the fixture is
    /// §14.13.10's own EXAMPLE 1 shape — a catalog `/AF` naming a file specification with an
    /// `/AFRelationship` and an `/EF`. The second half is what a structure element carries, which
    /// is the same function against a different dictionary.
    ///
    /// The third is §14.12.4.1 Table 409's `/AF` on a `DPart` dictionary, which §14.13.8 is the
    /// row for and which no corpus document states. It is here because the ledger row's claim is
    /// that the array "reads like any other" there, and a claim about a dictionary type no
    /// document in reach carries is held by a fixture or by nothing.
    #[test]
    fn an_associated_file_carries_its_relationship() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] /StructTreeRoot 6 0 R >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /Type /Filespec /F (My Presentation.ppt) /AFRelationship /Source \
             /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /application#2Fvnd.ms-powerpoint /Length 3 >>\nstream\nabc\nendstream",
            "<< /Type /StructTreeRoot /K 7 0 R >>",
            "<< /Type /StructElem /S /Formula /AF [8 0 R] >>",
            "<< /Type /Filespec /F (mathml-1.xml) /AFRelationship /Supplement \
             /EF << /F 9 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /application#2Fmathml+xml /Length 3 >>\nstream\nxyz\nendstream",
            "<< /Type /DPart /AF [11 0 R] >>",
            "<< /Type /Filespec /F (job-ticket.jdf) /AFRelationship /Data \
             /EF << /F 12 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\njdf\nendstream",
        ]);
        let catalog = doc.catalog().expect("a catalog");
        let files = super::associated(&doc, &catalog);
        let [presentation] = files.as_slice() else {
            panic!("one associated file, got {files:?}");
        };
        assert_eq!(presentation.relationship, super::Relationship::Source);
        assert_eq!(presentation.name, "My Presentation.ppt");
        assert_eq!(
            presentation.media_type.as_deref(),
            Some("application/vnd.ms-powerpoint")
        );

        let element = doc.get(pdf_syntax::ObjectId {
            number: 7,
            generation: 0,
        });
        let element = element.as_dict().expect("the structure element");
        let supplements = super::associated(&doc, element);
        assert_eq!(
            supplements.first().map(|file| file.relationship.clone()),
            Some(super::Relationship::Supplement),
            "the commonest relationship in the corpus, and what a MathML equation is"
        );

        // §14.13.8: the same array on a `DPart` dictionary. This fixture names no `/DPartRoot`, so
        // what is asserted here is what `associated` answers for a part handed to it; that the
        // parts of a hierarchy are *found* is the test below.
        let part = doc.get(pdf_syntax::ObjectId {
            number: 10,
            generation: 0,
        });
        let part = part.as_dict().expect("the DPart dictionary");
        let ticket = super::associated(&doc, part);
        let [ticket] = ticket.as_slice() else {
            panic!("one associated file on the DPart, got {ticket:?}");
        };
        assert_eq!(ticket.relationship, super::Relationship::Data);
        assert_eq!(ticket.name, "job-ticket.jdf");
    }

    /// §8.9.5.1 Table 87's `/AF` on an image `XObject` reads back through the same general reader,
    /// and an image is owed no *consumer* of the array beyond that.
    ///
    /// §14.13.7 puts the array on a form or image `XObject`'s stream dictionary with the shape it
    /// has everywhere else — the "stream dictionary shall contain an AF entry whose value is an
    /// array of file specification dictionaries" — and that `shall` is the producer's.
    /// [`associated`] reads §14.13's array off *any* dictionary, so an image's stream dictionary
    /// needs no reader of its own; and §6.3.2.2's rendering obligations do not include an image's
    /// associated files, so it needs no consumer either — they are interchange (§14.13.1), exactly
    /// as §14.6.2's object-level metadata is a reader (`Xmp::read` over any dictionary) with no
    /// image caller. No corpus document states one: `required_entry_census` counts 0 of the 2 997
    /// image dictionaries over 963 pdf.js documents, and 0 over the PDF 2.0, format, `PDFBox` and
    /// differences corpora, so this witness is built (trap 8).
    #[test]
    fn an_images_associated_file_reads_back_through_the_general_reader() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /DeviceGray /AF [4 0 R] /Length 1 >>\nstream\nx\nendstream",
            "<< /Type /Filespec /F (chart-source.csv) /AFRelationship /Source \
             /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fcsv /Length 3 >>\nstream\ncsv\nendstream",
        ]);
        let object = doc.get(pdf_syntax::ObjectId {
            number: 3,
            generation: 0,
        });
        let image = object.as_stream().expect("the image XObject");
        let files = super::associated(&doc, &image.dict);
        let [source] = files.as_slice() else {
            panic!("one associated file on the image, got {files:?}");
        };
        assert_eq!(source.name, "chart-source.csv");
        assert_eq!(source.relationship, super::Relationship::Source);
    }

    /// §14.13.4: a file associated with a *page*, read from the page dictionary the clause names.
    ///
    /// > One or more files may be associated with any PDF page by including a file specification
    /// > dictionary (7.11.3, "File specification dictionaries") for each file as one of the
    /// > members of the array value of the AF key in the appropriate page dictionary (7.7.3.3,
    /// > "Page objects"). The relationship that the associated files have to the page is supplied
    /// > by the AFRelationship key in each file specification dictionary.
    ///
    /// The document's own `/AF` is on the catalog and a *different* file, so this cannot pass by
    /// reading the wrong carrier: `attachments` returns the catalog's and this returns the page's.
    /// No corpus document states a page `/AF`, so the fixture is written here (trap 8), and the
    /// consumer that puts it in front of a person is `viewer-core`'s `attachments_in_view`
    /// (ADR 1186).
    #[test]
    fn a_file_associated_with_a_page_is_read_from_the_page_dictionary() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [6 0 R] >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /AF [4 0 R] >>",
            "<< /Type /Filespec /F (figure.csv) /AFRelationship /Data /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fcsv /Length 3 >>\nstream\ncsv\nendstream",
            "<< /Type /Filespec /F (manuscript.odt) /AFRelationship /Source /EF << /F 7 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\nodt\nendstream",
        ]);
        let page = crate::Pages::new(&doc).get(0).expect("the one page");
        let files = super::associated(&doc, &page.dict);
        let [figure] = files.as_slice() else {
            panic!("one associated file on the page, got {files:?}");
        };
        assert_eq!(figure.name, "figure.csv");
        assert_eq!(figure.relationship, super::Relationship::Data);
        assert_eq!(
            attachments(&doc)
                .into_iter()
                .map(|file| file.name)
                .collect::<Vec<_>>(),
            ["manuscript.odt"],
            "§14.13.3's catalog array is the document's, and is not the page's"
        );
    }

    /// §14.13.8: a file associated with a `DPart` reaches the list a panel shows.
    ///
    /// > One or more files may be associated with any DPart (see 14.12, "Document parts"). To
    /// > associate files with a DPart, the appropriate DPart dictionary shall contain an AF entry
    /// > whose value is an array of file specification dictionaries.
    ///
    /// The fixture's only route to the embedded file is that array on a leaf of the hierarchy:
    /// there is no `/EmbeddedFiles` tree and no catalog `/AF`, so a reader that did not walk
    /// §14.12.2's tree from `/DPartRoot` would list nothing and a person would never learn the
    /// file was there. Deliberately a hand-built document — no file in any corpus on this disk
    /// states a `/DPartRoot` at all (trap 4, said out loud rather than left as a gap).
    #[test]
    fn a_file_associated_with_a_document_part_is_listed() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /DPartRoot 3 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [7 0 R] >>",
            "<< /Type /DPartRoot /DPartRootNode 4 0 R >>",
            "<< /Type /DPart /DParts [[5 0 R]] >>",
            "<< /Type /DPart /Parent 4 0 R /Start 7 0 R /AF [6 0 R] >>",
            "<< /Type /Filespec /F (job-ticket.jdf) /AFRelationship /Data /EF << /F 8 0 R >> >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            "<< /Type /EmbeddedFile /Length 3 >>\nstream\njdf\nendstream",
        ]);
        let listed = attachments(&doc);
        let [ticket] = listed.as_slice() else {
            panic!("one attachment, reached through the document part hierarchy, got {listed:?}");
        };
        assert_eq!(ticket.name, "job-ticket.jdf");
        assert_eq!(ticket.relationship, super::Relationship::Data);
    }

    #[test]
    fn an_associated_file_outside_the_document_is_named_rather_than_dropped() {
        // §14.13.2 states two forms — "[t]he file specification for an associated file represents
        // either a file external to the PDF file or an embedded file stream … within the PDF file"
        // — and its NOTE 1 recommends one of them rather than requiring it. The external form was
        // read by nothing: `associated` skips a specification with no `/EF`, so the relationship a
        // producer asserted about a file this program cannot open was thrown away with the file.
        //
        // Both forms in one catalog, so the split is asserted rather than the count: the embedded
        // one is an attachment and the external one is not, and neither appears in the other list.
        //
        // **No document in either population states one** — `associated_file_census` counts 0
        // external specifications over the 974 and 0 over the 65 944 of `CC-MAIN-2021-31` — so
        // this witness is built (trap 8), and the clause is what says the form is legal.
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [3 0 R 5 0 R] >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Type /Filespec /F (../figures/chart.csv) /UF (../figures/chart.csv) \
             /AFRelationship /Data >>",
            "<< /Unused true >>",
            "<< /Type /Filespec /F (equation.xml) /AFRelationship /Supplement \
             /EF << /F 6 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /application#2Fmathml+xml /Length 3 >>\nstream\nxyz\nendstream",
        ]);
        let catalog = doc.catalog().expect("a catalog");

        let embedded = super::associated(&doc, &catalog);
        let [equation] = embedded.as_slice() else {
            panic!("one embedded associated file, got {embedded:?}");
        };
        assert_eq!(equation.name, "equation.xml");

        let outside = super::external_associated(&doc, &catalog);
        let [chart] = outside.as_slice() else {
            panic!("one external associated file, got {outside:?}");
        };
        assert_eq!(chart.name, "../figures/chart.csv");
        assert_eq!(chart.relationship, super::Relationship::Data);
        assert_eq!(
            chart.relationship.as_str(),
            "Data",
            "Table 43's own name, which is what a person is shown"
        );
    }

    /// An `/AFRelationship` outside Table 43's eight is kept, not flattened to `Unspecified`.
    ///
    /// The table's NOTE 2 is why: `Unspecified` "is to be used only when no other value correctly
    /// reflects the relationship", and "[s]econd-class names … should be used to represent other
    /// types of relationships" — so a producer that registered one has said something, and a
    /// reader that answered `Unspecified` would be throwing it away.
    #[test]
    fn a_second_class_relationship_keeps_its_name() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AF [4 0 R] >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /Type /Filespec /F (x.bin) /AFRelationship /ACME_Ledger /EF << /F 5 0 R >> >>",
            "<< /Type /EmbeddedFile /Length 1 >>\nstream\nx\nendstream",
        ]);
        let catalog = doc.catalog().expect("a catalog");
        assert_eq!(
            super::associated(&doc, &catalog)
                .first()
                .map(|file| file.relationship.clone()),
            Some(super::Relationship::Other("ACME_Ledger".to_owned()))
        );
    }

    /// §7.11.4.2's own EXAMPLE: a DCS 1.0 set of five files behind one specification.
    ///
    /// > 10 0 obj %File specification dictionary <</Type /Filespec /F (Sunset.eps) /UF
    /// > (Sunset.eps) /EF <</F 21 0 R /UF 41 0 R >> /RF <</UF 30 0 R>> %Related files array
    ///
    /// The shape worth checking is that `/RF` is keyed like `/EF` and its value is a flat array
    /// of alternating names and streams — the clause's `[ string 1 stream 1 string 2 stream 2 …
    /// string n stream n ]` — rather than an array of pairs.
    #[test]
    fn a_related_files_array_pairs_names_with_streams() {
        let stream = |name: &str| {
            format!(
                "<< /Type /EmbeddedFile /Length {} >>\nstream\n{name}\nendstream",
                name.len()
            )
        };
        let doc = document(&[
            "<< /Type /Catalog /Names << /EmbeddedFiles << /Names [(Sunset) 3 0 R] >> >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            "<< /Type /Filespec /F (Sunset.eps) /UF (Sunset.eps) /EF << /UF 4 0 R >> \
             /RF << /UF [(Sunset.eps) 4 0 R (Sunset.C) 5 0 R (Sunset.M) 6 0 R \
             (Sunset.Y) 7 0 R (Sunset.K) 8 0 R] >> >>",
            &stream("eps"),
            &stream("cyan"),
            &stream("magenta"),
            &stream("yellow"),
            &stream("black"),
        ]);
        let files = attachments(&doc);
        let [file] = files.as_slice() else {
            panic!("one attachment, got {files:?}");
        };
        assert_eq!(file.file_name.as_deref(), Some("Sunset.eps"));

        let specification = doc
            .get(pdf_syntax::ObjectId {
                number: 3,
                generation: 0,
            })
            .as_dict()
            .cloned()
            .expect("a file specification");
        let set = related(&doc, &specification);
        assert_eq!(
            set.iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["Sunset.eps", "Sunset.C", "Sunset.M", "Sunset.Y", "Sunset.K"],
            "the whole DCS set, in the order the array pairs them"
        );
        assert_eq!(set.len(), 5);
        assert_eq!(
            file.related_files(&doc),
            set,
            "the listed file reads the same set"
        );
    }

    /// §7.11.4.2's array may name one long string for every pair, and each name read is a copy of it. The
    /// names of one set are bounded together: a set of long names is read as far as they fit, which is
    /// recorded, and one of ordinary names whole (ADR 10604).
    #[test]
    fn the_names_of_related_files_are_bounded_together() {
        let set = |name: &str, pairs: usize| {
            let doc = document(&[
                "<< /Type /Catalog >>",
                &format!("[{}]", "4 0 R 5 0 R ".repeat(pairs)),
                "<< /Type /Filespec /F (a) /RF << /F 2 0 R >> >>",
                &format!("({name})"),
                "<< /Type /EmbeddedFile /Length 1 >>\nstream\na\nendstream",
            ]);
            let specification = doc.get(pdf_syntax::ObjectId::new(3, 0));
            let read = related(&doc, specification.as_dict().expect("a specification"));
            let held: usize = read.iter().map(|(name, _)| name.len()).sum();
            let cuts: Vec<&str> = doc.cuts().iter().map(|cut| cut.bound.name).collect();
            (read.len(), held, cuts)
        };
        let long = "n".repeat(1 << 16);
        assert_eq!(
            set(&long, 4096),
            (16, 1 << 20, vec!["model/related-name-bytes"])
        );
        assert_eq!(
            set(&"n".repeat(2 << 20), 4096),
            (0, 0, vec!["model/related-name-bytes"])
        );
        assert_eq!(set(&"n".repeat(255), 4096), (4096, 4096 * 255, vec![]));
    }

    /// ADR 9697: listing reads no related file, and taking one out reads its set. Two
    /// specifications share one array whose second stream states no usable `/Length`, which the
    /// reader records when it reads that object and at no other time.
    #[test]
    fn a_listing_leaves_related_files_unread() {
        let specification = "<< /Type /Filespec /F (a) /EF << /F 5 0 R >> /RF << /F 6 0 R >> >>";
        let doc = document(&[
            "<< /Type /Catalog /Names << /EmbeddedFiles << /Names [(a) 3 0 R (b) 4 0 R] >> >> >>",
            "<< /Type /Pages /Kids [] /Count 0 >>",
            specification,
            specification,
            "<< /Type /EmbeddedFile /Length 1 >>\nstream\na\nendstream",
            "[(a) 5 0 R (a.K) 7 0 R]",
            "<< /Type /EmbeddedFile /Length 400 >>\nstream\nblack\nendstream",
        ]);
        let before = doc.repairs().len();
        let files = attachments(&doc);
        assert_eq!(files.len(), 2);
        assert_eq!(
            doc.repairs().len(),
            before,
            "the related stream is not read"
        );
        for file in &files {
            let set = file.related_files(&doc);
            assert_eq!(
                set.iter()
                    .map(|(name, _)| name.as_str())
                    .collect::<Vec<_>>(),
                ["a", "a.K"]
            );
        }
        assert!(
            doc.repairs().len() > before,
            "reading the related stream is what records its /Length"
        );
    }

    /// One page carrying one file attachment annotation, and nothing in the name dictionary.
    ///
    /// `contents` is written into the annotation where it is `Some`, which is the only
    /// difference between the two documents §12.5.6.15's `shall` is read with.
    fn attached(contents: Option<&str>) -> Document {
        let annotation = format!(
            "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 34] /FS 5 0 R \
             /Name /Paperclip{} >>",
            contents.map_or_else(String::new, |text| format!(" /Contents ({text})"))
        );
        document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            &annotation,
            "<< /Type /Filespec /UF (report.csv) /Desc (the specification's own words) \
             /EF << /F 6 0 R >> >>",
            "<< /Type /EmbeddedFile /Subtype /text#2Fcsv /Length 5 /Params << /Size 5 >> >>\n\
             stream\na,b,c\nendstream",
        ])
    }

    /// The annotation of the fixture above, which is object 4.
    fn annotation(doc: &Document) -> pdf_syntax::Dictionary {
        doc.get(pdf_syntax::ObjectId {
            number: 4,
            generation: 0,
        })
        .as_dict()
        .cloned()
        .expect("the annotation")
    }

    /// §12.5.6.15: the file an annotation names is read, though no name tree holds it.
    ///
    /// §7.11.4.1 gives an embedded file two homes and a document may use either. This fixture
    /// uses the one the `/EmbeddedFiles` tree does not reach, which is the corpus's own case:
    /// `annotation-fileattachment.pdf` states no name dictionary at all and attaches its file
    /// to a page (`crates/pdf-model/examples/file_attachment_census.rs`).
    #[test]
    fn a_file_an_annotation_names_is_read_though_the_name_tree_holds_none() {
        let doc = attached(Some("the sales figures"));
        assert!(
            attachments(&doc).is_empty(),
            "the document files nothing under /EmbeddedFiles"
        );
        let file = of_annotation(&doc, &annotation(&doc)).expect("the annotation's file");
        assert_eq!(
            file.name, "report.csv",
            "an annotation files its specification under no key, so the name is the file's own"
        );
        assert_eq!(file.media_type.as_deref(), Some("text/csv"));
        assert_eq!(
            doc.decoded_stream_data(&file.stream).as_deref(),
            Some(&b"a,b,c"[..]),
            "the bytes an extraction would hand over"
        );
    }

    /// §12.5.6.15's one `shall`, as a pair of documents differing only in `/Contents`.
    ///
    /// > The Contents entry of the annotation dictionary may specify descriptive text relating
    /// > to the attached file. Interactive PDF processors shall use this entry rather than the
    /// > optional Desc entry ( PDF 1.6 ) in the file specification dictionary … identified by
    /// > the annotation's FS entry.
    ///
    /// Both documents state the same `/Desc`, so the assertion is about which of two present
    /// texts is chosen rather than about a fallback firing. **No corpus document can rank this**:
    /// the one file attachment annotation in the 974 states a `/Contents` beside an *empty*
    /// `/Desc`, and so do all six in ISO 32000-2's own PDF, so a reader that preferred the wrong
    /// entry shows the same thing (trap 8).
    #[test]
    fn a_file_attachments_description_is_the_annotations_contents_and_not_the_specifications_desc()
    {
        let stated = attached(Some("the sales figures"));
        let with = of_annotation(&stated, &annotation(&stated)).expect("the annotation's file");
        assert_eq!(
            with.description.as_deref(),
            Some("the sales figures"),
            "Table 166's /Contents, which the clause puts ahead of Table 43's /Desc"
        );

        let silent = attached(None);
        let without = of_annotation(&silent, &annotation(&silent)).expect("the annotation's file");
        assert_eq!(
            without.description.as_deref(),
            Some("the specification's own words"),
            "with no /Contents there is no entry to use instead, so §7.11.4.1's /Desc keeps its \
             own clause's meaning"
        );
    }

    /// An annotation whose specification names a file *outside* the document attaches nothing.
    ///
    /// §7.11.1's external file is the refusal principle 3 makes architectural — this renderer
    /// has no filesystem — and `read` already draws that line at `/EF`. Asserted here because
    /// the caller is a click: a person who clicks a paperclip and gets a file that was never in
    /// the document would have been handed something invented.
    #[test]
    fn an_annotation_naming_an_external_file_attaches_nothing() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>",
            "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 34] /FS 5 0 R >>",
            "<< /Type /Filespec /F (elsewhere.csv) >>",
        ]);
        assert!(of_annotation(&doc, &annotation(&doc)).is_none());
    }
    /// An attachment carries Table 43's `/Thumb` and its `/EP`, listed beside its name.
    ///
    /// They are one fixture because they sit on one dictionary and answer the same question: what a
    /// person's attachment list can say about a file this program will not open. The thumbnail
    /// is kept **undecoded** — `attachments` walks a name tree and inflating an image per entry
    /// would put a decode on a path that wanted names — and the payload is read only far enough
    /// to name the filter that would decrypt it.
    ///
    /// The corpus witnesses the first half and not the second: 11 file specifications state a
    /// `/Thumb` and none states an `/EP`.
    #[test]
    fn an_attachments_thumbnail_and_encrypted_payload_are_listed_with_it() {
        let doc = document(&[
            "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 4 0 R >> \
             /Collection << /D (protected.pdf) /View /H >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /Names [(protected.pdf) 5 0 R] >>",
            "<< /Type /Filespec /F (protected.pdf) /UF (protected.pdf) /EF << /F 6 0 R >> \
             /AFRelationship /EncryptedPayload \
             /EP << /Type /EncryptedPayload /Subtype /AcmeCustomCrypto /Version /1.0 >> \
             /Thumb 7 0 R >>",
            "<< /Type /EmbeddedFile /Length 5 >>\nstream\na,b,c\nendstream",
            "<< /Subtype /Image /Width 2 /Height 1 /ColorSpace /DeviceRGB /BitsPerComponent 8 \
             /Filter /ASCIIHexDecode /Length 13 >>\nstream\nFF000000FF00>\nendstream",
        ]);
        let attachments = attachments(&doc);
        let [attachment] = attachments.as_slice() else {
            panic!("one attachment, got {attachments:?}");
        };
        assert_eq!(attachment.relationship.as_str(), "EncryptedPayload");
        let payload = attachment.payload.as_ref().expect("Table 43's /EP");
        assert_eq!(
            payload.filter.as_deref(),
            Some("AcmeCustomCrypto"),
            "the filter §7.6.7 says a processor determines it does not have"
        );
        let thumb = attachment.thumbnail.as_ref().expect("Table 43's /Thumb");
        assert!(
            doc.decoded_stream_data(thumb).is_some(),
            "the stream is carried, and decoding it is the caller's decision"
        );
        let specification = doc.resolve(&pdf_syntax::Object::Reference(pdf_syntax::ObjectId::new(
            5, 0,
        )));
        let specification = specification.as_dict().expect("the file specification");
        let decoded = crate::thumbnail::of_file_spec(&doc, specification)
            .expect("a /Thumb")
            .expect("it decodes");
        assert_eq!(decoded.image.width, 2);
    }
}
