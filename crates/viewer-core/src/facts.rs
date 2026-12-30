//! What is true of a document in front, in values a window can word for a person.
//!
//! [`crate::Command::Report`] answers in sentences that name clauses and object numbers, for whoever
//! wants them. A window's one line above the page (ADR 11213) is for a person who knows nothing of the
//! format, and needs the fact and not the sentence: whether the file is damaged, how its signatures
//! stand, whether there is something to fill in. [`crate::Viewer::facts`] gives it, and
//! [`crate::Viewer::may_have_something_to_say`] answers beforehand, from what opening the file read,
//! whether room is to be kept for a line.

use std::collections::BTreeSet;

use pdf_model::restriction::{Operation, withheld};
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::open::Open;

/// What a window may have to tell a person about a document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about one file, each said in a line of its own and none a state"
)]
pub struct Facts {
    /// What is wrong with the file, as far as it was read.
    pub damage: Damage,
    /// Whether its pages were found by looking for them, so that their order is this program's
    /// (ISO 32000-2 §7.7.3).
    pub pages_in_a_guessed_order: bool,
    /// Whether it states a newer version, or a requirement, that this program does not meet (Annex I,
    /// §12.11).
    pub asks_for_more: bool,
    /// Whether its form builds its pages from an XFA template (Annex K).
    pub builds_its_own_pages: bool,
    /// What its author withholds from whoever opens it without the owner's password (Table 22), of
    /// printing, copying out and changing.
    pub withheld: Vec<Operation>,
    /// Whether it has a field a person can fill in.
    pub to_fill_in: bool,
    /// How many files are carried inside it.
    pub files_inside: usize,
    /// Its signatures, or `None` while they are being checked.
    pub signatures: Option<Vec<SignedBy>>,
}

/// How far a file is damaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Damage {
    /// Nothing was met that says so.
    #[default]
    None,
    /// Its table of contents was unusable and was made again, and what it leads to was read.
    Mended,
    /// Part of it could not be read, so something is missing from what is shown.
    PartsLost,
}

/// One signature: whose it is, and what may be made of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedBy {
    /// The name, where there is one.
    pub name: Option<SignedName>,
    /// When, by the signer's own clock: what the signature states, or else what the file does. Nobody
    /// vouches for either (ISO 32000-2 Table 255's `/M`).
    pub at: Option<pdf_syntax::Date>,
    /// How it stands.
    pub stands: Stands,
}

/// A signer's name and where it is from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignedName {
    /// The signer's certificate states it.
    Certificate(String),
    /// Only the file does, in Table 255's `/Name`, which is whatever was typed there.
    File(String),
}

/// What may be made of a signature (ISO 32000-2 §12.8.1), from the best to the worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stands {
    /// The signer is confirmed, and what is shown is what was signed.
    Confirmed,
    /// What was signed is unchanged and is what is shown; who signed is not confirmed.
    SignerNotConfirmed,
    /// Something was appended after it was signed, and the document may not be the one signed.
    ChangedSince,
    /// Whether what was signed is unchanged could not be decided.
    Undecided,
    /// What was signed was altered, or the signature is not the signer's, or it leaves part of the
    /// file out.
    Broken,
}

/// The most fields looked at for one that can be filled in. The first is one in nearly every form.
const FIELDS_LOOKED_AT: usize = 256;

/// The facts of `open`, its signatures among them once their report is made.
pub(crate) fn facts(open: &Open) -> Facts {
    let document: &Document = &open.opened;
    Facts {
        damage: damage(document),
        pages_in_a_guessed_order: pdf_model::Pages::new(document)
            .found_by_scanning()
            .is_some(),
        asks_for_more: asks_for_a_newer_version(document)
            || !pdf_model::requirements::unmet(document).is_empty(),
        builds_its_own_pages: pdf_model::xfa::stated(document)
            .is_some_and(|stated| stated.needs_rendering),
        withheld: withheld_from_a_reader(document),
        to_fill_in: has_a_field_to_fill_in(document),
        files_inside: pdf_model::attachment::attachments(document).len(),
        signatures: open.about.get().map(|about| about.signed.clone()),
    }
}

/// Whether [`facts`] will hold anything, from what opening the file read and its catalog: no page is
/// walked and no signature checked. Found once for a document, since a launch asks twice before page
/// one (ADR 11305).
pub(crate) fn foreseen(open: &Open) -> bool {
    *open.foreseen.get_or_init(|| foresee(&open.opened))
}

/// [`foreseen`], read from the file.
fn foresee(document: &Document) -> bool {
    let form = form(document);
    damage(document) != Damage::None
        || asks_for_a_newer_version(document)
        || !withheld_from_a_reader(document).is_empty()
        || form.as_ref().is_some_and(|form| has_fields(document, form))
}

