//! Pages appended from templates (§12.7.8.3.3's `/Templates`) and the named-page files an import
//! waits for, supplies or declines.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use crate::forms_data::Import;

use super::field_tree::widgets_by_field_name;
use super::form_import::{FormImport, Standing, Taken};
use super::{
    AppendedPage, AwaitedPage, AwaitedUse, Imported, ServedTemplate, ViewState, WantedPage,
};

mod supplied;

use supplied::Supplying;

impl ViewState {
    /// Adds §12.7.8.3.3's template pages, resolved through §12.7.7's name trees.
    ///
    /// A template page is a page **this document already holds** — §12.7.7 puts it in the
    /// catalog's `/Templates` name tree, outside the page tree so that it is not displayed until
    /// something asks for it — so adding one costs a name lookup and no page content at all; the
    /// templates of one FDF page that names several are read into one page (`layered_page`).
    ///
    /// The name trees are read only when the FDF file states a page, which is never for any
    /// document anyone has opened: `CLAUDE.md`'s "nothing eager" applies, and this is the one
    /// caller either tree has.
    ///
    /// Table 252's `/Fields` are imported with the page, on the flag beside them. The entry is
    /// "the root fields that shall be imported", which is into *this* document and by §12.7.4.2's
    /// name — the same act §12.7.8.3.2 defines — so they go through
    /// [`crate::forms_data::match_fields`] exactly as Table 246's do. What decides whether they
    /// may is `/Rename`, because a template added by reference to a page this document already
    /// holds makes every one of its names a conflict with an existing field: `false` says "all
    /// fields with that name shall be updated", which is what an import already does, and `true`
    /// asks for new fields under new names, which [`ViewState::save`] writes as copies of the
    /// template's fields on the page it writes (ADR 6157). The values a `true` states are those
    /// copies', held per appended page by the template's own widget (`values_of_copies`, ADR
    /// 6205); applying them as though the flag were `false` would put the template's values on
    /// the fields the flag exists to leave alone.
    ///
    /// A `/TRef` naming no page in either tree is a file asking for something the document does
    /// not contain, which is the one case §12.7.7's own invariants cannot catch, and is refused by
    /// name. Table 253's `/F` names a template in *another file*, which is held and asked of a
    /// host rather than refused (ADR 1239).
    pub(super) fn append_templates(
        &mut self,
        document: &Document,
        data: &crate::forms_data::FormsData,
        form: &mut FormImport<'_>,
        outcome: &mut Imported,
    ) {
        // Table 246's `/EmbeddedFDFs` are files, so their pages are pages this import adds:
        // `FormsData::files` is the nesting in the order an import applies it, outermost first
        // (ADR 1185).
        let pages: Vec<&crate::forms_data::FdfPage> = data
            .files()
            .into_iter()
            .flat_map(|file| &file.pages)
            .collect();
        if pages.is_empty() {
            return;
        }
        let named = crate::named_page::NamedPages::read(document);
        let tree = crate::page::Pages::new(document);
        // A document whose pages were found by searching is saved as a copy with a tree over them
        // (ADR 10326), which has a place for one more.
        let placeable =
            tree.found_by_scanning().is_some() || super::writing::takes_a_page(document, &tree);
        let mut weights: BTreeMap<ObjectId, WrittenAgain> = BTreeMap::new();
        let mut layers = Layers::default();
        let mut appearances = NamedPageAppearances::default();
        for page in pages {
            // Table 251: one FDF page dictionary is one page, and its `/Templates` are "the named
            // pages that serve as templates on the page" — so the templates this document holds
            // make one page between them, however many there are (ADR 2816).
            let mut serving: Vec<ObjectId> = Vec::new();
            let mut served: Vec<ServedTemplate> = Vec::new();
            for template in &page.templates {
                let reference = &template.reference;
                if let Some(file) = &reference.file {
                    // Table 253's `/F` puts the template in a second file, which §12.7.6.4 makes
                    // a question about this machine; this crate has no filesystem and must not
                    // acquire one (ADR 1155), so the reference is held and a host is asked for
                    // the bytes. Its `/Fields` and `/Rename` travel with it, because they are
                    // applied with the page and not without it. ADR 1239.
                    outcome
                        .awaiting
                        .push(format!("the template {} is in {file}", reference.name));
                    self.awaiting.push(AwaitedPage {
                        file: file.clone(),
                        name: reference.name.clone(),
                        wanted: WantedPage::Template {
                            fields: template.fields.clone(),
                            rename: template.rename,
                        },
                    });
                    continue;
                }
                let id = match self.admitted(document, &named, reference, &mut weights, form) {
                    Ok(id) => id,
                    Err(why) => {
                        outcome.refused.push(why);
                        continue;
                    }
                };
                serving.push(id);
                let values = if template.rename {
                    self.values_of_copies(
                        document,
                        (id, &reference.name),
                        &template.fields,
                        form,
                        &mut appearances,
                        outcome,
                    )
                } else {
                    BTreeMap::new()
                };
                outcome.widgets = outcome.widgets.saturating_add(values.len());
                served.push(ServedTemplate {
                    page: id,
                    name: reference.name.clone(),
                    rename: template.rename,
                    values,
                });
                if template.fields.is_empty() || template.rename {
                    continue;
                }
                let matched = form.match_list(&template.fields, outcome);
                let mut awaiting = Vec::new();
                self.import_matched(
                    document,
                    form,
                    matched,
                    &mut appearances,
                    outcome,
                    &mut awaiting,
                );
                self.awaiting.append(&mut awaiting);
            }
            let added = match serving.as_slice() {
                [] => None,
                [one] => Some(AppendedPage::Named(*one)),
                several => {
                    layered_page(document, &tree, several, &mut layers, form.held().copies())
                        .map(AppendedPage::Carried)
                }
            };
            match added {
                Some(added) => {
                    // A mark on the page names it by its object, so it has the number it is to be
                    // written under from now on (ADR 10337).
                    let id = placeable.then(|| self.allocate(document));
                    self.pages.add(added, served, id, self.allocated);
                    outcome.pages = outcome.pages.saturating_add(1);
                }
                None if serving.len() > 1 => outcome.refused.push(format!(
                    "an FDF page's {} templates could not be read as one page: a part of a \
                     template's /Contents did not decode, or the page is past what this reader \
                     copies",
                    serving.len()
                )),
                None => {}
            }
        }
    }

