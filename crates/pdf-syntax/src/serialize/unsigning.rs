//! What a document's signatures become in a file written whole (ISO 32000-2 §12.8, ADRs 3969,
//! 4036 and 4236).
//!
//! §12.8.1 states what a signature covers and what a difference means:
//!
//! > The digest shall be recomputed and compared with the one stored in the document.
//! > Differences between the two indicates that modifications have been made since the document
//! > was signed and thus the signature shall be considered invalid.
//!
//! A file written whole is never the file a signature was computed over: its objects are
//! renumbered and its offsets moved, so a signature dictionary's `/ByteRange` names unrelated
//! bytes in it. So **every writer of a whole file removes every signature field's `/V`** —
//! `pdf-transform`'s `split`, `merge`, `pages`, `optimize` and `redact`, and
//! [`crate::write::fresh_copy`] — and says which: the field crosses, the signature dictionary it
//! named does not, and the output states no signature rather than one every validating reader
//! reports broken. The standard leaves the choice open, and ADR 4236 says why it is this one.
//!
//! Two entries follow from the removal:
//!
//! - **§12.8.2.2's certification and §12.8.2.3's usage rights are signatures too**, named from
//!   the catalog's `/Perms`, which a whole file therefore does not carry.
//! - **Table 225's bit 2 is a claim about signatures.** "If set, the document contains signatures
//!   that may be invalidated if the PDF file is saved (written) in a way that alters its previous
//!   contents" — false of a document that has none left. So it is cleared wherever every
//!   signature went ([`Unsigning::every_signature_removed`]); bit 1, "the document contains at
//!   least one signature field", stays, because the fields cross.
//!
//! The field hierarchy is walked once, here, for every writer: [`form_fields`] is also what
//! `merge` tests §12.7.4.2's name collisions against.

use std::collections::BTreeSet;

use super::closure::Edits;
use crate::Document;
use crate::object::{Dictionary, Name, Object, ObjectId};
use crate::repair::Site;

/// Table 225's bit 2, `AppendOnly`.
const APPEND_ONLY: i64 = 1 << 1;

/// How deep §12.7.4.1's field hierarchy is walked.
///
/// The clause says "\[a]n interactive PDF processor shall not limit the range of inheritance for
/// field dictionaries", which is a statement about *inheritance* rather than a licence to walk a
/// cycle; the visited set is what stops one and this is the belt beside it. The number is eight
/// times the deepest chain on this disk (ADR 1198), and a hierarchy that reaches it is reported
/// ([`FormFields::cut`]) rather than cut in silence, because the fields below the cut are neither
/// tested for a collision nor have a signature's `/V` withheld (ADR 2154).
pub const MAX_FIELD_DEPTH: usize = 256;

/// One field of §12.7.4.1's hierarchy, with the entries a whole-file writer asks of it.
#[derive(Debug, Clone)]
pub struct FormField {
    /// §12.7.4.2's fully qualified field name: each ancestor's Table 226 `/T`, a text string,
    /// decoded by §7.9.2.2 and joined by periods, so that one name written in two of the
    /// clause's encodings is one name.
    pub name: String,
    /// The object it is, where it is one (§12.7.4.1: "shall be an indirect object").
    pub id: Option<ObjectId>,
    /// Table 226's `/FT`, inherited where the field omits it.
    pub kind: Option<Vec<u8>>,
    /// Table 226's `/V`, inherited where the field omits it.
    pub value: Object,
    /// Table 226's `/DV`, inherited where the field omits it.
    pub default: Object,
    /// Whether this dictionary itself states the `/V` of a signature field (§12.8.1).
    pub signed: bool,
}

/// What one walk of a form's field hierarchy found, and where it stopped.
#[derive(Debug, Clone, Default)]
pub struct FormFields {
    /// Every field reached, with its fully qualified name.
    pub entries: Vec<FormField>,
    /// The fully qualified names whose children lie past [`MAX_FIELD_DEPTH`] links.
    pub cut: BTreeSet<String>,
    /// The field objects already walked, which is what stops a cycle.
    seen: BTreeSet<ObjectId>,
}

/// A source document read with edits standing in for the objects they name.
struct Edited<'a> {
    document: &'a Document,
    edits: &'a Edits,
}

