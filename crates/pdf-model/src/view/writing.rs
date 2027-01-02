//! The save: §7.5.6's incremental update built from the log a person's edits left, and the seven
//! `write_*` steps that feed it.
//!
//! The producer's bytes stay in the file. This module appends new objects and a new
//! cross-reference section, and reads the document it appends to without changing it.

use std::collections::{BTreeMap, BTreeSet};

use pdf_signature::signature::Operation;
use pdf_syntax::serialize::Unsigning;
use pdf_syntax::write::Prefix;
use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::fields::{field_name_of, named_field, state_name, toggles};
use super::markup::{FREE_TEXT_BASE_FONT, FREE_TEXT_FONT, is_free_text, is_text_note};
use super::{
    AnnotationView, Displayed, FieldValue, FilingHome, Property, SaveError, Saving, ViewState,
    Written,
};
use crate::attachment::filing::Entry;
use crate::inheritance::Ancestors;

mod found_pages;
mod page_order;
mod shipped_faces;
pub(super) mod template_widgets;
mod unheld;

/// What one of the writers under [`ViewState::save_with`] answered.
struct File {
    /// [`Written::bytes`].
    bytes: Vec<u8>,
    /// [`Written::onto`].
    onto: Option<Prefix>,
    /// [`Written::unsigned_copy`].
    unsigned: Option<Unsigning>,
}

impl File {
    /// A whole file, of which nothing else is to be said.
    fn whole(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            onto: None,
            unsigned: None,
        }
    }
}

impl ViewState {
    /// §7.5.6's incremental update for everything a person changed.
    ///
    /// The bytes of the *whole file*: the document as it was opened, unchanged, with an update
    /// appended. `CLAUDE.md` permits exactly this form of writing — the producer's bytes stay in
    /// the file, byte for byte, under what the person added — and the host writes them somewhere.
    ///
    /// # What is written
    ///
    /// One replacement object per field a value was typed into, carrying Table 226's `/V`, and
    /// §12.7.4.3's appearance stream for each of its widgets (`Update::write_appearance`). Every
    /// annotation a person added, with its page's `/Annots` extended
    /// (`ViewState::write_additions`); and every free text annotation of the file's **own** that
    /// a person retyped, with Table 166's `/Contents` and a replaced appearance
    /// (`ViewState::write_retypings`) — which is §7.5.6's second case, "objects that have been
    /// changed, replaced, or deleted", and the producer's own bytes are still in the file beneath
    /// it. Every field an import replaced and nobody typed into since, with the entries Table 249
    /// states and the appearance the value is drawn with (`ViewState::write_imported_values`);
    /// and every field §12.7.6.3's reset set back to a default its `/V` was not already
    /// (`ViewState::write_resets`).
    ///
    /// **Table 224's `/NeedAppearances` is written for what is left over, and the entry's own row
    /// states that condition** (§12.7.3):
    ///
    /// > A PDF writer shall include this key, with a value of true , if it has not provided
    /// > appearance streams for all visible widget annotations present in the document.
    ///
    /// So the flag goes in exactly where a widget's stream could not be produced, or could be
    /// produced only in part, and [`Written::unconstructed`] names every field that happened to:
    /// the entry says something is owed and the report says by whom. A document whose every
    /// changed widget got a stream is written without it, which is what the same row's NOTE
    /// expects of a file of this vintage — "Appearance streams are required in PDF 2.0 and later"
    /// — and the entry itself is deprecated in PDF 2.0.
    ///
    /// **Table 166's `/M` goes on every annotation this update writes, and only where a host has
    /// said what time it is.** The entry is "\[t]he date and time when the annotation was most
    /// recently modified"; `CLAUDE.md`'s rule 3 gives this crate no clock, and an instant invented
    /// here would be a claim about a machine nothing in this crate can see.
    /// [`ViewState::set_modification_time`] is where a host states one, and a host that states
    /// none writes the bytes this program wrote before it could be asked. ADR 1160.
    ///
    /// # What is deliberately **not** written
    ///
    /// A value typed into a Table 231 bit 14 password field, and [`Written::withheld`] names every
    /// field it happened to. §12.7.5.3's own words, under that bit:
    ///
    /// > NOTE To protect password confidentiality, it is imperative that PDF processors never
    /// > store the value of the text field in the PDF file if this flag is set.
    ///
    /// A NOTE is informative and this one is obeyed anyway, because the alternative is this program
    /// writing a person's password into a file in clear text (ADR 0247). **Neither half of the edit
    /// is written**, which is what keeps the file consistent with itself: the producer's `/V` and
    /// the producer's `/AP` stay as they were and go on agreeing, where writing the appearance
    /// without the value would leave a widget drawing something §12.7.2 says its `/V` should
    /// decide. What a person typed lives in this log until the document is closed and nowhere else.
    ///
    /// **A hybrid form's `datasets` packet, wherever a `/V` written above changed a field's
    /// value.** §K.2's first writer rule:
    ///
    /// > The XFA field values shall be consistent with the corresponding V entries of the PDF
    /// > field objects.
    ///
    /// So the packet's stream is replaced, with the data value each changed field binds holding
    /// what its `/V` now says and every other byte as the producer wrote it
    /// (`ViewState::write_xfa_data`, ADR 2396). [`Written::xfa_unkept`] names every changed field
    /// whose data value this could not find or write, with the reason, because the file then
    /// states two values for it.
    ///
    /// A §12.7.8.3.3 template page an import added, after the document's own pages, as the import
    /// shows it ([`ViewState::appended_pages`]): the page object, its node's `/Kids` and every
    /// `/Count` above it (ADR 6110). [`Written::appended_without`] names what such a page was
    /// written without — a template's annotations, among them its widgets — and
    /// [`Written::unwritten_pages`] counts a page the tree gave no place to.
    ///
    /// **A save with nothing to write appends nothing**: §7.5.4 has an `xref` line followed by
    /// "one or more cross-reference subsections", so the bytes are the file as opened and
    /// [`Written::unchanged`] says so (ADR 4021).
    ///
    /// # Errors
    ///
    /// [`SaveError::Update`], which names every document this refuses: one whose
    /// cross-reference table was rebuilt by scanning, one whose own encryption cannot be applied
    /// to what is written, and one whose trailer is missing what §7.5.5 requires. An *encrypted*
    /// document is no longer among them: §7.6.2's ciphers run on the way out, so the `/V` this
    /// writes reaches the file in the form the document's own key expects. And
    /// [`SaveError::Unplaced`], where a page an import added has no place in the file's tree, and
    /// [`SaveError::Unheld`], where a mark of this state's would not be in the file.
    pub fn save(&self, document: &Document) -> Result<Written, SaveError> {
        let standing = self.document_with_supplement(document);
        let document = standing.as_ref().unwrap_or(document);
        self.write_edits(document, |replacements, freed, additions| {
            pdf_syntax::write::incremental_update_extending(
                document,
                replacements,
                freed,
                additions,
            )
            .map(File::whole)
            .map_err(SaveError::Update)
        })
    }

    /// [`Self::save`], or the same edits written as a whole copy of the document encrypted
    /// afresh under its own security handler ([`pdf_syntax::write::fresh_copy`], ADR 4219), or at
    /// revision 6 under passwords the person saving typed (ADR 4331).
    ///
    /// The copy is what ADR 4172's refusal offers: a file keyed on no `/ID` takes no §7.5.6
    /// update ([`SaveError::offers_fresh_copy`]), and a whole copy states a new identifier and
    /// derives the key anew from it. The producer's bytes are not under the copy's objects, as
    /// they are under an update's, so this is asked for by the person saving and never chosen
    /// here. Everything [`Written`] reports of an update it reports of the copy, and
    /// [`Written::unsigned_copy`] and [`Written::page_tree`] besides.
    ///
    /// **A copy holds every page this state shows and every edit, or there is none**: an update
    /// follows the producer's objects, and a copy holds only what its catalog leads to. So the
    /// pages of a file whose tree leads to none get one (ADR 10326), and what is still not reached
    /// is [`SaveError::Lacking`], which names it (ADR 10327).
    ///
    /// # Errors
    ///
    /// [`SaveError`]: the update's refusals, or the copy's.
    pub fn save_with(&self, document: &Document, saving: Saving<'_>) -> Result<Written, SaveError> {
        let standing = self.document_with_supplement(document);
        let document = standing.as_ref().unwrap_or(document);
        match saving {
            Saving::Incremental => self.save(document),
            Saving::Section => self.write_edits(document, |replacements, freed, additions| {
                pdf_syntax::write::update_section(document, replacements, freed, additions)
                    .map(|update| File {
                        onto: Some(update.prefix),
                        ..File::whole(update.section)
                    })
                    .map_err(SaveError::Update)
            }),
            Saving::FreshCopy {
                encryption,
                entropy,
            } => self.write_copy(document, encryption, entropy),
        }
    }

    /// The objects a save would write, in `document`'s numbering, with what the file's trailer has to
    /// name beside them, and no file: for a writer that has more to change than this state does and
    /// makes one file of both (ADR 11329). An object the save would free is §7.3.10's null here.
    ///
    /// # Errors
    ///
    /// [`SaveError::Unplaced`] and [`SaveError::Unheld`], as [`Self::save`].
    pub fn changed_objects(
        &self,
        document: &Document,
    ) -> Result<(BTreeMap<ObjectId, Object>, Dictionary), SaveError> {
        let mut changed = BTreeMap::new();
        let mut named = Dictionary::new();
        self.write_edits(document, |replacements, freed, additions| {
            named.clone_from(additions);
            changed.clone_from(replacements);
            changed.extend(freed.iter().map(|id| (*id, Object::Null)));
            Ok(File::whole(Vec::new()))
        })?;
        Ok((changed, named))
    }

    /// [`Self::save_with`]'s whole copy.
    fn write_copy(
        &self,
        document: &Document,
        encryption: pdf_syntax::write::CopyEncryption<'_>,
        entropy: &mut dyn pdf_syntax::Entropy,
    ) -> Result<Written, SaveError> {
        use pdf_syntax::write::FreshCopyError;

        let rooted = found_pages::rooted(self, document);
        let document = rooted.as_ref().map_or(document, |rooted| &rooted.document);
        let catalog = rooted.as_ref().and_then(|rooted| rooted.catalog);
        let held = self.held_by_a_copy(document);
        let mut written = self.write_edits(document, |replacements, freed, additions| {
            let mut additions = additions.clone();
            if let Some(catalog) = catalog {
                additions.insert(Name::new(&b"Root"[..]), Object::Reference(catalog));
            }
            pdf_syntax::write::fresh_copy(
                document,
                replacements,
                freed,
                &held,
                &additions,
                encryption,
                entropy,
            )
            .map(|copy| File {
                unsigned: Some(copy.unsigning),
                ..File::whole(copy.bytes)
            })
            .map_err(|error| match error {
                FreshCopyError::Unreached { objects } => SaveError::Lacking {
                    what: self.shown_as(document, &objects),
                },
                other => SaveError::FreshCopy(other),
            })
        })?;
        if written.unwritten_pages > 0 {
            return Err(SaveError::Lacking {
                what: vec![format!(
                    "{} page(s) the imported form data added",
                    written.unwritten_pages
                )],
            });
        }
        written.unchanged = false;
        written.page_tree = rooted.map(|rooted| rooted.written);
        Ok(written)
    }

    /// How many of the pages added to the document are still open.
    fn added_pages_open(&self) -> usize {
        let added = 0..self.pages.appended.len();
        match &self.pages.order {
            Some(order) => added
                .filter(|offset| order.holds(crate::page_order::PageSource::Added(*offset)))
                .count(),
            None => added.len(),
        }
    }

    /// The objects a copy is to hold whether an edit replaces them or not: every page shown, every
    /// annotation added to one of them and every file attached.
    fn held_by_a_copy(&self, document: &Document) -> Vec<ObjectId> {
        let pages = self.pages_of(document).every();
        let gone = self.pages_taken_out(document);
        pages
            .into_iter()
            .flatten()
            .filter_map(|page| page.id)
            .chain(
                self.added
                    .iter()
                    .filter(|added| !gone.contains(&added.page))
                    .map(|added| added.id),
            )
            .chain(self.filed.iter().map(|filed| filed.specification))
            .collect()
    }