    /// The template of this document `reference` names, once what a save writes for one more page
    /// of it is charged, or the sentence that says why no page is made of it.
    fn admitted(
        &self,
        document: &Document,
        named: &crate::named_page::NamedPages,
        reference: &crate::named_page::Reference,
        weights: &mut BTreeMap<ObjectId, WrittenAgain>,
        form: &mut FormImport<'_>,
    ) -> Result<ObjectId, String> {
        let id = named.lookup(&reference.name).ok_or_else(|| {
            format!(
                "this document names no page {}, in either §12.7.7 tree",
                reference.name
            )
        })?;
        let weight = weights
            .entry(id)
            .or_insert_with(|| WrittenAgain::of(document, id));
        let bytes = weight.with(&self.imported);
        form.held()
            .copies()
            .write_bytes(document, bytes)
            .ok_or_else(|| {
                format!(
                    "the page {} is not added: it and those before it would pass this reader's \
                     allowance for what one import adds to the saved file",
                    reference.name
                )
            })?;
        form.copy(weight.annotations.iter().copied());
        Ok(id)
    }

    /// Tells `form` how many of the pages added so far hold a copy of each widget.
    pub(super) fn count_copies(&self, document: &Document, form: &mut FormImport<'_>) {
        let mut lists: BTreeMap<ObjectId, Vec<ObjectId>> = BTreeMap::new();
        for template in self.pages.served.iter().flatten() {
            let listed = lists
                .entry(template.page)
                .or_insert_with(|| annotations_of(document, template.page));
            form.copy(listed.iter().copied());
        }
    }

    /// The pages §12.7.8.3.3's imported templates have added, in the order they were added.
    ///
    /// Empty for every document until an import-data action names an FDF file with a `/Pages`
    /// entry. A caller showing them puts them after the document's own, as [`Self::pages_of`]
    /// answers them, which is the only order the clause's "add … to the document" leaves available:
    /// §12.7.8.3.3 states no position.
    #[must_use]
    pub fn appended_pages(&self) -> &[AppendedPage] {
        &self.pages.appended
    }

    /// The file §12.7.8's import is waiting for, or `None` where it is waiting for none.
    ///
    /// Table 253's `/F` as the FDF file wrote it, so that a caller with a filesystem can resolve
    /// it under whatever policy it applies to a file a *document* named — which is not this
    /// crate's decision and never was (ADR 1155). One at a time, in the order the references were
    /// met, because a person answering for two files at once is answering one question twice.
    #[must_use]
    pub fn file_awaited(&self) -> Option<&str> {
        self.awaiting.first().map(|awaited| awaited.file.as_str())
    }

    /// What [`Self::supply_named_pages`] would do to this document with `file`, for a caller to ask
    /// the reader's level about before it does (ADR 10046).
    #[must_use]
    pub fn pages_awaited_of(&self, file: &str) -> AwaitedUse {
        let mut wanted = AwaitedUse::default();
        for awaited in self.awaiting.iter().filter(|awaited| awaited.file == file) {
            match &awaited.wanted {
                WantedPage::Appearance { .. } => wanted.fills_fields = true,
                WantedPage::Template { fields, rename } => {
                    wanted.adds_pages = true;
                    wanted.fills_fields |= !rename && !fields.is_empty();
                }
            }
        }
        wanted
    }