impl Edited<'_> {
    /// The object `id` names: the edit's where there is one.
    fn get(&self, id: ObjectId) -> Object {
        // not a repair: an object the edits do not name is the one the source states.
        self.edits
            .get(&id)
            .cloned()
            .unwrap_or_else(|| self.document.get(id))
    }

    /// `object` with its chain of references followed, as [`Document::resolve`] follows it.
    fn resolve(&self, object: &Object) -> Object {
        let mut current = object.clone();
        for _ in 0..crate::document::MAX_REFERENCE_DEPTH {
            match current {
                Object::Reference(id) => current = self.get(id),
                other => return other,
            }
        }
        if let Object::Reference(id) = current {
            self.document.record_long_chain(id, |id| self.get(id));
        }
        Object::Null
    }

    /// The object that holds the value `id` leads to, and the value, as
    /// [`Document::place_of`] answers them (§7.3.10, ADR 10362).
    fn place_of(&self, id: ObjectId) -> (ObjectId, Object) {
        crate::document::place_of(id, |id| self.get(id))
    }

    /// `id` and every object its chain of references passes through, the one that holds the
    /// value last.
    fn chain(&self, id: ObjectId) -> BTreeSet<ObjectId> {
        let mut passed = BTreeSet::new();
        let mut at = id;
        while passed.insert(at) {
            match self.get(at) {
                Object::Reference(next) if passed.len() < crate::document::MAX_REFERENCE_DEPTH => {
                    at = next;
                }
                _ => break,
            }
        }
        passed
    }

    /// One key of a dictionary, resolved.
    fn get_key(&self, dict: &Dictionary, key: &str) -> Object {
        dict.get(key)
            .map_or(Object::Null, |value| self.resolve(value))
    }

    /// The trailer's `/Root`, where it is the indirect reference Table 15 requires.
    fn root(&self) -> Option<ObjectId> {
        self.document
            .trailer()
            .get("Root")
            .and_then(Object::as_reference)
    }
}

/// Every field of a document's interactive form, with its fully qualified name, read with
/// `edits` standing in for the objects they name.
///
/// §12.7.4.2:
///
/// > A field dictionary that does not have a partial field name ( T entry) of its own shall not
/// > be considered a field but simply a Widget annotation.
///
/// so a `/Kids` entry with no `/T` contributes no name and is not descended into as a field.
#[must_use]
pub fn form_fields(document: &Document, edits: &Edits) -> FormFields {
    let edited = Edited { document, edits };
    let mut fields = FormFields::default();
    let Some(root) = edited.root() else {
        return fields;
    };
    let catalog = edited.place_of(root).1;
    let Some(catalog) = catalog.as_dict() else {
        return fields;
    };
    let form = edited.get_key(catalog, "AcroForm");
    let Some(form) = form.as_dict() else {
        return fields;
    };
    let roots = edited.get_key(form, "Fields");
    let Some(roots) = roots.as_array() else {
        return fields;
    };
    for root in roots {
        walk_field(&edited, root, "", &Inherited::default(), 0, &mut fields);
    }
    fields
}

/// The inheritable entries a whole-file writer asks of a field, as an ancestor stated them.
#[derive(Clone)]
struct Inherited {
    /// Table 226's `/FT`.
    kind: Option<Vec<u8>>,
    /// Table 226's `/V`.
    value: Object,
    /// Table 226's `/DV`.
    default: Object,
}

impl Default for Inherited {
    /// Nothing inherited. §7.3.9 makes an absent entry and a null one the same — "equivalent to
    /// omitting the entry" — which is what a root field's ancestors state.
    fn default() -> Self {
        Self {
            kind: None,
            value: Object::Null,
            default: Object::Null,
        }
    }
}

