//! What a conversion does to a signed document: `doc/pdf-a-conversion-limits.md` section 3.6.
//!
//! # The assertion cannot cross, and the choice is what the output says about that
//!
//! A signature covers a byte range of one file — ISO 32000-2 §12.8.1's `/ByteRange` "should be
//! the entire PDF file, including the signature dictionary but excluding the signature value
//! itself" — and a conversion is a rewrite: every offset moves. So the cryptographic assertion a
//! signature makes is gone from the output whatever else the conversion does, and the only choice
//! left is between an output that *says so* and one that carries the signature dictionary into
//! bytes it no longer covers. ADR 1006 found this verb had been writing the second kind for as
//! long as it existed. This module is the first kind.
//!
//! What goes, and the sentence deciding each:
//!
//! - **Each signature field's value.** §12.7.5.5: "the field value ( V ), if present, shall be a
//!   signature dictionary containing the signature". The dictionary *is* the assertion, so it is
//!   what leaves. Its NOTE 2 says what signing touched — "at least the V entry and usually also
//!   the AP entry" — and only the first of those is undone: the field, its widget and its
//!   appearance stay, because the appearance "is there strictly for the purpose of providing a
//!   way for a human verifier to perform their own verification of the visual representation"
//!   and because ISO 19005-2 section 6.3.3 requires an annotation to carry one. §12.7.5.5 also
//!   forbids a processor to "incorporate the validation status of a signature … into the
//!   appearance", so an appearance kept after its signature is gone asserts nothing false.
//! - **The permissions dictionary's `DocMDP` and `UR3` entries.** Table 263 makes each one a
//!   signature: `DocMDP` has a processor "enforce the permissions specified by the P entry … and
//!   … also validate the corresponding signature", and `UR3`'s rights are granted "\[i]f the
//!   signature is valid". Neither rests on anything once the signature is gone, and §12.8.2.3
//!   says of the second outright that a processor which modifies the document beyond the rights
//!   "should remove that signature prior to writing the newly modified PDF". The dictionary
//!   itself stays, empty where nothing else was in it: Table 263 makes every entry optional and
//!   an empty one states nothing.
//! - **Table 225's `AppendOnly` bit** of the form's `/SigFlags`: "\[i]f set, the document contains
//!   signatures that may be invalidated if the PDF file is saved … in a way that alters its
//!   previous contents". The output contains none, so the flag is cleared; the
//!   `SignaturesExist` bit beside it stays, because the *fields* do.
//!
//! What stays, and why: the field's `/Lock` and `/SV` (Table 235), which constrain the *next*
//! signing rather than describe the last one; §12.8.4.3's `/DSS`, which holds certificates and
//! revocation data that name no byte of this file; §12.8.7's `/Legal` attestation, which counts
//! features of the document and is as true after the rewrite as before.
//!
//! # A signature is reported before it is removed, and against the source
//!
//! Section 3.6 asks that "\[t]he report names each signature, its signer and whether it currently
//! validates". Each [`SourceSignature`] is that line: `/Name`, `/M`, and the answers to §12.8.1's
//! first two questions — [`pdf_signature::signature::Signature::integrity`] and
//! [`Signature::authenticity`] — computed over the *source's* bytes, which is the only file the
//! signature was ever a statement about. Its `/ByteRange` coverage is stated the same way, so a
//! range the source got wrong is written into the report rather than dropped with the rest (ADR
//! 1003). Nothing here uses the word *valid*, for the reason `pdf_signature::signature` gives: a
//! matching digest and a verifying value prove the file and the certificate belong together, and
//! say nothing about who the signer is.
//!
//! # The population, and the proof
//!
//! Three routes reach a signature dictionary and all three are walked: the form's field tree
//! (§12.8.1: an approval or certification signature "shall be the value of a signature field"),
//! every page's `/Annots` — for a widget carrying `/FT /Sig` and a signed `/V` outside any field
//! tree, which the corpus holds — and the catalog's `/Perms`. After the conversion the output is
//! walked the same three ways, and a signature still found refuses the file: a report that
//! promised the assertion was gone must not sit beside an output that still carries it.
//!
//! # A key nobody defines is not a signature
//!
//! ISO 19005-2 section 6.1.12 and ISO 19005-4 section 6.1.11 allow a permissions dictionary no
//! key but `UR3` and `DocMDP`. §12.8.6 says what any other key would be: "\[e]ach entry in this
//! dictionary … shall specify the name of a permission handler", and Table 263 lists "the
//! currently defined entries", which are those two. A key naming a handler the standard does not
//! define is one no conforming processor of either edition can consult, so nothing any reader of
//! the file did ever turned on it, and removing it changes what no reader can see — a mechanical
//! rewrite, [`foreign_handlers`], rather than a loss. The report names the key.

mod stated;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use pdf_model::Pages;
use pdf_model::view::QualifiedName;
use pdf_signature::signature::{
    self, Authenticity, Coverage, Integrity, Modification, Signature, Signed, SignerName,
};
use pdf_syntax::object::{Dictionary, Object, ObjectId};
use pdf_syntax::{Document, text_string};

use super::decision::Because;

/// How many links of a `/Parent` chain are climbed from one field, the figure every whole-file
/// writer of this tree walks a form by.
///
/// The field tree is walked whole, each object once. A climb is made again from every field, so a
/// chain as long as the file would cost its square: past this figure a field's type is not known,
/// and the source is refused by name ([`PARENT_CHAIN_TOO_LONG`], ADR 9558).
const MAX_PARENT_LINKS: usize = pdf_syntax::serialize::MAX_FIELD_DEPTH;

/// Why a source whose field states its type past [`MAX_PARENT_LINKS`] is refused.
const PARENT_CHAIN_TOO_LONG: &str = "a form field of this document is more than 256 links of the \
     Parent chain below the ancestor whose field type it would inherit (ISO 32000-2 §12.7.4.1), \
     further than this converter climbs, so whether it is a signature field, whose signature the \
     conversion has to remove and report, is not known";