    /// Every §12.7.8 named page in `file`, applied against the document a caller supplied.
    ///
    /// The second half of Table 253's `/F`, and the only half that needed anything this crate has
    /// not got. Table 249's `/APRef` becomes the widget's appearance, exactly as a page of this
    /// document does one branch over ([`crate::named_page::page_as_form`]), and Table 252's
    /// `/TRef` adds the page, with its annotations and their fields. Nothing of the second file
    /// crosses as a reference to it: an appearance is a tree of direct objects (ADR 1223), and a
    /// page comes as objects of this document under numbers it had not used (`supplied`, ADR
    /// 10082).
    ///
    /// **Where a page was added, [`Self::supplement`] has moved**, and whoever holds `document`
    /// reads it from here on as [`Self::document_with_supplement`] answers. `document` may be the
    /// file or the file as it stood with an earlier supply.
    ///
    /// `document` is the one being read and `source` is the file that arrived. Nothing is applied
    /// where the two are swapped by mistake: a name `source` does not hold is named rather than
    /// guessed.
    pub fn supply_named_pages(
        &mut self,
        document: &Document,
        file: &str,
        source: &Document,
    ) -> Imported {
        let mut outcome = Imported::default();
        let (mine, rest) = std::mem::take(&mut self.awaiting)
            .into_iter()
            .partition::<Vec<_>, _>(|awaited| awaited.file == file);
        self.awaiting = rest;
        if mine.is_empty() {
            return outcome;
        }
        self.supplied = self.supplied.saturating_add(1);
        let before = self.document_with_supplement(document);
        // not a repair: with nothing supplied yet, the document is the file as it was opened.
        let document = before.as_ref().unwrap_or(document);
        let named = crate::named_page::NamedPages::read(source);
        let pages = crate::page::Pages::new(source);
        let mut carried = CarriedPages::of(source);
        let tree = crate::page::Pages::new(document);
        let mut templates = Vec::new();
        for awaited in mine {
            let Some(id) = named.lookup(&awaited.name) else {
                outcome.refused.push(format!(
                    "{file} names no page {}, in either §12.7.7 tree",
                    awaited.name
                ));
                continue;
            };
            match awaited.wanted {
                WantedPage::Appearance { widget, state } => self.supply_appearance(
                    &pages,
                    source,
                    &mut carried,
                    SuppliedPage {
                        file,
                        name: &awaited.name,
                        id,
                    },
                    (widget, state),
                    &mut outcome,
                ),
                WantedPage::Template { fields, rename } => {
                    templates.push(Brought {
                        page: id,
                        name: awaited.name,
                        rename,
                        fields,
                        copies: BTreeMap::new(),
                    });
                }
            }
        }
        // After the appearances, with what they left of the one allowance.
        let arrived = self.supply_templates(
            (document, &tree),
            (source, &pages, file),
            templates,
            carried.copies,
            &mut outcome,
        );
        // not a repair: a file that supplied no page left the document as it stood.
        let after = self.document_with_supplement(document);
        self.import_into_supplied(
            after.as_ref().unwrap_or(document),
            source,
            &arrived,
            &mut outcome,
        );
        self.bound_named_pages(&mut outcome);
        outcome
    }