    /// `objects` as a person knows them, each once: a page by its number, a field by its name, an
    /// annotation and a file by what they are, and anything else as the object it is.
    fn shown_as(&self, document: &Document, objects: &[ObjectId]) -> Vec<String> {
        let indices = self.pages_of(document).indices();
        let page = |id: &ObjectId| {
            crate::page::index_in(document, &indices, *id).map(|index| index.saturating_add(1))
        };
        let subtype = |dict: &Dictionary| {
            dict.get("Subtype")
                .and_then(Object::as_name)
                .map(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
        };
        let mut said = Vec::new();
        for id in objects {
            let one = if let Some(number) = page(id) {
                format!("page {number}")
            } else if let Some(added) = self.added.iter().find(|added| added.id == *id) {
                let kind = subtype(&added.dict).unwrap_or_default();
                match page(&added.page) {
                    Some(number) => format!("the {kind} annotation added to page {number}"),
                    None => format!("the {kind} annotation added here"),
                }
            } else if let Some(filed) = self.filed.iter().find(|filed| filed.specification == *id) {
                format!("the attached file {:?}", filed.filing.name)
            } else if super::field_of_widget(document, *id).is_some() {
                format!("the field {}", field_name_of(document, *id))
            } else {
                format!("the change to object {} {}", id.number, id.generation)
            };
            if !said.contains(&one) {
                said.push(one);
            }
        }
        said
    }

    /// What a person typed or chose, written as each field's `/V` and drawn on its widget; a
    /// value the field may not store is named into `withheld` instead.
    fn write_typed_values(
        &self,
        document: &Document,
        update: &mut Update,
        withheld: &mut Vec<String>,
    ) {
        for (widget, entered) in &*self.edited {
            let widget = *widget;
            let Some(dict) = document.value_of(widget).as_dict().cloned() else {
                continue;
            };
            let value = entered.as_field_value(self.imported_flags(widget));
            // Table 231 bit 14's NOTE, above. The same reading that makes `field_value` answer
            // with bullets is what decides it, so a field whose value a host is not allowed to
            // read back is a field whose value this does not store — one predicate, not two.
            if crate::appearance::field_text_value(document, &dict, value)
                .is_some_and(|shown| shown.obscured)
            {
                withheld.push(field_name_of(document, widget));
                continue;
            }
            // §12.7.4.1's `/V` is inheritable, so the field that *holds* the value may be an
            // ancestor of the widget — and writing it onto the widget would leave the ancestor's
            // stale value inherited by the field's other widgets. The value goes where the
            // document already keeps one, or on the widget where the document keeps none.
            let (id, mut field) = holder(document, widget, dict.clone());
            let toggling = toggles(document, &dict);
            match entered.value.as_ref() {
                // §12.7.5.2.3 and §12.7.5.2.4 make a check box's and a radio button's `/V` a *name*:
                // the edit carries the appearance-state name as text, and it is written as the
                // name it is.
                Some(object) if toggling => {
                    field.insert(Name::new(&b"V"[..]), state_name(object));
                }
                // Already the object §12.7.5.4 and §12.7.5.3 say `/V` is — a string, or an array
                // of strings for several selected items — because `set_field` resolved it against
                // the field's own `/Opt`. Encoding it a second time here is how the file and the
                // appearance would come to disagree.
                Some(object) => {
                    field.insert(Name::new(&b"V"[..]), object.clone());
                }
                // §12.7.6.3's own words for a value that is gone: "its V entry shall be removed".
                None => {
                    field.remove("V");
                }
            }
            // Table 231 bit 26's `/RV`, beside the `/V` it specifies (ADR 1635).
            crate::rich_text::write_beside(document, &dict, entered.value.as_ref(), &mut field);
            state_the_options_chosen(&mut field, entered.indices.as_deref());
            update.put(id, Object::Dictionary(field));
            update.write_appearance(
                document,
                widget,
                &dict,
                value,
                self.displayed(widget),
                self.scripted(widget),
            );
            self.speak_typed_value(document, widget, &dict, update);
            if toggling {
                update.write_state(document, widget, &dict, value, entered.value.as_ref());
            }
            // Table 166's `/M` is the *annotation's*, so it goes on the widget rather than on
            // whichever ancestor §12.7.4.1 keeps the value on.
            update.stamp_annotation(widget);
        }
    }

    /// Everything a person changed, gathered into one set of replacements and freed objects and
    /// handed to `write`, with what the file's own trailer has to name beside them.
    fn write_edits(
        &self,
        document: &Document,
        write: impl FnOnce(
            &BTreeMap<ObjectId, Object>,
            &[ObjectId],
            &Dictionary,
        ) -> Result<File, SaveError>,
    ) -> Result<Written, SaveError> {
        let mut update = Update::beside(document, self.next_number(document), self.modified);
        let mut withheld = Vec::new();
        let (unfiled, left) = self.write_filings(document, &mut update);
        let mut freed = Vec::new();
        let (mut unappeared, pages_in_part) = self.write_additions(document, &mut update);
        self.write_imported_appearances(document, &mut update);
        unappeared.extend(self.write_retypings(document, &mut update));
        self.write_typed_values(document, &mut update, &mut withheld);
        let (pages_written, appended_without) =
            self.write_logs(document, &mut update, &mut withheld);
        // After every `write_*` above, because each of them can write a `/V`, and §K.2's rule
        // is about the value the file ends up stating (ADR 2396).
        let (xfa_unkept, xfa_invalid) = Self::write_xfa_data(document, &mut update);
        // Last of the annotation writers, so that a move translates whatever a retyping wrote and
        // nothing written above survives for an object this frees.
        let structure_unsearched = self.write_rearrangements(document, &mut update, &mut freed);
        // After every writer that changes a page, and before what asks which objects are still named.
        let ordered = self.write_page_order(document, &mut update, &mut freed);
        // After every writer that takes something out, so that a file only a deleted annotation
        // still named goes with it.
        let still_reached = let_go_of(document, &update, (&unfiled, &left), &mut freed);
        // Table 224's flag is written only for what this program could not write itself. §12.7.2
        // states what setting it admits — "[i]f such an object defines an appearance stream, the
        // appearance shall be consistent with the object's current value as a field" — so a
        // document whose every changed widget got a new stream is one where that obligation is
        // *kept*, and asking the next reader to redo the work would be saying otherwise.
        if !update.owed.is_empty() {
            update.owe_appearances(document);
        }
        let additions = self
            .write_information(document, &mut update)
            .map_err(SaveError::Information)?;
        if !update.is_empty()
            && let Some((id, catalog)) = withdrawn_usage_rights(
                document,
                &update,
                &self.operations(document),
                self.pages.order.is_some(),
            )
        {
            update.put(id, Object::Dictionary(catalog));
        }
        let unconstructed = fields_owed(document, &update);
        let accessibility = Self::settle_claim(document, &mut update);
        let file = write(&update.replacements, &freed, &additions)?;
        // A tree that leads to no page has no place for one more, and a copy, which states a tree
        // over the pages found (ADR 10326), has.
        let unplaced = self.added_pages_open().saturating_sub(pages_written);
        if !ordered {
            return Err(SaveError::Unplaced {
                pages: self.pages_of(document).len(),
            });
        }
        if unplaced > 0
            && crate::page::Pages::new(document)
                .found_by_scanning()
                .is_some()
        {
            return Err(SaveError::Unplaced { pages: unplaced });
        }
        // After the writer's own refusals, one of which has a copy to offer in its place.
        let what = self.unheld(document, &update);
        if !what.is_empty() {
            return Err(SaveError::Unheld { what });
        }
        withheld.sort_unstable();
        withheld.dedup();
        Ok(Written {
            bytes: file.bytes,
            onto: file.onto,
            withheld,
            unappeared,
            unconstructed,
            still_reached,
            unwritten_pages: unplaced,
            appended_without,
            xfa_unkept,
            xfa_invalid,
            unchanged: update.replacements.is_empty() && freed.is_empty(),
            unsigned_copy: file.unsigned,
            page_tree: None,
            pages_in_part,
            accessibility,
            structure_unsearched,
        })
    }

    /// Writes §K.2's consistency: the data value of every field whose value the update changed;
    /// and runs the form's null tests where it asks for its validations before a save.
    ///
    /// A field changed is one whose inherited `/V` (§12.7.4.1) reads differently through the
    /// update than through the file, so whichever `write_*` step wrote it — a typed value, a
    /// reset, an import, a script — is kept, and a field nothing changed is not touched. The
    /// packet is read only where the document states an XFA resource, so a save of any other
    /// document costs one catalog lookup.
    ///
    /// A form XFA 3.3 does not call XFAF — Table 29's `/NeedsRendering`, or page 333's test on
    /// its template (ADR 2380) — is the dynamic half's, which waits on Q639, and its fields are
    /// named rather than half-written (trap 5), and its validations are not run.
    ///
    /// The second half of the answer is [`Written::xfa_invalid`]: XFA 3.3 page 1340's `preSave`
    /// makes a save a moment the form's validations run at, and its null test is of every field
    /// the form holds, by the value the save leaves in its `/V` (ADR 2450).
    fn write_xfa_data(
        document: &Document,
        update: &mut Update,
    ) -> (Vec<(String, String)>, Vec<Vec<String>>) {
        let Some(stated) = crate::xfa::stated(document).filter(|stated| stated.resource) else {
            return (Vec::new(), Vec::new());
        };
        let mut unkept = Vec::new();
        let mut changes = Vec::new();
        let mut fields = Vec::new();
        for (name, widgets) in super::widgets_by_field_name(document) {
            let Some(&widget) = widgets.first() else {
                continue;
            };
            let after = inherited_value(document, Some(update), widget);
            let edited = inherited_value(document, None, widget) != after;
            let change = xfa_change(document, update, &widgets, &after);
            if change.is_none() && !edited {
                continue;
            }
            // XFA's datasets name a field by its text.
            let name = name.to_string();
            if let Some(change) = &change {
                fields.push((name.clone(), change.clone()));
            }
            if !edited {
                continue;
            }
            match change {
                Some(change) => changes.push((name, change)),
                None => unkept.push((name, "its /V is of a type no XFA field holds".to_owned())),
            }
        }
        let refuse_all = |reason: String, unkept: &mut Vec<(String, String)>| {
            unkept.extend(
                changes
                    .iter()
                    .map(|(name, _)| (name.clone(), reason.clone())),
            );
        };
        if stated.needs_rendering {
            refuse_all(
                "the document asks to be regenerated when opened (Table 29's /NeedsRendering), \
                 so its XFA form is a dynamic one"
                    .to_owned(),
                &mut unkept,
            );
            return (unkept, Vec::new());
        }
        let resource = match crate::xfa::Resource::read(document) {
            Some(Ok(resource)) => resource,
            Some(Err(error)) => {
                refuse_all(error.to_string(), &mut unkept);
                return (unkept, Vec::new());
            }
            None => return (unkept, Vec::new()),
        };
        if let Some(why) = resource.template.dynamic() {
            refuse_all(format!("its XFA form is a dynamic one: {why}"), &mut unkept);
            return (unkept, Vec::new());
        }
        if !changes.is_empty() {
            let kept = resource.datasets.keep(
                &resource.template,
                (&resource.locales, &resource.config),
                &changes,
            );
            if let Some(text) = kept.text
                && let Err(why) = update.state_datasets(document, &resource, text.into_bytes())
            {
                changes.retain(|(name, _)| kept.unkept.iter().all(|(named, _)| named != name));
                unkept.extend(changes.into_iter().map(|(name, _)| (name, why.to_owned())));
            }
            unkept.extend(kept.unkept);
        }
        (unkept, resource.before_save(&fields))
    }

    /// ISO 14289's claim, settled once for this save (ADR 4346), from what
    /// [`Self::write_additions`] could not show keeps it: an annotation it could not file into the
    /// structure tree, or one a person left without `/Contents` (ADR 4358).
    ///
    /// The fonts the claim's appearances share are written first (ADR 9530): every appearance is
    /// built by now, and the settlement reads them.
    fn settle_claim(document: &Document, update: &mut Update) -> crate::pdfua::Settlement {
        update.write_shipped_fonts();
        let because = std::mem::take(&mut update.unshown);
        crate::pdfua::settle_update(document, &because, &mut update.replacements)
    }

    /// Table 258's operations a save of this log carries out beside filling in and saving.
    ///
    /// Of its `/Annots`: `Create` where a person added an annotation, or a page added holds one that
    /// is no field's widget; and `Modify` where one retyped or moved an annotation the file states,
    /// an import replaced the primary of its group, or a script rewrote one ([`Self::write_scripted_annotations`]).
    ///
    /// Of its `/Form`: `SpawnTemplate` where an import added a page, which "\[p]ermits new pages to
    /// be instantiated from named page templates", and `Add` where a page added holds a widget,
    /// which is then of a field the saved form did not have: "\[p]ermits the user to add form
    /// fields to the document" (ADR 10230).
    ///
    /// For [`withdrawn_usage_rights`] to ask of a usage rights signature.
    fn operations(&self, document: &Document) -> Vec<Operation> {
        let mut operations = Vec::new();
        if !self.added.is_empty() {
            operations.push(Operation::AnnotationCreated);
        }
        if !self.retyped.is_empty()
            || !self.moved.is_empty()
            || !self.regrouped.is_empty()
            || !self.recoloured.is_empty()
            || self.scripts_modify_annotations()
        {
            operations.push(Operation::AnnotationModified);
        }
        if !self.removed.is_empty() {
            operations.push(Operation::AnnotationDeleted);
        }
        if !self.appended_pages().is_empty() {
            use template_widgets::is_a_widget;

            operations.push(Operation::PageTemplateSpawned);
            let pages = self.pages_of(document);
            let own = pages.len().saturating_sub(self.appended_pages().len());
            for page in (own..pages.len()).filter_map(|index| pages.get(index)) {
                let listed = crate::annotation::page_annots(document, &page.dict);
                for annotation in listed.as_array().into_iter().flatten() {
                    let annotation = document.resolve(annotation);
                    let Some(dict) = annotation.as_dict() else {
                        continue;
                    };
                    operations.push(if is_a_widget(document, dict) {
                        Operation::FormFieldAdded
                    } else {
                        Operation::AnnotationCreated
                    });
                }
            }
        }
        operations
    }

    /// Writes §12.7.6.3's reset onto the fields it reached and nothing has replaced since.
    ///
    /// > Upon invocation of a reset-form action, an interactive PDF processor shall reset selected
    /// > interactive form fields to their default values; that is, it shall set the value of the V
    /// > entry in the field dictionary to that of the DV entry … If no default value is defined for
    /// > a field, its V entry shall be removed.
    ///
    /// The log holds the reset and a save is where the sentence reaches the file, so a document
    /// saved after one opens again showing the defaults the viewer showed (ADR 1796). The value goes
    /// where [`holder`] finds the document keeping one, with the appearance it is drawn with, as a
    /// typed value's does. A field whose `/V` already is its `/DV` is not written: the reset changed
    /// nothing there, and a save that rewrote every field of a form reset whole would be a file
    /// stating changes nobody made. Table 234's `/I` goes, as it goes for a typed value, because it
    /// describes the value the reset replaced.
    fn write_resets(&self, document: &Document, update: &mut Update) {
        // The ancestors whose inherited `/V` a reset removes, and the fields this pass writes.
        let mut cleared = BTreeMap::new();
        let mut written = BTreeSet::new();
        for widget in &*self.reset {
            let widget = *widget;
            // [`Self::forget_statements`] keeps the four statements disjoint; a later one is
            // written by its own pass.
            if self.edited.contains_key(&widget) || self.imported.contains_key(&widget) {
                continue;
            }
            let Some(dict) = document.value_of(widget).as_dict().cloned() else {
                continue;
            };
            let stored = crate::appearance::Field::read(document, &dict, FieldValue::Stored).value;
            let default =
                crate::appearance::Field::read(document, &dict, FieldValue::Default).value;
            if stored == default {
                continue;
            }
            let (id, mut field) = holder(document, widget, dict.clone());
            let toggling = toggles(document, &dict);
            match default.as_ref() {
                Some(object) if toggling => {
                    field.insert(Name::new(&b"V"[..]), state_name(object));
                }
                Some(object) => {
                    field.insert(Name::new(&b"V"[..]), object.clone());
                }
                // The field states no `/V` of its own, so the value it shows is a nonterminal
                // ancestor's, and removing that entry is the only removal the sentence can mean.
                // The ancestor's other fields inherit it too, so it is removed once the pass
                // knows which of them it reached ([`Self::keep_inherited`]).
                None if document.get_key(&field, "V").is_null() => {
                    if let Some((owner, stated)) = value_owner(document, id, field.clone()) {
                        cleared.entry(owner).or_insert(stated);
                    }
                }
                None => {
                    field.remove("V");
                }
            }
            crate::rich_text::write_beside(document, &dict, default.as_ref(), &mut field);
            field.remove("I");
            update.put(id, Object::Dictionary(field));
            written.insert(id);
            update.write_appearance(
                document,
                widget,
                &dict,
                FieldValue::Default,
                self.displayed(widget),
                self.scripted(widget),
            );
            if toggling {
                update.write_state(
                    document,
                    widget,
                    &dict,
                    FieldValue::Default,
                    default.as_ref(),
                );
            }
            update.stamp_annotation(widget);
        }
        for (owner, stated) in cleared {
            let mut stated = update.current(owner).unwrap_or(stated);
            self.keep_inherited(document, update, &stated, &written);
            stated.remove("V");
            update.put(owner, Object::Dictionary(stated));
        }
    }

    /// Writes an ancestor's `/V` onto each field below it that inherits it and that a reset of
    /// another field is about to take it from.
    ///
    /// §12.7.6.3 resets "selected interactive form fields", and §12.7.4.1 makes a nonterminal
    /// field's `/V` the value of every terminal field below it that states none. Removing it for
    /// the one field a reset reached would remove it for siblings the action did not select, so
    /// each of those keeps the value it showed, stated on itself — the value the file already gave
    /// it, moved one dictionary down, rather than one this program chose. A field this pass wrote,
    /// or a later pass writes a value of its own onto, is left to that write.
    fn keep_inherited(
        &self,
        document: &Document,
        update: &mut Update,
        owner: &Dictionary,
        written: &BTreeSet<ObjectId>,
    ) {
        let value = document.get_key(owner, "V").clone();
        let restated: BTreeSet<ObjectId> = self
            .edited
            .keys()
            .chain(self.imported.keys())
            .filter(|widget| self.writes_its_own_value(document, **widget))
            .filter_map(|widget| {
                let dict = document.value_of(*widget).as_dict().cloned()?;
                Some(holder(document, *widget, dict).0)
            })
            .collect();
        for field in inheriting_fields(document, owner) {
            if written.contains(&field) || restated.contains(&field) {
                continue;
            }
            if let Some(mut current) = update.current(field) {
                current.insert(Name::new(&b"V"[..]), value.clone());
                update.put(field, Object::Dictionary(current));
            }
        }
    }

    /// Whether a later pass writes a `/V` onto the field holding `widget`'s value: a typed value,
    /// or an import that stated one, either of them not withheld as a password's.
    ///
    /// [`Self::keep_inherited`] leaves such a field to that write. An import that stated no value
    /// writes none (ADR 3965), and a withheld value is not written, so neither restates the field:
    /// removing the ancestor's `/V` without moving it down would leave the field reading nothing
    /// where the view showed the inherited value (§12.7.4.1; ADR 8181).
    fn writes_its_own_value(&self, document: &Document, widget: ObjectId) -> bool {
        let Some(dict) = document.value_of(widget).as_dict().cloned() else {
            return false;
        };
        let value = if let Some(entered) = self.edited.get(&widget) {
            entered.as_field_value(self.imported_flags(widget))
        } else if let Some(import) = self.imported.get(&widget)
            && import.value.is_some()
        {
            FieldValue::Imported {
                value: import.value.as_ref(),
                flags: import.field_flags,
                rich: import.rich_value.as_deref(),
            }
        } else {
            return false;
        };
        !crate::appearance::field_text_value(document, &dict, value)
            .is_some_and(|shown| shown.obscured)
    }

    /// Writes §12.7.8's imported values onto the fields that took them: Table 249's `/V`, `/RV`,
    /// `/Ff` and `/F`, and the appearance the value is drawn with.
    ///
    /// §12.7.8.3.2's one sentence is the rule — "importing a field causes the values of the
    /// entries in the FDF field dictionary to replace those of the corresponding entries in the
    /// field with the same fully qualified name in the target document" — and a save is where the
    /// replacement reaches the file. The values are the FDF producer's, carried unreinterpreted
    /// under the keys that file named, which is `CLAUDE.md`'s provenance test passed the way
    /// [`Self::write_imported_appearances`] passes it; and a save that wrote the imported `/AP`
    /// and left the old `/V` beside it would write a widget whose value and appearance §12.7.2
    /// says must agree and do not (ADR 1661).
    ///
    /// The entries are the ones [`crate::forms_data::Import`] holds, each written where the
    /// file reads it: the value on the dictionary [`holder`] finds, as a typed value is; Table
    /// 249's `/RV` beside it where the FDF field states one, and the target's own standing where
    /// it states none (ADR 1648); `/Ff` on the field §12.7.4.2 names, as Table 249 says, "the
    /// form's corresponding field dictionary"; `/F` on the widget. Table 234's `/I` goes, as it
    /// goes for a typed value: an index left beside a value it does not describe is a file
    /// contradicting itself. The value of a field a person typed into is written by the edits
    /// above and not here — the later statement stands — and an import that stated no value
    /// writes none (ADR 3965); the flags are written either way. A password field's value is
    /// withheld by the same predicate.
    fn write_imported_values(
        &self,
        document: &Document,
        update: &mut Update,
        withheld: &mut Vec<String>,
    ) {
        for (widget, import) in &*self.imported {
            let widget = *widget;
            let Some(dict) = document.value_of(widget).as_dict().cloned() else {
                continue;
            };
            // A person's entry after the import is written by the edits above, and an import
            // that stated no value left the field's own: in both the import's other entries are
            // still its own to write (ADR 3965).
            let states_the_value = import.value.is_some() && !self.edited.contains_key(&widget);
            let value = FieldValue::Imported {
                value: import.value.as_ref(),
                flags: import.field_flags,
                rich: import.rich_value.as_deref(),
            };
            if states_the_value {
                if crate::appearance::field_text_value(document, &dict, value)
                    .is_some_and(|shown| shown.obscured)
                {
                    withheld.push(field_name_of(document, widget));
                    continue;
                }
                let (into, _) = holder(document, widget, dict.clone());
                Self::write_imported_value(document, update, into, &dict, import);
            }
            if !import.field_flags.is_unchanged() {
                let stated = crate::appearance::Field::read(document, &dict, FieldValue::Stored);
                let named = named_field(document, widget);
                if let Some(mut current) = update.current(named) {
                    current.insert(
                        Name::new(&b"Ff"[..]),
                        Object::Integer(import.field_flags.applied_to(stated.flags)),
                    );
                    update.put(named, Object::Dictionary(current));
                }
            }
            if !import.annotation_flags.is_unchanged()
                && let Some(mut current) = update.current(widget)
            {
                let stated = document.integer_key(&current, "F").unwrap_or(0);
                current.insert(
                    Name::new(&b"F"[..]),
                    Object::Integer(import.annotation_flags.applied_to(stated)),
                );
                update.put(widget, Object::Dictionary(current));
            }
            if states_the_value {
                // An imported `/AP` is the FDF producer's own appearance and was written as it
                // came; one constructed here would replace it with this program's reading of the
                // value.
                if import.appearance.is_none() {
                    update.write_appearance(
                        document,
                        widget,
                        &dict,
                        value,
                        self.displayed(widget),
                        self.scripted(widget),
                    );
                }
                if toggles(document, &dict) {
                    update.write_state(document, widget, &dict, value, import.value.as_ref());
                }
            }
            update.stamp_annotation(widget);
        }
    }

    /// One import's `/V` and `/RV`, on `id` — the dictionary [`holder`] finds above the widget
    /// `dict`, or its copy on an appended page (ADR 6205) — with Table 234's `/I` removed beside
    /// the new value.
    fn write_imported_value(
        document: &Document,
        update: &mut Update,
        id: ObjectId,
        dict: &Dictionary,
        import: &crate::forms_data::Import,
    ) {
        let Some(mut field) = update.current(id) else {
            return;
        };
        match import.value.as_ref() {
            // A `null` is a value that is none, which a reset with no `/DV` leaves the field
            // with (§12.7.6.3, §7.3.9); an import that stated none is not written here at all.
            None | Some(Object::Null) => {
                field.remove("V");
            }
            Some(object) if toggles(document, dict) => {
                field.insert(Name::new(&b"V"[..]), state_name(object));
            }
            Some(object) => {
                field.insert(Name::new(&b"V"[..]), object.clone());
            }
        }
        if let Some(rich) = import.rich_value.as_deref() {
            field.insert(
                Name::new(&b"RV"[..]),
                Object::String(pdf_syntax::text_string::encode_text_string(rich).into()),
            );
        }
        field.remove("I");
        update.put(id, Object::Dictionary(field));
    }

    /// Writes what scripts set on each widget's field as the entries the standard draws a widget
    /// from: `/MK` and `/BS` on the widget, `/DA`, `/Q`, `/MaxLen` and `/Ff` on the field that
    /// holds them, and the appearance constructed from them (ADR 1617).
    ///
    /// **After the values**, and through `Update::current`, because a widget a person also typed
    /// into has had its field rewritten above, and this adds to that rewrite rather than replacing
    /// it. The field's entries go on the nearest dictionary of the widget's chain that states a
    /// `/T` — the field §12.7.4.2 names, which is the one the script named — so its other widgets
    /// inherit them as they inherited what they replace. A widget no one typed into gets its
    /// appearance written here; one a person typed into got it above, from the same properties.
    ///
    /// **A member a script set on one widget of several writes no field entry** (ADR 1664): `/DA`
    /// and `/Q` are the field's, and its other widgets would inherit the one widget's colour or
    /// alignment from them. That widget's saved appearance carries what was set.
    fn write_scripted(&self, document: &Document, update: &mut Update) {
        for (widget, properties) in &self.scripting.drawn {
            let widget = *widget;
            let Some(original) = document.value_of(widget).as_dict().cloned() else {
                continue;
            };
            let mut entries = crate::appearance::scripted_entries(document, &original, properties);
            let whole_field: Vec<Property> = properties
                .iter()
                .filter(|property| {
                    !self
                        .scripting
                        .one_widget
                        .contains(&(widget, property.member()))
                })
                .cloned()
                .collect();
            if whole_field.len() < properties.len() {
                entries.field =
                    crate::appearance::scripted_entries(document, &original, &whole_field).field;
            }
            if !entries.widget.is_empty()
                && let Some(mut current) = update.current(widget)
            {
                for (key, value) in entries.widget {
                    current.insert(key, value);
                }
                update.put(widget, Object::Dictionary(current));
            }
            if !entries.field.is_empty() {
                let field = named_field(document, widget);
                if let Some(mut current) = update.current(field) {
                    for (key, value) in entries.field {
                        current.insert(key, value);
                    }
                    update.put(field, Object::Dictionary(current));
                }
            }
            if !self.edited.contains_key(&widget) {
                let view = self.annotation(widget);
                update.write_appearance(
                    document,
                    widget,
                    &original,
                    view.value,
                    view.displayed,
                    view.scripted,
                );
            }
            update.stamp_annotation(widget);
        }
    }

    /// Writes every file a person attached and takes every detached entry out of the tree.
    ///
    /// Three objects per file attached to the document — §7.11.4's stream, §7.11.3's
    /// specification and the tree that names them — and two per file attached to a page, whose
    /// annotation [`Self::write_additions`] writes with the rest. The tree is rewritten once,
    /// holding the document's entries less the detached ones plus the attached ones. The answer is
    /// the entries taken out and those left, for [`let_go_of`] to ask what becomes of the files.
    ///
    /// The tree read here is whole: [`Self::attach`] and [`Self::detach`] refuse to edit one
    /// that was read only as far as a bound (ADR 9894).
    ///
    /// **First in the update, and through `Update::current`**, because the catalog is a holder
    /// this may rewrite and [`withdrawn_usage_rights`] may rewrite it after: two rewrites of one
    /// object compose only if the second reads the first.
    fn write_filings(&self, document: &Document, update: &mut Update) -> (Vec<Entry>, Vec<Entry>) {
        use crate::attachment::filing;

        for filed in &self.filed {
            update.put(
                filed.stream,
                filing::embedded_file_stream(
                    &filed.filing.bytes,
                    filed.filing.media_type.as_deref(),
                    None,
                ),
            );
            update.put(
                filed.specification,
                match filed.filing.home {
                    FilingHome::Document => filing::file_specification(
                        &filed.key,
                        filed.stream,
                        Some(filing::tree_description(
                            filed.filing.description.as_deref(),
                            &filed.filing.name,
                        )),
                    ),
                    // The annotation references it, so ISO 14289-2 section 8.9.2.4.10 asks for its
                    // `/AFRelationship` (ADR 4821).
                    FilingHome::Page { .. } => filing::annotated_file_specification(
                        &filed.key,
                        filed.stream,
                        filed.filing.description.as_deref(),
                    ),
                },
            );
        }
        let tree_changes = self
            .filed
            .iter()
            .any(|filed| matches!(filed.filing.home, FilingHome::Document));
        if !tree_changes && self.unfiled.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let (Ok(catalog), Some(root_id)) = (
            document.catalog(),
            document
                .trailer()
                .get("Root")
                .and_then(Object::as_reference),
        ) else {
            // A document with no catalog or no `/Root` is one `incremental_update` refuses by
            // name, so nothing is lost by writing no tree for it.
            return (Vec::new(), Vec::new());
        };
        let catalog = update.current(root_id).unwrap_or(catalog);
        let tree = filing::Tree::read(document, &catalog, &|id| update.stated(id));
        let (unfiled, left) = filing::split(tree.entries, &self.unfiled);
        let mut entries = left.clone();
        for filed in &self.filed {
            if matches!(filed.filing.home, FilingHome::Document) {
                entries.push((filed.key.clone(), Object::Reference(filed.specification)));
            }
        }
        let tree_id = update.allocate();
        update.put(tree_id, filing::tree_root(entries));
        let (root_id, _) = update.place_of(root_id);
        filing::point_holder_at_tree(
            &mut update.replacements,
            tree_id,
            filing::Holder {
                catalog,
                root_id,
                names_entry: tree.names_entry,
                names_dict: tree.names_dict,
                tree_entry: tree.tree_entry,
            },
        );
        (unfiled, left)
    }

    /// Writes every free text annotation and text note of the file's own that a person retyped.
    ///
    /// Two entries of one object, and the second is what keeps the file consistent with itself.
    /// Table 166's `/Contents` is what the person typed; Table 166's `/AP` is **replaced** with the
    /// appearance this program draws for that text, because §12.5.6.6's Table 177 makes the file's
    /// own `/AP` decisive in its `/DA` row — Issue #42 (published on pdf-issues.pdfa.org, ISO
    /// approved) strikes `, if present,` and the row reads *The annotation dictionary's AP entry
    /// shall take precedence over the DA entry* — so a stream left as it was would be the file's
    /// own instruction to go on showing the producer's text under the person's `/Contents`.
    /// §12.5.6.6 sends this subtype's appearance to
    /// §12.7.4.3 to be *generated* from these entries, and this writes the generation.
    ///
    /// **Replaced rather than spliced, and that is measured rather than assumed.** §12.7.4.3's
    /// closing paragraph updates an existing stream by replacing "the existing contents of the
    /// appearance stream from /Tx BMC to the matching EMC", appending where there is no such
    /// region — which is right for a widget, whose stream is background and border with the text in
    /// a marked region, and wrong here: of the corpus's 67 free text annotations carrying a stream,
    /// **11 hold a marked-content region and 56 do not** (`examples/free_text_census`), so
    /// appending would draw the new text *on top of* the old for five annotations in six. The
    /// subtype's whole appearance is its text, so the whole appearance is what is regenerated.
    ///
    /// The stream dictionary is built afresh rather than kept, which is the other half of the same
    /// point: these marks are in the page's own default user space with `/BBox` the annotation's
    /// `/Rect` — [`write_added_appearance`]'s argument — and a `/Matrix` the producer wrote for
    /// their own marks would move them.
    ///
    /// Returns every annotation left without an appearance at all, which is
    /// [`Written::unappeared`]. That is not the same as an empty note: it is one whose text this
    /// program could not lay out, and the annotation is written with `/Contents` and no `/AP` so
    /// that the next reader constructs from Table 177's Required `/DA` rather than drawing text
    /// nothing in the file claims any more.
    ///
    /// **That is a departure from Table 166 and is taken deliberately.** The entry's own row binds
    /// a writer — "\[a] PDF writer shall include an appearance dictionary when writing or updating
    /// the PDF file except for the two cases listed below" — and a free text annotation is neither
    /// exception (its `/Rect` is not degenerate and its `/Subtype` is not `Popup`, `Projection` or
    /// `Link`); Errata Collection 3's Issue #22 raises the same requirement into the entry's
    /// column for PDF 2.0. The cost is an annotation the amended table calls non-conforming; the
    /// alternative is keeping a stream that draws words the file no longer states, which Table 177
    /// makes decisive over the `/DA` a reader would otherwise construct from. It is **reported**
    /// rather than silent, which is what separates the two: [`Written::unappeared`] names every
    /// annotation this happened to. §12.5.2's ledger row carries the argument.
    fn write_retypings(&self, document: &Document, update: &mut Update) -> Vec<ObjectId> {
        let mut unappeared = Vec::new();
        for (annotation, text) in &self.retyped {
            let Some(mut dict) = update.current(*annotation) else {
                continue;
            };
            let free_text = is_free_text(document, &dict);
            if !free_text && !is_text_note(document, &dict) {
                continue;
            }
            retype(&mut dict, text);
            update.stamp(&mut dict);
            // The person's language where the note's text inherits another (ADR 4958): on the
            // producer's element where it holds this note alone, and around the text its new
            // appearance draws.
            let change = self
                .typed_change(document, *annotation, &dict)
                .filter(|_| !text.is_empty());
            if let Some((language, spoken)) = &change
                && let Some((element, _)) = &spoken.alone_in
                && let Some(mut current) = update.current(*element)
            {
                current.insert(
                    Name::new(&b"Lang"[..]),
                    Object::String(language.as_bytes().to_vec().into()),
                );
                update.put(*element, Object::Dictionary(current));
            }
            let language = change.map(|(language, _)| language);
            // A text note's appearance is its icon, which §12.5.6.4 draws whatever the note says,
            // so the producer's `/AP` stays (`ViewState::set_note_text`).
            if free_text && !write_retyped_appearance(document, update, &mut dict, text, language) {
                unappeared.push(*annotation);
            }
            update.put(*annotation, Object::Dictionary(dict));
        }
        unappeared
    }

    /// Writes §12.7.8's imported appearances onto the widgets that took them.
    ///
    /// §12.7.8.3.2: "importing a field causes the values of the entries in the FDF field
    /// dictionary to replace those of the corresponding entries in the field with the same fully
    /// qualified name in the target document". Table 249's `/AP` is an appearance dictionary "as
    /// shown in "Table 170 - Entries in an appearance dictionary"", and Table 170 is the widget's
    /// own `/AP` — so the corresponding entry is that one, and a save that left it alone would
    /// write a file that draws something different from what the reader was shown.
    ///
    /// **These are the FDF producer's own marks, which is why writing them is not authoring.**
    /// `CLAUDE.md`'s boundary asks whether the operation invents marks: every byte of a carried
    /// stream was written by whoever produced the FDF file, carried across unreinterpreted, and
    /// placed under the key that file named. Nothing here composes anything. ADR 1223.
    ///
    /// **The streams become objects here and not before.** A carried appearance holds its streams
    /// *directly*, because a direct object names nothing and that is the whole point of the copy;
    /// §7.3.8.1 requires a stream in a file to be an indirect object, so [`promote_streams`] gives
    /// each one a number in this update as it is written.
    fn write_imported_appearances(&self, document: &Document, update: &mut Update) {
        for (widget, import) in &*self.imported {
            let Some(appearance) = import.appearance.as_ref() else {
                continue;
            };
            let Some(mut dict) = update.current(*widget) else {
                continue;
            };
            // §9.9.2 reaches the producer's subsets once they are in this file (ADR 2862).
            let named = update
                .subset_names
                .name_imported(document, Object::Dictionary(appearance.clone()));
            let placed = promote_streams(update, named);
            dict.insert(Name::new(&b"AP"[..]), placed);
            update.stamp(&mut dict);
            update.put(*widget, Object::Dictionary(dict));
        }
    }

    /// The logs written after the typed values, in this order: resets, imported values, what
    /// scripts set and the annotations they changed, and the template pages an import added —
    /// answering, as [`Self::write_appended_pages`] does, the pages written and what each was
    /// written without.
    fn write_logs(
        &self,
        document: &Document,
        update: &mut Update,
        withheld: &mut Vec<String>,
    ) -> (usize, Vec<String>) {
        self.write_resets(document, update);
        self.write_imported_values(document, update, withheld);
        self.write_scripted(document, update);
        self.write_scripted_annotations(document, update);
        self.write_appended_pages(document, update, withheld)
    }

    /// Writes every §12.7.8.3.3 template page an import added into §7.7.3.2's tree, after the
    /// document's own pages, and answers how many it wrote and what each was written without.
    ///
    /// Table 252's `/TRef` names "new pages that shall be added to the target document", so the
    /// page the window shows is the page the file gets: a new page object whose `/Parent` is the
    /// node holding the document's last page, that node's `/Kids` holding it, and Table 30's
    /// `/Count` raised up the chain (`crate::page_tree_edit`, the splice `pdf_transform`'s
    /// insertion writes; ADR 6110). After the last page because that is where the import showed it
    /// ([`ViewState::appended_pages`]), and every existing page index keeps its meaning.
    ///
    /// **What the page is made of is the producer's**, which is `CLAUDE.md`'s provenance test: a
    /// page of this document is the named page's own dictionary with §7.7.3.4's inherited entries
    /// made explicit, since its new `/Parent` is not its old one, and its `/Contents` the same
    /// streams; a page of another file is the object the import supplied. **The template's annotations are copied** onto the new
    /// page, because an annotation's Table 166 `/P` names one page, and its widgets' fields with
    /// them, under the names Table 252's `/Rename` decides (`template_widgets`, ADR 6157).
    /// **Left out, and named**: its `/StructParents` and `/B`, which index structures that
    /// already name the page they came from.
    ///
    /// Nothing is written where the document's last page names no node that lists it under the
    /// catalog's `/Pages`; [`Written::unwritten_pages`] then counts the pages, as it does for a
    /// save that writes none.
    fn write_appended_pages(
        &self,
        document: &Document,
        update: &mut Update,
        withheld: &mut Vec<String>,
    ) -> (usize, Vec<String>) {
        let mut left_out = Vec::new();
        if self.pages.appended.is_empty() {
            return (0, left_out);
        }
        let pages = crate::page::Pages::new(document);
        // Pages in an order of a person's are put where it has them by [`Self::write_page_order`], once
        // they are written.
        let order = self.pages.order.as_deref();
        let end = match order {
            Some(_) => None,
            None => match TreeEnd::of(document, &pages) {
                Some(end) => Some(end),
                None => return (0, left_out),
            },
        };
        let mut placed = Vec::with_capacity(self.pages.appended.len());
        let mut entries = Vec::with_capacity(self.pages.appended.len());
        let mut form = template_widgets::Carried::of(document);
        for (offset, appended) in self.pages.appended.iter().enumerate() {
            let stands = crate::page_order::PageSource::Added(offset);
            let index = match order.map(|order| order.place_of(stands)) {
                // Taken out again.
                Some(None) => continue,
                Some(Some(index)) => index,
                None => pages.len().saturating_add(offset),
            };
            let number = index.saturating_add(1);
            let mut dict = match appended {
                // A page of a second file is an object of this document already, with its
                // annotations and fields: joining the tree is all it wants (ADR 10082).
                super::AppendedPage::Named(id) if self.is_supplied(*id) => {
                    let Some(dict) = update.current(*id) else {
                        continue;
                    };
                    dict
                }
                super::AppendedPage::Named(id) => {
                    let Some(dict) = document.value_of(*id).as_dict().cloned() else {
                        continue;
                    };
                    named_page_written(dict, number, &mut left_out)
                }
                super::AppendedPage::Carried(dict) => {
                    // §9.9.2 reaches the producer's subsets once they are in this file (ADR 2862).
                    match update
                        .subset_names
                        .name_imported(document, Object::Dictionary(dict.clone()))
                    {
                        Object::Dictionary(dict) => dict,
                        // `name_imported` of a dictionary answers a dictionary.
                        _ => dict.clone(),
                    }
                }
            };
            // §7.7.3.4's four, as the window showed them ([`ViewState::pages_of`]): what the
            // page takes from the node it stood under, and the defaults it was left with where the
            // node it joins states something else.
            if let Some(parent) = end.as_ref().map(|end| end.parent) {
                let inherits = crate::page_tree_edit::inheritance(document, &dict);
                for (key, value) in inherits.taken {
                    dict.insert(Name::new(key.as_bytes()), value);
                }
                let unstated = &inherits.unstated;
                crate::page_tree_edit::state_defaults(document, parent, unstated, &mut dict);
                dict.insert(Name::new(&b"Parent"[..]), Object::Reference(parent));
            }
            let id = match appended {
                super::AppendedPage::Named(id) if self.is_supplied(*id) => {
                    placed.push(*id);
                    update.put(*id, Object::Dictionary(dict));
                    continue;
                }
                // The number held for it, which the marks on it name (ADR 10337); one with none
                // has no mark.
                _ => match self.pages.id_of(offset) {
                    Some(id) => id,
                    None => update.allocate(),
                },
            };
            placed.push(id);
            entries.push((id, index, offset, dict));
        }
        if end.is_some_and(|end| !end.takes(document, &placed, update)) {
            left_out.clear();
            return (0, left_out);
        }
        if !placed.is_empty() {
            // Each is written without `/StructParents`, and no element of this document's tree
            // holds what it draws, which is what an insertion of the same page records (ADR 10366).
            update.unshown(crate::pdfua::Unshown::PagesCarriedUntagged);
        }
        // After the splice, which can still refuse, so that a page not written leaves no copy of
        // its annotations behind it.
        for (id, index, offset, mut dict) in entries {
            let served = self.pages.served.get(offset).map_or(&[][..], Vec::as_slice);
            let carried = template_widgets::Placed { id, index, served };
            left_out.extend(template_widgets::carry_annotations(
                self,
                document,
                update,
                &carried,
                (&mut dict, &mut form),
                withheld,
            ));
            self.list_additions(update, id, (&mut dict, &form));
            let page = promote_streams(update, Object::Dictionary(dict));
            update.put(id, page);
        }
        template_widgets::join_form(document, update, &form);
        (placed.len(), left_out)
    }

    /// Writes every annotation a person added, and attaches each to its page.
    ///
    /// Two objects per annotation, because §12.5.2 says where an annotation lives: "each page
    /// object shall contain an `/Annots` entry … an array of annotation dictionaries". So the
    /// annotation is written under the number it was given when it was added, and the *page* is
    /// rewritten with the reference appended — which is the half of §7.5.6's "changed, replaced,
    /// or deleted" that a new object needs, and the same half Table 224's widgets already use.
    ///
    /// **Appended rather than inserted**, because the array's order is the order this tree paints
    /// in (§12.5.5 states that annotations are painted one over another and no order in words, ADR
    /// 0245), and a mark a person made last belongs on top of what was there.
    ///
    /// Table 166's `/P` is added here rather than at [`ViewState::add_markup`]: it is "an
    /// indirect reference to the page object with which this annotation is associated", which is
    /// a statement about the *file* and so belongs to the writing rather than to the log.
    ///
    /// Returns every added annotation written with no appearance, which is only one whose text
    /// could not be laid out — no compiled-in face and no face of this machine's that this program
    /// may write covers it — the same shortfall [`Written::unappeared`] already names for a retyped
    /// note. A face whose licence forbids embedding it is never the one a person's text is set in
    /// (ADR 2548), so a licence is not among the causes.
    ///
    /// Beside them, the index of every page the file states only in part
    /// ([`crate::page::Page::damaged_dictionary`]) that an annotation was added to: the page is
    /// written as the entries that could be read, since the annotation needs a page that names it
    /// ([`Written::pages_in_part`], ADR 10328).
    fn write_additions(
        &self,
        document: &Document,
        update: &mut Update,
    ) -> (Vec<ObjectId>, Vec<usize>) {
        let mut unappeared = Vec::new();
        let mut in_part = Vec::new();
        // §12.7.4.3's `shall` about the `/DA` [`ViewState::add_free_text`] writes, met by the
        // writing rather than left to the next reader to recover from.
        if self.added.iter().any(|added| {
            added
                .dict
                .get("Subtype")
                .and_then(Object::as_name)
                .is_some_and(|subtype| subtype.as_bytes() == b"FreeText")
        }) {
            update.state_default_font(document);
        }
        for added in &self.added {
            let mut dict = self.addition_as_saved(document, added);
            dict.insert(Name::new(&b"P"[..]), Object::Reference(added.page));
            // A carried annotation may hold a stream elsewhere than its `/AP` — Table 187's `/FS`
            // with its embedded file, Table 188's `/Sound` — and §7.3.8.1 makes every stream an
            // indirect object, so each becomes one before the dictionary is written.
            let carried: Vec<(Name, Object)> = dict
                .iter()
                .filter(|(key, _)| key.as_bytes() != b"AP")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            for (key, value) in carried {
                dict.insert(key, promote_streams(update, value));
            }
            if !write_added_appearance(document, update, &mut dict) {
                unappeared.push(added.id);
            }
            update.put(added.id, Object::Dictionary(dict));
            // A page made of a template is written after this, and lists its additions then
            // ([`Self::list_additions`]).
            if self.pages.makes(added.page) {
                continue;
            }

            let whole = update.current(added.page);
            let was_in_part = whole.is_none();
            let read = whole.or_else(|| {
                let shown = self.page_named(document, added.page)?;
                in_part.extend(self.pages_of(document).index_of(added.page));
                Some(shown.dict)
            });
            let Some(mut page) = read else {
                continue;
            };
            // **Where the array is matters.** `/Annots` may be written inline or as a reference
            // to an array object, and both are ordinary — so an inline array is rewritten in the
            // page and a referenced one is rewritten *where it is*. Inlining a referenced array
            // would leave the original object in the file saying something else, which §7.5.6's
            // "most recent copy" rule would then have to arbitrate for no reason. A reference to
            // anything but an array names no array to add to, and what it does name is not
            // written over: the page states its own (ADR 10335).
            let held = match page.get("Annots").cloned() {
                Some(Object::Reference(id)) => match update.current_object(id) {
                    Object::Array(entries) => Some((Some(id), entries.to_vec())),
                    _ => None,
                },
                Some(Object::Array(entries)) => Some((None, entries.to_vec())),
                _ => None,
            };
            let (at, mut entries) = held.unwrap_or_default();
            entries.push(Object::Reference(added.id));
            if let Some(id) = at {
                update.put(id, Object::Array(entries.into()));
            } else {
                page.insert(Name::new(&b"Annots"[..]), Object::Array(entries.into()));
            }
            if at.is_none() || was_in_part {
                update.put(added.page, Object::Dictionary(page));
            }
        }
        self.file_additions(document, update);
        (unappeared, in_part)
    }

    /// Lists every annotation added to `page`, one made of a template, in the dictionary the save
    /// writes for it, after the copies of the template's own: [`Self::write_additions`]' order, on a
    /// page that has no object until this save (ADR 10337).
    ///
    /// One that answers an annotation of the template answers its copy here, Table 172 having this
    /// of `/IRT`: "Both annotations shall be on the same page of the document".
    fn list_additions(
        &self,
        update: &mut Update,
        page: ObjectId,
        (dict, form): (&mut Dictionary, &template_widgets::Carried),
    ) {
        let added: Vec<ObjectId> = self.added_on(Some(page)).map(|added| added.id).collect();
        if added.is_empty() {
            return;
        }
        for id in &added {
            if let Some(mut answer) = update.current(*id)
                && let Some(copy) = answer
                    .get("IRT")
                    .and_then(Object::as_reference)
                    .and_then(|answered| form.latest_copy(answered))
            {
                super::comments::answer(&mut answer, copy);
                update.put(*id, Object::Dictionary(answer));
            }
        }
        // The copies' array is the page's own, and direct (`template_widgets::carry_annotations`);
        // a page that had none to copy states nothing here that is an array.
        let mut entries = match dict.get("Annots") {
            Some(Object::Array(entries)) => entries.to_vec(),
            _ => Vec::new(),
        };
        entries.extend(added.into_iter().map(Object::Reference));
        dict.insert(Name::new(&b"Annots"[..]), Object::Array(entries.into()));
    }

    /// What the save states of an annotation added this session: its dictionary, and the entries that
    /// say who made it, when, and under what name. Its `/P` and its appearance are the file's, and
    /// [`Self::write_additions`] writes them; a submission states the rest (ADR 10036).
    pub(crate) fn addition_as_saved(
        &self,
        document: &Document,
        added: &super::Added,
    ) -> Dictionary {
        let mut dict = added.dict.clone();
        // Table 166's `/M`, for [`Update::stamp`]'s reason and at [`Self::write_retypings`]'s
        // site: an annotation a person made or retyped this viewing session was most recently
        // modified when the host says it was. An imported one nobody here changed was most
        // recently modified when its author says, so its own `/M` is written as it came
        // (review 2379-N03, ADR 7989).
        if !added.imported || added.retyped {
            stamp_modified(&mut dict, self.modified);
        }
        if !added.imported {
            // Table 172's `/CreationDate`, "when the annotation was created": a person made it
            // in this session, and the save is the one instant a host stated (ADR 1160), so it
            // is the `/M` just written. A later retyping rewrites `/M` and carries this as it
            // is, which is what keeps "made" apart from "changed" (ADR 9376).
            if crate::submission::is_markup(document, &dict) {
                stamp_creation(&mut dict, self.modified);
            }
            if let Some(name) = self.unique_name(document, added) {
                dict.insert(
                    Name::new(&b"NM"[..]),
                    Object::String(pdf_syntax::text_string::encode_text_string(&name).into()),
                );
            }
        }
        // Table 172's `/T`, where the reader named themselves, on what the reader made
        // (ADR 4175); [`Self::set_annotation_author`] has the clause.
        // A popup is no markup annotation (Table 171), so the entry is not its to carry.
        if let Some(author) = self.author.as_deref()
            && !added.imported
            && crate::submission::is_markup(document, &dict)
        {
            dict.insert(
                Name::new(&b"T"[..]),
                Object::String(pdf_syntax::text_string::encode_text_string(author).into()),
            );
        }
        dict
    }

    /// Table 166's `/NM` for an annotation a person added: "a text string uniquely identifying it
    /// among all the annotations on its page", which Annex O's `comment` fragment and a script's
    /// `getAnnot` reach an annotation by (ADR 9376).
    ///
    /// The name is made from the object number the annotation was allocated, which no other
    /// object of the file holds, so no other annotation this program names collides with it.
    /// Where an annotation the page already states, or one an import placed there, happens to
    /// carry the same text, the entry is left out: it is optional, and a second holder would make
    /// both ambiguous. An annotation that already states one keeps it.
    fn unique_name(&self, document: &Document, added: &super::Added) -> Option<String> {
        if added.dict.get("NM").is_some() {
            return None;
        }
        let name = format!("annotation-{}-{}", added.id.number, added.id.generation);
        let stated = |dict: &Dictionary| {
            dict.get("NM")
                .and_then(Object::as_string)
                .is_some_and(|stated| pdf_syntax::text_string(stated) == name)
        };
        let on_page = document.value_of(added.page).as_dict().is_some_and(|page| {
            crate::annotation::page_annots(document, page)
                .as_array()
                .into_iter()
                .flatten()
                .any(|entry| document.resolve(entry).as_dict().is_some_and(stated))
        });
        let added_here = self
            .added
            .iter()
            .any(|other| other.page == added.page && stated(&other.dict));
        (!on_page && !added_here).then_some(name)
    }

    /// Writes every move and every deletion of an annotation the file states, adds the objects to
    /// mark free to `freed`, and answers [`Written::structure_unsearched`].
    ///
    /// A move or a resize is the annotation written again under its own number with every entry
    /// `comments::placed` puts where a person moved or resized it, its `/AP` as it was and Table
    /// 166's `/M` stamped (ADRs 8126, 8166).
    ///
    /// A subordinate whose group's primary an import replaced is written again with its `/IRT` at
    /// the annotation that arrived (ADR 10034).
    ///
    /// A new colour is Table 166's `/C`, with the appearance made of it (ADR 11380).
    ///
    /// A deletion is the page's `/Annots` written again without the entry — inline in the page or
    /// referenced, each where it is, for [`Self::write_additions`]' reason — and the annotation
    /// marked free, which is §7.5.6's sentence about what an update deletes:
    ///
    /// > Deleted objects shall be left unchanged in the PDF file, but shall be marked as deleted by
    /// > means of their cross-reference entries.
    ///
    /// So the producer's bytes stay in the earlier revision, byte for byte, under what the person
    /// removed (ADR 8125). A structure tree's `/OBJR` that named one would then name a free
    /// object, which §7.3.10 reads as null, so it is taken out ([`unreferenced_in_structure`]).
    fn write_rearrangements(
        &self,
        document: &Document,
        update: &mut Update,
        freed_out: &mut Vec<ObjectId>,
    ) -> Vec<ObjectId> {
        for (annotation, map) in &self.moved {
            let Some(dict) = update.current(*annotation) else {
                continue;
            };
            let mut dict = super::comments::placed(document, &dict, *map);
            update.stamp(&mut dict);
            update.put(*annotation, Object::Dictionary(dict));
        }
        for (subordinate, primary) in &self.regrouped {
            let Some(mut dict) = update.current(*subordinate) else {
                continue;
            };
            super::comments::answer(&mut dict, *primary);
            update.stamp(&mut dict);
            update.put(*subordinate, Object::Dictionary(dict));
        }
        for (annotation, colour) in &self.recoloured {
            let Some(mut dict) = update.current(*annotation) else {
                continue;
            };
            super::comments::coloured(&mut dict, *colour);
            update.stamp(&mut dict);
            // The appearance its producer wrote is in the old colour, so the one it is drawn by here
            // stands in its place; where none can be written the entries alone say how it looks.
            write_added_appearance(document, update, &mut dict);
            update.put(*annotation, Object::Dictionary(dict));
        }
        let mut by_page: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for (annotation, page) in &self.removed {
            by_page.entry(*page).or_default().push(*annotation);
        }
        let mut freed = Vec::new();
        for (page_id, gone) in by_page {
            let kept = |entries: Vec<Object>| -> Object {
                Object::Array(
                    entries
                        .into_iter()
                        .filter(|entry| {
                            entry
                                .as_reference()
                                .is_none_or(|entry| !names_one_of(document, entry, &gone))
                        })
                        .collect(),
                )
            };
            if let Some(mut page) = update.current(page_id) {
                match page.get("Annots").cloned() {
                    Some(Object::Reference(array)) => {
                        if let Object::Array(entries) = update.current_object(array) {
                            update.put(array, kept(entries.to_vec()));
                        }
                    }
                    Some(Object::Array(entries)) => {
                        page.insert(Name::new(&b"Annots"[..]), kept(entries.to_vec()));
                        update.put(page_id, Object::Dictionary(page));
                    }
                    _ => {}
                }
            }
            freed.extend(gone);
        }
        let (references, unsearched) = unreferenced_in_structure(document, update, &freed);
        freed.extend(references);
        // The object that holds the value goes with the one the page names it by (ADR 10398).
        let places: Vec<ObjectId> = freed.iter().map(|id| document.place_of(*id).0).collect();
        for id in freed.into_iter().chain(places) {
            update.replacements.remove(&id);
            if !freed_out.contains(&id) {
                freed_out.push(id);
            }
        }
        unsearched
    }

    /// Files every added annotation into the structure tree of a document that claims PDF/UA, in
    /// this same update ([`crate::pdfua::file_annotation`], ADR 4358).
    ///
    /// Only where the document claims a part: the parts are what ask for every annotation in the
    /// tree (ISO 14289-1 section 7.18.1, ISO 14289-2 section 8.9.2.1), and a tagged document that
    /// claims nothing is left as its producer structured it. An annotation that cannot be filed,
    /// or that a person left without the description the parts ask of it ([`undescribed`]) — which
    /// is theirs to write — is recorded for [`Self::settle_claim`].
    fn file_additions(&self, document: &Document, update: &mut Update) {
        if self.added.is_empty() {
            return;
        }
        let Some(claim) = crate::pdfua::Claim::of(document) else {
            return;
        };
        // Part 1's reading alone where part 1 is what is claimed; any other claim is read as part
        // 2, which asks more, so a claim this program cannot name is never kept by the lighter one.
        let part_2 = claim.part_number() != Some(1);
        for added in &self.added {
            let subtype = added
                .dict
                .get("Subtype")
                .and_then(Object::as_name)
                .map_or_default(|name| String::from_utf8_lossy(name.as_bytes()).into_owned());
            // What the person typed is theirs, in the language their host says; an imported
            // comment's text is the other file's, which no host here was told the language of.
            let typed = !added.imported && self.typed_text(added);
            let language = self
                .typing_language
                .as_ref()
                .map(super::LanguageTag::as_str)
                .filter(|_| typed);
            if !crate::pdfua::kept_out_of_tree(document, &added.dict, &subtype, part_2)
                && crate::pdfua::file_annotation(
                    document,
                    &mut update.replacements,
                    &mut update.next,
                    added.page,
                    added.id,
                    language,
                )
                .is_err()
            {
                update.unshown(crate::pdfua::Unshown::AnnotationsOutsideTree);
            }
            if typed && language.is_none() && crate::pdfua::language_undetermined(document) {
                // ISO 14289-1 section 7.2: the `/Contents` is text whose language nothing in the
                // document determines, and only the person's host could have said it (ADR 4941).
                update.unshown(crate::pdfua::Unshown::LanguageUndetermined);
            }
            if undescribed(update, &added.dict, &subtype, part_2) {
                update.unshown(crate::pdfua::Unshown::AnnotationUndescribed);
            }
            if crate::pdfua::refused_type(&subtype, part_2)
                || (part_2 && subtype == "FileAttachment" && unrelated(update, &added.dict))
            {
                update.unshown(crate::pdfua::Unshown::AnnotationTypeRefused);
            }
            if part_2
                && crate::pdfua::is_markup(&subtype)
                && crate::pdfua::rich_text_differs(document, &added.dict)
            {
                update.unshown(crate::pdfua::Unshown::RichTextNotContents);
            }
            // The dictionary as this update writes it, which is where its appearance was put.
            let written = update
                .current(added.id)
                .unwrap_or_else(|| added.dict.clone());
            if appearance_names_an_unembedded_font(document, update, &written) {
                update.unshown(crate::pdfua::Unshown::AppearanceFontNotEmbedded);
            }
        }
    }

    /// The language the person's text in `annotation` is to state, where it states a change: the
    /// host said one, the document claims ISO 14289 — whose section 7.2 asks that "\[c]hanges in
    /// natural language shall be declared" — and the annotation's text inherits another language
    /// or none (ISO 32000-2 §14.9.2.3, [`crate::pdfua::spoken`]). With it, what the document says
    /// of the annotation's element. ADR 4958.
    fn typed_change(
        &self,
        document: &Document,
        annotation: ObjectId,
        dict: &Dictionary,
    ) -> Option<(&str, crate::pdfua::Spoken)> {
        let language = self.typing_language.as_ref()?.as_str();
        crate::pdfua::Claim::of(document)?;
        let spoken = crate::pdfua::spoken(document, annotation, dict);
        crate::pdfua::differs(language, spoken.inherited.as_deref()).then_some((language, spoken))
    }

    /// States the person's language around the appearance this update wrote for the value they
    /// typed into `widget`, where its text inherits another (ADR 4958, [`Self::typed_change`]).
    fn speak_typed_value(
        &self,
        document: &Document,
        widget: ObjectId,
        dict: &Dictionary,
        update: &mut Update,
    ) {
        if let Some((language, _)) = self.typed_change(document, widget, dict) {
            update.speak(widget, language);
        }
    }

    /// Whether a person's addition holds text they typed: a `/Contents` that states something, as
    /// added or as retyped since.
    pub(super) fn typed_text(&self, added: &super::Added) -> bool {
        self.retyped.get(&added.id).map_or_else(
            || {
                added
                    .dict
                    .get("Contents")
                    .and_then(Object::as_string)
                    .is_some_and(|text| !text.is_empty())
            },
            |text| !text.is_empty(),
        )
    }
}

/// `object` as this update leaves it: an indirect object read from the update where it wrote one.
fn resolved(update: &Update, object: &Object) -> Object {
    match object {
        Object::Reference(id) => update.current_object(*id),
        direct => direct.clone(),
    }
}

/// Whether an added annotation states less of a description than the claimed part asks of it.
///
/// Part 1 section 7.18.1 asks an alternative description of "\[a]ny annotation that does not have
/// a Contents key", and the description is the person's to write rather than this program's, so an
/// absent `/Contents` is undescribed — except where 7.18.1's first sentence exempts the annotation
/// from the clause, a popup or one whose hidden flag is set, and a printer's mark, which section
/// 7.18.8 makes an artifact. Section 7.18.5 asks a link for "an alternate description via their
/// Contents key", which an empty string is not. Part 2 asks more of some types — section
/// 8.9.2.4.8's ink annotation, "A Contents entry describing the author’s intent shall be
/// provided" — and where `part_2` its check's own reading is asked, so that a `/Contents ()` the
/// check refuses is a claim this save does not keep (ADR 4346, ADR 4765). A popup is no markup
/// annotation and part 2 asks it for no description either.
fn undescribed(update: &Update, annotation: &Dictionary, subtype: &str, part_2: bool) -> bool {
    // Table 167's `Hidden` flag, bit 2.
    const HIDDEN: i64 = 1 << 1;
    let hidden = annotation
        .get("F")
        .and_then(Object::as_integer)
        .is_some_and(|flags| flags & HIDDEN != 0);
    if subtype == "Popup" || (!part_2 && (hidden || subtype == "PrinterMark")) {
        return false;
    }
    let Some(contents) = annotation.get("Contents") else {
        return true;
    };
    let contents = resolved(update, contents);
    let stated = contents.as_string().is_some_and(|text| !text.is_empty());
    if part_2 {
        crate::pdfua::contents_unmet(subtype, Some(&contents)).is_some()
    } else {
        subtype == "Link" && !stated
    }
}

/// Whether an added file attachment annotation's file specification dictionary states no
/// `/AFRelationship`, which ISO 14289-2 section 8.9.2.4.10 requires it to include. A string form
/// is, by the section's NOTE 2, the relationship `Unspecified`.
fn unrelated(update: &Update, annotation: &Dictionary) -> bool {
    annotation.get("FS").is_some_and(|specification| {
        resolved(update, specification)
            .as_dict()
            .is_some_and(|specification| specification.get("AFRelationship").is_none())
    })
}

/// Whether an added annotation's normal appearance names, in its resources, a font that embeds no
/// program — part 1 section 7.21.4.1's and part 2 section 8.4.5.5.1's "font programs for all fonts
/// used for rendering" reach an appearance stream as they reach a page's (ADR 4689).
///
/// The objects are read from the update first, where this save wrote them, and from the document
/// where it did not. A font named and never shown counts, which can only remove a claim a stricter
/// reading would have kept, never keep one it would have refused.
fn appearance_names_an_unembedded_font(
    document: &Document,
    update: &Update,
    annotation: &Dictionary,
) -> bool {
    let resolve = |object: Option<&Object>| -> Option<Object> {
        match object? {
            Object::Reference(id) => Some(
                update
                    .replacements
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| document.value_of(*id)),
            ),
            direct => Some(direct.clone()),
        }
    };
    let Some(Object::Dictionary(appearances)) = resolve(annotation.get("AP")) else {
        return false;
    };
    let Some(Object::Stream(normal)) = resolve(appearances.get("N")) else {
        return false;
    };
    let Some(Object::Dictionary(resources)) = resolve(normal.dict.get("Resources")) else {
        return false;
    };
    let Some(Object::Dictionary(fonts)) = resolve(resources.get("Font")) else {
        return false;
    };
    fonts.iter().any(|(_, font)| {
        matches!(resolve(Some(font)), Some(Object::Dictionary(font)) if matches!(
            pdf_font::shown::embedding(document, &font),
            pdf_font::shown::Embedding::NoDescriptor | pdf_font::shown::Embedding::NoProgram
        ))
    })
}

