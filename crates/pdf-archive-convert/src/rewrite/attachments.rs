//! Embedded files: the file specification a requirement completes, the names it states and the
//! attachments filed under the name dictionary.
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{Rewrite, Rewriter, count};

/// How deep [`Rewriter::complete_file_specification`] looks inside one object for a
/// specification written in place; the bound `pdf_archive`'s walk keeps.
const MAX_IN_PLACE_DEPTH: usize = 32;

impl Rewriter<'_> {
    /// Every embedded file's specification in one object: §7.11.3's `/F` and `/UF`, and its
    /// `/AFRelationship`.
    ///
    /// **The population is the `/EF` key**, which is what makes a file specification one that
    /// *carries* an embedded file — the population both ISO 19005-2 section 6.8 and ISO 19005-4
    /// section 6.9 state their rules over. The object's own dictionary is one, and so is every
    /// specification written in place inside it: a file attachment annotation's `/FS`, an
    /// embedded go-to action's `/F`, an `/AF` array's element or a name tree's leaf, which
    /// `pdf_archive`'s walk holds to the same rows.
    pub(super) fn complete_file_specification(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::AssociatedFileNames)
            && !self.wants(Rewrite::AssociatedFileRelationship)
        {
            return false;
        }
        let mut changed = self.complete_one_specification(out, applied);
        let replacements: Vec<(Name, Object)> = out
            .iter()
            .filter_map(|(key, value)| {
                self.completed_in_place(value, applied, 0)
                    .map(|replacement| (key.clone(), replacement))
            })
            .collect();
        for (key, replacement) in replacements {
            out.insert(key, replacement);
            changed = true;
        }
        changed
    }

    /// One value with every file specification written in place inside it completed, or `None`
    /// where none needed it. Bounded by [`MAX_IN_PLACE_DEPTH`], because a document controls how
    /// deeply its own arrays and dictionaries nest.
    fn completed_in_place(
        &self,
        value: &Object,
        applied: &mut BTreeMap<Rewrite, usize>,
        depth: usize,
    ) -> Option<Object> {
        if depth > MAX_IN_PLACE_DEPTH {
            return None;
        }
        let deeper = depth.saturating_add(1);
        match value {
            Object::Array(items) => {
                let mut out: Option<Vec<Object>> = None;
                for (index, item) in items.iter().enumerate() {
                    if let Some(replacement) = self.completed_in_place(item, applied, deeper) {
                        out.get_or_insert_with(|| items.clone().to_vec())[index] = replacement;
                    }
                }
                out.map(|replaced| Object::Array(replaced.into()))
            }
            Object::Dictionary(dict) => {
                let replacements: Vec<(Name, Object)> = dict
                    .iter()
                    .filter_map(|(key, entry)| {
                        self.completed_in_place(entry, applied, deeper)
                            .map(|replacement| (key.clone(), replacement))
                    })
                    .collect();
                // Most dictionaries an object holds are neither a specification nor above one,
                // and those are not copied.
                if replacements.is_empty() && dict.get("EF").is_none() {
                    return None;
                }
                let mut out = dict.clone();
                let mut changed = self.complete_one_specification(&mut out, applied);
                for (key, replacement) in replacements {
                    out.insert(key, replacement);
                    changed = true;
                }
                changed.then_some(Object::Dictionary(out))
            }
            _ => None,
        }
    }

    /// One dictionary's own `/F`, `/UF` and `/AFRelationship`, where it carries `/EF`.
    fn complete_one_specification(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if out.get("EF").is_none() {
            return false;
        }
        let mut changed = false;
        if self.wants(Rewrite::AssociatedFileNames)
            && let Some(pair) = self.file_names(out)
        {
            out.insert(Name::new(&b"F"[..]), Object::String(pair.clone().into()));
            out.insert(Name::new(&b"UF"[..]), Object::String(pair.into()));
            count(applied, Rewrite::AssociatedFileNames);
            changed = true;
        }
        if self.wants(Rewrite::AssociatedFileRelationship)
            && self.document.get_key(out, "AFRelationship").is_null()
        {
            out.insert(
                Name::new(&b"AFRelationship"[..]),
                Object::Name(Name::new(&b"Unspecified"[..])),
            );
            count(applied, Rewrite::AssociatedFileRelationship);
            changed = true;
        }
        changed
    }

    /// A derived attachment's specification, made to say what the file now is.
    ///
    /// Asked before [`Self::complete_file_specification`], whose default relationship says
    /// nothing: ISO 32000-2 §7.11.3's Table 43 `Alternative`, for an alternative representation of
    /// content (`super::super::remedies::Remedies::alternatives`, `doc/adr/2539`).
    pub(super) fn state_a_derived_relationship(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if !self.wants(Rewrite::DerivedEmbeddedFile) || !self.remedies.alternatives.contains(&id) {
            return false;
        }
        out.insert(
            Name::new(&b"AFRelationship"[..]),
            Object::Name(Name::new(&b"Alternative"[..])),
        );
        true
    }

    /// The one ASCII file name a specification missing `/F` or `/UF` states in the other key.
    ///
    /// `None` where both keys are already there, where neither is, or where the one that is
    /// holds a byte outside ASCII — the three cases [`Rewrite::AssociatedFileNames`] does not
    /// write, and the last of them is the one that matters: outside ASCII the byte string's own
    /// character set is not something this file states.
    fn file_names(&self, out: &Dictionary) -> Option<Vec<u8>> {
        let stated = |key: &str| {
            self.document
                .get_key(out, key)
                .as_string()
                .map(<[u8]>::to_vec)
        };
        let (present, absent) = (stated("F"), stated("UF"));
        if present.is_some() == absent.is_some() {
            return None;
        }
        let name = present.or(absent)?;
        name.is_ascii().then_some(name)
    }

    /// Points the name dictionary's `/EmbeddedFiles` at the tree an attachment rewrote.
    ///
    /// §7.7.4 puts the tree in the name dictionary, and where this document states that
    /// dictionary as an object of its own the entry is rewritten *there* rather than in the
    /// catalog — which leaves every other name tree the producer wrote exactly where it was.
    /// [`Self::file_the_attachments`] is the other shape.
    pub(super) fn file_in_the_name_dictionary(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if Some(id) != self.sites.names {
            return false;
        }
        let Some(attached) = self.attachments() else {
            return false;
        };
        out.insert(
            Name::new(&b"EmbeddedFiles"[..]),
            Object::Reference(attached.tree),
        );
        true
    }

    /// The attachments this conversion filed, where it filed any.
    ///
    /// Two rewrites file into the tree: the `preserve` that attaches the producer's bytes, and the
    /// removal of a `FileAttachment` annotation whose file stays (`doc/adr/2067` section 4).
    fn attachments(&self) -> Option<&super::super::attach::Attached> {
        self.attached.filter(|attached| {
            self.wants(Rewrite::PreservedAsAttachment)
                || (self.wants(Rewrite::ForbiddenAnnotationRemoved) && !attached.kept.is_empty())
        })
    }

    /// Files the attachments in the catalog: §7.7.4's name tree and §14.13.3's `/AF`.
    ///
    /// Two entries, and each is the clause's own. §7.7.4's Table 32 makes `/EmbeddedFiles` "\[a]
    /// name tree mapping name strings to file specifications for embedded file streams", which is
    /// the tree [`super::super::attach`] wrote; where the document states the name dictionary as an
    /// object of its own the entry goes there instead, and [`Self::rewrite_dictionary`] is where.
    /// §14.13.3 is the second, and the catalog is where it puts a file associated with the
    /// document as a whole:
    ///
    /// > One or more files may be associated with the PDF document as a whole by including a file
    /// > specification dictionary (7.11.3, "File specification dictionaries") for each file as one
    /// > of the members of the array value of the AF key in the document catalog (7.7.2, "Document
    /// > catalog dictionary").
    ///
    /// **The producer's own array is added to rather than replaced**: a document already
    /// associating files with itself goes on associating them, and `doc/adr/0947`'s rule is that
    /// nothing changes which no failed requirement asked to change.
    pub(super) fn file_the_attachments(
        &self,
        catalog: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(attached) = self.attachments() else {
            return false;
        };
        if self.sites.names.is_none() {
            let mut names = self
                .document
                .get_key(catalog, "Names")
                .as_dict()
                .cloned()
                .unwrap_or_default();
            names.insert(
                Name::new(&b"EmbeddedFiles"[..]),
                Object::Reference(attached.tree),
            );
            catalog.insert(Name::new(&b"Names"[..]), Object::Dictionary(names));
        }
        // A file kept from a removed annotation is associated with nothing new, so a tree holding
        // only those leaves the catalog's `/AF` as the producer wrote it.
        if attached.associated.is_empty() {
            return true;
        }
        let mut associated = self
            .document
            .get_key(catalog, "AF")
            .as_array()
            .map_or_default(<[Object]>::to_vec);
        for specification in &attached.associated {
            associated.push(Object::Reference(*specification));
            count(applied, Rewrite::PreservedAsAttachment);
        }
        catalog.insert(Name::new(&b"AF"[..]), Object::Array(associated.into()));
        true
    }

    /// ISO 19005-2 section 6.8 and ISO 19005-4 section 6.9, at whichever entry names the file.
    ///
    /// `at` is the object being rewritten, or `None` for the catalog's own dictionary: the
    /// catalog may state its `/AF` array directly, and a removal that only edited objects would
    /// leave that one standing.
    pub(super) fn forget_embedded_files(
        &self,
        at: Option<ObjectId>,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::EmbeddedFileRemoved) {
            return false;
        }
        let Some(removed) = self.embedded_files else {
            return false;
        };
        let mut changed = false;
        let holds_a_name = match at {
            Some(id) => removed.named_by.contains(&id),
            None => removed.named_in_catalog,
        };
        if holds_a_name {
            changed |= Self::prune_name_tree(out, &removed.at, 0, applied);
        }
        // The catalog's own dictionary holds the folder of files (§12.3.5), which goes with its last one
        // unless this conversion files one.
        if at.is_none() && removed.empties_the_folder && self.attachments().is_none() {
            changed |= out.remove("Collection").is_some();
        }
        let associated = match at {
            Some(id) => removed.associated_by.contains(&id),
            None => removed.associated_in_catalog,
        };
        if associated && let Some(files) = self.document.get_key(out, "AF").as_array() {
            let kept: Vec<Object> = files
                .iter()
                .filter(|entry| {
                    entry
                        .as_reference()
                        .is_none_or(|id| !removed.at.contains(&id))
                })
                .cloned()
                .collect();
            // §14.13.2 makes `/AF` an array of associated files; one with nothing left in it
            // says the object has none, which is what an absent entry says, so the entry goes
            // rather than staying as an empty array.
            if kept.is_empty() {
                out.remove("AF");
            } else {
                out.insert(Name::new(&b"AF"[..]), Object::Array(kept.into()));
            }
            count(applied, Rewrite::EmbeddedFileRemoved);
            changed = true;
        }
        if at.is_some_and(|id| removed.in_place_by.contains(&id))
            && forget_in_place(self.document, out, &removed.in_place_files, 0)
        {
            count(applied, Rewrite::EmbeddedFileRemoved);
            changed = true;
        }
        // A specification of its own that something the conversion keeps still names — a file
        // attachment annotation's `/FS`, an action's `/F`, a media clip's data — is carried by
        // that reference, and is written naming its file without embedding it (ADR 3851); one
        // nothing names any more is not carried, and this is never asked of it.
        if at.is_some_and(|id| removed.at.contains(&id)) && without_the_file(out) {
            count(applied, Rewrite::EmbeddedFileRemoved);
            changed = true;
        }
        changed
    }
}