/// Most signatures one conversion reports and removes.
///
/// Each one is hashed over the whole source, so a thousand of them is a thousand reads of the
/// file; a document past this many is refused with the count rather than converted in silence.
const MAX_SIGNATURES: usize = 256;

/// Why a signature field written as a direct object cannot be unsigned.
const FIELD_IS_DIRECT: &str = "a signature field is written directly into its parent's Kids or \
     the form's Fields array rather than as an object of its own, and this rewrite edits objects, \
     so its value cannot be removed without rewriting the array that holds it; §12.7.3's Table \
     224 makes Fields an array of references and §12.7.4.1 says the same of Kids, so this shape \
     is the producer's departure rather than a construction this converter reads. Not built";

/// Why a widget written as a direct object cannot be unsigned.
const WIDGET_IS_DIRECT: &str = "a widget carrying a signature is written directly into a page's \
     Annots array rather than as an object of its own, and this rewrite edits objects; §12.5.2's \
     Table 166 makes an annotation a dictionary a page's Annots array refers to. Not built";

/// Where a dictionary the rewrite edits stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Site {
    /// Written directly inside the catalog, so it is edited where the catalog is rewritten.
    InCatalog,
    /// An object of its own, edited when the walk reaches it.
    Object(ObjectId),
}

/// The object that holds the value of a reference: the source's signatures are read where it
/// wrote them, links and all (§7.3.10, ADR 10388).
fn place(document: &Document, value: &Object) -> Option<ObjectId> {
    value.as_reference().map(|named| document.place_of(named).0)
}

impl Site {
    /// The site of a catalog entry: its object where the entry refers to one, the catalog
    /// itself where the entry is written directly.
    pub(super) fn of(entry: &Object) -> Self {
        entry.as_reference().map_or(Self::InCatalog, Self::Object)
    }
}

/// Which route reached a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    /// The value of a field in the form's field tree (§12.8.1).
    Field,
    /// The value of a widget a page's `/Annots` names, outside any field tree.
    Widget,
    /// The permissions dictionary's `DocMDP` entry (Table 263), and no field's value.
    DocMdp,
    /// The permissions dictionary's `UR3` entry (Table 263), which §12.8.1 puts in no field.
    UsageRights,
}

impl Reached {
    /// A stable word for the report's machine-readable form.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Field => "field",
            Self::Widget => "widget",
            Self::DocMdp => "doc-mdp",
            Self::UsageRights => "usage-rights",
        }
    }
}

pub use stated::{StatedByTheValue, StatedCertificate, StatedTime};

/// One signature the source carries, worded for the report.
///
/// `doc/pdf-a-conversion-limits.md` section 3.6's line: who signed, when, and what verifying the
/// signature over the source found — all computed before the rewrite, because the source is the
/// only file the signature was ever about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSignature {
    /// Where the signature was reached.
    pub reached: Reached,
    /// What holds it: the field's fully qualified name (§12.7.4.2), or the permissions entry.
    pub at: SignatureAt,
    /// Who signed: the name in the signer's certificate, and `/Name` only where no certificate
    /// yields one (Table 255; ADR 11111). `None` for a time stamp, which nobody signs.
    pub name: Option<SignerName>,
    /// `/Name` where the certificate names the signer otherwise: what whoever made the file typed.
    pub stated_name: Option<String>,
    /// The time of signing by the signer's own clock: the signature's `signing-time` attribute,
    /// and `/M` as the file has it only where there is none (Table 255).
    pub signed_at: Option<String>,
    /// `/Reason`, where the signer stated one.
    pub reason: Option<String>,
    /// `/Type /DocTimeStamp` (§12.8.5) rather than a signature.
    pub timestamp: bool,
    /// Who signed, who issued the certificate and which time a timestamp states, as the value says.
    pub stated: StatedByTheValue,
    /// The changes a certification signature's `DocMDP` transform permitted, in words, where
    /// the permissions dictionary enforced one — the restriction the output no longer states.
    pub permitted: Option<String>,
    /// What `/ByteRange` covered of the source, in one sentence.
    pub coverage: String,
    /// §12.8.1's first question over the source, in one sentence: did the bytes change?
    pub integrity: String,
    /// §12.8.1's second question over the source, in one sentence: does the value verify under
    /// the certificate the file carries?
    pub authenticity: String,
}

/// What holds a signature, as the report names it.
///
/// A field's name is §12.7.4.2's, kept as a link to its parent's ([`QualifiedName`]) and written
/// out only where the report is: a tree of fields each naming itself by one long shared string
/// would otherwise hold the string once per level per field (review 2496's B01, ADR 4959).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignatureAt {
    /// A field or a widget merged with one, by its fully qualified name.
    Field(QualifiedName),
    /// A field or a widget that states no name, by its object.
    Object(ObjectId),
    /// An entry of the permissions dictionary (Table 263), in words.
    Entry(&'static str),
    /// A field written directly, which states no name and has no object.
    Unnamed,
}

impl fmt::Display for SignatureAt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Field(name) => write!(f, "{name}"),
            Self::Object(id) => write!(f, "object {id}"),
            Self::Entry(entry) => f.write_str(entry),
            Self::Unnamed => f.write_str("an unnamed field"),
        }
    }
}

/// §12.7.4.2's names of the fields one walk meets, each built once from its parent's.
///
/// The clause defines a field's name by its parent's, so a field's is its parent's link and its
/// own partial name ([`QualifiedName::child`]); a partial name held in a string object many fields
/// share is decoded once, by that object.
#[derive(Default)]
struct Names {
    /// Each field met, by its object: its name, or `None` where neither it nor an ancestor
    /// states a `/T`.
    of_field: HashMap<ObjectId, Option<QualifiedName>>,
    /// Each partial name held in a string object of its own, by that object.
    partials: HashMap<ObjectId, Arc<str>>,
}