/// Whether a field appearance this save wrote shows text in a font that embeds no program — part 1
/// section 7.21.4.1's and part 2 section 8.4.5.5.1's "font programs for all fonts used for
/// rendering", reached by the appearance as by a page (ADR 4989).
///
/// **The fonts are the ones the content shows text with**, each `Tf` followed by a string shown
/// before the next, and not every font the resources name. ISO 32000-2 §12.7.4.3 builds a field's
/// resources from the whole of `/DR` — "\[t]he resource dictionary ( Resources ) shall be created
/// using resources from the interactive form dictionary's DR entry" — so they name the fonts of
/// every other field of the form, and reading them all would remove the claim of a form whose
/// `/DR` keeps one unembedded font for a field nobody filled.
///
/// The objects are read from the update first, where this save wrote them, and from the document
/// where it did not.
fn shows_an_unembedded_font(document: &Document, update: &Update, stream: &Object) -> bool {
    let resolve = |object: Option<&Object>| -> Option<Object> {
        match object? {
            Object::Reference(id) => Some(update.current_object(*id)),
            direct => Some(direct.clone()),
        }
    };
    let Object::Stream(stream) = stream else {
        return false;
    };
    let Some(Object::Dictionary(resources)) = resolve(stream.dict.get("Resources")) else {
        return false;
    };
    let Some(Object::Dictionary(fonts)) = resolve(resources.get("Font")) else {
        return false;
    };
    shipped_faces::shown_codes(&stream.data).keys().any(|name| {
        let entry = fonts.get_by_name(&Name::new(name.as_slice()));
        if let Some(Object::Reference(id)) = entry
            && update.shipped.wrote(*id)
        {
            return false;
        }
        matches!(
            resolve(entry),
            Some(Object::Dictionary(font)) if matches!(
                pdf_font::shown::embedding(document, &font),
                pdf_font::shown::Embedding::NoDescriptor | pdf_font::shown::Embedding::NoProgram
            )
        )
    })
}

