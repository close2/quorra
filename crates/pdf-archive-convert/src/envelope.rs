//! A PDF/A-4f file of one page that says what arrived, with the file nobody could open inside.
//!
//! Six kinds of file give a conversion nothing to draw: one encrypted under a password nobody gave,
//! for a certificate nobody holds, or by a method this program does not know; one that is no PDF; one
//! so damaged that no list of its pages can be read; and one that holds no page
//! (`doc/questions/A2783`, ADR 10627). Every shipped profile refuses them. A
//! profile whose `[profile] unopenable-source` is `envelope` has this written instead, at the one
//! target whose files carry any file: ISO 19005-4 Annex A's level F (`doc/questions/A2750`,
//! ADR 10022).
//!
//! **It is no conversion, and nothing says it is one.** The document stays refused, by the sentence
//! it would have been refused with; the report names the envelope beside that and says that the
//! document needs a person; the exit status is that of a run that refused its document
//! ([`pdf_transform::Exit::Partial`]).
//!
//! **What the page says** is the bounded exception `doc/scope-ratifications.md` states: facts
//! computed from the bytes that arrived (the file's name, its size, its SHA-256) and one sentence of
//! a closed vocabulary for why it was not opened. No profile can put a word on it. It is laid out by
//! [`super::preserve`], as the statement of what a conversion removed is.
//!
//! **The file that arrived is untrusted, and here it is bytes.** They are measured, digested and
//! copied into §7.11.4's embedded file stream; nothing parses them again, and the page is laid out
//! over a one-page document this module holds as a constant. Its name is a caller's, cleaned as an
//! attachment's is before it names a file ([`pdf_transform::pattern::sanitise`]) and written in the
//! statement's escapes on the page.

use std::fmt::Write as _;

use pdf_archive::{Flavour, Target};
use pdf_model::attachment::filing;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::serialize::{Assembly, AssemblyError, Form, Options, serialize};
use pdf_syntax::{Date, Document, Limits};
use pdf_transform::json::Value;
use pdf_transform::pattern::sanitise;
use pdf_transform::{Budget, Declined, Policy, Refusal, Sinks, Source, Unopened};
use sha2::{Digest as _, Sha256};

use super::attach::{MEDIA_TYPE, RELATIONSHIP, SIGNED_ORIGINAL_MEDIA_TYPE, file_system_date};
use super::decision::Because;
use super::prepare::Spare;
use super::preserve::{self, Keep, Kept};
use super::statement::{escaped, hex};
use super::{ArchivePlan, Authorisations, Converted, SiteAnswers};

/// The largest file an envelope holds, in bytes, asked before one of them is read: the envelope is
/// built in memory, the file and the copy of it both.
pub const MOST_ENCLOSED_BYTES: usize = 1 << 28;

/// The longest name written, in units of UTF-16: NTFS and exFAT, which count a name so, admit 255 of
/// them, and a file system counting 255 bytes of UTF-8 admits no name with more. It is also what
/// keeps the page one page ([`NOT_ONE_PAGE`]).
const MOST_NAME_UNITS: usize = 255;

/// The longest ending taken for a file name's extension, in units of UTF-16 with its full stop. A
/// longer one is a full stop inside the name.
const MOST_EXTENSION_UNITS: usize = 16;

/// The document the page is laid out over: one page of ISO 216's A4, to the nearest point, which
/// [`preserve::compose`] measures and the envelope does not keep.
const BLANK: &[u8] = b"%PDF-2.0\n\
    1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
    2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
    3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << >> >>\nendobj\n\
    trailer\n<< /Root 1 0 R /Size 4 >>\n%%EOF\n";

/// [`BLANK`]'s catalog.
const CATALOG: ObjectId = ObjectId {
    number: 1,
    generation: 0,
};

/// [`BLANK`]'s page tree root.
const PAGES: ObjectId = ObjectId {
    number: 2,
    generation: 0,
};

/// What an envelope is asked for with: the one fact about the file that its bytes do not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// The name the file arrived under.
    pub file_name: String,
}