/// Whether Table 224's `/Fields` names any, asked without copying the array.
fn has_fields(document: &Document, form: &Dictionary) -> bool {
    document
        .get_key(form, "Fields")
        .as_array()
        .is_some_and(|fields| !fields.is_empty())
}

/// What the file lost, as far as it was read.
fn damage(document: &Document) -> Damage {
    let recovered = document.compressed_objects_recovered();
    let lost = document.cross_reference_entries_lost() > 0
        || document.scan_refused().is_some()
        || document.objects_lost_to_damage().count() > 0
        || (document.was_recovered() && !recovered.is_empty() && !recovered.is_whole());
    if lost {
        Damage::PartsLost
    } else if document.was_recovered() {
        Damage::Mended
    } else {
        Damage::None
    }
}

/// Whether the file states a version past the one this program implements (Annex I), in its header or
/// in the catalog it has now.
///
/// `Document::version` also reads the catalog of every earlier revision. That is asked neither here nor
/// before page one: on the committed copy of ISO 32000-2 it executes 230 million instructions, a
/// hundred and twenty times what a small file's whole open does (ADR 11214). A version only an earlier
/// revision states is told by the document's report.
fn asks_for_a_newer_version(document: &Document) -> bool {
    let in_the_catalog = document.catalog().ok().and_then(|catalog| {
        let stated = document.get_key(&catalog, "Version");
        stated
            .as_name()
            .and_then(|name| pdf_syntax::Version::parse(name.as_bytes()))
    });
    document
        .header_version()
        .max(in_the_catalog)
        .is_some_and(|version| version > pdf_syntax::Version::SUPPORTED)
}

/// What Table 22's flags withhold of the three things a person comes to a document to do.
fn withheld_from_a_reader(document: &Document) -> Vec<Operation> {
    let Some(permissions) = document.permissions() else {
        return Vec::new();
    };
    [Operation::Print, Operation::Extract, Operation::Modify]
        .into_iter()
        .filter(|operation| withheld(permissions, *operation).is_some())
        .collect()
}

/// The catalog's `/AcroForm` (§12.7.3).
fn form(document: &Document) -> Option<Dictionary> {
    // A file whose catalog cannot be read has no form to speak of, and says so by not opening.
    let catalog = document.catalog().ok()?;
    document.get_key(&catalog, "AcroForm").as_dict().cloned()
}

/// Table 224's `/Fields`.
fn fields_of(document: &Document, form: &Dictionary) -> Vec<Object> {
    document
        .get_key(form, "Fields")
        .as_array()
        .map_or_else(Vec::new, <[Object]>::to_vec)
}

/// Whether some field takes an entry from a person: text, a choice or a button that is not a push
/// button, and not read-only. `/FT` and `/Ff` are inherited (§12.7.4.1, Table 226).
fn has_a_field_to_fill_in(document: &Document) -> bool {
    let Some(form) = form(document) else {
        return false;
    };
    let mut waiting: Vec<(Object, Option<String>, i64)> = fields_of(document, &form)
        .into_iter()
        .rev()
        .map(|field| (field, None, 0))
        .collect();
    let mut seen: BTreeSet<ObjectId> = BTreeSet::new();
    for _ in 0..FIELDS_LOOKED_AT {
        let Some((field, kind, flags)) = waiting.pop() else {
            return false;
        };
        if let Object::Reference(id) = field
            && !seen.insert(id)
        {
            continue;
        }
        let field = document.resolve(&field);
        let Some(field) = field.as_dict() else {
            continue;
        };
        let kind = document
            .get_key(field, "FT")
            .as_name()
            .and_then(|name| name.as_str().map(str::to_owned))
            .or(kind);
        let flags = document.get_key(field, "Ff").as_integer().unwrap_or(flags);
        let kids = document.get_key(field, "Kids");
        if let Some(kids) = kids.as_array().filter(|kids| !kids.is_empty()) {
            waiting.extend(
                kids.iter()
                    .rev()
                    .map(|kid| (kid.clone(), kind.clone(), flags)),
            );
        } else if takes_an_entry(kind.as_deref(), flags) {
            return true;
        }
    }
    false
}

/// Whether a field of this type and these flags takes an entry: Table 227's bit 1 is `ReadOnly`, and
/// Table 229's bit 17 makes a button a push button, which holds nothing.
fn takes_an_entry(kind: Option<&str>, flags: i64) -> bool {
    let read_only = flags & 1 != 0;
    let push_button = flags & (1 << 16) != 0;
    !read_only
        && match kind {
            Some("Tx" | "Ch") => true,
            Some("Btn") => !push_button,
            _ => false,
        }
}