/// The objects one save writes, and the object numbers it is allowed to invent.
///
/// §7.5.6's update may *add* objects as well as replace them — the clause's own list is "objects
/// that have been changed, replaced, or deleted" — and a widget with no `/AP` needs one added,
/// because §7.3.8.1 makes every stream an indirect object and there is nowhere else to put it.
pub(super) struct Update<'a> {
    /// The file this writes over.
    document: &'a Document,
    /// What the update writes, by object.
    pub(super) replacements: BTreeMap<ObjectId, Object>,
    /// The next object number nothing in the file, in the view state or in this update uses.
    pub(super) next: u32,
    /// Every widget whose appearance had to be left to the next reader, in object order.
    ///
    /// The condition Table 224's `/NeedAppearances` states, held by name rather than as a flag:
    /// the entry binds a writer that "has not provided appearance streams for all visible widget
    /// annotations present in the document", so the writer that sets it knows which widgets it
    /// means and a person is owed that list (ADR 1159).
    owed: Vec<ObjectId>,
    /// What a host says the time is, for Table 166's `/M`.
    ///
    /// `None` is a host that has said nothing, and nothing is then written: this crate has no
    /// clock (`CLAUDE.md` rule 3), and the entry is Optional. ADR 1160.
    modified: Option<pdf_syntax::Date>,
    /// Every font subset the update writes, by name, beside the names the file already states:
    /// one record for the whole save, since §9.9.2's tags are distinct "in the same PDF file"
    /// and not only within one appearance stream (ADR 2832).
    subset_names: crate::variable_text::SubsetNames,
    /// What the update did that it cannot show keeps a PDF/UA claim, for [`ViewState`]'s
    /// settlement of it (ADR 4346).
    unshown: Vec<crate::pdfua::Unshown>,
    /// Whether the document claims a part of ISO 14289, asked at the first appearance this update
    /// writes for a field and kept for the rest (ADR 4989).
    claims_accessibility: Option<bool>,
    /// The fonts this update writes around the shipped face for a field's unembedded `/DA` font,
    /// once each (ADR 5118), when every appearance is built.
    shipped: shipped_faces::ShippedFaces,
    /// The object each stream was given, by the stream's address, which stays its own because the
    /// stream is held here: one that several widgets show is one object of the file
    /// ([`promote_streams`], ADR 10226).
    promoted: BTreeMap<usize, (std::sync::Arc<pdf_syntax::Stream>, ObjectId)>,
}