impl Names {
    /// `field`'s fully qualified name, its object being `id` where it has one: each ancestor's
    /// `/T`, joined with a full stop. `None` where neither it nor an ancestor states one, and where
    /// the chain is longer than [`MAX_PARENT_LINKS`], whose name would lack its beginning.
    fn of(
        &mut self,
        document: &Document,
        field: &Dictionary,
        id: Option<ObjectId>,
    ) -> Option<QualifiedName> {
        // The chain from `field` up to the first ancestor already named, or to its top.
        let mut chain: Vec<(Option<ObjectId>, Dictionary)> = Vec::new();
        let mut above: Option<QualifiedName> = None;
        let mut current = (id, field.clone());
        for links in 0.. {
            if links >= MAX_PARENT_LINKS {
                return None;
            }
            if let Some(named) = current.0.and_then(|id| self.of_field.get(&id)) {
                above.clone_from(named);
                break;
            }
            let parent = current
                .1
                .get("Parent")
                .and_then(|parent| place(document, parent));
            let parent_dict = document.get_key(&current.1, "Parent").as_dict().cloned();
            chain.push(current);
            let Some(parent_dict) = parent_dict else {
                break;
            };
            current = (parent, parent_dict);
        }
        let mut name = above;
        for (id, dict) in chain.into_iter().rev() {
            if let Some(partial) = self.partial(document, &dict) {
                name = Some(match name {
                    Some(parent) => parent.child(partial),
                    None => QualifiedName::root(partial),
                });
            }
            if let Some(id) = id {
                self.of_field.insert(id, name.clone());
            }
        }
        name
    }

    /// `dict`'s partial name, Table 226's `/T` as text, decoded once per string object.
    fn partial(&mut self, document: &Document, dict: &Dictionary) -> Option<Arc<str>> {
        let held = dict.get("T").and_then(|name| place(document, name));
        if let Some(cached) = held.and_then(|id| self.partials.get(&id)) {
            return Some(Arc::clone(cached));
        }
        let Object::String(bytes) = document.get_key(dict, "T") else {
            return None;
        };
        let partial: Arc<str> = Arc::from(text_string(&bytes));
        if let Some(id) = held {
            self.partials.insert(id, Arc::clone(&partial));
        }
        Some(partial)
    }
}

/// Every signature the source carries, where each is, and what the rewrite has to reach.
#[derive(Debug, Default)]
pub(super) struct Signatures {
    /// Each signature, worded for the report, in the order the walk met them.
    pub(super) each: Vec<SourceSignature>,
    /// The field and widget objects whose `/V` goes.
    pub(super) values_at: BTreeSet<ObjectId>,
    /// The permissions dictionary, where it states `DocMDP` or `UR3`.
    pub(super) permissions: Option<Site>,
    /// The interactive form dictionary, where the catalog states one.
    pub(super) form: Option<Site>,
    /// Why the rewrite cannot reach every signature, where it cannot.
    ///
    /// Kept beside the list rather than replacing it, so that a refused document's report still
    /// names the signatures it carries.
    pub(super) obstacle: Option<Because>,
}

/// Every signature in `document`, each verified over the document's own bytes.
pub(super) fn find(document: &Document) -> Signatures {
    let mut found = Signatures::default();
    let Ok(catalog) = document.catalog() else {
        return found;
    };
    let mut walk = Walk {
        document,
        length: u64::try_from(document.bytes().len()).unwrap_or(u64::MAX),
        permissions: signature::permissions(document),
        seen_values: BTreeSet::new(),
        seen_fields: BTreeSet::new(),
        names: Names::default(),
    };
    walk.form(&catalog, &mut found);
    walk.annotations(&mut found);
    walk.permissions(&catalog, &mut found);
    found
}

/// Every signature of `source`, reported against `source`'s bytes, and where the rewrite finds
/// each in `rebuilt`, the document written from `source`'s objects.
///
/// A rebuilt file's bytes are not the ones a signature covered, so what each signature asserted
/// is read from the source (§12.8.1's integrity and authenticity questions are about the file
/// that was signed), while the objects whose `/V` goes are those of the file being written.
pub(super) fn find_over(rebuilt: &Document, source: &Document) -> Signatures {
    let mut found = find(rebuilt);
    let said = find(source);
    found.each = said.each;
    if found.obstacle.is_none() {
        found.obstacle = said.obstacle;
    }
    found
}

/// Why a document with more signatures than [`MAX_SIGNATURES`] is refused.
const TOO_MANY_SIGNATURES: &str = "this document carries more signatures than this converter \
     reports and removes in one conversion; each is verified over the whole source before it \
     goes, and a document with hundreds of them is refused with the count rather than \
     half-reported";

/// Whether one more signature may be reported, recording the refusal where it may not.
///
/// Asked *before* the signature is verified, because the bound exists to cap the hashing: a
/// thousand signatures would be a thousand reads of the whole source.
fn room_for_another(found: &mut Signatures) -> bool {
    if found.each.len() < MAX_SIGNATURES {
        return true;
    }
    found
        .obstacle
        .get_or_insert(Because::NotBuiltYet(TOO_MANY_SIGNATURES));
    false
}

/// The three routes, and what they share: the file's length, its permissions, and which
/// objects have been met already.
struct Walk<'a> {
    /// The source.
    document: &'a Document,
    /// The source's length in bytes, which `/ByteRange` is measured against.
    length: u64,
    /// §12.8.6's `/Perms`, read once for the `DocMDP` level and the entries' own signatures.
    permissions: signature::Permissions,
    /// The signature dictionaries reported already, so one reached twice is named once.
    seen_values: BTreeSet<ObjectId>,
    /// The fields and widgets visited already, and the arrays of fields read, so a cycle ends and
    /// a merged dictionary that is both a field and an annotation is unsigned once.
    seen_fields: BTreeSet<ObjectId>,
    /// The names of the fields met, each built once from its parent's.
    names: Names,
}