/// `specification` without its embedded file: §7.11.4's `/EF`, and `/RF`, which Table 43 asks
/// only beside it. What is left is §7.11.3's specification of a file by name, every entry of
/// which the producer wrote. Answers whether anything went.
fn without_the_file(specification: &mut Dictionary) -> bool {
    let embedded = specification.remove("EF").is_some();
    specification.remove("RF").is_some() || embedded
}

/// Takes each specification written in place inside `dict` whose embedded file stream is one
/// of `files` out where it stands (`sites::InPlace`, ADRs 3847 and 3851): an `/AF` array's element
/// leaves the array, a name tree leaf's pair leaves its `/Names`, and one anywhere else keeps
/// naming its file with its `/EF` and `/RF` gone. Bounded by [`MAX_IN_PLACE_DEPTH`].
fn forget_in_place(
    document: &Document,
    dict: &mut Dictionary,
    files: &BTreeSet<ObjectId>,
    depth: usize,
) -> bool {
    if depth > MAX_IN_PLACE_DEPTH {
        return false;
    }
    let mut changed = false;
    let mut out = Dictionary::new();
    // The holder itself is never one (`sites` names a specification of its own by itself), so a
    // dictionary carrying one of `files` is one written in place inside it.
    let specification = carries_one_of(document, dict, files);
    for (key, value) in dict.iter() {
        if specification && matches!(key.as_bytes(), b"EF" | b"RF") {
            changed = true;
            continue;
        }
        let mut value = value.clone();
        match (key.as_bytes(), &mut value) {
            // §7.9.6: a leaf's `/Names` is "[ key1 value1 key2 value2 … keyn valuen ]", so a
            // specification leaves with the name beside it, as a referenced one's pair does.
            (b"Names", Object::Array(items)) => {
                let before = items.len();
                let mut kept = Vec::with_capacity(before);
                for pair in items.chunks(2) {
                    let gone = pair
                        .get(1)
                        .and_then(Object::as_dict)
                        .is_some_and(|value| carries_one_of(document, value, files));
                    if !gone {
                        kept.extend(pair.iter().cloned());
                    }
                }
                changed |= kept.len() != before;
                *items = kept.into();
            }
            (b"AF", Object::Array(items)) => {
                let before = items.len();
                let mut remaining = items.to_vec();
                remaining.retain(|item| {
                    !item
                        .as_dict()
                        .is_some_and(|specification| carries_one_of(document, specification, files))
                });
                changed |= remaining.len() != before;
                *items = remaining.into();
                // As for a referenced one: an `/AF` with nothing left says what an absent
                // one says, so the entry goes.
                if items.is_empty() {
                    continue;
                }
            }
            _ => {}
        }
        changed |= forget_below(document, &mut value, files, depth.saturating_add(1));
        out.insert(key.clone(), value);
    }
    if changed {
        *dict = out;
    }
    changed
}

/// [`forget_in_place`] in every dictionary below `value`.
fn forget_below(
    document: &Document,
    value: &mut Object,
    files: &BTreeSet<ObjectId>,
    depth: usize,
) -> bool {
    if depth > MAX_IN_PLACE_DEPTH {
        return false;
    }
    match value {
        Object::Array(items) => std::sync::Arc::make_mut(items)
            .iter_mut()
            .fold(false, |changed, item| {
                forget_below(document, item, files, depth.saturating_add(1)) | changed
            }),
        Object::Dictionary(dict) => forget_in_place(document, dict, files, depth),
        _ => false,
    }
}

/// Whether `specification`'s `/EF` names one of `files` by reference.
fn carries_one_of(
    document: &Document,
    specification: &Dictionary,
    files: &BTreeSet<ObjectId>,
) -> bool {
    document
        .get_key(specification, "EF")
        .as_dict()
        .is_some_and(|streams| {
            streams
                .iter()
                .filter_map(|(_, stream)| stream.as_reference())
                .any(|stream| files.contains(&stream))
        })
}
