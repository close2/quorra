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
use crate::signed::{SignedBy, SignedName};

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
    /// Its signatures in the order they were made, or `None` while they are being checked.
    pub signatures: Option<Vec<SignedBy>>,
    /// How many places for a signature nobody has signed at, once the signatures were checked
    /// (ISO 32000-2 §12.7.5.5).
    pub places_to_sign: usize,
    /// Whose signature this document is shown as signed by, where it was opened as that
    /// ([`crate::Command::OpenSignedRevision`]).
    pub shown_as_signed: Option<ShownAsSigned>,
    /// From when the issuers' answers are that a host handed in beside the document
    /// ([`crate::Command::RevocationMaterial`]), and how long they are in force: of several, the oldest
    /// day and the nearest end. `None` where none was.
    pub issuers_answered: Option<IssuersAnswered>,
}

/// The time of what issuers answered, in seconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssuersAnswered {
    /// The time the oldest answer speaks of.
    pub from: i64,
    /// When the first of them ends; `None` where one states no end.
    pub until: Option<i64>,
}

/// Of the answers held beside `open`.
fn issuers_answered(open: &Open) -> Option<IssuersAnswered> {
    open.revocation_fetched
        .iter()
        .filter_map(|held| held.in_force)
        .map(|held| IssuersAnswered {
            from: held.from.unix_seconds(),
            until: held.until.map(pdf_signature::x509::Instant::unix_seconds),
        })
        .reduce(|one, other| IssuersAnswered {
            from: one.from.min(other.from),
            until: one
                .until
                .zip(other.until)
                .map(|(one, other)| one.min(other)),
        })
}

/// The document as one signature signed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownAsSigned {
    /// The signer's name, where the signature or the file states one.
    pub name: Option<SignedName>,
    /// When, by the signer's own clock.
    pub at: Option<pdf_syntax::Date>,
    /// Whether these are the bytes that were signed: the sum fits, the signature is under its key and
    /// the range leaves nothing out. Otherwise they are what the signature speaks for, and no more.
    pub holds: bool,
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
    /// It ends in a save that was cut off or never finished, and is shown as the save before it (§7.5.6).
    /// Known once the signatures were checked.
    EndMissing,
}

/// The most fields looked at for one that can be filled in. The first is one in nearly every form.
const FIELDS_LOOKED_AT: usize = 256;

/// The facts of `open`, its signatures among them once their report is made.
pub(crate) fn facts(open: &Open) -> Facts {
    let document: &Document = &open.opened;
    Facts {
        damage: match damage(document) {
            Damage::None if open.about.get().is_some_and(|about| about.end_missing) => {
                Damage::EndMissing
            }
            damage => damage,
        },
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
        places_to_sign: open.about.get().map_or(0, |about| about.places_to_sign),
        shown_as_signed: open
            .signed_view
            .as_ref()
            .and_then(|view| view.signed.clone()),
        issuers_answered: issuers_answered(open),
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