impl Walk<'_> {
    /// §12.8.1's route: the form's field tree.
    fn form(&mut self, catalog: &Dictionary, found: &mut Signatures) {
        let Some(form) = catalog.get("AcroForm") else {
            return;
        };
        found.form = Some(Site::of(form));
        let resolved = self.document.resolve(form);
        let Some(form) = resolved.as_dict() else {
            return;
        };
        // Depth first in the tree's order, each object once ([`Self::visit`]) and each array once
        // ([`array_once`]): §12.7.4.1 sets no depth, so nothing else ends the walk.
        let mut waiting: Vec<Object> = Vec::new();
        if let Some(fields) = array_once(self.document, form.get("Fields"), &mut self.seen_fields) {
            waiting.extend(fields.iter().rev().cloned());
        }
        while let Some(entry) = waiting.pop() {
            let resolved = self.document.resolve(&entry);
            let Some(dict) = resolved.as_dict() else {
                continue;
            };
            if !self.visit(&entry, dict, Reached::Field, FIELD_IS_DIRECT, found) {
                continue;
            }
            if let Some(kids) = array_once(self.document, dict.get("Kids"), &mut self.seen_fields) {
                waiting.extend(kids.iter().rev().cloned());
            }
        }
    }

    /// The second route: every page's `/Annots`, for a signed widget in no field tree.
    fn annotations(&mut self, found: &mut Signatures) {
        let tree = Pages::new(self.document);
        for page in tree.every().into_iter().flatten() {
            let Some(annotations) = pdf_model::page_annots(self.document, &page.dict)
                .as_array()
                .map(<[Object]>::to_vec)
            else {
                continue;
            };
            for annotation in &annotations {
                let resolved = self.document.resolve(annotation);
                if let Some(dict) = resolved.as_dict() {
                    self.visit(annotation, dict, Reached::Widget, WIDGET_IS_DIRECT, found);
                }
            }
        }
    }

    /// One field or widget: whether it is new, and the signature it holds if any.
    ///
    /// `false` where the object was visited already, which stops a merged dictionary from being
    /// reported twice. A field written directly in an array is new at every meeting, and it is
    /// [`array_once`] that ends a cycle through one.
    fn visit(
        &mut self,
        entry: &Object,
        dict: &Dictionary,
        reached: Reached,
        if_direct: &'static str,
        found: &mut Signatures,
    ) -> bool {
        let id = place(self.document, entry);
        if let Some(id) = id
            && !self.seen_fields.insert(id)
        {
            return false;
        }
        match inherited_name(self.document, dict, "FT") {
            Ok(Some(kind)) if kind == "Sig" => {}
            Ok(_) => return true,
            Err(because) => {
                found.obstacle.get_or_insert(because);
                return true;
            }
        }
        let Some(value) = signed_value(self.document, dict) else {
            return true;
        };
        let Some(id) = id else {
            found
                .obstacle
                .get_or_insert(Because::NotBuiltYet(if_direct));
            return true;
        };
        found.values_at.insert(id);
        let reported_already = dict
            .get("V")
            .and_then(|value| place(self.document, value))
            .is_some_and(|value_id| !self.seen_values.insert(value_id));
        if !reported_already && room_for_another(found) {
            found.each.push(describe(
                self.document,
                &value,
                reached,
                self.names
                    .of(self.document, dict, Some(id))
                    .map_or(SignatureAt::Object(id), SignatureAt::Field),
                &self.permissions,
                self.length,
            ));
        }
        true
    }

    /// The third route: the catalog's `/Perms`, whose two defined entries are signatures.
    fn permissions(&mut self, catalog: &Dictionary, found: &mut Signatures) {
        let Some(perms) = catalog.get("Perms") else {
            return;
        };
        let resolved = self.document.resolve(perms);
        let Some(dict) = resolved.as_dict() else {
            return;
        };
        let entries = [
            (
                "DocMDP",
                Reached::DocMdp,
                "the permissions dictionary's DocMDP entry",
            ),
            (
                "UR3",
                Reached::UsageRights,
                "the permissions dictionary's UR3 entry",
            ),
        ];
        for (key, reached, at) in entries {
            let Some(entry) = dict.get(key) else {
                continue;
            };
            found.permissions = Some(Site::of(perms));
            if let Some(id) = place(self.document, entry)
                && !self.seen_values.insert(id)
            {
                // The same object a field already holds: reported once, at the field.
                continue;
            }
            if !room_for_another(found) {
                continue;
            }
            let value = self.document.resolve(entry);
            let read = value
                .as_dict()
                .and_then(|value| signature::read(self.document, value));
            found.each.push(match read {
                Some(value) => describe(
                    self.document,
                    &value,
                    reached,
                    SignatureAt::Entry(at),
                    &self.permissions,
                    self.length,
                ),
                None => unsigned_entry(reached, SignatureAt::Entry(at)),
            });
        }
    }
}

/// The signature a field's own `/V` holds, where it holds one.
///
/// [`signature::read`] declines a dictionary stating neither `/ByteRange` nor `/Contents`, which
/// is a field prepared for signing and not signed: nothing to report and nothing to remove.
fn signed_value(document: &Document, field: &Dictionary) -> Option<Signature> {
    let value = document.get_key(field, "V");
    signature::read(document, value.as_dict()?)
}

/// A name entry, on this dictionary or inherited up its `/Parent` chain (§12.7.4.1), or the refusal
/// where the chain is longer than [`MAX_PARENT_LINKS`].
fn inherited_name(
    document: &Document,
    dict: &Dictionary,
    key: &str,
) -> Result<Option<String>, Because> {
    let mut current = dict.clone();
    let mut climbed: BTreeSet<ObjectId> = BTreeSet::new();
    for _ in 0..MAX_PARENT_LINKS {
        if let Some(name) = document.get_key(&current, key).as_name() {
            return Ok(Some(String::from_utf8_lossy(name.as_bytes()).into_owned()));
        }
        // A chain back to a field already climbed states the entry nowhere.
        if let Some(id) = current
            .get("Parent")
            .and_then(|parent| place(document, parent))
            && !climbed.insert(id)
        {
            return Ok(None);
        }
        let parent = document.get_key(&current, "Parent");
        let Some(parent) = parent.as_dict() else {
            return Ok(None);
        };
        current = parent.clone();
    }
    Err(Because::NotBuiltYet(PARENT_CHAIN_TOO_LONG))
}

