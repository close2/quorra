//! Annotations: those removed, those hidden, and the appearance written into the page in their place.
use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::{PRINT, Rewrite, Rewriter, count};

impl Rewriter<'_> {
    /// Every edit this module makes to one object before the page's own content is settled: a
    /// page's `/Annots`, an annotation whose file went to appended pages, and the structure a
    /// removed annotation leaves.
    pub(super) fn annotation_edits(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = self.remove_the_annotations(id, out, applied);
        changed |= self.link_to_the_appended_page(id, out);
        // The structure a removed annotation leaves is the removal's to take (ADR 4371).
        changed |= self.take_the_removed_structure(id, out);
        changed
    }

    /// Puts a forbidden annotation's marks back onto the producer's own page, where §12.5.5 had them.
    ///
    /// `doc/adr/1123`, the construction `doc/adr/1120`'s amendment put in scope. The two streams and
    /// the names are composed in [`super::super::preserve::relocate_a_page`]: the page's `/Contents`
    /// becomes the array with the `q`-prepend and the closing stream around the streams it holds,
    /// and its `/Resources` gains the appearance under `/XObject`. Neither is a mark — what draws is
    /// §12.5.5's own placement of the producer's own stream. The `/Contents` streams are referenced,
    /// never rewritten, so not a byte of the marks changes.
    ///
    /// Both entries are read from `out`, the page as every step before this one left it — a
    /// photograph's content, a resource taken out — so nothing they wrote is undone
    /// (`doc/adr/9592`).
    pub(super) fn relocate_onto_page(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(composed) = self.preserved else {
            return false;
        };
        let Some(relocated) = composed.relocations.get(&id) else {
            return false;
        };
        let resources = self.resources_as_written(id, out, applied);
        let resources = relocated.name_in(resources, |category| match category {
            Object::Reference(at) => self.dictionary_as_written(*at, applied),
            direct => direct.as_dict().cloned(),
        });
        let contents = relocated.around(self.document, out.get("Contents"));
        out.insert(Name::new(&b"Contents"[..]), contents);
        out.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        count(applied, Rewrite::RelocatedOnPage);
        true
    }

    /// The resources the page `out` draws with, as this conversion writes them: its own, or the
    /// nearest ancestor's where it states none (§7.7.3.4).
    ///
    /// A dictionary that is an object of its own, or inside an ancestor, is copied into the page
    /// with the edits this conversion makes to it there, because the copy is what the page then
    /// draws with.
    fn resources_as_written(
        &self,
        id: ObjectId,
        out: &Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Dictionary {
        let mut stated = out.get("Resources").cloned();
        let mut node = out.clone();
        let mut visited = BTreeSet::from([id]);
        while stated.as_ref().is_none_or(Object::is_null) {
            let Some(parent) = node
                .get("Parent")
                .and_then(Object::as_reference)
                .filter(|parent| visited.insert(*parent))
            else {
                break;
            };
            let Object::Dictionary(above) = self.document.get(parent) else {
                break;
            };
            // The node's edits to this one entry, made on a dictionary holding nothing else: the
            // node is written where the walk reaches it, and is counted there.
            stated = above.get("Resources").map(|resources| {
                // A page named as a page's parent is a malformed file's, and its edits are its own.
                if self.sites.pages.contains(&parent) {
                    return resources.clone();
                }
                let mut alone = Dictionary::new();
                alone.insert(Name::new(&b"Resources"[..]), resources.clone());
                self.rewrite_dictionary(parent, &alone, &mut BTreeMap::new())
                    .and_then(|written| written.get("Resources").cloned())
                    .unwrap_or_else(|| resources.clone())
            });
            node = above;
        }
        match stated {
            Some(Object::Dictionary(resources)) => Some(resources),
            Some(Object::Reference(at)) => self.dictionary_as_written(at, applied),
            _ => None,
        }
        // not a repair: §7.7.3.3's Table 31 has a page needing no resources state an empty
        // dictionary, and a page whose ancestry states none names nothing.
        .unwrap_or_default()
    }

    /// The dictionary at `at` with the edits this conversion makes to it, or `None` where the
    /// object is none.
    ///
    /// A page is read as the source wrote it: naming one as a resource dictionary is a loop only a
    /// malformed file states, and its own edits are not a resource dictionary's.
    fn dictionary_as_written(
        &self,
        at: ObjectId,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Option<Dictionary> {
        let held = match self.added.get(&at) {
            Some(added) => added.clone(),
            None => self.document.get(at),
        };
        let Object::Dictionary(held) = held else {
            return None;
        };
        if self.sites.pages.contains(&at) {
            return Some(held);
        }
        Some(self.rewrite_dictionary(at, &held, applied).unwrap_or(held))
    }

    /// Makes a file attachment annotation whose file was laid out as pages a link to them.
    ///
    /// `doc/adr/2537`. ISO 19005-2 section 6.8 does not admit the file, and §12.5.6.15's Table 184
    /// makes `/FS` required, so the annotation cannot stay one and name nothing. It becomes a
    /// §12.5.6.5 link whose `/Dest` is the first page its file was laid out on — or with no
    /// destination where the file was removed — and keeps its `/Rect`, its flags and the
    /// producer's appearance stream, so nothing it drew changes and no mark is composed. `/Name`
    /// selects an icon only for a file attachment annotation (Table 184), so it goes with `/FS`;
    /// a zero `/Border` is stated where the annotation states none.
    fn link_to_the_appended_page(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(composed) = self.preserved else {
            return false;
        };
        let Some(page) = composed.linked_annotations.get(&id) else {
            return false;
        };
        out.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(&b"Link"[..])),
        );
        out.remove("FS");
        out.remove("Name");
        // Table 166's `/Border` defaults to a solid line one unit wide, and a reader may draw a
        // link's border over its appearance; the producer's appearance is the whole of what this
        // annotation drew, so where it states no border of its own the link states none.
        if out.get("Border").is_none() && out.get("BS").is_none() {
            out.insert(
                Name::new(&b"Border"[..]),
                Object::Array(
                    vec![Object::Integer(0), Object::Integer(0), Object::Integer(0)].into(),
                ),
            );
        }
        if let Some(page) = page {
            // §12.3.2.2's Table 151: `[page /Fit]`, the whole page in the window.
            out.insert(
                Name::new(&b"Dest"[..]),
                Object::Array(
                    vec![
                        Object::Reference(*page),
                        Object::Name(Name::new(&b"Fit"[..])),
                    ]
                    .into(),
                ),
            );
        }
        true
    }

    /// Restates the entries ISO 19005's action clauses ask of this object.
    ///
    /// [`super::super::actions`] worked out what each holder, each `/AA` and each surviving action is to
    /// state; this puts it in the object. **Each edit names the rewrite that asked for it**, so a
    /// conversion whose caller departed from one of the three rows carries out the other two and
    /// leaves that one's entries as the producer wrote them.
    pub(super) fn remove_the_actions(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(edits) = self.actions.and_then(|removals| removals.edits.get(&id)) else {
            return false;
        };
        let mut changed = false;
        for edit in edits {
            if !self.wants(edit.by()) {
                continue;
            }
            match edit {
                super::super::actions::Edit::Entry { key, value, .. } => match value {
                    None => changed |= out.remove(key).is_some(),
                    Some(value) => {
                        if out.get(key) != Some(value) {
                            out.insert(Name::new(key.as_bytes()), value.clone());
                            changed = true;
                        }
                    }
                },
                super::super::actions::Edit::Whole { dict, .. } => {
                    if out != dict {
                        out.clone_from(dict);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    /// The two removals ISO 19005's annotation clauses ask of one page's `/Annots` array.
    ///
    /// Section 6.3.1's subtype rule and section 6.3.2's flag rule are two authorisations and two
    /// counts, and they are one pass because each reads the array the other left: a page that
    /// loses its last annotation to either loses the array itself, and a page whose annotations
    /// both rules name loses them together.
    fn remove_the_annotations(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.sites.pages.contains(&id) {
            return false;
        }
        let mut changed = self.remove_the_forbidden_annotations(out, applied);
        changed |= self.remove_the_hidden_annotations(out, applied);
        changed
    }

    /// Takes every annotation the target's part does not admit out of one page's `/Annots`.
    ///
    /// ISO 19005-2 section 6.3.1 and ISO 19005-4 section 6.3.1 forbid the subtype and offer
    /// nothing to put in its place, so the reference is what goes. Nothing hunts for the
    /// annotation object: the walk copies what the converted document reaches, so an annotation
    /// no array names is an object the output does not hold — and its media stream, its artwork
    /// and its popup go with it without this rewrite naming any of them.
    ///
    /// **An array left empty is removed rather than written empty.** §7.7.3.3's Table 31 makes
    /// `/Annots` optional, so a page whose every annotation the target forbids ends up saying
    /// what it now means — this page has no annotations — rather than stating an empty array.
    fn remove_the_forbidden_annotations(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(forbidden) = self
            .forbidden_annotations
            .filter(|_| self.wants(Rewrite::ForbiddenAnnotationRemoved))
        else {
            return false;
        };
        self.take_out_of_the_page(
            out,
            applied,
            &forbidden.at,
            Rewrite::ForbiddenAnnotationRemoved,
        )
    }

    /// Gives each annotation dictionary written directly in an `/Annots` array the flags ISO 19005
    /// section 6.3.2 requires, where it states none, and says whether any was given.
    pub(super) fn flag_direct_annotations(
        &self,
        items: &mut [Object],
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = false;
        for item in items {
            if let Object::Dictionary(dict) = item
                && super::needs_flags(self.document, dict)
            {
                let flags = self.document.get_key(dict, "F").as_integral();
                let flags = Object::Integer(flags.unwrap_or(PRINT));
                dict.insert(Name::new(&b"F"[..]), flags);
                count(applied, Rewrite::AnnotationFlags);
                changed = true;
            }
        }
        changed
    }

    /// The rewrites that write one entry of a dictionary and move nothing.
    ///
    /// The annotation `/F` an absent entry is given, and the `preserve` and `supply` answers
    /// `doc/adr/1285` and `doc/adr/1286` carry out where the object already is — each over the
    /// population its own preparation or remedy worked out, so no dictionary a requirement passed
    /// is touched.
    pub(super) fn write_entries_in_place(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = false;
        if self.wants(Rewrite::AnnotationFlags)
            && self.sites.annotations.contains(&id)
            // §12.5.3 makes the entry "an integer interpreted as one-bit flags", so a value that
            // is not one states no flags at all and is written over by the same rule as an absent
            // entry. Where the annotation does state flags, they are its producer's and stay:
            // the second sentence of section 6.3.2 is a row of its own and not this one. A real
            // of integral value states the integer it spells, which is what is written.
            && self.document.get_key(out, "F").as_integer().is_none()
        {
            let flags = self.document.get_key(out, "F").as_integral();
            let flags = Object::Integer(flags.unwrap_or(PRINT));
            out.insert(Name::new(&b"F"[..]), flags);
            count(applied, Rewrite::AnnotationFlags);
            changed = true;
        }
        // The same entry for annotations written directly in a page's own `/Annots` array.
        if self.wants(Rewrite::AnnotationFlags)
            && self.sites.direct_annotations.contains(&id)
            && let Some(Object::Array(items)) = out.get("Annots").cloned()
        {
            let mut items = items.to_vec();
            if self.flag_direct_annotations(&mut items, applied) {
                out.insert(Name::new(&b"Annots"[..]), Object::Array(items.into()));
                changed = true;
            }
        }
        // `doc/adr/1285`: the annotation the removal would have taken stays, with the flags ISO
        // 19005-2 section 6.3.2 asks for and every other bit its producer's. The population is the
        // removal's, so an annotation the requirement passed is never touched. One whose failing
        // bit means nothing on its subtype stays under the removal too (ADR 8621).
        if let Some(rewrite) = [
            Rewrite::AnnotationFlagsByShape,
            Rewrite::HiddenAnnotationShown,
            Rewrite::HiddenAnnotationRemoved,
        ]
        .into_iter()
        .find(|rewrite| self.wants(*rewrite))
            && let Some(hidden) = self.hidden_annotations
            && let Some(stated) = hidden
                .written(self.wants(Rewrite::HiddenAnnotationShown))
                .find(|row| row.at == id)
                .and_then(|row| row.flags)
        {
            out.insert(
                Name::new(&b"F"[..]),
                Object::Integer(pdf_archive::flags_permitting(stated)),
            );
            count(applied, rewrite);
            changed = true;
        }
        // `doc/adr/1286`: the operator said the program's writing mode stands, so the dictionary
        // states it.
        if self.wants(Rewrite::WriteModeAgreed)
            && let Some(mode) = self.remedies.stated_write_modes.get(&id)
        {
            out.insert(Name::new(&b"WMode"[..]), Object::Integer(*mode));
            count(applied, Rewrite::WriteModeAgreed);
            changed = true;
        }
        // `doc/adr/1286`: the font names the embedded program where it named the program by name.
        if self.wants(Rewrite::ShippedCMapEmbedded)
            && let Some(at) = self
                .shipped_cmaps
                .and_then(|shipped| shipped.encodings.get(&id))
        {
            out.insert(Name::new(&b"Encoding"[..]), Object::Reference(*at));
            count(applied, Rewrite::ShippedCMapEmbedded);
            changed = true;
        }
        // `doc/adr/1285`: §8.10.4.1 makes the form carrying `Ref` the proxy a processor draws when
        // the imported page is not available, so the entry goes and the form stays.
        if self.wants(Rewrite::ReferenceXObjectProxied)
            && self
                .reference_xobjects
                .is_some_and(|references| references.at.contains(&id))
            && out.remove("Ref").is_some()
        {
            count(applied, Rewrite::ReferenceXObjectProxied);
            changed = true;
        }
        changed
    }

    /// Takes every annotation whose stated `/F` ISO 19005 forbids out of one page's `/Annots`.
    ///
    /// ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2's second sentence, by the same act
    /// the subtype rows are answered with and for the reason `doc/adr/1234` states: the clause
    /// offers nothing to write in place of the flags, and the other future — writing the ones it
    /// asks for — shows a mark on a page its producer kept it off.
    fn remove_the_hidden_annotations(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(hidden) = self.hidden_annotations.filter(|_| {
            self.wants(Rewrite::HiddenAnnotationRemoved)
                || self.wants(Rewrite::AnnotationFlagsByShape)
        }) else {
            return false;
        };
        self.take_out_of_the_page(
            out,
            applied,
            &hidden.at,
            if self.wants(Rewrite::AnnotationFlagsByShape) {
                Rewrite::AnnotationFlagsByShape
            } else {
                Rewrite::HiddenAnnotationRemoved
            },
        )
    }
}