    /// The template pages of a supplied file made pages of this document with their form, and those
    /// of `templates` that came ([`Supplying`]).
    fn supply_templates(
        &mut self,
        (document, tree): (&Document, &crate::page::Pages<'_>),
        (source, pages, file): (&Document, &crate::page::Pages<'_>, &str),
        templates: Vec<Brought>,
        copies: crate::forms_data::Copies,
        outcome: &mut Imported,
    ) -> Vec<Brought> {
        let mut arrived = Vec::new();
        if templates.is_empty() {
            return arrived;
        }
        // The fields are in the form from here on, so a page the save could not place would leave
        // them with none.
        if !super::writing::takes_a_page(document, tree) {
            outcome
                .refused
                .extend(templates.into_iter().map(|template| {
                    format!(
                        "the template {} of {file} is not added: this document's page tree does \
                         not say where its last page is, so no page can be put after it",
                        template.name
                    )
                }));
            return arrived;
        }
        let mut supplying = Supplying::new(source, document, self.next_number(document), copies);
        for mut brought in templates {
            let template = ServedTemplate {
                page: brought.page,
                name: brought.name.clone(),
                rename: brought.rename,
                values: BTreeMap::new(),
            };
            let index = tree.len().saturating_add(self.pages.appended.len());
            let Some(placed) = supplying.place(pages, &template, index) else {
                outcome.refused.push(format!(
                    "the template {} of {file} is not a page this reader can copy whole: a part \
                     of its /Contents did not decode, or copying it would pass this reader's \
                     allowance for what crosses a file boundary",
                    brought.name
                ));
                continue;
            };
            for what in placed.without {
                outcome.refused.push(format!(
                    "the template {} of {file} came without {what}",
                    brought.name
                ));
            }
            self.pages.add(
                AppendedPage::Named(placed.id),
                Vec::new(),
                Some(placed.id),
                self.allocated,
            );
            outcome.pages = outcome.pages.saturating_add(1);
            brought.copies = placed.copies;
            arrived.push(brought);
        }
        if let Some(supplement) = supplying.finish() {
            self.pages.supply(supplement);
            self.scripting.forget_pages();
        }
        arrived
    }

    /// The values of every template that `arrived`, once the document stands with their fields.
    fn import_into_supplied(
        &mut self,
        document: &Document,
        source: &Document,
        arrived: &[Brought],
        outcome: &mut Imported,
    ) {
        if arrived.iter().all(|brought| brought.fields.is_empty()) {
            return;
        }
        let widgets = widgets_by_field_name(document);
        let mut held = crate::forms_data::Matching::of(document);
        let mut form = FormImport::new(&widgets, &mut held);
        self.count_copies(document, &mut form);
        let mut appearances = NamedPageAppearances::default();
        let matched_before = outcome.widgets;
        let mut names = NamesOnPages::new();
        for brought in arrived {
            self.values_of_supplied(
                document,
                (source, &mut names),
                brought,
                &mut form,
                &mut appearances,
                outcome,
            );
        }
        form.say_what_stands(document, outcome);
        // A template's fields change values as an import's do, and Table 224's `/CO` recalculates
        // on any change, so a supply that set one recalculates as `import_fields` does.
        if outcome.widgets > matched_before {
            self.recalculate_scripts(document, &widgets, "");
        }
    }

    /// Table 249's `/APRef` made from a page of the file that arrived.
    fn supply_appearance(
        &mut self,
        pages: &crate::page::Pages<'_>,
        source: &Document,
        carried: &mut CarriedPages,
        supplied: SuppliedPage<'_>,
        (widget, state): (ObjectId, &'static str),
        outcome: &mut Imported,
    ) {
        let SuppliedPage { file, name, id } = supplied;
        let Some(form) = carried.form(source, pages, id) else {
            outcome.refused.push(format!(
                "/APRef /{state}: the page {name} of {file} is not a page this reader can copy \
                 whole: a part of its /Contents did not decode, or copying it would pass this \
                 reader's allowance for one entry that crosses a file boundary"
            ));
            return;
        };
        if let Some(count) = annotation_count(source, id) {
            outcome.refused.push(format!(
                "/APRef /{state}: the page {name} of {file} carries {count} annotation(s), which \
                 are not part of its content stream and are not drawn into the appearance"
            ));
        }
        let Some(import) = self.imported.get_mut(&widget) else {
            return;
        };
        import
            .appearance_reference
            .retain(|(held, reference)| *held != state || reference.name != name);
        import
            .appearance
            .get_or_insert_with(Dictionary::new)
            .insert(Name::new(state.as_bytes()), form);
        outcome.widgets = outcome.widgets.saturating_add(1);
    }

    /// Table 252's `/Fields` under `/Rename true`: the values of the fields this template brings
    /// onto the page it is appended as, by the template's own widget each names (ADR 6205).
    ///
    /// The entry is "the root fields that shall be imported" from the template, and under `true`
    /// what the template brings is a copy of each of its fields, renamed where the name
    /// conflicts — so the values are the copies', and the document's own field of that name is
    /// the one the flag exists to leave alone. The FDF file names them by the template's names,
    /// because "the Rename flag does not define a renaming algorithm" and a file cannot name a
    /// field by a name it cannot know; they are matched against the widgets on the template page
    /// alone, by §12.7.4.2's name, with [`crate::forms_data::match_fields`] as every import is.
    ///
    /// Named rather than dropped: a field the template holds no widget of, an `/Opt` (which
    /// this state carries per widget and the copies share the template's widget), and an
    /// `/APRef` into a second file, which is answered by widget after the import and so would
    /// reach the template's own.
    fn values_of_copies<'a>(
        &self,
        document: &'a Document,
        (template, name): (ObjectId, &str),
        fields: &[crate::forms_data::FdfField],
        form: &mut FormImport<'_>,
        appearances: &mut NamedPageAppearances<'a>,
        outcome: &mut Imported,
    ) -> BTreeMap<ObjectId, Import> {
        let mut values: BTreeMap<ObjectId, Import> = BTreeMap::new();
        if fields.is_empty() {
            return values;
        }
        let object = document.value_of(template);
        let Some(page) = object.as_dict() else {
            return values;
        };
        let on_template: BTreeSet<ObjectId> = crate::annotation::page_annots(document, page)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Object::as_reference)
            .collect();
        // §12.7.4.2's table with the template page's omitted roots recovered, narrowed to the
        // widgets on the template: a field of the document under the same name is not the copy.
        let leaves = super::field_tree::widgets_on_page_by_field_name(document, page)
            .iter()
            .flat_map(|(field, widgets)| {
                widgets
                    .iter()
                    .filter(|widget| on_template.contains(widget))
                    .map(move |widget| (field.clone(), *widget))
            })
            .collect();
        let table = crate::view::FieldTable::from_leaves(leaves);
        // The copies are fields of their own: what the view holds for the template's own widget is
        // no statement about them, and the document's dictionary is what each is a copy of.
        let mut copies = FormImport::new(&table, form.held());
        let mut matching = Imported::default();
        let matched = copies.match_list(fields, &mut matching);
        let matched = copies.taken(document, matched, &mut matching, |_| Standing::default());
        let within = copies.may_write(document, &matched, &mut matching);
        outcome.refused.append(&mut matching.refused);
        for field in matching.unmatched {
            outcome.refused.push(format!(
                "the template {name}'s Table 252 /Rename is true, so its /Fields describe the \
                 fields it brings, and it brings no field named {field}: not imported"
            ));
        }
        if !within {
            return values;
        }
        for Taken { widget, import, .. } in matched {
            let mut awaiting = Vec::new();
            let mut import = self.in_the_widgets_terms(
                document,
                widget,
                copies.siblings(widget),
                import,
                (appearances, copies.held(), outcome, &mut awaiting),
            );
            if !awaiting.is_empty() {
                outcome.refused.push(format!(
                    "the template {name}'s field on object {} names an /APRef page in another \
                     file, which is answered by widget after the import and would reach the \
                     template's own: its copy keeps the appearance built from its value",
                    widget.number
                ));
            }
            if import.options.take().is_some() {
                outcome.refused.push(format!(
                    "the template {name}'s field on object {} states /Opt, which this reader \
                     holds per widget and the renamed copy shares the template's widget: the \
                     copy keeps the template's options",
                    widget.number
                ));
            }
            // A copy may take an entry from its own field and another from the field above it.
            let import = match values.get(&widget) {
                Some(earlier) => import.over(earlier),
                None => import,
            };
            values.insert(widget, import);
        }
        values
    }

    /// Table 252's `/Fields` of one template a second file brought, imported on the flag beside
    /// them: under `false` into every field of the name, the brought ones among them, and under
    /// `true` into the fields this template brought, which the file calls by the template's names
    /// ([`Self::values_of_copies`] says why, for a template of this document).
    fn values_of_supplied<'a>(
        &mut self,
        standing: &'a Document,
        (source, names): (&Document, &mut NamesOnPages),
        brought: &Brought,
        form: &mut FormImport<'_>,
        appearances: &mut NamedPageAppearances<'a>,
        outcome: &mut Imported,
    ) {
        if brought.fields.is_empty() {
            return;
        }
        let mut awaiting = Vec::new();
        if brought.rename {
            let listed = names.entry(brought.page).or_insert_with(|| {
                source
                    .value_of(brought.page)
                    .as_dict()
                    .map_or_default(|page| {
                        super::field_tree::widgets_on_page_by_field_name(source, page)
                            .iter()
                            .flat_map(|(field, widgets)| {
                                widgets.iter().map(move |widget| (field.clone(), *widget))
                            })
                            .collect()
                    })
            });
            let leaves = listed
                .iter()
                .filter_map(|(field, widget)| Some((field.clone(), *brought.copies.get(widget)?)))
                .collect();
            let table = crate::view::FieldTable::from_leaves(leaves);
            let mut own = FormImport::new(&table, form.held());
            let mut matching = Imported::default();
            let matched = own.match_list(&brought.fields, &mut matching);
            outcome.refused.append(&mut matching.refused);
            for field in matching.unmatched {
                outcome.refused.push(format!(
                    "the template {}'s Table 252 /Rename is true, so its /Fields describe the \
                     fields it brings, and it brings no field named {field}: not imported",
                    brought.name
                ));
            }
            self.import_matched(
                standing,
                &mut own,
                matched,
                appearances,
                outcome,
                &mut awaiting,
            );
        } else {
            let matched = form.match_list(&brought.fields, outcome);
            self.import_matched(standing, form, matched, appearances, outcome, &mut awaiting);
        }
        self.awaiting.append(&mut awaiting);
    }