/// One field and its descendants.
fn walk_field(
    edited: &Edited<'_>,
    entry: &Object,
    prefix: &str,
    inherited: &Inherited,
    depth: usize,
    fields: &mut FormFields,
) {
    let id = entry.as_reference();
    if let Some(id) = id
        && !fields.seen.insert(id)
    {
        return;
    }
    let resolved = edited.resolve(entry);
    let Some(dict) = resolved.as_dict() else {
        return;
    };
    // §7.3.10 lets any object be an indirect one, and Table 226 asks a direct `/T` or `/FT` of
    // nobody, so both are resolved as `/V` and `/Kids` are.
    let stated_name = edited.get_key(dict, "T");
    let Some(partial) = stated_name.as_string() else {
        // A widget annotation, not a field: it contributes no name and no children of its own.
        return;
    };
    // Tested once the entry is known to be a field, so that a terminal field at the bound whose
    // widgets are its kids is not reported as cut.
    if depth >= MAX_FIELD_DEPTH {
        fields.cut.insert(prefix.to_owned());
        return;
    }
    // §12.7.4.2 compares fully qualified names, and Table 226 makes each `/T` a text string,
    // whose bytes §7.9.2.2 makes one representation of its characters among three: the name is
    // the decoded text, so that a `(Name)` in PDFDocEncoding and a `<FEFF004E0061006D0065>` in
    // UTF-16BE are one field (ADR 9496).
    let mut name = prefix.to_owned();
    if !name.is_empty() {
        name.push('.');
    }
    name.push_str(
        &edited
            .document
            .text_string(partial, id.map_or(Site::WholeFile, Site::Object)),
    );

    let mine = Inherited {
        kind: edited
            .get_key(dict, "FT")
            .as_name()
            .map(|name| name.as_bytes().to_vec())
            .or_else(|| inherited.kind.clone()),
        value: match dict.get("V") {
            Some(value) => edited.resolve(value),
            None => inherited.value.clone(),
        },
        default: match dict.get("DV") {
            Some(value) => edited.resolve(value),
            None => inherited.default.clone(),
        },
    };
    fields.entries.push(FormField {
        name: name.clone(),
        id,
        kind: mine.kind.clone(),
        value: mine.value.clone(),
        default: mine.default.clone(),
        signed: mine.kind.as_deref() == Some(b"Sig".as_slice()) && dict.get("V").is_some(),
    });

    let kids = edited.get_key(dict, "Kids");
    if let Some(kids) = kids.as_array() {
        for kid in kids {
            walk_field(edited, kid, &name, &mine, depth.saturating_add(1), fields);
        }
    }
}

/// One signed field, as a whole file crosses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedField {
    /// §12.7.4.2's fully qualified field name, decoded as [`FormField::name`] is.
    pub name: String,
    /// Whether its `/V` is removed: false for a field stated directly, which §12.7.4.1 makes "an
    /// indirect object" and no object number can name, so it crosses signed.
    pub removed: bool,
}

/// One document's signatures, as a whole-file writer removes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unsigning {
    /// The field objects whose own dictionary states a signature's `/V`, each the object that
    /// holds the dictionary, which is the one a writer rewrites.
    fields: BTreeSet<ObjectId>,
    /// Every signed field, in the walk's order.
    signed: Vec<SignedField>,
    /// The fully qualified names whose children lie past [`MAX_FIELD_DEPTH`] links, below which
    /// a signature was not looked for (ADR 2154).
    cut: BTreeSet<String>,
    /// Whether the catalog states a `/Perms` (§12.8.2.2, §12.8.2.3, Table 263).
    permissions: bool,
}

impl Unsigning {
    /// Every signed field of a document's interactive form, and its `/Perms`.
    #[must_use]
    pub fn of(document: &Document) -> Self {
        Self::of_edited(document, &Edits::new())
    }

    /// [`Self::of`], read with `edits` standing in for the objects they name.
    #[must_use]
    pub fn of_edited(document: &Document, edits: &Edits) -> Self {
        let edited = Edited { document, edits };
        let walked = form_fields(document, edits);
        let mut unsigning = Self {
            cut: walked.cut,
            permissions: edited.root().is_some_and(|root| {
                edited
                    .place_of(root)
                    .1
                    .as_dict()
                    .is_some_and(|catalog| !edited.get_key(catalog, "Perms").is_null())
            }),
            ..Self::default()
        };
        for field in walked.entries.into_iter().filter(|field| field.signed) {
            if let Some(id) = field.id {
                unsigning.fields.insert(edited.place_of(id).0);
            }
            unsigning.signed.push(SignedField {
                name: field.name,
                removed: field.id.is_some(),
            });
        }
        unsigning
    }

    /// The field objects whose `/V` is removed.
    #[must_use]
    pub const fn fields(&self) -> &BTreeSet<ObjectId> {
        &self.fields
    }

    /// Every signed field, and whether its signature is removed.
    #[must_use]
    pub fn signed(&self) -> &[SignedField] {
        &self.signed
    }