/// One signature's report line, computed over the source's bytes.
fn describe(
    document: &Document,
    value: &Signature,
    reached: Reached,
    at: SignatureAt,
    permissions: &signature::Permissions,
    length: u64,
) -> SourceSignature {
    let file = document.bytes();
    let integrity = value.integrity(file);
    let authenticity = value.authenticity(file);
    let enforced = permissions
        .doc_mdp_signature
        .as_ref()
        .is_some_and(|enforced| enforced == value);
    let permitted = match (value.certification, enforced, permissions.doc_mdp) {
        (true, true, Some(level)) => Some(permitted_changes(level)),
        (true, true, None) => Some(
            "changes at a level the transform parameters do not state, \
                                   which Table 257 defaults to form filling and signing"
                .to_owned(),
        ),
        _ => None,
    };
    let name = value.signer_name();
    let stated_name = match &name {
        Some(SignerName::Certificate(certified)) => value
            .stated_name()
            .filter(|stated| stated.trim() != certified.trim()),
        Some(SignerName::Dictionary(_)) | None => None,
    };
    let is_a_time_stamp = value.is_a_time_stamp();
    // Table 255 has a processor pass over a time stamp's `/M` as over its `/Name`.
    let signed_at = (!is_a_time_stamp)
        .then(|| {
            value
                .signing_time()
                .map(pdf_signature::policy_rules::duration::utc)
                .or_else(|| value.signed_at.clone())
        })
        .flatten();
    SourceSignature {
        reached,
        at,
        name,
        stated_name,
        signed_at,
        reason: value.reason.clone(),
        timestamp: is_a_time_stamp,
        stated: StatedByTheValue::of(value),
        permitted,
        coverage: coverage_sentence(value, length),
        integrity: integrity_sentence(integrity),
        authenticity: authenticity_sentence(&authenticity, integrity),
    }
}

/// A permissions entry naming no signature: Table 263 makes both entries signature dictionaries,
/// and one stating neither `/ByteRange` nor `/Contents` is not one.
///
/// Reported all the same, because the entry goes with the rest — it enforced, or granted, on
/// the authority of a signature that was never there.
fn unsigned_entry(reached: Reached, at: SignatureAt) -> SourceSignature {
    SourceSignature {
        reached,
        at,
        name: None,
        stated_name: None,
        signed_at: None,
        reason: None,
        timestamp: false,
        stated: StatedByTheValue::default(),
        permitted: None,
        coverage: "the entry names a dictionary stating neither ByteRange nor Contents, which \
                   is not a signature"
            .to_owned(),
        integrity: "there is nothing to hash".to_owned(),
        authenticity: "there is no value to verify".to_owned(),
    }
}

/// Table 257's `/P` in words: what the certification signature permitted after itself.
fn permitted_changes(level: Modification) -> String {
    match level {
        Modification::None => "no change at all".to_owned(),
        Modification::FormFilling => "form filling and signing".to_owned(),
        Modification::FormFillingAndAnnotation => {
            "form filling, signing, and annotation creation, deletion and modification".to_owned()
        }
        Modification::Unknown(level) => {
            format!("changes at a P of {level}, which Table 257 does not define")
        }
    }
}

/// What the `/ByteRange` covered of the source, in one sentence.
fn coverage_sentence(value: &Signature, length: u64) -> String {
    match value.coverage(length) {
        Coverage::WholeFile => "its ByteRange covers the whole of the source file".to_owned(),
        Coverage::Unsigned { tail } => format!(
            "its ByteRange stops {tail} bytes before the end of the source file, which is the \
             shape of a revision appended after signing (§7.5.6)"
        ),
        Coverage::Malformed => {
            let end = value
                .byte_range
                .iter()
                .map(|(start, size)| start.saturating_add(*size))
                .max()
                .unwrap_or(0);
            if end > length {
                format!(
                    "its ByteRange runs {} bytes past the end of the source file, so no digest \
                     over that file was computed with it",
                    end.saturating_sub(length)
                )
            } else {
                "its ByteRange is not a range of the source file's bytes that starts at the \
                 header"
                    .to_owned()
            }
        }
    }
}

/// §12.8.1's first question in words, over the source.
fn integrity_sentence(integrity: Integrity) -> String {
    match integrity {
        Integrity::Unchanged { digest } => format!(
            "the bytes it covers still hash to the {} digest it records",
            digest.name()
        ),
        Integrity::Changed { digest } => format!(
            "the bytes it covers no longer hash to the {} digest it records, so the source was \
             modified after it was signed",
            digest.name()
        ),
        Integrity::UnderTheSignersKey => {
            "it records no digest in the open, so whether the source changed is answered only \
             by the signature itself"
                .to_owned()
        }
        Integrity::NoDigestOfTheDocument => {
            "it records no digest of the source and its signature is not over the source's bytes, \
             so nothing it signed says what the source was"
                .to_owned()
        }
        Integrity::UnknownDigest => {
            "it records a digest made with an algorithm this program does not compute".to_owned()
        }
        Integrity::RangeNotInThisFile => {
            "its ByteRange names bytes outside the source, so nothing was hashed".to_owned()
        }
        Integrity::RangeNotReadable => {
            "the source's bytes could not be read for the digest".to_owned()
        }
        Integrity::NoSignatureValue => "it states no Contents, which Table 255 requires".to_owned(),
        Integrity::Unreadable(error) => format!("its value could not be read: {error}"),
    }
}