    /// [`MAX_NAMED_PAGE_FILES`] enforced, which is this program's budget and not the standard's.
    fn bound_named_pages(&mut self, outcome: &mut Imported) {
        if self.supplied < MAX_NAMED_PAGE_FILES {
            return;
        }
        for awaited in std::mem::take(&mut self.awaiting) {
            outcome.refused.push(format!(
                "the page {} is in {}, which is past this reader's limit of \
                 {MAX_NAMED_PAGE_FILES} file(s) asked for by one import",
                awaited.name, awaited.file
            ));
        }
    }

    /// What is said when a caller will not supply Table 253's `/F`, or the reader's level does not
    /// let what it gives be applied: `why` is which, the sentence's last words.
    ///
    /// Every reference into that file, taken and worded. A refusal rather than a silence for
    /// trap 5's reason: a person importing a file is owed which button kept its own artwork and
    /// which template did not arrive.
    pub fn decline_named_pages(&mut self, file: &str, why: &str) -> Vec<String> {
        let (mine, rest) = std::mem::take(&mut self.awaiting)
            .into_iter()
            .partition::<Vec<_>, _>(|awaited| awaited.file == file);
        self.awaiting = rest;
        mine.into_iter()
            .map(|awaited| {
                let what = match awaited.wanted {
                    WantedPage::Appearance { state, .. } => format!("/APRef /{state}"),
                    WantedPage::Template { .. } => "the template".to_owned(),
                };
                format!(
                    "{what}: the page {} is in {file}, which {why}",
                    awaited.name
                )
            })
            .collect()
    }
}

/// The name of each widget on a template page of a second file, by the page: read once however many
/// pages the template is added as.
type NamesOnPages = BTreeMap<ObjectId, Vec<(super::QualifiedName, ObjectId)>>;

/// One template a second file brought, and what the FDF file states of its fields.
struct Brought {
    /// The page, in the second file.
    page: ObjectId,
    /// Table 253's `/Name`.
    name: String,
    /// Table 252's `/Rename`.
    rename: bool,
    /// Table 252's `/Fields`.
    fields: Vec<crate::forms_data::FdfField>,
    /// Each annotation and field it brought, by the object it is a copy of.
    copies: BTreeMap<ObjectId, ObjectId>,
}

/// How many second files one §12.7.8 import will ask a host for.
///
/// Table 253 states no bound and could not: it is a fact about this machine and about a person's
/// patience rather than about any document, and every one of these costs a host question and a
/// PDF parsed. Sixteen is far past any template library an FDF file plausibly draws on and far
/// short of what a file could ask for, since every field of an imported template may name one —
/// and without a bound an imported template whose own fields name the file it came from would ask
/// forever. Past it the remaining references are refused by name (trap 38, ADR 1239).
const MAX_NAMED_PAGE_FILES: usize = 16;

/// The pages of one supplied file already copied as appearances, each once however many fields
/// name it, and what the copies may still hold between them (ADR 9862).
struct CarriedPages {
    /// What is left of the supply's allowance.
    copies: crate::forms_data::Copies,
    /// Each page as an appearance, or `None` where it could not be copied whole.
    forms: BTreeMap<ObjectId, Option<Object>>,
}

impl CarriedPages {
    /// Nothing copied yet out of `source`.
    fn of(source: &Document) -> Self {
        Self {
            copies: crate::forms_data::Copies::of(source),
            forms: BTreeMap::new(),
        }
    }