    /// The fully qualified names whose children were not looked into for a signature.
    #[must_use]
    pub const fn cut(&self) -> &BTreeSet<String> {
        &self.cut
    }

    /// Whether the catalog's `/Perms`, whose `/DocMDP` and `/UR3` are signature dictionaries, is
    /// removed.
    #[must_use]
    pub const fn removes_permissions(&self) -> bool {
        self.permissions
    }

    /// Whether the output states no signature at all once these are removed: at least one was
    /// removed, none was out of the walk's reach, and none was a direct object the removal
    /// could not name.
    #[must_use]
    pub fn every_signature_removed(&self) -> bool {
        !self.fields.is_empty()
            && self.cut.is_empty()
            && self.signed.iter().all(|field| field.removed)
    }

    /// Whether the output may still state a signature computed over the source's bytes: a
    /// signed field stated directly, or one below a cut.
    #[must_use]
    pub fn leaves_signatures(&self) -> bool {
        !self.cut.is_empty() || self.signed.iter().any(|field| !field.removed)
    }

    /// Table 225's flags as the output states them: bit 2 cleared where no signature is left.
    #[must_use]
    pub fn flags(&self, stated: i64) -> i64 {
        if self.every_signature_removed() {
            stated & !APPEND_ONLY
        } else {
            stated
        }
    }

    /// The objects the removed entries lead to: the permissions dictionary, and each signature
    /// dictionary a field's `/V` names, with every reference on the way (§7.3.10).
    ///
    /// A whole file leaves these out on purpose, so a writer that asks whether everything an edit
    /// wrote is in its output asks nothing of them: an update that withdraws §12.8.2.3's usage
    /// rights writes the permissions dictionary, and the copy states no permissions at all
    /// (ADR 10336). One that something else still names is in the output all the same.
    #[must_use]
    pub fn detached(
        &self,
        document: &Document,
        root: ObjectId,
        edits: &Edits,
    ) -> BTreeSet<ObjectId> {
        let edited = Edited { document, edits };
        let named = |id: ObjectId, key: &str| {
            edited
                .place_of(id)
                .1
                .as_dict()
                .and_then(|dict| dict.get(key))
                .and_then(Object::as_reference)
        };
        self.fields
            .iter()
            .filter_map(|field| named(*field, "V"))
            .chain(named(root, "Perms"))
            .flat_map(|id| edited.chain(id))
            .collect()
    }

    /// The source objects that cross edited because a signature does not survive the whole
    /// file, each as it crosses, in the *source's* numbering, read with `edits` standing in for
    /// the objects they name — so an edit to the same object is kept under the removal.
    ///
    /// - Every signed field, without its `/V` (§12.8.1).
    /// - The catalog without `/Perms`, whose `/DocMDP` and `/UR3` are signature dictionaries
    ///   (§12.8.2.2, §12.8.2.3, Table 263).
    /// - The interactive form dictionary with Table 225's bit 2 cleared where no signature is
    ///   left — the catalog's own edit where the dictionary is direct in it.
    #[must_use]
    pub fn unsigned_objects(&self, document: &Document, root: ObjectId, edits: &Edits) -> Edits {
        let edited = Edited { document, edits };
        let mut unsigned = Edits::new();
        for id in &self.fields {
            if let Object::Dictionary(mut field) = edited.get(*id) {
                field.remove("V");
                unsigned.insert(*id, Object::Dictionary(field));
            }
        }
        let (root, catalog) = edited.place_of(root);
        let Object::Dictionary(mut catalog) = catalog else {
            return unsigned;
        };
        let mut catalog_edited = catalog.remove("Perms").is_some();
        let form_entry = catalog.get("AcroForm").cloned();
        let form = form_entry.as_ref().map(|entry| edited.resolve(entry));
        if let Some(Object::Dictionary(mut form)) = form
            && let Some(stated) = edited.get_key(&form, "SigFlags").as_integer()
            && self.flags(stated) != stated
        {
            form.insert(
                Name::new(&b"SigFlags"[..]),
                Object::Integer(self.flags(stated)),
            );
            if let Some(id) = form_entry.as_ref().and_then(Object::as_reference) {
                unsigned.insert(edited.place_of(id).0, Object::Dictionary(form));
            } else {
                catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
                catalog_edited = true;
            }
        }
        if catalog_edited {
            unsigned.insert(root, Object::Dictionary(catalog));
        }
        unsigned
    }
}