/// Why the file that arrived gives a conversion nothing to draw: the kinds `doc/questions/A2750` and
/// `doc/questions/A2783` admit, and no other.
///
/// Two refusals to open are none of them, because what stopped the program is not in the file: a bound
/// of this reader's (`pdf_transform::Unopened::OverBudget`), which a larger one may lift, and a
/// certificate and key the caller gave that cannot be used (`CertificateUnusable`), which the caller can
/// replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unconvertible {
    /// ISO 32000-2 §7.6.4.1: neither the empty password nor any supplied opens it.
    PasswordRequired,
    /// ISO 32000-2 §7.6.5.1: it is encrypted to recipients, and no certificate of one was supplied.
    CertificateRequired,
    /// ISO 32000-2 §7.6: its encryption dictionary names a handler or a method this program does not
    /// know, or states one so that it cannot be followed.
    EncryptionNotKnown,
    /// ISO 32000-2 §7.5.2: no header, so it is no PDF file.
    NotAPdf,
    /// ISO 32000-2 §7.5 and §7.7.3: no object of it, or no page tree in it, can be found, nor a page by
    /// looking through the file for one.
    PagesUnreadable,
    /// It opens and holds no page (`doc/questions/A775`).
    NoPage {
        /// How many pages the file states, where it states any: a file cut short, or one whose
        /// pages this reader cannot find.
        stated: Option<usize>,
    },
}

impl Unconvertible {
    /// The kind of `refusal`, where it is one an envelope is offered for.
    fn of(refusal: &Refusal) -> Option<Self> {
        match (refusal, refusal.unopened()) {
            (
                Refusal::HoldsNoPage {
                    list_read: false, ..
                },
                _,
            ) => Some(Self::PagesUnreadable),
            (Refusal::HoldsNoPage { stated, .. }, _) => Some(Self::NoPage { stated: *stated }),
            (_, Some((_, unopened))) => match unopened {
                Unopened::PasswordRequired => Some(Self::PasswordRequired),
                Unopened::CertificateRequired => Some(Self::CertificateRequired),
                Unopened::EncryptionNotImplemented => Some(Self::EncryptionNotKnown),
                Unopened::NotAPdf => Some(Self::NotAPdf),
                Unopened::NoCrossReference | Unopened::Malformed => Some(Self::PagesUnreadable),
                Unopened::OverBudget | Unopened::CertificateUnusable => None,
            },
            (_, None) => None,
        }
    }

    /// The report's word for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::PasswordRequired => "password-required",
            Self::CertificateRequired => "certificate-required",
            Self::EncryptionNotKnown => "encryption-not-known",
            Self::NotAPdf => "not-a-pdf",
            Self::PagesUnreadable => "pages-unreadable",
            Self::NoPage { .. } => "no-page",
        }
    }

    /// Why it was not opened, and what it waits for, as the page says it.
    const fn sentences(self) -> (&'static str, &'static str) {
        match self {
            Self::PasswordRequired => (
                "It is a PDF file encrypted under a password, and no password that opens it was \
                 given (ISO 32000-2, 7.6.4.1).",
                "The password, which a person has to ask for.",
            ),
            Self::CertificateRequired => (
                "It is a PDF file encrypted for the holders of certain certificates, and the \
                 certificate and key of none of them was given (ISO 32000-2, 7.6.5.1).",
                "The certificate and private key of a person it was encrypted for, or a copy from the \
                 sender that is not encrypted.",
            ),
            Self::EncryptionNotKnown => (
                "It is a PDF file encrypted by a method this program does not know or cannot follow, \
                 so that no password and no certificate opens it here (ISO 32000-2, 7.6).",
                "A person, to open it with the program it was encrypted for, or to ask the sender for \
                 a copy that is not encrypted.",
            ),
            Self::PagesUnreadable => (
                "It is a PDF file so damaged that no list of its pages could be read, and no page \
                 was found by looking through it.",
                "A person, to ask the sender for the same file again. If it opens in another program, \
                 the fault is in this one.",
            ),
            Self::NotAPdf => (
                "It is no PDF file: it does not begin with the header every PDF file has (ISO \
                 32000-2, 7.5.2).",
                "A person, to say what kind of file it is and which program reads it.",
            ),
            Self::NoPage { stated: Some(_) } => (
                "It is a PDF file that states pages, and none of them could be found in it.",
                "A person, to ask the sender for the same file again: one cut short on its way is \
                 like this.",
            ),
            Self::NoPage { stated: None } => (
                "It is a PDF file that holds no page, so there is nothing in it to show.",
                "A person, to ask the sender for the document that was meant.",
            ),
        }
    }

    /// The media type §14.13.2 has the embedded stream state: what the header says it is, and
    /// otherwise the clause's own value for a type that is not known.
    const fn media_type(self) -> &'static str {
        match self {
            Self::PasswordRequired
            | Self::CertificateRequired
            | Self::EncryptionNotKnown
            | Self::PagesUnreadable
            | Self::NoPage { .. } => SIGNED_ORIGINAL_MEDIA_TYPE,
            Self::NotAPdf => MEDIA_TYPE,
        }
    }
}