/// §12.8.1's second question in words, over the source, worded against the first's answer.
///
/// The pairing `viewer_core::notes` makes and for the same reason: a signature that verifies
/// over attributes recording a digest the file no longer produces is a real signature whose
/// document was re-saved underneath it, and saying "verifies" alone would misstate it.
fn authenticity_sentence(authenticity: &Authenticity, integrity: Integrity) -> String {
    let certificate = "a certificate the source itself carries";
    match authenticity {
        Authenticity::Verified {
            key_bits,
            family,
            over: Signed::TheDocumentsBytes,
            ..
        } => format!(
            "it verifies under the {key_bits}-bit {} key in {certificate}, directly over the \
             bytes its ByteRange names",
            family.name()
        ),
        Authenticity::Verified {
            key_bits, family, ..
        } if matches!(integrity, Integrity::Changed { .. }) => format!(
            "it does verify under the {key_bits}-bit {} key in {certificate}, but what it signs \
             is the digest the source no longer produces",
            family.name()
        ),
        Authenticity::Verified {
            key_bits, family, ..
        } => format!(
            "it verifies under the {key_bits}-bit {} key in {certificate}",
            family.name()
        ),
        Authenticity::NotUnderThatKey {
            key_bits, family, ..
        } => format!(
            "it does not verify under the {key_bits}-bit {} key in {certificate}",
            family.name()
        ),
        Authenticity::NoSignerCertificate { certificates } => format!(
            "no certificate among the {certificates} the source carries is the signer's, so it \
             was not checked against a key"
        ),
        Authenticity::CertificateUnreadable(error) => {
            format!("the signer's certificate would not parse ({error}), so it was not checked")
        }
        Authenticity::KeyNotVerifiable { algorithm } => {
            format!("its key's algorithm ({algorithm}) is one this program does not verify under")
        }
        Authenticity::CurveNotVerifiable { curve } => {
            format!("its key is on a curve ({curve}) this program does not compute on")
        }
        Authenticity::AlgorithmNotVerifiable { algorithm } => {
            format!("its signature algorithm ({algorithm}) is one this program does not verify")
        }
        Authenticity::PssParametersNotVerifiable { statement } => {
            format!(
                "its RSASSA-PSS parameters are not ones this program verifies under: {statement}"
            )
        }
        Authenticity::KeyDoesNotMatchAlgorithm { algorithm, key } => format!(
            "its signature algorithm ({algorithm}) and its key's ({key}) are of two families, so \
             it was not checked"
        ),
        Authenticity::Refused(error) => {
            format!("it was not checked against the signer's key: {error}")
        }
        Authenticity::RefusedDsa(error) => {
            format!("it was not checked against the signer's key: {error}")
        }
        Authenticity::RefusedEcdsa(error) => {
            format!("it was not checked against the signer's key: {error}")
        }
        Authenticity::RefusedEdDsa(error) => {
            format!("it was not checked against the signer's key: {error}")
        }
        Authenticity::UnknownDigest { algorithm } => format!(
            "its digest algorithm ({algorithm}) is one this program does not compute, so it was \
             not checked against a key"
        ),
        Authenticity::SigningCertificateMismatch { version, .. } => format!(
            "its {} attribute names a different certificate from the one the source carries, \
             which §12.8.3.4.5 (a) says makes it invalid",
            version.attribute_name()
        ),
        Authenticity::SigningCertificateUnverifiable { version, statement } => format!(
            "its {} attribute could not be acted on ({statement}), so §12.8.3.4.5 (a)'s \
             comparison was not made and it was not checked against a key",
            version.attribute_name()
        ),
        Authenticity::NoSignatureValue => "there is no value to verify".to_owned(),
        Authenticity::RangeNotInThisFile => {
            "its ByteRange names bytes outside the source, so there was nothing to verify over"
                .to_owned()
        }
        Authenticity::RangeNotReadable => {
            "the source's bytes could not be read for the verification".to_owned()
        }
        Authenticity::SignedAttributesNotDer { rule } => format!(
            "its signed attributes are not DER encoded — {rule} — which RFC 5652 section 5.3 \
             requires of them, so what the signer digested is not in the source and it was not \
             checked against a key"
        ),
        Authenticity::Unreadable(error) => {
            format!("its value could not be read as a CMS object: {error}")
        }
    }
}

/// Every signature `document` still carries, each named — the proof a converted file is held to.
///
/// The same three routes as [`find`], without the verification: what is asked here is whether
/// anything is left, and a name is enough to refuse the file with.
pub(super) fn remaining(document: &Document) -> Vec<SignatureAt> {
    find_without_verifying(document)
}

/// The array `entry` holds or names, unless it names one `seen` holds already.
///
/// A field written directly has no identity to remember, and it is met again only through an
/// object above it: a field, which the walks remember when they enter it, or an array (§7.3.10
/// lets any object be labelled as an indirect one), which is remembered here (ADR 9598).
fn array_once(
    document: &Document,
    entry: Option<&Object>,
    seen: &mut BTreeSet<ObjectId>,
) -> Option<Arc<[Object]>> {
    let entry = entry?;
    let Object::Array(items) = document.resolve(entry) else {
        return None;
    };
    if let Some(id) = place(document, entry)
        && !seen.insert(id)
    {
        return None;
    }
    Some(items)
}