    /// Page `id` as the form an `/APRef` makes a widget's appearance of.
    fn form(
        &mut self,
        source: &Document,
        pages: &crate::page::Pages<'_>,
        id: ObjectId,
    ) -> Option<Object> {
        let Self { copies, forms } = self;
        forms
            .entry(id)
            .or_insert_with(|| {
                let object = source.value_of(id);
                let dict = object.as_dict()?;
                let page = crate::named_page::page_under(pages, id, dict);
                let content = supplied_content(source, &page, copies)?;
                let form = crate::named_page::form_showing(&page, dict, content)?;
                let form = crate::forms_data::carried(source, &form, copies)?;
                // One object of the saved file, whichever widgets it is the appearance of.
                copies.write(source, &form)?;
                Some(form)
            })
            .clone()
    }
}

/// One page of a supplied file, named three ways because the sentences need all three.
#[derive(Clone, Copy)]
struct SuppliedPage<'a> {
    /// Table 253's `/F`, as the FDF file wrote it.
    file: &'a str,
    /// Table 253's `/Name`.
    name: &'a str,
    /// Which object that name resolved to, in the file that arrived.
    id: ObjectId,
}

/// Turns §12.7.8.3.2's `/APRef` into the appearance §12.5.5 places, once per named page.
///
/// Table 249's entry is "\[a] dictionary holding references to external PDF files containing the
/// pages to use for the appearances of a push-button field", and Table 253 makes its `/F`
/// optional with a sentence about the absence: "\[i]f this entry is absent, it shall be assumed
/// that the page resides in the associated PDF file." So the entry has two branches. The one with
/// no `/F` names a page **this** document holds under §12.7.7, which is a name lookup and a page
/// converted to a form ([`crate::named_page::page_as_form`]); the one with a `/F` names a second
/// PDF file, which is §12.7.6.4's hazard and a host's question rather than this crate's.
///
/// The result is written into [`Import::appearance`], so a resolved `/APRef` and a stated `/AP`
/// reach the widget, the saved file and the display list by exactly one route — Table 249 makes
/// them the same entry of Table 170 and ranks them itself ("\[t]his entry shall be ignored if an
/// AP entry is present"), so a second route could only disagree with the first. ADR 1235.
///
/// The name trees and the page tree are read **on first use**, which for every document anybody
/// has opened is never: `CLAUDE.md`'s "nothing eager" reaches an import as much as a launch.
#[derive(Default)]
pub(super) struct NamedPageAppearances<'a> {
    /// §12.7.7's two trees and this document's page tree, read the first time a reference needs
    /// them.
    read: Option<(crate::named_page::NamedPages, crate::page::Pages<'a>)>,
    /// One form per page, because a form a hundred widgets name is one page converted once.
    forms: BTreeMap<ObjectId, Option<Object>>,
}