/// The envelope written for a file no conversion could open: what its page says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enveloped {
    /// Why the file was not opened.
    pub why: Unconvertible,
    /// The name it is attached under, cleaned, and cut where it was too long.
    pub file_name: String,
    /// How many characters the name had, where it was cut.
    pub file_name_cut_from: Option<usize>,
    /// Its size in bytes.
    pub bytes: usize,
    /// The SHA-256 of its bytes, in lower-case hexadecimal.
    pub sha256: String,
    /// When the file system says it was last written, where the caller had it from one: the
    /// `/ModDate` of the file inside.
    pub modified: Option<String>,
}

impl Enveloped {
    /// The report's paragraph: that this is no conversion, and what the envelope holds.
    #[must_use]
    pub fn render(&self) -> String {
        format!(
            "NOT CONVERTED, AND IT NEEDS A PERSON: the document could not be opened ({why}). The \
             file written is an envelope: one page saying so, and the document inside as it \
             arrived\n  \"{name}\"{cut}, {bytes} bytes, SHA-256 {sha256}, {modified}\n",
            why = self.why.word(),
            name = escaped(&self.file_name),
            cut = self.name_was_cut().unwrap_or_default(),
            bytes = self.bytes,
            sha256 = self.sha256,
            modified = self.modified.as_ref().map_or_else(
                || "when it was last written not known".to_owned(),
                |date| format!("last written {date} by its file system"),
            ),
        )
    }

    /// The record as RFC 0002 section 4.5's JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        Value::Object(vec![
            ("why".to_owned(), Value::text(self.why.word())),
            ("needs_a_person".to_owned(), Value::Bool(true)),
            ("file_name".to_owned(), Value::text(&self.file_name)),
            (
                "file_name_cut_from".to_owned(),
                Value::optional_count(self.file_name_cut_from),
            ),
            (
                "bytes".to_owned(),
                Value::Integer(i64::try_from(self.bytes).unwrap_or(i64::MAX)),
            ),
            ("sha256".to_owned(), Value::text(&self.sha256)),
            (
                "modified".to_owned(),
                self.modified.as_ref().map_or(Value::Null, Value::text),
            ),
        ])
    }

    /// What the report says beside a name that was cut. The page says it in fixed words.
    fn name_was_cut(&self) -> Option<String> {
        self.file_name_cut_from
            .map(|characters| format!(" (cut from {characters} characters)"))
    }

    /// The page's text.
    fn page(&self) -> String {
        let (why, needs) = self.why.sentences();
        let mut out = String::from(
            "A file that could not be opened\n\n\
             A file arrived to be archived, and it could not be opened as a document. It is \
             attached to this file, unchanged. This page says what is known of it. It shows \
             nothing of what the file holds, and the file is not archived as a document until a \
             person has seen to it.\n\n",
        );
        let _ = writeln!(
            out,
            "File name: {}{}",
            escaped(&self.file_name),
            if self.file_name_cut_from.is_some() {
                " (the name is longer, and is cut here)"
            } else {
                ""
            }
        );
        let _ = writeln!(out, "Size: {} bytes", self.bytes);
        let _ = writeln!(out, "SHA-256: {}", self.sha256);
        let _ = writeln!(out, "Why it was not opened: {why}");
        let _ = writeln!(out, "What it needs: {needs}");
        out
    }
}