/// [`find`]'s walk, reporting names only.
fn find_without_verifying(document: &Document) -> Vec<SignatureAt> {
    let mut out = Vec::new();
    let Ok(catalog) = document.catalog() else {
        return out;
    };
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    let mut names = Names::default();
    let mut visit = |dict: &Dictionary, id: Option<ObjectId>, out: &mut Vec<SignatureAt>| {
        if let Some(id) = id
            && !seen.insert(id)
        {
            return;
        }
        // A chain too long to climb is the source's too, which refuses the conversion.
        if matches!(inherited_name(document, dict, "FT"), Ok(Some(kind)) if kind == "Sig")
            && signed_value(document, dict).is_some()
        {
            out.push(names.of(document, dict, id).map_or_else(
                || id.map_or(SignatureAt::Unnamed, SignatureAt::Object),
                SignatureAt::Field,
            ));
        }
    };
    let form = document.get_key(&catalog, "AcroForm");
    if let Some(form) = form.as_dict() {
        // Each object and each array once, as in [`Walk::form`].
        let mut entered: BTreeSet<ObjectId> = BTreeSet::new();
        let mut queue: Vec<Object> = Vec::new();
        if let Some(fields) = array_once(document, form.get("Fields"), &mut entered) {
            queue.extend(fields.iter().cloned());
        }
        while let Some(entry) = queue.pop() {
            let resolved = document.resolve(&entry);
            let Some(dict) = resolved.as_dict() else {
                continue;
            };
            if let Some(id) = place(document, &entry)
                && !entered.insert(id)
            {
                continue;
            }
            visit(dict, place(document, &entry), &mut out);
            if let Some(kids) = array_once(document, dict.get("Kids"), &mut entered) {
                queue.extend(kids.iter().cloned());
            }
        }
    }
    let tree = Pages::new(document);
    for page in tree.every().into_iter().flatten() {
        let Some(annotations) = pdf_model::page_annots(document, &page.dict)
            .as_array()
            .map(<[Object]>::to_vec)
        else {
            continue;
        };
        for annotation in &annotations {
            let resolved = document.resolve(annotation);
            if let Some(dict) = resolved.as_dict() {
                visit(dict, place(document, annotation), &mut out);
            }
        }
    }
    let perms = document.get_key(&catalog, "Perms");
    if let Some(perms) = perms.as_dict() {
        for (key, at) in [
            ("DocMDP", "the permissions dictionary's DocMDP entry"),
            ("UR3", "the permissions dictionary's UR3 entry"),
        ] {
            if perms.get(key).is_some() {
                out.push(SignatureAt::Entry(at));
            }
        }
    }
    out
}

/// The keys a permissions dictionary states that ISO 19005 does not allow, and where they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ForeignHandlers {
    /// The permissions dictionary.
    pub(super) at: Site,
    /// Every key other than `UR3` and `DocMDP`, as the file spells it.
    pub(super) keys: Vec<String>,
}

/// ISO 19005-2 section 6.1.12 and ISO 19005-4 section 6.1.11: the permissions dictionary's
/// keys outside Table 263, which go.
///
/// # Errors
///
/// [`Because::NotBuiltYet`] where the catalog states no permissions dictionary this rewrite can
/// edit, which a document failing the requirement cannot be.
pub(super) fn foreign_handlers(document: &Document) -> Result<ForeignHandlers, Because> {
    let catalog = document
        .catalog()
        .map_err(|_| Because::NotBuiltYet(NO_PERMISSIONS))?;
    let entry = catalog
        .get("Perms")
        .ok_or(Because::NotBuiltYet(NO_PERMISSIONS))?;
    let resolved = document.resolve(entry);
    let dict = resolved
        .as_dict()
        .ok_or(Because::NotBuiltYet(NO_PERMISSIONS))?;
    let keys: Vec<String> = dict
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(key.as_bytes()).into_owned())
        .filter(|key| key != "UR3" && key != "DocMDP")
        .collect();
    Ok(ForeignHandlers {
        at: Site::of(entry),
        keys,
    })
}

/// Why a permissions rewrite finds nothing to edit.
const NO_PERMISSIONS: &str = "the catalog states no permissions dictionary this rewrite can \
     reach, which a document failing the requirement cannot be; the finding and the file disagree";

#[cfg(test)]
mod tests {
    use super::*;