impl<'a> NamedPageAppearances<'a> {
    /// Replaces one import's `/APRef` with the appearance it names, and says what it could not.
    ///
    /// What is left on [`Import::appearance_reference`] afterwards is the references that did not
    /// resolve, each of which has said so (trap 5): a person importing the file is told which
    /// button kept its own artwork and why. The two lists are not the same statement — a page
    /// this document does not name is a refusal, and a page Table 253's `/F` puts in a second
    /// file is on `awaiting`, which is a question a host can still answer (ADR 1239).
    pub(super) fn resolve(
        &mut self,
        (document, widget): (&'a Document, ObjectId),
        import: &mut Import,
        copies: &mut crate::forms_data::Copies,
        outcome: &mut Imported,
        awaiting: &mut Vec<AwaitedPage>,
    ) {
        if import.appearance_reference.is_empty() {
            return;
        }
        // Destructured so that the trees and the per-page cache are two borrows rather than one:
        // a form is looked up while the trees are held.
        let Self { read, forms } = self;
        let (named, pages) = read.get_or_insert_with(|| {
            (
                crate::named_page::NamedPages::read(document),
                crate::page::Pages::new(document),
            )
        });
        let mut appearance = Dictionary::new();
        let mut unresolved = Vec::new();
        for (state, reference) in std::mem::take(&mut import.appearance_reference) {
            if let Some(file) = &reference.file {
                // §12.7.6.4's hazard: a file a *document* named. Nothing here opens one — this
                // crate has no filesystem and must not acquire one (ADR 1155) — so the reference
                // is held with the file it names and a host is asked for the bytes (ADR 1239).
                outcome.awaiting.push(format!(
                    "/APRef /{state}: the page {} is in {file}",
                    reference.name
                ));
                awaiting.push(AwaitedPage {
                    file: file.clone(),
                    name: reference.name.clone(),
                    wanted: WantedPage::Appearance { widget, state },
                });
                unresolved.push((state, reference));
                continue;
            }
            let Some(id) = named.lookup(&reference.name) else {
                outcome.refused.push(format!(
                    "/APRef /{state}: this document names no page {}, in either §12.7.7 tree",
                    reference.name
                ));
                unresolved.push((state, reference));
                continue;
            };
            let form = forms
                .entry(id)
                .or_insert_with(|| {
                    // Refused where the allowance is already cut.
                    copies.hold(document, 0)?;
                    let form = crate::named_page::page_as_form(document, pages, id)?;
                    copies.hold(document, form.as_stream().map_or(0, |form| form.data.len()))?;
                    // One object of the saved file, whichever widgets it is the appearance of.
                    copies.write(document, &form)?;
                    Some(form)
                })
                .clone();
            let Some(form) = form else {
                outcome.refused.push(format!(
                    "/APRef /{state}: the page {} is not a dictionary, or a part of its \
                     /Contents did not decode, so the appearance would be short of the marks the \
                     document states, or copying it would pass this reader's allowance",
                    reference.name
                ));
                unresolved.push((state, reference));
                continue;
            };
            // Table 31 keeps `/Annots` beside `/Contents` rather than in it, and §12.5.5 draws an
            // annotation against the page it is on; a form has no counterpart, so composing them
            // in would be a composition this program decided rather than the producer.
            if let Some(count) = annotation_count(document, id) {
                outcome.refused.push(format!(
                    "/APRef /{state}: the page {} carries {count} annotation(s), which are not                      part of its content stream and are not drawn into the appearance",
                    reference.name
                ));
            }
            appearance.insert(Name::new(state.as_bytes()), form);
        }
        import.appearance_reference = unresolved;
        if !appearance.is_empty() {
            import.appearance = Some(appearance);
        }
    }
}

/// One page on which several template pages of this document serve, for an FDF page whose
/// Table 251 `/Templates` names more than one.
///
/// The clause makes them one page and states no arrangement, so this one is a documented choice
/// that adds no geometry of its own (ADR 2816): the page is the first template's — its boxes, its
/// `/Rotate`, its `/UserUnit`, its group — and every template, the first included, is drawn on it
/// in the array's order as a form of its own content and resources in its own default user space, unmoved and
/// unscaled, so that a later template's marks lie over an earlier one's. Each form is the
/// template's own content stream, decoded and joined; the page's own content does
/// nothing but paint the forms, and its `/Annots` are the templates' own, which are objects of
/// this document. `None` where a part of a template's `/Contents` did not decode (trap 5), or where
/// the first one's geometry or the page a save writes is past what `copies` still holds.
fn layered_page(
    document: &Document,
    pages: &crate::page::Pages<'_>,
    ids: &[ObjectId],
    layers: &mut Layers,
    copies: &mut crate::forms_data::Copies,
) -> Option<Dictionary> {
    let name = |bytes: &[u8]| Name::new(bytes);
    let mut forms = Dictionary::new();
    let mut painting = Vec::new();
    let mut annotations = Vec::new();
    let mut first = None;
    for (index, id) in ids.iter().enumerate() {
        let object = document.value_of(*id);
        let dict = object.as_dict()?;
        let page = pages
            .index_of(*id)
            .and_then(|index| pages.get(index))
            // not a repair: a page not in the page tree is read as a detached page of this
            //   program's own, not a value the file states.
            .unwrap_or_else(|| pages.detached(dict));
        let form = layers
            .0
            .entry(*id)
            .or_insert_with(|| layer(document, &page, dict, copies))
            .clone()?;
        let key = format!("T{index}");
        forms.insert(name(key.as_bytes()), form);
        painting.extend_from_slice(format!("q /{key} Do Q\n").as_bytes());
        if let Some(listed) = crate::annotation::page_annots(document, dict).as_array() {
            annotations.extend(listed.iter().cloned());
        }
        if first.is_none() {
            let mut own = Dictionary::new();
            carry_own_geometry(document, dict, copies, &mut own)?;
            first = Some((page, dict.get("Group").cloned(), own));
        }
    }
    let (page, group, mut out) = first?;
    let mut resources = Dictionary::new();
    resources.insert(name(b"XObject"), Object::Dictionary(forms));
    let mut contents = Dictionary::new();
    contents.insert(
        name(b"Length"),
        // not a repair: the length of content this program holds, not a value the file states.
        Object::Integer(i64::try_from(painting.len()).ok()?),
    );
    out.insert(name(b"Type"), Object::Name(name(b"Page")));
    out.insert(name(b"MediaBox"), rectangle(page.media_box));
    out.insert(name(b"CropBox"), rectangle(page.crop_box));
    if page.rotate != 0 {
        out.insert(name(b"Rotate"), Object::Integer(i64::from(page.rotate)));
    }
    if let Some(group) = group {
        out.insert(name(b"Group"), group);
    }
    out.insert(name(b"Resources"), Object::Dictionary(resources));
    let painted = painting.len();
    out.insert(name(b"Contents"), stream(contents, painting));
    if !annotations.is_empty() {
        out.insert(name(b"Annots"), Object::Array(annotations.into()));
    }
    let bytes = crate::forms_data::written_beside_its_streams(&Object::Dictionary(out.clone()));
    copies.write_bytes(document, bytes.saturating_add(painted))?;
    Some(out)
}

/// The templates of this document already made layers of a page, each once however many pages and
/// however often one page draws it: `None` for one that cannot be read whole or is past the
/// allowance.
///
/// Each layer is one object of memory and one of the saved file, and is charged as both as it is
/// made: the content of a template is decoded, so an import may ask for far more of it than the
/// file holds (ADR 10226).
#[derive(Default)]
struct Layers(BTreeMap<ObjectId, Option<Object>>);

/// Template `page`, whose dictionary is `dict`, as the form one layer of a page draws.
fn layer(
    document: &Document,
    page: &crate::page::Page,
    dict: &Dictionary,
    copies: &mut crate::forms_data::Copies,
) -> Option<Object> {
    let name = |bytes: &[u8]| Name::new(bytes);
    let content = supplied_content(document, page, copies)?;
    let mut form = Dictionary::new();
    form.insert(name(b"Type"), Object::Name(name(b"XObject")));
    form.insert(name(b"Subtype"), Object::Name(name(b"Form")));
    form.insert(name(b"BBox"), rectangle(page.crop_box));
    form.insert(
        name(b"Resources"),
        Object::Dictionary((*page.resources).clone()),
    );
    if let Some(group) = dict.get("Group") {
        form.insert(name(b"Group"), group.clone());
    }
    form.insert(
        name(b"Length"),
        // not a repair: the length of content this program holds, not a value the file states.
        Object::Integer(i64::try_from(content.len()).ok()?),
    );
    let form = stream(form, content);
    copies.write(document, &form)?;
    Some(form)
}

/// A rectangle as the array §7.9.5 writes it in.
fn rectangle(edges: [f32; 4]) -> Object {
    Object::Array(
        edges
            .iter()
            .map(|edge| Object::Real(f64::from(*edge)))
            .collect(),
    )
}

/// `data` as a stream under `dict`.
fn stream(dict: Dictionary, data: Vec<u8>) -> Object {
    Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
        dict,
        data: data.into(),
        decryption_failed: false,
    }))
}