/// The envelope of the source `refusal` is about, where the plan asks for one and the refusal is of
/// a kind it is offered for; `refusal` itself where not.
///
/// # Errors
///
/// `refusal`, and [`Refusal::NoEnvelope`] around it where the plan asks for an envelope that cannot
/// be had: at another target than PDF/A-4f, for a file past [`MOST_ENCLOSED_BYTES`], and where the
/// file written is not one the target admits.
pub(super) fn instead_of(
    refusal: Refusal,
    plan: &ArchivePlan,
    sources: &[&Source],
    sinks: &dyn Sinks,
    (policy, budget): (&Policy, &Budget),
) -> Result<Converted, Refusal> {
    let (Some(asked), Some(why), Some(source)) = (
        &plan.envelope,
        Unconvertible::of(&refusal),
        sources.get(plan.source),
    ) else {
        return Err(refusal);
    };
    let without = |refusal: Refusal, why: String| Refusal::NoEnvelope {
        refusal: Box::new(refusal),
        why,
    };
    if plan.target != Target::Four(Flavour::F) {
        return Err(without(
            refusal,
            format!(
                "The envelope the profile asks for carries the file inside it, which only PDF/A-4f \
                 admits for a file of any kind (ISO 19005-4, Annex A), and {} was asked for",
                plan.target
            ),
        ));
    }
    if source.len() > MOST_ENCLOSED_BYTES {
        return Err(without(
            refusal,
            format!(
                "It is {} bytes, and an envelope holds a file of at most {MOST_ENCLOSED_BYTES}",
                source.len()
            ),
        ));
    }
    let (name, cut_from) = bounded(sanitise(&asked.file_name));
    let bytes = match source.whole() {
        Ok(bytes) => bytes,
        Err(error) => return Err(without(refusal, error.to_string())),
    };
    let modified = plan.source_modified.and_then(file_system_date);
    let enveloped = Enveloped {
        why,
        file_name: name,
        file_name_cut_from: cut_from,
        bytes: bytes.len(),
        sha256: hex(&Sha256::digest(bytes)),
        modified: modified.map(|date| date.to_string()),
    };
    let laid_out = match written(&enveloped, bytes, modified) {
        Ok(laid_out) => laid_out,
        Err(because) => return Err(without(refusal, because.sentence().to_owned())),
    };
    // The page and the attachment are a document like any other from here: the conversion states
    // its intent, its identification and its metadata, and writes it only where it conforms.
    let document = Source::new(laid_out);
    let mut done =
        super::convert_the_document(&of_the_envelope(plan), &[&document], sinks, *policy, budget)?;
    if done.report.outputs.is_empty() {
        let left: Vec<String> = done
            .report
            .refused
            .iter()
            .map(|declined| format!("{}: {}", declined.subject, declined.detail))
            .collect();
        return Err(without(
            refusal,
            format!(
                "The envelope is not one PDF/A-4f admits: {}",
                left.join("; ")
            ),
        ));
    }
    done.report.refused.push(Declined {
        source: plan.source,
        page: None,
        subject: "the document".to_owned(),
        detail: format!(
            "{refusal}. The file written is an envelope around it and no archive of it, and the \
             document needs a person"
        ),
    });
    done.conversion.enveloped = Some(enveloped);
    Ok(done)
}

/// `name`, and where it is longer than [`MOST_NAME_UNITS`] its beginning with its extension kept,
/// beside the number of characters it had. It is cut between characters, never inside one.
fn bounded(name: String) -> (String, Option<usize>) {
    let units = |text: &str| text.encode_utf16().count();
    if units(&name) <= MOST_NAME_UNITS {
        return (name, None);
    }
    let extension = name
        .rfind('.')
        .and_then(|at| name.get(at..))
        .filter(|ending| units(ending) <= MOST_EXTENSION_UNITS)
        .unwrap_or_default();
    let mut room = MOST_NAME_UNITS.saturating_sub(units(extension));
    let mut cut: String = name
        .chars()
        .take_while(|character| {
            let left = room.checked_sub(character.len_utf16());
            room = left.unwrap_or(0);
            left.is_some()
        })
        .collect();
    cut.push_str(extension);
    (cut, Some(name.chars().count()))
}

/// The plan the envelope itself is written by: the asked one's name, target and clock, and none of
/// its answers, since they are answers about the document that did not open.
fn of_the_envelope(plan: &ArchivePlan) -> ArchivePlan {
    ArchivePlan {
        source: 0,
        names: plan.names.clone(),
        target: plan.target,
        authorised: Authorisations::default(),
        profile: plan.profile.clone(),
        press: None,
        substitute_fonts: true,
        supplied_fonts: std::collections::BTreeMap::new(),
        cjk_pack: None,
        lgc_pack: None,
        departures: Vec::new(),
        claim_conformance: false,
        forms: super::FormAnswers::default(),
        derivations: Vec::new(),
        supplies: Vec::new(),
        preservations: Vec::new(),
        annotation_flags: None,
        stopped: SiteAnswers::default(),
        resolutions: Vec::new(),
        external_data: std::collections::BTreeMap::new(),
        tool_outputs: pdf_transform::tool::ToolOutputs::new(),
        clock: plan.clock,
        source_modified: plan.source_modified,
        envelope: None,
    }
}