impl<'a> Update<'a> {
    /// An empty update numbering its first new object `next`, which is
    /// [`ViewState::next_number`]: an annotation or a file a person added was given its numbers
    /// when they added it — an annotation's is its identity for as long as the document is open —
    /// so the update's own begin past every one of them.
    fn beside(document: &'a Document, next: u32, modified: Option<pdf_syntax::Date>) -> Self {
        Self {
            document,
            replacements: BTreeMap::new(),
            next,
            owed: Vec::new(),
            modified,
            subset_names: crate::variable_text::SubsetNames::default(),
            unshown: Vec::new(),
            claims_accessibility: None,
            shipped: shipped_faces::ShippedFaces::default(),
            promoted: BTreeMap::new(),
        }
    }

    /// Whether `document` claims a part of ISO 14289, read once per update.
    fn claims_accessibility(&mut self, document: &Document) -> bool {
        *self
            .claims_accessibility
            .get_or_insert_with(|| crate::pdfua::Claim::of(document).is_some())
    }

    /// Records one thing the update cannot show keeps a PDF/UA claim, once.
    pub(super) fn unshown(&mut self, unshown: crate::pdfua::Unshown) {
        if !self.unshown.contains(&unshown) {
            self.unshown.push(unshown);
        }
    }

    /// Writes Table 166's `/M` on one annotation dictionary, where a host has said what time it
    /// is.
    ///
    /// §12.5.2, the entry's own row:
    ///
    /// > The date and time when the annotation was most recently modified. The format should be a
    /// > date string as described in 7.9.4, "Dates" but interactive PDF processors shall accept
    /// > and display a string in any format.
    ///
    /// The `should` is met rather than taken advantage of: §7.9.4's string is what every reader
    /// can *order*, and the second half of the sentence is about what a reader accepts rather
    /// than about what a writer may invent. The date is written whole, in the fields the host
    /// stated it in.
    ///
    /// Nothing is written where no host has said anything, which is every caller of
    /// [`ViewState::of`] until one does. ADR 1160.
    pub(super) fn stamp(&self, dict: &mut Dictionary) {
        stamp_modified(dict, self.modified);
    }

    /// The same entry on an annotation this update is otherwise writing nothing of.
    ///
    /// A field's value lives on the *field*, which §12.7.4.1 lets be an ancestor of the widget,
    /// and a widget whose stored stream was replaced has its bytes rewritten in another object —
    /// so the annotation a person changed is not always one this update was going to write. Table
    /// 166 is the annotation dictionary's table, so the entry belongs on the widget in both
    /// cases, and the extra object is the price of saying so. It is paid only by a host that
    /// supplies an instant. ADR 1160.
    fn stamp_annotation(&mut self, annotation: ObjectId) {
        if self.modified.is_none() {
            return;
        }
        let Some(mut dict) = self.current(annotation) else {
            return;
        };
        self.stamp(&mut dict);
        self.put(annotation, Object::Dictionary(dict));
    }

    /// States [`FREE_TEXT_FONT`] in Table 224's `/DR`, where the document states nothing there.
    ///
    /// §12.7.4.3 puts a `shall` on the `/DA` this program writes, and it is about a *different*
    /// dictionary from the one the `/DA` is in:
    ///
    /// > The specified font value shall match a resource name in the Font entry of the default
    /// > resource dictionary (referenced from the DR entry of the interactive form dictionary; see
    /// > "Table 224 -Entries in the interactive form dictionary").
    ///
    /// So a file carrying a free text annotation whose `/DA` names a font `/DR` does not define is
    /// a file that breaks the clause — which is a thing this program *reads* six of in the corpus
    /// and recovers from by name, and a thing it may not *write*. `/AP` taking precedence over
    /// `/DA` (Table 177) does not settle it: the next reader to regenerate the appearance is
    /// exactly the one the entry is for.
    ///
    /// **The document's own definition always wins**, because the clause's sentence is satisfied
    /// the moment `/DR` states the name and the definition is then the document's opinion about
    /// its own resource, which is the same rule `variable_text`'s `Resolution::Named` follows when
    /// drawing. Nothing is written where `/Font` already has the key.
    ///
    /// **Where the file keeps each level is where each is rewritten**, which is `/Annots`' rule one
    /// clause over: the innermost indirect object on the path is the one replaced, and the levels
    /// above it are folded into it only where the file wrote them inline. A document with no
    /// interactive form dictionary at all gets one, with Table 224's Required `/Fields` as the
    /// empty array — a form with no fields, which is what the document has.
    ///
    /// **A dictionary that is no catalog is given no form.** A trailer's `/Root` may name an object
    /// that is something else, and the page the annotation stands on was then found by scanning
    /// ([`crate::Pages::found_by_scanning`]). Table 29's `/AcroForm` is an entry of the catalog, so
    /// there is no place for one in such a file; writing it into the object `/Root` names rewrites
    /// what that object is, a document information dictionary in `issue9418.pdf`, and gives a
    /// reader that rebuilds the file a newer object under that number to take for the catalog
    /// (ADR 10115). The annotation keeps its own appearance, which Table 177 puts first.
    fn state_default_font(&mut self, document: &Document) {
        let root = document
            .trailer()
            .get("Root")
            .and_then(Object::as_reference);
        // As the update has it: [`ViewState::write_filings`] may already have rewritten the
        // catalog, and a second rewrite composes only if it reads the first.
        let Some(catalog) = root
            .and_then(|id| self.current(id))
            .or_else(|| document.catalog().ok())
        else {
            return;
        };
        if !is_a_catalog(&catalog) {
            return;
        }
        let held = |update: &Self, entry: Option<&Object>| update.held(entry);
        let (form_id, form) = held(self, catalog.get("AcroForm"));
        let mut form = form.unwrap_or_else(|| {
            let mut form = Dictionary::default();
            // Table 224 makes the entry required: "(Required) An array of references to the
            // document's root fields (those with no ancestors in the field hierarchy)."
            // The parenthetical is what §12.7.4.2's row argues a recovery against.
            form.insert(Name::new(&b"Fields"[..]), Object::Array(Vec::new().into()));
            form
        });
        let (resources_id, resources) = held(self, form.get("DR"));
        let mut resources = resources.unwrap_or_default();
        let (fonts_id, fonts) = held(self, resources.get("Font"));
        let mut fonts = fonts.unwrap_or_default();
        if fonts.get(FREE_TEXT_FONT).is_some() {
            return;
        }
        let mut font = Dictionary::default();
        for (key, value) in [
            (&b"Type"[..], &b"Font"[..]),
            (&b"Subtype"[..], &b"Type1"[..]),
            (&b"BaseFont"[..], FREE_TEXT_BASE_FONT.as_bytes()),
        ] {
            font.insert(Name::new(key), Object::Name(Name::new(value)));
        }
        fonts.insert(
            Name::new(FREE_TEXT_FONT.as_bytes()),
            Object::Dictionary(font),
        );
        if let Some(id) = fonts_id {
            self.put(id, Object::Dictionary(fonts));
            return;
        }
        resources.insert(Name::new(&b"Font"[..]), Object::Dictionary(fonts));
        if let Some(id) = resources_id {
            self.put(id, Object::Dictionary(resources));
            return;
        }
        form.insert(Name::new(&b"DR"[..]), Object::Dictionary(resources));
        if let Some(id) = form_id {
            self.put(id, Object::Dictionary(form));
            return;
        }
        let Some(root) = root else {
            return;
        };
        let mut catalog = catalog;
        catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
        self.put(root, Object::Dictionary(catalog));
    }

    /// Sets Table 224's `/NeedAppearances` in the interactive form dictionary, wherever the catalog
    /// keeps it (ADR 1677).
    ///
    /// Table 29's `/AcroForm` row types the entry as a dictionary and states no indirectness, so a
    /// form held directly in the catalog is as much the document's form as one held by
    /// reference. An update replaces objects, and a direct dictionary has no number
    /// of its own, so it is rewritten inside the catalog that holds it — the distinction
    /// [`withdrawn_usage_rights`] draws for `/Perms`. Both levels are read through
    /// [`Self::current`], because [`Self::state_default_font`] and [`ViewState::write_filings`]
    /// may have rewritten either already, and two rewrites of one object compose only if the
    /// second reads the first. A document with no form dictionary is left without one: a flag
    /// about "all visible widget annotations" in a form that lists no field would describe a form
    /// the file does not have, and [`Written::unconstructed`] still names what is owed.
    fn owe_appearances(&mut self, document: &Document) {
        let Some(root) = document
            .trailer()
            .get("Root")
            .and_then(Object::as_reference)
        else {
            return;
        };
        let Some(mut catalog) = self.current(root) else {
            return;
        };
        let flag = Name::new(&b"NeedAppearances"[..]);
        match catalog.get("AcroForm").cloned() {
            Some(Object::Reference(id)) => {
                let Some(mut form) = self.current(id) else {
                    return;
                };
                form.insert(flag, Object::Boolean(true));
                self.put(id, Object::Dictionary(form));
            }
            Some(Object::Dictionary(mut form)) => {
                form.insert(flag, Object::Boolean(true));
                catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
                self.put(root, Object::Dictionary(catalog));
            }
            _ => {}
        }
    }

