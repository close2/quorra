//! What a document says about itself, said out loud once when it opens.
//!
//! None of what is said here is about a page. §12.11's requirements, §12.8's signatures,
//! §7.11.4's embedded files, §14.13.2's associated files that are *not* embedded, §7.5's
//! recovered cross-reference table, §7.7.3's page tree recovered by scanning, Annex I's version,
//! Annex K's XFA form, §14.8.6.2's namespaces and §14.8.6.3's unenclosed `MathML` are all
//! claims about the *file*, and a person deciding whether to trust what they are looking at needs
//! them whatever page is in front. That is why they are a [`crate::Event::Reported`] with no page
//! rather than part of the page's own report, answered when a host sends
//! [`crate::Command::Report`] once the document's first frame is on its screen (ADR 1044).
//!
//! Nothing here is an error and nothing here stops a document opening.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use pdf_model::shown_value::{ShownValues, Shows, Work};
use pdf_signature::signature::{
    EarlierSignatures, PadesDeparture, PadesProfile, ReferenceDigest, SigningCertificateBinding,
    earlier_signatures,
};
use pdf_signature::verdict::{BestSignatureTime, Proof};
use pdf_syntax::Document;

use crate::signed::{self, Finding, SignedBy};
use crate::told::{Topic, Topics, Word};

/// What [`about`] answers: the sentences, and the policy documents the signatures say a copy of
/// can be fetched from.
///
/// The second half is not words, because what a host does with it is not saying: ETSI EN 319
/// 122-1 clause 5.2.9.2's URL qualifier names a server, and whether to ask it is the reader's
/// network level, which only a host holds (ADR 1738).
#[derive(Debug, Default)]
pub(crate) struct About {
    /// Everything worth saying, in order.
    pub(crate) notes: Vec<String>,
    /// Each signature's [`pdf_signature::policy::SignaturePolicy::published`] list, in signature
    /// order, with a URL a second signature names under the same commitment listed once.
    pub(crate) published: Vec<pdf_signature::policy::PublishedPolicy>,
    /// The location of every trusted list a bound policy document's `TAsInTrustedList`s
    /// reference, each once (TS 119 172-2 clause 4.22.2.1 b)): what
    /// [`crate::Query::TrustedListReferences`] answers (ADR 2936).
    pub(crate) references: Vec<String>,
    /// Every certificate on a signer's validated path whose status the material — the document's
    /// and what a host fetched — does not answer as good, with the locations it names, merged
    /// across signatures: what [`crate::Query::RevocationLocations`] answers (ADR 4201).
    pub(crate) revocation: Vec<pdf_signature::revocation::wanted::Wanted>,
    /// How each signature somebody made stands, in the order they were made: what [`crate::Viewer::facts`]
    /// answers (ADR 11213).
    pub(crate) signed: Vec<SignedBy>,
    /// Whether the file ends in a save that was not finished, which nothing shown is from.
    pub(crate) end_missing: bool,
    /// How many places for a signature nobody has signed at.
    pub(crate) places_to_sign: usize,
    /// Where each thing [`Self::notes`] speak of begins ([`crate::Viewer::report`]).
    pub(crate) topics: Topics,
}

/// What a document's signatures name that only a host may fetch, gathered as its report is
/// worded: [`About`]'s lists.
#[derive(Debug, Default)]
struct Fetchable {
    /// As [`About::published`].
    published: Vec<pdf_signature::policy::PublishedPolicy>,
    /// As [`About::references`].
    references: Vec<String>,
    /// As [`About::revocation`].
    revocation: Vec<pdf_signature::revocation::wanted::Wanted>,
}

impl Fetchable {
    /// The report: `notes`, and these lists beside them.
    fn beside(self, notes: Vec<String>, signed: Vec<SignedBy>, topics: Topics) -> About {
        About {
            notes,
            signed,
            end_missing: false,
            places_to_sign: 0,
            topics,
            published: self.published,
            references: self.references,
            revocation: self.revocation,
        }
    }
}

/// A copy of a signature policy's document a host fetched from the URL ETSI EN 319 122-1 clause
/// 5.2.9.2's qualifier names and handed back as [`crate::Command::PolicyCopy`].
///
/// Kept beside the document rather than in it — the document is immutable, and what a server
/// answered is not what the file says — and read only through
/// [`pdf_signature::policy_rules::enforce_fetched`], which binds it from the signature's own
/// identifier: [`Self::published`] says which copy a host fetched, never whose it is (ADR 2624).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FetchedCopy {
    /// The published copy a host was handed in [`crate::Event::SignaturePoliciesPublished`].
    pub(crate) published: pdf_signature::policy::PublishedPolicy,
    /// What the server answered with.
    pub(crate) octets: Vec<u8>,
}

/// A CRL or an OCSP response a host fetched from a location [`About::revocation`] names and handed
/// back as [`crate::Command::RevocationMaterial`].
///
/// Kept beside the document as [`FetchedCopy`] is, and for its reason: what a server answered is
/// not what the file says, and the document is immutable. Read into the material every verdict
/// is asked under, where a CRL is verified under its issuer's key and a response under its
/// responder's exactly as the document's own are (`pdf_signature::revocation`), so a location
/// that answered with anything else changes no status (ADR 4201).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FetchedRevocation {
    /// The location it was fetched from, as [`About::revocation`] named it.
    pub(crate) url: String,
    /// Which of the two a location of that kind serves.
    pub(crate) kind: RevocationKind,
    /// What the server answered with.
    pub(crate) octets: Vec<u8>,
}

/// Which list a fetched location came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RevocationKind {
    /// RFC 5280 section 4.2.1.13's distribution point: a DER CRL.
    CertificateRevocationList,
    /// RFC 6960's responder: a DER `OCSPResponse`.
    OcspResponse,
    /// RFC 5280 section 4.2.2.1's `id-ad-caIssuers`, named by an indirect list whose signer nothing
    /// validated: a DER certificate or a "certs-only" CMS message (ADR 4247).
    Certificates,
}

impl RevocationKind {
    /// Whether `octets` read as this kind, which is what Table 261 asks of the store's stream it
    /// would be written to (ADR 8366); `Err` names the kind and why it did not.
    ///
    /// The readers are the ones validation reads the material with, so what is kept is what is
    /// used: RFC 5280 section 5.1's `CertificateList`, RFC 6960 section 4.2.1's `OCSPResponse`
    /// with a successful status and a basic response, and section 4.2.2.1's certificate or
    /// "certs-only" message holding at least one certificate.
    pub(crate) fn reads(self, octets: &[u8]) -> Result<(), String> {
        match self {
            Self::CertificateRevocationList => pdf_signature::revocation::certificate_list(octets)
                .map(drop)
                .map_err(|refusal| format!("a CRL (RFC 5280 section 5.1): {refusal}")),
            Self::OcspResponse => pdf_signature::revocation::ocsp_response(octets)
                .map(drop)
                .map_err(|refusal| format!("an OCSP response (RFC 6960 section 4.2.1): {refusal}")),
            Self::Certificates => {
                if pdf_signature::revocation::wanted::published_certificates(octets).is_empty() {
                    Err(
                        "a certificate or a \"certs-only\" message holding one (RFC 5280 \
                         section 4.2.2.1)"
                            .to_owned(),
                    )
                } else {
                    Ok(())
                }
            }
        }
    }

    /// The kind of `url` among the locations `wanted` names, where it is one of them.
    pub(crate) fn of(
        url: &str,
        wanted: &[pdf_signature::revocation::wanted::Wanted],
    ) -> Option<Self> {
        wanted.iter().find_map(|certificate| {
            if certificate.crls.iter().any(|crl| crl == url) {
                Some(Self::CertificateRevocationList)
            } else if certificate.ocsp.iter().any(|ocsp| ocsp == url) {
                Some(Self::OcspResponse)
            } else if certificate.certificates.iter().any(|issuer| issuer == url) {
                Some(Self::Certificates)
            } else {
                None
            }
        })
    }
}

/// What to say of a file whose `/Prev` named bytes that are no section.
///
/// Table 15's `/Prev` names the previous cross-reference section, and where the bytes it names
/// are no section the objects that section described are found by their own headers (§7.3.10)
/// instead. The pages are the file's; that the file's own table could not say where they are is
/// worth saying, as it is for a table that was rebuilt. The same all-or-nothing care applies:
/// object streams found by their own headers may not all read, and what a stream that did not
/// read holds is missing.
fn cut_chain_note(document: &Document) -> Option<String> {
    if !document.cross_reference_chain_was_cut() {
        return None;
    }
    let recovered = document.compressed_objects_recovered();
    let unread_streams = recovered
        .unreadable
        .saturating_add(recovered.beyond_the_budget);
    let compressed = if unread_streams == 0 {
        String::new()
    } else {
        format!(
            "; part of this file could not be read, so what it holds is missing from what you see \
             (ISO 32000-2: ; {unread_streams} of its {} object streams (§7.5.7) could not be \
             read, so what they hold is missing from what you see)",
            recovered.streams
        )
    };
    Some(format!(
        "this file's lists of where its parts stand could not all be read, so the parts were \
         found by looking through the whole file{compressed} (ISO 32000-2 §7.5.5: a /Prev names \
         bytes that are no cross-reference section)"
    ))
}

/// What a reader is told where a revision 6 document's permissions are its plaintext `/P`
/// because §7.6.4.3.3 step (f)'s `/Perms` check did not pass (A953, ADR 3309).
///
/// The step is the one check of a key unwrapped from `/UE` or `/OE`, and the document opens
/// without it, so the sentence says what was not checked rather than that anything is wrong:
/// the page decrypts either way, and the restrictions are the ones written beside the block.
fn unbound_permissions_note(document: &Document) -> Option<String> {
    use pdf_syntax::UnboundPermissions;
    // exact words: said only inside the brackets that state a source.
    let why = match document.unbound_permissions()? {
        UnboundPermissions::Absent => "states no /Perms block",
        UnboundPermissions::Short => "states a /Perms block shorter than 16 bytes",
        UnboundPermissions::Unverified => {
            "states a /Perms block that does not decrypt to its \"adb\" marker under the key"
        }
    };
    Some(format!(
        "whether this file's wishes about printing and copying were changed by somebody cannot be \
         checked; they are taken as they are written (ISO 32000-2 §7.6.4.3.3 step (f): its \
         encryption {why}, so its permissions are not bound to its encryption key and are read \
         from the /P entry as written)"
    ))
}

/// That the file was read by scanning it, and how much of what its object streams hold that found.
fn recovered_note(document: &Document) -> Option<String> {
    if !document.was_recovered() {
        return None;
    }
    // Worth saying: the file's own cross-reference table was unusable and the document was
    // reconstructed by scanning. It may still be missing content.
    //
    // And where the file packs its objects into §7.5.7's streams, the rebuild has a second
    // half whose result is not all-or-nothing: it enters what each stream's own header names
    // and reports the streams it could not read. **A rebuild that recovered some of a file
    // must not read like one that recovered all of it**, so the sentence carries both counts
    // rather than stopping at the good news.
    let recovered = document.compressed_objects_recovered();
    let compressed = if recovered.is_empty() {
        String::new()
    } else if recovered.is_whole() {
        format!(
            " (ISO 32000-2 §7.5.7: {} object(s) stored inside {} object stream(s) among them)",
            recovered.objects, recovered.read
        )
    } else {
        format!(
            "; part of what they hold could not be read, so it is missing from what you see (ISO \
             32000-2 §7.5.7: {} object(s) stored inside {} of its {} object streams, and the \
             other {} could not be read)",
            recovered.objects,
            recovered.read,
            recovered.streams,
            recovered
                .unreadable
                .saturating_add(recovered.beyond_the_budget),
        )
    };
    Some(format!(
        "this file's list of where its parts stand was broken, and was made again by looking \
         through the whole file{compressed} (ISO 32000-2 §7.5.4's cross-reference table)"
    ))
}

/// Everything worth saying about a document the moment it opens, with the copies of its
/// signatures' policy documents a host has fetched so far. `earlier` is asked of the file where
/// nothing has asked it yet.
pub(crate) fn about(
    document: &Document,
    earlier: &OnceLock<EarlierSignatures>,
    trust: &crate::TrustPolicy,
    copies: &[FetchedCopy],
    fetched: &[FetchedRevocation],
) -> About {
    let mut notes = Vec::new();
    let mut fetchable = Fetchable::default();
    let mut topics = Topics::default();

    topics.begin(notes.len(), Topic::Damage);
    notes.extend(recovered_note(document));
    notes.extend(cut_chain_note(document));
    let end_missing = pdf_signature::signature::ends_in_an_unfinished_save(document);
    notes.extend(end_missing.then(|| END_MISSING.to_owned()));
    topics.begin(notes.len(), Topic::Permissions);
    notes.extend(unbound_permissions_note(document));

    // §7.7.3.1's page tree "defines the ordering of pages in the document", and where it yields
    // no page `pdf_model::Pages` finds them by Table 31's `/Type /Page` instead, in ascending
    // object number. Every page shown is the file's; which pages and in what order is this
    // reader's, and a scan shown as if it were a tree is a recovery said by nobody (trap 5).
    // `Pages::new` reads the tree once per document and is a lookup after that (ADR 4459), and
    // this function is off the open path, so the question costs the launch nothing (ADR 1533).
    topics.begin(notes.len(), Topic::PageOrder);
    if let Some(found) = pdf_model::Pages::new(document).found_by_scanning() {
        notes.push(format!(
            "this file does not say where its pages are, so its {found} page(s) were looked for \
             one by one, and may stand in another order than was meant (ISO 32000-2 §7.7.3: its \
             page tree leads to no page; they stand in the order of their object numbers)"
        ));
    }

    // §7.5.8's cross-reference stream states its own length twice over — Table 17 makes `/W`'s
    // sum "the total length of each entry" and `/Index` the number of entries — and §7.3.8.2
    // requires the two to agree with the data: "[a]ll of these constraints shall be consistent."
    // Where they do not, the entries the data carries are whole and are the producer's own, and
    // the rest name object numbers this reader knows *nothing* about. That is worth saying
    // because everywhere else in this reader a number with no entry has been deleted (§7.5.6),
    // and these were not: what a page cannot find may be in the file and unreachable. ADR 0366.
    topics.begin(notes.len(), Topic::Damage);
    let entries_lost = document.cross_reference_entries_lost();
    if entries_lost > 0 {
        notes.push(format!(
            "part of this file's list of where its parts stand is missing, so what it named is \
             missing from what you see (ISO 32000-2 §7.5.8: its cross-reference stream states \
             {entries_lost} more entries than its data carries)"
        ));
    }

    // Annex I, and it is the annex's own instruction rather than an inference from it:
    //
    // > If a PDF processor opens a PDF file with a version number newer than the version that it
    // > supports or it identifies document requirements (12.11, "Document requirements") that it
    // > is not prepared to process, it should warn the user that it is unlikely to be able to
    // > read the document successfully and that the user may not be able to change or save the
    // > document.
    //
    // The sentence names two causes and gives each the same two-part warning: that the
    // document is unlikely to be read successfully, and that the user may not be able to change
    // or save it. The version is the first cause; the requirements after it are the second, and
    // their warning follows the loop that names them (ADR 2815). **No corpus document reaches
    // the version note**: the newest of the 974 states 2.0, which is what this program is
    // written against, so this note exists for the file that has not been written yet.
    topics.begin(notes.len(), Topic::Asks);
    if let Some(version) = document.version()
        && version > pdf_syntax::Version::SUPPORTED
    {
        notes.push(format!(
            "this document states PDF {version}, which is newer than the {} this program \
             implements — it is unlikely to be read successfully, and you may not be able to \
             change or save it (Annex I)",
            pdf_syntax::Version::SUPPORTED
        ));
    }

    // §12.11's document requirements. The clause makes this a statement about the *document*
    // rather than about any page — "there is no formal connection between the requirement type
    // and the operation of the associated feature(s)" — so it belongs here rather than in a
    // page's report, and it is the one thing a page report cannot do: tell a person before they
    // trust what they are looking at. What §12.11.6 asks a processor to do about the total is a
    // level this reader sets — `restriction::Operation::Process`, `off` by default — and these
    // lines are said whatever it is, because naming what could not be promised is a report about
    // the file rather than an obedience to it (ADR 1167). The level decides what is done with the
    // total, never which requirements count: each is judged by its feature and by Table 273's
    // `/V`, the minimum PDF version it needs (`Requirement::unmet`, ADR 2966).
    let unmet = pdf_model::requirements::unmet(document);
    for (requirement, reason) in &unmet {
        notes.push(format!(
            "this document requires {} (penalty {}) — {reason}",
            requirement.kind.as_str(),
            requirement.penalty
        ));
    }
    // Annex I's warning for its second cause, said once for every requirement named above.
    if !unmet.is_empty() {
        notes.push(
            "this document states requirements this program is not prepared to process, so it \
             is unlikely to be read successfully, and you may not be able to change or save it \
             (Annex I)"
                .to_owned(),
        );
    }

    // §12.11.3's own threshold, which the clause states:
    //
    // > In the situation where the penalty values are being used to evaluate the presentation of
    // > the base PDF document, and there exist no other alternates, if the penalty value exceeds
    // > 100 then the PDF processor should not attempt to display or process the document.
    //
    // `requirements::penalty_total` performs the computation §12.11.6 sends a processor to
    // §12.11.3 for. Saying the number rather than acting on it is this program's choice, and it
    // is the shape `CLAUDE.md` principle 3 asks a document's restriction to take: a host that
    // later wants the clause's `should` obeyed, or wants to ask first, has the number here and
    // needs nothing from `pdf-model`. The `should` is the standard's own word, so declining it
    // costs conformance nothing.
    let total = pdf_model::requirements::penalty_total(document);
    if total > pdf_model::requirements::PENALTY_LIMIT {
        notes.push(format!(
            "the requirements this document states and this program cannot meet total {total} \
             penalty points (§12.11.3), over the 100 above which the clause says a processor \
             should not attempt to display it — it is on the screen because this reader's level \
             for processing a document says so, with each requirement named"
        ));
    }

    topics.begin(notes.len(), Topic::Files);
    embedded_files(document, &mut notes);
    external_associated_files(document, &mut notes);
    topics.begin(notes.len(), Topic::Form);
    xfa_form(document, &mut notes);
    topics.begin(notes.len(), Topic::Structure);
    tagged_structure(document, &mut notes);
    let signed = signatures(
        document,
        earlier,
        trust,
        (copies, fetched),
        &mut topics,
        &mut notes,
        &mut fetchable,
    );
    let places_to_sign = places_to_sign(document, &mut topics, &mut notes);
    About {
        end_missing,
        places_to_sign,
        ..fetchable.beside(notes, signed, topics)
    }
}

/// What is said of a form too large to be walked whole.
const FIELDS_NOT_WALKED: &str = "this document's form holds more fields, or fields nested deeper, than this program \
     walks, so it may carry a signature that is not in this report (§12.7.4)";

/// What is said of a file whose last save was cut off.
const END_MISSING: &str = "the end of this file is missing or was never written, so what was added to it last, which \
     may be a signature, is not shown (ISO 32000-2 §7.5.5, §7.5.6: objects stand behind the last \
     startxref, and no cross-reference section names them)";

/// §7.11.4's embedded files, listed and not extracted: the bytes are inside the document, and writing one
/// out is a person's decision taken somewhere that can ask. Saying they exist is the half a viewer with
/// no attachment panel can still do honestly.
fn embedded_files(document: &Document, notes: &mut Vec<String>) {
    for attachment in &pdf_model::attachment::attachments(document) {
        let size = attachment
            .size
            .map_or_else(String::new, |size| format!(", {size} bytes"));
        notes.push(format!(
            "this document carries an embedded file: {}{size}{}",
            attachment
                .file_name
                .as_deref()
                .unwrap_or(attachment.name.as_str()),
            attachment
                .media_type
                .as_deref()
                .map_or_else(String::new, |media| format!(" ({media})"))
        ));
    }
}

/// How many places for a signature nobody has signed at, said where there are any (§12.7.5.5).
fn places_to_sign(document: &Document, topics: &mut Topics, notes: &mut Vec<String>) -> usize {
    let count = pdf_signature::signature::places_not_signed(document);
    if count > 0 {
        topics.begin(notes.len(), Topic::PlacesToSign { count });
        notes.push(format!(
            "this document has {count} place(s) for a signature where nobody has signed (ISO 32000-2 \
             §12.7.5.5: a signature field without a value)"
        ));
    }
    count
}

/// §14.13.2's *other* form, and the reason it is said here rather than listed with [`about`]'s
/// embedded files: an associated file's specification "represents either a file external to the PDF file
/// or an embedded file stream", and an external one has no bytes in the document at all. This
/// program cannot follow it — principle 3 gives the renderer no filesystem — but naming it
/// needs no filesystem, and §7.11's own reading is that refusing a file and being unable to
/// name it are different things. A document that associates a file nobody here can reach is
/// exactly the kind of fact this module exists for: what you are looking at is not the whole of
/// what the producer assembled. **The catalog is the scope**, because this is said once, when
/// the document opens; the attachments panel lists the same files again, as rows with no save
/// action, together with §14.13.4's of the page in view (`Query::ExternalFiles`, the owner's
/// `doc/questions/A45`, ADR 2799). §14.13.5 to §14.13.9's other carriers are read by
/// `attachment::external_associated` and reach no caller. No corpus document states one, so the
/// witness is hand-built (trap 8); ADR 0918 has the counts.
fn external_associated_files(document: &Document, notes: &mut Vec<String>) {
    if let Ok(catalog) = document.catalog() {
        for file in pdf_model::attachment::external_associated(document, &catalog) {
            let named = if file.name.is_empty() {
                "a file it does not name"
            } else {
                file.name.as_str()
            };
            notes.push(format!(
                "this document belongs together with a file that is not inside it: {named} — \
                 nothing of that file is shown (ISO 32000-2 §14.13.2: {})",
                file.relationship.as_str()
            ));
        }
    }
}

/// What a print of this document will not do with it, said once per print job before it starts.
///
/// Not part of [`about`], because it is a statement about an *operation* rather than about the
/// file: a reader who never prints is told nothing, and one who prints twice is told twice,
/// once before each job. `crate::Viewer`'s `begin_printing` says it.
///
/// **§14.11.5's output intent, on the way to paper.** The interpreter reads a document's device
/// colours through the intent's profile in its "to CIE" direction, which Table 401 names as the
/// one for "screen preview or hardcopy proofing"; the same table makes the other direction the
/// one a print to the intended device uses:
///
/// > The output transformation uses the profile's "from CIE" information (BToA in ICC
/// > terminology); the "to CIE" (AToB) information may optionally be used to remap source colour
/// > values to some other destination colour space, such as for screen preview or hardcopy
/// > proofing.
///
/// This program has no evaluator for that direction and hands its print system RGB, so a print
/// carries the colours as the screen shows them and the output transformation is not performed —
/// the clause's own permission, "PDF processors are free to disregard it", taken for output. The
/// condition is the interpreter's: an intent in force for some page, read by the selection the
/// interpreter uses, so the device named is the one the colours were drawn through (RFC 0009
/// §2.6, `doc/questions/A254`, ADR 1932).
pub(crate) fn what_a_print_does_not_do(document: &Document) -> Vec<String> {
    let intents = pdf_model::output_intent::in_force_on_pages(document);
    if intents.is_empty() {
        return Vec::new();
    }
    let named: Vec<String> = intents
        .iter()
        .map(|intent| {
            let device = intent
                .condition
                .clone()
                .unwrap_or_else(|| "a device its output intent does not name".to_owned());
            intent
                .subtype
                .as_ref()
                .map_or(device.clone(), |subtype| format!("{device} ({subtype})"))
        })
        .collect();
    let (profile, device) = if named.len() > 1 {
        ("those profiles", "those devices'")
    } else {
        ("that profile", "that device's")
    };
    vec![format!(
        "this document's colours were prepared for {} (ISO 32000-2 §14.11.5's output intent); \
         this program reads them through {profile} and prints them as it shows them , and this \
         machine's print system does the rest (ISO 32000-2 Table 401: the output transformation \
         into {device} colourants, its from-CIE direction, is not performed)",
        named.join(" and ")
    )]
}

/// Annex K's form, said to be one once per document, with what of it is carried out.
///
/// §K.1's requirement on a processor that supports XFA forms, which this program does for a static
/// form's data (`CLAUDE.md`'s XFA entry, ADR 2430):
///
/// > If an interactive processor supports XFA forms, that processor shall clearly indicate to the
/// > user when they are interacting with an XFA form that they are interacting with an XFA form.
///
/// And the permission it takes for a form whose template generates its pages:
///
/// > The implementation of such a schema driven page generation involves considerable effort
/// > beyond that for a simple PDF viewer and therefore a PDF processor may choose to not
/// > implement this feature.
///
/// Taking it silently is what is owed against: a dynamic form's pages are often a notice
/// addressed to processors that decline, and a hybrid form's own calculations and validations
/// live in the XFA resource, so a reader who is not told sees a notice or a quiet form and no
/// reason (trap 5). The
/// sentence names what *is* done, because §K.2 is what makes it the form: "\[t]he other entries
/// in the interactive form dictionary shall be consistent with the information in the XFA
/// resource". Both conditions are the annex's own entries — Table 224's `/XFA` in either of
/// §K.2's two forms, and Table 29's `/NeedsRendering` stated `true` — and
/// [`pdf_model::xfa::stated`] reads them without decoding a packet (RFC 0009 §4.4, ADR 1932).
/// A save keeps a static form's data consistent with what was filled, by §K.2's writer rule, and
/// names each field it cannot keep where it saves (ADRs 2396, 2414); it writes the data through
/// the form's own pictures and runs its format tests and, where the form asks for its validations
/// before a save, its null and datatype tests (ADRs 2434, 2450, 2474); a submit runs those and the
/// format test, naming each failure on the submission (ADR 2475); the form is put to its format
/// tests when it is shown and an entry to its field's as it is made, and the `submit` an event
/// states in a script's place is made, at every level, since neither is a script (ADRs 2727,
/// 2767), in each packaging XFA 3.3 page 859 defines a body for: PDF, XFDF, URL-encoded, the
/// form's XDP packets and its XML data (ADR 2771). A reader
/// whose level lets scripts run also carries out the form's calculations, its validation scripts
/// and the events its containers raise when it is shown, at a person's entry, focus, click and
/// pointer, at a choice list's selection, as an entry fills a field, at a save, a submit and a
/// print, as it closes and at a change of validation state, with how a person committed or
/// abandoned a field's value, in `FormCalc` and in JavaScript (ADRs 2524, 2525, 2545, 2566, 2584,
/// 2606, 2627, 2647, 2696, 2702, 2706, 2707, 2726, 2738, 2755, 2756, 2777, 2783), as ledger row
/// K.2 lists them; when it is shown is when its layout, the pages the file holds, is complete. So what is not carried out is its other
/// events, a submit that asks to be signed or encrypted, and its scripts where scripts do not run.
fn xfa_form(document: &Document, notes: &mut Vec<String>) {
    let Some(stated) = pdf_model::xfa::stated(document) else {
        return;
    };
    let declined = "this program does not build a form's pages itself (ISO 32000-2 §K.1 permits a \
         processor to choose)";
    notes.push(match (stated.resource, stated.needs_rendering) {
        (true, false) => "this document has a second form inside it, of a kind called XFA, that \
             few programs know. The form shown and filled here is the ordinary one, and saving \
             keeps both alike; what only the second one does, its own sums and checks above all, \
             is not done (ISO 32000-2: this document carries an XFA form (Annex K); the form \
             shown and filled here is its AcroForm, which §K.2 requires to be consistent with the \
             XFA resource, and saving it keeps the form's XFA data consistent with what was \
             filled, in the form's own data formats, naming any field it cannot and any field the \
             form's validations find empty or of the wrong type, and submitting it names the \
             same; a value the form's format test refuses is said when the form is shown and an \
             entry it refuses as it is made, and a submit the form's events state as a PDF, XFDF, \
             URL-encoded, XDP or XML body is made at every level, since neither is a script — \
             what only the XFA resource states beyond that is not carried out, its calculations, \
             its validation scripts and the scripts of the events a person's actions, the form's \
             opening and closing, a save, a submit, a print, a drop-down list's opening and a \
             change of validation state raise, in FormCalc and JavaScript, excepted where this \
             reader lets scripts run, a save, a print or a list's opening those scripts decline \
             going ahead or not at the level set for it, and its other events and a submit that \
             asks to be signed or encrypted are not)"
            .to_owned(),
        (true, true) => format!(
            "this form makes its pages itself, in a way few programs know (XFA); {declined}, so \
             what is shown is what the file holds for such programs, which is often only a notice \
             (ISO 32000-2 Table 29's /NeedsRendering, Annex K: the form filled here is its \
             AcroForm)"
        ),
        (false, _) => format!(
            "this document says that its pages are to be made by a form, and it holds no such \
             form; {declined}, and the pages shown are the ones the file holds (ISO 32000-2 Table \
             29's /NeedsRendering, §K.2's XFA resource)"
        ),
    });
}

/// §14.8.6's two requirements on the file, said where the file is what is being described.
///
/// > In a tagged PDF, all structure elements shall be in at least one of the standard structure
/// > namespaces or in a namespace identified in 14.8.6.3 , ' Other namespaces '.
///
/// and, in the subclause that sentence points at, Errata Collection 3's replacement for
/// §14.8.6.3's `MathML` sentence (Issues #72 and #719), which requires the `math` structure element
/// type to be used to enclose the formula under the `Formula` structure element type —
/// `pdf_model::structure::Tree::mathml_outside_a_formula` quotes the 2020 sentence it replaced
/// and says what the erratum changed.
///
/// Every other sentence of §14.8.6 is addressed to a reader and is carried out — which map
/// applies to which element, the default namespace for an element that states none, and what a
/// name in a foreign namespace *means* — and these two are addressed to whoever wrote the file.
/// So they belong here rather than in a page's report, for the reason this module exists: each is
/// a claim about the document, and neither costs a mark on any page, so a page report would take
/// a page out of the oracle's diagnosed set to say something that is not about it.
///
/// **The second one used to be filed as a producer's and therefore nobody's**, on `CLAUDE.md`'s
/// closed authoring exclusion. The exclusion says this tree does not *write* such a tagging; it
/// says nothing about reading one, and a `shall` a file breaks is answered by a report here — the
/// sentence above is the precedent, one subclause away. ADR 0786.
///
/// **Two conditions, both the clause's.** §14.8.1 is what makes a document tagged — "\[a] tagged
/// PDF document shall contain a mark information dictionary … with a value of true for the Marked
/// entry" — and a document with a structure tree that does not claim to be tagged is outside the
/// sentence above, which says *in a tagged PDF*. And the elements are read only where the
/// structure tree root declares a namespace outside the permitted set, which
/// [`pdf_model::structure::Tree::namespaces_outside_the_standard`] argues from the clause and
/// prices in milliseconds.
fn tagged_structure(document: &Document, notes: &mut Vec<String>) {
    if !pdf_model::structure::MarkInfo::read(document).marked {
        return;
    }
    let Some(tree) = pdf_model::structure::Tree::of(document) else {
        return;
    };
    // §14.8.6.3's first `shall`, asked of the same tree and gated the same way. It is a separate
    // sentence about a separate namespace, so it is a separate note rather than a clause of the
    // one below: a document can break either without breaking the other.
    let unenclosed = tree.mathml_outside_a_formula(document);
    if unenclosed > 0 {
        notes.push(format!(
            "{unenclosed} formula(s) in this document are not marked as formulas, so a screen \
             reader says that this is mathematics and not which formula it is (ISO 32000-2 \
             §14.8.1, §14.8.6.3: MathML `math` elements with no Formula element above them, which \
             the subclause requires to enclose them)"
        ));
    }
    for foreign in tree.namespaces_outside_the_standard(document) {
        let which = foreign.name.as_deref().map_or_else(
            || {
                "a namespace that states no name of its own (§14.7.4.2's Table 356 requires one)"
                    .to_owned()
            },
            |name| format!("the namespace {name}"),
        );
        notes.push(format!(
            "{} part(s) of this document's structure have kinds this program does not know, so a \
             screen reader is given them by the names the document uses (ISO 32000-2 §14.8.1, \
             §14.8.6.2: they end in {which}, and every one is required to be in a standard \
             structure namespace, in MathML, or role mapped into one)",
            foreign.elements
        ));
    }
}

/// What a damaged object stream has cost this document so far, said once per loss.
///
/// **The third channel, and the reason it is not one of the two above.** §7.5.7 lets a file store
/// indirect objects inside a stream, and a stream that decodes only in part yields the objects its
/// prefix wholly carries and no others — the refusal is `pdf_syntax`'s and ADR 0366 argues it. What
/// is lost is a fact about the *file*, like [`about`]'s rebuilt table, but it cannot be said when
/// the file opens: nothing expands an object stream until an object inside it is asked for, and
/// making that eager is exactly what `CLAUDE.md`'s startup rule forbids. So it is said when it
/// becomes known, which is after whichever page first reaches into such a stream.
///
/// Deliberately **not** part of a page's report: `pdf_model::interpret` is a pure function of the
/// file and the page, and a note that fired there would depend on which pages had been read
/// before it. The cost of that choice is that no gate sees this sentence, and the benefit is that
/// no page leaves the oracle's judged set for a fact that is not about a page.
pub(crate) fn losses(open: &mut crate::open::Open) -> Vec<String> {
    let mut notes = Vec::new();
    // **A scan the process could not hold the file for**, said once, when the reader first
    // records it (ADR 0812). The same channel as the object-stream losses below and for the same
    // reason: a scan runs when an object the table names is not where it says, which is at
    // whichever page first asks for one — and a document this reader opened on disk at the cost
    // of its trailer is a document it may not be able to hold whole when that happens. What the
    // reader did instead is read the file as far as its table was right, and no further; the
    // object it could not find is nothing, and the page draws without it. The sentence carries
    // the length because the length is the reason, and it is the pattern the locked and the
    // pageless document already use: a fact about the file, worded once, on the document's
    // report rather than a page's.
    if !open.scan_refusal_said
        && let Some(refused) = open.document.scan_refused()
    {
        open.scan_refusal_said = true;
        notes.push(scan_refused(refused));
    }

    let lost = open.document.objects_lost_to_damage();
    if lost.count() <= open.losses_said {
        return notes;
    }
    open.losses_said = lost.count();
    let named = if lost.objects.is_empty() {
        String::new()
    } else {
        format!(", among them {:?}", lost.objects)
    };
    notes.push(format!(
        "{} part(s) of this file could not be read, because the file is damaged there{named} — \
         what needs them is shown without them (ISO 32000-2 §7.5.7: the object stream decoded \
         only as far as its damage)",
        lost.count(),
    ));
    notes
}

/// How a sentence of [`repairs`] goes on after the clause.
const REPAIRED: &str = "and is shown as this reader repaired it";

/// Whether `note`, a sentence of [`crate::Event::Reported`], tells of a small departure of the file that
/// was read past, rather than of something the page shows differently from what the file describes.
///
/// A window keeps such a sentence for whoever looks closely: most files have one, and a page that lost
/// nothing is nothing to warn a person of (ADR 11213).
#[must_use]
pub fn is_a_repair(note: &str) -> bool {
    note.contains(REPAIRED)
}

/// One sentence for each class of repair the reader has made in this file that has not been
/// said yet (ADR 3477, ADR 3541).
///
/// The reader keeps reading a file that departs from ISO 32000-2 — a `/Rotate` of 45, a `Q`
/// with nothing saved, a string with no end — and what it draws is its own reading of the
/// departure. A person looking at the page is owed that, once per document rather than once per
/// page: the class says what the file wrote and what was read in its place, under the clause the
/// file broke, and the sites are the validator's business rather than a status bar's.
pub(crate) fn repairs(open: &mut crate::open::Open) -> Vec<String> {
    let mut notes = Vec::new();
    for class in open.document.repair_classes() {
        if open.repairs_said.insert(class.name) {
            notes.push(format!(
                "a part of this file is not written as it should be {REPAIRED} ({}: {}; {})",
                class.clause, class.read_instead, class.name
            ));
        }
    }
    notes
}

/// The bounds a cut of which is already said where it is made, so that [`cuts`] leaves them out:
/// [`losses`] says the first, and the report of the page that met it the rest.
///
/// A bound belongs here only where *every* reading that records it says so. The `/ToUnicode`
/// bounds do not: a page names one that cut a font program's map and not a Type 3 font's.
static SAID_WHERE_CUT: &[&pdf_syntax::BoundClass] = &[
    &pdf_syntax::repair::WHOLE_FILE_SCAN_BYTES,
    &pdf_model::repair::CONTENT_STREAM_BYTES,
    &pdf_model::repair::CONTENT_TOKEN_BYTES,
    &pdf_model::repair::INLINE_IMAGE_LOOKAHEAD,
    &pdf_model::repair::INLINE_IMAGE_VALUE,
    &pdf_model::repair::RESIDENT_BYTES,
];

/// One sentence for each of the reader's own bounds this file has run past that has not been
/// said yet (ADR 9717).
///
/// A bound is the reader's and not the file's fault, so the sentence says what was counted, how
/// far this program goes, and what lies past it unread — never that the file departs from a
/// clause, which is [`repairs`]' sentence. It is owed for the same reason: a page tree read as
/// far as a bound shows the pages it reached as though they were the document.
pub(crate) fn cuts(open: &mut crate::open::Open) -> Vec<String> {
    let mut notes = Vec::new();
    for cut in open.document.first_cuts() {
        let bound = cut.bound;
        if SAID_WHERE_CUT.iter().any(|said| said.name == bound.name)
            || !open.cuts_said.insert(bound.name)
        {
            continue;
        }
        notes.push(format!(
            "this file was not read whole, because it asks for more than this program allows one \
             file, so something may be missing (CLAUDE.md principle 3, {}: the bound of {} on \
             {}: {})",
            bound.name, cut.limit, bound.counts, bound.not_read
        ));
    }
    notes
}

/// The sentence for a scan the process could not hold the file for.
///
/// §C.4 (informative) licenses the scan — "\[w]hen a PDF processor reads a PDF file with a
/// damaged or missing cross-reference table" — and a scan reads every byte, which the reader
/// asks for whole and is refused by name (`pdf_syntax::NoRoom`, ADR 0809). Worded here so that
/// the words say what the reader did rather than what it could not do: read as far as the table
/// was right.
fn scan_refused(refused: pdf_syntax::NoRoom) -> String {
    format!(
        "part of this file is not where the file says, and the file is too large to be looked \
         through for it — {} bytes — so what stands there is missing from what you see (ISO \
         32000-2 §7.5.4, §C.4: a scan needs the whole file in memory)",
        refused.length
    )
}

/// What became of an operation a document restricts, for the sentences that say why.
///
/// One value per verdict a window can receive, because the *tail* of every sentence
/// [`restricted`] words depends on it: a reason that ends "it was not done" is a lie under
/// *warn*, where it was, and premature under *ask*, where nobody has answered yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    /// `Level::On`: the operation was not performed.
    Refused,
    /// `Level::Ask`: the operation is held until the person answers.
    Asked,
    /// `Level::Warn`: the operation was performed and the reasons are said after it.
    Warned,
}

impl Standing {
    /// The clause of the sentence that says what happened to the operation.
    fn tail(self, operation: pdf_model::restriction::Operation) -> String {
        match self {
            Self::Refused => format!("{} was not done", operation.as_str()),
            Self::Asked => format!("{} is waiting on your answer", operation.as_str()),
            Self::Warned => format!(
                "{} was done anyway, because this reader is set to warn rather than obey",
                operation.as_str()
            ),
        }
    }
}

/// Why a document does not permit an operation, in sentences a host can show, and what became
/// of it.
///
/// The other half of [`about`], and the same vocabulary: what a document asserts is read by
/// `pdf_model::restriction`, which answers with clauses and levels, and the words are here
/// because words about a document belong where the rest of this program's words about one are.
/// One sentence per restriction, in the order `pdf_model::restriction::asserted` found them,
/// each ending in [`Standing`]'s clause.
///
/// **A function of the restrictions rather than of the document** (ADR 0803): the reading and
/// the policy are both `pdf_model::restriction::decide`'s, and what reaches here is what the
/// verdict carried. The same list is worded for all three verdicts a window receives (ADR 0814).
pub(crate) fn restricted(
    operation: pdf_model::restriction::Operation,
    restrictions: &[pdf_model::restriction::Restriction],
    standing: Standing,
) -> Vec<String> {
    use pdf_model::restriction::Restriction;
    use pdf_signature::signature::Modification;

    let tail = standing.tail(operation);
    restrictions
        .iter()
        .map(|restriction| match *restriction {
            // §12.8.2.2.1's parenthesis is a `shall` addressed to a processor that modifies:
            // "(These changes to the document shall also be prevented if the signature
            // dictionary is referred from the DocMDP entry in the permissions dictionary.)"
            Restriction::Certified { level } => match level {
                Modification::None => format!(
                    "this document's author certified it as final (§12.8.2.2's /P 1), so it \
                     permits no change at all — {tail}"
                ),
                Modification::FormFilling => format!(
                    "this document's author permitted only form filling and signing (§12.8.2.2's \
                     /P 2), which does not include {} — {tail}",
                    operation.as_str()
                ),
                // Level 3 and an undefined level both permit, so `asserted` never names them
                // here; saying which one arrived is better than a sentence that claims a rule.
                other => format!(
                    "this document's author limited its changes (§12.8.2.2: {other:?}) — {tail}"
                ),
            },
            // §12.7.5.5's Table 236 `/P`, whose entry opens "[t]he access permissions granted
            // for this document" and says what they reach: "any incremental changes to the
            // document following the signature of which this key is part". A person is told the
            // signature's own lock rather than the author's certification, because they are two
            // clauses and a reader who would accept one may refuse the other (ADR 1156).
            Restriction::LockPermission { level } => match level {
                Modification::None => format!(
                    "a signature in this document permits no change to it at all (§12.7.5.5's \
                     /Lock /P 1) — {tail}"
                ),
                Modification::FormFilling => format!(
                    "a signature in this document permits only form filling and signing \
                     (§12.7.5.5's /Lock /P 2), which does not include {} — {tail}",
                    operation.as_str()
                ),
                // Level 3 and an undefined level both permit, so `asserted` never names them
                // here; saying which one arrived is better than a sentence that claims a rule.
                other => format!(
                    "a signature in this document limits what may be changed in it \
                     (ISO 32000-2 §12.7.5.5's /Lock /P states {other:?}) — {tail}"
                ),
            },
            // §7.6.4.2's Table 22, and §7.6.4.1's sentence about it: "PDF readers shall respect
            // the intent of the document creator by restricting user access to an encrypted PDF
            // file according to the permissions contained in the file."
            Restriction::AccessDenied { bit } => format!(
                "this document's encryption does not grant {} (§7.6.4.2's Table 22, bit {}) — \
                 {tail}",
                operation.as_str(),
                bit.position()
            ),
            // §12.7.5.5: "The signature field lock dictionary … contains the names of form
            // fields whose values shall no longer be changed after this signature has been
            // signed." The sentence names the *signature* as what locks the field, which is
            // what a person is owed here: the refusal is somebody's signature rather than the
            // document's encryption or its author's certification.
            Restriction::FieldLocked => format!(
                "a signature in this document locks this field against further change \
                 (§12.7.5.5's /Lock) — {tail}"
            ),
            // §12.8.2.4 states a consequence where §12.7.5.5 states a prohibition, and the
            // sentence keeps them apart: "any modifications to specific form fields shall
            // invalidate that recipient's signature". So this one does not say the document
            // forbids the edit — it says what the edit costs, which is what the clause says.
            Restriction::FieldCovered => format!(
                "a signature in this document covers this field, and changing it invalidates \
                 that signature (§12.8.2.4's FieldMDP) — {tail}"
            ),
            // §12.5.3's Table 167 bit 10: "If set, do not allow the contents of the annotation to
            // be modified by the user." Bit 8's `Locked` is named in the same breath because it
            // is the flag a person would expect to be the reason and is not — its own row says it
            // "does not restrict changes to the annotation's contents".
            Restriction::AnnotationLocked => format!(
                "what this annotation says, or the value of this field, may not be changed \
                 (§12.5.3's Table 167, bit 10 LockedContents) — {tail}"
            ),
            // Table 167's bit 8: "do not allow the annotation to be deleted or its properties
            // (including position and size) to be modified by the user" (ADR 8125).
            Restriction::AnnotationPropertiesLocked => format!(
                "this annotation may not be deleted, moved or resized (§12.5.3's Table 167, bit 8 \
                 Locked) — {tail}"
            ),
            // §12.11.6, and the number is §12.11.3's: "if the penalty value exceeds 100 then the
            // PDF processor should not attempt to display or process the document." The sentence
            // names the total rather than only the fact, because the clause's own arithmetic is
            // what a person is being asked to act on — and it says which requirements it is a
            // total of, which `about`'s lines name one by one.
            Restriction::RequirementsUnmet { penalty } => format!(
                "this document asks for more than this program can do, and says it should not be \
                 shown without it (§12.11.3: {penalty} penalty points, over 100) — {tail}"
            ),
            // Table 286's `/TF`, named by its own value so that a person can see which of the
            // four the author chose (ADR 1961).
            Restriction::MediaTemporaryFile { value } => format!(
                "this document does not allow its clip to be written to a file for a player \
                 (ISO 32000-2 Table 286's /TF: {}) — {tail}",
                value.as_str()
            ),
            // XFA 3.3 page 402's flag, named as the form's own script so that a person can tell
            // it from every statement the file makes in ISO 32000-2's own terms (ADR 2763).
            Restriction::SaveCancelled => format!(
                "a script in this form stopped the save (ISO 32000-2 Annex K: XFA 3.3 page 402's \
                 $event.cancelAction in preSave) — {tail}"
            ),
            // The same flag under `prePrint`, which page 399 has cancel "whatever action fired
            // the event" (ADR 2777).
            Restriction::PrintCancelled => format!(
                "a script in this form stopped the print (ISO 32000-2 Annex K: XFA 3.3 page 399's \
                 $event.cancelAction in prePrint) — {tail}"
            ),
            // The form's own validations before a print, which page 1340 has an error cancel the
            // print over (ADR 7182).
            Restriction::PrintInvalid => format!(
                "this form is checked before a print, and something is not filled in as it asks \
                 (ISO 32000-2 Annex K: XFA 3.3 page 1340's level error) — {tail}"
            ),
            // The same flag under a drop-down list's `preOpen` (page 392), which declines to show
            // the list the reader asked for (ADR 2791).
            Restriction::OpeningCancelled => format!(
                "a script in this form keeps the field's list closed (ISO 32000-2 Annex K: XFA \
                 3.3 page 399's $event.cancelAction in preOpen) — {tail}"
            ),
            // §12.2's `/Enforce` over Table 148's one name (ADR 2840).
            Restriction::PrintScalingEnforced => format!(
                "this document asks that its print scaling not be changed (ISO 32000-2 §12.2, \
                 Table 147's /Enforce names /PrintScaling) — {tail}"
            ),
            // Table 227's and Table 167's flag, each by its own table (ADR 4007).
            Restriction::FieldReadOnly => format!(
                "this field is marked read-only (ISO 32000-2 §12.7.4.1, Table 227 bit 1 \
                 ReadOnly) — {tail}"
            ),
            Restriction::AnnotationReadOnly => format!(
                "this annotation is marked read-only (ISO 32000-2 §12.5.3, Table 167 bit 7 \
                 ReadOnly) — {tail}"
            ),
            // Table 99's entry (ADR 4008).
            Restriction::LayerLocked => format!(
                "this layer is locked by the document's optional content configuration \
                 (ISO 32000-2 §8.11.4.3, Table 99's /Locked) — {tail}"
            ),
        })
        .collect()
}

/// Said where the search for signatures that later revisions took out ended at one of its bounds.
const EARLIER_REVISIONS_NOT_WALKED: &str = "this file is longer, or holds more earlier \
    revisions (§7.5.6) or more fields and signatures in them, than this program walks, so a \
    signature a later revision took out may be missing from this report";

/// What a later revision did to the signature's own dictionary: wrote it again with other words, or
/// left the document without it.
fn done_to_the_signature(is_rewritten: bool, is_taken_out: bool, notes: &mut Vec<String>) {
    if is_rewritten {
        notes.push(
            "a later save wrote that signature's details anew. What is said of it here, its \
             signer, reason and time, is what stood there when it was signed (ISO 32000-2 \
             §12.8.1: the later copy is covered by no signature of its own)"
                .to_owned(),
        );
    }
    if is_taken_out {
        notes.push(
            "a later save took that signature out of the document. What it signed is still in \
             this file, and it is compared with that (ISO 32000-2 §7.5.6: no field of the form \
             names it now, and no entry of the permissions dictionary)"
                .to_owned(),
        );
    }
}

/// §12.8's signatures: what this program can honestly say about one, given what a host supplied.
///
/// **A signature asks three questions** (§12.8.1, ADR 0215). This program says who signed, why,
/// whether the range they signed runs to the end of the file (§12.8.1), whether the bytes that
/// range names still hash to the digest the signature records, and **whether the signature
/// verifies under the public key in the certificate the file itself carries** (§12.8.3.3.1,
/// ADR 0229).
///
/// **The third is answered when, and only when, a host has named an anchor.** RFC 5280 section
/// 6.1.1 makes the anchors input (d) and a matter of policy, ADR 1039 made them a host's to supply
/// and this crate's to receive, and [`crate::Command::Trust`] is the receiving. With none — which
/// is every host's default and what a host that says nothing gets — every sentence below is the
/// one this program prints without an anchor (ADR 0215), the closing paragraph included.
///
/// **And a verdict is never separable from where its anchors came from.** [`anchors_note`] is that
/// sentence: a reader told that a signature is valid is owed *valid according to whom*, and only
/// the host that read the certificates can say.
fn signatures(
    document: &Document,
    earlier: &OnceLock<EarlierSignatures>,
    trust: &crate::TrustPolicy,
    (copies, fetched): (&[FetchedCopy], &[FetchedRevocation]),
    topics: &mut Topics,
    notes: &mut Vec<String>,
    fetchable: &mut Fetchable,
) -> Vec<SignedBy> {
    // Read once and lent on: §12.8.6's dictionary says which signature carries §12.8.2.2's
    // `/DocMDP` and which carries §12.8.2.3's `/UR3`, which is what decides whether a comparison of
    // two revisions has a transform to be ranked against — and which two of the signatures below
    // are reachable from nowhere else.
    let permissions = pdf_signature::signature::permissions(document);
    // Every revision's `/UR3`, read once: a usage rights signature an update dropped from `/Perms`
    // is still the signer's (ADR 4063).
    let earlier = earlier.get_or_init(|| earlier_signatures(document));
    let usage_rights = every_usage_rights_signature(earlier, document);
    let signatures = signatures_with(&permissions, &usage_rights, earlier, document);
    // What the fields show is asked once for every signature that is before an update of them.
    let mut fields = ShownValues::of(document, Work::default());
    // Those of an earlier revision alone stand last.
    let named = signatures.len().saturating_sub(earlier.signatures.len());
    topics.all_signatures(notes.len(), false);
    notes.extend(earlier.cut.then(|| EARLIER_REVISIONS_NOT_WALKED.to_owned()));
    if signatures.is_empty() {
        return Vec::new();
    }
    let mut signed = Vec::new();
    let reading = trust.anchors.read();
    // ETSI TS 119 615 clause 4.1's "has passed" is asked at the host's instant, the one the
    // anchors carry.
    let list_reading = trust.lists.read(trust.anchors.at());
    let lists = &list_reading.lists;
    // §12.8.4's store and §12.8.5's chain are read once here and lent to the three functions that
    // word them: `Signature::trust` needs the material, the chain needs it too, and a verdict on a
    // signature needs to know whether the document states a time this program could establish.
    let store = pdf_signature::signature::security_store(document);
    let mut material = store.material();
    // What a host fetched from the locations the certificates name is one more supply beside the
    // store, verified as the store's is (ADR 4201).
    material.absorb(fetched_material(fetched));
    let stored = candidates(&store.certificates, fetched);
    let chain = pdf_signature::timestamp::chain(
        document,
        &reading.anchors,
        lists,
        &material,
        trust.anchors.at(),
    );
    let length = document.bytes().len() as u64;
    let timestamps = standing(&chain);
    for (index, signature) in signatures.iter().enumerate() {
        let (when, stamped) = time_it_is_judged_at(
            signature,
            established_over(&chain, index),
            &reading.anchors,
            lists,
            &material,
            trust.anchors.at(),
        );
        // Compared once and lent twice: the verdict needs what the comparison came to before it
        // says the word, and `modifications` words the comparison itself.
        let compared = Compared::of(signature, document, &permissions, &usage_rights);
        let asked = Asked {
            anchors: &reading.anchors,
            material: &material,
            stored: &stored,
            when,
            stamped,
            acceptance: trust.acceptance,
            rules: trust.lists.rules(),
            suites: trust.suites,
            timestamps,
            copies,
            lists,
            supplied: pdf_signature::trusted_list::anchors::Supplied {
                reading: &list_reading,
                now: trust.anchors.at(),
            },
            chain: &chain,
            index,
            now: trust.anchors.at(),
            signatures: &signatures,
            later: compared.later(),
            since: compared.since(),
        };
        // What the signer wrote lies in the bytes signed; an update may write the dictionary
        // again with another name, reason or time, and that copy nobody signed (ADR 9701).
        let stated = compared.stated.as_ref().unwrap_or(signature);
        let begins = notes.len();
        let checked = about_one(stated, document, length, &asked, notes, fetchable);
        let is_taken_out = index >= named;
        done_to_the_signature(stated != signature, is_taken_out, notes);
        let shows_another_value = modifications(&compared, &mut fields, notes);
        let (by, word) = signed_by(
            (index, signature, stated),
            &usage_rights,
            &compared,
            checked,
            (is_taken_out, shows_another_value),
        );
        if word == Word::Signer {
            signed.push((ends(stated), by.clone()));
        }
        topics.begin(begins, Topic::Signature { by, word });
        merge_wanted(
            &mut fetchable.revocation,
            signature.revocation_wanted(&stored, &reading.anchors, &material, trust.anchors.at()),
        );
    }
    let nobody_named = reading.anchors.is_empty() && lists.is_empty();
    topics.all_signatures(notes.len(), !nobody_named);
    let cut = pdf_signature::signature::signature_walk_was_cut(document);
    notes.extend(cut.then(|| FIELDS_NOT_WALKED.to_owned()));
    notes.extend(fetched_note(fetched));
    permissions_stated(&permissions, notes);
    security_store(&store, &material, &signatures, notes);
    notes.extend(store_losses(earlier.store));
    document_timestamps(&chain, notes);
    anchors_note(trust, &reading, notes);
    lists_note(trust, &list_reading, notes);
    notes.push(questions_answered(nobody_named));
    except_fetched(fetched, notes);
    // The form may list its fields in any order, and each later signature is over more of the file.
    signed.sort_by_key(|(ends, _)| *ends);
    signed.into_iter().map(|(_, by)| by).collect()
}

/// Where the bytes a signature is for end.
fn ends(signature: &pdf_signature::signature::Signature) -> u64 {
    signature
        .byte_range
        .last()
        .map_or(0, |(start, size)| start.saturating_add(*size))
}

/// The time a signature is judged at, and what this program established of its own timestamp
/// attribute. `over` is what a document timestamp established over it.
fn time_it_is_judged_at(
    signature: &pdf_signature::signature::Signature,
    over: Option<pdf_signature::x509::Instant>,
    anchors: &pdf_signature::trust::TrustAnchors<'_>,
    lists: &[pdf_signature::trusted_list::TrustedList],
    material: &pdf_signature::revocation::Material<'_>,
    now: pdf_signature::x509::Instant,
) -> (BestSignatureTime, Option<pdf_signature::x509::Instant>) {
    // §12.8.3.4.5 (b) names three ways a signature may be verified against a time other than
    // the current one — the security store, a document timestamp, and "a signature timestamp
    // … present in the signature as an unsigned attribute" — and states no order among them.
    // Which of two established instants to take is not a question of order at all: ETSI
    // EN 319 102-1 clause 5.5.4 step 3) b) takes the *earliest*, because what is wanted is the
    // earliest moment the signature is proven to have existed. Both are instants only once an
    // authority is established, which is a host's anchor away (ADR 1039), and the reader's
    // clock is the ceiling neither may exceed.
    let mut when = BestSignatureTime::now(now);
    if let Some(at) = over {
        when = when.proven_at(at, Proof::ADocumentTimestamp);
    }
    let stamped = signature_timestamps_instant(signature, anchors, lists, material, now);
    if let Some(at) = stamped {
        when = when.proven_at(at, Proof::ThisSignaturesTimestampAttribute);
    }
    (when, stamped)
}

/// Who signed with `signature`, how it stands by what was `checked` and what came after it, and whose
/// word it is: a person's, or §12.8.2.3's usage rights signature, the word of whoever sold the right,
/// or a time stamp, an authority's word about a moment. `stated` is the copy of the dictionary its
/// signer wrote; of the last two, the first is that a later save took the signature out, and the
/// second that a field shows other words than the value it holds since.
fn signed_by(
    (place, signature, stated): (
        usize,
        &pdf_signature::signature::Signature,
        &pdf_signature::signature::Signature,
    ),
    usage_rights: &[pdf_signature::signature::Signature],
    compared: &Compared,
    checked: Checked,
    (is_taken_out, shows_another_value): (bool, bool),
) -> (SignedBy, Word) {
    let grants_rights = usage_rights
        .iter()
        .any(|rights| rights.is_the_same_signature_as(signature));
    let word = if stated.is_a_time_stamp() {
        Word::TimeStamp
    } else if grants_rights {
        Word::Rights
    } else {
        Word::Signer
    };
    let brought = if shows_another_value {
        Some(pdf_signature::revision::Brought::More)
    } else {
        compared.brought
    };
    // A level only a later save states is nobody's leave: whoever wrote that save gave it.
    let allows = compared
        .level
        .filter(|_| !matches!(compared.restated, Some(Restated::StatedOnlyLater)))
        .and_then(signed::allows);
    let (since, after) =
        signed::against_what_came_after(brought, compared.later(), allows.is_some());
    let mut findings = checked.findings;
    findings.extend(after);
    findings.extend(is_taken_out.then_some(Finding::TakenOut));
    findings.sort_unstable();
    findings.dedup();
    let by = SignedBy {
        place,
        name: signed::name(stated),
        at: signed::date(stated),
        allows,
        since,
        vouched_for: checked.vouched_for,
        findings,
    };
    (by, word)
}

/// What the checks of one signature came to, for a window ([`crate::Finding`]).
struct Checked {
    /// What was found against the signature and its signer.
    findings: Vec<Finding>,
    /// Whether an authority the reader trusts vouches for the signer.
    vouched_for: bool,
}

/// The three questions, named, in the order §12.8.1 states them. This paragraph is what stops
/// the sentences above it being read as "the signature is good": where nobody named an anchor
/// two of them are answered, and the third is the one that decides whether a signature means
/// anything about a *person*, because a key that verifies is a key and this program has nothing
/// to say about whose.
///
/// **Keyed on what *read*, not on what was handed over.** A host that named a directory of six
/// files none of which is a certificate has supplied no anchor, and the paragraph below would
/// otherwise tell a reader that the third question was asked when nothing could ask it.
fn questions_answered(nothing_read: bool) -> String {
    if nothing_read {
        "of the three questions a signature asks, this program answers two: whether the bytes it \
         covers changed since it was signed (§12.8.1's digest, recomputed above) and whether the \
         signature verifies under the public key in the certificate the file itself carries \
         (§12.8.3.3.1). It does not answer the third — it has no certificate store and makes no \
         network request, so it does not know whether that certificate belongs to anyone you have \
         reason to believe. It says whether a certificate was revoked only from the material the \
         file itself carries, and only once somebody names a certification authority to end the \
         chain at, which nobody has done for this reading. A signature that verifies here was \
         made by whoever holds the key in a certificate that arrived with the document, which is \
         not the same as a valid signature. Nothing here says valid"
            .to_owned()
    } else {
        "all three of the questions a signature asks were asked of this document: whether the \
         bytes it covers changed since it was signed (§12.8.1's digest, recomputed above), whether the signature \
         verifies under the public key in the certificate the file carries (§12.8.3.3.1), and \
         whether a certification path from that certificate reaches an authority you named or a \
         service a trusted list you supplied publishes (RFC 5280 section 6.1). The third was asked \
         because you named one; it is your answer this \
         program is applying and not one of its own, it still makes no network request, and \
         whether a certificate was revoked is answered from the material this file itself carries \
         and from nothing else"
            .to_owned()
    }
}

/// Adds one signature's wanted certificates to the document's, each once: two signatures by one
/// signer want the same status from the same places.
fn merge_wanted(
    into: &mut Vec<pdf_signature::revocation::wanted::Wanted>,
    wanted: Vec<pdf_signature::revocation::wanted::Wanted>,
) {
    for certificate in wanted {
        if !into.contains(&certificate) {
            into.push(certificate);
        }
    }
}

/// The closing paragraph is about what this program does by itself; a host's fetch, made at the
/// reader's level, is the one supply beside the file, and the reader is owed that.
fn except_fetched(fetched: &[FetchedRevocation], notes: &mut [String]) {
    if fetched.is_empty() {
        return;
    }
    if let Some(last) = notes.last_mut() {
        last.push_str(
            ", except what a host fetched at your network level from the locations the \
             certificates name, as said above",
        );
    }
}

/// The CRLs and OCSP responses a host fetched, as one supply of material.
fn fetched_material(fetched: &[FetchedRevocation]) -> pdf_signature::revocation::Material<'_> {
    let of = |kind| -> Vec<&[u8]> {
        fetched
            .iter()
            .filter(|copy| copy.kind == kind)
            .map(|copy| copy.octets.as_slice())
            .collect()
    };
    pdf_signature::revocation::Material::read(
        &of(RevocationKind::CertificateRevocationList),
        &of(RevocationKind::OcspResponse),
    )
}

/// The certificates the store holds, then what a host fetched from an indirect list's
/// `id-ad-caIssuers`: candidates for the list signer's validation to the same anchor, as the
/// store's certificates are (ADR 4247). Parsed once for the document and lent to every
/// validation of every signature (ADR 6008).
fn candidates<'a>(
    stored: &'a [impl AsRef<[u8]>],
    fetched: &'a [FetchedRevocation],
) -> pdf_signature::signature::StoredCertificates<'a> {
    let encodings: Vec<&'a [u8]> = stored
        .iter()
        .map(AsRef::as_ref)
        .chain(fetched_certificates(fetched))
        .collect();
    pdf_signature::signature::StoredCertificates::read(&encodings)
}

/// The certificates a host fetched from `id-ad-caIssuers` locations, each as its DER encoding.
pub(crate) fn fetched_certificates(fetched: &[FetchedRevocation]) -> Vec<&[u8]> {
    fetched
        .iter()
        .filter(|copy| copy.kind == RevocationKind::Certificates)
        .flat_map(|copy| pdf_signature::revocation::wanted::published_certificates(&copy.octets))
        .collect()
}

/// The sentence saying that material beside the file was read, and from where.
fn fetched_note(fetched: &[FetchedRevocation]) -> Option<String> {
    if fetched.is_empty() {
        return None;
    }
    let urls: Vec<&str> = fetched.iter().map(|copy| copy.url.as_str()).collect();
    Some(format!(
        "{} answer(s) a host fetched from the revocation locations the certificates name (RFC \
         5280 sections 4.2.1.13 and 4.2.2.1) were read beside this document's own material and \
         verified as it is; they are kept beside the document and not written into it: {}",
        fetched.len(),
        urls.join(", ")
    ))
}

/// What §12.8.1's third question needs, gathered once per document and lent to every signature.
///
/// A struct rather than a row of parameters because these travel together and are meaningless
/// apart: the anchors without the instant cannot validate a period, and the acceptance without the
/// material decides nothing.
struct Asked<'a> {
    /// RFC 5280 section 6.1.1's input (d), as the host supplied it.
    anchors: &'a pdf_signature::trust::TrustAnchors<'a>,
    /// §12.8.4's CRLs and OCSP responses, out of this document.
    material: &'a pdf_signature::revocation::Material<'a>,
    /// §12.8.4's store's `/Certs`, parsed once (ADR 6008): candidates for the signer's path
    /// beside the signature's own certificates, and where a listed signer's issuer may be
    /// (ADR 4160).
    stored: &'a pdf_signature::signature::StoredCertificates<'a>,
    /// Section 6.1.1's input (b), and which instant it is depends on the document.
    ///
    /// ETSI EN 319 102-1 clause 5.5.4's best-signature-time: the reader's clock unless a token
    /// proved an earlier moment. It carries which token did, because a reader told a path was
    /// validated is owed *as of when* and *on whose word*.
    when: BestSignatureTime,
    /// What this program established of the signature's own timestamp attribute
    /// ([`signature_timestamps_instant`]), which is what a policy's signing period is judged at.
    stamped: Option<pdf_signature::x509::Instant>,
    /// What the host will accept where the material answers nothing.
    acceptance: pdf_signature::verdict::Acceptance,
    /// The applicability rules an EU qualified level is decided under (ETSI TS 119 172-4 clause
    /// 4.1).
    rules: pdf_signature::trusted_list::Rules,
    /// What the host accepts of a suite ETSI TS 119 312 does not admit (ADR 4011).
    suites: pdf_signature::verdict::SuiteConstraint,
    /// What §12.8.5's chain contributes, computed once for the document.
    timestamps: pdf_signature::verdict::Timestamps,
    /// The policy documents a host fetched, which §12.8.3.4.4's constraints are enforced from
    /// where the file carries no bound copy of its own.
    copies: &'a [FetchedCopy],
    /// The trusted lists the host supplied that read (ETSI TS 119 612).
    lists: &'a [pdf_signature::trusted_list::TrustedList],
    /// The same reading with the host's names for its files and its instant: what a policy's
    /// trust anchors given by reference to a trusted list are determined from (ETSI TS 119 172-2
    /// clause 4.22.2.1 b), ADR 2874).
    supplied: pdf_signature::trusted_list::anchors::Supplied<'a>,
    /// §12.8.5's chain, whose links name the signatures they cover by position.
    chain: &'a pdf_signature::timestamp::Chain,
    /// Every signature, [`pdf_signature::signature::signatures`]'s first and in its order — the
    /// positions the chain's links name.
    signatures: &'a [pdf_signature::signature::Signature],
    /// This signature's position among the document's signature dictionaries.
    index: usize,
    /// The host's instant, at which a token's authority is asked about.
    now: pdf_signature::x509::Instant,
    /// What the comparison with the revision this signature signed came to, where it stops the
    /// word (§12.8.2.2 to §12.8.2.4, ADR 3937).
    later: Option<pdf_signature::verdict::binding::Later>,
    /// What became of the document after the bytes this signature covers, which a verdict says
    /// beside the word.
    since: Since,
}

/// What §12.8.5's chain contributes to a verdict on any signature in this document.
///
/// §12.8.5 is optional, so a document with no chain reserves nothing. A document *with* one states
/// a time, and a time this program could not establish is a statement it could not check — which
/// ADR 1071 makes a reservation rather than a detail.
fn standing(chain: &pdf_signature::timestamp::Chain) -> pdf_signature::verdict::Timestamps {
    use pdf_signature::verdict::Timestamps;
    match chain.outermost() {
        None => Timestamps::None,
        // Anything but an instant that can be used is a time this program did not establish,
        // which is the conservative reading and the one a variant added later should get.
        Some(link) => link
            .time
            .usable()
            .map_or(Timestamps::NotEstablished, Timestamps::Established),
    }
}

/// The instant a signature's certification path is validated at, where the document fixes one.
///
/// **§12.8.4.2's second `shall`, and it is the whole reason long-term validation works**: "the UTC
/// time included in that timestamp token shall be used as the time reference to check the
/// revocation status of the signer's certificate and of all the intermediate CA certificates, up to
/// a trusted root". A signature whose certificate expired years ago cannot be checked against
/// today's clock — RFC 5280 section 6.1.3 (a)(2) refuses the path before revocation is reached —
/// and §12.8.5's stack of tokens exists to say what the file looked like while it was still current.
///
/// The innermost established timestamp covering this signature is the one taken, because that is
/// the closest statement anybody made about the moment the signature was still being relied on. A
/// token whose own authority this program could not establish supplies nothing (ADR 1071), which is
/// why this answers `None` without an anchor and every verdict falls back to the host's clock; so
/// does one whose imprint is not the digest of its range, or whose range does not cover this
/// signature's value (`Link::established_for`, ADR 9039).
fn established_over(
    chain: &pdf_signature::timestamp::Chain,
    signature: usize,
) -> Option<pdf_signature::x509::Instant> {
    chain
        .links
        .iter()
        .find_map(|link| link.established_for(signature))
}

/// The instant a signature's own timestamp attribute establishes, where it carries one.
///
/// §12.8.3.4.8:
///
/// > When a timestamp token is already present in the CAdES signature as a signature timestamp
/// > attribute (it is an unsigned attribute), the signer's signature shall be verified at the UTC
/// > time in the past indicated in that token.
///
/// Two conditions, not one, and ETSI EN 319 122-1 clause 5.3 is why the second exists: the clause
/// puts the token's imprint over the `SignerInfo`'s `signature` field, so a token whose imprint is
/// a digest of something else is a statement about a different signature and says nothing about
/// this one's past. `None` unless the token both establishes an instant and is about this
/// signature — which, with no anchor supplied, is every document in this tree.
///
/// **`AskedAt::TheCallersInstant` is the authority's own path being asked about *now*.** The
/// reasoning `pdf_signature::timestamp::AskedAt` records for a document timestamp does not reach
/// here: there is no later token in the file that established this one, so there is nothing to ask
/// it at but the moment the question is being put.
fn signature_timestamps_instant(
    signature: &pdf_signature::signature::Signature,
    anchors: &pdf_signature::trust::TrustAnchors<'_>,
    lists: &[pdf_signature::trusted_list::TrustedList],
    material: &pdf_signature::revocation::Material<'_>,
    now: pdf_signature::x509::Instant,
) -> Option<pdf_signature::x509::Instant> {
    let cms = signature.signed_data().ok()?;
    if !pdf_signature::timestamp::signature_timestamp(&cms)?
        .ok()?
        .covers_the_signature
    {
        return None;
    }
    // §12.8.3.4.8's three cases on the timestamping unit's path (ADR 2968).
    pdf_signature::timestamp::signature_timestamp_established(
        &cms,
        anchors,
        lists,
        material,
        pdf_signature::timestamp::AskedAt::TheCallersInstant(now),
    )?
    .usable()
}

/// Where the anchors came from, said once, beside every verdict that rests on them.
///
/// **A verdict is not separable from its source and this is why the sentence is not optional.** RFC
/// 5280 section 6.1 says an anchor is believable because "it was delivered to the path processing
/// procedure by some trustworthy out-of-band procedure" — a procedure this program did not perform
/// and cannot describe. So the host describes it, `pdf_signature::trust::Supply::source` carries the
/// description, and a reader who wants to know *valid according to whom* reads it here.
///
/// The certificates a host handed over that this reader would not take are named one by one rather
/// than counted (trap 5): a person who pointed at a directory of six and got four anchors would
/// otherwise be reading a verdict computed under a store they did not supply.
fn anchors_note(
    trust: &crate::TrustPolicy,
    reading: &pdf_signature::trust::Reading<'_>,
    notes: &mut Vec<String>,
) {
    if trust.anchors.is_empty() {
        return;
    }
    notes.push(format!(
        "the certification authorities this reader will end a path at were supplied by whoever \
         started it, from {}: {} of {} could be read as certificates (RFC 5280). Nothing about \
         them was checked here — an anchor is trusted because of where it came from, which is not \
         this program's to know",
        trust.anchors.source(),
        reading.anchors.len(),
        trust.anchors.len(),
    ));
    for refusal in &reading.refused {
        notes.push(format!("{refusal}"));
    }
    if trust.acceptance == pdf_signature::verdict::Acceptance::UnknownRevocationAccepted {
        notes.push(
            "and this reader was told to accept a signature whose revocation status it could not \
             determine — what the file itself holds on it was used, and what that does not answer \
             is passed over because you said so (ISO 32000-2 §12.8.4)"
                .to_owned(),
        );
    }
    if trust.suites == pdf_signature::verdict::SuiteConstraint::PhasedOutAccepted {
        notes.push(
            "and this reader was told to call a signature valid even where ETSI TS 119 312 no \
             longer admits its cryptographic suite — each suite's assessment is still said beside \
             its signature, and the word is being given there by your instruction rather than by \
             this program"
                .to_owned(),
        );
    }
}

/// §12.8.4's document security store: what the file carries for a validation later on.
///
/// **The condition is the clause's and the sentence is a count**, which is what §12.8.4.2 makes
/// this worth saying at all: "\[a] PDF signature may not be successfully verified unless its
/// collateral validation components are preserved, e.g., certificates, CRLs, timestamp tokens,
/// revocation lists, and OCSP responses." Whether a document preserved them is a fact about the
/// document, it decides whether a signature outlives its certificate, and no other sentence in
/// this report says it.
///
/// **What it may not say is that a signature is unrevoked.** The material is read and applied
/// (ADR 1067), but RFC 5280 section 6.3.3 applies it to a *certification path*, and a path ends at
/// an anchor nobody in this tree supplies (ADR 1039). So this names what is there and what could
/// not be read, and the closing paragraph says what is still missing.
fn security_store(
    store: &pdf_signature::signature::SecurityStore,
    material: &pdf_signature::revocation::Material<'_>,
    signatures: &[pdf_signature::signature::Signature],
    notes: &mut Vec<String>,
) {
    if store.is_empty() {
        return;
    }
    notes.push(format!(
        "this document carries what is needed to check its signatures later, when the \
         certificates have expired: {} certificate(s), {} list(s) of withdrawn certificates and \
         {} answer(s) about single ones, noted for {} signature(s). {} of those lists and answers \
         could be read (ISO 32000-2 §12.8.4's document security store, §12.8.4.4's validation \
         information, RFC 5280 and RFC 6960)",
        store.certificates.len(),
        store.revocation_lists.len(),
        store.ocsp_responses.len(),
        store.validation_information.len(),
        material
            .lists
            .len()
            .saturating_add(material.responses.len()),
    ));
    // Each refusal by name rather than a count of them, for the reason `pdf_signature::revocation`
    // states: material this program could only half read is the difference between an answer about
    // a certificate and no answer at all, and which piece was lost decides which certificate.
    for refusal in &store.refused {
        notes.push(format!("{refusal}"));
    }
    for refusal in &material.refused {
        notes.push(format!(
            "one of this document's records for checking signatures is not usable: {refusal}"
        ));
    }
    // Table 262's `/TS`: "A stream containing the DER-encoded timestamp (see Internet RFC 3161 as
    // updated by Internet RFC 5816 ) that contains the date/time at which this signature VRI
    // dictionary was created." What the table says it is *for* is the sentence this reports:
    // "NOTE 1 The date/time contained in the timestamp token can be used for audit purposes."
    // Table 261's key is a digest of one signature, computed here from each signature's
    // `/Contents` (`pdf_signature::signature::vri_key`), so a VRI is attributed to the signature
    // its key names and a key naming none of them is said as such.
    let keys: Vec<String> = if store.validation_information.is_empty() {
        Vec::new()
    } else {
        signatures
            .iter()
            .map(|signature| pdf_signature::signature::vri_key(&signature.contents))
            .collect()
    };
    for vri in &store.validation_information {
        let whose = match vri.names(&keys) {
            pdf_signature::signature::VriSubject::Signature(index) => {
                format!("for {}", signature_named(signatures, index))
            }
            pdf_signature::signature::VriSubject::WrongCase(index) => {
                notes.push(format!(
                    "a note about one signature's check is filed under a name spelled otherwise \
                     than it should be, and was used all the same (ISO 32000-2: the §12.8.4.4 \
                     validation information keyed {} is keyed by the digest of {} written with \
                     letters in lower case, where Table 261 states the key in upper case)",
                    vri.signature_digest,
                    signature_named(signatures, index)
                ));
                format!("keyed {}", vri.signature_digest)
            }
            pdf_signature::signature::VriSubject::Unmatched => {
                notes.push(format!(
                    "a note about a signature's check belongs to no signature in this file, so \
                     what it is about is not known (ISO 32000-2: the §12.8.4.4 validation \
                     information keyed {} is keyed by the digest of no signature in this file, so \
                     this program cannot say whose validation it records)",
                    vri.signature_digest
                ));
                format!("keyed {}", vri.signature_digest)
            }
        };
        let Some(token) = &vri.timestamp else {
            continue;
        };
        let inner = pdf_signature::cms::signed_data(token)
            .ok()
            .as_ref()
            .map(pdf_signature::timestamp::token_of);
        notes.push(match inner {
            Some(Ok(info)) => format!(
                "the note about the check of {whose} says it was made at {}. That is the word of \
                 whoever made the note, and was not confirmed here (ISO 32000-2 §12.8.4.4, Table \
                 262's TS, a timestamp token)",
                String::from_utf8_lossy(info.gen_time_as_written)
            ),
            Some(Err(refusal)) => format!(
                "the time of one signature's check is noted in a way this program will not read \
                 (ISO 32000-2: the §12.8.4.4 validation information {whose} carries a Table 262 \
                 TS timestamp this program will not read: {refusal})"
            ),
            None => format!(
                "the time of one signature's check is noted in a way that cannot be read (ISO \
                 32000-2: the §12.8.4.4 validation information {whose} carries a Table 262 TS \
                 entry that is not an RFC 5652 SignedData)"
            ),
        });
    }
}

/// What later saves took out of the store after the document was signed, by what it was and how many
/// of each (ADR 10710).
///
/// Said of the document and not of a signature: one store serves all of them.
fn store_losses(lost: pdf_signature::signature::StoreLosses) -> Vec<String> {
    let mut said = Vec::new();
    let counted: Vec<String> = [
        (lost.certificates, "certificate(s)"),
        (
            lost.revocation_lists,
            "list(s) of revoked certificates (CRL)",
        ),
        (
            lost.ocsp_responses,
            "answer(s) about whether a certificate was revoked (OCSP)",
        ),
        (
            lost.validation_information,
            "record(s) of what a signature was checked with (VRI), whole or in part",
        ),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, what)| format!("{count} {what}"))
    .collect();
    if !counted.is_empty() {
        said.push(format!(
            "a save after this document was signed took something out of its document security store \
             (§12.8.4.3), the material its signatures are checked with: {}. A program that renews the \
             store does this honestly, putting newer material in the place of older; without it, \
             a signature may no longer be checkable. This is said and not judged: no verdict on a \
             signature rests on it",
            counted.join(", ")
        ));
    }
    if lost.current_was_cut {
        said.push(
            "this document's security store (§12.8.4.3) holds more than this program compares with \
             what earlier saves held, so whether a later save took something out of it is not known"
                .to_owned(),
        );
    }
    if lost.cut {
        said.push(
            "the security stores (§12.8.4.3) of this file's earlier saves hold more than this program \
             reads, so a later save may have taken out more of it than is said here"
                .to_owned(),
        );
    }
    said
}

/// A signature as the store's sentences name it: its place in the file's order, counted from one,
/// and who signed it ([`pdf_signature::signature::Signature::signer_name`]).
fn signature_named(signatures: &[pdf_signature::signature::Signature], index: usize) -> String {
    let place = index.saturating_add(1);
    let signature = signatures.get(index);
    if signature.is_some_and(pdf_signature::signature::Signature::is_a_time_stamp) {
        return format!("signature {place} (a time stamp)");
    }
    match signature.and_then(pdf_signature::signature::Signature::signer_name) {
        Some(who) => format!("signature {place} (by {})", who.text()),
        None => format!("signature {place} (by an unnamed signer)"),
    }
}

/// §12.8.5's document timestamps, in the order their ranges nest, and what each one covers.
///
/// **The condition is the clause's**: §12.8.5.2 says how a reader finds them — "\[t]he existence of
/// one or more document timestamps shall be determined by examining signature fields" — and
/// §12.8.5.3 says why there is more than one, which is the sentence this report exists to make
/// legible. A later token is applied "before the expiry of the certificate and/or before a
/// cryptographic attack may succeed", over everything the earlier one left, and what a person
/// wants to know is whether the stack actually holds: does the newest one cover the older ones,
/// and does it cover the material §12.8.4's store carries for them.
///
/// **What it may not say is a time.** §12.8.5.1 makes a timestamp's whole point the instant — with
/// Issue #448 (published on pdf-issues.pdfa.org, ISO approved) the sentence reads *A document
/// timestamp dictionary was added in PDF 2.0 and establishes the exact contents of the complete PDF
/// file at the time indicated in the timestamp token* — and *establishing* one needs an authority
/// somebody trusts, which is §12.8.1's third question and nobody's answer here (ADR 1039, ADR
/// 1071). So the token's `genTime` is reported as the token's own characters, the way `/M` is, and
/// the sentence after it says what is missing.
fn document_timestamps(chain: &pdf_signature::timestamp::Chain, notes: &mut Vec<String>) {
    if chain.is_empty() {
        return;
    }
    notes.push(format!(
        "this document carries {} time stamp(s) from an authority, each made over the one before \
         it (ISO 32000-2 §12.8.5, §12.8.5.3)",
        chain.links.len()
    ));
    for (index, link) in chain.links.iter().enumerate() {
        let claim = match &link.claim {
            Ok(claim) => format!(
                "states genTime {}{}",
                claim.stated,
                claim.accuracy.map_or_else(String::new, |accuracy| format!(
                    ", accurate to {} microsecond(s)",
                    accuracy.micros_total()
                ))
            ),
            Err(refusal) => format!("carries a token this reader will not read: {refusal}"),
        };
        let material_total = link
            .material_covered
            .len()
            .saturating_add(link.material_uncovered.len());
        notes.push(format!(
            "a time stamp in this document, and what it covers (ISO 32000-2: document timestamp \
             {} of {} {claim}; its byte range runs to byte {} of this file, covers {} of the \
             document's earlier signature dictionaries and {} of the {material_total} piece(s) of \
             §12.8.4 validation material, and the bytes it names {})",
            index.saturating_add(1),
            chain.links.len(),
            link.covers_to,
            link.covers.len(),
            link.material_covered.len(),
            match link.integrity {
                pdf_signature::signature::Integrity::Unchanged { .. } =>
                    "still hash to the imprint inside the token (Table 255)",
                pdf_signature::signature::Integrity::Changed { .. } =>
                    "no longer hash to the imprint inside the token, so they moved after it was applied",
                _ => "could not be hashed against the imprint inside the token",
            }
        ));
    }
    // Each refusal by name, for the reason the store's refusals are named one function up: which
    // piece a chain fails to protect decides what a person can conclude about which signature.
    for refusal in &chain.refused {
        notes.push(format!("{refusal}"));
    }
    // **And whether any of those claims is an instant.** §12.8.5.2's authority is a *trusted* one,
    // so the four steps ADR 1071 states end at an anchor — and which of the two sentences below is
    // true of this run is decided by whether a host named one.
    notes.push(match chain.outermost().map(|link| &link.time) {
        Some(time @ pdf_signature::timestamp::Time::Established { .. })
            if time.usable().is_none() =>
        {
            "the outermost of those timestamps reads and verifies, and its time cannot be used: a \
             certificate on its authority's certification path is revoked for a compromised key, \
             for no stated reason, or since before that time (§12.8.3.4.8)"
                .to_owned()
        }
        Some(pdf_signature::timestamp::Time::Established { at, through, .. }) => format!(
            "the outermost of those timestamps establishes an instant: its authority's \
             certification path reaches {}, its token's signature verifies, and the token's \
             contents are bound to that signature (§12.8.5.2, RFC 3161). The instant is {}. What \
             it establishes is the state of the file at that moment and nothing about what the \
             file says",
            authority_words(through),
            moment(*at)
        ),
        outermost => {
            let which = if chain.links.iter().any(|link| link.time.usable().is_some()) {
                "the outermost of those timestamps does not tell"
            } else {
                "none of those timestamps tells"
            };
            format!(
                "{which} this program *when* the document was in that state. The time is the word \
                 of an authority, and whether that authority is to be believed was asked: {}. So \
                 the time is a claim of the file, and nothing here says otherwise (ISO 32000-2 \
                 §12.8.5.2's trusted timestamp authority, §12.8.1's third question)",
                not_established(outermost)
            )
        }
    });
}

/// Where the outermost document timestamp stopped short of an instant, as one sentence: the step
/// of [`pdf_signature::timestamp::established`] that did not hold.
fn not_established(time: Option<&pdf_signature::timestamp::Time>) -> String {
    use pdf_signature::timestamp::{Time, Unestablished};
    use pdf_signature::trust::Trust;
    use pdf_signature::verdict::Reservation;
    let Some(Time::Unknown(why)) = time else {
        return "This program did not establish it".to_owned();
    };
    match why {
        Unestablished::AuthorityNotEstablished(Trust::NoAnchorSupplied) => {
            "This program verifies the token's own signature and builds the authority's \
             certification path, and stops where that path would end: nobody has named a \
             certification authority to end it at"
                .to_owned()
        }
        Unestablished::AuthorityNotEstablished(trust) => format!(
            "The token's own signature verifies, and the time-stamping authority is not one that \
             the authorities or trusted lists named to this program vouch for: {}",
            match trust {
                Trust::NoPathToAnyAnchor { examined } => format!(
                    "no certification path from its certificate reaches any of them ({examined} \
                     certificate(s) examined)"
                ),
                other => Reservation::of_path(other).to_string(),
            }
        ),
        Unestablished::TokenUnreadable(refusal) => {
            format!("Its token could not be read: {refusal}")
        }
        Unestablished::ContentNotBoundToTheSignature => {
            "What its authority signed is not the time the token states (RFC 5652 section 5.6)"
                .to_owned()
        }
        Unestablished::NoMessageDigestAttribute => {
            "Its token does not bind the time it states to its signature: the message-digest \
             attribute is not there (RFC 5652 section 11.2)"
                .to_owned()
        }
        Unestablished::SignatureNotVerified(_) => {
            "Its token's own signature was not found to verify under its authority's key".to_owned()
        }
        _ => "This program did not establish it".to_owned(),
    }
}

/// An instant in a sentence: the count a certificate's arithmetic is done in, and the date and
/// time of day it is.
fn moment(at: pdf_signature::x509::Instant) -> String {
    format!(
        "{} seconds after the epoch ({})",
        at.unix_seconds(),
        pdf_signature::policy_rules::duration::utc(at)
    )
}

/// Whose anchor a token's authority's path ended at, as a phrase.
fn authority_words(through: &pdf_signature::timestamp::Authority) -> String {
    match through {
        pdf_signature::timestamp::Authority::Listed(listed) => format!(
            "the time-stamping service \"{}\" of \"{}\", which the trusted list of {} (sequence \
             number {}) publishes as a service of type {} (ETSI TS 119 615 clause 4.3){}",
            listed.service,
            listed.provider,
            listed.territory,
            listed.sequence_number,
            listed.service_type,
            if listed.authentication
                == pdf_signature::trusted_list::Authentication::VouchedForByTheHost
            {
                ", a list believed because the host that supplied it vouched for it"
            } else {
                ""
            }
        ),
        pdf_signature::timestamp::Authority::ReadersAnchor => "an anchor you supplied".to_owned(),
    }
}

/// Every signature dictionary the document holds, from both places §12.8.1 puts one.
///
/// §12.8.1 puts a usage rights signature's dictionary in the permissions dictionary "(not from a
/// signature field)", so the field walk cannot reach one and three corpus documents carry nothing
/// else. A certification signature is normally in both and is said once. A usage rights
/// signature is looked for in every revision's `/Perms`, because an update that drops the entry
/// leaves the signature in the revision it signed and nowhere else (ADR 4063), and for the same
/// reason every other one is looked for in every revision's form and `/DocMDP`: those the current
/// file names nowhere stand last (ADR 10384).
pub(crate) fn every_signature(
    permissions: &pdf_signature::signature::Permissions,
    earlier: &OnceLock<EarlierSignatures>,
    document: &Document,
) -> Vec<pdf_signature::signature::Signature> {
    let earlier = earlier.get_or_init(|| earlier_signatures(document));
    let usage_rights = every_usage_rights_signature(earlier, document);
    signatures_with(permissions, &usage_rights, earlier, document)
}

/// Every revision's `/UR3` signature: those the cross-reference chain leads to, then those of `earlier`
/// revisions it does not.
fn every_usage_rights_signature(
    earlier: &EarlierSignatures,
    document: &Document,
) -> Vec<pdf_signature::signature::Signature> {
    let mut found = pdf_signature::signature::usage_rights_signatures(document);
    for hidden in &earlier.usage_rights {
        if !found
            .iter()
            .any(|kept| kept.is_the_same_signature_as(hidden))
        {
            found.push(hidden.clone());
        }
    }
    found
}

/// [`every_signature`], with what the earlier revisions name already read.
fn signatures_with(
    permissions: &pdf_signature::signature::Permissions,
    usage_rights: &[pdf_signature::signature::Signature],
    earlier: &EarlierSignatures,
    document: &Document,
) -> Vec<pdf_signature::signature::Signature> {
    let mut signatures = pdf_signature::signature::signatures(document);
    for extra in usage_rights
        .iter()
        .cloned()
        .chain(permissions.doc_mdp_signature.clone())
    {
        if !signatures
            .iter()
            .any(|listed| listed.is_the_same_signature_as(&extra))
        {
            signatures.push(extra);
        }
    }
    // One that is a usage rights signature as well is among those above.
    signatures.extend(earlier.signatures.iter().cloned());
    signatures
}

/// What a signature's `/ByteRange` leaves out, and where it stops.
///
/// Separated from [`about_one`] because these two readings of §12.8.1 are one sentence of the
/// standard and grow together; the report they build is the same list.
#[expect(
    clippy::match_same_arms,
    reason = "the two empty arms are different claims and each carries its own reason: the \
first is the clause satisfied and nothing to report, the last is a malformed range the \
`Coverage::Malformed` arm has already reported in words a person can act on. Merging them \
would delete that distinction"
)]
fn range_notes(
    signature: &pdf_signature::signature::Signature,
    document: &Document,
    notes: &mut Vec<String>,
) {
    // **What the range leaves *out*, which the match above cannot see.** `Coverage` is
    // arithmetic over the pairs; §12.8.1 and Table 255 also say what may sit in the region
    // between two of them — "the signature value itself (the Contents entry)" — and a region
    // holding anything else is unsigned content the reader parses. Said out loud because
    // every other sentence in this report stays green on such a file: the pairs cover it, the
    // digest matches, the signature verifies.
    match signature.excluded(document.bytes()) {
        pdf_signature::signature::Excluded::TheSignatureValue => {}
        // §12.8.3.3.1: the value "shall fit precisely in the space between the ranges
        // specified by ByteRange", and here it does not — the digits are in the hole and a
        // delimiter is under the digest. Nothing is hidden, so the sentence says what the
        // file did rather than warning about it.
        pdf_signature::signature::Excluded::TheDigitsOfTheSignatureValue => {
            notes.push(
                "that signature leaves two brackets around its own value out of what it covers, \
                 which changes nothing: no part of this file is left unsigned by it (ISO 32000-2 \
                 §12.8.3.3.1: its /ByteRange leaves out the digits without the angle brackets \
                 around them)"
                    .to_owned(),
            );
        }
        pdf_signature::signature::Excluded::NotTheSignatureValue { at, length } => {
            notes.push(format!(
                "that signature leaves {length} bytes of this file out that are not its own, so \
                 somebody could change them without the signature noticing (ISO 32000-2 §12.8.1: \
                 at offset {at}; only the /Contents entry is excluded)"
            ));
        }
        pdf_signature::signature::Excluded::MoreThanOneRegion { regions } => {
            notes.push(format!(
                "that signature leaves {regions} separate parts of this file out, so somebody \
                 could change them without the signature noticing (ISO 32000-2 §12.8.1 excludes \
                 the /Contents entry and nothing else)"
            ));
        }
        pdf_signature::signature::Excluded::Nothing => {
            notes.push(
                "that signature says it covers its own value, which cannot be (ISO 32000-2 \
                 §12.8.1 excludes the /Contents entry: its /ByteRange leaves nothing out)"
                    .to_owned(),
            );
        }
        // The range does not describe this file, which the `Coverage::Malformed` arm above
        // has already said in the words a person can act on.
        pdf_signature::signature::Excluded::RangeNotInThisFile
        | pdf_signature::signature::Excluded::RangeNotReadable => {}
    }
    // §12.8.1's other end of the same sentence: the range runs "to the end of the \"%%EOF\"
    // comment, possibly followed by an optional EOL marker, terminating the incremental
    // update that adds the digital signature dictionary". A range stopping anywhere else has
    // signed a prefix of a revision rather than a revision.
    if signature.signed_end(document.bytes()) == pdf_signature::signature::SignedEnd::Elsewhere {
        notes.push(
            "that signature stops in the middle of a saved version of the file, so it speaks for a \
             part of that version and not for all of it (ISO 32000-2 §12.8.1: the signed bytes do \
             not stop at an %%EOF marker)"
                .to_owned(),
        );
    }
}

/// What one signature says, what it covers, and whether the bytes under it moved: §12.8's
/// sentences about one signature in the order a reader meets them, each family in its own
/// function with the clauses it rests on beside it.
fn about_one(
    signature: &pdf_signature::signature::Signature,
    document: &Document,
    length: u64,
    asked: &Asked<'_>,
    notes: &mut Vec<String>,
    fetchable: &mut Fetchable,
) -> Checked {
    signer_note(signature, notes);
    coverage_note(signature, document, length, notes);
    range_notes(signature, document, notes);
    indirect_values_note(signature, notes);
    let checked = verdicts(signature, document, asked, notes);
    reference_dictionary_notes(signature, notes);
    // §12.8.3.4's rules on a PAdES signature that need no certificate to check. Silent for
    // every other `/SubFilter`, which is §12.8.3.4.1's own scope.
    if let Ok(cms) = signature.signed_data() {
        carried_attribute_notes(&cms, notes);
        for departure in signature.pades_departures(&cms, document.bytes()) {
            notes.push(pades_departure_note(departure));
        }
        pades_profile_note(signature, &cms, notes);
        signature_policy(signature, &cms, asked, notes, fetchable);
        signing_certificate_notes(&cms, notes);
    }
    checked
}

/// Who signed, why and when, and whether it is a certification signature.
///
/// Name and time are the signature's own where it states them, and Table 255's `/Name` and `/M`
/// only where it does not (ADR 11111); the sentence says which of the two it is. A time stamp
/// (§12.8.5) is an authority's word about a moment, so it is introduced as that and never as
/// somebody's signature.
fn signer_note(signature: &pdf_signature::signature::Signature, notes: &mut Vec<String>) {
    use pdf_signature::signature::SignerName;
    if signature.is_a_time_stamp() {
        notes.push(
            "this document carries a time stamp (§12.8.5), which is an authority's word about when \
             the document existed and nobody's signature under what it says"
                .to_owned(),
        );
        return;
    }
    let name = signature.signer_name();
    let who = match &name {
        Some(SignerName::Certificate(name)) => {
            format!("{name} (the name in the signer's certificate, which the file carries)")
        }
        Some(SignerName::Dictionary(name)) => {
            format!("{name} (the name typed into the file, which no certificate here bears out)")
        }
        None => "an unnamed signer".to_owned(),
    };
    let why = signature
        .reason
        .as_deref()
        .map_or_else(String::new, |reason| format!(", reason: {reason}"));
    // §7.9.4's date where the producer wrote a conforming one, and the file's own bytes
    // where it did not — 2.0% of the corpus's dates are the second, and showing nothing
    // there would hide a value a person can read perfectly well.
    let when = match (signature.signing_time(), signature.signed_at.as_deref()) {
        (Some(at), _) => format!(
            ", at {} by the signer's own clock",
            pdf_signature::policy_rules::duration::utc(at)
        ),
        (None, Some(stated)) => match signature.signed_at_date() {
            Some(date) => format!(", at {date} as the file states it"),
            None => format!(", at {stated} as the file states it (ISO 32000-2 §7.9.4: not a date)"),
        },
        (None, None) => String::new(),
    };
    notes.push(format!(
        "this document is signed by {who}{why}{when}{}",
        if signature.certification {
            " (a certification signature)"
        } else {
            ""
        }
    ));
    if let Some(SignerName::Certificate(certified)) = &name
        && let Some(stated) = signature.stated_name()
        && stated.trim() != certified.trim()
    {
        notes.push(format!(
            "the file calls that signer \"{stated}\", and the certificate says \"{certified}\": \
             the first is whatever was typed there, and the certificate's is the one to go by \
             (ISO 32000-2 Table 255's /Name)"
        ));
    }
}

/// How much of the file the signature's `/ByteRange` covers (§12.8.1, Table 255).
fn coverage_note(
    signature: &pdf_signature::signature::Signature,
    document: &Document,
    length: u64,
    notes: &mut Vec<String>,
) {
    match signature.coverage(length) {
        pdf_signature::signature::Coverage::WholeFile => {}
        // **An uncovered tail is §12.8.1's ordinary case, and the `shall` is about where the
        // range stops.** §12.8.1's NOTE 1 makes the tail an incremental update appended after
        // signing, and its multiple-signature sentence says what "the entire PDF file" is
        // once there are several revisions: the bytes up to the `%%EOF` "terminating the
        // incremental update that adds the digital signature dictionary". §12.8.4.3 even
        // requires such a tail for a DSS. So for the dictionaries Table 255 holds to the whole
        // file (`Signature::must_cover_whole_file`), the tail is a departure only where the
        // range does not stop at an end-of-file marker (`Signature::covers_its_revision`,
        // ADR 3230). Whether it stops the word is `verdict::Binding`'s, which the verdict
        // below reads (ADR 3937).
        pdf_signature::signature::Coverage::Unsigned { tail } => {
            if signature.must_cover_whole_file() && !signature.covers_its_revision(document.bytes())
            {
                // exact words: said only inside the brackets that state a source.
                let held_by = if signature.timestamp {
                    "a document timestamp's".to_owned()
                } else {
                    format!(
                        "/SubFilter {}'s",
                        signature.sub_filter.as_deref().unwrap_or("")
                    )
                };
                notes.push(format!(
                    "{tail} bytes at the end of this file are not covered by that signature, and \
                     it should cover the file to its end (ISO 32000-2 Table 255 requires \
                     {held_by} signed range to cover the entire file, which §12.8.1 reads as up \
                     to the %%EOF ending the update that added it; this one breaks that \
                     requirement)"
                ));
            } else {
                notes.push(format!(
                    "{tail} bytes were appended after that signature and are not covered by it"
                ));
            }
        }
        pdf_signature::signature::Coverage::Malformed => {
            notes.push(
                "what that signature says it covers does not fit this file (ISO 32000-2 \
                 §12.8.1's /ByteRange)"
                    .to_owned(),
            );
        }
    }
}

/// The values of a signature dictionary with a byte range digest that are written indirectly
/// (§12.8.1).
fn indirect_values_note(signature: &pdf_signature::signature::Signature, notes: &mut Vec<String>) {
    // §12.8.1: "When a byte range digest is present, all values in the signature dictionary
    // shall be direct objects." The condition is the clause's — a dictionary with no
    // `/ByteRange` states no byte range digest — and the entries are named rather than
    // counted, because which one was written indirectly is what decides whether it matters.
    if !signature.byte_range.is_empty() && !signature.indirect_values.is_empty() {
        notes.push(format!(
            "that signature keeps some of its own details where a later save can change them \
             without the signature noticing (ISO 32000-2: that signature writes {} as indirect \
             references, and §12.8.1 requires every value in a signature dictionary carrying a \
             byte range digest to be a direct object — an indirect one can be redefined by a \
             later update without moving a signed byte)",
            signature.indirect_values.join(", ")
        ));
    }
}

/// What the signature reference dictionary asks of whoever validates: Table 255's `/V` and
/// Table 256's `/DigestMethod`.
fn reference_dictionary_notes(
    signature: &pdf_signature::signature::Signature,
    notes: &mut Vec<String>,
) {
    // **Table 255's `/V` is the file saying which part of the validation matters**, and it is
    // the one sentence of that entry addressed to whoever validates: "[t]he value is 1 if the
    // Reference dictionary shall be considered critical to the validation of the signature"
    // (§12.8.1). §12.8.2.2.2's and §12.8.2.3's second step is taken (ADR 1104) and
    // `modifications` is where a reader is
    // told what it came to — so what this sentence says is that the file asked for that answer
    // to count, and where it does. The condition is the entry's own and nothing is added to it
    // (trap 11); `/V` absent is the table's default 0.
    if signature.reference_is_critical() {
        notes.push(
            "that signature asks that its rules about later changes are taken seriously; what \
             came of them is said below (ISO 32000-2: that signature states /V 1, so this file \
             requires its signature reference dictionary to be considered critical to validating \
             it (Table 255) — what the transform method's own second step came to is said \
             separately below)"
                .to_owned(),
        );
    }
    // **Table 256's `/DigestMethod` is the other entry of that family a reader is owed**, and
    // it names the function rather than the fact: "[a] name identifying the algorithm that
    // shall be used when computing the digest if not specified in the certificate". The digest
    // it parameterises is §12.8.2's modification analysis and not the byte range digest, and
    // this program's comparison of the two revisions digests nothing: ADR 1043 section 2
    // settles an object's identity from where both cross-reference tables place it, on the byte
    // range digest's own warrant. So a file that states one has named a function that answers
    // a question already answered — worth a sentence for the reason `/V 1` is, and for no
    // other. Two
    // conditions, both the entry's own and neither added to (trap 11): a name outside the six
    // the table admits is the file departing from its value list, and a name inside them is
    // the file parameterising a comparison that is not made. A dictionary stating no
    // `/DigestMethod` says nothing, which Errata Collection 3's issue #117 makes conforming.
    let outside: Vec<&str> = signature
        .reference_digests
        .iter()
        .filter_map(|digest| match digest {
            ReferenceDigest::NotInTheTable(name) => Some(name.as_str()),
            ReferenceDigest::Stated(_) | ReferenceDigest::Absent => None,
        })
        .collect();
    if !outside.is_empty() {
        notes.push(format!(
            "that signature names a method of checking that is not one of those allowed (ISO \
             32000-2: that signature's reference dictionary names {} as its /DigestMethod, which \
             is not among the six Table 256 admits — MD5, SHA1, SHA256, SHA384, SHA512 and \
             RIPEMD160 — so the file has not said which function its modification analysis is \
             computed under)",
            outside.join(", ")
        ));
    }
    let mut stated: Vec<String> = signature
        .reference_digests
        .iter()
        .filter_map(|digest| match digest {
            ReferenceDigest::Stated(digest) => Some(format!("{digest:?}")),
            ReferenceDigest::NotInTheTable(_) | ReferenceDigest::Absent => None,
        })
        .collect();
    stated.dedup();
    if !stated.is_empty() {
        notes.push(format!(
            "that signature names how changes are to be compared, and this program compares them \
             in its own way (ISO 32000-2: that signature's reference dictionary states \
             /DigestMethod {}, which Table 256 makes the algorithm for computing the digest of \
             its transform method's modification analysis — and this program's comparison places \
             objects rather than digesting them, so the name is read and said rather than acted \
             on)",
            stated.join(", ")
        ));
    }
}

/// The two unsigned attributes a signature carries for later validation and this program reads:
/// §12.8.3.3.2's revocation information and §12.8.3.3.1's signature timestamp.
fn carried_attribute_notes(cms: &pdf_signature::cms::SignedData<'_>, notes: &mut Vec<String>) {
    // §12.8.3.3.2's revocation information, whose object identifier the clause prints
    // itself. Its presence is the fact this program can state: the CRLs and OCSP
    // responses inside it are what a *validator* would use, and using them is question
    // three.
    //
    // **The witnesses are counted, not named here**: `issue17069.pdf`, `issue6127.pdf`
    // and `xfa_filled_imm1344e.pdf` carry the attribute in `doc/pdf.js`, and
    // `examples/signature_algorithm_census` counts and names them, so the number is not
    // written down here or in §12.8.3.3.2's ledger row.
    //
    // **And three is a count of `doc/pdf.js` alone** (ADR 0758): the same census over
    // every document this tree holds finds the attribute on hundreds of signature values
    // in hundreds of documents, nearly all of them in the crawl. Its presence is
    // therefore ordinary rather than rare, which changes nothing this code does — the
    // note fires on the attribute and not on a population — and everything about what a
    // round may conclude from the three names above.
    if cms.has_signed_attribute(pdf_signature::cms::ADBE_REVOCATION_INFO_ARCHIVAL) {
        // **What is inside the attribute is read** (ADR 1067), because §12.8.3.3.2 prints
        // the grammar rather than
        // pointing at a document this tree does not hold: `RevocationInfoArchival` with
        // its `crl [0]` and `ocsp [1]` members. So the sentence now says how much material
        // there is, and still says the one thing that has not changed — no certificate
        // here is trusted by anybody, because nothing has named an anchor (ADR 1039).
        let archived = pdf_signature::revocation::archived(cms);
        notes.push(format!(
            "that signature carries revocation information with it (§12.8.3.3.2's \
             adbe-revocationInfoArchival attribute): {} certificate revocation list(s) \
             and {} OCSP response(s) this program reads, and {} piece(s) it would not \
             take. It makes no trust decision about any certificate",
            archived.lists.len(),
            archived.responses.len(),
            archived.refused.len(),
        ));
    }
    // §12.8.3.3.1's *other* timestamp, and the one a reader can check without a
    // certificate: RFC 3161 Appendix A puts the imprint over "the value of signature
    // field within SignerInfo", which is a digest this program already has the input to.
    // Whether the authority is anybody is the same third question as everywhere else.
    if let Some(stamped) = pdf_signature::timestamp::signature_timestamp(cms) {
        notes.push(match stamped {
            Ok(stamp) => format!(
                "that signature carries a timestamp of its own, of {}, made {} (ISO 32000-2 \
                 §12.8.3.3.1's unsigned signature timestamp attribute, RFC 3161 Appendix A: the \
                 genTime it states, and the imprint inside it {} the digest of this signature's \
                 own bytes). Whether the authority that issued it is one to believe is the same \
                 unanswered question as above",
                stamp.claim.stated,
                if stamp.covers_the_signature {
                    "for this signature"
                } else {
                    "for something other than this signature"
                },
                if stamp.covers_the_signature {
                    "is"
                } else {
                    "is not"
                }
            ),
            Err(refusal) => format!(
                "that signature carries a time stamp this program could not read (ISO 32000-2: \
                 that signature states §12.8.3.3.1's signature timestamp attribute and this \
                 program will not read what is in it: {refusal})"
            ),
        });
    }
}

/// One way a `/SubFilter /ETSI.CAdES.detached` signature departs from §12.8.3.4's rules, as the
/// sentence that names the rule.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per departure, each a sentence naming its rule: a list of cases, kept \
              exhaustive so that a new departure fails to compile until its sentence is written \
              (ADR 8767)"
)]
fn pades_departure_note(departure: PadesDeparture) -> String {
    // The one departure that names an attribute rather than a rule, worded before the
    // match so that every arm of it can be a sentence rather than a `Cow`.
    // exact words: said only inside the brackets that state a source.
    let repeated = match departure {
        PadesDeparture::AttributeStatedMoreThanOnce(attribute) => format!(
            "ETSI EN 319 122-2 Table 1, which §12.8.3.4.4's two profiles are defined \
             against, admits at most one {} attribute, and this signature states more",
            attribute.name()
        ),
        // The other departure that names something rather than a rule: which of ITU-T
        // X.690's distinguished encoding rules the value breaks, worded here for the
        // same reason.
        PadesDeparture::ValueNotDerEncoded(rule) => format!(
            "§12.8.3.4.2 requires the value of /Contents to be a DER-encoded CMS \
             SignedData object, and this one is not — {rule}"
        ),
        _ => String::new(),
    };
    format!(
        "that signature breaks a rule of the form it claims to have, so another program may \
         refuse it (ISO 32000-2: that signature states /SubFilter /ETSI.CAdES.detached, and {})",
        // exact words: said only inside the brackets that state a source.
        match departure {
            PadesDeparture::RangeDoesNotCoverTheFile =>
                "§12.8.3.4.2 requires its /ByteRange to cover the entire file",
            PadesDeparture::CertEntryPresent =>
                "§12.8.3.4.2 says its dictionary shall not contain a /Cert entry",
            PadesDeparture::BothSigningTimesStated =>
                "§12.8.3.4.2 permits either its /M or a signing-time attribute, not both",
            PadesDeparture::NoContentTypeAttribute =>
                "§12.8.3.4.3 (a) requires a content-type signed attribute, and it \
                 states none",
            PadesDeparture::ContentTypeIsNotData =>
                "§12.8.3.4.3 (a) requires its content-type to be id-data",
            PadesDeparture::NotExactlyOneSigner =>
                "§12.8.3.4.3 (d) requires exactly one SignerInfo",
            PadesDeparture::NoMessageDigest =>
                "§12.8.3.4.3 (e) requires a message-digest attribute",
            PadesDeparture::NoSigningCertificateAttribute =>
                "§12.8.3.4.3 (f) requires a signing-certificate or \
                 signing-certificate-v2 signed attribute, and it states neither",
            PadesDeparture::SignerLocationAndLocationEntry =>
                "§12.8.3.4.3 (h) says a signature stating a signer-location attribute \
                 shall not also state a /Location entry",
            PadesDeparture::CounterSignature =>
                "§12.8.3.4.3 (i) says a counter-signature attribute shall not be used",
            PadesDeparture::ContentReference =>
                "§12.8.3.4.3 (i) says a content-reference attribute shall not be used",
            PadesDeparture::ContentIdentifier =>
                "§12.8.3.4.3 (i) says a content-identifier attribute shall not be used",
            PadesDeparture::ContentHints =>
                "§12.8.3.4.3 (i) says a content-hints attribute shall not be used",
            // (b), (c) and (j) each state their rule by naming a clause of ETSI
            // EN 319 122-1 and stating nothing themselves, so every sentence below
            // names both documents: the one that placed the requirement on a PDF, and
            // the one that says what the requirement is.
            PadesDeparture::SignatureTimestampIsSigned =>
                "§12.8.3.4.3 (b) hands its signature timestamp to ETSI EN 319 122-1 \
                 clause 5.3, which makes that attribute an unsigned one, and this \
                 signature states it among its signed attributes",
            PadesDeparture::SignatureTimestampNotOneValue =>
                "§12.8.3.4.3 (b)'s ETSI EN 319 122-1 clause 5.3 gives its signature \
                 timestamp attribute exactly one AttributeValue, and this one holds a \
                 different number",
            PadesDeparture::SignatureTimestampNotOverTheSignature =>
                "§12.8.3.4.3 (b)'s ETSI EN 319 122-1 clause 5.3 puts the token's \
                 imprint over the SignerInfo's signature field, and this token's \
                 imprint is a digest of something else",
            PadesDeparture::SignerLocationIsUnsigned =>
                "§12.8.3.4.3 (h) hands signer-location to ETSI EN 319 122-1 clause \
                 5.2.5, which makes that attribute a signed one, and this signature \
                 states it among its unsigned attributes",
            PadesDeparture::SignerLocationNotOneValue =>
                "§12.8.3.4.3 (h)'s ETSI EN 319 122-1 clause 5.2.5 gives signer-location \
                 exactly one AttributeValue, and this one holds a different number",
            PadesDeparture::SignerLocationEmpty =>
                "§12.8.3.4.3 (h)'s ETSI EN 319 122-1 clause 5.2.5 requires a \
                 signer-location to name a country, a locality or a postal address, \
                 and this one names none of the three",
            PadesDeparture::ContentTimestampIsUnsigned =>
                "§12.8.3.4.3 (c) hands its content timestamp to ETSI EN 319 122-1 \
                 clause 5.2.8, which makes that attribute a signed one, and this \
                 signature states it among its unsigned attributes",
            PadesDeparture::ContentTimestampNotOneValue =>
                "§12.8.3.4.3 (c)'s ETSI EN 319 122-1 clause 5.2.8 gives its content \
                 timestamp attribute exactly one AttributeValue, and this one holds a \
                 different number",
            PadesDeparture::ContentTimestampNotOverTheSignedBytes =>
                "§12.8.3.4.3 (c)'s ETSI EN 319 122-1 clause 5.2.8 puts the token's \
                 imprint over the external data of a detached signature, which here \
                 is what /ByteRange covers, and this token's imprint is a digest of \
                 something else",
            PadesDeparture::ContentTimestampUnreadable =>
                "that signature states §12.8.3.4.3 (c)'s content timestamp attribute \
                 and this program will not read what is in it, so ETSI EN 319 122-1 \
                 clause 5.2.8's imprint rule was not applied to it",
            PadesDeparture::SignerAttributesIsUnsigned =>
                "§12.8.3.4.3 (j) hands signer-attributes-v2 to ETSI EN 319 122-1 \
                 clause 5.2.6.1, which makes that attribute a signed one, and this \
                 signature states it among its unsigned attributes",
            PadesDeparture::SignerAttributesNotOneValue =>
                "§12.8.3.4.3 (j)'s ETSI EN 319 122-1 clause 5.2.6.1 gives \
                 signer-attributes-v2 exactly one AttributeValue, and this one holds \
                 a different number",
            PadesDeparture::SignerAttributesEmpty =>
                "§12.8.3.4.3 (j)'s ETSI EN 319 122-1 clause 5.2.6.1 forbids an empty \
                 signer-attributes-v2, and this one states no attribute at all",
            PadesDeparture::CommitmentTypeAndReason =>
                "§12.8.3.4.4 says that where a commitment-type-indication attribute \
                 is present a /Reason entry shall not be used, and this signature \
                 states both",
            PadesDeparture::BothSigningCertificateAttributes =>
                "ETSI EN 319 122-2 Table 1, which §12.8.3.4.4's two profiles are \
                 defined against, admits one of §12.8.3.4.3 (f)'s two attributes, and \
                 this signature states both",
            PadesDeparture::PolicyStoreWithoutPolicyDigest =>
                "ETSI EN 319 122-2 Table 1's requirement (c) admits a \
                 signature-policy-store only beside a signature-policy-identifier \
                 carrying the policy document's digest, and this signature has none",
            PadesDeparture::SignaturePolicyImplied =>
                "ETSI EN 319 122-1 clause 5.2.9.1 forbids the signaturePolicyImplied \
                 alternative, and this signature's signature-policy-identifier is it",
            PadesDeparture::SignaturePolicyIdentifierIsUnsigned =>
                "§12.8.3.4.4 requires a signature-policy-identifier as a signed \
                 attribute, and this signature states it among its unsigned ones",
            PadesDeparture::SigningCertificateV2StatesSha1 =>
                "ETSI EN 319 122-2 Table 1's requirement (a) reserves SHA-1 for the \
                 signing-certificate attribute, and this signature's \
                 signing-certificate-v2 states it",
            PadesDeparture::AttributeStatedMoreThanOnce(_)
            | PadesDeparture::ValueNotDerEncoded(_) => repeated.as_str(),
        }
    )
}

/// Which of §12.8.3.4.4's two profiles the signature presents itself as.
fn pades_profile_note(
    signature: &pdf_signature::signature::Signature,
    cms: &pdf_signature::cms::SignedData<'_>,
    notes: &mut Vec<String>,
) {
    // §12.8.3.4.4's profiles, said whether or not anything departs from them: which of the
    // two a signature follows decides which of ETSI EN 319 122-2 Table 1's columns its
    // attributes were read against, and a reader of the departures above needs to know
    // which column that was.
    if let Some(profile) = signature.pades_profile(cms) {
        notes.push(format!(
            "that signature is made by the European rules for signatures in PDF files (ISO \
             32000-2: that signature presents itself as §12.8.3.4.4's {}, because it states {} \
             signature-policy-identifier among its signed attributes)",
            match profile {
                PadesProfile::BasicElectronicSignature => "PAdES-E-BES profile",
                PadesProfile::ExplicitPolicyElectronicSignature => "PAdES-E-EPES profile",
                _ => "profile this build has no name for",
            },
            match profile {
                PadesProfile::ExplicitPolicyElectronicSignature => "a",
                _ => "no",
            }
        ));
    }
}

/// What each signing-certificate attribute the signature states came to (§12.8.3.4.5 (a)).
fn signing_certificate_notes(cms: &pdf_signature::cms::SignedData<'_>, notes: &mut Vec<String>) {
    // §12.8.3.4.5 (a)'s first sentence, said whether or not the signature verifies and
    // whatever the `/SubFilter` is: RFC 5035 section 5.4.1 puts the same rule on any CMS
    // object carrying the attribute, and `Signature::authenticity` already refuses on a
    // mismatch. What this adds is the *positive* half, which the verdict above cannot
    // carry — that the signer signed a statement about which certificate it used and this
    // is that certificate — and the two refusals, which say the comparison was not made.
    for binding in pdf_signature::signature::signing_certificate_bindings(cms) {
        let attribute = binding.version().attribute_name();
        notes.push(match binding {
            SigningCertificateBinding::Matches { .. } => format!(
                "that signature's {attribute} attribute names the certificate it was \
                 checked under (§12.8.3.4.5 (a)); who issued that certificate, and \
                 whether anyone should trust it, is the question this program does not \
                 answer"
            ),
            SigningCertificateBinding::Differs { .. } => format!(
                "that signature is not valid: it names another certificate than the one it \
                 carries (ISO 32000-2: that signature's {attribute} attribute names a different \
                 certificate from the one it carries, which §12.8.3.4.5 (a) says makes it invalid)"
            ),
            SigningCertificateBinding::Unreadable { ref error, .. } => format!(
                "whether that signature carries the certificate it names could not be checked \
                 (ISO 32000-2: that signature states a {attribute} attribute this program could \
                 not read ({error}), so §12.8.3.4.5 (a)'s comparison was not made)"
            ),
            SigningCertificateBinding::CertificateNotDer { .. } => format!(
                "whether that signature carries the certificate it names could not be checked \
                 (ISO 32000-2: that signature states a {attribute} attribute and its certificate \
                 is not written in DER, so §12.8.3.4.5 (a)'s comparison was not made)"
            ),
            SigningCertificateBinding::NoSignerCertificate { .. } => format!(
                "whether that signature carries the certificate it names could not be checked \
                 (ISO 32000-2: that signature states a {attribute} attribute and carries no \
                 certificate answering to its signer, so §12.8.3.4.5 (a)'s comparison was not \
                 made)"
            ),
        });
    }
}

/// The signature policy a signer committed to, said to the person reading the document.
///
/// §12.8.3.4.4 requires a signature-policy-identifier as a signed attribute and hands the rules
/// for it to ETSI EN 319 122-1 clause 5.2.9, whose text this project cites by clause and never
/// reproduces (ADR 1085). [`pdf_signature::policy`] reads what those clauses define; this is the
/// half a reader is owed, and it is three sentences rather than one. **Which** policy: the
/// identifier names one particular version of a set of rules, and it is the whole of what can be
/// said about which rules were agreed. **Whether this file carries that policy**: clause 5.2.10's
/// store may hold the document itself, and the digest beside the identifier is what binds the two
/// — decisive when it agrees, and not an alteration when it does not, because the digest's input
/// depends on the specification the policy is written under. **The notice**: clause 5.2.9.2 lets
/// a signer attach a notice meant to be shown whenever the signature is validated, and a notice
/// nobody displays is a requirement unmet rather than an attribute unread.
///
/// What is *not* here is enforcement of the policy's own constraints, which §12.8.3.4.4 also
/// requires: a constraint lives inside the policy document, in a syntax whichever specification
/// the signature itself names defines, so the block is one file at a time and the sentence below
/// names the specification that file pointed at. ADR 1219.
fn signature_policy(
    signature: &pdf_signature::signature::Signature,
    cms: &pdf_signature::cms::SignedData<'_>,
    asked: &Asked<'_>,
    notes: &mut Vec<String>,
    fetchable: &mut Fetchable,
) {
    use pdf_signature::policy::Binding;

    let policy = match signature.signature_policy(cms) {
        Ok(Some(policy)) => policy,
        // §12.8.3.4.4's basic profile: a signature under no explicit policy owes this nothing.
        Ok(None) => return,
        Err(refusal) => {
            notes.push(format!(
                "the rules that signature was made under are named in a way this program could \
                 not read (ISO 32000-2: that signature states §12.8.3.4.4's \
                 signature-policy-identifier and this program will not read what is in it: \
                 {refusal})"
            ));
            return;
        }
    };
    notes.push(format!(
        "that signature was made under signature policy {}, which is the one version of a set of \
         rules its signer committed to (§12.8.3.4.4's signature-policy-identifier)",
        policy.identifier
    ));
    // Clause 5.2.9.2's URL qualifier is a server, and asking it is a host's question under the
    // reader's network level rather than a sentence (ADRs 1728, 1738). A second signature under
    // the same policy, URL and digest would be the same question asked twice.
    for copy in policy.published() {
        if !fetchable.published.contains(&copy) {
            fetchable.published.push(copy);
        }
    }
    notes.push(match policy.binding() {
        Binding::Matches { digest } => format!(
            "the copy of that policy's document this file carries is the one the signer committed \
             to: it hashes to the {} digest they signed over it",
            digest.name()
        ),
        // Reported as a difference rather than as a substitution, which is the module's own
        // reading: the octets hashed here are the document as it stands, and a specification that
        // prescribes a canonicalisation first would digest the same document to something else.
        Binding::DoesNotMatchTheStoredOctets {
            digest,
            specification,
        } => format!(
            "the copy of that policy's document this file carries does not hash to the {} digest \
             the signer signed over it. That is not by itself an altered policy — what goes into \
             the digest is decided by the specification the document is written under, which this \
             file names as {}",
            digest.name(),
            named(&specification)
        ),
        Binding::PolicyHashNotKnown => "that signature commits to the policy by name and to no \
             particular copy of its document, so there is nothing here to compare a stored copy \
             with"
            .to_owned(),
        Binding::UnderAnotherFunction { algorithm } => format!(
            "the digest that would bind that policy's document to the signature is under {algorithm}, \
             which this program does not compute, so the two were not compared"
        ),
        Binding::NoStoredDocument => "this file carries no copy of that policy's document, so what \
             its rules say is not in the file"
            .to_owned(),
        Binding::StoreUnreadable(why) => format!(
            "the store this file carries for that policy's document, an attribute nobody signed, \
             was not read: {why}"
        ),
    });
    // Clause 5.2.9.2's notice is addressed to whoever validates, so a reader gets it whatever the
    // rest of the policy came to. The signer may write the words out, or name an organisation and
    // the numbered statements of theirs it means, and both halves are said because a reader
    // holding that organisation's notices can look the second up.
    for notice in policy.notices() {
        let mut said = String::from(
            "that signature's policy carries a notice its signer meant to be shown whenever the \
             signature is validated (ETSI EN 319 122-1 clause 5.2.9.2)",
        );
        if let Some(text) = &notice.text {
            said.push_str(": ");
            said.push_str(text);
        }
        if let Some(organization) = &notice.organization {
            said.push_str(" — it refers to ");
            said.push_str(organization);
            if !notice.numbers.is_empty() {
                said.push_str("'s statement(s) ");
                said.push_str(
                    &notice
                        .numbers
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                );
            }
        }
        notes.push(said);
    }
    policy_constraints(
        &policy,
        cms,
        asked.copies,
        PolicyAsked {
            path_at: path_instant(asked),
            stamped: asked.stamped,
            material: asked.material,
            lists: asked.supplied,
        },
        notes,
        &mut fetchable.references,
    );
}

/// The instant a path to a policy's own trust points is validated at (ADR 2714): the one the
/// verdict's path is asked about where a host supplied anchors and with them a clock, and none
/// where it did not — the policy's search then falls back to a covering signature timestamp's
/// instant, or says it had none.
fn path_instant(asked: &Asked<'_>) -> Option<pdf_signature::x509::Instant> {
    (!asked.anchors.is_empty() || !asked.lists.is_empty()).then(|| asked.when.at())
}

/// What a policy's constraints are enforced under besides the signature: the instant its paths are
/// validated at, the revocation material, and the host's trusted lists.
#[derive(Clone, Copy)]
struct PolicyAsked<'a> {
    path_at: Option<pdf_signature::x509::Instant>,
    /// [`Asked::stamped`].
    stamped: Option<pdf_signature::x509::Instant>,
    material: &'a pdf_signature::revocation::Material<'a>,
    lists: pdf_signature::trusted_list::anchors::Supplied<'a>,
}

/// §12.8.3.4.4's "shall enforce signature policy constraints", said one constraint at a time.
///
/// A copy of the policy document bound to the signature and written in any of the three
/// machine-processable syntaxes — ETSI TR 102 272's or ETSI TS 119 172-3's ASN.1, or ETSI TS
/// 119 172-2's XML — is enforced, each constraint a sentence with its verdict (ADRs 2560, 2580,
/// 2604). The copy is the one clause 5.2.10's store carries where that one is bound, and otherwise
/// one a host fetched from the URL clause 5.2.9.2's qualifier names, bound and enforced the same
/// way (ADR 2624). Anything else is said as the reason nothing was enforced; where the file
/// carries no document and nothing was fetched, the sentence names the specification the signer
/// named and is silent where it named none, since clause 5.2.9.1 leaves the syntax to the context
/// there and a reader outside that context has nothing to name.
fn policy_constraints(
    policy: &pdf_signature::policy::SignaturePolicy<'_>,
    cms: &pdf_signature::cms::SignedData<'_>,
    copies: &[FetchedCopy],
    asked: PolicyAsked<'_>,
    notes: &mut Vec<String>,
    references: &mut Vec<String>,
) {
    use pdf_signature::policy_rules::{Enforcement, NotEnforced, SignerFacts, enforce};

    // A trust condition's mandated revocation checks are answered from §12.8.4's store as well as
    // from the signer's own archival attribute (ADR 2720), and a trust point's anchors given by
    // reference to a trusted list from the host's lists (ADR 2874).
    let facts = SignerFacts::of(cms)
        .stamped(asked.stamped)
        .with_material(asked.material)
        .with_lists(asked.lists);
    let facts = match asked.path_at {
        Some(at) => facts.validated_at(at),
        None => facts,
    };
    let fetched = fetched_copies(policy, copies);
    let stored = enforce(policy, cms, &facts);
    if let Enforcement::Enforced {
        syntax,
        findings,
        references: stated,
    } = &stored
    {
        referenced(stated, references);
        enforced(*syntax, findings, "the copy this file carries", notes);
        for copy in fetched {
            notes.push(format!(
                "the copy of that policy's document fetched from {} was not enforced beside it: \
                 the copy this file carries is bound to the signature, and its constraints are \
                 the ones above",
                copy.published.url
            ));
        }
        return;
    }
    let mut fetched_enforced = false;
    for copy in &fetched {
        let source = format!("the copy fetched from {}", copy.published.url);
        match enforce_fetched_once(policy, copy, cms, &facts, fetched_enforced) {
            Some(Enforcement::Enforced {
                syntax,
                findings,
                references: stated,
            }) => {
                referenced(&stated, references);
                enforced(syntax, &findings, &source, notes);
                fetched_enforced = true;
            }
            Some(Enforcement::NotEnforced(why)) => notes.push(format!(
                "the rules that signature was made under were not applied (ISO 32000-2: \
                 §12.8.3.4.4 also requires a signature handler to enforce that policy's \
                 constraints, and this program did not enforce {source}: {})",
                not_enforced(&why, &source)
            )),
            None => notes.push(format!(
                "{source} was not enforced as well: another copy of that policy's document is \
                 bound to the signature, and its constraints are the ones above"
            )),
        }
    }
    let Enforcement::NotEnforced(why) = stored else {
        return;
    };
    let why = match why {
        // A fetched copy has said what came of it, and a file that carries none has nothing more
        // to say of its own.
        NotEnforced::NoStoredDocument if !fetched.is_empty() => return,
        NotEnforced::NoStoredDocument => {
            let Some(specification) = policy.specification() else {
                return;
            };
            format!(
                "the constraints are written in {}, and this file carries no copy of them",
                named(specification)
            )
        }
        why => not_enforced(&why, "the copy this file carries"),
    };
    notes.push(format!(
        "the rules that signature was made under were not applied (ISO 32000-2: §12.8.3.4.4 also \
         requires a signature handler to enforce that policy's constraints, and this program did \
         not: {why}. Everything the signature itself states about the policy is above)"
    ));
}

/// The trusted lists an enforced copy's `TAsInTrustedList`s reference, added to the document's
/// once each (TS 119 172-2 clause 4.22.2.1 b)).
///
/// **Only a bound copy's**: a store is unsigned and a server is not the signer, so a copy neither
/// digest binds is nobody's agreement, and a location it names is not one this program would put to
/// the reader as the policy's (ADRs 2580, 2624, 2936).
fn referenced(stated: &[String], references: &mut Vec<String>) {
    for reference in stated {
        if !references.contains(reference) {
            references.push(reference.clone());
        }
    }
}

/// The fetched copies that are of this signature's policy: the ones whose published entry is one
/// [`pdf_signature::policy::SignaturePolicy::published`] lists.
fn fetched_copies<'a>(
    policy: &pdf_signature::policy::SignaturePolicy<'_>,
    copies: &'a [FetchedCopy],
) -> Vec<&'a FetchedCopy> {
    let published = policy.published();
    copies
        .iter()
        .filter(|copy| published.contains(&copy.published))
        .collect()
}

/// A fetched copy enforced, or `None` where an earlier copy already was: one bound copy is the
/// signer's policy document, and a second would only say its constraints again.
fn enforce_fetched_once(
    policy: &pdf_signature::policy::SignaturePolicy<'_>,
    copy: &FetchedCopy,
    cms: &pdf_signature::cms::SignedData<'_>,
    facts: &pdf_signature::policy_rules::SignerFacts,
    already: bool,
) -> Option<pdf_signature::policy_rules::Enforcement> {
    use pdf_signature::policy_rules::{Enforcement, enforce_fetched};
    let enforcement = enforce_fetched(policy, &copy.octets, cms, facts);
    match enforcement {
        Enforcement::Enforced { .. } if already => None,
        enforcement => Some(enforcement),
    }
}

/// The sentences of an enforced copy: the count, then each constraint with its verdict.
fn enforced(
    syntax: pdf_signature::policy_rules::Syntax,
    findings: &[pdf_signature::policy_rules::Finding],
    source: &str,
    notes: &mut Vec<String>,
) {
    let broken = findings
        .iter()
        .filter(|finding| finding.verdict == pdf_signature::policy_rules::Verdict::Broken)
        .count();
    notes.push(format!(
        "the rules that signature was made under were applied to it (ISO 32000-2: §12.8.3.4.4 \
         requires a signature handler to enforce that policy's constraints, and {source} states \
         them in {syntax}: {} constraint(s), {broken} of them broken)",
        findings.len()
    ));
    notes.extend(findings.iter().map(ToString::to_string));
}

/// Why a copy's constraints were not enforced, said of `copy` — the one the file carries or the
/// one fetched from a URL.
fn not_enforced(why: &pdf_signature::policy_rules::NotEnforced, copy: &str) -> String {
    use pdf_signature::policy::Published;
    use pdf_signature::policy_rules::NotEnforced;
    match why {
        NotEnforced::NoStoredDocument => "this file carries no copy of them".to_owned(),
        NotEnforced::StoreUnreadable(why) => format!("{copy} was not read: {why}"),
        NotEnforced::NotBound(_) => {
            format!("{copy} is not bound to the signature, so its rules are nobody's agreement")
        }
        NotEnforced::FetchedCopyNotBound(Published::DoesNotMatchTheFetchedOctets {
            digest,
            ..
        }) => format!(
            "{copy} does not hash to the {} digest the signer signed over it, and states no digest \
             of its own rules the signer signed, so it is not bound to the signature and its rules \
             are nobody's agreement",
            digest.name()
        ),
        NotEnforced::FetchedCopyNotBound(Published::PolicyHashNotKnown) => format!(
            "the signer committed to the policy by name and to no particular copy of its document \
             (ETSI EN 319 122-1 clause 5.2.9.1's all-zero digest), so {copy} is not bound to the \
             signature"
        ),
        NotEnforced::FetchedCopyNotBound(Published::UnderAnotherFunction { algorithm }) => {
            format!(
                "the digest that would bind {copy} to the signature is under {algorithm}, which \
                 this program does not compute"
            )
        }
        NotEnforced::FetchedCopyNotBound(Published::Matches { .. }) => {
            format!("{copy} is the one the signature names")
        }
        NotEnforced::Unreadable(refusal) => refusal.to_string(),
        NotEnforced::CanonicalDigestNotComputed { canonicalization } => format!(
            "the signer committed to the digest {copy} states over its policy components \
             canonicalised by {canonicalization}, a method this program does not compute, so it \
             cannot re-compute that digest"
        ),
        NotEnforced::CanonicalDigestDiffers { canonicalization } => format!(
            "the signer committed to the digest {copy} states over its policy components, and \
             those components canonicalised by {canonicalization} do not digest to it, so {copy} \
             is not the document the signer committed to"
        ),
        NotEnforced::IdentifierDiffers { document } => {
            format!("{copy} is the document of policy {document}, not of the one the signer named")
        }
    }
}

/// The findings of the bound policy a signature was made under, or none where nothing was enforced.
///
/// What [`policy_constraints`] says as sentences, handed to the verdict as well, since
/// §12.8.3.4.4's enforcement is a validator's and a broken constraint withholds the word (ADR 2560)
/// — from the stored copy where it is bound, and otherwise from the first fetched copy that is
/// (ADR 2624).
fn policy_findings(
    signature: &pdf_signature::signature::Signature,
    copies: &[FetchedCopy],
    (at, stamped): (
        pdf_signature::x509::Instant,
        Option<pdf_signature::x509::Instant>,
    ),
    material: &pdf_signature::revocation::Material<'_>,
    lists: pdf_signature::trusted_list::anchors::Supplied<'_>,
) -> Vec<pdf_signature::policy_rules::Finding> {
    use pdf_signature::policy_rules::{Enforcement, SignerFacts, enforce, enforce_fetched};

    let Ok(cms) = signature.signed_data() else {
        return Vec::new();
    };
    let Ok(Some(policy)) = signature.signature_policy(&cms) else {
        return Vec::new();
    };
    let facts = SignerFacts::of(&cms)
        .stamped(stamped)
        .validated_at(at)
        .with_material(material)
        .with_lists(lists);
    if let Enforcement::Enforced { findings, .. } = enforce(&policy, &cms, &facts) {
        return findings;
    }
    fetched_copies(&policy, copies)
        .into_iter()
        .find_map(
            |copy| match enforce_fetched(&policy, &copy.octets, &cms, &facts) {
                Enforcement::Enforced { findings, .. } => Some(findings),
                Enforcement::NotEnforced(_) => None,
            },
        )
        .unwrap_or_default()
}

/// How a signature named the specification its policy document's syntax is defined by.
///
/// ETSI EN 319 122-1 clause 5.2.9.2 lets a signer name it either way and neither is a name a
/// person would recognise, so the sentence says which kind it is rather than printing a bare
/// string.
fn named(specification: &pdf_signature::policy::Specification) -> String {
    use pdf_signature::policy::Specification;
    match specification {
        Specification::ObjectIdentifier(oid) => format!("the specification identified by {oid}"),
        Specification::Uri(uri) => format!("the specification at {uri}"),
    }
}

/// §12.8.6's permissions dictionary, said before a person starts typing rather than after.
fn permissions_stated(
    permissions: &pdf_signature::signature::Permissions,
    notes: &mut Vec<String>,
) {
    // §12.8.2.2.1's parenthesis is a `shall` addressed to a processor that modifies: "(These
    // changes to the document shall also be prevented if the signature dictionary is referred
    // from the DocMDP entry in the permissions dictionary.)" This program modifies, so it obeys
    // it — an `Edit` that a level of `/P` does not
    // permit is refused with `Event::Refused` and its reason — and says so here as well, because
    // a field that will not take a value is otherwise a person typing into a document that
    // ignores them, and this is said before they start rather than after.
    match permissions.doc_mdp {
        Some(pdf_signature::signature::Modification::None) => notes.push(
            "this document's author certified it as final (§12.8.2.2's /P 1), so no change to \
             it is permitted and none will be accepted"
                .to_owned(),
        ),
        Some(pdf_signature::signature::Modification::FormFilling) => notes.push(
            "this document's author permitted only form filling and signing (§12.8.2.2's /P 2)"
                .to_owned(),
        ),
        Some(pdf_signature::signature::Modification::FormFillingAndAnnotation) => notes.push(
            "this document's author permitted form filling, signing and annotation \
             (§12.8.2.2's /P 3)"
                .to_owned(),
        ),
        Some(pdf_signature::signature::Modification::Unknown(level)) => notes.push(format!(
            "this document's author limited what may be changed in it in a way nobody defined, so \
             nothing is forbidden for it (ISO 32000-2 Table 257 does not define /DocMDP's /P \
             {level})"
        )),
        None => {}
    }
    // §12.8.2.3's `should` is obeyed silently otherwise, and a signature disappearing from a
    // file is not a thing to do without saying so first: "A PDF processor that modifies a PDF,
    // with a UR signature in excess of the rights that are granted by that signature, should
    // remove that signature prior to writing the newly modified PDF." The note is said when the
    // document opens rather than when it is saved, because that is when a person can still
    // decide not to.
    if let Some(rights) = permissions.usage_rights.as_ref() {
        let fills = rights.grants(pdf_signature::signature::Right::FillInForm);
        let saves = rights.grants(pdf_signature::signature::Right::FullSave);
        if fills && saves {
            notes.push(
                "this document carries a usage rights signature (§12.8.2.3's /UR3, deprecated \
                 in PDF 2.0), and it grants filling in a field and saving"
                    .to_owned(),
            );
        } else {
            notes.push(
                "this document carries a usage rights signature (§12.8.2.3's /UR3) that does \
                 not grant filling in a field and saving, so saving a change will remove it"
                    .to_owned(),
            );
        }
    }
}

/// §12.8.2.2.2's and §12.8.2.3's *second* step, said to the person reading the document.
///
/// # Why this is a report and not a verdict
///
/// Both clauses state two steps in the same shape, and the first of each is the byte range digest
/// that [`verdicts`] recomputes (ADR 0215). This is the second — §12.8.2.2.2's
///
/// > Next, it shall verify that any modifications that have been made to the document are
/// > permitted by the transform parameters.
///
/// — and `pdf_signature::revision` has computed it since ADR 1043 with no program asking. What
/// that left is the shape ADR 1076 built the anchor supply against: a reading the tree performs
/// and nobody is told. So the sentences below say what the update *did* and what the transform's
/// own parameters say about it, and no sentence of them says a signature is valid — the word is
/// `pdf_signature::verdict::Valid`'s, it needs an anchor nobody supplies by default, and neither
/// `revision::Judgement` nor `revision::RightsJudgement` has a variant for it.
///
/// # What decides that a sentence is said at all
///
/// Trap 11's rule, and each condition is the clause's own. The comparison runs where §12.8.1's
/// signed range stops short of the file's end — which is where an incremental update was appended
/// after signing and there is a second state to compare — or where §12.8.6's permissions
/// dictionary names this signature in `/DocMDP` or `/UR3`, because a transform that states what
/// may change is owed an answer whether or not anything did. The rankings are two and they fire
/// separately: Table 257's levels are asked of the `/DocMDP` signature and Table 258's rights of
/// the `/UR3` one, which is where §12.8.6's table puts each.
///
/// Answers whether a field shows other words now than the value it holds.
fn modifications(
    compared: &Compared,
    fields: &mut ShownValues<'_>,
    notes: &mut Vec<String>,
) -> bool {
    let Some(comparison) = compared.comparison.as_ref() else {
        return false;
    };
    let clause = compared.clause();
    let comparison = match comparison {
        Ok(comparison) => comparison,
        Err(refusal @ pdf_signature::revision::NotComparable::RecoveredByScan { .. })
            if compared.covers_everything =>
        {
            notes.push(format!(
                "nothing was appended to this document after that signature: its signed range \
                 covers the whole file (§12.8.1), so there is no later change for anything to \
                 judge. What it signed was not compared with what is there now, because {refusal} \
                 (ISO 32000-2 {clause}'s second step)"
            ));
            return false;
        }
        Err(refusal) => {
            notes.push(format!(
                "what happened to this document after that signature is not known to this \
                 program: it could not compare the file with what was signed (ISO 32000-2 \
                 {clause}'s second step was not taken: {refusal})"
            ));
            return false;
        }
    };
    let counted = comparison.kinds();
    let changed: u64 = counted
        .iter()
        .map(|(_, objects)| objects.count())
        .fold(0_u64, u64::saturating_add);
    let left_out = comparison.left_out_of_the_trailer();
    let mut shows_another_value = false;
    if changed == 0 {
        // The first words are not true of a file whose last save says less than it did.
        let what = if left_out.is_empty() {
            "nothing in this document"
        } else {
            "no object of this document"
        };
        notes.push(format!(
            "{what} changed after that signature (ISO 32000-2 {clause}'s comparison, object by \
             object: the current file states the same objects in the same places, under the same \
             catalog, as the revision it signed)"
        ));
    } else {
        let said: Vec<String> = counted
            .iter()
            .map(|(kind, objects)| format!("{} {}", objects.count(), what_changed(*kind)))
            .collect();
        notes.push(format!(
            "{changed} part(s) of the file changed after that signature, in {} later save(s): {}",
            comparison.updates_after(),
            said.join("; ")
        ));
        notes.extend(done_besides(comparison));
        let (otherwise, said) = shown_beside_the_value(comparison, fields);
        shows_another_value = otherwise;
        notes.extend(said);
    }
    notes.extend(left_out.iter().map(|entry| left_out_sentence(entry)));
    if let Some(level) = compared.level {
        if let Some(restated) = compared.restated {
            notes.push(restated_sentence(restated, level));
        }
        ranked_by_level(comparison, level, notes);
    }
    if let Some(rights) = &compared.rights {
        if let Some(restated) = compared.rights_restated {
            notes.push(rights_restated_sentence(restated));
        }
        ranked_by_rights(comparison, rights, notes);
    }
    if let Some(lock) = compared.lock {
        ranked_by_field_lock(comparison, lock, notes);
    }
    if comparison.form_was_cut() && !compared.field_mdps.is_empty() {
        notes.push(
            "this document's form holds more fields, or fields nested deeper, than this program \
             walks, so a change it could not attribute to a field is not said to leave the locked \
             ones alone (§12.8.2.4)"
                .to_owned(),
        );
    }
    for transform in &compared.field_mdps {
        ranked_by_field_mdp(comparison, transform, notes);
    }
    shows_another_value
}

/// What a person is told of an entry the file's last trailer leaves out: what it says, that this
/// program has it all the same, and what they may see in another (§7.5.6, ADR 10709).
fn left_out_sentence(entry: &str) -> String {
    let (says, elsewhere) = match entry {
        "Info" => (
            "names the document's title and author",
            "show no title and no author",
        ),
        "Encrypt" => (
            "says that the file is encrypted",
            "not know that it has to be decrypted, and show it empty or garbled",
        ),
        "ID" => (
            "identifies the file and is needed to decrypt it",
            "be unable to open it",
        ),
        // `Root`, the one other entry a comparison names.
        _ => (
            "says where the document in the file begins",
            "be unable to open it",
        ),
    };
    format!(
        "a later save left out the entry that {says} (ISO 32000-2 §7.5.6 has every save state \
         /{entry} in the file trailer again). This program takes it from the save before, so \
         nothing it shows is different; another program may {elsewhere}. This is said and not \
         judged: no verdict on that signature rests on it"
    )
}

/// Table 236's sentence: how the changes after a signature rank against the `/P` its own field's
/// `/Lock` states (§12.7.5.5, review 2387 Y30).
fn ranked_by_field_lock(
    comparison: &pdf_signature::revision::Comparison,
    level: pdf_signature::signature::Modification,
    notes: &mut Vec<String>,
) {
    use pdf_signature::revision::Judgement;

    let ranking = comparison.rank(level);
    notes.push(match ranking.judgement() {
        Judgement::NoChangeToRank => format!(
            "that signature locks the document against changes, and nothing was changed (ISO \
             32000-2: that signature's field locks the document at §12.7.5.5's Table 236 {}, and \
             there is no modification to rank against it)",
            stated_level(level)
        ),
        Judgement::WithinWhatIsPermitted {
            objects,
            disregarded,
            ..
        } => format!(
            "every one of those changes is one that signature allows (ISO 32000-2: every one of \
             those changes is one the {} its field's /Lock states permits: {objects} object(s) \
             ranked against §12.7.5.5's Table 236{}{}. That is a statement about objects and not \
             a verdict on the signature)",
            stated_level(level),
            if disregarded == 0 {
                String::new()
            } else {
                format!(
                    // exact words: said only inside the brackets that state a source.
                    ", and {disregarded} more in update(s) that erratum #131 has Table 236 not \
                     count as changes to the document"
                )
            },
            admitted_besides(comparison)
        ),
        Judgement::NotPermitted { objects, .. } => format!(
            "{objects} of those changes are not allowed by that signature, so it no longer holds \
             — {1} (ISO 32000-2 §12.7.5.5's Table 236: the {0} its field's /Lock states)",
            stated_level(level),
            which(&ranking.not_permitted)
        ),
        Judgement::NotClassified { objects, .. } => format!(
            "of {objects} of those changes this program cannot say whether that signature allows \
             them — {1} (ISO 32000-2 §12.7.5.5's Table 236 names none of these operations, and \
             the {0} its field's /Lock states forbids none)",
            stated_level(level),
            which(&ranking.unrankable)
        ),
    });
}

/// §12.8.2.4's sentence: how the changes after a signature rank against a `FieldMDP` transform it
/// states (review 2319 G02).
fn ranked_by_field_mdp(
    comparison: &pdf_signature::revision::Comparison,
    transform: &pdf_signature::signature::FieldMdp,
    notes: &mut Vec<String>,
) {
    use pdf_signature::revision::{FieldJudgement, Included};

    let ranking = match comparison.against_field_mdp(transform) {
        Ok(ranking) => ranking,
        Err(refusal) => {
            notes.push(format!(
                "that signature locks fields of the form, and whether one was changed after it \
                 could not be found out: {refusal} (ISO 32000-2 §12.8.2.4's FieldMDP)"
            ));
            return;
        }
    };
    let mut locked: Vec<&str> = ranking
        .detail
        .iter()
        .filter(|scoped| scoped.included == Included::Covered)
        .filter_map(|scoped| scoped.field.as_deref())
        .collect();
    locked.sort_unstable();
    locked.dedup();
    match ranking.judgement() {
        FieldJudgement::NoChangeToRank => {}
        FieldJudgement::CoveredFieldChanged { objects } => notes.push(format!(
            "{objects} of those changes are to fields that signature locks ({}), so it no longer \
             holds (ISO 32000-2 §12.8.2.4's FieldMDP)",
            locked.join(", ")
        )),
        FieldJudgement::NoCoveredFieldChanged { outside, .. } => notes.push(format!(
            "none of those changes is to a field that signature locks: {outside} of them are to \
             other fields, which may be changed (ISO 32000-2 §12.8.2.4's FieldMDP)"
        )),
        FieldJudgement::NotClassified { objects } => notes.push(format!(
            "that signature locks fields of the form, and {objects} of the changes after it may \
             be to one of them: this program cannot say (ISO 32000-2 §12.8.2.4's FieldMDP)"
        )),
    }
}

/// The comparison of the current file with the revision one signature signed, and the transforms
/// it is ranked against.
struct Compared {
    /// §12.8.2.2's level this signature certified: the one the revision it signed states, and a
    /// later revision's only where the signed one states none (ADR 4058).
    level: Option<pdf_signature::signature::Modification>,
    /// What a later revision changed about that certification, where it changed anything.
    restated: Option<Restated>,
    /// §12.8.2.3's rights, where this signature is a `/UR3` one: those the revision it signed
    /// states, and the current catalog's only where the signed one states none (ADR 4063).
    rights: Option<pdf_signature::signature::UsageRights>,
    /// What a later revision changed about those rights, where it changed anything (ADR 4159).
    rights_restated: Option<RightsRestated>,
    /// §12.8.2.4's transforms this signature states (review 2319 G02).
    field_mdps: Vec<pdf_signature::signature::FieldMdp>,
    /// §12.7.5.5's Table 236 level this signature's own field's `/Lock` states: the signed
    /// revision's, and a later revision's only where the signed one states none, as for `level`
    /// (review 2387 Y30, ADR 5669).
    lock: Option<pdf_signature::signature::Modification>,
    /// Whether §12.8.1's signed range covers the whole file, so that no update was appended after
    /// it and no later change exists to rank, whether or not the two states could be compared.
    covers_everything: bool,
    /// The most of what was appended after it brought; `None` where that could not be compared.
    brought: Option<pdf_signature::revision::Brought>,
    /// The signature as the revision it signed states it; `None` where that revision was not
    /// opened or holds no such signature (ADR 9701).
    stated: Option<pdf_signature::signature::Signature>,
    /// `None` where there is nothing to compare: the range covers the whole file and no transform
    /// asks.
    comparison:
        Option<Result<pdf_signature::revision::Comparison, pdf_signature::revision::NotComparable>>,
}

impl Compared {
    /// The comparison for `signature`, taken where `modifications`' doc comment says it is;
    /// `usage_rights` is every `/UR3` signature a revision of `document` names.
    fn of(
        signature: &pdf_signature::signature::Signature,
        document: &Document,
        permissions: &pdf_signature::signature::Permissions,
        usage_rights: &[pdf_signature::signature::Signature],
    ) -> Self {
        let is_named = |named: Option<&pdf_signature::signature::Signature>| {
            named.is_some_and(|named| named.is_the_same_signature_as(signature))
        };
        let current_level = pdf_signature::signature::certification(document, signature);
        let grants_rights = usage_rights
            .iter()
            .any(|named| named.is_the_same_signature_as(signature));
        let current_rights = if is_named(permissions.usage_rights_signature.as_ref()) {
            permissions.usage_rights.clone()
        } else {
            None
        };
        // §12.8.1 puts the end of a signed range at "the end of the \"%%EOF\" comment, possibly
        // followed by an optional EOL marker, terminating the incremental update that adds the
        // digital signature dictionary", so a signature covering the whole file has nothing
        // appended after it and no second state to be put beside the first.
        let covers_everything = signature.coverage(document.bytes().len() as u64)
            == pdf_signature::signature::Coverage::WholeFile;
        let asks = !covers_everything || current_level.is_some() || grants_rights;
        let comparison = asks.then(|| pdf_signature::revision::Comparison::of(signature, document));
        // §12.8.2.2.2: the signed range "is known to correspond to the state of the document at
        // the time of signing", so that state is where the signer's own statements are read: the
        // current file is a later revision's word and may have dropped `/Perms`, loosened `/P` or
        // written the signature dictionary again without its transforms (review 2387 Y02,
        // ADR 9701). That state is read alone where it cannot be put beside the current one, and
        // the current file's reading is used only where the signed bytes open as no document.
        let alone = match comparison.as_ref() {
            Some(Err(_)) => pdf_signature::revision::signed_revision(signature, document).ok(),
            _ => None,
        };
        let signed = match comparison.as_ref() {
            Some(Ok(comparison)) => Some(comparison.signed_revision()),
            _ => alone.as_ref(),
        };
        let stated =
            signed.and_then(|signed| pdf_signature::signature::as_stated_in(signed, signature));
        let named_then = signed.map(pdf_signature::signature::permissions);
        let (level, restated) = match signed {
            Some(signed) => {
                let signed_level = pdf_signature::signature::certification(signed, signature);
                let was_named = named_then
                    .as_ref()
                    .is_some_and(|then| is_named(then.doc_mdp_signature.as_ref()));
                let restated = match (signed_level, current_level) {
                    (None, Some(_)) => Some(Restated::StatedOnlyLater),
                    (Some(_), now) if now != signed_level => Some(Restated::Level(now)),
                    (Some(_), _)
                        if was_named && !is_named(permissions.doc_mdp_signature.as_ref()) =>
                    {
                        Some(Restated::NoLongerNamed)
                    }
                    _ => None,
                };
                (signed_level.or(current_level), restated)
            }
            None => (current_level, None),
        };
        // Table 236's `/P` and §12.8.2.4's transforms are read where `level` is, and for its
        // reason: the lock is the signer's statement, so a later revision may not lift it
        // (ADR 5669).
        let lock = signed
            .and_then(|signed| pdf_signature::signature::field_lock_of(signed, signature))
            .or_else(|| pdf_signature::signature::field_lock_of(document, signature));
        let field_mdps = signed
            .map(|signed| pdf_signature::signature::field_mdp_of(signed, signature))
            .filter(|stated| !stated.is_empty())
            .unwrap_or_else(|| pdf_signature::signature::field_mdp_of(document, signature));
        // §12.8.2.3's rights are the signer's too, which a later catalog cannot widen, narrow or
        // drop (ADR 4063).
        let (rights, rights_restated) = match signed {
            Some(signed) if grants_rights => {
                let signed_rights = pdf_signature::signature::usage_rights_of(signed, signature);
                let was_named = named_then
                    .as_ref()
                    .is_some_and(|then| is_named(then.usage_rights_signature.as_ref()));
                let named_now = is_named(permissions.usage_rights_signature.as_ref());
                // A catalog that stops naming the signature also stops stating its rights, so the
                // dropped entry is said before the rights it took with it.
                let restated = match (&signed_rights, &current_rights) {
                    (None, Some(_)) => Some(RightsRestated::StatedOnlyLater),
                    (Some(_), _) if was_named && !named_now => Some(RightsRestated::NoLongerNamed),
                    (Some(_), None) => Some(RightsRestated::NoTransform),
                    (Some(then), Some(now)) if then != now => Some(RightsRestated::Restated),
                    _ => None,
                };
                (signed_rights.or(current_rights), restated)
            }
            _ => (current_rights, None),
        };
        let brought = match comparison.as_ref() {
            _ if covers_everything => Some(pdf_signature::revision::Brought::Nothing),
            Some(Ok(comparison)) => Some(comparison.brought(document)),
            _ => None,
        };
        Self {
            level,
            restated,
            rights,
            rights_restated,
            field_mdps,
            lock,
            covers_everything,
            brought,
            stated,
            comparison,
        }
    }

    /// The clause whose second step this comparison is. §12.8.2.3 states it for a usage rights
    /// signature and §12.8.2.2.2 for every other, and citing the wrong one would point a reader at
    /// a table saying nothing about what they are holding.
    const fn clause(&self) -> &'static str {
        // exact words: said only inside the brackets that state a source.
        if self.rights.is_some() {
            "§12.8.2.3"
        } else {
            "§12.8.2.2.2"
        }
    }

    /// What became of the document after the bytes the signature covers.
    fn since(&self) -> Since {
        match &self.comparison {
            _ if self.covers_everything => Since::NothingAppended,
            Some(Ok(comparison)) => {
                let changed = comparison
                    .kinds()
                    .iter()
                    .map(|(_, objects)| objects.count())
                    .fold(0_u64, u64::saturating_add);
                if changed == 0 && comparison.left_out_of_the_trailer().is_empty() {
                    Since::NoObjectChanged
                } else if matches!(
                    comparison
                        .rank(pdf_signature::signature::Modification::None)
                        .judgement(),
                    pdf_signature::revision::Judgement::WithinWhatIsPermitted { .. }
                ) {
                    Since::NothingThatCounts
                } else {
                    Since::Changed { objects: changed }
                }
            }
            Some(Err(_)) | None => Since::NotCompared,
        }
    }

    /// What the comparison came to where it stops the word: the first transform, in the order
    /// `/DocMDP`, Table 236's `/Lock` level, `/UR3`, `FieldMDP`, whose ranking does not permit what changed, could not rank
    /// it, or was never asked because the two states could not be compared (ADR 3937).
    fn later(&self) -> Option<pdf_signature::verdict::binding::Later> {
        use pdf_signature::revision::{FieldJudgement, Judgement, RightsJudgement};
        use pdf_signature::verdict::binding::{Later, Transform};

        let comparison = match self.comparison.as_ref()? {
            Ok(comparison) => comparison,
            // §12.8.1: a range covering the whole file has no update appended after it, so there
            // is no change to rank, and a comparison refused only because this reader rebuilt the
            // file's cross-reference table withholds nothing (ADR 8673).
            Err(pdf_signature::revision::NotComparable::RecoveredByScan { .. })
                if self.covers_everything =>
            {
                return None;
            }
            Err(_) => {
                return [
                    self.level.map(|_| Transform::DocMdp),
                    self.lock.map(|_| Transform::FieldLock),
                    self.rights.as_ref().map(|_| Transform::UsageRights),
                    (!self.field_mdps.is_empty()).then_some(Transform::FieldMdp),
                ]
                .into_iter()
                .flatten()
                .next()
                .map(|transform| Later::NotCompared { transform })
                .or((!self.covers_everything).then_some(Later::NotExamined));
            }
        };
        if let Some(level) = self.level {
            match comparison.rank(level).judgement() {
                Judgement::NotPermitted { objects, .. } => {
                    return Some(Later::NotPermitted {
                        transform: Transform::DocMdp,
                        objects,
                    });
                }
                Judgement::NotClassified { objects, .. } => {
                    return Some(Later::NotRanked {
                        transform: Transform::DocMdp,
                        objects,
                    });
                }
                _ => {}
            }
        }
        if let Some(lock) = self.lock {
            match comparison.rank(lock).judgement() {
                Judgement::NotPermitted { objects, .. } => {
                    return Some(Later::NotPermitted {
                        transform: Transform::FieldLock,
                        objects,
                    });
                }
                Judgement::NotClassified { objects, .. } => {
                    return Some(Later::NotRanked {
                        transform: Transform::FieldLock,
                        objects,
                    });
                }
                _ => {}
            }
        }
        if let Some(rights) = &self.rights {
            match comparison.against_usage_rights(rights).judgement() {
                RightsJudgement::OutsideTheRightsGranted { objects } => {
                    return Some(Later::NotPermitted {
                        transform: Transform::UsageRights,
                        objects,
                    });
                }
                RightsJudgement::NotClassified { objects } => {
                    return Some(Later::NotRanked {
                        transform: Transform::UsageRights,
                        objects,
                    });
                }
                _ => {}
            }
        }
        if comparison.changes().is_empty() {
            return None;
        }
        self.field_mdps
            .iter()
            .find_map(|transform| match comparison.against_transform(transform) {
                Ok(FieldJudgement::CoveredFieldChanged { objects }) => Some(Later::NotPermitted {
                    transform: Transform::FieldMdp,
                    objects,
                }),
                Ok(FieldJudgement::NotClassified { objects }) => Some(Later::NotRanked {
                    transform: Transform::FieldMdp,
                    objects,
                }),
                Ok(_) => None,
                Err(_) => Some(Later::NotCompared {
                    transform: Transform::FieldMdp,
                }),
            })
    }
}

/// What became of the document after the bytes a signature covers, which the word *valid* says
/// nothing about: §12.8.1 has the digest cover the byte range, and an incremental update (§7.5.6)
/// stands outside it. A verdict's sentence says it in the same breath, so that nobody reads the
/// word as one about the page in front of them (ADR 11110).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Since {
    /// The range covers the whole file, so there is no later state.
    NothingAppended,
    /// Something was appended, and the comparison found every object as it was signed.
    NoObjectChanged,
    /// What was appended is what level 1 of Table 257, the strictest, lets stand: §12.8.4's
    /// validation material, §12.8.5's time stamps, or an object written again as it was.
    NothingThatCounts,
    /// Something was appended and the document is not the one that was signed.
    Changed {
        /// How many objects differ; none where only the trailer says less than it did.
        objects: u64,
    },
    /// Something was appended and the two states were not compared.
    NotCompared,
}

impl Since {
    /// The clause a [`valid_sentence`] opens with.
    fn words(self) -> String {
        match self {
            Self::NothingAppended => "the document has not changed since it was signed".to_owned(),
            Self::NoObjectChanged => {
                "the bytes it signed have not changed, and neither has any object of the document \
                 in what was appended after them"
                    .to_owned()
            }
            Self::NothingThatCounts => {
                "the bytes it signed have not changed, and what was appended after them holds \
                 nothing that counts as a change to the document (ISO 32000-2 §12.8.2.2's Table \
                 257)"
                    .to_owned()
            }
            Self::Changed { objects: 0 } => {
                "it speaks for the document as it was signed and not as it is now, because what \
                 was appended after the bytes it signed changed the document; those bytes have \
                 not changed"
                    .to_owned()
            }
            Self::Changed { objects } => format!(
                "it speaks for the document as it was signed and not as it is now, because \
                 {objects} object(s) changed after the bytes it signed; those bytes have not \
                 changed"
            ),
            Self::NotCompared => {
                "the bytes it signed have not changed, and whether what was appended after them \
                 changes the document is not known"
                    .to_owned()
            }
        }
    }
}

/// What a revision after a certification signature changed about the certification itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Restated {
    /// The signed revision's permissions dictionary named the signature in `/DocMDP`, and the
    /// current one does not.
    NoLongerNamed,
    /// The current file states another level, or `None` where it states no `DocMDP` transform.
    Level(Option<pdf_signature::signature::Modification>),
    /// The signed revision states no `DocMDP` transform and a later one does.
    StatedOnlyLater,
}

/// The sentence for [`Restated`]: the certification is what the signed revision states
/// (§12.8.2.2.2, ADR 4058), and what a later revision wrote about it is said beside it.
fn restated_sentence(restated: Restated, level: pdf_signature::signature::Modification) -> String {
    match restated {
        Restated::NoLongerNamed => format!(
            "a later save took out the note that says what that signature allows; the note the \
             signer made is the one used (ISO 32000-2: the revision that signature signed names \
             it in its permissions dictionary's DocMDP entry at §12.8.2.2's {}, and a later \
             revision no longer names it in the permissions dictionary; the changes are ranked \
             against what the signed revision states)",
            stated_level(level)
        ),
        Restated::Level(Some(now)) => format!(
            "a later save changed what that signature is said to allow; what the signer allowed \
             is used (ISO 32000-2: the revision that signature signed states §12.8.2.2's {}, and \
             a later revision restates it at {}; the changes are ranked against what the signed \
             revision states)",
            stated_level(level),
            stated_level(now)
        ),
        Restated::Level(None) => format!(
            "a later save took out what that signature allows; what the signer allowed is used \
             (ISO 32000-2: the revision that signature signed states §12.8.2.2's {}, and a later \
             revision no longer states a DocMDP transform for it; the changes are ranked against \
             what the signed revision states)",
            stated_level(level)
        ),
        Restated::StatedOnlyLater => format!(
            "a later save added a limit to that signature that is not the signer's; it is used \
             all the same (ISO 32000-2: the revision that signature signed states no DocMDP \
             transform for it, and a later revision states §12.8.2.2's {}; that restriction is \
             not the signer's, and the changes are ranked against it all the same)",
            stated_level(level)
        ),
    }
}

/// What a revision after a usage rights signature changed about the rights it grants (ADR 4159).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightsRestated {
    /// The signed revision's permissions dictionary named the signature in `/UR3`, and the
    /// current one does not.
    NoLongerNamed,
    /// The current file states other Table 258 rights for the same signature.
    Restated,
    /// The current file names the signature and states no UR transform for it.
    NoTransform,
    /// The signed revision states no rights for the signature and a later one does.
    StatedOnlyLater,
}

/// The sentence for [`RightsRestated`]: §12.8.2.3's rights are what the signed revision states
/// (ADR 4063), and what a later revision wrote about them is said beside the ranking, as
/// [`restated_sentence`] says it of a certification (ADR 4159).
fn rights_restated_sentence(restated: RightsRestated) -> String {
    const RANKED: &str =
        "the changes are ranked against the rights the signed revision states (§12.8.2.3)";
    match restated {
        RightsRestated::NoLongerNamed => format!(
            "a later save took out the note that says what rights that signature gives; the note \
             the signer made is the one used (ISO 32000-2: the revision that signature signed \
             names it in its permissions dictionary's UR3 entry, and a later revision no longer \
             names it there; {RANKED})"
        ),
        RightsRestated::Restated => format!(
            "a later save changed the rights that signature gives; the changes were judged by \
             those the signer gave (ISO 32000-2: the revision that signature signed grants Table \
             258's rights in its /UR3, and a later revision restates them; {RANKED})"
        ),
        RightsRestated::NoTransform => format!(
            "a later save took out the rights that signature gives; the changes were judged by \
             those the signer gave (ISO 32000-2: the revision that signature signed grants Table \
             258's rights in its /UR3, and a later revision no longer states a UR transform for \
             it; {RANKED})"
        ),
        RightsRestated::StatedOnlyLater => "a later save added rights to that signature that are \
             not the signer's; the changes were judged by them all the same (ISO 32000-2: the \
             revision that signature signed grants no Table 258 rights through it, and a later \
             revision does; those rights are not the signer's, and the changes are ranked against \
             them all the same (§12.8.2.3))"
            .to_owned(),
    }
}

/// Table 257's sentences: how the changes after a certification signature rank against the
/// `/DocMDP` level it states (§12.8.2.2).
fn ranked_by_level(
    comparison: &pdf_signature::revision::Comparison,
    level: pdf_signature::signature::Modification,
    notes: &mut Vec<String>,
) {
    use pdf_signature::revision::Judgement;

    let ranking = comparison.rank(level);
    notes.push(match ranking.judgement() {
        // Table 257 ranks changes and there are none, which is a different sentence from
        // "every change is permitted" and is said as one.
        Judgement::NoChangeToRank => format!(
            "that signature is its author's word that the document is final or may be changed \
             only so far, and nothing was changed (ISO 32000-2: that signature is this document's \
             certification signature and it states §12.8.2.2's {}, and there is no modification \
             for Table 257 to rank)",
            stated_level(level)
        ),
        Judgement::WithinWhatIsPermitted {
            objects,
            disregarded,
            ..
        } => format!(
            "every one of those changes is one the document's author allowed (ISO 32000-2: every \
             one of those changes is one §12.8.2.2's {} permits: {objects} object(s) ranked \
             against Table 257's own operations{}{}. That is a statement about objects and not a \
             verdict on the signature)",
            stated_level(level),
            if disregarded == 0 {
                String::new()
            } else {
                format!(
                    // exact words: said only inside the brackets that state a source.
                    ", and {disregarded} more in update(s) Table 257 does not count as \
                     changes to the document at all"
                )
            },
            admitted_besides(comparison)
        ),
        Judgement::NotPermitted { objects, .. } => format!(
            "{objects} of those changes are not allowed by the document's author, so the \
             signature no longer holds — {1} (ISO 32000-2 §12.8.2.2's {0}, Table 257)",
            stated_level(level),
            which(&ranking.not_permitted)
        ),
        Judgement::NotClassified { objects, .. } => format!(
            "of {objects} of those changes this program cannot say whether the document's author \
             allowed them, so they are not taken as allowed — {1} (ISO 32000-2 Table 257's {0} \
             names none of these operations)",
            stated_level(level),
            which(&ranking.unrankable)
        ),
    });
}

/// What an update did that no table ranks and a person has to be told, whichever transform the signature
/// states and whether it states one (ADRs 10434, 10441 and 10469).
fn done_besides(comparison: &pdf_signature::revision::Comparison) -> impl Iterator<Item = String> {
    let acts = "an annotation that an update added or changed has an action (§12.6) that came with it: \
                nothing here says what the action does when a person uses it, or when the page it is on \
                is opened (Table 197)";
    let differs = "a check box or a radio button now shows another answer than its field's value, where \
                   the standard has the two be one (§12.7.5.2): the page shows one answer and the form \
                   holds another";
    [
        comparison.brings_an_action().then(|| acts.to_owned()),
        comparison.shows_another_state().then(|| differs.to_owned()),
    ]
    .into_iter()
    .flatten()
}

/// How many fields that show other words than their value are named for one signature.
const FIELDS_NAMED: usize = 8;

/// What a person is told of the text and choice fields that an update left showing other words than
/// their value, and of those that could not be asked (§12.7.4.3, ADR 11180).
///
/// A field that said the same two things in the signed revision is left out, because no update made
/// them differ.
fn shown_beside_the_value(
    comparison: &pdf_signature::revision::Comparison,
    fields: &mut ShownValues<'_>,
) -> (bool, Vec<String>) {
    let mut otherwise = Vec::new();
    let (mut unread, mut left) = (0_usize, 0_usize);
    for (widget, shows) in fields.ask(&comparison.fields_touched(fields.document())) {
        match shows {
            Shows::TheValue => {}
            Shows::Otherwise(what) => otherwise.push((widget, what)),
            Shows::Unread => unread = unread.saturating_add(1),
            Shows::NotAsked => left = left.saturating_add(1),
        }
    }
    if !otherwise.is_empty() {
        let widgets: Vec<_> = otherwise.iter().map(|(widget, _)| *widget).collect();
        let mut then = ShownValues::of(comparison.signed_revision(), fields.work());
        let then: BTreeMap<_, _> = then.ask(&widgets).into_iter().collect();
        otherwise.retain(|(widget, now)| {
            !matches!(then.get(widget), Some(Shows::Otherwise(then)) if then == now)
        });
    }
    let any = !otherwise.is_empty();
    let more = otherwise.len().saturating_sub(FIELDS_NAMED);
    let mut said: Vec<String> = otherwise
        .into_iter()
        .take(FIELDS_NAMED)
        .map(|(_, what)| {
            format!(
                "the field \"{}\" now shows \"{}\" on the page and holds the value \"{}\": \
                 the page says one thing and the form another{}",
                shortened(&what.field),
                shortened(&what.shown),
                shortened(&what.value),
                if what.is_formatted {
                    ". The field has a script that writes its value in another form (Table 199's \
                     /F), which may be all the difference there is"
                } else {
                    ""
                }
            )
        })
        .collect();
    if more > 0 {
        said.push(format!(
            "{more} more field(s) show other words on the page than the value they hold"
        ));
    }
    if unread > 0 {
        said.push(format!(
            "{unread} of the form fields touched since that signature show letters this program \
             cannot read back, so whether they show the value they hold is not known"
        ));
    }
    if left > 0 {
        said.push(format!(
            "{left} more form fields were touched since that signature than this program draws to \
             compare what they show with the value they hold"
        ));
    }
    (any, said)
}

/// `words` as far as a sentence quotes them.
fn shortened(words: &str) -> String {
    const LETTERS: usize = 80;
    let mut letters = words.chars();
    let mut short: String = letters
        .by_ref()
        .take(LETTERS)
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect();
    if letters.next().is_some() {
        short.push('…');
    }
    short
}

/// What the two tables that rank a change do not name and this program admits beside what they do
/// (ADRs 10342 and 10343), said wherever everything that changed was permitted: a person who is told
/// that an update held only what the tables allow is told what else it held.
///
/// The declaration is asked of the comparison and not of its kinds: where the last update that wrote
/// the catalog also signs, signing is what the catalog did, and the declaration stands in it all the
/// same.
fn admitted_besides(comparison: &pdf_signature::revision::Comparison) -> String {
    use pdf_signature::revision::Kind;

    let dates = comparison
        .kinds()
        .into_iter()
        .find(|(kind, _)| *kind == Kind::ModificationDate);
    let mut said = dates.map_or_else(String::new, |(_, objects)| {
        format!(
            ". {} of them only say when the document was last changed, which the table does not \
             name and this program admits, as a program that saves a permitted change writes it",
            objects.count()
        )
    });
    if comparison.declares_an_extension() {
        said.push_str(
            ". The catalog also declares a developer extension beside the validation material, \
             which the table does not name and this program admits, as nothing shows it",
        );
    }
    said
}

/// Table 258's sentences: how the changes after a usage rights signature rank against the rights
/// its `/UR3` grants (§12.8.2.3), and which granted rights the ranking could not have been about.
fn ranked_by_rights(
    comparison: &pdf_signature::revision::Comparison,
    rights: &pdf_signature::signature::UsageRights,
    notes: &mut Vec<String>,
) {
    use pdf_signature::revision::RightsJudgement;

    let ranking = comparison.against_usage_rights(rights);
    notes.push(match ranking.judgement() {
        RightsJudgement::NoChangeToRank => {
            "that signature gives readers rights, and nothing was changed (ISO 32000-2: that \
             signature is this document's usage rights signature and there is no modification for \
             Table 258's rights to rank (§12.8.2.3))"
                .to_owned()
        }
        RightsJudgement::WithinTheRightsGranted { objects } => format!(
            "every one of those changes is one that signature gives readers the right to make \
             (ISO 32000-2: every one of those changes is an operation this document's /UR3 \
             grants: {objects} object(s) ranked against Table 258's own rights (§12.8.2.3){}. \
             That is a statement about objects and not a verdict on the signature)",
            match ranking.not_a_modification.count() {
                0 => String::new(),
                counted => format!(
                    ", and {counted} more that modify nothing in the document — an object \
                     restated as it stood, or an update's own cross-reference stream"
                ),
            }
        ),
        RightsJudgement::OutsideTheRightsGranted { objects } => format!(
            "{objects} of those changes are ones that signature gives nobody the right to make, \
             so it no longer holds — {} (ISO 32000-2 §12.8.2.3, Table 258)",
            which(&ranking.not_granted)
        ),
        RightsJudgement::NotClassified { objects } => format!(
            "of {objects} of those changes this program cannot say whether that signature gives \
             the right to make them, so they are not taken as allowed — {} (ISO 32000-2 Table \
             258's rights in /UR3 name none of them)",
            which(&ranking.unrecognised)
        ),
    });
    // **The rights this file grants that the ranking above could not have been about.** Trap
    // 5's rule at the one place it bites here: a reader told a change is inside a `/UR3`'s
    // rights would otherwise have no way to know which of the rights that `/UR3` names were
    // never a candidate. The condition is what the *file* states, so a document granting only
    // rights this comparison recognises says nothing.
    let unreadable: Vec<String> = pdf_signature::revision::RIGHTS_NOT_RECOGNISED
        .iter()
        .filter(|(array, name)| granted_name(rights, array, name))
        .map(|(array, name)| format!("/{array} {name}"))
        .collect();
    if !unreadable.is_empty() {
        notes.push(format!(
            "that signature gives more rights than this program can recognise in a change, so \
             nothing is said of those (ISO 32000-2: that /UR3 also grants {}, and this program \
             cannot recognise {} in a changed object — Table 258 names {} rights and a comparison \
             of two revisions can see eight of them, so the ranking above is silent about the \
             rest rather than having ranked them)",
            unreadable.join(", "),
            if unreadable.len() == 1 {
                "that right"
            } else {
                "those rights"
            },
            23
        ));
    }
}

/// Table 258's array entry, asked of what the file actually granted.
fn granted_name(rights: &pdf_signature::signature::UsageRights, array: &str, name: &str) -> bool {
    let list = match array {
        "Document" => &rights.document,
        "Annots" => &rights.annots,
        "Form" => &rights.form,
        "Signature" => &rights.signature,
        _ => &rights.embedded_files,
    };
    list.iter().any(|entry| entry == name)
}

/// §12.8.2.2's `/P`, named as the table numbers it.
fn stated_level(level: pdf_signature::signature::Modification) -> String {
    use pdf_signature::signature::Modification;
    // exact words: said only inside the brackets that state a source.
    match level {
        Modification::None => "/P 1".to_owned(),
        Modification::FormFilling => "/P 2".to_owned(),
        Modification::FormFillingAndAnnotation => "/P 3".to_owned(),
        Modification::Unknown(level) => format!("/P {level}, which Table 257 does not define,"),
    }
}

/// What one changed object was taken to be, in words rather than as an enumeration.
///
/// The vocabulary is Table 257's, because that is the vocabulary the operations are stated in;
/// `pdf_signature::revision::Kind` carries the clause each of them rests on.
fn what_changed(kind: pdf_signature::revision::Kind) -> &'static str {
    use pdf_signature::revision::Kind;
    match kind {
        Kind::RestatedUnchanged => "written again saying exactly what they said",
        Kind::CrossReferenceStream => "a later save's own list of where things stand (§7.5.8)",
        Kind::ObjectStream => "what a later save packed its parts in (§7.5.7)",
        Kind::OutsideTheDocument => "something nothing in the document leads to (§7.7.1)",
        Kind::FieldFilledIn => "a form field filled in",
        Kind::FieldDrawnAgain => {
            "a form field drawn again with the value it had; where the update made it show something \
             else than that value, it is said below"
        }
        Kind::Signing => "a signature applied",
        Kind::SignatureUndone => "a signature taken away or changed",
        Kind::UnsignedSignatureField => {
            "a signature field added or removed with no signature in it"
        }
        Kind::TemplateInstantiated => "a page made from a pattern the document holds (§12.7.7)",
        Kind::FieldAppearance => "the picture of a field filled in",
        Kind::Annotation => "a note or mark made, taken away or changed",
        Kind::AnnotationAppearance => "the picture of a note or mark",
        Kind::ValidationMaterial => {
            "what is needed to check signatures later, or a time stamp (§12.8.4, §12.8.5: \
             validation material or a document timestamp)"
        }
        Kind::ExtensionDeclared => {
            "the document's own entry, saying that it uses something beyond the standard beside \
             that material (§7.12)"
        }
        Kind::DeclarationNotFollowed => {
            "the document's own entry, saying that it uses something beyond the standard (§7.12: \
             a developer extension in the catalog, whose update was looked for through a bounded \
             number of earlier states, with nothing found for or against it)"
        }
        Kind::ModificationDate => {
            "parts that say when the document was last changed, and otherwise what was said \
             before (§14.3.2, §14.3.3)"
        }
        Kind::CatalogReplaced => "the document's own entry, replaced by another",
        Kind::Unplaceable => "something whose place in the file cannot be read",
        Kind::SignatureAtTwoPlaces => {
            "of a signature shown at more than one place, the signature and the fields that show \
             it, which is no signing; a signature should stand in one place only (ISO 32000-2 \
             §12.7.5.5)"
        }
        Kind::SignatureFlags => {
            "the form's flags about its signatures (§12.7.3, Table 225), changed with no signature \
             applied that accounts for it"
        }
        Kind::Unclassified => "a change this program will not put a name to",
    }
}

/// Which objects these are, for a person, bounded the way the set that holds them is; and which
/// entries of the trailer, whose changes no object number names.
fn which(objects: &pdf_signature::revision::Objects) -> String {
    let numbers: Vec<String> = objects.named().iter().map(u32::to_string).collect();
    let entries: Vec<String> = objects
        .in_the_trailer()
        .iter()
        .map(|entry| format!("an entry at the end of the file (Table 15's /{entry})"))
        .collect();
    let numbered = (!numbers.is_empty()).then(|| format!("object(s) {}", numbers.join(", ")));
    numbered
        .into_iter()
        .chain(entries)
        .collect::<Vec<String>>()
        .join(" and ")
}

/// What a window is told of a signature whose signer nobody was asked about: no authority was named, or it
/// is a time stamp, whose authority is [`document_timestamps`]' question.
fn nobody_asked(
    signature: &pdf_signature::signature::Signature,
    asked: &Asked<'_>,
    mut findings: Vec<Finding>,
) -> Checked {
    let nobody = pdf_signature::verdict::Reservation::NoAnchorSupplied;
    let of_the_signer = (!signature.is_a_time_stamp())
        .then(|| signed::against_the_signer(&nobody, signature, asked.when.at()))
        .flatten();
    findings.push(of_the_signer.unwrap_or(Finding::NotAsked));
    Checked {
        findings,
        vouched_for: false,
    }
}

/// What this program can say about one signature: §12.8.1's first two questions, in that order.
///
/// Worded per case rather than by printing an enum, because the differences between the cases are
/// the whole of ADR 0215 and ADR 0229. Three of them are worth the words:
///
/// - a **mismatching** digest is a fact about this file and a **matching** one is the absence of
///   one kind of evidence against it, because the recorded digest sits beside the signature;
/// - a signature that **verifies** was made by whoever holds the key in a certificate *the file
///   itself supplied*, which is a real fact and is not "valid";
/// - and where the two disagree — a signature that verifies over a digest the bytes no longer
///   produce — the document is the thing that moved, which neither answer says on its own.
fn verdicts(
    signature: &pdf_signature::signature::Signature,
    document: &Document,
    asked: &Asked<'_>,
    notes: &mut Vec<String>,
) -> Checked {
    use pdf_signature::signature::Integrity;
    let integrity = signature.integrity(document.bytes());
    let authenticity = signature.authenticity(document.bytes());
    if !settled_by_the_key(integrity, &authenticity) {
        notes.push(changed(integrity));
        // The reader's own sentence about *why* the range could not be read, where it has one:
        // `RangeNotReadable` is the refusal by name and this is the name (ADR 0812).
        if integrity == Integrity::RangeNotReadable
            && let Some(failure) = document.bytes().read_failure()
        {
            notes.push(format!("the file on disk refused the read: {failure}"));
        }
    }
    if let Some(said) = verifies(&authenticity, integrity) {
        notes.push(said);
    }
    // **§12.8.1's third question, asked only where a host answered whom to believe.**
    // `Verdict::of` is the one function in this tree that can produce the word *valid*, and an
    // empty anchor set reaches `Reservation::NoAnchorSupplied` rather than any other answer — so
    // with no host input this adds nothing at all, which is what it added before anchors existed.
    // Nor is it asked here of a time stamp: whether its authority is one to believe is
    // [`document_timestamps`]' question, asked for the purpose a time-stamping certificate has
    // (RFC 3161 section 2.3) and not for the one a signer's has.
    // What the signature binds beside its digest: its range, measured against this file, and what
    // the comparison with its revision came to (ADR 3937).
    let binding = pdf_signature::verdict::Binding::of_range(signature, document.bytes())
        .with_later(asked.later);
    let mut findings = signed::against_the_signature(integrity, &binding, &authenticity);
    if (asked.anchors.is_empty() && asked.lists.is_empty()) || signature.is_a_time_stamp() {
        return nobody_asked(signature, asked, findings);
    }
    let verdict = listed_or_local(signature, integrity, &binding, &authenticity, asked);
    let verdict = verdict.under_policy(&policy_findings(
        signature,
        asked.copies,
        (asked.when.at(), asked.stamped),
        asked.material,
        asked.supplied,
    ));
    // **ETSI TS 119 312's assessment, for every signature whose path reached an anchor** — a
    // company's own as much as a listed one — and the owner's default constraint applied to it
    // (`doc/questions/A1172`, ADR 4011). The report is asked here, before the constraint can take
    // the `Valid` away, so a withheld word still has its reason said in full beside it.
    let suite_report = verdict
        .valid()
        .map(|valid| report_on(signature, &authenticity, valid, asked));
    let verdict = verdict.under_suites(
        suite_report
            .as_ref()
            .and_then(|report| report.security.as_ref()),
        asked.suites,
    );
    // **Which instant the path was asked about, and on whose word** — said whichever answer it is,
    // because "valid" without it reads as *valid now* and that is the one thing this program never
    // establishes. §12.8.4.2's own reason for a document security store is that a signature
    // outlives its certificate, so the instant is what decides whether an expired certificate or a
    // later revocation stops the word (ETSI EN 319 102-1 clause 5.5.4).
    let asked_at = asked_at(asked.when);
    let mut report = Vec::new();
    notes.push(match &verdict {
        pdf_signature::verdict::Verdict::Valid(valid) => {
            // ETSI TS 119 172-4 clause 4.4.2's level, which only a listed path has (ADR 2866).
            let level = pdf_signature::verdict::level::determine(
                valid,
                &pdf_signature::verdict::level::Asked {
                    signature,
                    integrity: &integrity,
                    binding: &binding,
                    authenticity: &authenticity,
                    lists: asked.lists,
                    material: asked.material,
                    timestamps: asked.timestamps,
                    rules: asked.rules,
                    stored: asked.stored,
                },
            );
            // REQ-4.5-01's whole report where a level was determined, which says the suite
            // among its items; the suite alone otherwise.
            if let Some(suite_report) = &suite_report {
                report = if level.is_some() {
                    applicability_sentences(suite_report)
                } else {
                    suite_sentence(suite_report, "ETSI TS 119 312")
                        .into_iter()
                        .collect()
                };
            }
            valid_sentence(valid, level.as_ref(), asked.since, &asked_at)
        }
        pdf_signature::verdict::Verdict::Reserved(reservation) => {
            // A path that reached an anchor and was stopped by its suite: the assessment is said.
            if let Some(suite_report) = &suite_report {
                report = suite_sentence(suite_report, "ETSI TS 119 312")
                    .into_iter()
                    .collect();
            }
            format!(
                "that signature is not called valid here{asked_at}, and this is the first thing \
                 that stopped it: {reservation}"
            )
        }
    });
    notes.extend(report);
    // ETSI TS 119 172-4 REQ-4.2-03 f), wherever lists were asked: a suite this program cannot
    // compute on leaves the signature indeterminate, and is named, rather than invalidating it.
    if !asked.lists.is_empty()
        && let pdf_signature::verdict::applicability::Cryptography::NotSupported { suite } =
            pdf_signature::verdict::applicability::Cryptography::of(&authenticity)
    {
        notes.push(unsupported_suite_sentence(&suite));
    }
    let vouched_for = verdict.valid().is_some();
    findings.extend(verdict.reservation().and_then(|reservation| {
        signed::against_the_signer(reservation, signature, asked.when.at())
    }));
    // What stopped the word before anybody was asked leaves the question open, and it is said so.
    if !vouched_for
        && !findings
            .iter()
            .any(|finding| finding.about() == crate::FindingAbout::WhoSigned)
    {
        findings.push(Finding::NotAsked);
    }
    Checked {
        findings,
        vouched_for,
    }
}

/// Whether the key answered what the digest could not.
///
/// **Question 1's answer can come from question 2**, and this is the one place it does. A
/// `SignerInfo` with no signed attributes signs the content itself, which for a detached signature
/// is the byte range — so nothing records the digest in the open (`UnderTheSignersKey`) and the
/// signature verifying *is* the answer. `bug854315.pdf` is the corpus's witness, and saying both
/// sentences there would be this program reporting a question it had just answered as
/// unanswerable.
fn settled_by_the_key(
    integrity: pdf_signature::signature::Integrity,
    authenticity: &pdf_signature::signature::Authenticity,
) -> bool {
    use pdf_signature::signature::{Authenticity, Integrity, Signed};
    matches!(
        (integrity, authenticity),
        (
            Integrity::UnderTheSignersKey,
            Authenticity::Verified {
                over: Signed::TheDocumentsBytes,
                ..
            } | Authenticity::NotUnderThatKey {
                over: Signed::TheDocumentsBytes,
                ..
            }
        )
    )
}

/// The verdict on one signature, through a trusted list's service where one issued the signer and
/// through the reader's own anchors otherwise.
///
/// **A listed path is asked first**, because it is the stronger statement and a reader's own anchor
/// may well be the same authority: ETSI TS 119 172-4 REQ-4.2-03 a) makes the services TS 119 615
/// clause 4.3 returns the anchors for an EU qualified signature, and a path to one of them is
/// reported as that. Where none reaches the word, the reader's own anchors are asked, and a path to
/// one of those is *locally valid* (`doc/questions/A800` item 3, ADR 2834). Where neither reaches
/// it, the reservation said is the listed one if a list named a service for this signer — that is
/// the answer the reader most needs to hear — and the local one otherwise.
fn listed_or_local(
    signature: &pdf_signature::signature::Signature,
    integrity: pdf_signature::signature::Integrity,
    binding: &pdf_signature::verdict::Binding,
    authenticity: &pdf_signature::signature::Authenticity,
    asked: &Asked<'_>,
) -> pdf_signature::verdict::Verdict {
    use pdf_signature::verdict::{Anchored, Verdict};
    let mut listed = None;
    // ETSI TS 119 172-4 REQ-4.4.2-01: clause 4.4 is asked at the best signature time.
    let services = pdf_signature::trusted_list::listed_anchors(
        asked.lists,
        signature,
        asked.stored,
        asked.when.at(),
    );
    for (listing, identities) in services {
        let parsed: Vec<_> = identities
            .iter()
            .filter_map(|der| pdf_signature::x509::parse(der).ok())
            .collect();
        let anchors = pdf_signature::trust::TrustAnchors::of(&parsed);
        // A listed identity that is the signing certificate itself closes the path, as
        // REQ-4.2-03 d) lets it for the EU validation `level::determine` runs; the reader's own
        // verdict is §12.8.3.4.5 (b)'s RFC 5280 validation, so the signer's validity is still
        // asked and its revocation is still owed to a host that requires it (ADR 4059).
        let trust = trust_as_of(
            signature,
            &anchors,
            asked,
            pdf_signature::trust::EndEntityAnchors::Current,
        );
        let verdict = match Anchored::listed(&trust, listing) {
            Some(anchored) => Verdict::reached(
                &integrity,
                binding,
                authenticity,
                &anchored,
                asked.acceptance,
                asked.timestamps,
                asked.when,
            ),
            None => Verdict::of(
                &integrity,
                binding,
                authenticity,
                &trust,
                asked.acceptance,
                asked.timestamps,
                asked.when,
            ),
        };
        if verdict.valid().is_some() {
            return verdict;
        }
        listed.get_or_insert(verdict);
    }
    let trust = trust_as_of(
        signature,
        asked.anchors,
        asked,
        pdf_signature::trust::EndEntityAnchors::IssuersOnly,
    );
    let local = Verdict::of(
        &integrity,
        binding,
        authenticity,
        &trust,
        asked.acceptance,
        asked.timestamps,
        asked.when,
    );
    match listed {
        Some(listed) if local.valid().is_none() => listed,
        _ => local,
    }
}

/// The signer's path, checked at the best signature time under the clause that time falls in.
///
/// §12.8.3.4.7 is the check at the reader's clock and §12.8.3.4.8 the check at the instant the
/// signature's own timestamp attribute established, and each states its own window on the
/// revocation material (`pdf_signature::revocation::Basis`). A document timestamp's instant is
/// §12.8.5's, which states neither window, and keeps the one both share (ADR 2968).
fn trust_as_of(
    signature: &pdf_signature::signature::Signature,
    anchors: &pdf_signature::trust::TrustAnchors<'_>,
    asked: &Asked<'_>,
    end_entity_anchors: pdf_signature::trust::EndEntityAnchors,
) -> pdf_signature::trust::Trust {
    use pdf_signature::revocation::{Basis, Issuance};
    use pdf_signature::verdict::Proof;
    let basis = match asked.when.proof() {
        Proof::NothingButTheReadersClock => Basis::CurrentTime,
        Proof::ThisSignaturesTimestampAttribute => Basis::PastTime,
        // §12.8.5's document timestamp, and any proof a later build names.
        _ => Basis::Unstated,
    };
    signature.trust_beside(
        asked.stored,
        anchors,
        asked.material,
        asked.when.at(),
        // The signer's key is asked about as a document signer's: RFC 5280 section 4.2.1.3's
        // `keyUsage`, where stated, admits it only with `digitalSignature` or `nonRepudiation`
        // (ADR 9335).
        pdf_signature::trust::Purpose::DocumentSigning,
        &pdf_signature::trust::PathInputs {
            revocation_issuance: Issuance {
                basis,
                ..Issuance::default()
            },
            end_entity_anchors,
            ..pdf_signature::trust::PathInputs::default()
        },
    )
}

/// What the signer's certificate states under ETSI EN 319 412-5, named by the statements' own
/// ASN.1 names and never as a level: those are the issuer's claims, which TS 119 615 clause 4.4
/// weighs against the list ([`qualification_sentence`] says what it found; ADR 2835, ADR 2853).
fn statements_sentence(stated: &pdf_signature::qc_statement::Stated) -> String {
    use pdf_signature::qc_statement::{QcType, Stated};
    match stated {
        Stated::Nothing => {
            "The signer's certificate makes none of the statements of ETSI EN 319 412-5".to_owned()
        }
        Stated::Unreadable(error) => format!(
            "The signer's certificate carries ETSI EN 319 412-5 statements that could not be read \
             ({error})"
        ),
        Stated::Read(read) => {
            let mut named = Vec::new();
            if read.compliance {
                named.push("QcCompliance (clause 4.2.1)".to_owned());
            }
            if read.sscd {
                named.push("QcSSCD (clause 4.2.2)".to_owned());
            }
            if let Some(types) = &read.types {
                let purposes: Vec<String> = types
                    .iter()
                    .map(|purpose| match purpose {
                        QcType::Esign => "esign".to_owned(),
                        QcType::Eseal => "eseal".to_owned(),
                        QcType::Web => "web".to_owned(),
                        QcType::Other(identifier) => identifier.clone(),
                        // A purpose a later build names is said by its absence of a name.
                        _ => "another purpose".to_owned(),
                    })
                    .collect();
                named.push(format!("QcType {} (clause 4.2.3)", purposes.join(", ")));
            }
            if let Some(countries) = &read.legislation {
                named.push(format!(
                    "QcCClegislation {} (clause 4.2.4)",
                    countries.join(", ")
                ));
            }
            for other in &read.others {
                named.push(format!("statement {other}"));
            }
            if named.is_empty() {
                "The signer's certificate carries an empty set of ETSI EN 319 412-5 statements"
                    .to_owned()
            } else {
                format!(
                    "The signer's certificate states, under ETSI EN 319 412-5, {} — its issuer's \
                     claims, which ETSI TS 119 615 clause 4.4 weighs against the list",
                    named.join("; ")
                )
            }
        }
        // Any standing of the statements a later build adds is said in the words that claim least.
        _ => "What the signer's certificate states under ETSI EN 319 412-5 is not said by this \
              build"
            .to_owned(),
    }
}

/// What ETSI TS 119 615 clauses 4.4 and 4.5 found for the signer's certificate, in the clauses'
/// own indications and named as being about the certificate: the signature's level is ETSI TS 119
/// 172-4 clause 4.4.2's join of these with the validation, which [`level_sentence`] says (ADRs
/// 2864, 2865, 2866).
fn qualification_sentence(
    qualification: &pdf_signature::trusted_list::determination::Qualification,
) -> String {
    use pdf_signature::trusted_list::determination::{QcStatus, Qualification};
    match qualification {
        Qualification::Determined {
            territory,
            sequence_number,
            determination,
            qscd,
        } => {
            let results: Vec<&str> = determination
                .results
                .iter()
                .map(|indication| indication.name())
                .collect();
            let status = match determination.status {
                QcStatus::Passed => "PROCESS_PASSED",
                QcStatus::PassedWithWarning => "PROCESS_PASSED_WITH_WARNING",
                QcStatus::Failed => "PROCESS_FAILED",
            };
            let found = if results.is_empty() {
                "no indication".to_owned()
            } else {
                results.join(", ")
            };
            let mut sentence = format!(
                "At the best signature time, ETSI TS 119 615 clause 4.4 over the trusted list of \
                 {territory} (sequence number {sequence_number}) finds the signer's certificate \
                 {found} ({status}"
            );
            if !determination.sub_status.is_empty() {
                let said: Vec<String> = determination
                    .sub_status
                    .iter()
                    .map(pdf_signature::trusted_list::determination::SubStatus::name)
                    .collect();
                sentence.push_str(": ");
                sentence.push_str(&said.join("; "));
            }
            sentence.push(')');
            // Clause 4.5's answer about the key, in its own indications (ADR 2865).
            let qscd_status = match qscd.status {
                QcStatus::Passed => "PROCESS_PASSED",
                QcStatus::PassedWithWarning => "PROCESS_PASSED_WITH_WARNING",
                QcStatus::Failed => "PROCESS_FAILED",
            };
            sentence.push_str(", and clause 4.5 finds its key ");
            sentence.push_str(
                qscd.result
                    .map_or("with no indication", |result| result.name()),
            );
            sentence.push_str(" (");
            sentence.push_str(qscd_status);
            if !qscd.sub_status.is_empty() {
                let said: Vec<String> = qscd
                    .sub_status
                    .iter()
                    .map(pdf_signature::trusted_list::determination::qscd::QscdSubStatus::name)
                    .collect();
                sentence.push_str(": ");
                sentence.push_str(&said.join("; "));
            }
            sentence.push_str(") — indications about the certificate, not the signature's level");
            sentence
        }
        Qualification::NoListForTerritory(territory) => format!(
            "No trusted list of {territory}, the territory the certificate's issuer names, was \
             supplied, so ETSI TS 119 615 clause 4.4 had no list to read"
        ),
        Qualification::IssuerStatesNoCountry => "The certificate's issuer names no country, so \
             ETSI TS 119 615 clause 4.4 names no list to read"
            .to_owned(),
        // The certificate not reading, and any answer a later build adds, is said in the words
        // that claim least.
        _ => "ETSI TS 119 615 clause 4.4 was not run for the signer's certificate".to_owned(),
    }
}

/// The sentence for a [`pdf_signature::verdict::Valid`], which says whose anchor made it sayable.
///
/// **Locally valid is said in those words** (`doc/questions/A800` item 3): a company's own
/// certificate is neither invalid nor the same thing as a service a Member State lists, and the
/// reader is owed which of the two it is. A listed service is named with its list, and how far the
/// list itself was authenticated is said: under the European Commission's list of trusted lists
/// (TS 119 615 clauses 4.1 and 4.2, ADR 2842), or on the word of whoever supplied it. The eIDAS
/// level is said only from TS 119 172-4 clause 4.4.2's own output, `level` ([`level_sentence`]),
/// so that a listing is never read as a qualified signature (ADRs 2835, 2866).
fn valid_sentence(
    valid: &pdf_signature::verdict::Valid,
    level: Option<&pdf_signature::verdict::Level>,
    since: Since,
    asked_at: &str,
) -> String {
    use pdf_signature::trusted_list::Authentication;
    use pdf_signature::verdict::Standing;
    let reached = format!(
        "{}, the signature verifies under the signer's key, and a certification path {} \
         certificate(s) long",
        since.words(),
        valid.path_length()
    );
    match valid.standing() {
        Standing::Listed(listing) => {
            let believed = match listing.authentication {
                Authentication::Authenticated {
                    lotl_sequence_number,
                } => format!(
                    "That list's own signature was authenticated under the European Commission's \
                     list of trusted lists (sequence number {lotl_sequence_number}), whose own \
                     signature was authenticated against the Official Journal's certificates \
                     (ETSI TS 119 615 clauses 4.1 and 4.2)"
                ),
                // Every other footing, and any a later build adds, is said in the words that
                // claim least.
                _ => "That list's own signature was not checked — it is believed because it came \
                      from the trusted lists you supplied"
                    .to_owned(),
            };
            format!(
                "that signature is valid under the trusted list of {} (sequence number {}): \
                 {reached} reaches the service \"{}\" of {}, which the list publishes as {} with \
                 the status {} when the signer's certificate was issued (ETSI TS 119 615 clause \
                 4.3){asked_at}. {believed}. {}. {}. {}",
                listing.territory,
                listing.sequence_number,
                listing.service,
                listing.provider,
                listing.service_type,
                listing.status_at_issue.as_deref().unwrap_or("none yet"),
                statements_sentence(&listing.statements),
                qualification_sentence(&listing.qualification),
                level_sentence(level)
            ) + &anchor_revocation_sentence(
                valid.path_length(),
                valid.revocation_issuer().is_some(),
                valid.revocation(),
            )
            .map_or_default(|said| format!(". {said}"))
        }
        // Every other standing — the reader's own anchors, and any a later build adds — is said
        // in the local words, which never claim more than the reader's own setting granted.
        _ => format!(
            "that signature is locally valid: {reached} reaches an authority your own trust \
             setting names, and none a trusted list publishes (RFC 5280 section 6.1){asked_at}. It \
             is valid to whoever trusts that authority — a company's own, for instance — and it is \
             your anchors that make the word sayable"
        ),
    }
}

/// Where the signer's certificate is itself the listed identity, which revocation was asked and
/// through what (ADR 4160): a path of no certificates has no issuer on it, so the status is asked
/// through the certificate the document carries that issued it, from the CRLs and OCSP responses
/// the document holds — this program fetches none — and what that issuer leaves unvalidated is
/// said beside it (ADR 9238). `issuer_carried` is whether the document
/// carries that certificate ([`pdf_signature::verdict::Valid::revocation_issuer`]). `None` on a
/// path of one or more certificates, whose revocation is the path's.
fn anchor_revocation_sentence(
    path_length: usize,
    issuer_carried: bool,
    revocation: &pdf_signature::revocation::Revocation,
) -> Option<String> {
    use pdf_signature::revocation::{Evidence, Revocation};
    const ANCHOR: &str = "The signer's own certificate is the identity the list publishes";
    const CLAUSE: &str = "(RFC 5280 section 6.1.3 (a)(3), ETSI EN 319 102-1 clause 5.2.6.4)";
    // What the route cannot vouch for, said wherever it was taken (ADR 9238).
    const UNVALIDATED: &str = ". That certificate is the one whose key signed the signer's, but \
        nothing validated its own certificate or asked its own status: section 6.3.3 (f) wants \
        the list's issuer to reach the signer's anchor, and no path can end at an end-entity \
        certificate";
    if path_length != 0 {
        return None;
    }
    let evidence = |from: &Evidence| match from {
        Evidence::CertificateRevocationList => "a CRL",
        Evidence::OcspResponse => "an OCSP response",
        // Any kind a later build adds, in the words that claim least.
        _ => "material",
    };
    Some(match (issuer_carried, revocation) {
        (false, _) => format!(
            "{ANCHOR}, and its revocation was not asked: the document carries no certificate that \
             issued it {CLAUSE}"
        ),
        (true, Revocation::NotChecked) => format!(
            "{ANCHOR}, and its revocation was not asked: the document carries the certificate \
             that issued it but no CRL or OCSP response {CLAUSE}"
        ),
        (true, Revocation::Good { from, .. }) => format!(
            "{ANCHOR}, and its revocation was asked through the certificate that issued it, which \
             the document carries: {} the document holds says it is not revoked {CLAUSE}\
             {UNVALIDATED}",
            evidence(from)
        ),
        (true, Revocation::Unknown { why, .. }) => format!(
            "{ANCHOR}, and its revocation was asked through the certificate that issued it, which \
             the document carries, and the document's material does not answer: {why} {CLAUSE}\
             {UNVALIDATED}"
        ),
        // A revocation after the instant the signature was validated at (EN 319 102-1 clause
        // 5.5.4 step 4) a)), and any answer a later build adds.
        (true, _) => format!(
            "{ANCHOR}, and its revocation was asked through the certificate that issued it, which \
             the document carries, from the CRLs and OCSP responses the document holds {CLAUSE}\
             {UNVALIDATED}"
        ),
    })
}

/// Which of ETSI TS 119 172-4 REQ-4.2-03's constraints a validation did not meet, each said apart so
/// that a missing signed reference is not read as a stale revocation (review 2388 Y12, ADR 9283).
fn unmet_constraints(validation: pdf_signature::verdict::level::Validation) -> &'static str {
    match (
        validation.references_its_certificate,
        validation.status_checked_and_fresh,
    ) {
        (false, false) => {
            "nothing the signer signed references the signing certificate (h), and the revocation \
             status was not established from information fresh at the best signature time under \
             the chosen applicability rules (c)"
        }
        (false, true) => "nothing the signer signed references the signing certificate (h)",
        // `NotQualified` is the join's answer only where the validation did not pass, so the
        // pair that met both is never asked of here; it is worded as the status run all the same.
        (true, _) => {
            "the revocation status was not established from information fresh at the best \
             signature time under the chosen applicability rules (c)"
        }
    }
}

/// ETSI TS 119 172-4 clause 4.4.2's answer for a listed valid signature, with the requirement that
/// decided it and Annex A's type where the outputs support one — the only place a report says
/// "qualified" about a signature (ADRs 2835, 2866).
fn level_sentence(level: Option<&pdf_signature::verdict::Level>) -> String {
    use pdf_signature::verdict::level::{Answer, Purpose, Requirement, Type};
    let Some(level) = level else {
        // A listed path whose service the level's run did not find again, or any answer a later
        // build adds, is said in the words that claim least.
        return "Whether this is a qualified electronic signature or seal was not determined"
            .to_owned();
    };
    let of = |purpose| match purpose {
        Purpose::Signature => "signatures",
        Purpose::Seal => "seals",
    };
    let requirement = level.decided_by.name();
    let mut sentence = match (level.answer, level.decided_by, level.certificate) {
        (Answer::Qualified(Purpose::Signature), ..) => format!(
            "ETSI TS 119 172-4 clause 4.4.2 determines this signature technically suitable to \
             implement an EU qualified electronic signature (QES, {requirement})"
        ),
        (Answer::Qualified(Purpose::Seal), ..) => format!(
            "ETSI TS 119 172-4 clause 4.4.2 determines this signature technically suitable to \
             implement an EU qualified electronic seal ({requirement})"
        ),
        (Answer::NotQualified, _, certificate) => format!(
            "The signer's certificate is an EU qualified certificate for electronic {} and its key \
             is in a qualified creation device, but the validation under ETSI TS 119 172-4 \
             REQ-4.2-03's constraints did not pass ({}), so this is not determined as an EU \
             qualified electronic signature or seal ({requirement})",
            certificate.map_or("signatures or seals", of),
            unmet_constraints(level.validation)
        ),
        (_, Requirement::Device, Some(purpose)) => format!(
            "The signer's certificate is an EU qualified certificate for electronic {} \
             (REQ-4.4.2-02), but its key is not determined to be in a qualified creation device, \
             so ETSI TS 119 172-4 determines the signature indeterminate — neither an EU qualified \
             electronic signature nor seal ({requirement})",
            of(purpose)
        ),
        // REQ-4.4.2-02 b), and any branch a later build adds.
        _ => format!(
            "The signer's certificate is not determined an EU qualified certificate for electronic \
             signatures or seals at the best signature time, so ETSI TS 119 172-4 determines the \
             signature indeterminate — neither an EU qualified electronic signature nor seal \
             ({requirement})"
        ),
    };
    if let Some(kind) = level.annex_a() {
        let named = match kind {
            Type::QualifiedSignature => "an EU qualified electronic signature",
            Type::QualifiedSeal => "an EU qualified electronic seal",
            Type::AdvancedSignatureOnQualifiedCertificate => {
                "an advanced electronic signature supported by an EU qualified certificate \
                 (AdES/QC)"
            }
            Type::AdvancedSealOnQualifiedCertificate => {
                "an advanced electronic seal supported by an EU qualified certificate"
            }
            Type::Advanced => "an advanced electronic signature or seal (AdES)",
        };
        sentence.push_str("; its type is ");
        sentence.push_str(named);
        if let Some(identifier) = kind.identifier() {
            sentence.push_str(" (Annex A, ");
            sentence.push_str(identifier);
            sentence.push(')');
        } else {
            sentence.push_str(" (Annex A)");
        }
    }
    sentence
}

/// ETSI TS 119 172-4 REQ-4.5-01's report beside a listed signature's level: a), b) with c), d), f)
/// and h), each a sentence naming its item (ADR 2872).
///
/// a)'s scope is the clause's own heading and sentence, which the owner had carried as printed
/// (`doc/questions/A855`, ADR 2897); h)'s potential security issues are the assessment against
/// ETSI TS 119 312's tables, each naming the table or clause that failed (ADR 2896).
fn applicability_sentences(report: &pdf_signature::verdict::applicability::Report) -> Vec<String> {
    let mut sentences = vec![format!(
        "The level above comes from the check ETSI TS 119 172-4 REQ-4.5-01 a) names, in its \
         words: \"{}\" — \"{}\"",
        report.scope.heading(),
        report.scope.text()
    )];
    sentences.push(signer_sentence(&report.signer));
    sentences.push(times_sentence(&report.times));
    sentences.push(freshness_sentence(report.freshness.as_ref()));
    sentences.push(attributes_sentence(&report.attributes));
    sentences.extend(
        report
            .attributes
            .iter()
            .flat_map(|attribute| &attribute.assertions)
            .enumerate()
            .map(|(index, assertion)| assertion_sentence(index.saturating_add(1), assertion)),
    );
    sentences.extend(suite_sentence(report, "REQ-4.5-01 h)"));
    sentences
}

/// The instant a path was asked about and on whose word, as the clause a verdict's sentence ends
/// with.
fn asked_at(when: BestSignatureTime) -> String {
    format!(
        ", as of {}, which {}",
        moment(when.at()),
        match when.proof() {
            Proof::ADocumentTimestamp => "a document timestamp over it established (§12.8.4.2)",
            Proof::ThisSignaturesTimestampAttribute =>
                "this signature's own timestamp attribute established (§12.8.3.4.8)",
            // Every other answer, this build's one and any a later one adds: nothing proved the
            // signature existed earlier, so the instant is simply the clock the host supplied.
            _ => "is the clock this reader was given, nothing having proven an earlier moment",
        }
    )
}

/// ETSI TS 119 172-4 REQ-4.5-01's report on a signature whose path reached an anchor: the whole
/// of it where a level was determined, its suite and ETSI TS 119 312's assessment otherwise.
fn report_on(
    signature: &pdf_signature::signature::Signature,
    authenticity: &pdf_signature::signature::Authenticity,
    valid: &pdf_signature::verdict::Valid,
    asked: &Asked<'_>,
) -> pdf_signature::verdict::applicability::Report {
    pdf_signature::verdict::applicability::Report::of(
        &pdf_signature::verdict::applicability::Asked {
            signature,
            authenticity,
            when: valid.when(),
            chain: asked.chain,
            index: asked.index,
            material: asked.material,
            stored: asked.stored,
            anchors: asked.anchors,
            now: asked.now,
            signatures: asked.signatures,
            lists: asked.lists,
            path: valid.keys(),
            responders: valid.responders(),
            revocation_issued: valid.revocation_issued(),
            revocation_issuer: valid.revocation_issuer().copied(),
        },
    )
}

/// The suite a signature was made with and ETSI TS 119 312's assessment of it, citing `clause` —
/// REQ-4.5-01 h) inside the EU report, TS 119 312 itself beside any other anchored signature
/// (`doc/questions/A1172`). `None` where the report reached no suite.
fn suite_sentence(
    report: &pdf_signature::verdict::applicability::Report,
    clause: &str,
) -> Option<String> {
    use pdf_signature::verdict::applicability::Cryptography;
    let Cryptography::Suite {
        digest,
        family,
        key_bits,
    } = &report.cryptography
    else {
        return None;
    };
    let mut sentence = format!(
        "It was made with {} under {} with a {key_bits}-bit key ({clause})",
        digest.name(),
        family.name()
    );
    if let Some(assessment) = &report.security {
        sentence.push_str(". ");
        sentence.push_str(&security_sentence(assessment));
    }
    Some(sentence)
}

/// REQ-4.5-01 h)'s potential security issues, against ETSI TS 119 312, each naming the table or
/// clause it failed — which the item asks to be indicated clearly.
#[expect(
    clippy::too_many_lines,
    reason = "one exhaustive match, one sentence per issue, so that an issue added to TS 119 312's \
              assessment cannot reach the reader unworded"
)]
fn security_sentence(
    assessment: &pdf_signature::verdict::applicability::ts_119_312::Assessment,
) -> String {
    use pdf_signature::verdict::applicability::ts_119_312::{
        Class, Issue, KeyRole, Moment, Parameter, Rule, SOURCE,
    };
    let whose = |role: KeyRole| match role {
        KeyRole::Signer => "signer".to_owned(),
        KeyRole::CertificationAuthority { position } => {
            format!("certification authority at position {position} of the path")
        }
        KeyRole::OcspResponder { about } => {
            format!("OCSP responder about the certificate at position {about} of the path")
        }
        KeyRole::TimeStampingUnit => "time-stamping unit".to_owned(),
        KeyRole::TimeStampingAuthority { position } => {
            format!("certification authority at position {position} of a time-stamping unit's path")
        }
        KeyRole::TimeStampingResponder { about } => format!(
            "OCSP responder about the certificate at position {about} of a time-stamping unit's \
             path"
        ),
    };
    let what = |rule: Rule| match rule {
        Rule::HashFunctions => "digest",
        Rule::SignatureAlgorithms => "signature algorithm",
        Rule::Curves => "curve",
        Rule::SignatureSuites | Rule::EqualLengths => "combination of digest and algorithm",
        Rule::RsaKeySizes => "modulus's size",
        Rule::DsaKeySizes => "key's sizes",
        Rule::TimeStampImprints => "time-stamp token's imprint hash",
        Rule::SignerKeyLifetime => "signer's key",
    };
    let phase_out = |class: Class| match class {
        Class::Recommended => String::new(),
        Class::Legacy {
            year,
            extendable: true,
        } => format!("phased out on 31 December {year} unless a later release extends it"),
        Class::Legacy {
            year,
            extendable: false,
        } => format!("phased out no later than 31 December {year}"),
    };
    if assessment.issues.is_empty() {
        return format!(
            "Against {SOURCE}, every part of that suite is recommended and it raises no potential \
             security issue"
        );
    }
    let issues: Vec<String> = assessment
        .issues
        .iter()
        .map(|issue| match *issue {
            Issue::NotListed(rule) => format!(
                "{} lists no row for its {}, so the document does not admit it",
                rule.citation(),
                what(rule)
            ),
            Issue::Legacy { rule, entry, class } => format!(
                "{} lists its {} {entry} as legacy, {}",
                rule.citation(),
                what(rule),
                phase_out(class)
            ),
            Issue::PhasedOut {
                rule,
                entry,
                class,
                by,
            } => format!(
                "{} lists its {} {entry} as legacy, {}, which had passed by {}",
                rule.citation(),
                what(rule),
                phase_out(class),
                match by {
                    Moment::BestSignatureTime => "the best signature time",
                    Moment::Validation => "this validation, though not by the best signature time",
                }
            ),
            Issue::UnequalLengths {
                hash_bits,
                curve_bits,
            } => format!(
                "{} recommends an elliptic-curve suite only where the digest's output is as long \
                 as the curve's key, and here it is {hash_bits} bits against {curve_bits}",
                Rule::EqualLengths.citation()
            ),
            Issue::SubgroupNotMeasured => format!(
                "{} was not asked, because the DSA key's q could not be measured",
                Rule::DsaKeySizes.citation()
            ),
            Issue::KeyOutlived {
                rule,
                entry,
                class,
                not_after,
            } => format!(
                "{} asks the signer's key to remain suitable until its certificate's notAfter, \
                 {}, and {} lists its {} {entry} as legacy, {}, which is \
                 before it",
                Rule::SignerKeyLifetime.citation(),
                moment(not_after),
                rule.citation(),
                what(rule),
                phase_out(class)
            ),
            Issue::ValidityNotRead => format!(
                "{} was not asked, because the signer's certificate's validity did not read",
                Rule::SignerKeyLifetime.citation()
            ),
            Issue::OtherKeyOutlived {
                key,
                rule,
                entry,
                class,
                until,
            } => format!(
                "clause 9.5 asks the key of the {} to resist until {}, the \
                 latest notAfter of its certificate and of those relying on it, and {} lists its \
                 {} {entry} as legacy, {}, which is before it",
                whose(key),
                moment(until),
                rule.citation(),
                what(rule),
                phase_out(class)
            ),
            Issue::OtherKeyNotListed { key, rule } => format!(
                "{} lists no row for the {} of the {}, so the document does not admit it and clause \
                 9.5 could not ask how long it resists",
                rule.citation(),
                what(rule),
                whose(key)
            ),
            Issue::OtherKeyValidityNotRead { key } => format!(
                "clause 9.5 was not asked of the key of the {}, because its certificate's validity did \
                 not read",
                whose(key)
            ),
            Issue::WeakerThanCertified {
                certifier,
                certified,
                parameter,
                certifier_bits,
                certified_bits,
            } => format!(
                "clause 9.5 requires the key of the {} to be at least as strong as the key of \
                 the {} it certifies, and its {} is {certifier_bits} bits against {certified_bits}",
                whose(certifier),
                whose(certified),
                match parameter {
                    Parameter::Modulus => "modulus",
                    Parameter::Prime => "prime p",
                    Parameter::Subgroup => "subgroup order q",
                    Parameter::CurveKeySize => "curve's key size",
                }
            ),
            Issue::NotCompared {
                certifier,
                certified,
            } => format!(
                "clause 9.5 requires the key of the {} to be at least as strong as the key of \
                 the {} it certifies, and the two are of families the document gives no common measure \
                 for, so they were not compared",
                whose(certifier),
                whose(certified)
            ),
        })
        .collect();
    format!(
        "Against {SOURCE}, its potential security issues: {}",
        issues.join("; ")
    )
}

/// REQ-4.5-01 b) and c): the signer as its certificate represents it, and whether it is a
/// pseudonym.
fn signer_sentence(
    signer: &Result<
        pdf_signature::verdict::applicability::Signer,
        pdf_signature::trust::names::Unreadable,
    >,
) -> String {
    use pdf_signature::trust::names::{Name, form_word};
    let signer = match signer {
        Ok(signer) => signer,
        Err(why) => {
            return format!(
                "The signer's certificate's names could not be read for the report ({why}), so \
                 who it represents is not said here (REQ-4.5-01 b))"
            );
        }
    };
    let subject = signer
        .subject
        .iter()
        .map(|attribute| {
            format!(
                "{}={}",
                attribute_short_name(&attribute.kind),
                attribute
                    .text
                    .as_deref()
                    .unwrap_or("(a value that is not text)")
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let alternative = if signer.alternative_names.is_empty() {
        "no subject alternative name".to_owned()
    } else {
        let names = signer
            .alternative_names
            .iter()
            .map(|name| match name {
                Name::Rfc822(text) | Name::Dns(text) | Name::Uri(text) => {
                    format!("{} {text}", form_word(name.form()))
                }
                // A directory name, an address, or a form this program does not decode is named
                // by its form alone.
                _ => form_word(name.form()).to_owned(),
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("the subject alternative names {names}")
    };
    let pseudonym = match &signer.pseudonym {
        Some(pseudonym) => format!(
            "The signer used a pseudonym, \"{pseudonym}\": the certificate's subject states it in \
             place of a name (REQ-4.5-01 c))"
        ),
        None => "The certificate states no pseudonym (REQ-4.5-01 c))".to_owned(),
    };
    format!(
        "The signer, as the signing certificate represents it: the subject {subject}, and \
         {alternative} (REQ-4.5-01 b)). {pseudonym}"
    )
}

/// The short names of RFC 4514 section 3 and of X.520 for the attributes a qualified certificate's
/// subject carries (ETSI EN 319 412-2 clause 4.2.4, EN 319 412-3 clause 4.2.1), and the dotted
/// identifier for any other.
fn attribute_short_name(kind: &str) -> &str {
    match kind {
        "2.5.4.3" => "CN",
        "2.5.4.4" => "surname",
        "2.5.4.5" => "serialNumber",
        "2.5.4.6" => "C",
        "2.5.4.7" => "L",
        "2.5.4.8" => "ST",
        "2.5.4.10" => "O",
        "2.5.4.11" => "OU",
        "2.5.4.12" => "title",
        "2.5.4.42" => "givenName",
        "2.5.4.65" => "pseudonym",
        "2.5.4.97" => "organizationIdentifier",
        "1.2.840.113549.1.9.1" => "emailAddress",
        other => other,
    }
}

/// REQ-4.5-01 d) iii) 3): whether a token is an EU qualified time stamp, as ETSI TS 119 615 clause
/// 4.7 answered — its `QTST-Results`, `QTST-Status` and `QTST-Sub-Status` in the clause's own
/// spelling — or why it was not asked.
fn eu_qualified_words(eu_qualified: &pdf_signature::verdict::applicability::EuQualified) -> String {
    use pdf_signature::trusted_list::time_stamp::Answer;
    use pdf_signature::verdict::applicability::EuQualified;
    match eu_qualified {
        EuQualified::NoListSupplied => {
            "whether it is an EU qualified time stamp was not determined: no trusted list was \
             given (ETSI TS 119 615 clause 4.7)"
                .to_owned()
        }
        EuQualified::TokenNotEstablished => {
            "whether it is an EU qualified time stamp was not determined, because ETSI TS 119 615 \
             clause 4.7 answers only for a token that is valid and this one's time was not \
             established"
                .to_owned()
        }
        EuQualified::NoCertificate => {
            "whether it is an EU qualified time stamp was not determined: the token names no \
             certificate this reader can read (ETSI TS 119 615 clause 4.6's CERT)"
                .to_owned()
        }
        EuQualified::Determined(Answer::NoListForTerritory(territory)) => format!(
            "whether it is an EU qualified time stamp was not determined: its authority's \
             certificate names {territory}, and no trusted list of {territory} was given (ETSI TS \
             119 615 clause 4.7)"
        ),
        EuQualified::Determined(Answer::Determined(outputs)) => {
            let sub: Vec<String> = outputs
                .sub_status
                .iter()
                .map(pdf_signature::trusted_list::time_stamp::SubStatus::name)
                .collect();
            format!(
                "ETSI TS 119 615 clause 4.7 answers {} with {}{}{}",
                outputs.results.name(),
                match outputs.status {
                    pdf_signature::trusted_list::Status::Passed => "PROCESS_PASSED",
                    pdf_signature::trusted_list::Status::Failed => "PROCESS_FAILED",
                },
                if sub.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", sub.join(", "))
                },
                outputs
                    .country
                    .as_deref()
                    .map_or_else(String::new, |country| format!(
                        " by the trusted list of {country}"
                    )),
            )
        }
        _ => "whether it is an EU qualified time stamp was not determined".to_owned(),
    }
}

/// REQ-4.5-01 d) i): the time-stamping services the host's lists publish for a token's authority,
/// or their absence, which the item asks the report to express; nothing where no list was given.
fn listed_words(
    eu_qualified: &pdf_signature::verdict::applicability::EuQualified,
    listed: &[pdf_signature::trusted_list::time_stamp::ListedAuthority],
) -> String {
    if *eu_qualified == pdf_signature::verdict::applicability::EuQualified::NoListSupplied {
        return "whether its authority is in an EU trusted list was not asked: no list was given"
            .to_owned();
    }
    if listed.is_empty() {
        return "its authority is absent from every trusted list given as a time-stamping service \
                (of type TSA/QTST or TSA, REQ-4.5-01 d) i), ETSI TS 119 615 clause 4.3)"
            .to_owned();
    }
    let services: Vec<String> = listed
        .iter()
        .map(|service| {
            format!(
                "\"{}\" of \"{}\" in the list of {}, of type {}{}",
                service.service,
                service.provider,
                service.territory,
                service.service_type,
                service.status_at_generation.as_deref().map_or_else(
                    || ", with no status at the token's generation time".to_owned(),
                    |status| format!(", {status} at the token's generation time")
                ),
            )
        })
        .collect();
    format!(
        "its authority is listed as the time-stamping service {} (REQ-4.5-01 d) i), ETSI TS 119 \
         615 clause 4.3)",
        services.join("; ")
    )
}

/// REQ-4.5-01 i): how long before or after the best signature time the revocation information
/// that decided the signing certificate's status was issued (ADR 4013).
fn freshness_sentence(
    freshness: Option<&pdf_signature::verdict::applicability::Freshness>,
) -> String {
    let Some(freshness) = freshness else {
        return "No revocation status information decided the signing certificate's status, so \
                there is no freshness to state (REQ-4.5-01 i))"
            .to_owned();
    };
    let seconds = freshness.seconds_after_best_signature_time();
    format!(
        "The revocation status information that decided the signing certificate's status was \
         issued {}, {} seconds {} the best signature time (REQ-4.5-01 i))",
        moment(freshness.issued),
        seconds.unsigned_abs(),
        if seconds < 0 { "before" } else { "after" }
    )
}

/// REQ-4.5-01 d): each time that bears on the signature with its evidential relevance and
/// assurance, in the clause's order.
fn times_sentence(times: &[pdf_signature::verdict::applicability::Timing]) -> String {
    use pdf_signature::verdict::applicability::{Assurance, ClaimedIn, TimeKind};
    let said = times
        .iter()
        .map(|time| {
            let at = pdf_signature::policy_rules::duration::utc(time.at);
            let what = match time.kind {
                TimeKind::ClaimedSigningTime(ClaimedIn::SigningTimeAttribute) => {
                    format!("the claimed signing time {at} in its signingTime attribute")
                }
                TimeKind::ClaimedSigningTime(ClaimedIn::Dictionary) => {
                    format!("the claimed signing time {at} in the file")
                }
                TimeKind::DocumentTimestamp => format!("a document timestamp's time {at}"),
                TimeKind::SignatureTimestamp => format!("its signature timestamp's time {at}"),
                TimeKind::Revocation { suspended: true } => {
                    format!("the suspension of the signer's certificate at {at}")
                }
                TimeKind::Revocation { suspended: false } => {
                    format!("the revocation of the signer's certificate at {at}")
                }
                TimeKind::RevocationNotSearched { why } => format!(
                    "a revocation list about the signer's certificate issued at {at}, not searched \
                     for it because {}, so whether it revokes the certificate is not known",
                    why.words()
                ),
                TimeKind::ListIssued { next_update } => format!(
                    "a revocation list about the signer's certificate issued at {at}{}",
                    next(next_update)
                ),
                TimeKind::DeltaListSetAside { next_update } => format!(
                    "a delta revocation list about the signer's certificate issued at {at}{}, set \
                     aside because this program does not apply delta lists (RFC 5280 section \
                     6.3.1 (b)'s use-deltas is false here), so it decided nothing unless it names \
                     the certificate",
                    next(next_update)
                ),
                TimeKind::ResponseProduced { next_update } => format!(
                    "an OCSP response about the signer's certificate produced at {at}{}",
                    next(next_update)
                ),
                TimeKind::BestSignatureTime => format!("the best signature time {at}"),
            };
            let assurance = match &time.assurance {
                Assurance::Claimed => "a claim by the signer, which proves nothing".to_owned(),
                Assurance::Token {
                    established,
                    policy,
                    accuracy,
                    eu_qualified,
                    listed,
                } => format!(
                    "{}, under the time-stamping policy {}, {}; {}; {}",
                    if *established {
                        "established by the token's validation"
                    } else {
                        "not established"
                    },
                    if policy.is_empty() {
                        "that does not decode"
                    } else {
                        policy
                    },
                    accuracy.map_or_else(
                        || "stating no accuracy".to_owned(),
                        |accuracy| format!("accurate to {} microseconds", accuracy.micros_total())
                    ),
                    eu_qualified_words(eu_qualified),
                    listed_words(eu_qualified, listed),
                ),
                Assurance::StatedBy(evidence) => format!("as {} states it", evidence.name()),
                Assurance::StatedUnchecked(evidence) => format!(
                    "as {} under its issuer's name states it, whose signature this program could \
                     not check, so whether the issuer made it is not known",
                    evidence.name()
                ),
                Assurance::StatedUnderTheName(evidence) => format!(
                    "as {} under its issuer's name states it, signed by the key of another \
                     certificate of that name and not by the one that issued the signer's, so \
                     whether the issuer made it is not known",
                    evidence.name()
                ),
                Assurance::Best(proof) => match proof {
                    Proof::ADocumentTimestamp => "fixed by a document timestamp".to_owned(),
                    Proof::ThisSignaturesTimestampAttribute => {
                        "fixed by this signature's timestamp attribute".to_owned()
                    }
                    _ => "the clock this reader was given, nothing having proven an earlier one"
                        .to_owned(),
                },
            };
            format!("{what} ({assurance})")
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!("The times that bear on it (REQ-4.5-01 d)): {said}")
}

/// A `nextUpdate`, where one is stated.
fn next(next_update: Option<pdf_signature::x509::Instant>) -> String {
    next_update.map_or_else(
        || ", stating no next update".to_owned(),
        |at| {
            format!(
                ", next update {}",
                pdf_signature::policy_rules::duration::utc(at)
            )
        },
    )
}

/// REQ-4.5-01 f): the signer's attributes, signed and unsigned.
fn attributes_sentence(
    attributes: &[pdf_signature::verdict::applicability::SignatureAttribute],
) -> String {
    let list = |signed: bool| {
        let named: Vec<String> = attributes
            .iter()
            .filter(|attribute| attribute.signed == signed)
            .map(|attribute| {
                let mut said = attribute
                    .name
                    .map_or_else(|| attribute.identifier.clone(), str::to_owned);
                if let Some((identifier, name)) = &attribute.commitment {
                    said = format!(
                        "{said}, committing to {}",
                        name.map_or_else(|| identifier.clone(), str::to_owned)
                    );
                }
                said
            })
            .collect();
        if named.is_empty() {
            "none".to_owned()
        } else {
            named.join(", ")
        }
    };
    format!(
        "Its attributes (REQ-4.5-01 f)): signed — {}; unsigned — {}",
        list(true),
        list(false)
    )
}

/// One SAML assertion a `signer-attributes-v2` carries, as ETSI EN 319 102-1 clause 5.2.8.4.2.7
/// makes it available: what it says, and whether its signature was verified (ADR 2922). An
/// assertion whose signature is invalid has its contents withheld, as SAML 2.0 core section 2.3.3
/// forbids relying on them.
fn assertion_sentence(
    ordinal: usize,
    assertion: &pdf_signature::verdict::applicability::CarriedAssertion,
) -> String {
    use pdf_signature::saml::SignatureCheck;
    use pdf_signature::verdict::applicability::AssertionKind;
    let member = match &assertion.kind {
        AssertionKind::Claimed => "a claimed SAML assertion (ETSI EN 319 122-1 clause 5.2.6.2)",
        AssertionKind::Signed => "a signed SAML assertion (ETSI EN 319 122-1 clause 5.2.6.3)",
        AssertionKind::OtherForm(identifier) => {
            return format!(
                "Signer assertion {ordinal}: a signed assertion of form {identifier}, which ETSI \
                 EN 319 122-1 does not define, so it is not read"
            );
        }
    };
    let Some(saml) = &assertion.saml else {
        return format!("Signer assertion {ordinal}: {member} that carries no assertion");
    };
    let read = match &saml.assertion {
        Ok(read) => read,
        Err(why) => {
            return format!("Signer assertion {ordinal}: {member} that cannot be read: {why}");
        }
    };
    let signature = match &saml.signature {
        SignatureCheck::Unsigned => "it is not signed, so it is the signer's claim".to_owned(),
        SignatureCheck::Verified(_) => {
            let by = assertion.signer.as_ref().map_or_else(
                || "a certificate whose names do not read".to_owned(),
                |signer| {
                    signer
                        .subject
                        .iter()
                        .map(|attribute| {
                            format!(
                                "{}={}",
                                attribute_short_name(&attribute.kind),
                                attribute
                                    .text
                                    .as_deref()
                                    .unwrap_or("(a value that is not text)")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                },
            );
            format!(
                "its signature verifies under the certificate it carries, of {by}, which this \
                 report does not chain to any anchor"
            )
        }
        SignatureCheck::Failed(why) if saml.signature.is_invalid() => {
            return format!(
                "Signer assertion {ordinal}: {member} issued by {}, whose signature is invalid \
                 ({why}); SAML 2.0 core section 2.3.3 forbids relying on its contents, so they \
                 are not shown",
                read.issuer
            );
        }
        SignatureCheck::Failed(why) => format!("its signature is unverified, not valid: {why}"),
    };
    let interval = match (&read.not_before, &read.not_on_or_after) {
        (None, None) => String::new(),
        (start, end) => format!(
            ", valid from {} until {}",
            start
                .as_ref()
                .map_or("any time", |(spelled, _)| spelled.as_str()),
            end.as_ref()
                .map_or("no expiry", |(spelled, _)| spelled.as_str())
        ),
    };
    let attributes = if read.attributes.is_empty() {
        "no attribute".to_owned()
    } else {
        read.attributes
            .iter()
            .map(|attribute| {
                let name = attribute.friendly_name.as_ref().map_or_else(
                    || attribute.name.clone(),
                    |friendly| format!("{friendly} ({})", attribute.name),
                );
                format!("{name} = {}", attribute.values.join(" | "))
            })
            .collect::<Vec<_>>()
            .join("; ")
    };
    let encrypted = if read.encrypted_attributes > 0 {
        format!(
            ", and {} encrypted attribute(s) this program does not open",
            read.encrypted_attributes
        )
    } else {
        String::new()
    };
    format!(
        "Signer assertion {ordinal}: {member} issued by {} at {} about {}{interval}: \
         {attributes}{encrypted}; {signature}",
        read.issuer,
        read.issue_instant,
        read.subject.as_deref().unwrap_or("no stated subject")
    )
}

/// ETSI TS 119 172-4 REQ-4.2-03 f)'s warning.
fn unsupported_suite_sentence(suite: &str) -> String {
    format!(
        "Warning: this signature's cryptographic suite, {suite}, is not supported by this \
         program. Under ETSI TS 119 172-4 REQ-4.2-03 f) that does not invalidate the signature: \
         its result against the trusted lists is INDETERMINATE"
    )
}

/// The trusted lists a host supplied: how many read, which did not, and on whose word they are
/// believed — the list-side sentence to [`anchors_note`]'s. Where ETSI TS 119 615 clause 4.1 ran,
/// its outcome is said with the clause's own indications, and every list it did not authenticate
/// is named with why.
fn lists_note(
    trust: &crate::TrustPolicy,
    reading: &pdf_signature::trusted_list::Reading,
    notes: &mut Vec<String>,
) {
    if trust.lists.is_empty() {
        return;
    }
    let territories: Vec<&str> = reading
        .lists
        .iter()
        .map(|list| list.territory.as_str())
        .collect();
    notes.push(match &reading.lotl {
        None => format!(
            "the trusted lists this reader searched for the signers' certification authorities \
             were supplied by whoever started it, from {}: {} of {} read as ETSI TS 119 612 lists \
             ({}). Neither the European Commission's list of trusted lists nor the Official \
             Journal's certificates were among them, so their own signatures were not checked \
             (ETSI TS 119 615 clauses 4.1 and 4.2) and they are believed for where they came \
             from, as an anchor is",
            trust.lists.source(),
            reading.lists.len(),
            trust.lists.lists().len(),
            territories.join(", "),
        ),
        Some((_, outcome)) if !outcome.passed() => {
            format!(
                "the European Commission's list of trusted lists supplied from {} was not \
                 authenticated against the Official Journal's certificates (ETSI TS 119 615 \
                 clause 4.1: {outcome}), so no trusted list was searched",
                trust.lists.source(),
            )
        }
        Some((sequence_number, outcome)) => format!(
            "the trusted lists this reader searched for the signers' certification authorities \
             were supplied from {}, and {} of them were authenticated ({}) under the European \
             Commission's list of trusted lists, sequence number {sequence_number}, which was \
             itself authenticated against the Official Journal's certificates (ETSI TS 119 615 \
             clauses 4.1 and 4.2: {outcome})",
            trust.lists.source(),
            reading.lists.len(),
            territories.join(", "),
        ),
    });
    for (name, outcome) in &reading.warnings {
        notes.push(format!(
            "{name} was authenticated with a warning (ETSI TS 119 615 clause 4.2): {outcome}"
        ));
    }
    for (name, error) in &reading.refused {
        notes.push(format!(
            "{name} is not a trusted list this reader can use: {error}"
        ));
    }
}

/// §12.8.1's first question in words: did the bytes under this signature move?
fn changed(integrity: pdf_signature::signature::Integrity) -> String {
    use pdf_signature::signature::Integrity;
    match integrity {
        Integrity::Changed { digest } => format!(
            "the bytes that signature covers no longer hash to the {} digest it records — this \
             document was modified after it was signed (§12.8.1)",
            digest.name()
        ),
        Integrity::Unchanged { digest } => format!(
            "the bytes that signature covers still hash to the {} digest it records, so none \
             of those bytes changed after signing",
            digest.name()
        ),
        Integrity::UnderTheSignersKey => {
            "that signature records no digest in the open, so whether the document changed could \
             only be answered by checking the signature itself"
                .to_owned()
        }
        Integrity::NoDigestOfTheDocument => {
            "that signature records no digest of this document and is not over its bytes, so \
             nothing its signer signed says what the document was (§12.8.1, §12.8.3.3.1)"
                .to_owned()
        }
        Integrity::UnknownDigest => {
            "that signature records a digest made with an algorithm this program does not \
             compute, so whether the document changed was not checked"
                .to_owned()
        }
        Integrity::RangeNotInThisFile => {
            "that signature says it covers more than this file holds, so there was nothing to \
             check (ISO 32000-2 §12.8.1's /ByteRange)"
                .to_owned()
        }
        Integrity::RangeNotReadable => {
            "the file on disk grew shorter or could not be read again, so whether the document \
             was changed after that signature was not checked (ISO 32000-2 §12.8.1's /ByteRange)"
                .to_owned()
        }
        Integrity::NoSignatureValue => {
            "that signature is empty, so there is nothing to check the document against (ISO \
             32000-2 Table 255 requires /Contents)"
                .to_owned()
        }
        Integrity::Unreadable(error) => {
            format!("that signature's value could not be read: {error}")
        }
    }
}

/// One sentence for every family's "the arithmetic never ran", whatever the family.
///
/// Four variants say this and each carries its own error type — the budgets and encodings are
/// per-module and their *names* are the product (ADR 0331) — but what a reader needs is the same
/// sentence with that name in it.
fn not_checked(error: &dyn std::fmt::Display) -> String {
    format!("and that signature was not checked against the signer's key: {error}")
}

/// §12.8.1's second question in words, worded against the first one's answer.
///
/// `None` where the sentence would repeat what [`changed`] has already said in the same words —
/// no signature value, no bytes to hash, nothing readable — because a program that says one fact
/// twice teaches a reader to skim.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per `Authenticity` variant, and the variants are a closed vocabulary \
of why a signature is not verified; a reader needs them in one place to see that none of \
them says valid"
)]
fn verifies(
    authenticity: &pdf_signature::signature::Authenticity,
    integrity: pdf_signature::signature::Integrity,
) -> Option<String> {
    use pdf_signature::signature::{Authenticity, Integrity, Signed};
    Some(match authenticity {
        Authenticity::Verified {
            key_bits,
            family,
            over: Signed::TheDocumentsBytes,
            ..
        } => format!(
            "and that signature verifies under the {key_bits}-bit {} key in a certificate the \
             file itself carries, directly over the signed part of the file — so those bytes are \
             the ones that were signed and none of them has changed since",
            family.name()
        ),
        // **The pairing, and the reason this program computes both answers before saying either.**
        // A signature that verifies over attributes recording a digest the file no longer
        // produces is not a broken signature; it is a real one whose document was re-saved
        // underneath it. Four of the corpus's ten are exactly that.
        Authenticity::Verified {
            key_bits, family, ..
        } if matches!(integrity, Integrity::Changed { .. }) => {
            format!(
                "and that signature does verify under the {key_bits}-bit {} key in a certificate \
                 the file itself carries — but what it signs is the digest above, which these \
                 bytes no longer produce. The signature is a real one and the document under it \
                 is not the document it was made over",
                family.name()
            )
        }
        Authenticity::Verified {
            key_bits, family, ..
        } => format!(
            "and that signature verifies under the {key_bits}-bit {} key in a certificate the \
             file itself carries, over the attributes that record the digest above (RFC 5652 \
            section 5.4) — so that digest is the signer's",
            family.name()
        ),
        Authenticity::NotUnderThatKey {
            key_bits,
            family,
            over,
            ..
        } => format!(
            "and that signature does NOT verify under the {key_bits}-bit {} key in the \
             certificate the file carries{} — the value, the key and the bytes are not three that \
             belong together, and nothing here can say which of them moved",
            family.name(),
            if over.binds_the_document() {
                ", over the signed part of the file"
            } else {
                ""
            }
        ),
        Authenticity::NoSignerCertificate { certificates } => format!(
            "and the signer's certificate is not in the file — it carries {certificates} and none \
             is the one named — so the signature could not be checked (ISO 32000-2 §12.8.3.3.1 \
             requires it)"
        ),
        Authenticity::CertificateUnreadable(error) => format!(
            "and the signer's certificate could not be read, so the signature was not checked \
             against it: {error}"
        ),
        Authenticity::KeyNotVerifiable { algorithm } => format!(
            "and that signature uses a method of signing this program does not know, so it was \
             not checked (ISO 32000-2 Table 260: algorithm {algorithm}; what is verified is RSA \
             under both of RFC 8017's paddings, DSA, ECDSA, and the EdDSA row ISO/TS 32002 adds)"
        ),
        Authenticity::CurveNotVerifiable { curve } => format!(
            "and that signature uses a method of signing this program does not know, so it was \
             not checked (ISO 32000-2: an elliptic-curve key on curve {curve}, which is none of \
             the six ISO/TS 32002 Table 3 names)"
        ),
        Authenticity::AlgorithmNotVerifiable { algorithm } => format!(
            "and that signature states signature algorithm {algorithm}, which this program does \
             not verify: it verifies RSASSA-PKCS1-v1_5, RSASSA-PSS, DSA, ECDSA and EdDSA"
        ),
        Authenticity::PssParametersNotVerifiable { statement } => format!(
            "and that signature states id-RSASSA-PSS with parameters this program cannot verify \
             under — {statement} — so it was not checked against the signer's key"
        ),
        Authenticity::KeyDoesNotMatchAlgorithm { algorithm, key } => format!(
            "and that signature states signature algorithm {algorithm} while the signer's \
             certificate holds a key of algorithm {key} — two statements by the same producer \
             that contradict each other, so there is nothing to check the signature against"
        ),
        Authenticity::SigningCertificateMismatch { version, digest } => format!(
            "and its {} attribute states a {digest:?} hash that is not the hash of the \
             certificate it carries — so the signature is not valid (ISO 32000-2 §12.8.3.4.5 (a))",
            version.attribute_name(),
        ),
        Authenticity::SigningCertificateUnverifiable { version, statement } => format!(
            "and its {} attribute could not be acted on — {statement} — so the signature was not \
             checked (ISO 32000-2 §12.8.3.4.5 (a)'s comparison was not made)",
            version.attribute_name(),
        ),
        Authenticity::Refused(error) => not_checked(error),
        Authenticity::RefusedDsa(error) => not_checked(error),
        Authenticity::RefusedEcdsa(error) => not_checked(error),
        Authenticity::RefusedEdDsa(error) => not_checked(error),
        Authenticity::SignedAttributesNotDer { rule } => format!(
            "and that signature is not written as it must be, so what the signer signed cannot be \
             worked out and it was not checked (ISO 32000-2 §12.8.3.3.1, RFC 5652 section 5.3: \
             its signed attributes are not DER encoded — {rule})"
        ),
        Authenticity::UnknownDigest { algorithm } => format!(
            "and it names digest algorithm {algorithm}, which this program does not compute, so \
             it was not checked against the signer's key either"
        ),
        Authenticity::NoSignatureValue
        | Authenticity::RangeNotInThisFile
        | Authenticity::RangeNotReadable
        | Authenticity::Unreadable(_) => return None,
    })
}

#[cfg(test)]
mod tests {

    /// A `/P 2` certification whose comparison was refused because the current file's table was
    /// rebuilt by scanning, with the signed range covering the whole file or stopping short.
    fn recovered_certification(covers_everything: bool) -> super::Compared {
        super::Compared {
            level: Some(pdf_signature::signature::Modification::FormFilling),
            restated: None,
            rights: None,
            rights_restated: None,
            field_mdps: Vec::new(),
            lock: None,
            covers_everything,
            brought: None,
            stated: None,
            comparison: Some(Err(
                pdf_signature::revision::NotComparable::RecoveredByScan { which: "current" },
            )),
        }
    }

    /// ADR 8673: §12.8.1 ends a signed range at the `%%EOF` "terminating the incremental update
    /// that adds the digital signature dictionary", so a range covering the whole file has no
    /// update after it and nothing for §12.8.2.2.2's second step to rank. A comparison refused
    /// because this reader rebuilt the table therefore withholds nothing there, and the report
    /// says why; the twin whose range stops short of the end still withholds the word, since an
    /// update after it went unranked (trap 8).
    #[test]
    fn a_whole_file_certification_on_a_recovered_file_withholds_nothing() {
        use pdf_signature::verdict::binding::{Later, Transform};

        let whole = recovered_certification(true);
        assert_eq!(whole.later(), None);
        let mut notes = Vec::new();
        let document = document(&["<< /Type /Catalog >>"]);
        let mut fields = super::ShownValues::of(&document, super::Work::default());
        super::modifications(&whole, &mut fields, &mut notes);
        assert!(
            notes
                .iter()
                .any(|note| note.contains("nothing was appended")
                    && note.contains("covers the whole file")),
            "{notes:?}"
        );

        let short = recovered_certification(false);
        assert_eq!(
            short.later(),
            Some(Later::NotCompared {
                transform: Transform::DocMdp
            })
        );
    }

    /// [`super::about`] with no fetched policy copy, which is what every test but the ones about
    /// fetched copies asks.
    fn about(document: &Document, trust: &crate::TrustPolicy) -> super::About {
        super::about(document, &OnceLock::new(), trust, &[], &[])
    }

    use std::sync::OnceLock;

    use pdf_syntax::Document;

    /// The sentence for a scan the process could not hold the file for names the length, says
    /// what was read instead, and claims nothing about what the misplaced object held.
    ///
    /// Wording only, and honestly so: provoking `pdf_syntax::Document::scan_refused` needs a
    /// file the process cannot hold whole, which a unit test cannot make. The wiring — the
    /// reader's refusal reaching a host's report, once, on the page that first needed the scan
    /// — was exercised by hand on a 4.6 GB file through the confined viewer, whose worker runs
    /// under a 4 GiB ceiling; ADR 0812 records the run.
    #[test]
    fn a_scan_the_process_could_not_hold_the_file_for_is_said_with_its_length() {
        let said = super::scan_refused(pdf_syntax::NoRoom {
            length: 6_001_925_614,
        });
        assert!(
            said.contains("too large to be looked through for it — 6001925614 bytes"),
            "{said}"
        );
        assert!(said.contains("missing from what you see"), "{said}");
        assert!(said.contains("§C.4"), "{said}");
    }

    /// Builds a document from object bodies numbered from 1, as `pdf_signature::signature`'s tests do.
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

    /// Pages found by scanning are said out loud with their count, and a tree's pages are not.
    ///
    /// A pair differing in one entry: the catalogue's `/Pages` points at the node in the first and
    /// at an object the file does not hold in the second, so the second's page is found by its
    /// own `/Type /Page` and shown in an order the file never stated (ADR 1533).
    #[test]
    fn pages_found_by_scanning_are_said_with_their_count_and_a_tree_is_not() {
        let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>";
        let tree = document(&[
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            page,
        ]);
        let said = about(&tree, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(!said.contains("looked for one by one"), "{said}");

        let scanned = document(&[
            "<< /Type /Catalog /Pages 9 0 R >>",
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            page,
        ]);
        let said = about(&scanned, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("its 1 page(s) were looked for one by one"),
            "{said}"
        );
    }

    /// A one-revision signed document whose `/ByteRange` names its own bytes, ending at `%%EOF`.
    ///
    /// The same construction `pdf_signature::revision`'s own fixtures use and for the same reason:
    /// §12.8.2.2.2's comparison opens the *prefix* the range names, so a range that does not stop
    /// at a revision boundary is refused and the report under test never runs. Object 1 is the
    /// catalog, 2 the page tree, 3 a page, 4 the signature and 5 its field.
    fn signed_document(catalog: &str, signature: &str) -> Vec<u8> {
        signed_document_with(catalog, signature, &[])
    }

    /// [`signed_document`] with the objects `extra` beside its own, numbered from 6.
    fn signed_document_with(catalog: &str, signature: &str, extra: &[&str]) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut objects = vec![
            catalog,
            "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>",
            signature,
            "<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
        ];
        objects.extend_from_slice(extra);
        let mut out = String::from("%PDF-1.7\n");
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
        }
        let xref_at = out.len();
        let size = objects.len().saturating_add(1);
        let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        );
        let mut bytes = out.into_bytes();
        let text = String::from_utf8(bytes.clone()).expect("the fixture is ASCII");
        let value = text.find("/Contents <").expect("a signature value");
        let start = value.saturating_add("/Contents ".len());
        let end = text[start..]
            .find('>')
            .map(|at| start.saturating_add(at).saturating_add(1))
            .expect("a closing delimiter");
        let range = text.find("/ByteRange [").expect("a placeholder range");
        let at = range.saturating_add("/ByteRange [".len());
        let filled = format!(
            "{:010} {:010} {:010} {:010}",
            0,
            start,
            end,
            text.len().saturating_sub(end)
        );
        bytes.splice(at..at.saturating_add(filled.len()), filled.into_bytes());
        bytes
    }

    /// §7.5.6's incremental update appended to one of those: the objects, a section, a trailer.
    fn append(bytes: &mut Vec<u8>, objects: &[(u32, &str)]) {
        use std::fmt::Write as _;
        let text = String::from_utf8(bytes.clone()).expect("ascii");
        let at = text.rfind("startxref\n").expect("a previous section");
        let previous: usize = text[at..]
            .lines()
            .nth(1)
            .and_then(|line| line.trim().parse().ok())
            .expect("the previous section's offset");
        let mut out = String::new();
        let mut placed = Vec::new();
        let mut highest = 0;
        for (number, body) in objects {
            placed.push((*number, bytes.len().saturating_add(out.len())));
            highest = highest.max(*number);
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        let xref_at = bytes.len().saturating_add(out.len());
        out.push_str("xref\n");
        for (number, offset) in &placed {
            let _ = write!(out, "{number} 1\n{offset:010} 00000 n \n");
        }
        let size = usize::try_from(highest).unwrap_or(0).saturating_add(1);
        let _ = write!(
            out,
            "trailer\n<< /Size {size} /Root 1 0 R /Prev {previous} >>\n\
             startxref\n{xref_at}\n%%EOF\n"
        );
        bytes.extend_from_slice(out.as_bytes());
    }

    /// Appends an update that writes `objects`, numbered from 1, under a trailer that names no earlier
    /// section and states `more`.
    fn append_whole(bytes: &mut Vec<u8>, objects: &[&str], more: &str) {
        use std::fmt::Write as _;
        let mut out = String::new();
        let mut table = String::from("0000000000 65535 f \n");
        for (number, body) in (1_u32..).zip(objects) {
            let _ = writeln!(
                table,
                "{:010} 00000 n ",
                bytes.len().saturating_add(out.len())
            );
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        let xref_at = bytes.len().saturating_add(out.len());
        let size = objects.len().saturating_add(1);
        let _ = write!(
            out,
            "xref\n0 {size}\n{table}trailer\n<< /Size {size} /Root 1 0 R {more} >>\n\
             startxref\n{xref_at}\n%%EOF\n"
        );
        bytes.extend_from_slice(out.as_bytes());
    }

    /// Appends an update that writes `objects` under a table of every object of the file, whose trailer
    /// names no earlier section.
    fn append_apart(bytes: &mut Vec<u8>, objects: &[(u32, &str)]) {
        use std::fmt::Write as _;
        let mut out = String::from_utf8(bytes.clone()).expect("ascii");
        let trailer = &out[out.rfind("/Size ").expect("a trailer")..];
        let size: u32 = trailer
            .split(' ')
            .nth(1)
            .and_then(|size| size.parse().ok())
            .expect("a number of objects");
        for (number, body) in objects {
            let _ = write!(out, "{number} 0 obj\n{body}\nendobj\n");
        }
        let at = out.len();
        let mut table = String::from("0000000000 65535 f \n");
        for number in 1..size {
            let object = out
                .rfind(&format!("\n{number} 0 obj\n"))
                .expect("an object");
            let _ = writeln!(table, "{:010} 00000 n ", object.saturating_add(1));
        }
        let _ = write!(
            out,
            "xref\n0 {size}\n{table}trailer\n<< /Size {size} /Root 1 0 R >>\n\
             startxref\n{at}\n%%EOF\n"
        );
        *bytes = out.into_bytes();
    }

    /// The page of [`signed_document`] after an update that put [`ANNOTATION`], object 6, on it.
    const ANNOTATED_PAGE: &str =
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [6 0 R] >>";
    /// The annotation.
    const ANNOTATION: &str = "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>";

    /// §12.8.2.2.2's second step reaches a person, and Table 257's level is what decides it.
    ///
    /// **The calibration is the same file twice** (trap 13): one update, one annotation created,
    /// and the only difference between the two runs is the `/P` the certification states. A report
    /// that said the same thing at both levels would be reporting that a comparison happened
    /// rather than what it found — and until this round nothing in the program said either, which
    /// is the debt ADR 1043 named and ADR 1104 closes.
    #[test]
    fn what_an_update_did_after_a_certification_is_ranked_against_the_level_it_states() {
        let certification = |level: u8| {
            format!(
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                 /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                 << /Type /TransformParams /P {level} >> >> ] \
                 /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                 /Contents <00112233445566778899aabbccddeeff> >>"
            )
        };
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";

        let mut bytes = signed_document(catalog, &certification(2));
        append(&mut bytes, &[(3, ANNOTATED_PAGE), (6, ANNOTATION)]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("2 part(s) of the file changed after that signature, in 1 later save(s)"),
            "{said}"
        );
        assert!(
            said.contains("2 a note or mark made, taken away or changed"),
            "{said}"
        );
        // Table 257's level 2 permits "filling in forms, instantiating page templates, and
        // signing" and this is none of the three, so the sentence has to be the table's own
        // consequence and has to name the object.
        assert!(
            said.contains("2 of those changes are not allowed by the document's author"),
            "{said}"
        );
        assert!(said.contains("object(s) 3, 6"), "{said}");

        // The same file at level 3, which adds "annotation creation, deletion, and modification".
        let mut bytes = signed_document(catalog, &certification(3));
        append(&mut bytes, &[(3, ANNOTATED_PAGE), (6, ANNOTATION)]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("every one of those changes is one §12.8.2.2's /P 3 permits"),
            "{said}"
        );
        assert!(
            !said.contains("not allowed by the document's author"),
            "{said}"
        );
        // **The word no sentence of this report may reach**, at either level: the ranking is a
        // statement about objects and §12.8.1's third question has no trust store behind it.
        assert!(
            !said.contains("signature is valid") && !said.contains("signature is locally valid"),
            "{said}"
        );
    }

    /// What a level permits only because this program admits it is said to the person beside what the
    /// table permits (ADRs 10342 and 10343): the date a save wrote, and the extension a store's
    /// catalog declares. The same store without the declaration says neither.
    #[test]
    fn what_an_update_held_besides_is_said_where_all_of_it_is_permitted() {
        let certification = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
             << /Type /TransformParams /P 2 >> >> ] \
             /ByteRange [0000000000 0000000000 0000000000 0000000000] \
             /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = |more: &str| {
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                 /AcroForm << /Fields [5 0 R] /SigFlags 3 >> {more} >>"
            )
        };
        let said = |more: &str, trailer: &str, information: Option<&str>| {
            let mut bytes = signed_document(&catalog(""), certification);
            let catalog = catalog(more);
            let mut objects = vec![(1, catalog.as_str())];
            objects.extend(information.map(|information| (6, information)));
            objects.push((7, "<< /Type /DSS >>"));
            append(&mut bytes, &objects);
            let end = bytes.len();
            let tail = String::from_utf8(bytes.split_off(end.saturating_sub(200))).expect("ascii");
            bytes.extend(
                tail.replace("/Prev", &format!("{trailer} /Prev"))
                    .into_bytes(),
            );
            let document = Document::open(bytes).expect("a valid file");
            about(&document, &crate::TrustPolicy::default())
                .notes
                .join("\n")
        };
        let permitted = "every one of those changes is one §12.8.2.2's /P 2 permits";

        let dated = said("", "/Info 6 0 R", Some("<< /ModDate (D:20260202) >>"));
        assert!(dated.contains(permitted), "{dated}");
        assert!(
            dated.contains("2 of them only say when the document was last changed"),
            "{dated}"
        );

        let store = "/DSS 7 0 R";
        let declared = "/Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel 5 >> >>";
        let stored = said(&format!("{store} {declared}"), "", None);
        assert!(stored.contains(permitted), "{stored}");
        assert!(
            stored.contains("also declares a developer extension"),
            "{stored}"
        );

        let alone = said(store, "", None);
        assert!(alone.contains(permitted), "{alone}");
        for word in ["last changed", "extension beside"] {
            assert!(!alone.contains(word), "{alone}");
        }
    }

    /// The catalog of [`field_updated`].
    const CATALOG: &str = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
         /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";

    /// A certified form of one field, object 6, whose entries are `field`, after an update that wrote
    /// `update`, as its report. Its appearance is object 7 and shows 100.
    fn field_updated(field: &str, update: &[(u32, String)]) -> String {
        let certification = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
             << /Type /TransformParams /P 2 >> >> ] \
             /ByteRange [0000000000 0000000000 0000000000 0000000000] \
             /Contents <00112233445566778899aabbccddeeff> >>";
        let objects = [drawn_field(field), shows("100")];
        let objects = objects.each_ref().map(String::as_str);
        let mut bytes = signed_document_with(CATALOG, certification, &objects);
        let update: Vec<(u32, &str)> = update
            .iter()
            .map(|(number, body)| (*number, body.as_str()))
            .collect();
        append(&mut bytes, &update);
        let document = Document::open(bytes).expect("a valid file");
        about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n")
    }

    /// The field of [`field_updated`].
    fn drawn_field(entries: &str) -> String {
        format!(
            "<< /Type /Annot /Subtype /Widget /Rect [0 0 100 20] /T (Amount) \
             /DA (/Helv 12 Tf 0 g) /AP << /N 7 0 R >> {entries} >>"
        )
    }

    /// An appearance that shows `words`.
    fn shows(words: &str) -> String {
        let content = format!("/Tx BMC BT /Helv 12 Tf 2 5 Td ({words}) Tj ET EMC");
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /Helv \
             << /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >> \
             >> >> /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        )
    }

    /// 3378-N01: level 2 permits a field's appearance to be written again, and what it then shows is
    /// said where it is not the field's value. A field's appearance is made from its value
    /// (§12.7.4.3), so the two that say one thing are the control of each case.
    #[test]
    fn a_field_an_update_left_showing_other_words_than_its_value_is_said() {
        const SAID: &str = "the field \"Amount\" now shows";
        const FORMAT: &str = "/AA << /F << /S /JavaScript /JS (x) >> >>";
        let text = "/FT /Tx /V (100)";
        for (case, field, update, said) in [
            ("drawn as other words", text, vec![(7, shows("900"))], true),
            ("drawn as its value", text, vec![(7, shows("1 00"))], false),
            (
                "filled in and drawn",
                text,
                vec![(6, drawn_field("/FT /Tx /V (900)")), (7, shows("900"))],
                false,
            ),
            (
                "filled in and not drawn",
                text,
                vec![(6, drawn_field("/FT /Tx /V (900)"))],
                true,
            ),
            (
                "as it was signed",
                "/FT /Tx /V (900)",
                vec![(6, drawn_field("/FT /Tx /V (900) /M (D:20260101)"))],
                false,
            ),
            (
                "a password",
                "/FT /Tx /Ff 8192 /V (100)",
                vec![(7, shows("***"))],
                false,
            ),
            (
                "a combo box shows its value's label",
                "/FT /Ch /Ff 131072 /V (a) /Opt [[(a) (100)] [(b) (900)]]",
                vec![(7, shows("100 "))],
                false,
            ),
            (
                "a combo box shows another item",
                "/FT /Ch /Ff 131072 /V (a) /Opt [[(a) (100)] [(b) (900)]]",
                vec![(7, shows("900"))],
                true,
            ),
            (
                "a list shows other items beside the one chosen",
                "/FT /Ch /V (a) /Opt [[(a) (100)] [(b) (900)]]",
                vec![(7, shows("100 900"))],
                false,
            ),
            (
                "a list does not show the one chosen",
                "/FT /Ch /V (a) /Opt [[(a) (100)] [(b) (900)]]",
                vec![(7, shows("900"))],
                true,
            ),
        ] {
            let report = field_updated(field, &update);
            assert_eq!(report.contains(SAID), said, "{case}: {report}");
            for other in ["has a script", "cannot read back"] {
                assert!(!report.contains(other), "{case}: {report}");
            }
        }
        // A signature field of the same name shows its signature and no text (§12.7.5.5).
        let mut twice = vec![(7, shows("100"))];
        twice.push((8, drawn_field("/FT /Sig").replace("7 0 R", "9 0 R")));
        twice.push((9, shows("signed")));
        let catalog = CATALOG.replace("6 0 R]", "6 0 R 8 0 R]");
        twice.push((1, catalog));
        let report = field_updated(text, &twice);
        assert!(!report.contains(SAID), "{report}");
        let formatted = field_updated(&format!("{text} {FORMAT}"), &[(7, shows("$ 100.00"))]);
        assert!(formatted.contains("now shows \"$ 100.00\""), "{formatted}");
        assert!(formatted.contains("has a script"), "{formatted}");
    }

    /// §12.8.2.3's rights reach a person too, and the rights the ranking could not be about.
    ///
    /// A `/UR3` granting `/Annots [/Create]` and `/EF [/Delete]`: the annotation created is inside
    /// what was granted, and the `/EF` right is one `revision::RIGHTS_NOT_RECOGNISED` refuses by
    /// name — so a reader is told both, which is trap 5's rule at the place a partial answer would
    /// otherwise read as a whole one.
    #[test]
    fn what_an_update_did_after_a_usage_rights_signature_is_ranked_against_table_258() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /UR3 /TransformParams \
                         << /Type /TransformParams /V /2.2 /P true /Annots [/Create] \
                         /EF [/Delete] >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
        let mut bytes = signed_document(catalog, signature);
        append(&mut bytes, &[(3, ANNOTATED_PAGE), (6, ANNOTATION)]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");

        assert!(
            said.contains("every one of those changes is an operation this document's /UR3 grants"),
            "{said}"
        );
        assert!(
            said.contains("that /UR3 also grants /EF Delete, and this program cannot recognise"),
            "{said}"
        );
        assert!(
            !said.contains("/Annots Create, and this program cannot"),
            "{said}"
        );

        // The control, and it moves exactly one answer (trap 13): the same update under a `/UR3`
        // that names `Delete` alone is outside the rights rather than inside them.
        let refusing = signature.replace("/Annots [/Create]", "/Annots [/Delete]");
        let mut bytes = signed_document(catalog, &refusing);
        append(&mut bytes, &[(3, ANNOTATED_PAGE), (6, ANNOTATION)]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "2 of those changes are ones that signature gives nobody the right to make"
            ),
            "{said}"
        );
    }

    /// **An update that drops `/UR3` does not take the signature out of the report** (ADR 4063):
    /// §12.8.1 keeps a usage rights signature's dictionary in `/Perms` alone, so a catalog written
    /// without the entry left the current file naming no signature at all. The signature is read
    /// from the revision it signed, the changes are ranked against the rights that revision
    /// states, and the catalog rewritten without `/Perms` is one of those changes.
    #[test]
    fn a_usage_rights_signature_an_update_dropped_is_still_reported_and_ranked() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /UR3 /TransformParams \
                         << /Type /TransformParams /V /2.2 /P true /Annots [/Create] >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> >>";
        let mut bytes = signed_document(catalog, signature);
        append(
            &mut bytes,
            &[
                (1, "<< /Type /Catalog /Pages 2 0 R >>"),
                (6, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>"),
            ],
        );
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(
            pdf_signature::signature::permissions(&document).usage_rights_signature,
            None,
            "the control: the current catalog names no /UR3"
        );
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("what rights that signature gives"),
            "the signature is reported and its rights ranked: {said}"
        );
        assert!(
            said.contains("so they are not taken as allowed — object(s) 1"),
            "the catalog rewritten without /Perms is a change Table 258 ranks: {said}"
        );
    }

    /// **An update that takes a certification out of the file does not take it out of the report**
    /// (review 3362 C16, ADR 10384). The catalog written without `/AcroForm` and `/Perms` leaves
    /// the current file naming no signature, and §7.5.6 leaves the certified revision in it.
    #[test]
    fn a_certification_an_update_took_out_is_still_reported_and_ranked() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 1 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
        let mut bytes = signed_document(catalog, signature);
        let certified = Document::open(bytes.clone()).expect("a valid file");
        append(
            &mut bytes,
            &[
                (1, "<< /Type /Catalog /Pages 2 0 R >>"),
                (3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] >>"),
            ],
        );
        let document = Document::open(bytes).expect("a valid file");
        assert_eq!(
            pdf_signature::signature::signatures(&document),
            [],
            "the control: the current form names none"
        );
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("a later save took that signature out of the document"),
            "{said}"
        );
        assert!(
            said.contains("so the signature no longer holds — object(s) 1, 3"),
            "{said}"
        );
        let permissions = pdf_signature::signature::permissions(&document);
        assert_eq!(
            super::every_signature(&permissions, &OnceLock::new(), &document).len(),
            1
        );

        // One the current file names is said once and not as taken out.
        let said = about(&certified, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(!said.contains("took that signature out"), "{said}");
        let permissions = pdf_signature::signature::permissions(&certified);
        assert_eq!(
            super::every_signature(&permissions, &OnceLock::new(), &certified).len(),
            1
        );
    }

    /// **One signature with two seals is told as that and never as one applied** (ISO 32000-2
    /// §12.7.5.5): its dictionary is among what the sentence counts.
    #[test]
    fn a_signature_shown_at_two_places_is_not_called_applied() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 2 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = |fields: &str| {
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                 /AcroForm << /Fields [5 0 R {fields}] /SigFlags 3 >> >>"
            )
        };
        let seal = |name: &str| {
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Sig /T ({name}) /F 132 /P 3 0 R \
                 /Rect [0 0 9 9] /V 8 0 R >>"
            )
        };
        let said = |annotations: &str| {
            let fields = catalog("6 0 R 7 0 R");
            let page = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Annots [{annotations}] >>"
            );
            let (first, second) = (seal("a"), seal("b"));
            let value = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /ByteRange [0 1 2 3] /Contents <0badcafe> >>";
            let mut bytes = signed_document(&catalog(""), signature);
            append(
                &mut bytes,
                &[
                    (1, fields.as_str()),
                    (3, page.as_str()),
                    (6, first.as_str()),
                    (7, second.as_str()),
                    (8, value),
                ],
            );
            let document = Document::open(bytes).expect("a valid file");
            about(&document, &crate::TrustPolicy::default())
                .notes
                .join("\n")
        };
        let twice = said("6 0 R 7 0 R");
        assert!(
            twice.contains("3 of a signature shown at more than one place"),
            "{twice}"
        );
        assert!(!twice.contains("a signature applied"), "{twice}");
        let once = said("6 0 R");
        assert!(!once.contains("more than one place"), "{once}");
    }

    /// Flags written after the signature, with nobody signing: Table 257 lists no such change, and
    /// the note says what it was without calling it a signature (ADR 10597).
    #[test]
    fn flags_written_after_a_signature_are_not_called_a_signature_applied() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 2 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = |flags: &str| {
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                 /AcroForm << /Fields [5 0 R] {flags} >> >>"
            )
        };
        let mut bytes = signed_document(&catalog(""), signature);
        append(&mut bytes, &[(1, catalog("/SigFlags 3").as_str())]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("1 the form's flags about its signatures"),
            "{said}"
        );
        assert!(!said.contains("a signature applied"), "{said}");
        assert!(!said.contains("will not put a name to"), "{said}");
    }

    /// **The catalog need not be written to take a signature out**, since it names one by reference
    /// (review 3387 C01, ADR 10466): the update writes the signature's object, its field, or the
    /// dictionaries that name them, and as much of anything else as it likes.
    #[test]
    fn a_signature_taken_out_beside_the_catalog_is_reported() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 1 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Name ({}) >>",
            " ".repeat(5000)
        );
        let (page, field) = ((3, page.as_str()), (5, "<< /FT /Sig /T (Signature1) >>"));
        let certified = "/Perms << /DocMDP 4 0 R >> /AcroForm << /Fields [5 0 R] /SigFlags 3 >>";
        let by_the_form = "/AcroForm << /Fields [5 0 R] /SigFlags 3 >>";
        let by_no_flag = "/AcroForm << /Fields [5 0 R] >>";
        let apart = "/Perms 6 0 R /AcroForm 7 0 R";
        let (perms, form) = ("<< /DocMDP 4 0 R >>", "<< /Fields [5 0 R] /SigFlags 3 >>");
        let cases: [(&str, &[(u32, &str)]); 4] = [
            (certified, &[page, (4, "<< >>"), field]),
            (by_the_form, &[page, field]),
            (by_no_flag, &[field, page]),
            (apart, &[(6, "<< >>"), (7, "<< /Fields [] >>"), page]),
        ];
        for (catalog, written) in cases {
            let catalog = format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>");
            let mut bytes = signed_document_with(&catalog, signature, &[perms, form]);
            let whole = Document::open(bytes.clone()).expect("a valid file");
            assert!(!pdf_signature::signature::states_an_earlier_revision(
                &whole
            ));
            append_apart(&mut bytes, written);
            let document = Document::open(bytes).expect("a file read without its first revision");
            assert!(!document.was_recovered(), "read by its own table");
            assert!(pdf_signature::signature::states_an_earlier_revision(
                &document
            ));
            let said = about(&document, &crate::TrustPolicy::default())
                .notes
                .join("\n");
            assert!(
                said.contains("a later save took that signature out of the document"),
                "{catalog}: {said}"
            );
        }
    }

    /// **A document that names a signature is looked through whatever it shows** (review 3387 C03):
    /// the certification of one person is taken out behind the approval of another, which stands.
    #[test]
    fn a_certification_taken_out_behind_an_approval_is_reported() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 2 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms 8 0 R /AcroForm 9 0 R >>";
        let empty = "<< /FT /Sig /T (Second) /Subtype /Widget /Rect [0 0 0 0] >>";
        let mut bytes = signed_document_with(
            catalog,
            signature,
            &[
                empty,
                "null",
                "<< /DocMDP 4 0 R >>",
                "<< /Fields [5 0 R 6 0 R] /SigFlags 3 >>",
            ],
        );
        let page = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Name ({}) >>",
            " ".repeat(5000)
        );
        // Neither update has the end of the one before it beside what names a signature.
        append(
            &mut bytes,
            &[
                (3, &page),
                (6, &empty.replace("/T (Second)", "/T (Second) /V 7 0 R")),
                (
                    7,
                    "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                     /ByteRange [0 1 2 3] /Contents <0badcafe> >>",
                ),
                (9, "<< /Fields [5 0 R 6 0 R] /SigFlags 3 /DA () >>"),
            ],
        );
        append_apart(
            &mut bytes,
            &[
                (3, &page),
                (8, "<< >>"),
                (4, "<< >>"),
                (5, "<< /FT /Sig /T (Signature1) >>"),
            ],
        );
        let document = Document::open(bytes).expect("a valid file");
        assert!(!pdf_signature::signature::states_an_earlier_revision(
            &document
        ));
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("a later save took that signature out of the document"),
            "{said}"
        );
    }

    /// **An update that leads back to nothing hides a certification from the chain and not from the
    /// report** (review 3382 C02, ADR 10467). §7.5.6 asks its trailer for `/Prev`; the signed revision
    /// is in the file whatever it says, and whatever the update leaves out at its own end.
    #[test]
    fn a_certification_behind_an_update_that_leads_back_to_nothing_is_reported() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 1 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
        let long = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] /Name ({}) >>",
            " ".repeat(5000)
        );
        let short = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 99] >>";
        // `more` in the trailer, `page` for the third object, `end` where the last line stood, and
        // `before` in front of the header, from which every offset counts (§7.5.2).
        let said = |more: &str, page: &str, end: &str, before: &str| {
            let mut bytes = before.as_bytes().to_vec();
            let mut file = signed_document(catalog, signature);
            append_whole(
                &mut file,
                &[
                    "<< /Type /Catalog /Pages 2 0 R >>",
                    "<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
                    page,
                ],
                more,
            );
            file.truncate(file.len().saturating_sub("\n%%EOF\n".len()));
            bytes.append(&mut file);
            bytes.extend_from_slice(end.as_bytes());
            let document = Document::open(bytes).expect("a file read without its first revision");
            assert!(!document.was_recovered(), "read by its own table");
            assert!(pdf_signature::signature::states_an_earlier_revision(
                &document
            ));
            about(&document, &crate::TrustPolicy::default())
                .notes
                .join("\n")
        };
        for (more, page, end, before) in [
            ("", short, "\n%%EOF\n", ""),
            ("/Prev 9999999", short, "\n%%EOF\n", ""),
            ("", long.as_str(), "\n%%EOF\n", ""),
            ("", short, "\n", ""),
            ("", long.as_str(), "", ""),
            ("", short, " % x\n%%EOF\n", ""),
            ("", short, "\n%%EOF\n", "ten bytes\n"),
            ("", short, "\n", "ten bytes\n"),
        ] {
            let said = said(more, page, end, before);
            assert!(
                said.contains("a later save took that signature out of the document"),
                "{more:?} {end:?} {before:?}: {said}"
            );
        }
    }

    /// A certification signature at level 2 of §12.8.2.2's Table 257, in object 4.
    const CERTIFYING: &str = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                              /Reference [ << /Type /SigRef /TransformMethod /DocMDP \
                              /TransformParams << /Type /TransformParams /V /1.2 /P 2 >> >> ] \
                              /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                              /Contents <00112233445566778899aabbccddeeff> >>";

    /// The catalog of a document that [`CERTIFYING`] certifies, with `store` among its entries.
    fn certified(store: &str) -> String {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> {store} \
             /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>"
        )
    }

    /// The report's sentences about a file that is read by its own table.
    fn said_of(bytes: Vec<u8>) -> Vec<String> {
        let document = Document::open(bytes).expect("a valid file");
        assert!(!document.was_recovered(), "read by its own table");
        about(&document, &crate::TrustPolicy::default()).notes
    }

    /// **A trailer entry a later save leaves out is said and not judged** (`doc/questions/A2855`, ADR
    /// 10709), of the signature it was left out after. No other sentence of the report moves, but for
    /// the one that says that nothing in the document changed, which is not true of such a file.
    #[test]
    fn a_trailer_entry_a_later_save_leaves_out_is_said_beside_an_unchanged_judgement() {
        // A save that writes no object, under a trailer with the entry and without it.
        let with_a_title = |update: &str| {
            let mut bytes =
                signed_document_with(&certified(""), CERTIFYING, &["<< /Title (one) >>"]);
            let text = String::from_utf8(bytes.clone()).expect("ascii");
            // As long as what it takes the place of, so that the signed range still names the value.
            let was = "/ByteRange [0000000000 ";
            let at = text.find("/ByteRange [").expect("the range");
            assert_eq!(&text[at..at.saturating_add(was.len())], was);
            let end = text.rfind(" >>\nstartxref").expect("the trailer's end");
            bytes.splice(end..end, b" /Info 6 0 R".iter().copied());
            let covered: usize = text[at..]
                .split([' ', ']'])
                .nth(4)
                .and_then(|size| size.parse().ok())
                .expect("the range's last number");
            let longer = covered.saturating_add(" /Info 6 0 R".len());
            let place = text.find(&format!("{covered:010}]")).expect("that number");
            bytes.splice(
                place..place.saturating_add(10),
                format!("{longer:010}").into_bytes(),
            );
            append(&mut bytes, &[]);
            let end = String::from_utf8(bytes.clone())
                .expect("ascii")
                .rfind(" >>\nstartxref")
                .expect("the update's trailer");
            bytes.splice(end..end, update.bytes());
            said_of(bytes)
        };
        let (kept, lost) = (with_a_title(" /Info 6 0 R"), with_a_title(""));
        let sentence = "a later save left out the entry that names the document's title and author";
        assert!(!kept.join("\n").contains("a later save left out"));
        let (left_out, others): (Vec<String>, Vec<String>) = lost
            .into_iter()
            .partition(|note| note.starts_with(sentence));
        let [left_out] = left_out.as_slice() else {
            panic!("said once: {others:#?}");
        };
        assert!(left_out.contains("another program may show no title and no author"));
        assert!(left_out.contains("no verdict on that signature rests on it"));
        let others: Vec<String> = others
            .iter()
            .map(|note| {
                note.replace(
                    "no object of this document changed",
                    "nothing in this document changed",
                )
            })
            .collect();
        assert_ne!(
            kept.iter()
                .find(|note| note.starts_with("nothing in this document changed")),
            None
        );
        // How many octets stand after the signed ones is another number, and nothing else is.
        let without_figures = |notes: &[String]| -> Vec<String> {
            notes
                .iter()
                .map(|note| note.replace(|figure: char| figure.is_ascii_digit(), ""))
                .collect()
        };
        assert_eq!(without_figures(&others), without_figures(&kept));
    }

    /// **What a later save takes out of the security store is said once for the document, and not
    /// judged** (`doc/questions/A2855`, ADR 10710).
    #[test]
    fn what_a_later_save_takes_out_of_the_store_is_said_and_not_judged() {
        // A store of two certificates and a list, and a save that keeps one certificate or none of it.
        let stored = |now: &str| {
            let stream = |data: &str| format!("<< /Length 3 >>\nstream\n{data}\nendstream");
            let mut bytes = signed_document_with(
                &certified("/DSS 6 0 R"),
                CERTIFYING,
                &[
                    "<< /Certs [7 0 R 8 0 R] /CRLs [9 0 R] >>",
                    &stream("one"),
                    &stream("two"),
                    &stream("crl"),
                ],
            );
            append(&mut bytes, &[(6, now)]);
            said_of(bytes).join("\n")
        };
        let taken = "took something out of its document security store";
        assert!(!stored("<< /Certs [8 0 R 7 0 R] /CRLs [9 0 R] >>").contains(taken));
        let some = stored("<< /Certs [7 0 R] >>");
        assert!(some.contains(taken), "{some}");
        assert!(
            some.contains(": 1 certificate(s), 1 list(s) of revoked certificates (CRL). A program"),
            "{some}"
        );
        // And where no store is left to be described.
        let all = stored("<< >>");
        assert!(all.contains(": 2 certificate(s), 1 list(s)"), "{all}");
        for said in [&some, &all] {
            assert!(
                !said.contains("not allowed by the document's author"),
                "{said}"
            );
            assert_eq!(said.matches(taken).count(), 1, "{said}");
        }
    }

    /// **What an update did that no table ranks is said of every signature** (review 3382 C03, ADR
    /// 10469): of an ordinary one, which states no level, of a certification that permits it, and of
    /// one that permits nothing.
    #[test]
    fn an_action_and_a_button_shown_otherwise_are_said_whatever_the_signature_is() {
        const ACTS: &str = "has an action (§12.6) that came with it";
        const DIFFERS: &str = "the page shows one answer and the form holds another";
        let of_level = |level: &str| {
            let (perms, reference) = if level.is_empty() {
                (String::new(), String::new())
            } else {
                (
                    "/Perms << /DocMDP 4 0 R >>".to_owned(),
                    format!(
                        "/Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 {level} >> >> ]"
                    ),
                )
            };
            (
                format!(
                    "<< /Type /Catalog /Pages 2 0 R {perms} \
                     /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>"
                ),
                format!(
                    "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached {reference} \
                     /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                     /Contents <00112233445566778899aabbccddeeff> >>"
                ),
            )
        };
        let ticked = |state: &str| {
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Agreed) /Rect [0 0 5 5] /V /Off \
                 /AS /{state} /AP << /N << /Yes 7 0 R /Off 7 0 R >> >> >>"
            )
        };
        let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 5 5] /Length 0 >>\n\
                    stream\n\nendstream";
        for level in ["", "/P 1", "/P 2", "/P 3"] {
            let (catalog, signature) = of_level(level);
            let said = |objects: &[(u32, &str)]| {
                let mut bytes = signed_document_with(&catalog, &signature, &[&ticked("Off"), form]);
                append(&mut bytes, objects);
                let document = Document::open(bytes).expect("a valid file");
                about(&document, &crate::TrustPolicy::default()).notes
            };
            let times = |notes: &[String], what: &str| {
                notes.iter().filter(|note| note.contains(what)).count()
            };
            let shown = said(&[(6, &ticked("Yes"))]);
            assert_eq!(times(&shown, DIFFERS), 1, "{level}: {shown:?}");
            assert_eq!(times(&shown, ACTS), 0, "{level}: {shown:?}");
            let page = "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [8 0 R] >>";
            let link = "<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A 9 0 R >>";
            let action = "<< /S /URI /URI (https://example.org) >>";
            let linked = said(&[(3, page), (8, link), (9, action)]);
            assert_eq!(times(&linked, ACTS), 1, "{level}: {linked:?}");
            assert_eq!(times(&linked, DIFFERS), 0, "{level}: {linked:?}");
        }
    }

    /// **What is said to follow does follow** (review 3390 C05): a check box that showed another answer when
    /// it was signed, and is drawn again so, is named by nothing after the sentence about it.
    #[test]
    fn a_field_drawn_again_promises_only_what_the_update_made() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R \
                       /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 3 >> >>";
        let ticked = |more: &str| {
            format!(
                "<< /Type /Annot /Subtype /Widget /FT /Btn /T (Agreed) /Rect [0 0 5 5] /V /Off \
                 /AS /Yes /AP << /N << /Yes 7 0 R /Off 7 0 R >> >> {more} >>"
            )
        };
        let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 5 5] /Length 0 >>\n\
                    stream\n\nendstream";
        let mut bytes = signed_document_with(catalog, signature, &[&ticked(""), form]);
        append(&mut bytes, &[(6, &ticked("/M (D:2026)"))]);
        let document = Document::open(bytes).expect("a valid file");
        let notes = about(&document, &crate::TrustPolicy::default()).notes;
        let said = notes.join("\n");
        assert!(
            said.contains("a form field drawn again with the value it had"),
            "{said}"
        );
        assert!(!said.contains("the page shows one answer"), "{said}");
        assert!(!said.contains("said below where one does not"), "{said}");
        assert!(
            said.contains("where the update made it show something else"),
            "{said}"
        );
    }

    /// **A look for a declaration that stopped is said to have stopped** (ADR 10438), and not that
    /// something was found against it.
    #[test]
    fn a_declaration_not_followed_is_said_as_that() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /DocMDP /TransformParams \
                         << /Type /TransformParams /V /1.2 /P 3 >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> \
                       /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>";
        let declares = catalog.replace(
            "/AcroForm",
            "/DSS 30 0 R /Extensions << /ESIC << /BaseVersion /1.7 /ExtensionLevel 5 >> >> \
             /AcroForm",
        );
        let mut bytes = signed_document(catalog, signature);
        append(
            &mut bytes,
            &[
                (1, &declares),
                (30, "<< /Type /DSS /Certs [31 0 R] >>"),
                (31, "<< /Length 4 >>\nstream\nDER.\nendstream"),
            ],
        );
        for _ in 0..400 {
            append(&mut bytes, &[(1, &declares)]);
        }
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(said.contains("with nothing found for or against"), "{said}");
        assert!(!said.contains("no longer holds"), "{said}");
    }

    /// **A listed signer's revocation is said with the route it was asked by** (ADR 4160): through
    /// the issuer the document carries and the material it holds, or not at all and why — never a
    /// path of no certificates read as a status checked.
    #[test]
    fn a_listed_signers_revocation_is_said_with_the_issuer_it_was_asked_through() {
        use pdf_signature::revocation::{Evidence, Revocation};
        let good = Revocation::Good {
            from: Evidence::OcspResponse,
            covered: 1,
        };
        let said = super::anchor_revocation_sentence(0, true, &good).expect("a path of none");
        assert!(
            said.contains(
                "asked through the certificate that issued it, which the document carries: an \
                 OCSP response the document holds says it is not revoked"
            ),
            "{said}"
        );
        // Review 2468's S06: the issuer is bound to the signer by its key alone, and the sentence
        // says what that leaves unvalidated (ADR 9238).
        assert!(
            said.contains(
                "nothing validated its own certificate or asked its own status: section 6.3.3 (f)"
            ),
            "{said}"
        );
        let said = super::anchor_revocation_sentence(0, false, &Revocation::NotChecked)
            .expect("a path of none");
        assert!(
            said.contains("not asked: the document carries no certificate that issued it"),
            "{said}"
        );
        let said = super::anchor_revocation_sentence(0, true, &Revocation::NotChecked)
            .expect("a path of none");
        assert!(said.contains("but no CRL or OCSP response"), "{said}");
        // The control: a path of one certificate or more says nothing here, its issuers are on it.
        assert_eq!(super::anchor_revocation_sentence(1, false, &good), None);
    }

    /// **What a later revision did to a `/UR3` is said beside the ranking** (ADR 4159), as ADR
    /// 4058 says it for a certification: §12.8.2.3's rights are the signer's, read from the
    /// revision the signature signed, so a catalog that stops naming the signature, or a
    /// signature dictionary rewritten to grant more, is a later revision's word about them and a
    /// reader is told it was written.
    #[test]
    fn what_a_later_revision_did_to_a_usage_rights_signature_is_said_beside_it() {
        let signature = "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
                         /Reference [ << /Type /SigRef /TransformMethod /UR3 /TransformParams \
                         << /Type /TransformParams /V /2.2 /P true /Annots [/Create] >> >> ] \
                         /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                         /Contents <00112233445566778899aabbccddeeff> >>";
        let catalog = "<< /Type /Catalog /Pages 2 0 R /Perms << /UR3 4 0 R >> >>";
        let annotation = (6, "<< /Type /Annot /Subtype /Text /Rect [1 1 6 6] >>");

        // The catalog rewritten without `/Perms`.
        let mut bytes = signed_document(catalog, signature);
        append(
            &mut bytes,
            &[(1, "<< /Type /Catalog /Pages 2 0 R >>"), annotation],
        );
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "the revision that signature signed names it in its permissions dictionary's \
                 UR3 entry, and a later revision no longer names it there"
            ),
            "{said}"
        );

        // The signature dictionary rewritten, the same signature, to grant `Delete` as well.
        let signed = signed_document(catalog, signature);
        let text = String::from_utf8(signed.clone()).expect("ascii");
        let range_at = text.find("/ByteRange [").expect("a range");
        let range_end = text[range_at..].find(']').expect("a closed range");
        let range = &text[range_at..range_at.saturating_add(range_end).saturating_add(1)];
        let widened = signature
            .replace("/Annots [/Create]", "/Annots [/Create /Delete]")
            .replace(
                "/ByteRange [0000000000 0000000000 0000000000 0000000000]",
                range,
            );
        let mut bytes = signed;
        append(&mut bytes, &[(4, &widened), annotation]);
        let document = Document::open(bytes).expect("a valid file");
        assert!(
            pdf_signature::signature::permissions(&document)
                .usage_rights_signature
                .is_some(),
            "the control: the current catalog still names the signature"
        );
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "the revision that signature signed grants Table 258's rights in its /UR3, and a \
                 later revision restates them"
            ),
            "{said}"
        );

        // The control (trap 13): with nothing restated, neither sentence is said.
        let mut bytes = signed_document(catalog, signature);
        append(&mut bytes, &[annotation]);
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            !said.contains("a later revision no longer names it there")
                && !said.contains("a later revision restates them"),
            "{said}"
        );
    }

    /// §12.8.5's chain, named to a person, and the two things the sentences may not say.
    ///
    /// **A hand-built document, and by the same argument as the store's below**: no document in
    /// `doc/pdf.js` carries a `/DocTimeStamp`, `pdf-signature`'s census is the command that
    /// establishes it, and the crawl's real ones are where `pdf_signature::timestamp`'s own tests
    /// take their witnesses (trap 8).
    ///
    /// The two sentences that may not appear are the point of the test: the report must never
    /// state the `genTime` as a *time*, and must never fire for a document with no timestamp.
    #[test]
    fn a_document_carrying_a_timestamp_says_what_it_covers_and_calls_it_no_time() {
        let stamped = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (a timestamp) /V 4 0 R >>",
            "<< /Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161 \
             /ByteRange [0 0 0 0] /Contents <> >>",
        ]);
        let said = about(&stamped, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains("this document carries a time stamp (§12.8.5)"),
            "{said}"
        );
        assert!(
            said.contains("nobody's signature under what it says"),
            "{said}"
        );
        // An empty `/Contents` is not a token, and the sentence says which of the two it could
        // not do rather than staying silent about both (`CLAUDE.md` principle 1).
        assert!(
            said.contains("carries a token this reader will not read"),
            "{said}"
        );
        assert!(
            said.contains("none of those timestamps tells this program *when*"),
            "{said}"
        );
        // **The word that may not be there.** §12.8.5.2's authority is a *trusted* one and nothing
        // here establishes trust, so no sentence about a timestamp may call it valid or verified.
        assert!(
            !said.contains("the timestamp is valid") && !said.contains("timestamp verifies"),
            "{said}"
        );

        // The same document with the `/Type` taken off its signature dictionary: Table 255 makes
        // the default `Sig`, so this is no longer a timestamp and none of the sentences above may
        // appear. A report that fired anyway would be describing a chain that is not there.
        let plain = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (a timestamp) /V 4 0 R >>",
            "<< /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161 /ByteRange [0 0 0 0] \
             /Contents <> >>",
        ]);
        let quiet = about(&plain, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(!quiet.contains("authority that issued"), "{quiet}");
        assert!(
            !quiet.contains("none of those timestamps tells this program"),
            "{quiet}"
        );
    }

    /// **A time signed by another key is no instant, whatever the dictionary calls the value.**
    ///
    /// What a document timestamp holds is a token (§12.8.5, Table 255), so its own signer's
    /// certificate is the one asked for and never one the dictionary states beside it (ADR 9955).
    /// The control is the authority's own token under the same reader's anchor.
    ///
    /// **Which row judges what.** The forged token under `ETSI.RFC3161` judges that a token's own
    /// signature is verified at all. The genuine one under `adbe.x509.rsa_sha1` judges ADR 9955:
    /// it is red where the dictionary's name for the value chooses the certificate. The forged
    /// token under the two other names judges neither by itself: its key is an ordinary one, which
    /// verifies nothing under any reading, so those rows say only that no name lets this token
    /// through (review 3295's C05).
    #[test]
    fn a_time_signed_by_another_key_is_no_instant() {
        use std::fmt::Write as _;
        const FORGED: &[u8] = include_bytes!("../tests/fixtures/forged_timestamp/token.der");
        const FORGER: &[u8] = include_bytes!("../tests/fixtures/forged_timestamp/forger.der");
        const GENUINE: &[u8] =
            include_bytes!("../tests/fixtures/signature_timestamp_revocation/token.der");
        const ROOT: &[u8] =
            include_bytes!("../tests/fixtures/signature_timestamp_revocation/root.der");
        let digits = |octets: &[u8]| {
            octets.iter().fold(String::new(), |mut out, octet| {
                let _ = write!(out, "{octet:02x}");
                out
            })
        };
        let trust = crate::TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                vec![("root.der".to_owned(), ROOT.to_vec())],
                "the directory a test named".to_owned(),
                // 2027-06-01, after either token's time and inside every certificate's period.
                pdf_signature::x509::Instant::from_unix_seconds(1_811_808_000),
            ),
            ..crate::TrustPolicy::default()
        };
        let said = |sub_filter: &str, token: &[u8]| {
            let timestamp = format!(
                "<< /Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /{sub_filter} \
                 /Cert <{}> /ByteRange [0 0 0 0] /Contents <{}> >>",
                digits(FORGER),
                digits(token)
            );
            let stamped = document(&[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [3 0 R] >> >>",
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /FT /Sig /T (a timestamp) /V 4 0 R >>",
                &timestamp,
            ]);
            about(&stamped, &trust).notes.join("\n")
        };
        for (sub_filter, token, is_genuine) in [
            ("ETSI.RFC3161", FORGED, false),
            ("adbe.x509.rsa_sha1", FORGED, false),
            ("adbe.pkcs7.sha1", FORGED, false),
            ("ETSI.RFC3161", GENUINE, true),
            ("adbe.x509.rsa_sha1", GENUINE, true),
        ] {
            let notes = said(sub_filter, token);
            assert!(notes.contains("states genTime"), "{sub_filter}: {notes}");
            assert_eq!(
                notes.contains("the outermost of those timestamps establishes an instant"),
                is_genuine,
                "{sub_filter}: {notes}"
            );
        }
    }

    /// Table 261's VRI key is a digest of one signature, and the report names the signature it
    /// computed it for rather than the key as written.
    ///
    /// Table 261's footnote a fixes what is hashed: the bytes of the whole `/Contents` string, zero
    /// padding included, so `<01020000>`'s key is the SHA-1 of those four bytes,
    /// 0CF169A95BD32A9A1DC4C3499ADE207D30AB8895, in upper case. Three VRIs: that key, the same
    /// digest in lower case, and a key that is the digest of nothing in the file. Each carries a
    /// `/TS` that is not a `SignedData`, so each reaches the `/TS` sentence, which is one sentence
    /// with single spaces.
    #[test]
    fn a_vri_is_attributed_to_the_signature_whose_digest_its_key_is() {
        let said = about(
            &document(&[
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 1 /Fields [3 0 R] >> /DSS 5 0 R >>",
                "<< /Type /Pages /Count 0 /Kids [] >>",
                "<< /FT /Sig /T (a signature) /V 4 0 R >>",
                "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <01020000> >>",
                "<< /Type /DSS /VRI << \
                 /0CF169A95BD32A9A1DC4C3499ADE207D30AB8895 << /TS 6 0 R >> \
                 /0cf169a95bd32a9a1dc4c3499ade207d30ab8895 << /TS 6 0 R >> \
                 /ABCDEF << /TS 6 0 R >> >> >>",
                "<< /Length 3 >>\nstream\nnot\nendstream",
            ]),
            &crate::TrustPolicy::default(),
        )
        .notes
        .join("\n");
        assert!(!said.contains("  "), "no sentence runs two spaces: {said}");
        assert!(
            said.contains(
                "the §12.8.4.4 validation information for signature 1 (by an unnamed signer) \
                 carries a Table 262 TS entry that is not an RFC 5652 SignedData"
            ),
            "{said}"
        );
        assert!(
            said.contains(
                "the §12.8.4.4 validation information keyed \
                 0cf169a95bd32a9a1dc4c3499ade207d30ab8895 is keyed by the digest of signature 1 (by \
                 an unnamed signer) written with letters in lower case, where Table 261 states the \
                 key in upper case"
            ),
            "{said}"
        );
        assert!(
            said.contains(
                "the §12.8.4.4 validation information keyed ABCDEF is keyed by the digest of no \
                 signature in this file"
            ),
            "{said}"
        );
    }

    /// §12.8.4's store, named to a person, and the one thing the sentence may not say.
    ///
    /// **A hand-built document because no corpus document carries one.** `pdf-signature`'s census
    /// is the command that establishes that, and it is why this witness is a fragment: a store
    /// exists in the world — the wider crawl finds them — and in `doc/pdf.js` there is not one, so
    /// nothing here could exercise the sentence at all otherwise (trap 8).
    ///
    /// The mutation is the same document with its `/DSS` removed, which must say nothing: a report
    /// that fired on every signed document would be telling a person about a store that is not
    /// there.
    #[test]
    fn a_document_carrying_a_security_store_says_what_is_in_it_and_claims_nothing_from_it() {
        let with_store = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 1 /Fields [3 0 R] >> /DSS 5 0 R >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (a signature) /V 4 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <> >>",
            "<< /Type /DSS /Certs [6 0 R] /CRLs [6 0 R] /OCSPs [6 0 R 7 0 R] \
             /VRI << /ABCDEF << /Cert [6 0 R] >> >> >>",
            "<< /Length 0 >>\nstream\n\nendstream",
            "<< /Length 0 >>\nstream\n\nendstream",
        ]);
        let said = about(&with_store, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "carries what is needed to check its signatures later, when the \
                            certificates have expired: 1 certificate(s), 1 list(s) of withdrawn \
                            certificates and 2 answer(s) about single ones"
            ),
            "{said}"
        );
        assert!(said.contains("noted for 1 signature(s)"), "{said}");
        // Three empty streams are not a CRL and not an OCSP response, and saying so is the whole
        // difference between an answer about a certificate and no answer at all.
        assert!(
            said.contains("0 of those lists and answers could be read"),
            "{said}"
        );
        assert!(
            said.contains("is not usable"),
            "each piece this reader would not take is named: {said}"
        );
        // Nothing about a certificate is claimed from material no path was validated with, and
        // the closing paragraph is where that is said in words rather than by omission.
        assert!(
            said.contains(
                "only once somebody names a certification authority to end the chain at, which \
                 nobody has done for this reading"
            ),
            "{said}"
        );
        assert!(!said.contains("is revoked"), "{said}");

        let without = document(&[
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 1 /Fields [3 0 R] >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /FT /Sig /T (a signature) /V 4 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 0 0] /Contents <> >>",
        ]);
        assert!(
            !about(&without, &crate::TrustPolicy::default())
                .notes
                .join("\n")
                .contains("document security store"),
            "a signed document with no store is told nothing about one"
        );
    }

    /// The words a person is given about a real document whose signed bytes no longer hash.
    ///
    /// `xfa_filled_imm1344e.pdf` is the corpus's certification signature, and the round that
    /// recomputed its digest found that it does not match: the file was re-saved rather than
    /// incrementally updated, so the bytes before its signature moved. ADR 0215 has the argument
    /// and `pdf-model`'s `tests/signatures.rs` has the measurement over all ten corpus
    /// signatures; this pins the *sentence*, because the whole risk of this round is a program
    /// that says more than it checked.
    #[test]
    fn a_document_whose_signed_bytes_moved_says_so_and_claims_nothing_more() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/xfa_filled_imm1344e.pdf");
        let Ok(bytes) = std::fs::read(&path) else {
            println!("skipped: the doc/pdf.js submodule is not checked out");
            return;
        };
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");

        assert!(
            said.contains("no longer hash to the SHA256 digest it records"),
            "{said}"
        );
        assert!(
            said.contains("modified after it was signed (§12.8.1)"),
            "{said}"
        );
        assert!(
            said.contains("this program answers two: whether the bytes it covers changed"),
            "the three questions are named and only two are claimed: {said}"
        );
        assert!(
            said.contains("no certificate store and makes no network request"),
            "{said}"
        );
        // **The pairing this round added, and the sentence it exists for.** The signature does
        // verify; the digest it signs is not the one these bytes make. Saying only the first
        // would be a viewer vouching for a document that had been re-saved under its signature.
        assert!(
            said.contains("does verify under the 2048-bit RSA (PKCS #1 v1.5) key"),
            "the family is named since Table 260's second one was implemented: {said}"
        );
        assert!(
            said.contains("the document under it is not the document it was made over"),
            "{said}"
        );
        assert!(
            said.contains("which is not the same as a valid signature. Nothing here says valid"),
            "no sentence here calls a signature valid: {said}"
        );
    }

    /// §12.8.3.3.2's material is named where a file supplies it, and never anywhere else.
    ///
    /// The clause's whole content for a program with no network is one fact — that the signer put
    /// CRLs and OCSP responses in the signature — and stating it is what §12.8.3.3.2's `reported`
    /// row rests on. **That row cited three tests and not one of them reached this sentence**:
    /// they are `pdf-model`'s, and the naming happens two crates up, here. `doc/todo/01`'s "the
    /// row is right and its evidence is not" for the sixth round running.
    ///
    /// `issue6127.pdf` is the witness rather than the `issue17069.pdf` the row named, because it
    /// is the plainer of the three — unencrypted, one signature — and the census that found all
    /// three is `pdf-model`'s `examples/signature_algorithm_census`. The negative half is the
    /// mutation: `bug854315.pdf` is signed, its `SignerInfo` states no signed attributes at all,
    /// and it must not be told it carries revocation material.
    #[test]
    fn a_signature_carrying_revocation_information_says_so_and_claims_no_more() {
        let directory =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
        let Ok(bytes) = std::fs::read(directory.join("issue6127.pdf")) else {
            println!("skipped: the doc/pdf.js submodule is not checked out");
            return;
        };
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "carries revocation information with it (§12.8.3.3.2's \
                 adbe-revocationInfoArchival attribute)"
            ),
            "{said}"
        );
        assert!(
            said.contains("It makes no trust decision about any certificate"),
            "the presence is stated and no verdict is drawn from it: {said}"
        );
        // **And the material inside it is counted rather than only named.** The condition this
        // fires on is the attribute; what it says is how much of §12.8.3.3.2's
        // `RevocationInfoArchival` this reader took, which is the difference between a sentence
        // about a document and a sentence about this program (trap 11).
        assert!(
            said.contains("OCSP response(s) this program reads"),
            "{said}"
        );

        let plain = Document::open(
            std::fs::read(directory.join("bug854315.pdf")).expect("a signed corpus document"),
        )
        .expect("a valid file");
        assert!(
            !about(&plain, &crate::TrustPolicy::default())
                .notes
                .join("\n")
                .contains("carries revocation information"),
            "a signature with no signed attributes carries none"
        );
    }

    /// Table 255's `/V 1` is said, and a signature that omits the entry is told nothing.
    ///
    /// **No corpus document states the entry**, so the witness is hand-built (trap 8) and the
    /// population is measured rather than guessed: `pdf-model`'s
    /// `examples/signature_algorithm_census` counts Table 255's `/V` over every document this
    /// tree can reach, and the `CC-MAIN-2021-31` crawl is where the two files that write `/V 1`
    /// are — both of them certification signatures carrying a `DocMDP` and a `FieldMDP`
    /// reference dictionary, which is exactly the material this program does not evaluate.
    ///
    /// The other two signatures are the calibration the sweep rule asks for: the same reference
    /// dictionary under an explicit `/V 0` — which six crawled files write — and under no `/V` at
    /// all, and the sentence must appear for neither. A guard widened to "the entry is present"
    /// fails on the first of those, and one removed altogether fails on the third.
    #[test]
    fn a_signature_calling_its_reference_dictionary_critical_says_so() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R \
             /AcroForm << /Fields [4 0 R 6 0 R 8 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Critical) /V 5 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /V 1 \
             /Name (A. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [10 0 R] >>",
            "<< /FT /Sig /T (Stated) /V 7 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached /V 0 \
             /Name (B. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [10 0 R] >>",
            "<< /FT /Sig /T (Silent) /V 9 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Name (C. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [10 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP \
             /TransformParams << /Type /TransformParams /P 2 /V /1.2 >> >>",
        ]);
        let said = about(&document, &crate::TrustPolicy::default()).notes;
        let critical: Vec<_> = said
            .iter()
            .filter(|note| note.contains("considered critical to validating it (Table 255)"))
            .collect();
        assert_eq!(
            critical.len(),
            1,
            "one of the three signatures states /V 1: {said:?}"
        );
        assert!(
            critical[0].contains("the transform method's own second step came to is said"),
            "the sentence points at the answer the file asked to be counted, which is made since \
             ADR 1104: {critical:?}"
        );
    }

    /// Table 256's `/DigestMethod` is said, and the calibration is a signature that states none.
    ///
    /// Two sentences on two conditions the entry itself states - a name among the six the table
    /// admits, and a name that is not - and three signatures, the third of which states no
    /// `/DigestMethod` at all and must produce neither. A guard widened to "the signature has a
    /// reference dictionary" fails on that third one, which is what makes it a control rather
    /// than a third assertion (trap 11, trap 13).
    #[test]
    fn a_reference_dictionary_naming_a_digest_for_an_analysis_nobody_makes_says_so() {
        let document = document(&[
            "<< /Type /Catalog /Pages 2 0 R \
             /AcroForm << /Fields [4 0 R 6 0 R 8 0 R] /SigFlags 3 >> >>",
            "<< /Type /Pages /Count 0 /Kids [] >>",
            "<< /Unused true >>",
            "<< /FT /Sig /T (Named) /V 5 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Name (A. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [10 0 R] >>",
            "<< /FT /Sig /T (Outside) /V 7 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Name (B. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [11 0 R] >>",
            "<< /FT /Sig /T (Silent) /V 9 0 R >>",
            "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached \
             /Name (C. Author) /ByteRange [0 10 20 10] /Contents <00> /Reference [12 0 R] >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /DigestMethod /SHA512 >>",
            "<< /Type /SigRef /TransformMethod /DocMDP /DigestMethod /SHA2 >>",
            "<< /Type /SigRef /TransformMethod /DocMDP >>",
        ]);
        let said = about(&document, &crate::TrustPolicy::default()).notes;
        let stated: Vec<_> = said
            .iter()
            .filter(|note| note.contains("states /DigestMethod"))
            .collect();
        assert_eq!(
            stated.len(),
            1,
            "one of the three names a digest the table admits: {said:?}"
        );
        assert!(
            stated[0].contains("Sha512") && stated[0].contains("places objects rather than"),
            "the sentence names the function and what this program's comparison does instead: \
             {stated:?}"
        );
        let outside: Vec<_> = said
            .iter()
            .filter(|note| note.contains("not among the six Table 256 admits"))
            .collect();
        assert_eq!(
            outside.len(),
            1,
            "one of the three names something outside the value list: {said:?}"
        );
        assert!(
            outside[0].contains("SHA2"),
            "the sentence names what the file wrote: {outside:?}"
        );
    }

    /// The one corpus document whose *first* question is answered by its second.
    ///
    /// `bug854315.pdf`'s `SignerInfo` states no signed attributes, so RFC 5652 signs the content
    /// itself — the byte range, for a detached signature — and nothing records the document's
    /// digest in the open. Until this round that was `Integrity::UnderTheSignersKey` and the note
    /// said the key could not be obtained. It could: §12.8.3.3.1 requires the signature to carry
    /// it, and this one does.
    #[test]
    fn a_signature_over_the_documents_own_bytes_answers_both_questions_at_once() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/bug854315.pdf");
        let Ok(bytes) = std::fs::read(&path) else {
            println!("skipped: the doc/pdf.js submodule is not checked out");
            return;
        };
        let document = Document::open(bytes).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            said.contains(
                "directly over the signed part of the file — so those bytes are the ones that \
                 were signed and none of them has changed since"
            ),
            "{said}"
        );
        assert!(
            !said.contains("records no digest in the open"),
            "the question that could not be answered is answered, so it is not also reported \
             as unanswerable: {said}"
        );
    }

    /// An uncovered tail is ordinary under one sub-filter and a broken `shall` under another.
    ///
    /// §12.8.1's NOTE 1 makes bytes appended after signing the *mechanism* by which a signed
    /// document goes on being used, so the plain note says what happened and judges nothing.
    /// Table 255 says that for `ETSI.CAdES.detached` and `ETSI.RFC3161` the range "shall cover
    /// the entire PDF file", and then the same tail, where the range does not stop at the `%%EOF`
    /// of a revision (this one stops at byte 300 of a longer file), is the file breaking a
    /// requirement — which is worth saying to somebody deciding whether to trust what they are
    /// looking at. `tests/pades_range_end.rs` has the later-revision side (ADR 3230).
    ///
    /// **No corpus document exercises this**: all six signatures in the 974 are `adbe.pkcs7.*`.
    /// That is trap 8 exactly — a corpus finds what documents contain, not what the standard
    /// says — and it is why the two files here are built rather than found. They differ in one
    /// name and in nothing else.
    #[test]
    fn a_sub_filter_can_turn_an_uncovered_tail_into_a_broken_requirement() {
        let objects = |sub_filter: &str| {
            vec![
                "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] /SigFlags 3 >> >>"
                    .to_owned(),
                "<< /Type /Pages /Count 0 /Kids [] >>".to_owned(),
                "<< /Unused true >>".to_owned(),
                "<< /FT /Sig /T (S) /V 5 0 R >>".to_owned(),
                format!(
                    "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /{sub_filter} \
                     /ByteRange [0 100 200 100] /Name (A. Author) /Contents <00> >>"
                ),
            ]
        };
        let said = |sub_filter: &str| {
            let bodies = objects(sub_filter);
            let borrowed: Vec<&str> = bodies.iter().map(String::as_str).collect();
            about(&document(&borrowed), &crate::TrustPolicy::default())
                .notes
                .join("\n")
        };

        let ordinary = said("adbe.pkcs7.detached");
        assert!(
            ordinary.contains("are not covered by it"),
            "the tail is still reported: {ordinary}"
        );
        assert!(
            !ordinary.contains("Table 255"),
            "§12.8.1's should stays a should: {ordinary}"
        );

        let required = said("ETSI.CAdES.detached");
        assert!(
            required.contains(
                "Table 255 requires /SubFilter ETSI.CAdES.detached's signed range to cover the \
                 entire file"
            ),
            "Table 255 turns the same tail into a broken requirement: {required}"
        );
    }

    /// §14.8.6.2's file-addressed `shall`, calibrated against the defect and against each of the
    /// clause's own three ways out.
    ///
    /// `doc/traps/instruments-and-reports.md` trap 13: a report is a measurement, and one that
    /// has not been run against the thing it looks for is a sentence about a condition rather
    /// than about a document. So the first fixture *is* the violation — a tagged document whose
    /// element names a namespace that is neither of §14.8.6.1's two nor §14.8.6.3's one — and the
    /// four beside it are the conditions the clause states as satisfying it, each of which must
    /// leave the note unsaid.
    #[test]
    fn a_tagged_document_whose_elements_leave_the_standard_namespaces_is_said_out_loud() {
        let tagged = "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> \
                      /StructTreeRoot 4 0 R >>";
        let pages = "<< /Type /Pages /Kids [] /Count 0 >>";
        let foreign = "<< /Type /Namespace /NS (http://example.invalid/tagset) >>";
        let root = "<< /Type /StructTreeRoot /K [5 0 R] /Namespaces [3 0 R] >>";
        let element = "<< /Type /StructElem /S /Widget /NS 3 0 R >>";

        let said = about(
            &document(&[tagged, pages, foreign, root, element]),
            &crate::TrustPolicy::default(),
        )
        .notes
        .join("\n");
        assert!(
            said.contains("they end in the namespace http://example.invalid/tagset"),
            "the planted violation is named, with the namespace and the count: {said}"
        );
        assert!(said.contains("§14.8.6.2"), "{said}");

        // Way out 1, and it is §14.8.1's rather than §14.8.6's: the sentence says *in a tagged
        // PDF*, and a document with a structure tree that does not claim to be tagged has not
        // taken on the requirement at all.
        let untagged = "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R >>";
        assert!(
            !about(
                &document(&[untagged, pages, foreign, root, element]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.2"),
            "a document that does not say it is tagged is outside the clause's sentence"
        );

        // Way out 2: "they are role mapped into the namespace, either directly or transitively",
        // through the namespace's own `/RoleMapNS` — §14.8.6.2's rule about which map applies. A
        // bare name leaves whatever namespace it was in, so `Div` lands in the default standard
        // one and the element is conforming.
        let mapped = "<< /Type /Namespace /NS (http://example.invalid/tagset) \
                      /RoleMapNS << /Widget /Div >> >>";
        assert!(
            !about(
                &document(&[tagged, pages, mapped, root, element]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.2"),
            "a role map into the default standard namespace satisfies the third bullet"
        );

        // Way out 3: §14.8.6.3's one domain-specific namespace, which the clause names as an
        // alternative to the standard ones and exempts from role mapping outright.
        let mathml = "<< /Type /Namespace /NS (http://www.w3.org/1998/Math/MathML) >>";
        let math = "<< /Type /StructElem /S /math /NS 3 0 R >>";
        assert!(
            !about(
                &document(&[tagged, pages, mathml, root, math]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.2"),
            "MathML is a namespace §14.8.6.3 identifies"
        );

        // Way out 4: "they are in the default standard structure namespace", which is every
        // element that states no `/NS` at all — and the case the cheap gate is for, since such a
        // document's root declares no namespace and its elements are never read.
        let plain_root = "<< /Type /StructTreeRoot /K [5 0 R] >>";
        let plain = "<< /Type /StructElem /S /P >>";
        assert!(
            !about(
                &document(&[tagged, pages, foreign, plain_root, plain]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.2"),
            "an element with no /NS is in the default standard structure namespace"
        );
    }

    /// §14.8.6.3's file-addressed `shall`, calibrated the same way one subclause over.
    ///
    /// The planted violation is a tagged document whose `math` element in §14.8.6.3's namespace
    /// has no `Formula` above it; the pair is the same file with one inserted. The second is what
    /// says the note is about the *enclosure* rather than about `MathML` being present at all —
    /// which matters, because §14.8.6.2 names that namespace as one an element may be in, so a
    /// note that fired on its presence would contradict the subclause beside it.
    #[test]
    fn mathml_that_no_formula_encloses_is_said_out_loud() {
        let tagged = "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> \
                      /StructTreeRoot 4 0 R >>";
        let pages = "<< /Type /Pages /Kids [] /Count 0 >>";
        let mathml = "<< /Type /Namespace /NS (http://www.w3.org/1998/Math/MathML) >>";
        let root = "<< /Type /StructTreeRoot /K [5 0 R] /Namespaces [3 0 R] >>";
        let math = "<< /Type /StructElem /S /math /NS 3 0 R >>";

        let said = about(
            &document(&[tagged, pages, mathml, root, math]),
            &crate::TrustPolicy::default(),
        )
        .notes
        .join("\n");
        assert!(
            said.contains("1 formula(s) in this document are not marked as formulas"),
            "the planted violation is named, with the count: {said}"
        );

        let formula = "<< /Type /StructElem /S /Formula /K [6 0 R] >>";
        assert!(
            !about(
                &document(&[tagged, pages, mathml, root, formula, math]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.3"),
            "a Formula around it is the clause satisfied"
        );

        // And §14.8.1's condition is this note's as well: the subclause is inside §14.8, whose
        // requirements are on a tagged PDF, and a file that does not claim to be one has not
        // taken them on.
        let untagged = "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R >>";
        assert!(
            !about(
                &document(&[untagged, pages, mathml, root, math]),
                &crate::TrustPolicy::default()
            )
            .notes
            .join("\n")
            .contains("§14.8.6.3"),
            "a document that does not say it is tagged is outside the clause"
        );
    }

    /// A namespace dictionary with no `/NS` of its own is named as what it is, not as a name.
    ///
    /// Table 356 makes the entry required, so such a dictionary identifies nothing — and the two
    /// sentences a person can be given here are different: *your elements are in somebody's
    /// tagset* and *your elements are in a namespace your file does not name*. `Tree::namespace`
    /// already refuses to answer the default for one; this is the same refusal one layer up.
    #[test]
    fn a_namespace_that_states_no_name_is_reported_as_naming_nothing() {
        let said = about(
            &document(&[
                "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 4 0 R >>",
                "<< /Type /Pages /Kids [] /Count 0 >>",
                "<< /Type /Namespace /Schema 9 0 R >>",
                "<< /Type /StructTreeRoot /K [5 0 R] /Namespaces [3 0 R] >>",
                "<< /Type /StructElem /S /Widget /NS 3 0 R >>",
            ]),
            &crate::TrustPolicy::default(),
        )
        .notes.join("\n");
        assert!(
            said.contains("a namespace that states no name of its own"),
            "{said}"
        );
    }

    /// **A host names an anchor, and every sentence about the third question changes.**
    ///
    /// The corpus's certification signature is the witness and its answer is the honest one: its
    /// signer's certificate was issued by a real authority, this project holds no root of that
    /// authority's, and no path from it reaches the root supplied here. So the report says the
    /// third question *was* asked, says where the answer's authorities came from, and says the
    /// signature is not called valid — naming the step that stopped it rather than going quiet.
    ///
    /// **This is trap 8 written as a test.** No document in any corpus on this machine can supply a
    /// path whose positive outcome is known in advance; the only anchors that exist for the crawl's
    /// signed documents are their own issuers' roots, which nobody here holds. A *positive* verdict
    /// is `pdf_signature::verdict`'s own fixture, over a hierarchy this project issued.
    #[test]
    fn an_anchor_a_host_supplies_changes_what_the_third_question_is_answered_with() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../doc/pdf.js/test/pdfs/xfa_filled_imm1344e.pdf");
        let Ok(bytes) = std::fs::read(&path) else {
            println!("skipped: the doc/pdf.js submodule is not checked out");
            return;
        };
        let document = Document::open(bytes).expect("a valid file");
        let trust = crate::TrustPolicy {
            anchors: pdf_signature::trust::Supply::of(
                vec![
                    ("a-root.der".to_owned(), hex(A_ROOT)),
                    ("notes.txt".to_owned(), b"not a certificate at all".to_vec()),
                ],
                "the directory a test named".to_owned(),
                pdf_signature::x509::Instant::from_unix_seconds(1_790_812_800),
            ),
            acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            lists: pdf_signature::trusted_list::Lists::none(),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        };
        let said = about(&document, &trust).notes.join("\n");

        assert!(
            said.contains("were supplied by whoever started it, from the directory a test named"),
            "a verdict is never separable from where its anchors came from: {said}"
        );
        assert!(
            said.contains("1 of 2 could be read as certificates"),
            "{said}"
        );
        assert!(
            said.contains("notes.txt is not a certificate this reader can use as a trust anchor"),
            "what a host handed over and this reader would not take is named (trap 5): {said}"
        );
        assert!(
            said.contains("all three of the questions a signature asks were asked"),
            "the third question is asked once somebody names an anchor: {said}"
        );
        assert!(
            said.contains("and this is the first thing that stopped it: "),
            "{said}"
        );
        assert!(
            said.contains("no certification path from the signer's certificate reaches any anchor"),
            "the corpus's authorities are not this project's to anchor at (trap 8): {said}"
        );
        // **And *as of when*, whichever answer it is.** ETSI EN 319 102-1 clause 5.5.4's instant
        // is the reader's clock unless a token proves an earlier moment, and this document's
        // tokens prove nothing because no anchor of theirs is supplied — so the sentence names the
        // clock, which is the answer a reader must not have to assume.
        assert!(
            said.contains(
                "as of 1790812800 seconds after the epoch (2026-10-01T00:00:00Z), which is the clock this \
                 reader was given, nothing having proven an earlier moment"
            ),
            "a verdict is asserted as of an instant and says which: {said}"
        );
        assert!(
            !said.contains("that signature is valid")
                && !said.contains("that signature is locally valid"),
            "nothing in the crawl reaches the word: {said}"
        );

        // **And with no anchor the report is the one this program prints without the supply**,
        // which is what makes the supply an input rather than a change of behaviour.
        let quiet = about(&document, &crate::TrustPolicy::default())
            .notes
            .join("\n");
        assert!(
            quiet.contains("no certificate store and makes no network request"),
            "{quiet}"
        );
        assert!(
            !quiet.contains("were supplied by whoever started it"),
            "{quiet}"
        );
        assert!(!quiet.contains("not called valid here"), "{quiet}");
    }

    /// Hexadecimal to bytes, as `pdf-signature`'s fixture modules spell it.
    fn hex(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .filter_map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
            .collect()
    }

    /// A self-signed root `openssl` issued for `pdf_signature::verdict`'s fixtures, 2026 to 2036.
    ///
    /// Held here as well as there because a `#[cfg(test)]` fixture is not public API and a crate
    /// boundary is not a thing to punch a hole in for a test. What it stands for is a *host*: the
    /// party that reads certificates off a disk and hands them in, which is the whole subject of
    /// the test above.
    const A_ROOT: &str = "\
    308203373082021fa00302010202140ac4cbde908c14cb6d200f4a1e388b4d07\
    4edd96300d06092a864886f70d01010b050030233121301f06035504030c1871\
    756f7272612076657264696374207465737420726f6f74301e170d3236303130\
    313030303030305a170d3336303130313030303030305a30233121301f060355\
    04030c1871756f7272612076657264696374207465737420726f6f7430820122\
    300d06092a864886f70d01010105000382010f003082010a0282010100ac4a44\
    39adb83d24ac0f79a4476d321390049d5c125fb796420bbbcc21c38c47b41bec\
    5342583558dfb7eda004baa3efb29cce4e57babd406201a008912d10035bb669\
    7e77ab7ed9d398bb009b74f36fdd1db77ccd5ab90617a94ed0f8f99306255e47\
    6b3c1fb26d448e704091ba89451c9d7b6f49ab19a9051578b2cf28ffe516d304\
    216242babafc99949123da92f14d680939c9a5d9b9413e7293629c2f9a1af506\
    7177df72d3fd9c8ea0404fc656d269c890a32f9b864f4b650a8fbb0b2a65000f\
    9d09f3c625d595fa3ebec5b9acd3d420ce7a1b81990ea248dda086d310080d8c\
    eb975fa405150048ba50ab72d4907b0e8db725a684153c984519a33bc3020301\
    0001a3633061301d0603551d0e041604146a7d48af4c1be8f361759023106e3d\
    88080f143f301f0603551d230418301680146a7d48af4c1be8f361759023106e\
    3d88080f143f300f0603551d130101ff040530030101ff300e0603551d0f0101\
    ff040403020106300d06092a864886f70d01010b050003820101006b5285e666\
    1185000da52beb7756bf6b42f7fb36def8d7761d76754a8bfab627d6fa2832bc\
    db4abc7462aed0eaf56c10613ac357e0843c7eb943d51143f13221784725ec18\
    8be7b847295209fb8e225b6d8a3f2db9b038ef7f1280d35eaa552d496efd2746\
    ec1df0f38f473f374afac0798f0809058cd167fde883e58a1b85c67a90fe73dc\
    d288e6f66c6f4f0e4164f55d813676213bfb96b4210e3dda72bf317f1c66e29e\
    01145ff95d50573d9f49ce9a3ffacfc3be2129836e13390ec4d42d7da886f8ab\
    40be249e1ede625527e447d12d26ab4e7e1b9358621fa709fc05dde4fb1dfdb4\
    87de183084bf0c50f5693a4a5a35b3a7d0d81bae8a12ecbe42e482";

    /// One DER value: a tag, X.690's shortest definite length, and the contents.
    fn der(tag: u8, contents: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        let length = contents.len();
        if length < 0x80 {
            out.push(u8::try_from(length).expect("under 128"));
        } else if length < 0x100 {
            out.extend([0x81, u8::try_from(length).expect("under 256")]);
        } else {
            let length = u16::try_from(length).expect("the fixture is short");
            out.push(0x82);
            out.extend(length.to_be_bytes());
        }
        out.extend_from_slice(contents);
        out
    }

    /// A CMS `SignedData` whose one `SignerInfo` signs §12.8.3.4.4's signature-policy-identifier
    /// (ETSI EN 319 122-1 clause 5.2.9.1) under `2.16.724.1.3.1.1.2.1.9`, the corpus's thirteen
    /// signatures' policy, with SHA-1 `digest` and, where `url` is given, clause 5.2.9.2's URL
    /// qualifier. Nothing in it verifies: the policy is read whether or not the signature does.
    fn policy_cms(digest: &[u8], url: Option<&str>) -> Vec<u8> {
        policy_cms_carrying(digest, url, &[], (&der(0x30, &[]), &[1]))
    }

    /// [`policy_cms`] carrying `certificates`, its signer named by `signer`'s issuer `Name` and
    /// serial number contents.
    fn policy_cms_carrying(
        digest: &[u8],
        url: Option<&str>,
        certificates: &[&[u8]],
        signer: (&[u8], &[u8]),
    ) -> Vec<u8> {
        const SIGNED_DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02];
        const DATA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01];
        const SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
        const SHA1: &[u8] = &[0x2b, 0x0e, 0x03, 0x02, 0x1a];
        const RSA: &[u8] = &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01];
        const SIG_POLICY_ID: &[u8] = &[
            0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x02, 0x0f,
        ];
        const SPQ_URI: &[u8] = &[
            0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x05, 0x01,
        ];
        const POLICY: &[u8] = &[0x60, 0x85, 0x54, 0x01, 0x03, 0x01, 0x01, 0x02, 0x01, 0x09];
        let algorithm = |oid: &[u8]| der(0x30, &der(0x06, oid));
        let mut policy = [
            der(0x06, POLICY),
            der(0x30, &[algorithm(SHA1), der(0x04, digest)].concat()),
        ]
        .concat();
        if let Some(url) = url {
            let qualifier = der(
                0x30,
                &[der(0x06, SPQ_URI), der(0x16, url.as_bytes())].concat(),
            );
            policy.extend(der(0x30, &qualifier));
        }
        let attribute = der(
            0x30,
            &[der(0x06, SIG_POLICY_ID), der(0x31, &der(0x30, &policy))].concat(),
        );
        let signer_info = der(
            0x30,
            &[
                der(0x02, &[1]),
                der(0x30, &[signer.0.to_vec(), der(0x02, signer.1)].concat()),
                algorithm(SHA256),
                der(0xa0, &attribute),
                der(0x30, &[der(0x06, RSA), der(0x05, &[])].concat()),
                der(0x04, &[0; 8]),
            ]
            .concat(),
        );
        let mut members = vec![
            der(0x02, &[1]),
            der(0x31, &algorithm(SHA256)),
            algorithm(DATA),
        ];
        if !certificates.is_empty() {
            members.push(der(0xa0, &certificates.concat()));
        }
        members.push(der(0x31, &signer_info));
        let signed_data = der(0x30, &members.concat());
        der(
            0x30,
            &[der(0x06, SIGNED_DATA), der(0xa0, &signed_data)].concat(),
        )
    }

    /// A one-page document signed under [`policy_cms`].
    fn signed_under_a_policy(url: Option<&str>) -> Vec<u8> {
        signed_with_cms(&policy_cms(&[0x5a; 20], url))
    }

    /// A one-page document whose one signature's `/Contents` is `cms`.
    fn signed_with_cms(cms: &[u8]) -> Vec<u8> {
        use std::fmt::Write as _;
        let mut contents = String::new();
        for octet in cms {
            let _ = write!(contents, "{octet:02x}");
        }
        signed_document(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>",
            &format!(
                "<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached \
                 /ByteRange [0000000000 0000000000 0000000000 0000000000] \
                 /Contents <{contents}> >>"
            ),
        )
    }

    /// §12.8.3.4.4's policy copy reaches a host as data, not as a sentence: the URL clause
    /// 5.2.9.2's qualifier names, with the identifier and the digest the signer committed to.
    ///
    /// **The calibration is the same signature without the qualifier** (trap 13): the policy is
    /// still said, and nothing is handed over, so a list that filled from the identifier alone
    /// would fail the second half.
    #[test]
    fn a_policy_s_published_copy_is_handed_over_beside_the_sentence_naming_the_policy() {
        let url = "http://127.0.0.1:9/politica.pdf";
        let document = Document::open(signed_under_a_policy(Some(url))).expect("a valid file");
        let said = about(&document, &crate::TrustPolicy::default());
        assert!(
            said.notes
                .iter()
                .any(|note| note.contains("signature policy 2.16.724.1.3.1.1.2.1.9")),
            "{:?}",
            said.notes
        );
        assert_eq!(
            said.published,
            vec![pdf_signature::policy::PublishedPolicy {
                identifier: "2.16.724.1.3.1.1.2.1.9".to_owned(),
                url: url.to_owned(),
                commitment: pdf_signature::policy::Commitment::Stated {
                    digest: pdf_signature::cms::Digest::Sha1,
                    value: vec![0x5a; 20],
                },
                specification: None,
            }]
        );

        let unpublished = Document::open(signed_under_a_policy(None)).expect("a valid file");
        let said = about(&unpublished, &crate::TrustPolicy::default());
        assert!(
            said.notes
                .iter()
                .any(|note| note.contains("signature policy 2.16.724.1.3.1.1.2.1.9")),
            "the policy is said without a qualifier too: {:?}",
            said.notes
        );
        assert!(said.published.is_empty(), "{:?}", said.published);
    }

    /// A root `openssl` issued for this test, 2026 to 2036, and the signer it issued (serial
    /// `0x2029`), every key generated for this project.
    const A_LISTED_ROOT: &str = "\
    3082032930820211a00302010202145ac2d793dc00b8d54a4e000a20dbd702cc\
    c02925300d06092a864886f70d01010b0500301c311a301806035504030c1172\
    32303239206c697374656420726f6f74301e170d323631313136303034373032\
    5a170d3336313131333030343730325a301c311a301806035504030c11723230\
    3239206c697374656420726f6f7430820122300d06092a864886f70d01010105\
    000382010f003082010a0282010100be2eb4b5e8b2d0c12b43b5c91c592a8af6\
    27e4e9763928bf13d8603837e4a32f324e14663870f46e6f8764a197d14ff593\
    30ebe6a9012bca294e07a5a37b5501bcc00c71a01f4c7f5e4e65500ac0ccfc64\
    f42c71832b93d8c7496fce08573620b82e32a37b7ab624adf5f427d2e6a3fdf1\
    9079442c923f78f7627a2ed9e90b0c32df88ce7372e3b926d621c0f4e9beb1ec\
    de27c9f1544e4ffd458b2a13bbc736705cb36c0f6a475de6ba602992c84deec4\
    10b6500a0042eb10ac27fdf28409798b51a9d4fa9421bc8a3053a6f69a1f007f\
    6095a68b713b86630a90fd5378babd91cfa17b7dd7dec7332a4f0ed918855547\
    18e57513ba3d4de87031d69373de6b0203010001a3633061301d0603551d0e04\
    16041477f60d6688813408bbf3bcb08250463c238b69fc301f0603551d230418\
    3016801477f60d6688813408bbf3bcb08250463c238b69fc300f0603551d1301\
    01ff040530030101ff300e0603551d0f0101ff040403020106300d06092a8648\
    86f70d01010b050003820101001f90164639c8bc7fec6085936e2826e7929f77\
    be5d3dc634d53352698a42a83bd98fc8f95e8cc3027b2c16091bbd341e745c59\
    b2c1fd3048b4f9c6209064c349b98365325eaf7138b6208eac161eec08cd6d52\
    5168c3651f49199e6a7ecad839be4bca6e2a8a4298ec3ee55a25527781d0169a\
    e1161dccdd51d73f6907d697621fa453f20d1dc71db0bc8ae066f6fcd4fc729e\
    209dc70b2e05d34d561b7aad68cdabfbc330b7fde3e5d0e58cda4566f2ccbb6a\
    dd1c1bb2ef43f82e5541b55e9fd7184fe58cdffd94874d7a96673a8697b8d3b5\
    3f7f0b6bdb4ebe1e2bcf1b7d516b540a4a46820d6668d09ce30bc007d382f62a\
    e0e99b891b979002f7bf0955fb\
    ";
    const ITS_SIGNER: &str = "\
    3082030f308201f7a00302010202022029300d06092a864886f70d01010b0500\
    301c311a301806035504030c117232303239206c697374656420726f6f74301e\
    170d3236313131363030343730325a170d3335303230323030343730325a3017\
    3115301306035504030c0c7232303239207369676e657230820122300d06092a\
    864886f70d01010105000382010f003082010a0282010100b9517bcef8d9e106\
    bd8fc9adb9f49d66e8db49b1cdb3d0286316ad0fc4b596448d1a76566c72dd5d\
    f0352423cb1b39cf72240ab07f0a4e75a617dfe1a37e15e1d8b10fd62766dff2\
    b7d4ec666c7137e9e9092f48bebdf7196a3eada7b45566580dd64bc8b7794176\
    d7a4eb7caeec0944058be1f50879ca35923003b3b72100fc71e621258f7d6803\
    e3dd7f2aad7c5914ca8bd58a48a6e6c3d72c6671fa5f500f39f22c67d92eba87\
    5d09ff8104619a5f8665e8a734f5c22a698088039b0e4217cd0238678f131108\
    bf1aff26fc0a1fc14f2381d8336905b98dee227d0edf7e1de25c2289d1ad2bcd\
    dd18693ac5cbe19a090402c81db4b4de29880b202e4035d30203010001a36030\
    5e300c0603551d130101ff04023000300e0603551d0f0101ff0404030206c030\
    1d0603551d0e041604142913d3b45cc729914dcadf9db57d9a597d867dd7301f\
    0603551d2304183016801477f60d6688813408bbf3bcb08250463c238b69fc30\
    0d06092a864886f70d01010b05000382010100a1cbc1371925f1702bfbc599a3\
    bcd47e45db2e2c30515bc2f3d56ee3357a22a2320baa980f6fa5c15a4e377e35\
    b77476f1f814b4f4f9599bf1f4d3dbe375ca64ce517fde3401774f7bea2764c9\
    5a8ae3a538517dae386404b07a99452e1243394efec92bacdb543adb7cbbd66c\
    a2287ddca3906fb50cff63ae08020e887359ae3df4ac8b3a1f2d83db947e60f1\
    506cf0c4ece517d081b517a5c05859c71496bd21f2f0227c7930049d9de46480\
    c54c022d3406d66b607aa398f0bb2712f3d03ff3e04962c938acc476da706e89\
    e8c319927b87f76a542e4c9e343237a2112c03052009ff6baaaa778df7f36cf9\
    4e7cc96eb95d5504cf851e8e4addbbd47023b5\
    ";

    /// RFC 4648 section 4's alphabet, padded, which TS 119 612 clause 5.5.3 and XML Schema's
    /// `base64Binary` both write.
    fn base64(bytes: &[u8]) -> String {
        const ALPHABET: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let mut padded = [0_u8; 3];
            padded[..chunk.len()].copy_from_slice(chunk);
            let word = u32::from_be_bytes([0, padded[0], padded[1], padded[2]]);
            for (at, shift) in [18_u32, 12, 6, 0].into_iter().enumerate() {
                out.push(if at <= chunk.len() {
                    char::from(ALPHABET[(word >> shift & 63) as usize])
                } else {
                    '='
                });
            }
        }
        out
    }

    /// **ETSI TS 119 172-2 clause 4.22.2.1 b)'s anchors are determined from the lists a host
    /// supplied** (ADR 2874): a signature made under a policy whose one trust point is a reference
    /// to Austria's list, a copy of that policy fetched and bound by the digest the signer signed,
    /// and the list naming the root that issued the signer as a granted `CA/QC` service's identity.
    /// The policy's signing-certificate trust condition is met, and the sentence names the list.
    ///
    /// **The calibration is the same reading with no list supplied** (trap 13): the reference is
    /// then an anchor not examined, so the condition is not evaluated, and the sentence says why.
    #[test]
    fn a_policys_trusted_list_anchor_is_judged_against_the_hosts_lists() {
        let root = hex(A_LISTED_ROOT);
        let signer = hex(ITS_SIGNER);
        let leaf = pdf_signature::x509::parse(&signer).expect("the fixture signer");
        let policy = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<SignaturePolicy xmlns="http://uri.etsi.org/19172/v1.1.1#" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Digest>
    <ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/>
    <ds:DigestValue>AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=</ds:DigestValue>
    <ds:CanonicalizationMethod Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"/>
  </Digest>
  <PolicyComponents>
    <GeneralDetails>
      <SigPolicyDetails>
        <PolicyIdentifier>urn:oid:2.16.724.1.3.1.1.2.1.9</PolicyIdentifier>
        <PolicyName><tsl:Name xmlns:tsl="http://uri.etsi.org/02231/v2#" xml:lang="en">tests</tsl:Name></PolicyName>
      </SigPolicyDetails>
      <OtherDetails><DateOfIssue>2025-12-01T00:00:00Z</DateOfIssue>
        <SigningPeriod><NotBefore>2026-01-01T00:00:00Z</NotBefore></SigningPeriod></OtherDetails>
    </GeneralDetails>
    <PolicyRules><PolicyRule><SigningCertRules><SigningCertTrustConditions><SignerTrustTrees>
      <CertificateTrustPoint><TrustAnchors><TAsInTrustedList>
        <TLReference>https://example.at/tl.xml</TLReference>
        <ServiceTypes><tsl:URI xmlns:tsl="http://uri.etsi.org/02231/v2#">{}</tsl:URI></ServiceTypes>
      </TAsInTrustedList></TrustAnchors></CertificateTrustPoint></SignerTrustTrees>
      <SignerRevTrust><CertificateRevReq><EndRevReq>nocheck</EndRevReq><CACerts>nocheck</CACerts>
      </CertificateRevReq></SignerRevTrust></SigningCertTrustConditions></SigningCertRules>
    </PolicyRule></PolicyRules>
  </PolicyComponents>
</SignaturePolicy>"#,
            pdf_signature::trusted_list::CA_QC
        );
        let digest = pdf_signature::cms::Digest::Sha1.compute(&[policy.as_bytes()]);
        let url = "http://127.0.0.1:9/policy.xml";
        let document = Document::open(signed_with_cms(&policy_cms_carrying(
            &digest,
            Some(url),
            &[&signer],
            (&der(0x30, leaf.issuer), leaf.serial_number),
        )))
        .expect("a valid file");
        let list = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <tsl:TrustServiceStatusList xmlns:tsl=\"{}\" TSLTag=\"http://uri.etsi.org/19612/TSLTag\">\
             <tsl:SchemeInformation><tsl:TSLVersionIdentifier>6</tsl:TSLVersionIdentifier>\
             <tsl:TSLSequenceNumber>1</tsl:TSLSequenceNumber><tsl:SchemeTerritory>AT</tsl:SchemeTerritory>\
             <tsl:ListIssueDateTime>2026-11-01T00:00:00Z</tsl:ListIssueDateTime>\
             <tsl:NextUpdate><tsl:dateTime>2027-05-01T00:00:00Z</tsl:dateTime></tsl:NextUpdate>\
             </tsl:SchemeInformation><tsl:TrustServiceProviderList><tsl:TrustServiceProvider>\
             <tsl:TSPInformation><tsl:TSPName><tsl:Name xml:lang=\"en\">A provider</tsl:Name></tsl:TSPName>\
             </tsl:TSPInformation><tsl:TSPServices><tsl:TSPService><tsl:ServiceInformation>\
             <tsl:ServiceTypeIdentifier>{}</tsl:ServiceTypeIdentifier>\
             <tsl:ServiceName><tsl:Name xml:lang=\"en\">Qualified certificates</tsl:Name></tsl:ServiceName>\
             <tsl:ServiceDigitalIdentity><tsl:DigitalId><tsl:X509Certificate>{}</tsl:X509Certificate>\
             </tsl:DigitalId></tsl:ServiceDigitalIdentity><tsl:ServiceStatus>{}</tsl:ServiceStatus>\
             <tsl:StatusStartingTime>2024-01-01T00:00:00Z</tsl:StatusStartingTime>\
             </tsl:ServiceInformation></tsl:TSPService></tsl:TSPServices></tsl:TrustServiceProvider>\
             </tsl:TrustServiceProviderList></tsl:TrustServiceStatusList>",
            pdf_signature::trusted_list::NAMESPACE,
            pdf_signature::trusted_list::CA_QC,
            base64(&root),
            pdf_signature::trusted_list::GRANTED,
        );
        // 2027-01-01T00:00:00Z: inside the signer's validity, the list's period and the grant.
        let at = pdf_signature::x509::Instant::from_unix_seconds(1_798_761_600);
        let policy_of = |lists: Vec<(String, Vec<u8>)>| crate::TrustPolicy {
            // A host given lists and no anchor directory carries its clock with them (ADR 2842).
            anchors: pdf_signature::trust::Supply::of(Vec::new(), "no directory".to_owned(), at),
            acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            lists: pdf_signature::trusted_list::Lists::of(lists, "the tests".to_owned()),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        };
        let published = about(&document, &policy_of(Vec::new())).published;
        let copies = [super::FetchedCopy {
            published: published.first().expect("the URL qualifier's copy").clone(),
            octets: policy.clone().into_bytes(),
        }];
        let trust_sentence = |lists: Vec<(String, Vec<u8>)>| {
            super::about(&document, &OnceLock::new(), &policy_of(lists), &copies, &[])
                .notes
                .into_iter()
                .find(|note| note.contains("signing certificate trust condition"))
                .expect("the trust condition is said")
        };
        let listed = trust_sentence(vec![("tl.xml".to_owned(), list.into_bytes())]);
        assert!(listed.contains("trust condition is met"), "{listed}");
        assert!(
            listed.contains("the trusted list https://example.at/tl.xml the policy references"),
            "{listed}"
        );
        let unsupplied = trust_sentence(Vec::new());
        assert!(
            unsupplied.contains("trust condition is not evaluated"),
            "{unsupplied}"
        );
        assert!(
            unsupplied.contains("1 of its trust anchors were not searched"),
            "{unsupplied}"
        );
    }

    /// **The reference a bound policy names is what a host is asked to fetch** (ADR 2936): ETSI
    /// TS 119 172-2 clause 4.22.2.1 b) determines the trust point's anchors from the list its
    /// `TLReference` names. A focused document answers `Query::TrustedListReferences` with an
    /// empty list until a bound copy of its policy is held, and with the reference once it is.
    ///
    /// **The calibration is a copy no digest binds** (trap 13): the same policy with one octet
    /// added is nobody's agreement, so a location it names is not put to the reader.
    #[test]
    fn a_bound_policys_list_reference_is_answered_to_a_host() {
        use crate::{Answer, Command, DocumentId, Query, Viewer};
        let signer = hex(ITS_SIGNER);
        let leaf = pdf_signature::x509::parse(&signer).expect("the fixture signer");
        let policy = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<SignaturePolicy xmlns="http://uri.etsi.org/19172/v1.1.1#" xmlns:ds="http://www.w3.org/2000/09/xmldsig#">
  <Digest>
    <ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"/>
    <ds:DigestValue>AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=</ds:DigestValue>
    <ds:CanonicalizationMethod Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"/>
  </Digest>
  <PolicyComponents>
    <GeneralDetails>
      <SigPolicyDetails>
        <PolicyIdentifier>urn:oid:2.16.724.1.3.1.1.2.1.9</PolicyIdentifier>
        <PolicyName><tsl:Name xmlns:tsl="http://uri.etsi.org/02231/v2#" xml:lang="en">tests</tsl:Name></PolicyName>
      </SigPolicyDetails>
      <OtherDetails><DateOfIssue>2025-12-01T00:00:00Z</DateOfIssue>
        <SigningPeriod><NotBefore>2026-01-01T00:00:00Z</NotBefore></SigningPeriod></OtherDetails>
    </GeneralDetails>
    <PolicyRules><PolicyRule><SigningCertRules><SigningCertTrustConditions><SignerTrustTrees>
      <CertificateTrustPoint><TrustAnchors><TAsInTrustedList>
        <TLReference>https://example.at/tl.xml</TLReference>
        <ServiceTypes><tsl:URI xmlns:tsl="http://uri.etsi.org/02231/v2#">{}</tsl:URI></ServiceTypes>
      </TAsInTrustedList></TrustAnchors></CertificateTrustPoint></SignerTrustTrees>
      <SignerRevTrust><CertificateRevReq><EndRevReq>nocheck</EndRevReq><CACerts>nocheck</CACerts>
      </CertificateRevReq></SignerRevTrust></SigningCertTrustConditions></SigningCertRules>
    </PolicyRule></PolicyRules>
  </PolicyComponents>
</SignaturePolicy>"#,
            pdf_signature::trusted_list::CA_QC
        );
        let digest = pdf_signature::cms::Digest::Sha1.compute(&[policy.as_bytes()]);
        let bytes = signed_with_cms(&policy_cms_carrying(
            &digest,
            Some("http://127.0.0.1:9/policy.xml"),
            &[&signer],
            (&der(0x30, leaf.issuer), leaf.serial_number),
        ));
        let published = about(
            &Document::open(bytes.clone()).expect("a valid file"),
            &crate::TrustPolicy::default(),
        )
        .published;
        let published = published.first().expect("the URL qualifier's copy").clone();
        let answered = |copy: Option<Vec<u8>>| {
            let mut viewer = Viewer::new(200, 200, 1.0);
            let _ = viewer
                .handle(Command::Open {
                    id: DocumentId(1),
                    bytes: bytes.clone().into(),
                    password: None,
                    fragment: None,
                })
                .count();
            if let Some(copy) = copy {
                let _ = viewer
                    .handle(Command::PolicyCopy {
                        document: DocumentId(1),
                        policy: published.clone(),
                        copy,
                    })
                    .count();
            }
            match viewer.query(Query::TrustedListReferences) {
                Answer::TrustedListReferences(locations) => locations.to_vec(),
                other => panic!("an open document answers with a list: {other:?}"),
            }
        };
        assert_eq!(answered(None), Vec::<String>::new());
        assert_eq!(
            answered(Some(policy.clone().into_bytes())),
            ["https://example.at/tl.xml"]
        );
        let mut unbound = policy.into_bytes();
        unbound.push(b'\n');
        assert_eq!(answered(Some(unbound)), Vec::<String>::new());
        assert!(matches!(
            Viewer::new(200, 200, 1.0).query(Query::TrustedListReferences),
            Answer::None
        ));
    }

    /// The event comes from `Command::Report`, after the sentences, once per asking, and not at
    /// all where nothing is published (ADR 1738).
    #[test]
    fn the_report_hands_a_host_the_published_policies_after_its_sentences() {
        use crate::{Command, DocumentId, Event, Viewer};
        let kinds = |bytes: Vec<u8>| {
            let mut viewer = Viewer::new(200, 200, 1.0);
            let _ = viewer
                .handle(Command::Open {
                    id: DocumentId(1),
                    bytes: bytes.into(),
                    password: None,
                    fragment: None,
                })
                .count();
            viewer
                .handle(Command::Report)
                .filter_map(|event| match event {
                    Event::Reported { page: None, .. } => Some("reported".to_owned()),
                    Event::SignaturePoliciesPublished { document, policies } => Some(format!(
                        "published {} for {}",
                        policies
                            .iter()
                            .map(|policy| policy.url.as_str())
                            .collect::<Vec<_>>()
                            .join(" "),
                        document.0
                    )),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(signed_under_a_policy(Some("http://127.0.0.1:9/p.pdf"))),
            ["reported", "published http://127.0.0.1:9/p.pdf for 1"]
        );
        assert_eq!(kinds(signed_under_a_policy(None)), ["reported"]);
    }

    /// Annex K's form is said to be one, once per kind, on the annex's own two entries.
    ///
    /// §K.1: a processor that supports XFA forms "shall clearly indicate to the user when they are
    /// interacting with an XFA form that they are interacting with an XFA form". A hybrid form's
    /// sentence says what is carried out, and §K.1's permission — "a PDF processor may choose to
    /// not implement this feature" — is said to be taken where the form's template would generate
    /// its pages. The three kinds are the two entries' combinations a document can state; **the
    /// control is the same form without `/XFA`**, which is an `AcroForm` and owes nothing (trap
    /// 11). ADRs 1932, 2430.
    #[test]
    fn an_xfa_form_is_said_to_be_one_and_what_of_it_is_carried_out() {
        let said = |catalog: &str| {
            about(
                &document(&[
                    catalog,
                    "<< /Type /Pages /Kids [] /Count 0 >>",
                    "<< /Length 9 >>\nstream\n<xdp:xdp>\nendstream",
                ]),
                &crate::TrustPolicy::default(),
            )
            .notes
            .join("\n")
        };
        let hybrid =
            said("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] /XFA 3 0 R >> >>");
        assert!(
            hybrid.contains("carries an XFA form (Annex K)")
                && hybrid.contains("its AcroForm")
                && hybrid.contains("keeps the form's XFA data consistent")
                && hybrid.contains("an entry it refuses")
                && hybrid.contains("is made at every level")
                && hybrid.contains("URL-encoded, XDP or XML body")
                && !hybrid.contains("§K.1"),
            "{hybrid}"
        );
        let dynamic = said(
            "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true \
             /AcroForm << /Fields [] /XFA [(xdp:xdp) 3 0 R] >> >>",
        );
        assert!(
            dynamic.contains("makes its pages itself")
                && dynamic.contains("§K.1 permits")
                && dynamic.contains("often only a notice"),
            "{dynamic}"
        );
        let flag_alone = said("<< /Type /Catalog /Pages 2 0 R /NeedsRendering true >>");
        assert!(flag_alone.contains("it holds no such form"), "{flag_alone}");
        let acroform = said("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [] >> >>");
        assert!(!acroform.contains("XFA"), "{acroform}");
    }

    /// **What ETSI TS 119 615 clause 4.1 said is said**, in the clause's own indications, and no
    /// list is searched under a list of trusted lists it did not authenticate (PRO-4.2.4-02); a
    /// directory holding neither that list nor the Official Journal's certificates is believed on
    /// the host's word and says which of the two it was (ADR 2842).
    #[test]
    fn a_list_of_trusted_lists_that_fails_clause_4_1_is_said_and_nothing_is_searched() {
        let policy = |files: Vec<(&str, &[u8])>| crate::TrustPolicy {
            anchors: pdf_signature::trust::Supply::none(),
            acceptance: pdf_signature::verdict::Acceptance::RevocationMustBeGood,
            lists: pdf_signature::trusted_list::Lists::of(
                files
                    .into_iter()
                    .map(|(name, octets)| (name.to_owned(), octets.to_vec()))
                    .collect(),
                "the directory a test named".to_owned(),
            ),
            suites: pdf_signature::verdict::SuiteConstraint::default(),
        };
        let said = |trust: &crate::TrustPolicy| {
            let reading = trust
                .lists
                .read(pdf_signature::x509::Instant::from_unix_seconds(
                    1_790_812_800,
                ));
            let mut notes = Vec::new();
            super::lists_note(trust, &reading, &mut notes);
            notes.join("\n")
        };
        let failed = said(&policy(vec![("eu-lotl.xml", b"<not-a-list/>")]));
        assert!(
            failed.contains(
                "was not authenticated against the Official Journal's certificates (ETSI TS 119 \
                 615 clause 4.1: LOTL_VERIFICATION_FAILED (LOTL_UNREADABLE"
            ),
            "{failed}"
        );
        assert!(
            failed.contains("so no trusted list was searched"),
            "{failed}"
        );
        let vouched = said(&policy(vec![("at.xml", b"<not-a-list/>")]));
        assert!(
            vouched.contains(
                "Neither the European Commission's list of trusted lists nor the Official \
                 Journal's certificates were among them"
            ),
            "{vouched}"
        );
        assert!(
            vouched.contains("at.xml is not a trusted list this reader can use"),
            "{vouched}"
        );
    }

    /// ETSI EN 319 412-5's statements are named by their own ASN.1 names with their clauses, as
    /// the issuer's claims, and no level is worded from them (ADR 2835): none of "QES", "qualified
    /// electronic signature" or "qualified certificate" appears in what they produce.
    #[test]
    fn a_certificates_statements_are_named_and_never_a_level() {
        use pdf_signature::qc_statement::{QcStatements, QcType, Stated};
        let read = Stated::Read(QcStatements {
            compliance: true,
            sscd: true,
            types: Some(vec![QcType::Esign]),
            legislation: Some(vec!["CH".to_owned()]),
            others: vec!["0.4.0.1862.1.3".to_owned()],
        });
        let said = super::statements_sentence(&read);
        for named in [
            "QcCompliance (clause 4.2.1)",
            "QcSSCD (clause 4.2.2)",
            "QcType esign (clause 4.2.3)",
            "QcCClegislation CH (clause 4.2.4)",
            "statement 0.4.0.1862.1.3",
            "its issuer's claims",
        ] {
            assert!(said.contains(named), "{named} in {said}");
        }
        for level in ["QES", "qualified"] {
            assert!(!said.contains(level), "{level} in {said}");
        }
        let none = super::statements_sentence(&Stated::Nothing);
        assert!(none.contains("makes none of the statements"), "{none}");
    }

    /// ETSI TS 119 172-4 REQ-4.5-01 d) iii) 3): ETSI TS 119 615 clause 4.7's outputs are said in
    /// the clause's own spelling with the list they came from, and a token not established is
    /// said as not determined for clause 4.7.1's proviso. d) i): a listed service is named with
    /// its type and its status at the token's generation time, and with lists given and none
    /// listing the authority, the absence is said.
    #[test]
    fn a_tokens_qualification_and_listing_are_said_in_the_clauses_words() {
        use pdf_signature::trusted_list::Authentication;
        use pdf_signature::trusted_list::time_stamp::{
            Answer, Indication, ListedAuthority, Outputs, SubStatus, TSA_QTST,
        };
        use pdf_signature::verdict::applicability::EuQualified;
        let failed = EuQualified::Determined(Answer::Determined(Outputs {
            results: Indication::Qualified,
            status: pdf_signature::trusted_list::Status::Failed,
            sub_status: vec![SubStatus::ResultsDifferAtGeneration(
                Indication::NotQualified,
            )],
            country: Some("AT".to_owned()),
            tsp_name: None,
        }));
        assert_eq!(
            super::eu_qualified_words(&failed),
            "ETSI TS 119 615 clause 4.7 answers Qualified with PROCESS_FAILED (at the token's \
             generation time the answer was Not_Qualified) by the trusted list of AT"
        );
        assert!(
            super::eu_qualified_words(&EuQualified::TokenNotEstablished)
                .contains("only for a token that is valid")
        );
        let listed = ListedAuthority {
            territory: "AT".to_owned(),
            sequence_number: 42,
            provider: "A provider".to_owned(),
            service: "A stamp".to_owned(),
            service_type: TSA_QTST.to_owned(),
            status_at_generation: Some(
                "http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/granted".to_owned(),
            ),
            authentication: Authentication::VouchedForByTheHost,
        };
        let said = super::listed_words(&failed, std::slice::from_ref(&listed));
        assert!(
            said.contains(
                "\"A stamp\" of \"A provider\" in the list of AT, of type \
                 http://uri.etsi.org/TrstSvc/Svctype/TSA/QTST, \
                 http://uri.etsi.org/TrstSvc/TrustedList/Svcstatus/granted at the token's \
                 generation time"
            ),
            "{said}"
        );
        assert!(super::listed_words(&failed, &[]).contains("absent from every trusted list"));
        assert!(super::listed_words(&EuQualified::NoListSupplied, &[]).contains("was not asked"));
    }

    /// ETSI TS 119 615 clause 4.4's outputs are said in the clause's own indications, with the
    /// list they came from, and named as being about the certificate: no level of the signature
    /// ("QES", "qualified electronic signature") is worded from them (ADR 2835, ADR 2864). A host
    /// that supplied no list of the issuer's territory hears that, not `Not_Qualified`.
    #[test]
    fn a_certificates_qualification_is_said_in_the_clauses_indications_and_never_a_level() {
        use pdf_signature::trusted_list::determination::qscd::{Qscd, QscdIndication};
        use pdf_signature::trusted_list::determination::{
            Determination, Indication, Purpose, QcStatus, Qualification, SubStatus,
        };
        let determined = Qualification::Determined {
            territory: "AT".to_owned(),
            sequence_number: 42,
            determination: Determination {
                status: QcStatus::PassedWithWarning,
                sub_status: vec![SubStatus::NotEnoughInfoOnQcType(Purpose::ESig)],
                results: vec![
                    Indication::IndetQcForESig,
                    Indication::NotQualifiedForESeal,
                    Indication::NotQwac,
                ],
                sets_of_qe: [Vec::new(), Vec::new(), Vec::new()],
            },
            qscd: Qscd {
                status: QcStatus::Passed,
                sub_status: Vec::new(),
                result: Some(QscdIndication::Indeterminate),
            },
        };
        let said = super::qualification_sentence(&determined);
        for named in [
            "trusted list of AT (sequence number 42)",
            "INDET_QC_For_eSig, Not_Qualified_For_eSeal, Not_QWAC",
            "PROCESS_PASSED_WITH_WARNING: WARNING_T1_Not_Enough_Info_on_QC_Type",
            "clause 4.5 finds its key QSCD_INDETERMINATE (PROCESS_PASSED)",
            "not the signature's level",
        ] {
            assert!(said.contains(named), "{named} in {said}");
        }
        for level in ["QES", "qualified electronic signature"] {
            assert!(!said.contains(level), "{level} in {said}");
        }
        let absent = super::qualification_sentence(&Qualification::NoListForTerritory("AT".into()));
        assert!(absent.contains("No trusted list of AT"), "{absent}");
        assert!(!absent.contains("Not_Qualified"), "{absent}");
    }

    /// ETSI EN 319 102-1 clause 5.2.8.4.2.7 makes an unconstrained assertion available, so a
    /// claimed one is said with what it states; SAML 2.0 core section 2.3.3 forbids relying on one
    /// whose signature is invalid, so its contents are withheld and the reason said (ADR 2922).
    #[test]
    fn a_signers_saml_assertion_is_said_and_an_invalid_one_withheld() {
        use pdf_signature::saml::Saml;
        use pdf_signature::verdict::applicability::{AssertionKind, CarriedAssertion};
        let root = "<saml:Assertion xmlns:saml=\"urn:oasis:names:tc:SAML:2.0:assertion\" \
                    ID=\"A1\" IssueInstant=\"2026-01-01T00:00:00Z\" Version=\"2.0\">\
                    <saml:Issuer>https://attributes.example</saml:Issuer>";
        let statement = "<saml:AttributeStatement><saml:Attribute FriendlyName=\"role\" \
                         Name=\"urn:oid:2.5.4.72\" \
                         NameFormat=\"urn:oasis:names:tc:SAML:2.0:attrname-format:uri\">\
                         <saml:AttributeValue>sales director</saml:AttributeValue>\
                         </saml:Attribute></saml:AttributeStatement></saml:Assertion>";
        let claimed = CarriedAssertion {
            kind: AssertionKind::Claimed,
            saml: Some(Saml::of(format!("{root}{statement}").as_bytes())),
            signer: None,
        };
        let said = super::assertion_sentence(1, &claimed);
        assert!(said.contains("clause 5.2.6.2"), "{said}");
        assert!(said.contains("https://attributes.example"), "{said}");
        assert!(
            said.contains("role (urn:oid:2.5.4.72) = sales director"),
            "{said}"
        );
        assert!(said.contains("not signed"), "{said}");
        // A signature with no `SignedInfo` is a shape XML Signature forbids: invalid, withheld.
        let broken = format!(
            "{root}<ds:Signature xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\">\
             </ds:Signature>{statement}"
        );
        let signed = CarriedAssertion {
            kind: AssertionKind::Signed,
            saml: Some(Saml::of(broken.as_bytes())),
            signer: None,
        };
        let said = super::assertion_sentence(2, &signed);
        assert!(said.contains("is invalid"), "{said}");
        assert!(!said.contains("sales director"), "{said}");
    }

    /// ETSI TS 119 172-4 clause 4.4.2's answers worded (ADR 2866): "qualified" about the signature
    /// only where REQ-4.4.2-06 holds, the requirement that decided every answer named, and Annex
    /// A's type and identifier only where clause 4.2's validation passed.
    #[test]
    fn a_level_is_worded_from_the_joins_own_output() {
        use pdf_signature::verdict::Level;
        use pdf_signature::verdict::level::{Answer, Purpose, Requirement, Validation};
        let qualified = super::level_sentence(Some(&Level {
            answer: Answer::Qualified(Purpose::Signature),
            decided_by: Requirement::Join,
            certificate: Some(Purpose::Signature),
            validation: Validation::PASSED,
        }));
        for named in [
            "technically suitable to implement an EU qualified electronic signature (QES, \
             REQ-4.4.2-06)",
            "0.4.0.191724.1.2.1",
        ] {
            assert!(qualified.contains(named), "{named} in {qualified}");
        }
        let on_no_device = super::level_sentence(Some(&Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Device,
            certificate: Some(Purpose::Seal),
            validation: Validation::PASSED,
        }));
        for named in [
            "EU qualified certificate for electronic seals",
            "indeterminate",
            "REQ-4.4.2-05",
            "advanced electronic seal supported by an EU qualified certificate",
            "0.4.0.191724.1.2.5",
        ] {
            assert!(on_no_device.contains(named), "{named} in {on_no_device}");
        }
        assert!(!on_no_device.contains("suitable"), "{on_no_device}");
        let not_qualified = super::level_sentence(Some(&Level {
            answer: Answer::Indeterminate,
            decided_by: Requirement::Certificate,
            certificate: None,
            validation: Validation {
                references_its_certificate: true,
                status_checked_and_fresh: false,
            },
        }));
        assert!(not_qualified.contains("REQ-4.4.2-02"), "{not_qualified}");
        assert!(!not_qualified.contains("type"), "{not_qualified}");
        let joined_without_validation = super::level_sentence(Some(&Level {
            answer: Answer::NotQualified,
            decided_by: Requirement::Join,
            certificate: Some(Purpose::Signature),
            validation: Validation {
                references_its_certificate: false,
                status_checked_and_fresh: true,
            },
        }));
        assert!(
            joined_without_validation.contains("not determined as an EU qualified")
                && joined_without_validation.contains("REQ-4.4.2-06"),
            "{joined_without_validation}"
        );
        // Review 2388 Y12: the constraint that failed is the one said, and the other is not.
        assert!(
            joined_without_validation.contains("references the signing certificate (h)")
                && !joined_without_validation.contains("fresh"),
            "{joined_without_validation}"
        );
        assert!(
            super::level_sentence(None).contains("was not determined"),
            "a listed path with no level claims nothing"
        );
    }

    /// Clause 9.5's two kinds of issue, for the test below: an authority's key outlived over its
    /// period, and a pair of families not compared.
    fn with_clause_9_5(
        assessment: &mut pdf_signature::verdict::applicability::ts_119_312::Assessment,
    ) {
        use pdf_signature::verdict::applicability::ts_119_312;
        use pdf_signature::x509::Instant;
        let ca = ts_119_312::KeyRole::CertificationAuthority { position: 1 };
        let rsa = pdf_signature::trust::KeyParameters::Rsa {
            modulus_bits: 2_048,
            pss: Some(true),
        };
        assessment.other_keys(&[ts_119_312::OtherKey {
            role: ca,
            key: rsa,
            until: Some(Instant::from_unix_seconds(1_798_761_600)),
        }]);
        assessment.certifications(&[ts_119_312::Certification {
            certifier: (
                ca,
                pdf_signature::trust::KeyParameters::Ecdsa(pdf_signature::ecdsa::Curve::P256),
            ),
            certified: (ts_119_312::KeyRole::Signer, rsa),
        }]);
    }

    /// **A delta revocation list the validation set aside is said as set aside** (review
    /// 2468-S07, ADR 4249): the report's time for it names it a delta and says it was not applied,
    /// where a complete list's says only that it was issued.
    #[test]
    fn a_delta_list_set_aside_is_said_as_not_applied() {
        use pdf_signature::revocation::Evidence;
        use pdf_signature::verdict::applicability::{Assurance, TimeKind, Timing};
        use pdf_signature::x509::Instant;
        let said = super::times_sentence(&[Timing {
            kind: TimeKind::DeltaListSetAside {
                next_update: Some(Instant::from_unix_seconds(1_819_756_800)),
            },
            at: Instant::from_unix_seconds(1_789_430_400),
            assurance: Assurance::StatedBy(Evidence::CertificateRevocationList),
        }]);
        assert!(
            said.contains(
                "a delta revocation list about the signer's certificate issued at \
                 2026-09-15T00:00:00Z, next update 2027-09-01T00:00:00Z, set aside because this program does not apply delta lists"
            ),
            "{said}"
        );
    }

    /// A list whose signature this program could not check is said as that beside its time (review
    /// 3356 C05, ADR 10359), and not as its issuer's statement.
    #[test]
    fn a_list_whose_signature_was_not_checked_is_said_as_that() {
        use pdf_signature::revocation::Evidence;
        use pdf_signature::verdict::applicability::{Assurance, TimeKind, Timing};
        use pdf_signature::x509::Instant;
        let said = super::times_sentence(&[Timing {
            kind: TimeKind::ListIssued { next_update: None },
            at: Instant::from_unix_seconds(1_789_430_400),
            assurance: Assurance::StatedUnchecked(Evidence::CertificateRevocationList),
        }]);
        assert!(
            said.contains(
                "as a certificate revocation list under its issuer's name states it, whose \
                 signature this program could not check"
            ),
            "{said}"
        );
        let said = super::times_sentence(&[Timing {
            kind: TimeKind::ListIssued { next_update: None },
            at: Instant::from_unix_seconds(1_789_430_400),
            assurance: Assurance::StatedUnderTheName(Evidence::CertificateRevocationList),
        }]);
        assert!(
            said.contains(
                "signed by the key of another certificate of that name and not by the one that \
                 issued the signer's"
            ),
            "{said}"
        );
    }

    /// A report holding one of each item, for the test below.
    fn applicability_report() -> pdf_signature::verdict::applicability::Report {
        use pdf_signature::cms::Digest;
        use pdf_signature::signature::Family;
        use pdf_signature::timestamp::Accuracy;
        use pdf_signature::trust::names::Name;
        use pdf_signature::verdict::Proof;
        use pdf_signature::verdict::applicability::{
            Assurance, ClaimedIn, Cryptography, EuQualified, Report, Scope, SignatureAttribute,
            Signer, TimeKind, Timing, ts_119_312,
        };
        use pdf_signature::x509::Instant;
        let subject = pdf_signature::trust::names::attributes_of(&[
            0x31, 0x0B, 0x30, 0x09, 0x06, 0x03, 0x55, 0x04, 0x41, 0x0C, 0x02, 0x46, 0x34,
        ])
        .expect("a one-attribute name reads");
        Report {
            scope: Scope::EuQualifiedUsingTrustedLists,
            signer: Ok(Signer {
                subject,
                alternative_names: vec![Name::Rfc822("f4@example.org".to_owned())],
                pseudonym: Some("F4".to_owned()),
            }),
            times: vec![
                Timing {
                    kind: TimeKind::ClaimedSigningTime(ClaimedIn::SigningTimeAttribute),
                    at: Instant::from_unix_seconds(100),
                    assurance: Assurance::Claimed,
                },
                Timing {
                    kind: TimeKind::SignatureTimestamp,
                    at: Instant::from_unix_seconds(200),
                    assurance: Assurance::Token {
                        established: true,
                        policy: "1.2.3.4".to_owned(),
                        accuracy: Some(Accuracy {
                            seconds: 1,
                            millis: 0,
                            micros: 0,
                        }),
                        eu_qualified: EuQualified::NoListSupplied,
                        listed: Vec::new(),
                    },
                },
                Timing {
                    kind: TimeKind::BestSignatureTime,
                    at: Instant::from_unix_seconds(200),
                    assurance: Assurance::Best(Proof::ThisSignaturesTimestampAttribute),
                },
            ],
            attributes: vec![
                SignatureAttribute {
                    identifier: "1.2.840.113549.1.9.16.2.16".to_owned(),
                    name: Some("commitment-type-indication (ETSI EN 319 122-1)"),
                    signed: true,
                    commitment: Some((
                        "1.2.840.113549.1.9.16.6.1".to_owned(),
                        Some("proof of origin"),
                    )),
                    assertions: Vec::new(),
                },
                SignatureAttribute {
                    identifier: "1.2.3.5".to_owned(),
                    name: None,
                    signed: false,
                    commitment: None,
                    assertions: Vec::new(),
                },
            ],
            cryptography: Cryptography::Suite {
                digest: Digest::Sha256,
                family: Family::Rsa,
                key_bits: 2048,
            },
            // ETSI TS 119 312 at a best signature time in 2026 and a validation in 2027:
            // `RSA-PKCS#1v1_5` and `sha256-with-rsa` are a bare `L`, and a 2048-bit modulus is
            // its Table 6's `L[2026]`, passed by the validation.
            // Clause 9.3: a certificate valid until 2027-01-01 outlives Table 6's `L[2026]`.
            security: Some({
                let mut assessment = ts_119_312::Assessment::of(&ts_119_312::Asked {
                    digest: Digest::Sha256,
                    family: Family::Rsa,
                    key_bits: 2048,
                    subgroup_bits: None,
                    signed: Instant::from_unix_seconds(1_790_812_800),
                    now: Instant::from_unix_seconds(1_798_761_600),
                });
                assessment.signer_key(Some(Instant::from_unix_seconds(1_798_761_600)));
                with_clause_9_5(&mut assessment);
                assessment
            }),
            // REQ-4.5-01 i): information issued fifty seconds before the best signature time.
            freshness: Some(pdf_signature::verdict::applicability::Freshness {
                issued: Instant::from_unix_seconds(150),
                best_signature_time: Instant::from_unix_seconds(200),
            }),
        }
    }

    /// ETSI TS 119 172-4 REQ-4.5-01: each item of the report is a sentence naming it — a)'s scope
    /// in the clause's own words, b)'s subject and alternative names, c)'s pseudonym, d)'s times
    /// each with its assurance (a claim as a claim, a token's policy and accuracy, its EU
    /// qualification said as not determined), f)'s attributes by set with a commitment named, and
    /// h)'s suite with its potential security issues against ETSI TS 119 312 — a legacy algorithm
    /// and suite, a legacy modulus size, a phase-out passed by validation, and clause 9.3's key
    /// outlived by its certificate, and clause 9.5's authority's key outlived over its period and
    /// not compared across families with the signer's. REQ-4.2-03 f)'s
    /// warning names the suite and says INDETERMINATE, never invalid.
    #[test]
    fn the_applicability_report_says_each_item_of_req_4_5_01() {
        let report = applicability_report();
        let said = super::applicability_sentences(&report).join(". ");
        for named in [
            "REQ-4.5-01 a) names, in its words: \"Signature applicability rules checking \
             (validation rules) for European qualified electronic signatures/seals using trusted \
             lists\" — \"validation of digital signature",
            "i.e. either Directive 1999/93/EC [i.2] or Regulation (EU) No 910/2014 [i.1]\"",
            "the subject pseudonym=F4, and the subject alternative names rfc822Name f4@example.org \
             (REQ-4.5-01 b))",
            "The signer used a pseudonym, \"F4\"",
            "the claimed signing time 1970-01-01T00:01:40Z in its signingTime attribute (a claim by the signer, \
             which proves nothing)",
            "its signature timestamp's time 1970-01-01T00:03:20Z (established by the token's validation, under the \
             time-stamping policy 1.2.3.4, accurate to 1000000 microseconds; whether it is an EU \
             qualified time stamp",
            "the best signature time 1970-01-01T00:03:20Z (fixed by this signature's timestamp attribute)",
            "signed — commitment-type-indication (ETSI EN 319 122-1), committing to proof of \
             origin; unsigned — 1.2.3.5",
            "The revocation status information that decided the signing certificate's status \
             was issued 150 seconds after the epoch (1970-01-01T00:02:30Z), 50 seconds before the best signature time \
             (REQ-4.5-01 i))",
            "SHA256 under RSA (PKCS #1 v1.5) with a 2048-bit key (REQ-4.5-01 h)). Against ETSI TS \
             119 312 V2.1.1 (2026-06), its potential security issues: ",
            "Table 2, clause 6.2.1 lists its signature algorithm RSA-PKCS#1v1_5 as legacy, phased \
             out on 31 December 2034 unless a later release extends it",
            "Table 4, clause 7.3 lists its combination of digest and algorithm sha256-with-rsa as \
             legacy",
            "Table 6, clause 8.4 lists its modulus's size at least 1 900 and below 3 000 bits as \
             legacy, phased out no later than 31 December 2026, which had passed by this \
             validation, though not by the best signature time",
            "clause 9.3 asks the signer's key to remain suitable until its certificate's \
             notAfter, 1798761600 seconds after the epoch (2027-01-01T00:00:00Z), and Table 6, clause 8.4 lists its \
             modulus's size at least 1 900 and below 3 000 bits as legacy, phased out no later \
             than 31 December 2026, which is before it",
            "clause 9.5 asks the key of the certification authority at position 1 of the path \
             to resist until 1798761600 seconds after the epoch (2027-01-01T00:00:00Z), the latest notAfter of its \
             certificate and of those relying on it, and Table 6, clause 8.4 lists its modulus's \
             size at least 1 900 and below 3 000 bits as legacy",
            "clause 9.5 requires the key of the certification authority at position 1 of the \
             path to be at least as strong as the key of the signer it certifies, and the two are of families the \
             document gives no common measure for, so they were not compared",
        ] {
            assert!(said.contains(named), "{named} in {said}");
        }
        let warning = super::unsupported_suite_sentence("1.2.3");
        assert!(
            warning.contains("1.2.3, is not supported")
                && warning.contains("REQ-4.2-03 f)")
                && warning.contains("INDETERMINATE"),
            "{warning}"
        );
    }

    /// A signer whose names do not read is said with the reader's own sentence for why, not its
    /// debug form.
    #[test]
    fn a_signer_whose_names_do_not_read_says_why_in_words() {
        let said = super::signer_sentence(&Err(pdf_signature::trust::names::Unreadable::Malformed));
        assert!(
            said.contains("for the report (the names are not encoded as their type), so"),
            "{said}"
        );
    }
}

#[cfg(test)]
#[path = "notes/timestamp_revocation_spec_audit.rs"]
mod timestamp_revocation_spec_audit;