/// The one page and the file under it, as a PDF file.
///
/// `modified` is the `/ModDate` ISO 32000-2 Table 45 requires of an associated file's stream. The
/// bytes are the source file whole, so the file system's word for when it was last written is what
/// §14.13.2 asks. Nobody else says one: what the file states of itself is not read here, since most
/// of these files state nothing this program can read (ADR 10287). Without one the entry is left
/// out and the report says that the date is not known, because no date may be made up and the file
/// has no other way into an archive. The page does not say the date: it holds what is computed from
/// the bytes and their name, and nothing else (`doc/scope-ratifications.md`).
fn written(
    enveloped: &Enveloped,
    bytes: &[u8],
    modified: Option<Date>,
) -> Result<Vec<u8>, Because> {
    let refused = |error: AssemblyError| Because::not_built_yet_from(NOT_WRITTEN, error);
    let blank = Document::open_with_limits(BLANK.to_vec(), Limits::DEFAULT)
        .map_err(|error| Because::not_built_yet_from(NOT_WRITTEN, error))?;
    let mut spare = Spare::of(&blank);
    let text = enveloped.page();
    let keep = Keep {
        site: "embedded-files/embedded-file-is-itself-pdfa",
        subject: "the file that could not be opened".to_owned(),
        content: Kept::Text(text.as_bytes()),
        declined: None,
    };
    let composed = preserve::compose(&blank, &[keep], true, None, false, &mut spare)?;
    let [page] = composed.pages.as_slice() else {
        return Err(Because::NotBuiltYet(NOT_ONE_PAGE));
    };
    let mut objects = composed.written;
    let mut take = || {
        spare
            .take(&blank)
            .ok_or(Because::NotBuiltYet(preserve::NO_SPARE_OBJECT))
    };
    let (stream, specification) = (take()?, take()?);
    objects.push((
        stream,
        filing::embedded_file_stream_dated(bytes, Some(enveloped.why.media_type()), None, modified),
    ));
    let key = pdf_syntax::text_string::encode_text_string(&enveloped.file_name);
    let Object::Dictionary(mut held) = filing::file_specification(&key, stream, Some(DESCRIPTION))
    else {
        return Err(Because::NotBuiltYet(super::attach::NOT_A_SPECIFICATION));
    };
    held.insert(
        Name::new(&b"AFRelationship"[..]),
        Object::Name(Name::new(RELATIONSHIP.as_bytes())),
    );
    objects.push((specification, Object::Dictionary(held)));
    objects.push((PAGES, tree_of(*page)));
    objects.push((CATALOG, catalog_of(&key, specification)));
    objects.sort_by_key(|(id, _)| *id);

    let mut assembly = Assembly::new(Vec::new());
    let mut placing = objects.into_iter().peekable();
    while let Some((next, _)) = placing.peek() {
        let slot = assembly.reserve().map_err(refused)?;
        // The composed objects name one another by the numbers `spare` gave them, so each keeps its
        // own; the blank page's is left holding nothing.
        let object = if slot.number == next.number {
            placing.next().map_or(Object::Null, |(_, object)| object)
        } else {
            Object::Null
        };
        assembly.place(slot, object).map_err(refused)?;
    }
    assembly.set_root(CATALOG);
    let mut out = Vec::new();
    serialize(
        &assembly,
        pdf_syntax::version::Version { major: 2, minor: 0 },
        Options::new(Form::Table),
        &mut out,
    )
    .map_err(|error| Because::not_built_yet_from(NOT_WRITTEN, error))?;
    Ok(out)
}

/// §7.7.3.2's page tree of one page.
fn tree_of(page: ObjectId) -> Object {
    let mut tree = Dictionary::new();
    tree.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Pages"[..])),
    );
    tree.insert(
        Name::new(&b"Kids"[..]),
        Object::Array(vec![Object::Reference(page)].into()),
    );
    tree.insert(Name::new(&b"Count"[..]), Object::Integer(1));
    Object::Dictionary(tree)
}

/// §7.7.2's catalog: the page, and the file both under its §7.9.6 key and as §14.13.3's associated
/// file of the document.
fn catalog_of(key: &[u8], specification: ObjectId) -> Object {
    let mut files = Dictionary::new();
    files.insert(
        Name::new(&b"Names"[..]),
        Object::Array(vec![Object::String(key.into()), Object::Reference(specification)].into()),
    );
    let mut names = Dictionary::new();
    names.insert(Name::new(&b"EmbeddedFiles"[..]), Object::Dictionary(files));
    let mut catalog = Dictionary::new();
    catalog.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Catalog"[..])),
    );
    catalog.insert(Name::new(&b"Pages"[..]), Object::Reference(PAGES));
    catalog.insert(Name::new(&b"Names"[..]), Object::Dictionary(names));
    catalog.insert(
        Name::new(&b"AF"[..]),
        Object::Array(vec![Object::Reference(specification)].into()),
    );
    Object::Dictionary(catalog)
}

/// Table 43's `/Desc` of the file inside.
const DESCRIPTION: &str = "The file as it arrived, which could not be opened";

/// Why the envelope could not be put together.
const NOT_WRITTEN: &str = "the envelope around the file could not be written";

/// Why an envelope whose page ran over is not written: its text is a name of bounded length among
/// constants, so one page holds it.
const NOT_ONE_PAGE: &str = "the envelope's text takes more than its one page";