    /// Writes `text` as the XFA resource's data: in the stream that holds it, or, where §K.2's
    /// array names no `datasets` packet, in a new stream the array then names (ADR 10535).
    ///
    /// The array is written back where it stands: under its own number, inside the interactive form
    /// dictionary, or inside the catalog that holds that dictionary directly. A form that has no
    /// place for it is left as it is, and no stream is written that nothing names.
    ///
    /// # Errors
    ///
    /// Why nothing was written, as the rest of a sentence after "because".
    fn state_datasets(
        &mut self,
        document: &Document,
        resource: &crate::xfa::Resource,
        text: Vec<u8>,
    ) -> Result<(), &'static str> {
        use crate::xfa::{DatasetsStated, with_datasets_packet};
        if resource.datasets_stated != DatasetsStated::NoPacket {
            let id = resource.datasets_stream;
            let stream = replaced_stream(document, id, text);
            self.put(id, stream);
            return Ok(());
        }
        let root = document
            .trailer()
            .get("Root")
            .and_then(Object::as_reference)
            .ok_or("the document's catalog is no object of its own, so no update can change it")?;
        let gone = "the document's interactive form dictionary does not read";
        let mut catalog = self.current(root).ok_or(gone)?;
        let (held_at, form) = self.held(catalog.get("AcroForm"));
        let mut form = form.ok_or(gone)?;
        let id = self.allocate();
        match form.get("XFA").cloned() {
            Some(Object::Reference(array)) => {
                let Object::Array(packets) = self.current_object(array) else {
                    return Err(gone);
                };
                self.put(array, with_datasets_packet(document, &packets, id)?);
            }
            Some(Object::Array(packets)) => {
                form.insert(
                    Name::new(&b"XFA"[..]),
                    with_datasets_packet(document, &packets, id)?,
                );
                if let Some(held_at) = held_at {
                    self.put(held_at, Object::Dictionary(form));
                } else {
                    catalog.insert(Name::new(&b"AcroForm"[..]), Object::Dictionary(form));
                    self.put(root, Object::Dictionary(catalog));
                }
            }
            _ => return Err(gone),
        }
        self.put(id, plain_stream(Dictionary::new(), text));
        Ok(())
    }

    /// Records the value a reference to `id` now leads to, replacing anything already recorded for
    /// it.
    ///
    /// Written at the object that holds the value ([`pdf_syntax::place_of`]), as [`Self::current`]
    /// reads it there: the objects on the way to it stay references, and each other way to the value
    /// finds the new one (§7.3.10, ADR 10362).
    pub(super) fn put(&mut self, id: ObjectId, object: Object) {
        let (place, _) = self.place_of(id);
        self.replacements.insert(place, object);
    }

    /// The object a reference to `id` leads to in the end, and what it says now, whatever kind that
    /// is: the update's own copy, else the file's.
    fn place_of(&self, id: ObjectId) -> (ObjectId, Object) {
        pdf_syntax::place_of(id, |id| self.stated(id))
    }

    /// The object `id` as it is stated now, a reference left as one: what a function that follows
    /// a chain itself reads through.
    fn stated(&self, id: ObjectId) -> Object {
        // not a repair: an object this update does not write is the file's.
        self.replacements
            .get(&id)
            .cloned()
            .unwrap_or_else(|| self.document.get(id))
    }

    /// Whether this update writes the object a reference to `id` leads to.
    fn writes(&self, id: ObjectId) -> bool {
        self.replacements.contains_key(&self.place_of(id).0)
    }

    /// Whether this update writes nothing.
    fn is_empty(&self) -> bool {
        self.replacements.is_empty()
    }

    /// A number no object in the file, no addition of the person's and no object of this update
    /// has.
    fn allocate(&mut self) -> ObjectId {
        let number = self.next;
        self.next = self.next.saturating_add(1);
        ObjectId {
            number,
            generation: 0,
        }
    }

    /// The value a reference to `id` leads to now, whatever kind it is.
    fn current_object(&self, id: ObjectId) -> Object {
        self.place_of(id).1
    }

    /// The dictionary `entry` leads to, and the object it is where it is one of its own.
    ///
    /// The object is named only where it holds a dictionary, because it is where a writer puts the
    /// dictionary back. A reference to an undefined object is §7.3.10's null, and defining that
    /// object would give a meaning to every other reference the file has to it; so the writer
    /// states the dictionary where the reference was (ADR 10335).
    pub(super) fn held(&self, entry: Option<&Object>) -> (Option<ObjectId>, Option<Dictionary>) {
        match entry {
            Some(Object::Reference(id)) => {
                let dict = self.current(*id);
                (dict.is_some().then_some(*id), dict)
            }
            other => (None, other.and_then(Object::as_dict).cloned()),
        }
    }

    /// The dictionary a reference to `id` leads to now, where it leads to one.
    pub(super) fn current(&self, id: ObjectId) -> Option<Dictionary> {
        self.current_object(id).as_dict().cloned()
    }

    /// Writes a toggling button's `/AS`, the appearance state its new value selects.
    ///
    /// ISO 32000-2 §12.7.5.2.3, which §12.7.5.2.4 repeats for a radio button:
    ///
    /// > The value of the V key shall also be the value of the AS key. If they are not equal, then
    /// > the value of the AS key shall be used instead of the V key to determine which appearance
    /// > to use.
    ///
    /// So an update that wrote `/V` alone left a ticked box drawn unticked by every reader,
    /// this one included, the moment the file was opened again (ADR 1453). The state is the value
    /// where this widget's `/AP` `/N` holds an appearance of that name, and `Off` where it does not
    /// — which is how one widget of a radio set is on and its siblings, sharing the field's
    /// value, are off. A widget whose `/N` is not a dictionary of states has nothing to select
    /// among and is left as it is.
    fn write_state(
        &mut self,
        document: &Document,
        widget: ObjectId,
        as_read: &Dictionary,
        source: FieldValue<'_>,
        value: Option<&Object>,
    ) {
        // The `/AS` the view drew is the one written (ADR 3310): `Field::is_on` is where the view
        // decides which button of a set is on — §12.7.5.2.3's "at most one radio button in a
        // field shall be set at a time" where `RadiosInUnison` is clear — and a save that tested
        // only the `/AP` key would write the state on every button sharing the name.
        let drawn_on =
            crate::appearance::Field::read(document, as_read, source).is_on(document, as_read);
        let Some(mut widget_dict) = self.current(widget) else {
            return;
        };
        let normal = document
            .get_key(&widget_dict, "AP")
            .as_dict()
            .map(|appearances| document.get_key(appearances, "N"));
        let Some(Object::Dictionary(states)) = normal else {
            return;
        };
        let on = value
            .map(state_name)
            .and_then(|name| name.as_name().cloned())
            .filter(|name| {
                drawn_on
                    && name.as_bytes() != b"Off"
                    && states.iter().any(|(state, _)| state == name)
            });
        let state = on.unwrap_or_else(|| Name::new(&b"Off"[..]));
        widget_dict.insert(Name::new(&b"AS"[..]), Object::Name(state));
        self.put(widget, Object::Dictionary(widget_dict));
    }

    /// Writes §12.7.4.3's appearance stream for a widget whose value this update changed.
    ///
    /// The clause states where it goes and nothing about who writes it out:
    ///
    /// > The new appearance stream becomes the normal appearance ( N ) in the appearance
    /// > dictionary associated with the field's widget annotation
    ///
    /// — which is the same sentence whether the stream is constructed for one render or kept in
    /// the file, and the difference is only whether the next reader has to do it again.
    ///
    /// The bytes are the ones this program would *draw*, from
    /// [`crate::appearance::for_saving`], so a saved file shows what the viewer showed. The
    /// dictionary of whatever stream was there is kept, so that `/Matrix` and anything else its
    /// producer stated survives; its object number is not, because another widget may draw it
    /// (ADR 3953). A stored `/R` or `/D` is rewritten beside `/N` or removed (ADR 3954).
    ///
    /// A widget this cannot produce a stream for — and one it can produce only part of — goes on
    /// [`Self::owed`], which is what Table 224's flag is for and what [`Written::unconstructed`]
    /// names. Writing a stream that is missing a glyph *and* setting the flag says both true
    /// things: here is what could be laid out, and it is not all of it.
    fn write_appearance(
        &mut self,
        document: &Document,
        widget: ObjectId,
        dict: &Dictionary,
        value: FieldValue<'_>,
        displayed: Option<&Displayed>,
        scripted: &[Property],
    ) {
        let built = match crate::appearance::for_saving(
            document,
            dict,
            value,
            displayed,
            scripted,
            &mut self.subset_names,
        ) {
            crate::appearance::ForSaving::Stream(built) => built,
            crate::appearance::ForSaving::States(states) => {
                self.write_states(document, widget, states);
                return;
            }
            crate::appearance::ForSaving::Selected => return,
            crate::appearance::ForSaving::Owed => {
                self.owed.push(widget);
                return;
            }
        };
        if built.normal.report.is_some() {
            self.owed.push(widget);
        }

        // A new object rather than the producer's number, for the reason [`Self::write_states`]
        // gives: one stream may be every blank field's appearance in a generated form, and §7.5.6's
        // update replacing it would draw this value in all of them (ADR 3953).
        let normal = self.allocate();
        let mut stream = self.form_stream(built.normal);
        // A document claiming PDF/UA is given the face its value was drawn in as the `/DA` font's
        // program where that font embeds none (A2096, A2116, ADRs 5118, 5341, 5493), and loses
        // the claim by name where a font the text shows is still unembedded (ADR 4989) — by the
        // licence's name where a machine's face forbade embedding, since that is the reason.
        let claims = self.claims_accessibility(document);
        if claims {
            let forbidden;
            (stream, forbidden) = self.embed_shipped_faces(document, stream);
            if shows_an_unembedded_font(document, self, &stream) {
                self.unshown(if forbidden {
                    crate::pdfua::Unshown::FieldFontEmbeddingForbidden
                } else {
                    crate::pdfua::Unshown::FieldFontNotEmbedded
                });
            }
        }
        self.put(normal, stream);
        let Some(mut widget_dict) = self.current(widget) else {
            return;
        };
        let mut appearances = document
            .get_key(&widget_dict, "AP")
            .as_dict()
            .cloned()
            .unwrap_or_default();
        // Table 170's `/N` is "the annotation's normal appearance"; a widget with one state has it
        // as the stream itself rather than as a subdictionary of states.
        appearances.insert(Name::new(&b"N"[..]), Object::Reference(normal));
        for (key, rebuilt) in built.others {
            match rebuilt {
                Some(rebuilt) => {
                    let id = self.allocate();
                    let mut stream = self.form_stream(rebuilt);
                    if claims {
                        // The `/N` appearance above is the one whose fonts settle the claim.
                        (stream, _) = self.embed_shipped_faces(document, stream);
                    }
                    self.put(id, stream);
                    appearances.insert(Name::new(key.as_bytes()), Object::Reference(id));
                }
                None => {
                    appearances.remove(key);
                }
            }
        }
        // Written onto the widget itself, because an appearance dictionary held indirectly may be
        // another widget's too.
        widget_dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearances));
        self.put(widget, Object::Dictionary(widget_dict));
    }

    /// Wraps each appearance stream this update wrote for `widget` — Table 170's `/N`, `/R` and
    /// `/D` where each is a stream — in [`spoken_in`]'s sequence. A stream the update did not
    /// write is the producer's, and is left as it is.
    fn speak(&mut self, widget: ObjectId, language: &str) {
        let Some(widget_dict) = self.current(widget) else {
            return;
        };
        let Some(appearances) = widget_dict.get("AP").and_then(Object::as_dict) else {
            return;
        };
        for key in ["N", "R", "D"] {
            let Some(id) = appearances.get(key).and_then(Object::as_reference) else {
                continue;
            };
            let Some(Object::Stream(stream)) = self.replacements.get(&id) else {
                continue;
            };
            let mut content = stream.data.to_vec();
            spoken_in(&mut content, language);
            let mut dict = stream.dict.clone();
            dict.insert(
                Name::new(&b"Length"[..]),
                Object::Integer(i64::try_from(content.len()).unwrap_or(i64::MAX)),
            );
            let spoken = Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
                dict,
                data: content.into(),
                decryption_failed: false,
            }));
            self.put(id, spoken);
        }
    }

    /// Writes a toggling button's constructed states as its appearance dictionary's (ADR 1676).
    ///
    /// Table 170 gives `/N` "either a single appearance stream or an appearance subdictionary",
    /// and §12.7.5.2.3 puts a check box's states in the second, so each state is a new stream
    /// object under its own name. New rather than the producer's numbers, because a generated
    /// form shares one `Off` stream among many widgets, and replacing it would redraw them all.
    ///
    /// `/R` and `/D`, where the widget states them, name the same states: Table 170 makes each
    /// default to "the value of the N entry", and a constructed widget draws one appearance per
    /// state whatever the pointer does, so a stored rollover or down state would show the
    /// producer's glyph the moment the box is touched. The appearance dictionary is written onto
    /// the widget itself, because a dictionary held indirectly may be another widget's too.
    fn write_states(
        &mut self,
        document: &Document,
        widget: ObjectId,
        saved: crate::appearance::SavedStates,
    ) {
        if saved.states.iter().any(|(_, built)| built.report.is_some()) {
            self.owed.push(widget);
        }
        let mut states = Dictionary::new();
        for (name, built) in saved.states {
            let id = self.allocate();
            let stream = self.form_stream(built);
            self.put(id, stream);
            states.insert(name, Object::Reference(id));
        }
        let Some(mut widget_dict) = self.current(widget) else {
            return;
        };
        let mut appearances = document
            .get_key(&widget_dict, "AP")
            .as_dict()
            .cloned()
            .unwrap_or_default();
        for key in ["R", "D"] {
            if appearances.get(key).is_some() {
                appearances.insert(
                    Name::new(key.as_bytes()),
                    Object::Dictionary(states.clone()),
                );
            }
        }
        appearances.insert(Name::new(&b"N"[..]), Object::Dictionary(states));
        widget_dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearances));
        self.put(widget, Object::Dictionary(widget_dict));
    }

    /// A built appearance as the form `XObject` §8.10.2 defines, its dictionary the one it replaces
    /// where there was one.
    fn form_stream(&mut self, built: crate::appearance::SavedStream) -> Object {
        let mut stream_dict = built.replaces.unwrap_or_default();
        // §8.10.2's three required entries, plus the resources §12.7.4.3 builds from `/DR`.
        stream_dict.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"XObject"[..])),
        );
        stream_dict.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(&b"Form"[..])),
        );
        stream_dict.insert(
            Name::new(&b"BBox"[..]),
            Object::Array(
                built
                    .bbox
                    .iter()
                    .map(|edge| Object::Real(f64::from(*edge)))
                    .collect(),
            ),
        );
        let resources = promote_resource_streams(self, built.resources);
        stream_dict.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
        stream_dict.insert(
            Name::new(&b"Length"[..]),
            Object::Integer(i64::try_from(built.content.len()).unwrap_or(i64::MAX)),
        );
        // The bytes written are the decoded ones, so whatever the old stream said it was encoded
        // with is now a lie about it. §7.4's `/Filter` and `/DecodeParms` go with the data they
        // described — a stream keeping a `/FlateDecode` it no longer has would not decode at all.
        stream_dict.remove("Filter");
        stream_dict.remove("DecodeParms");
        Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
            dict: stream_dict,
            data: built.content.into(),
            decryption_failed: false,
        }))
    }
}

/// The object a widget's value belongs on, walking §12.7.4.1's `/Parent` chain.
///
/// Three stopping conditions, whichever the walk meets first. A dictionary that already states a
/// `/V` is the one whose value the inheritance is reading, so replacing it is replacing what the
/// widget shows. A dictionary that states a `/T` is the widget's own *terminal field*: §12.7.4.1
/// gives a field its value and lets its kids that are widgets inherit it, so the first partial
/// name on the chain is the field the value is the value of, and a `/V` stated above it belongs to
/// a nonterminal field whose other terminal fields inherit it too — writing one field's value there
/// would rewrite its siblings' (ISO 32000-2 Table 226, `/V` and `/DV`; ADR 2995). A dictionary that states a
/// `/FT` is the field where a chain names no partial name — Table 226 makes the type an entry of
/// the field rather than of its widgets — and where nothing in the chain has a value yet, the field
/// is where one belongs: writing it onto one widget of a field with several would leave the others
/// reading the old inheritance.
///
/// The chain is followed to its top, which §12.7.4.1 asks; one that returns to a field it has
/// passed stops where the cycle is found, at the last object the walk reached (ADR 2448).
fn holder(document: &Document, widget: ObjectId, dict: Dictionary) -> (ObjectId, Dictionary) {
    let fetch = |id: ObjectId| document.value_of(id).as_dict().cloned();
    let mut last = (widget, Dictionary::new());
    for (id, current) in Ancestors::from((Some(widget), dict), fetch) {
        // A parent written inside its child has no object a value could be written onto.
        let Some(id) = id else {
            break;
        };
        let stops = !document.get_key(&current, "V").is_null()
            || current.get("T").is_some()
            || current.get("FT").is_some();
        last = (id, current);
        if stops {
            break;
        }
    }
    last
}

/// The nearest object on §12.7.4.1's `/Parent` chain, from `field` upwards, that states the `/V`
/// the field inherits, or `None` where no object on the chain states one.
fn value_owner(
    document: &Document,
    field: ObjectId,
    dict: Dictionary,
) -> Option<(ObjectId, Dictionary)> {
    let fetch = |id: ObjectId| document.value_of(id).as_dict().cloned();
    for (id, current) in Ancestors::from((Some(field), dict), fetch) {
        if !document.get_key(&current, "V").is_null() {
            // A parent written inside its child has no object the removal could be written onto.
            return id.map(|id| (id, current));
        }
    }
    None
}

/// The terminal fields below `owner` that inherit its `/V`, by §12.7.4.1: each kid that states a
/// partial name and no `/V` of its own, followed down to the fields whose kids are widgets. A kid
/// reached twice is read once, so a `/Kids` cycle ends (ADR 2448).
fn inheriting_fields(document: &Document, owner: &Dictionary) -> Vec<ObjectId> {
    let kids = |dict: &Dictionary| -> Vec<ObjectId> {
        document
            .get_key(dict, "Kids")
            .as_array()
            .map_or_default(|kids| kids.iter().filter_map(Object::as_reference).collect())
    };
    let named = |id: ObjectId| {
        document
            .value_of(id)
            .as_dict()
            .filter(|dict| dict.get("T").is_some())
            .cloned()
    };
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    let mut pending = kids(owner);
    while let Some(id) = pending.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(dict) = named(id) else {
            continue;
        };
        if !document.get_key(&dict, "V").is_null() {
            continue;
        }
        let below: Vec<ObjectId> = kids(&dict)
            .into_iter()
            .filter(|kid| named(*kid).is_some())
            .collect();
        if below.is_empty() {
            found.push(id);
        } else {
            pending.extend(below);
        }
    }
    found
}

/// §12.8.2.3's withdrawal: the object to rewrite so that `/UR3` is gone, if it has to go.
///
/// > A PDF processor that modifies a PDF, with a UR signature in excess of the rights that are
/// > granted by that signature, should remove that signature prior to writing the newly modified
/// > PDF.
///
/// A `should`, and the only clause in §12.8 that binds this program because it *writes* rather
/// than because it reads. What it modifies is a form field's value, the annotations a person
/// added or retyped, the pages an import added, and then the file itself, so the rights to check
/// are Table 258's `/Form /FillIn` and `/Document /FullSave`, and the right that names each other
/// operation the save carries out (`operations`, from [`ViewState::operations`]); where any is
/// withheld, the signature stops applying to the file this program is about to produce, and
/// leaving it there would leave a statement about bytes nobody signed (ADRs 2995, 10230).
///
/// # What "remove that signature" is, in a file that may only be appended to
///
/// `CLAUDE.md` permits §7.5.6's incremental update and nothing else, so the signature *object*
/// stays in the file — the producer's bytes always do. What is removed is the permissions
/// dictionary's `/UR3` entry, which is the only thing that makes the object a grant: §12.8.6
/// defines a usage rights signature as the one "referred to from the UR3 entry in the
/// permissions dictionary", so a `/Perms` without that key refers to none. The object is
/// unreachable as a usage rights signature the moment the entry is, which is the same
/// construction §7.5.6 uses for a deletion.
///
/// `/Perms` is rewritten where the catalog states it indirectly and the catalog itself where it
/// does not, because an update replaces objects and a direct dictionary has no identity to
/// replace. That is the same distinction `Update::owe_appearances` draws for `/AcroForm`.
///
/// # Measured, not assumed: the condition has no members in the corpus
///
/// Four of the 974 documents carry a `/UR3` — `160F-2019.pdf`, `issue6127.pdf`,
/// `prefilled_f1040.pdf` and `xfa_filled_imm1344e.pdf` — and **all four grant `/Form /FillIn`
/// and `/Document /FullSave`**, which is precisely what this program does. All four also come
/// out `/P false` — two say so and two leave it to Table 258's default — and that entry says
/// outright that "any possible restriction may be ignored", so the arrays are not even reached.
/// Nothing this program can do to a corpus document exceeds its rights, and this function
/// returns `None` for all four. It is written because the
/// clause is, not because a file asked — trap 11's discipline with the answer the other way up.
/// ADR 0159, and ADR 2995 for the annotation rights.
fn withdrawn_usage_rights(
    document: &Document,
    update: &Update,
    operations: &[Operation],
    reordered: bool,
) -> Option<(ObjectId, Dictionary)> {
    use pdf_signature::signature::Right;

    let rights = pdf_signature::signature::permissions(document).usage_rights?;
    // Table 258 has a right for no change of the pages' order, so one is in excess of any (ADR 11675).
    if !reordered
        && rights.grants(Right::FillInForm)
        && rights.grants(Right::FullSave)
        && operations
            .iter()
            .all(|operation| rights.permits(*operation))
    {
        return None;
    }
    // As the update has it, where an earlier rewrite — §7.11.4's tree holder — replaced it: two
    // rewrites of one object compose only if the second reads the first. A catalog the trailer
    // states *directly* is nobody's replacement and has no number to be replaced under, so
    // `Document::catalog` still answers for that one and this function still withdraws from it.
    let root = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference);
    let catalog = root
        .and_then(|id| update.current(id))
        .or_else(|| document.catalog().ok())?;
    if let Some(id) = catalog.get("Perms").and_then(Object::as_reference) {
        let mut perms = update.current(id)?;
        perms.remove("UR3");
        return Some((id, perms));
    }
    let id = root?;
    let mut catalog = catalog;
    let mut perms = catalog.get("Perms")?.as_dict().cloned()?;
    perms.remove("UR3");
    catalog.insert(Name::new(&b"Perms"[..]), Object::Dictionary(perms));
    Some((id, catalog))
}