/// What a save writes for a template of this document each time it is added as a page: the page's
/// dictionary with what it inherits, and copies of its annotations and of the fields above its
/// widgets (ADR 6157). Its streams are the document's own, and are named rather than written again.
struct WrittenAgain {
    /// What the file states of them.
    stated: usize,
    /// The annotations copied, each once.
    annotations: BTreeSet<ObjectId>,
}

impl WrittenAgain {
    /// What the file states of template `id`.
    fn of(document: &Document, id: ObjectId) -> Self {
        use super::writing::template_widgets::{chain_of, is_widget};

        let length = |object: &Object| pdf_syntax::write::written_length(object, usize::MAX);
        let object = document.value_of(id);
        let mut stated = length(&object);
        let Some(page) = object.as_dict() else {
            return Self {
                stated,
                annotations: BTreeSet::new(),
            };
        };
        // §7.7.3.4's entries, which the save states on the page itself, since the page's new place
        // in the tree is not its old one.
        for (key, value) in crate::page_tree_edit::inheritance(document, page).taken {
            stated = stated
                .saturating_add(key.len())
                .saturating_add(length(&value));
        }
        stated = stated.saturating_add(length(&crate::annotation::page_annots(document, page)));
        let annotations: BTreeSet<ObjectId> = annotations_of(document, id).into_iter().collect();
        let fields: BTreeSet<ObjectId> = annotations
            .iter()
            .filter(|annotation| is_widget(document, **annotation))
            .flat_map(|widget| chain_of(document, *widget))
            .collect();
        for copied in annotations.union(&fields) {
            stated = stated.saturating_add(length(&document.value_of(*copied)));
        }
        Self {
            stated,
            annotations,
        }
    }

    /// The whole of it, with what `imported` states of the widgets by now: a save writes an
    /// import's values first and copies the widgets with them.
    fn with(&self, imported: &BTreeMap<ObjectId, Import>) -> usize {
        self.annotations
            .iter()
            .filter_map(|annotation| imported.get(annotation))
            .map(Import::written_length)
            .fold(self.stated, usize::saturating_add)
    }
}

/// The annotations the page `id` names, by reference.
fn annotations_of(document: &Document, id: ObjectId) -> Vec<ObjectId> {
    let object = document.value_of(id);
    object.as_dict().map_or_default(|page| {
        crate::annotation::page_annots(document, page)
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Object::as_reference)
            .collect()
    })
}

/// The whole `/Contents` of a page of a supplied file, decoded and so held beside the file's own
/// bytes; `None` where a part of it did not decode, or `copies` has no room for it.
///
/// Any number of pages may name one stream, so what is decoded is charged whether or not the page
/// can be used, and once the supply's copies are cut no further page is decoded (ADR 9928).
fn supplied_content(
    source: &Document,
    page: &crate::page::Page,
    copies: &mut crate::forms_data::Copies,
) -> Option<Vec<u8>> {
    // Refused where the allowance is already cut.
    copies.hold(source, 0)?;
    let (content, issues) = page.content_with_report(source);
    copies.hold(source, content.len())?;
    issues.is_empty().then_some(content)
}

/// Copies into `out` the entries of ISO 32000-2 §7.7.3.3's Table 31 that size a page and that no
/// page inherits, from the page that states them; `None` where a copy passes the allowance
/// `crate::forms_data`'s copy holds one crossing entry to.
///
/// > ( Optional; PDF 1.6 ) A positive number that shall give the size of default user space units,
/// > in multiples of 1 ⁄ 72 inch.
///
/// Every length on the page is in that unit, so a page carried without its `/UserUnit` is another
/// size (ADR 9694).
fn carry_own_geometry(
    source: &Document,
    page: &Dictionary,
    copies: &mut crate::forms_data::Copies,
    out: &mut Dictionary,
) -> Option<()> {
    for key in ["UserUnit", "BleedBox", "TrimBox", "ArtBox"] {
        let value = source.get_key(page, key);
        if value.is_null() {
            continue;
        }
        out.insert(
            Name::new(key.as_bytes()),
            crate::forms_data::carried(source, &value, copies)?,
        );
    }
    Some(())
}

/// How many annotations a page's `/Annots` holds, or `None` where it holds none.
fn annotation_count(document: &Document, page: ObjectId) -> Option<usize> {
    let object = document.value_of(page);
    let dict = object.as_dict()?;
    let annots = crate::annotation::page_annots(document, dict);
    let count = annots.as_array()?.len();
    (count > 0).then_some(count)
}