    /// A document whose form holds one signed field, one prepared field, and a `/Perms`
    /// naming the same signature as `DocMDP`.
    fn signed_form() -> Vec<u8> {
        let objects: Vec<&[u8]> = vec![
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R /Perms << /DocMDP 7 0 R >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R 8 0 R] >>",
            b"<< /Length 0 >>\nstream\n\nendstream",
            b"<< /Fields [6 0 R 8 0 R] /SigFlags 3 >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signed) /Rect [0 0 0 0] /V 7 0 R >>",
            b"<< /Type /Sig /ByteRange [0 10 20 100000] /Contents <00> /Name (A Signer) \
              /M (D:20260912) /Reference [<< /TransformMethod /DocMDP \
              /TransformParams << /P 2 >> >>] >>",
            b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Prepared) /Rect [0 0 0 0] >>",
        ];
        build(&objects)
    }

    fn build(objects: &[&[u8]]) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", index.saturating_add(1)).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let start = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len().saturating_add(1)).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n",
                objects.len().saturating_add(1)
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn a_signed_field_is_found_once_though_the_permissions_dictionary_names_it_too() {
        let document = Document::open(signed_form()).expect("the fixture opens");
        let found = find(&document);
        assert_eq!(found.each.len(), 1, "one signature, reached by two routes");
        let signature = &found.each[0];
        assert_eq!(signature.reached, Reached::Field);
        assert_eq!(signature.at.to_string(), "Signed");
        assert_eq!(
            signature.name,
            Some(SignerName::Dictionary("A Signer".to_owned()))
        );
        assert_eq!(signature.signed_at.as_deref(), Some("D:20260912"));
        assert_eq!(
            signature.permitted.as_deref(),
            Some("form filling and signing"),
            "the DocMDP entry enforced Table 257's P 2"
        );
        assert!(
            signature
                .coverage
                .contains("past the end of the source file"),
            "a range the source got wrong is stated: {}",
            signature.coverage
        );
        assert_eq!(
            found.values_at.len(),
            1,
            "the prepared field has nothing to remove"
        );
        assert_eq!(found.permissions, Some(Site::InCatalog));
        assert_eq!(found.form, Some(Site::Object(ObjectId::new(5, 0))));
        assert_eq!(found.obstacle, None);
    }

    /// Review 2496's B01 for this walk (ADR 4959): record 2569's chain — 4096 signed fields, each
    /// the child of the last and each a widget its page lists, each naming itself by one shared
    /// 64 KiB string. Written out as text per field, each name is its whole chain of those strings,
    /// half a tebibyte over the 4096; held as links, the string is decoded once and
    /// every name shares it. The walk's own peak is held under 64 MiB, read from this test's
    /// process (nextest runs each test in one of its own).
    #[test]
    fn a_chain_of_signed_fields_sharing_one_long_name_is_named_by_links() {
        use std::fmt::Write as _;
        const LEVELS: usize = 4096;
        const PARTIAL: usize = 64 << 10;
        const FIRST: usize = 6;
        let mut objects: Vec<Vec<u8>> = vec![
            format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{FIRST} 0 R] >> >>")
                .into_bytes(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        ];
        let annots = (0..LEVELS).fold(String::new(), |mut annots, level| {
            let _ = write!(annots, "{} 0 R ", FIRST + level);
            annots
        });
        objects.push(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Annots [{annots}] >>")
                .into_bytes(),
        );
        objects.push(format!("({})", "a".repeat(PARTIAL)).into_bytes());
        objects.push(
            b"<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 1 2 3] /Contents <00> >>".to_vec(),
        );
        for level in 0..LEVELS {
            let number = FIRST + level;
            let parent = if level == 0 {
                String::new()
            } else {
                format!("/Parent {} 0 R ", number - 1)
            };
            let kids = if level + 1 == LEVELS {
                String::new()
            } else {
                format!("/Kids [{} 0 R] ", number + 1)
            };
            objects.push(
                format!(
                    "<< /FT /Sig /T 4 0 R /V 5 0 R /Type /Annot /Subtype /Widget /Rect [0 0 1 1] \
                     /P 3 0 R {parent}{kids}>>"
                )
                .into_bytes(),
            );
        }
        let bodies: Vec<&[u8]> = objects.iter().map(Vec::as_slice).collect();
        let document = Document::open(build(&bodies)).expect("the fixture opens");
        let left = remaining(&document);
        assert_eq!(left.len(), LEVELS, "every widget is named");
        let shared = left.iter().all(|at| match at {
            SignatureAt::Field(name) => {
                name.partial().as_ptr() == {
                    let SignatureAt::Field(first) = &left[0] else {
                        return false;
                    };
                    first.partial().as_ptr()
                }
            }
            _ => false,
        });
        assert!(shared, "one decoded string under every name");
        let found = find(&document);
        assert!(!found.each.is_empty(), "the shared value is reported once");
        // The high-water mark is the whole process's, so it measures this walk only where the
        // test has a process of its own: nextest gives it one and says so in `NEXTEST`, while
        // `cargo test` runs the crate's tests as threads of one process and their peaks add.
        #[cfg(target_os = "linux")]
        if std::env::var_os("NEXTEST").is_some() {
            let status =
                std::fs::read_to_string("/proc/self/status").expect("this process's status");
            let peak_kib: usize = status
                .lines()
                .find_map(|line| line.strip_prefix("VmHWM:"))
                .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
                .expect("a high-water mark");
            assert!(peak_kib < 64 << 10, "the walk peaked at {peak_kib} KiB");
        }
    }

    /// **The report and the page name the signer the certificate names** (ISO 32000-2 Table 255 on `/Name`:
    /// "This value should be used only when it is not possible to extract the name from the signature";
    /// ADR 11111), and give what the file typed in its place beside it.
    #[test]
    fn a_signer_is_named_by_the_certificate_and_not_by_the_file() {
        let own = b"(Quorra PAdES Fixture Signer)";
        let typed = b"(The Director, Example Ltd..)";
        let mut bytes =
            include_bytes!("../../viewer-core/tests/fixtures/pades_audit/pades-valid.pdf").to_vec();
        let at = bytes
            .windows(own.len())
            .position(|window| window == own)
            .expect("the fixture's /Name");
        let untouched = find(&Document::open(bytes.clone()).expect("the fixture opens"));
        assert_eq!(untouched.each[0].stated_name, None);
        bytes[at..at.saturating_add(own.len())].copy_from_slice(typed);
        let found = find(&Document::open(bytes).expect("the fixture opens"));
        let certified = SignerName::Certificate("Quorra PAdES Fixture Signer".to_owned());
        assert_eq!(found.each[0].name, Some(certified));

        let mut page = String::new();
        super::super::statement::signature_entries(&mut page, 0, &found.each, None)
            .expect("it fits");
        assert!(
            page.contains("Name: Quorra PAdES Fixture Signer (named by the certificate)"),
            "{page}"
        );
        assert!(
            page.contains("Named otherwise by the file: The Director, Example Ltd.."),
            "{page}"
        );
        let line = super::super::report::describe_signature(&found.each[0]);
        assert!(
            line.contains("by Quorra PAdES Fixture Signer (named by the certificate), whom /Name calls \"The Director, Example Ltd..\""),
            "{line}"
        );
    }

    #[test]
    fn a_document_with_no_signature_finds_none() {
        let objects: Vec<&[u8]> = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>",
            b"<< /Type /Pages /Kids [] /Count 0 >>",
        ];
        let document = Document::open(build(&objects)).expect("the fixture opens");
        let found = find(&document);
        assert_eq!(found.each, [] as [SourceSignature; 0]);
        assert_eq!(remaining(&document), [] as [SignatureAt; 0]);
    }

    #[test]
    fn what_remains_names_every_route() {
        let document = Document::open(signed_form()).expect("the fixture opens");
        let left = remaining(&document);
        assert_eq!(
            left.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["Signed", "the permissions dictionary's DocMDP entry"]
        );
    }

    #[test]
    fn a_key_the_standard_does_not_define_is_named_and_the_defined_ones_are_not() {
        let objects: Vec<&[u8]> = vec![
            b"<< /Type /Catalog /Pages 2 0 R /Perms 3 0 R >>",
            b"<< /Type /Pages /Kids [] /Count 0 >>",
            b"<< /XX (value) /DocMDP << >> >>",
        ];
        let document = Document::open(build(&objects)).expect("the fixture opens");
        let handlers = foreign_handlers(&document).expect("a permissions dictionary is stated");
        assert_eq!(handlers.at, Site::Object(ObjectId::new(3, 0)));
        assert_eq!(handlers.keys, vec!["XX".to_owned()]);
    }
}