/// Writes the constructed appearance of an annotation a person added into its `/AP`.
///
/// ADR 0130's argument, one clause over: this program can produce the bytes, so a file that
/// carried the annotation without them would be asking the next reader to do work this one has
/// already done — and a reader that constructs nothing would show the page unmarked. The bytes
/// are the ones this program draws, so writing them states no new opinion about the file.
///
/// **`/BBox` is the annotation's own `/Rect`**, and that is not a coincidence to be tidied away.
/// §12.5.6.10's `/QuadPoints` is "in default user space", so the marks `crate::appearance`
/// constructs are already in the page's coordinates; §12.5.5's algorithm maps a form's `/BBox`
/// onto its `/Rect`, and giving it the same rectangle twice makes that map the identity. Any
/// other box would move the marks off the words they are over.
///
/// Silent where the construction produces nothing — there is no such markup, since
/// `ViewState::add_markup` refuses an empty set of quadrilaterals and Table 166's `/C` is always
/// written.
///
/// **An annotation with no `/AP` is not legal from a writer, and Table 166 says so**: "\[a] PDF
/// writer shall include an appearance dictionary when writing or updating the PDF file except for
/// the two cases listed below", the two being a `/Rect` whose opposite corners coincide and a
/// `/Subtype` of `Popup`, `Projection` or `Link`. Errata Collection 3's Issue #22 moves the same
/// requirement into the entry's own column ("Required except for conditions listed below (PDF
/// 2.0)"). A markup this function is called for is none of the exceptions, which is why writing the
/// appearance is obligatory here rather than a courtesy — and the window a person's note is given
/// (`ViewState::add_note`) is the second exception by name, so it is written without one. The one construction that is not written
/// is one whose text could not be laid out, and `false` says so, for [`Written::unappeared`] to
/// name, as [`ViewState::write_retypings`] does for a retyped note; a face whose licence forbids
/// embedding is never offered to the layout (ADR 2548), so that is not a cause.
fn write_added_appearance(document: &Document, update: &mut Update, dict: &mut Dictionary) -> bool {
    // An annotation that arrived with an appearance of its own keeps it. §12.7.8.3.4's
    // annotations are the one kind that does — they carry the producer's `/AP`, copied whole —
    // and constructing over it would replace another producer's marks with this program's, which
    // is the line `CLAUDE.md`'s exclusion draws. The streams become objects here for
    // [`ViewState::write_imported_appearances`]'s reason: §7.3.8.1 requires it of a file.
    if let Some(stated) = dict.get("AP").cloned() {
        // Its subsets are named against the file's, as an imported field's are (ADR 2862).
        let named = update.subset_names.name_imported(document, stated);
        dict.insert(Name::new(&b"AP"[..]), promote_streams(update, named));
        return true;
    }
    let Some(subtype) = document
        .get_key(dict, "Subtype")
        .as_name()
        .map(|name| name.as_bytes().to_vec())
    else {
        return true;
    };
    if subtype == b"Popup" {
        return true;
    }
    let Some(rect) = crate::annotation::rectangle(document, dict, "Rect") else {
        return true;
    };
    let built = crate::appearance::construct(
        document,
        dict,
        &subtype,
        AnnotationView::default(),
        rect,
        &crate::variable_text::LayoutFonts::new(document),
    );
    // A value set in a face from this machine is written with the face subset and embedded
    // (ADR 1425); the layout offers no face whose licence forbids that (ADR 2548), so a refusal
    // here is a face whose program could not be read back.
    let Ok(resources) =
        crate::variable_text::for_a_file_in(document, &built.resources, &mut update.subset_names)
    else {
        return false;
    };
    // No content and a report is a layout that declined — text no face this program may write
    // covers — and is the shortfall `false` names. No content and no report is an annotation
    // that draws nothing, and the clause still asks for its appearance dictionary: an empty form
    // `XObject` states exactly that, as `appearance::for_annotation` writes it (ADR 7301).
    let content = match built.content {
        Some(content) => content,
        None if built.report.is_none() => Vec::new(),
        None => return false,
    };
    let resources = promote_resource_streams(update, resources);
    let id = update.allocate();
    update.put(
        id,
        crate::appearance::form_xobject(rect, resources, content),
    );
    let mut appearances = Dictionary::new();
    appearances.insert(Name::new(&b"N"[..]), Object::Reference(id));
    dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearances));
    true
}

/// A form's resources with every stream inside them given a number in this update.
///
/// §7.3.8.1 for the fonts [`crate::variable_text::for_a_file_in`] writes around a face from this
/// machine: the program, its `/CIDToGIDMap` and its `/ToUnicode` are streams held directly in
/// their dictionaries until a writer numbers them (ADR 1425).
fn promote_resource_streams(update: &mut Update, resources: Dictionary) -> Dictionary {
    match promote_streams(update, Object::Dictionary(resources)) {
        Object::Dictionary(resources) => resources,
        // `promote_streams` of a dictionary answers a dictionary; an empty one is the only
        // harmless answer to a case that cannot arise.
        _ => Dictionary::new(),
    }
}

/// Where a page added to a document goes in its tree: after the last one.
struct TreeEnd {
    /// The last page's index.
    last: usize,
    /// The last page.
    anchor: ObjectId,
    /// The nodes above it, nearest first, up to the catalog's `/Pages`.
    chain: Vec<ObjectId>,
    /// The nearest of them.
    parent: ObjectId,
}

impl TreeEnd {
    /// `None` where the last page names no node under the catalog's `/Pages`.
    fn of(document: &Document, pages: &crate::page::Pages<'_>) -> Option<Self> {
        let last = pages.len().checked_sub(1)?;
        let anchor = pages.get(last)?.id?;
        let chain = crate::page_tree_edit::ancestry(document, anchor);
        let root = document
            .catalog()
            .ok()
            .and_then(|catalog| catalog.get("Pages").and_then(Object::as_reference));
        let parent = *chain.first()?;
        let place = |id: ObjectId| document.place_of(id).0;
        (chain.last().copied().map(place) == root.map(place)).then_some(Self {
            last,
            anchor,
            chain,
            parent,
        })
    }

    /// Puts the pages `placed` into the tree behind the last one; answers whether it takes them.
    fn takes(&self, document: &Document, placed: &[ObjectId], update: &mut Update) -> bool {
        let splice = crate::page_tree_edit::Splice {
            anchor: self.anchor,
            index: self.last,
            before: false,
            placed,
        };
        let mut nodes = BTreeMap::new();
        let taken =
            crate::page_tree_edit::splice_into_tree(document, &self.chain, splice, &mut nodes);
        if taken.is_err() {
            return false;
        }
        for (id, node) in nodes {
            update.put(id, node);
        }
        true
    }
}

/// Whether [`ViewState::write_appended_pages`] will find a place in the tree for a page added.
///
/// Asked before a page of a second file is supplied, whose fields join the form: a file saved with
/// the fields and without the page would hold a form nobody can see.
pub(super) fn takes_a_page(document: &Document, pages: &crate::page::Pages<'_>) -> bool {
    // The form that lists its fields is the catalog's, which is written under its own number.
    let catalog = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference);
    catalog.is_some()
        && TreeEnd::of(document, pages).is_some_and(|end| {
            let splice = crate::page_tree_edit::Splice {
                anchor: end.anchor,
                index: end.last,
                before: false,
                placed: &[],
            };
            crate::page_tree_edit::splice_into_tree(
                document,
                &end.chain,
                splice,
                &mut BTreeMap::new(),
            )
            .is_ok()
        })
}

/// A page of this document as [`ViewState::write_appended_pages`] writes it again: its own
/// dictionary with `/Type` `Page` — a `/Templates` page states `Template` (§12.7.7). Its
/// `/Annots` stay for `template_widgets` to copy. What it is written without is said in
/// `left_out`, under the page `number` it becomes.
fn named_page_written(
    mut dict: Dictionary,
    number: usize,
    left_out: &mut Vec<String>,
) -> Dictionary {
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"Page"[..])),
    );
    for key in ["StructParents", "B"] {
        if dict.remove(key).is_some() {
            left_out.push(format!(
                "page {number}, a §12.7.8.3.3 template page, was written without its /{key}, \
                 which names a structure that already names the page it came from"
            ));
        }
    }
    dict
}

/// Gives every stream inside a carried object a number in this update, in place.
///
/// §7.3.8.1: "A stream shall consist of a dictionary followed by zero or more bytes bracketed
/// between the keywords stream … and endstream". A stream is written as an indirect object and
/// nothing else, so a value that crossed from an FDF file as a *direct* stream — which is what
/// `crate::forms_data`'s copy produces, deliberately, since a direct object names nothing —
/// becomes one here, and the reference takes its place.
///
/// Depth-first, so a stream inside another stream's `/Resources` is numbered before the stream
/// that names it. The recursion is bounded by the structure the copy produced, which
/// `crate::forms_data`'s own budget bounded when it was made. ADR 1223.
fn promote_streams(update: &mut Update, value: Object) -> Object {
    match value {
        Object::Stream(stream) => {
            let at = std::sync::Arc::as_ptr(&stream).addr();
            if let Some((_, id)) = update.promoted.get(&at) {
                return Object::Reference(*id);
            }
            let dict = match promote_streams(update, Object::Dictionary(stream.dict.clone())) {
                Object::Dictionary(dict) => dict,
                // `promote_streams` of a dictionary answers a dictionary; this arm cannot be
                // reached and keeping the stream unchanged is the only harmless thing to do.
                _ => stream.dict.clone(),
            };
            let id = update.allocate();
            update.put(
                id,
                Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
                    dict,
                    data: stream.data.clone(),
                    decryption_failed: false,
                })),
            );
            update.promoted.insert(at, (stream, id));
            Object::Reference(id)
        }
        Object::Dictionary(dict) => {
            let mut out = Dictionary::new();
            for (key, entry) in dict.iter() {
                out.insert(key.clone(), promote_streams(update, entry.clone()));
            }
            Object::Dictionary(out)
        }
        Object::Array(items) => Object::Array(
            items
                .iter()
                .cloned()
                .map(|item| promote_streams(update, item))
                .collect(),
        ),
        other => other,
    }
}

/// Table 234's `/I`: `indices` as the entry, or no entry.
///
/// It is written for a single selection too, because it is the only
/// entry that says *which* `/Opt` element was chosen where two of them carry the same
/// label, and Errata Collection 3 opens the entry to choice fields at large rather than
/// to multiple-selection ones (Issue #468). `doc/md/` still prints the wording the
/// erratum struck, so the reading is ADR 0253's and `doc/errata-read.md`'s row for
/// Table 234. An edit that named no options takes it out: an `/I` left standing beside
/// a `/V` it does not describe is a file contradicting itself, and §12.7.5.4's
/// tie-break would then be arbitrating a disagreement this program wrote.
fn state_the_options_chosen(field: &mut Dictionary, indices: Option<&[usize]>) {
    match indices {
        Some(indices) => {
            // "sorted in ascending order", which `set_field` established, and every index
            // is a position in the `/Opt` array it bounded them by — so what is converted
            // here is a `Vec` position and the filter drops nothing on any target this
            // builds for.
            let entries: Vec<Object> = indices
                .iter()
                .filter_map(|index| i64::try_from(*index).ok())
                .map(Object::Integer)
                .collect();
            field.insert(Name::new(&b"I"[..]), Object::Array(entries.into()));
        }
        None => {
            field.remove("I");
        }
    }
}

/// Whether the dictionary a trailer's `/Root` names is a document catalog: one that says so, or one
/// that states the page tree a catalog is there to name. Table 29 requires both entries, and a file
/// that leaves out one of them still has a catalog.
fn is_a_catalog(root: &Dictionary) -> bool {
    root.get("Type")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == b"Catalog")
        || root.get("Pages").is_some()
}

/// [`Update::stamp`] at the instant `at`, where a host has stated one.
pub(super) fn stamp_modified(dict: &mut Dictionary, at: Option<pdf_syntax::Date>) {
    if let Some(at) = at {
        dict.insert(
            Name::new(&b"M"[..]),
            Object::String(crate::attachment::filing::pdf_date(at).into_bytes().into()),
        );
    }
}

/// Table 172's `/CreationDate` on an annotation a person made in this session, at the instant
/// [`stamp_modified`] writes as its `/M`: the host states one instant, the save's, and the
/// annotation was made before it in the same sitting (ADR 9376).
///
/// ISO 32000-2 §12.5.6.2, Table 172's row:
///
/// > The date and time (7.9.4, "Dates") when the annotation was created.
fn stamp_creation(dict: &mut Dictionary, at: Option<pdf_syntax::Date>) {
    if let Some(at) = at {
        dict.insert(
            Name::new(&b"CreationDate"[..]),
            Object::String(crate::attachment::filing::pdf_date(at).into_bytes().into()),
        );
    }
}

/// Has an annotation the file states say `text`, which a person typed over it.
///
/// Tables 172 and 177 make `/RC` the text a popup shows and a free text appearance is generated
/// from, and §12.5.6.2's NOTE 1 expects it to say what `/Contents` says; the producer's rich text
/// says what the person just replaced, so it goes, and its formatting with it (review 2379-N01, ADR
/// 5560). `/DS` stays: it is the style the plain text was drawn in.
pub(super) fn retype(dict: &mut Dictionary, text: &str) {
    dict.insert(Name::new(&b"Contents"[..]), contents_string(text));
    dict.remove("RC");
}

/// Table 166's `/Contents` as a writer states it, with each paragraph break a carriage return.
///
/// ISO 32000-2 §12.5.6.2, of the text a markup annotation carries. Issue #90 (published on
/// pdf-issues.pdfa.org, ISO approved) inserts `providing the Contents key, if`, so the sentence
/// reads *When providing the Contents key, if separating text into paragraphs, a CARRIAGE RETURN
/// (0Dh) shall be used and not, for example, a LINE FEED character (0Ah).*
///
/// A person's editor ends a line with whatever its platform does, so a line feed, and a carriage
/// return followed by a line feed, each become the one carriage return the clause asks for.
pub(super) fn contents_string(text: &str) -> Object {
    let paragraphs = text.replace("\r\n", "\r").replace('\n', "\r");
    Object::String(pdf_syntax::text_string::encode_text_string(&paragraphs).into())
}

/// Wraps an appearance's `content` in ISO 32000-2 §14.9.2.1's marked-content sequence "with a Span
/// tag" whose property list states `language`: "\[a] language identifier attached to a
/// marked-content sequence with the Span tag specifies the language for all text in the sequence"
/// (§14.9.2.3). Outside §12.7.4.3's `/Tx` sequence, which stays whole inside it.
///
/// The marks are the person's text and the producer's element is left as it was: the sequence
/// carries no `/MCID`, so it is no content item of the structure tree, and within the element that
/// references the annotation a nested marked-content sequence's specification is the one that
/// applies (§14.9.2.3's second item). `language` is a tag's shape, letters, digits and hyphens,
/// so it is written into the literal string as it is. ADR 4958.
fn spoken_in(content: &mut Vec<u8>, language: &str) {
    let mut wrapped = format!("/Span <</Lang ({language})>> BDC\n").into_bytes();
    wrapped.append(content);
    wrapped.extend_from_slice(b"\nEMC\n");
    *content = wrapped;
}

/// Replaces the appearance of a free text annotation whose `/Contents` a person retyped.
///
/// [`ViewState::write_retypings`] carries the argument for replacing rather than splicing and for
/// building the stream dictionary afresh. What is here is the two places the new stream can go:
/// over the object Table 170's `/N` already names, where the file states one indirectly — so the
/// update replaces an object rather than adding one and orphaning another — and into a new object
/// otherwise.
///
/// `text` is passed beside the dictionary rather than read back out of it because an empty string
/// is a decision: [`crate::appearance`] falls back to Table 177's `/RC` where `/Contents` says
/// nothing, and a person who took the text out has not asked for the rich text underneath it.
///
/// Returns whether the annotation ends this update showing what it says. `false` is the one case
/// that is a shortfall — the text could not be laid out, so the annotation is written with no
/// appearance at all and the next reader constructs from Table 177's Required `/DA`. A note whose
/// text a person removed draws nothing, owes nothing and is `true`, written with an empty stream
/// because §12.5.2 asks every annotation outside its two exceptions for an appearance dictionary.
fn write_retyped_appearance(
    document: &Document,
    update: &mut Update,
    dict: &mut Dictionary,
    text: &str,
    language: Option<&str>,
) -> bool {
    let Some(rect) = crate::annotation::rectangle(document, dict, "Rect") else {
        return false;
    };
    let view = AnnotationView {
        contents: Some(text),
        ..AnnotationView::default()
    };
    let built = crate::appearance::construct(
        document,
        dict,
        b"FreeText",
        view,
        rect,
        &crate::variable_text::LayoutFonts::new(document),
    );
    // A value set in a face from this machine is written with the face subset and embedded (ADR
    // 1425), and the layout offers no face whose licence forbids that (ADR 2548); a face whose
    // program could not be read back leaves the annotation owing its appearance, as a layout that
    // declined does.
    let resources =
        crate::variable_text::for_a_file_in(document, &built.resources, &mut update.subset_names)
            .ok();
    // A note a person emptied, with no border, draws nothing and owes nothing; Table 166 still
    // asks for its appearance dictionary, and an empty stream is the one that says what the
    // annotation now states (ADR 7301).
    let content = match built.content {
        Some(content) => Some(content),
        None if built.report.is_none() => Some(Vec::new()),
        None => None,
    };
    let (Some(mut content), Some(resources)) = (content, resources) else {
        // Table 177 makes `/AP` decisive over `/DA`, so a stream that draws the producer's text is
        // exactly what an annotation that no longer says it must not keep.
        dict.remove("AP");
        return false;
    };
    if let Some(language) = language {
        spoken_in(&mut content, language);
    }
    let resources = promote_resource_streams(update, resources);
    // A new object, as a widget's is (ADR 3953): another note may name the producer's stream.
    let id = update.allocate();
    update.put(
        id,
        crate::appearance::form_xobject(rect, resources, content),
    );
    let mut appearances = Dictionary::new();
    appearances.insert(Name::new(&b"N"[..]), Object::Reference(id));
    dict.insert(Name::new(&b"AP"[..]), Object::Dictionary(appearances));
    true
}

/// A field's `/V` as the file states it (`update` `None`) or as the update leaves it, inherited
/// up §12.7.4.1's `/Parent` chain from `widget`, references resolved; `Null` where no
/// dictionary of the chain states one.
fn inherited_value(document: &Document, update: Option<&Update>, widget: ObjectId) -> Object {
    let read = |id: ObjectId| match update {
        Some(update) => update.current_object(id),
        None => document.value_of(id),
    };
    let fetch = |id: ObjectId| read(id).as_dict().cloned();
    let Some(start) = fetch(widget) else {
        return Object::Null;
    };
    for (id, dict) in Ancestors::from((Some(widget), start), fetch) {
        // Read by reference only, as an update replaces objects and not what is written inside
        // them.
        if id.is_none() {
            break;
        }
        match dict.get("V") {
            Some(Object::Reference(value)) => return read(*value),
            Some(Object::Null) | None => {}
            Some(value) => return value.clone(),
        }
    }
    Object::Null
}

/// A `/V` in the terms an XFA data value needs; `None` for a value of a type no field states.
///
/// This is where a field's PDF value meets the XFA crate, which names no PDF object (A1607,
/// review 2489-Z07): a text string is [`Change::Text`](crate::xfa::Change::Text), an array of
/// them a multiple selection, §12.7.5.2.3's `Off` is [`Change::Off`](crate::xfa::Change::Off),
/// any other name a button turned on with the export value below, and a `/V` removed — §12.7.6.3's
/// reset where there is no `/DV` — is [`Change::Cleared`](crate::xfa::Change::Cleared).
///
/// The data value is the value a submission exports, by the same two mappings
/// (`crate::submission`'s `button_export` and `choice_export`, ADR 3312): a button's name becomes
/// Table 230's `/Opt` element for the widget whose `/AP` `/N` holds the state, and a choice's
/// displayed label becomes §12.7.5.4's export value. XFA 3.3's `items` element is why the second
/// is the export value — where a choice list has two lists, "the value in the first column with
/// \[save] set is saved" (Template Reference, `items`) — and reading a two-element `/Opt` entry's
/// export value as that column is this program's reading of a hybrid form, which XFA 3.3 does not
/// state.
fn xfa_change(
    document: &Document,
    update: &Update,
    widgets: &[ObjectId],
    value: &Object,
) -> Option<crate::xfa::Change> {
    use crate::xfa::Change;
    let text = |object: &Object| match document.resolve(object) {
        Object::String(bytes) => Some(pdf_syntax::text_string(&bytes)),
        _ => None,
    };
    let choice = || {
        let first = widgets.first()?;
        let dict = update.current(*first)?;
        let field = crate::appearance::Field::read(document, &dict, FieldValue::Stored);
        if !matches!(
            field.kind,
            Some(crate::appearance::FieldKind::Choice { .. })
        ) {
            return None;
        }
        let indices: Option<Vec<usize>> = inherited_entry(document, update, *first, "I")
            .as_array()
            .and_then(|items| {
                items
                    .iter()
                    .map(|item| {
                        document
                            .integer(item, pdf_syntax::Site::WholeFile)
                            .and_then(|index| usize::try_from(index).ok())
                    })
                    .collect()
            });
        Some(crate::submission::choice_export(
            document,
            &crate::form::options(document, &field),
            value,
            indices.as_deref(),
        ))
    };
    let exported = choice().unwrap_or_else(|| value.clone());
    Some(match &exported {
        Object::Null => Change::Cleared,
        Object::String(bytes) => Change::Text(pdf_syntax::text_string(bytes)),
        Object::Array(items) => Change::Choices(items.iter().map(text).collect::<Option<_>>()?),
        Object::Name(state) if state.as_bytes() == crate::appearance::OFF => Change::Off,
        Object::Name(state) => {
            let has_state = |widget: &ObjectId| {
                update.current(*widget).is_some_and(|dict| {
                    let appearances = document.get_key(&dict, "AP");
                    appearances.as_dict().is_some_and(|appearances| {
                        document
                            .get_key(appearances, "N")
                            .as_dict()
                            .is_some_and(|states| {
                                states
                                    .iter()
                                    .any(|(name, _)| name.as_bytes() == state.as_bytes())
                            })
                    })
                })
            };
            let options = widgets.first().map_or(Object::Null, |first| {
                inherited_entry(document, update, *first, "Opt")
            });
            let export = crate::submission::button_export(
                document,
                &options,
                widgets.iter().position(has_state),
            );
            Change::On(
                export.unwrap_or_else(|| String::from_utf8_lossy(state.as_bytes()).into_owned()),
            )
        }
        _ => return None,
    })
}

/// An inheritable entry up the `/Parent` chain, read through the update.
fn inherited_entry(document: &Document, update: &Update, widget: ObjectId, key: &str) -> Object {
    let fetch = |id: ObjectId| update.current(id);
    let Some(start) = fetch(widget) else {
        return Object::Null;
    };
    for (id, dict) in Ancestors::from((Some(widget), start), fetch) {
        if id.is_none() {
            break;
        }
        let value = document.get_key(&dict, key);
        if !value.is_null() {
            return value;
        }
    }
    Object::Null
}

/// The stream `id` with `data` as its decoded bytes: its dictionary kept, and §7.4's `/Filter`
/// and `/DecodeParms` removed with the encoding they described, as `Update::form_stream` does.
fn replaced_stream(document: &Document, id: ObjectId, data: Vec<u8>) -> Object {
    let mut dict = document
        .value_of(id)
        .as_stream()
        .map_or_default(|stream| stream.dict.clone());
    dict.remove("Filter");
    dict.remove("DecodeParms");
    plain_stream(dict, data)
}

/// A stream of `data` as it stands, under `dict` with its `/Length`.
fn plain_stream(mut dict: Dictionary, data: Vec<u8>) -> Object {
    dict.insert(
        Name::new(&b"Length"[..]),
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// The fields whose appearance the update leaves to the next reader, each once.
///
/// Named by field rather than by widget, because that is what a person typed into: a field
/// §12.7.4.1 spreads over two widgets is one name and one sentence.
fn fields_owed(document: &Document, update: &Update) -> Vec<String> {
    let mut names: Vec<String> = update
        .owed
        .iter()
        .map(|widget| field_name_of(document, *widget))
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// Whether a reference to `id` leads to the object one of `objects` leads to.
fn names_one_of(document: &Document, id: ObjectId, objects: &[ObjectId]) -> bool {
    objects.iter().any(|one| document.same_object(id, *one))
}

/// What becomes of the files whose entries the update took out of the tree, asked of the document
/// as the update leaves it: what nothing names any more joins `freed`, and what something does is
/// answered with what names it ([`crate::attachment::filing::let_go`]).
fn let_go_of(
    document: &Document,
    update: &Update,
    (unfiled, left): (&[Entry], &[Entry]),
    freed: &mut Vec<ObjectId>,
) -> Vec<(String, String)> {
    let gone: BTreeSet<ObjectId> = freed.iter().copied().collect();
    let stated = |id: ObjectId| {
        if gone.contains(&id) {
            Object::Null
        } else {
            update.stated(id)
        }
    };
    let answer = crate::attachment::filing::let_go(document, &stated, unfiled, left);
    freed.extend(answer.freed.into_iter().filter(|id| {
        // An object this update writes is in use.
        !gone.contains(id) && !update.replacements.contains_key(id)
    }));
    answer.still_named
}

/// Takes each deleted annotation's §14.7.5.3 object reference out of the structure element that
/// holds it, in the same update, and answers the references that were objects of their own, for
/// the caller to free with the annotation, and the deleted annotations a reference to which may be
/// left where the bounded search did not reach (ADRs 8165, 8245).
///
/// Table 358 makes `/Obj` "(Required; shall be an indirect reference)", and §7.3.10 reads a
/// reference to a free object as `null`; a reference left naming the freed annotation would be an
/// object reference without its required object. The element is found the way §14.7.5.4 says an
/// object finds it: the annotation's `/StructParent` is the parent tree key whose value is "an
/// indirect reference to the parent structure element". The element keeps every other content
/// item, and an element left with none states no `/K`, which Table 355 makes optional. The parent
/// tree's entry for the key is left: it names an element that still exists, and no object holds
/// the key any more.
///
/// An annotation that states no `/StructParent`, or whose key leads to an element that does not
/// name it, has broken Table 359's "\[r]equired for all objects that are structural content items"
/// if any element names it at all, and the half still standing is the element's own `/K`, which
/// §14.7.5.3 has identify the object. So those annotations are searched for, from the root,
/// through [`crate::structure::Tree::reference_holders`]: the tree is the file's to state, so the
/// search enters each element once, no deeper than §14.7.2's bound and no more than
/// `MAX_ELEMENTS` of them, the bound a walk of the whole tree keeps. An element written inline in
/// its parent's `/K` is entered as well, and a reference found below one is taken out by writing
/// the nearest object that has a number again, the root or the catalog where no element above it
/// has one (ADR 8325). Where the search stopped at its bound, the annotations it was looking for
/// are answered, for the person to be told.
fn unreferenced_in_structure(
    document: &Document,
    update: &mut Update,
    freed: &[ObjectId],
) -> (Vec<ObjectId>, Vec<ObjectId>) {
    let Some(tree) = crate::structure::Tree::of(document) else {
        return (Vec::new(), Vec::new());
    };
    let naming = |kid: &Object| {
        let resolved = document.resolve(kid);
        resolved.as_dict().is_some_and(|reference| {
            reference
                .get("Obj")
                .and_then(Object::as_reference)
                .is_some_and(|object| names_one_of(document, object, freed))
        })
    };
    let kids_of = |element: &Dictionary| stated_kids(document, element).0;
    let mut holders = BTreeSet::new();
    let mut unkeyed = BTreeSet::new();
    for annotation in freed {
        let Some(dict) = document.value_of(*annotation).as_dict().cloned() else {
            continue;
        };
        let keyed = tree.object_owner(document, &dict).filter(|element| {
            document
                .value_of(*element)
                .as_dict()
                .is_some_and(|element| {
                    kids_of(element).iter().any(|kid| {
                        document
                            .resolve(kid)
                            .as_dict()
                            .and_then(|reference| reference.get("Obj"))
                            .and_then(Object::as_reference)
                            .is_some_and(|object| document.same_object(object, *annotation))
                    })
                })
        });
        match keyed {
            Some(element) => {
                holders.insert(element);
            }
            None => {
                unkeyed.insert(*annotation);
            }
        }
    }
    let mut unsearched = Vec::new();
    // The root's own `/K`, where an element written inline in it holds a reference: the root is
    // written again where it is an object of its own, and the catalog where it is not.
    let mut root_holds = false;
    if !unkeyed.is_empty() {
        let search =
            tree.reference_holders(document, &unkeyed, crate::structure::MAX_ELEMENTS, true);
        if search.found.truncated {
            unsearched.extend(unkeyed.iter().copied());
        }
        holders.extend(search.found.items);
        for anchor in search.inline_anchors {
            match anchor {
                Some(element) => {
                    holders.insert(element);
                }
                None => root_holds = true,
            }
        }
    }
    let mut referenced_objects = Vec::new();
    for element_id in holders {
        let Some(mut element) = update.current(element_id) else {
            continue;
        };
        if without_references(document, &mut element, &naming, &mut referenced_objects, 0) {
            update.put(element_id, Object::Dictionary(element));
        }
    }
    if root_holds && !root_without_references(document, update, &naming, &mut referenced_objects) {
        unsearched.extend(unkeyed.iter().copied());
    }
    (referenced_objects, unsearched)
}

/// The objects of `document` written again so that its structure tree names none of `gone`, for a
/// whole file that leaves those annotations out (§14.7.5.3, ADR 11519).
///
/// They have to stand in `document` still, since an element is found by what the annotation says of
/// it. A reference in a part of the tree past the walk's bound stays and names nothing (§7.3.10).
#[must_use]
pub fn released_from_structure(
    document: &Document,
    gone: &[ObjectId],
) -> BTreeMap<ObjectId, Object> {
    let mut update = Update::beside(document, document.next_object_number(), None);
    let _ = unreferenced_in_structure(document, &mut update, gone);
    update.replacements
}

/// [`without_references`] over the structure tree root, where an element written inline in the
/// root's own `/K` holds a reference: the root is written again where it is an object of its own,
/// and the catalog where the root is written in it. Answers `false` where neither can be read, for
/// the annotations to be reported (ADR 8325).
fn root_without_references(
    document: &Document,
    update: &mut Update,
    naming: &dyn Fn(&Object) -> bool,
    referenced: &mut Vec<ObjectId>,
) -> bool {
    let catalog = document
        .trailer()
        .get("Root")
        .and_then(Object::as_reference);
    let stated = catalog
        .and_then(|catalog| update.current(catalog))
        .and_then(|catalog| catalog.get("StructTreeRoot").cloned());
    match stated {
        Some(Object::Reference(root_id)) => {
            let Some(mut root) = update.current(root_id) else {
                return false;
            };
            if without_references(document, &mut root, naming, referenced, 0) {
                update.put(root_id, Object::Dictionary(root));
            }
            true
        }
        Some(Object::Dictionary(mut root)) => {
            let Some((catalog_id, mut catalog)) =
                catalog.and_then(|id| update.current(id).map(|dict| (id, dict)))
            else {
                return false;
            };
            if without_references(document, &mut root, naming, referenced, 0) {
                catalog.insert(Name::new(&b"StructTreeRoot"[..]), Object::Dictionary(root));
                update.put(catalog_id, Object::Dictionary(catalog));
            }
            true
        }
        _ => false,
    }
}

/// Takes every object reference `naming` matches out of `element`'s `/K`, and out of the `/K` of
/// each element written inline in it, at any depth, appending each reference that was an object of
/// its own to `referenced`; answers whether anything was taken (ADRs 8165, 8325).
///
/// An element written inline has no number of its own: §7.3.10 makes it a direct object, part of the
/// bytes of the object that holds it, so the edit is written as that object again, in the same
/// §7.5.6 update, with every other entry and content item as the producer wrote it. Table 355 makes
/// `/K` optional, so an element left with no content item states none, as ADR 8165 has one do;
/// §14.7.2's tree keeps its shape, every element in it still a child of the same parent. An
/// element reached through a reference is not entered: it is an object of its own, and the search
/// answers it as a holder where it holds one.
fn without_references(
    document: &Document,
    element: &mut Dictionary,
    naming: &dyn Fn(&Object) -> bool,
    referenced: &mut Vec<ObjectId>,
    depth: usize,
) -> bool {
    if depth >= crate::structure::MAX_DEPTH {
        return false;
    }
    let (kids, was_array) = stated_kids(document, element);
    let mut changed = false;
    let mut kept = Vec::with_capacity(kids.len());
    for kid in kids {
        if naming(&kid) {
            referenced.extend(kid.as_reference());
            changed = true;
            continue;
        }
        match kid {
            Object::Dictionary(mut inline) if is_inline_element(document, &inline) => {
                if without_references(
                    document,
                    &mut inline,
                    naming,
                    referenced,
                    depth.saturating_add(1),
                ) {
                    changed = true;
                }
                kept.push(Object::Dictionary(inline));
            }
            other => kept.push(other),
        }
    }
    if !changed {
        return false;
    }
    match kept.len() {
        0 => {
            element.remove("K");
        }
        1 if !was_array => {
            if let Some(only) = kept.pop() {
                element.insert(Name::new(&b"K"[..]), only);
            }
        }
        _ => {
            element.insert(Name::new(&b"K"[..]), Object::Array(kept.into()));
        }
    }
    true
}

/// The items of an element's `/K`, each as it is stated, and whether they stand in an array.
///
/// §7.3.10 lets the array be an object of its own, so a reference is an item only where what it
/// leads to is no array.
fn stated_kids(document: &Document, element: &Dictionary) -> (Vec<Object>, bool) {
    let Some(stated) = element.get("K") else {
        return (Vec::new(), false);
    };
    match document.resolve(stated) {
        Object::Array(kids) => (kids.to_vec(), true),
        _ => (vec![stated.clone()], false),
    }
}

/// Whether a dictionary written in a `/K` is a structure element rather than a content item: Table
/// 355's "\[i]f the value of K is a dictionary containing no Type entry, it shall be assumed to be a
/// structure element dictionary", and Tables 357 and 358 type the two references `/MCR` and `/OBJR`.
fn is_inline_element(document: &Document, dict: &Dictionary) -> bool {
    !document
        .get_key(dict, "Type")
        .as_name()
        .is_some_and(|kind| matches!(kind.as_bytes(), b"MCR" | b"OBJR"))
}

#[cfg(test)]
mod tests {
    use pdf_syntax::Object;

    /// §12.5.6.2's paragraph rule reaches every way a person's editor ends a line: a line feed, and
    /// a carriage return followed by a line feed, each become one carriage return, and a carriage
    /// return already alone stays one.
    #[test]
    fn written_contents_separate_paragraphs_with_one_carriage_return() {
        let written = super::contents_string("one\r\ntwo\nthree\rfour");
        let Object::String(bytes) = written else {
            panic!("a text string is written as a string");
        };
        assert_eq!(&bytes[..], &b"one\rtwo\rthree\rfour"[..]);
    }
}
