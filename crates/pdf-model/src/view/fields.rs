//! Form fields as a person fills them: typing a value, choosing a file, reading what a field
//! shows, the caret and selection inside it, clearing, and the form data an import brings.
//!
//! The walk from a field's name to its widgets is `field_tree`'s; this module is what is done with
//! a field once it is found.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId};

use super::field_tree::{Omitted, field_table, widgets_by_field_name};
use super::form_import::{FormImport, Standing, Stated, Taken};
use super::pages::NamedPageAppearances;
use super::{
    ChosenFile, Entered, Entry, FieldAddress, FieldGlyph, FieldName, FieldValue, Imported,
    Property, QualifiedName, ShownValue, ViewState, scripts,
};
use crate::inheritance::Inherited;

impl ViewState {
    /// Imports one FDF file's field values into this view of the document (§12.7.8).
    ///
    /// §12.7.8.3.2 states the operation in one sentence — "importing a field causes the values
    /// of the entries in the FDF field dictionary to replace those of the corresponding entries
    /// in the field with the same fully qualified name in the target document" — and every word
    /// of it is here. *Replace*: an imported widget's value is the FDF file's, whatever the
    /// document's own `/V` says and whatever a reset said before. *The same fully qualified
    /// name*: the pairing runs through the same §12.7.4.2 name table §12.6.4.11's hide action
    /// and §12.7.6.3's reset use, so all three agree about what a field is called.
    ///
    /// Nothing is written to the file here: the import is a statement in this log, and
    /// [`Self::save`] is where it reaches §7.5.6's update with the edits beside it (ADR 1661).
    pub fn import(&mut self, document: &Document, data: &crate::forms_data::FormsData) -> Imported {
        // Table 248: every `/Doc` script "shall then be executed before the script defined in the
        // Before entry is executed", `/Before` "just before the FDF file is imported", `/After`
        // "just after", and `/AfterPermsReady` "after the FDF file is imported and the usage rights
        // in the PDF document have been determined" — which §12.8.2.3's rights are by the time a
        // document is open, so it follows `/After` (ADR 2816).
        let files = data.files();
        let held: usize = files.iter().map(|file| file.scripts.len()).sum();
        if held > 0 && self.runner.0.is_none() {
            self.report(format!(
                "the FDF file carries {held} Table 248 script(s), and none was run: no host has \
                 supplied a runner for scripts"
            ));
        }
        let before: Vec<(&str, &str)> = files
            .iter()
            .flat_map(|file| {
                let scripts = &file.scripts;
                scripts
                    .doc
                    .iter()
                    .map(|(name, script)| (name.as_str(), script.as_str()))
                    .chain(scripts.before.as_deref().map(|script| ("Before", script)))
            })
            .collect();
        let after: Vec<(&str, &str)> = files
            .iter()
            .flat_map(|file| {
                let scripts = &file.scripts;
                (scripts.after.as_deref().map(|script| ("After", script)))
                    .into_iter()
                    .chain(
                        scripts
                            .after_perms_ready
                            .as_deref()
                            .map(|script| ("AfterPermsReady", script)),
                    )
            })
            .collect();
        self.run_fdf_scripts(document, &before);
        let outcome = self.import_fields(document, data);
        self.run_fdf_scripts(document, &after);
        outcome
    }

    /// [`Self::import`]'s replacement of the fields, pages and annotations, between the two
    /// moments of Table 248's scripts.
    fn import_fields(
        &mut self,
        document: &Document,
        data: &crate::forms_data::FormsData,
    ) -> Imported {
        let table = widgets_by_field_name(document);
        let mut held = crate::forms_data::Matching::of(document);
        let mut form = FormImport::new(&table, &mut held);
        self.count_copies(document, &mut form);
        let mut outcome = Imported::default();
        let matched = form.match_file(data, &mut outcome);
        let mut named = NamedPageAppearances::default();
        let mut awaiting = Vec::new();
        self.import_matched(
            document,
            &mut form,
            matched,
            &mut named,
            &mut outcome,
            &mut awaiting,
        );
        self.awaiting.append(&mut awaiting);
        self.append_templates(document, data, &mut form, &mut outcome);
        form.say_what_stands(document, &mut outcome);
        self.place_annotations(document, data, &mut outcome);
        // An import changes values, and Table 224's `/CO` recalculates on any change.
        self.recalculate_scripts(document, &widgets_by_field_name(document), "");
        outcome
    }

    /// The FDF field dictionaries an import matched to this document's widgets, imported: the one
    /// place §12.7.8.3.2's rule is applied, to the FDF catalog's `/Fields` and to a template's
    /// alike. Table 252's `/Fields` is "\[a]n array of references to FDF field dictionaries",
    /// citing Table 249 for them, so a template's field is the catalog's dictionary and takes the
    /// same replacement: what it states and nothing else, in the field's own terms (ADRs 3965,
    /// 3968, 4115).
    ///
    /// `form` is what this import does to the document's form, whose name table `matched` was
    /// matched against; `appearances` resolves an `/APRef`, and `outcome` and `awaiting` take what
    /// it could not resolve. `outcome` counts the widgets that took something.
    ///
    /// What the file states of a field above a widget's own reaches the widget only where
    /// [`Self::standing`] and the document leave the entry to inheritance (ADR 9861).
    pub(super) fn import_matched<'a>(
        &mut self,
        document: &'a Document,
        form: &mut FormImport<'_>,
        matched: Vec<(ObjectId, crate::forms_data::Import)>,
        appearances: &mut NamedPageAppearances<'a>,
        outcome: &mut Imported,
        awaiting: &mut Vec<super::AwaitedPage>,
    ) {
        let matched = form.taken(document, matched, outcome, |widget| {
            self.standing(document, widget)
        });
        if matched.is_empty() || !form.may_write(document, &matched, outcome) {
            return;
        }
        let changed: BTreeSet<ObjectId> = matched
            .iter()
            // A widget may take an entry from its own field and another from the field above it.
            .filter(|taken| !taken.under || !taken.import.field_flags.is_unchanged())
            .map(|taken| taken.widget)
            .collect();
        outcome.widgets = outcome.widgets.saturating_add(changed.len());
        // §12.7.8.3.2 replaces "the values of the entries in the FDF field dictionary", so an
        // import replaces what it states and nothing else (ADR 3965). Each earlier import's
        // entries are kept to be stood under the new one's, and so is each earlier dictionary's
        // of this file: the sentence is about one dictionary, so a second of the same name is a
        // second replacement over the first (ADR 6176).
        let mut earlier: BTreeMap<ObjectId, crate::forms_data::Import> = matched
            .iter()
            .filter_map(|taken| Some((taken.widget, self.imported.get(&taken.widget)?.clone())))
            .collect();
        // An import that states a value is the later statement about that value, after a reset
        // and after what a person typed alike (ADR 1796). One that states none replaces neither,
        // and one of a field above is kept under what was typed: an undo of the typing leaves
        // the field inheriting it (ADR 9861).
        let replaced: BTreeSet<ObjectId> = matched
            .iter()
            .filter(|taken| taken.import.value.is_some() && !taken.under)
            .map(|taken| taken.widget)
            .collect();
        self.forget_statements(form.table(), &replaced);
        for Taken { widget, import, .. } in matched {
            let import = self.in_the_widgets_terms(
                document,
                widget,
                form.siblings(widget),
                import,
                (appearances, form.held(), outcome, awaiting),
            );
            self.import_options(document, widget, import.options.as_deref());
            let import = self.under_the_import(document, widget, import, earlier.get(&widget));
            earlier.insert(widget, import.clone());
            self.imported.insert(widget, import);
        }
    }

    /// One matched FDF field dictionary made a statement about `widget`: its value in the field's
    /// own terms (an `/Opt` position mapped by `siblings`, ADR 4115) and held to `/MaxLen`, its
    /// `/APRef` resolved where the page is this document's. What [`Self::import_matched`] keeps
    /// for a document field and what a renaming template keeps for its copy alike (ADR 6205).
    pub(super) fn in_the_widgets_terms<'a>(
        &self,
        document: &'a Document,
        widget: ObjectId,
        siblings: &[ObjectId],
        mut import: crate::forms_data::Import,
        (appearances, held, outcome, awaiting): (
            &mut NamedPageAppearances<'a>,
            &mut crate::forms_data::Matching,
            &mut Imported,
            &mut Vec<super::AwaitedPage>,
        ),
    ) -> crate::forms_data::Import {
        let stated = import
            .value
            .take()
            .map(|value| in_the_fields_terms(document, widget, siblings, value));
        import.value = held_to_max_len(document, widget, self.script_char_limit(widget), stated);
        appearances.resolve(
            (document, widget),
            &mut import,
            held.copies(),
            outcome,
            awaiting,
        );
        import
    }

    /// One import over what already stands for the widget: §12.7.8.3.2 replaces the entries the
    /// FDF field states, so every entry it does not state is the earlier import's, where there
    /// was one (ADR 3965).
    ///
    /// The value is the one entry with a fourth source beside the file and an earlier import. A
    /// person's entry stays in the log above the import and answers for itself; a reset's `/DV`
    /// is taken into the import here, a `null` where the field has none (§12.7.6.3's "its V
    /// entry shall be removed"), because the import stands over the reset in
    /// [`ViewState::annotation`]'s order. Where neither and no earlier import stated one, the
    /// value stays unstated and the file's `/V` is what the field holds.
    fn under_the_import(
        &mut self,
        document: &Document,
        widget: ObjectId,
        mut import: crate::forms_data::Import,
        earlier: Option<&crate::forms_data::Import>,
    ) -> crate::forms_data::Import {
        if let Some(earlier) = earlier {
            import = import.over(earlier);
        } else if import.value.is_none() && self.reset.remove(&widget) {
            let object = document.value_of(widget);
            import.value = Some(object.as_dict().map_or(Object::Null, |dict| {
                Inherited::of(document, dict).get(document, "DV")
            }));
            // The reset set the field's own `/V`.
            import.above.value = 0;
        }
        import
    }

    /// Where the `/V` and the `/Ff` this widget shows were stated, as the view stands: what an
    /// import of a field above the widget's own is judged by (ADR 9861).
    ///
    /// A person's entry and a script's are statements of the field's own value. An earlier
    /// import's stands as near the widget as the field it was stated of. A reset sets `/V` to
    /// `/DV` where the field has one, which is a value of its own, and removes it where it has none
    /// (§12.7.6.3), which leaves the field to inherit; so does a clear. A reset that changed
    /// nothing states nothing. Each answer is what the document [`Self::save`] writes would give.
    fn standing(&self, document: &Document, widget: ObjectId) -> Standing {
        let import = self.imported.get(&widget);
        let written = self.edited.get(&widget).map(|entry| entry.value.is_some());
        let value = if written == Some(false) {
            // A clear removes the field's `/V`, as a reset without a `/DV` does.
            Stated::Nowhere
        } else if let Some(value) = import.and_then(|import| import.value.as_ref()) {
            // A `null` is what a reset without a `/DV` left under a later import.
            if value.is_null() {
                Stated::Nowhere
            } else {
                Stated::Before(import.map_or(0, |import| import.above.value))
            }
        } else if self.reset.contains(&widget) {
            match reset_value(document, widget) {
                Reset::Unchanged => Stated::InTheDocument,
                Reset::Removed => Stated::Nowhere,
                Reset::Default => Stated::Before(0),
            }
        } else {
            Stated::InTheDocument
        };
        let flags = import
            .filter(|import| !import.field_flags.is_unchanged())
            .map_or(Stated::InTheDocument, |import| {
                Stated::Before(import.above.flags)
            });
        Standing {
            value,
            written_over: written == Some(true),
            flags,
        }
    }

    /// States Table 249's `/Opt` for one widget of a choice field: ISO 32000-2 §12.7.8.3.2's
    ///
    /// > Unless otherwise indicated in the table, importing a field causes the values of the
    /// > entries in the FDF field dictionary to replace those of the corresponding entries in the
    /// > field with the same fully qualified name in the target document.
    ///
    /// over Table 249's "\[r]equired; choice fields only" `/Opt`, "\[a]n array of options that
    /// shall be presented to the user". The replacement is the one a script's `setItems` makes of
    /// Table 234's `/Opt`, so it is stated as that property: the host's control lists the new
    /// options, a list box's appearance draws them, an index names one of them and a save writes
    /// them as the field's `/Opt` (ADR 2816). A Table 249 element is an option, or an option and a
    /// default appearance string, so each becomes an option whose label is also its value. A
    /// field that is not a choice field has no `/Opt` to replace and takes nothing.
    fn import_options(
        &mut self,
        document: &Document,
        widget: ObjectId,
        options: Option<&[String]>,
    ) {
        let Some(options) = options else {
            return;
        };
        let Some(dict) = document.value_of(widget).as_dict().cloned() else {
            return;
        };
        let field = crate::appearance::Field::read(document, &dict, FieldValue::Stored);
        if !matches!(
            field.kind,
            Some(crate::appearance::FieldKind::Choice { .. })
        ) {
            return;
        }
        let property = Property::Options(
            options
                .iter()
                .map(|label| crate::form::Choice {
                    export: None,
                    label: label.clone(),
                })
                .collect(),
        );
        let held = self.scripting.drawn.entry(widget).or_default();
        held.retain(|kept| !kept.replaces(&property));
        held.push(property);
    }

    /// Whether Table 227's `ReadOnly` reaches any widget of this field, as the view state stands:
    /// a script's `readonly` over the file's flag, and an import's Table 249 flags over the
    /// file's (ADRs 1603, 3965). `false` for a name the document has no field for.
    #[must_use]
    pub fn field_read_only(&self, document: &Document, name: impl FieldAddress) -> bool {
        let name = name.addressed();
        let table = widgets_by_field_name(document);
        let Some(widgets) = table.widgets_of(&name) else {
            return false;
        };
        let scripted = self.script_read_only_of(&name);
        widgets.iter().any(|widget| {
            // not a repair: a script's override of the read-only flag when one has set it, else
            //   the file's own flag stands; nothing is replaced.
            scripted
                .unwrap_or_else(|| is_read_only(document, *widget, self.imported_flags(*widget)))
        })
    }

    /// Sets the value of every widget of one field, the way a person typing into it does.
    ///
    /// §12.7.4.2 makes a field's identity its *fully qualified name*, and §12.7.4.1 lets one
    /// field own several widget annotations — "a field's value is shared by all of its widgets"
    /// is the practical consequence, and it is why this takes a name and applies to a set. The
    /// name table is the same §12.7.4.2 walk §12.6.4.11's hide action, §12.7.6.3's reset and
    /// §12.7.8's import all use, so all four agree about what a field is called.
    ///
    /// [`Entered::Cleared`] clears the field, which is not the same as never having touched it:
    /// the first shows nothing and the second shows Table 226's `/V`.
    ///
    /// Returns how many widgets took the value. Zero means the document has no field of that
    /// name — a caller's mistake rather than a document's — that every widget of it is Table 227's
    /// `ReadOnly` and the host has not lifted the flag through [`Self::reach_read_only`] (the
    /// reader's level for it is the host's to ask first, ADR 4007), that [`Entered::Chosen`] named §12.7.5.4's
    /// options on a field that is not one of §12.7.5.4's, which is a caller's mistake again, or
    /// that the field's keystroke script refused the characters or the selection — Table 199's
    /// `/K` "may check the added text for validity and reject or modify it", which is the document
    /// refusing again, one character at a time (ADR 1579).
    ///
    /// # Table 199's scripts, and the commit
    ///
    /// A text value is *typed*: `/K` judges it here, the field shows it as typed, and its format,
    /// its validation and the keystroke's commit form wait for [`Self::commit_field`]. A choice is
    /// judged by `/K` too, since the entry is performed when the user "modifies the selection in a
    /// scrollable list box": the change handed to it is the option the selection names, and a
    /// script that rewrites the change to another option's text selects that option (ADR 1786).
    /// Every value
    /// this takes is a value change, so Table 224's `/CO` is walked after it, which is what keeps a
    /// total following its lines while they are typed (ADR 1579).
    ///
    /// # What §12.7.5.4's two value shapes cost, and where they are decided
    ///
    /// [`Entered::Chosen`] names Table 234's `/Opt` entries by index and the clause states what
    /// `/V` then says:
    ///
    /// > If the field does not allow multiple selection -that is, if the MultiSelect flag ( PDF
    /// > 1.4 ) is not set -or if multiple selection is supported but only one item is currently
    /// > selected, V is a text string representing the selected item, as given in the field
    /// > dictionary's Opt array. If multiple items are selected, V is an array of such strings.
    ///
    /// and its next sentence, a parenthesis, says which of a two-element `/Opt` entry that string
    /// is: the second. **It is stated here in prose rather than quoted**, because the published
    /// wording is *the name string is the second of the two array elements* and Errata Collection
    /// 3's Issue #214 replaces the term *name string* with *string* wherever ISO 32000-2:2020
    /// prints it. The erratum is one `Text` note and a handful of illustrative strikes on Table
    /// 32, so nothing is struck here for `spec-errata check` to land on and `doc/md/` carries the
    /// published wording; the meaning is the same under either printing, and this tree quotes
    /// neither.
    ///
    /// So one index becomes a string, several become an array of strings, and none becomes no `/V`
    /// at all — "\[t]he default value of V is null , indicating that no item is currently selected."
    /// That resolution happens **here**, once, because it needs the field's own `/Opt` and because
    /// the appearance, the description a host reads back and the file a save writes must not each
    /// do it separately. Table 234's `/I` is kept beside the value for the same reason: the entry
    /// is the indices, and deriving them again from labels that may repeat is exactly the tie `/I`
    /// exists for.
    ///
    /// Table 233 bit 22 is obeyed rather than carried — "if clear, at most one item shall be
    /// selected" — by taking the first index in `/Opt` order, which is the same shape ADR 0197
    /// gave Table 231 bit 24: this program is what selects, so the `shall` binds it, and cutting
    /// what will not fit keeps the control usable where refusing the whole edit would not.
    ///
    /// # What this does **not** consult, and where it went
    ///
    /// §12.8.2.2's `/DocMDP` and §7.6.4.2's Table 22 restrict this operation, and neither is
    /// checked here. It is not a question this function can answer: `CLAUDE.md` makes how much of a
    /// document's restrictions a reader obeys the *reader's* policy, with four levels of it, and
    /// two of those levels have to describe the operation to a person before it happens. A refusal
    /// expressed as a count of widgets can become none of that. So [`crate::restriction::asserted`]
    /// states what the document asserts — with its clause and its level — and the host that has the
    /// policy decides, once per operation, before calling this. ADR 0212.
    ///
    /// **Nothing is written to the file.** `CLAUDE.md`'s rule 1 makes the document immutable;
    /// what a person did is a log beside it, and turning that log into §7.5.6's incremental
    /// update is a separate operation with its own clause.
    ///
    /// # What Table 231 bit 24 takes away
    ///
    /// §12.7.5.3's `DoNotScroll` makes a full field stop accepting text — "\[o]nce the field is
    /// full, no further text shall be accepted for interactive form filling" — and this is the
    /// one place in the tree a person's text is accepted, so it is where the `shall` binds. A host
    /// sends whole values rather than keystrokes, so what was entered is the run by which `value`
    /// differs from the field's text, and **the field takes as much of the beginning of that run
    /// as fits**: what stood after it stays, because "no further text" is about the text entered
    /// and not the text there (ADR 10052). Table 232's `/MaxLen` is held the same way. Where the
    /// flag is clear, or the field is not a text field, or nothing about the widget can be laid
    /// out, the value is taken whole.
    ///
    /// **One field, one value, so the shortest prefix wins.** §12.7.4.1 makes a field's value
    /// shared by all of its widgets and Table 231's flag belongs to the *field*; a value that
    /// overflowed one widget's rectangle while fitting another's would be a field that is full
    /// and not full at once, and the reading that keeps every widget showing the whole value is
    /// the one that keeps the clause's sentence true of the field.
    pub fn set_field(
        &mut self,
        document: &Document,
        name: impl FieldAddress,
        value: &Entered,
    ) -> usize {
        let name = name.addressed();
        let name = &name;
        let table = widgets_by_field_name(document);
        let Some(widgets) = table.widgets_of(name) else {
            return 0;
        };
        // Table 227 bit 1: an interactive processor shall not allow a *user* to change the
        // value. A person is exactly who this refuses, which is what separates it from
        // §12.7.6.3's reset and §12.7.8's import — both of those are the *document* changing
        // its own value, and neither is a user.
        // A script's `readonly` is the document changing its own flag, and it stands over the
        // file's either way (ADR 1603). The flag is a restriction on the reader, so it binds only
        // where the reader's level for it is `on`: the host asks the level before the fill and
        // says through `reach_read_only` whether it was lifted (ADR 4007).
        let read_only = self.script_read_only_of(name);
        let taking: Vec<ObjectId> = widgets
            .iter()
            .copied()
            // not a repair: a script's override of the read-only flag when one has set it, else
            //   the file's own flag stands; nothing is replaced.
            .filter(|widget| {
                self.reaches_read_only()
                    || !read_only.unwrap_or_else(|| {
                    is_read_only(document, *widget, self.imported_flags(*widget))
                })
            })
            // Fields of one name share their value (§12.7.4.2), and one of them that holds none is
            // asked for itself: a text field listed first does not take its value into the
            // signature of a field that bears its name (ADR 9960).
            .filter(|widget| has_no_value(document, *widget).is_none())
            .collect();
        // A selected button is its on-state name, with the widget kept beside it, and a value of a
        // shape the field's type cannot hold is no edit of it (ADR 3311).
        let Some((selection, selected)) =
            admitted(document, &taking, value, |widget| self.scripted(widget))
        else {
            return 0;
        };
        // not a repair: the user's own typed text, or the text a script's key handler changed it
        //   to, not a value the file states.
        let value = selection.as_ref().unwrap_or(value);
        let spelled = match value {
            Entered::Text(text) if text.contains("\r\n") => taking
                .first()
                .and_then(|widget| self.text_of(document, *widget))
                .map(|old| Entered::Text(scripts::respelled(&old, text))),
            _ => None,
        };
        // not a repair: the user's own typed text, its line breaks no longer than the field has
        //   them, not a value the file states.
        let value = spelled.as_ref().unwrap_or(value);
        // Table 199's `/K`, which "may check the added text for validity and reject or modify it":
        // a keystroke script judges the characters before any widget takes them, and a refusal
        // leaves the field as it was (ADR 1579). The entry's trigger is also when the user
        // "modifies the selection in a scrollable list box", so a choice is judged the same way,
        // its change being the option the selection names (ADR 1786).
        let rewritten;
        let value = match value {
            Entered::Text(text) => match self.keystroke_verdict(document, &taking, text) {
                scripts::Verdict::Stands => value,
                scripts::Verdict::Rejected => return 0,
                scripts::Verdict::Rewritten(text) => {
                    rewritten = Entered::Text(text);
                    &rewritten
                }
            },
            Entered::Chosen(indices) => match self.selection_verdict(document, &taking, indices) {
                scripts::Selected::Stands => value,
                scripts::Selected::Rejected => return 0,
                scripts::Selected::Chooses(option) => {
                    rewritten = Entered::Chosen(vec![option]);
                    &rewritten
                }
            },
            // `Selected` was made its state's `Text` above.
            Entered::Cleared | Entered::Selected(_) => value,
        };
        // What of typed characters the field's `DoNotScroll` room takes, measured once: the
        // value written and whether the typing filled the field both read it.
        let taken = match value {
            Entered::Text(text) => Some(self.taken_of(document, &taking, text)),
            _ => None,
        };
        let entry = match value {
            Entered::Cleared | Entered::Selected(_) => Entry {
                value: None,
                indices: None,
                on: None,
            },
            Entered::Text(text) => Entry {
                // §7.9.2.2's text string, which is what Table 226 makes `/V` for a text field and
                // so what §12.7.4.3 lays out. Encoded once, here, rather than again at the save:
                // the appearance and the file then carry the same bytes by construction.
                value: Some(Object::String(
                    pdf_syntax::text_string::encode_text_string(
                        // not a repair: the user's own typed text, or the text a script's key
                        //   handler changed it to, not a value the file states.
                        taken.as_deref().unwrap_or(text),
                    )
                    .into(),
                )),
                indices: None,
                on: None,
            },
            Entered::Chosen(indices) => {
                let scripted = taking
                    .first()
                    .map_or(&[][..], |widget| self.scripted(*widget));
                match chosen(document, taking.first().copied(), scripted, indices) {
                    Some(entry) => entry,
                    None => return 0,
                }
            }
        };
        // §12.7.5.3's file-select control keeps the contents beside the pathname, so a value set
        // any other way takes them with it: a pathname and bytes that no longer belong to it
        // would be the wrong file submitted under the right name.
        self.chosen.remove(name);
        self.hold_entered(document, name, &taking, value, taken.as_deref());
        let mut applied = 0_usize;
        for widget in &taking {
            // The four statements about a value answer one question, so a widget belongs to
            // exactly one of them: what a person typed is the latest of the four.
            self.reset.remove(widget);
            self.imported.remove(widget);
            let mut entry = entry.clone();
            entry.on = selected.map(|chosen| goes_on(document, chosen, *widget));
            self.edited.insert(*widget, entry);
            applied = applied.saturating_add(1);
        }
        // Table 224's `/CO` orders the recalculation "when the value of any field changes". Typed
        // text and a pick in a list are held for the commit, which is that change and calculates
        // (ADR 7654); a clear or a button's state is whole when it is made, with no commit to
        // follow, so it calculates here, with itself as `event.source`.
        if applied > 0 && matches!(value, Entered::Cleared | Entered::Selected(_)) {
            self.recalculate_scripts(document, &table, name);
        }
        applied
    }

    /// What the field whose widgets are `taking` takes of the whole text `text` entered into it:
    /// `text` with the end of the run entered left out where the field is full
    /// ([`Self::set_field`], ADR 10052).
    ///
    /// A field whose text is over its limit already — the file may state one — takes nothing
    /// entered and still lets a person delete. What was not taken is said, since a paste cut short
    /// looks like one that was not ([`Self::take_left_out`]).
    fn taken_of(&mut self, document: &Document, taking: &[ObjectId], text: &str) -> String {
        let first = taking.first().copied();
        // not a repair: a field stating no value holds the empty text (Table 226's `/V` is
        //   optional).
        let old = first
            .and_then(|widget| self.text_of(document, widget))
            .unwrap_or_default();
        let limit =
            first.and_then(|widget| char_limit(document, widget, self.script_char_limit(widget)));
        let taken = accepted(document, taking, (&old, text), limit);
        if let Some(widget) = first {
            let left = text.chars().count().saturating_sub(taken.chars().count());
            self.leave_out(document, widget, left);
        }
        taken
    }

    /// Says that a full field did not take `left` of the characters entered into it, `widget` being
    /// one of its own; nothing where it took them all.
    pub(in crate::view) fn leave_out(
        &mut self,
        document: &Document,
        widget: ObjectId,
        left: usize,
    ) {
        if left == 0 {
            return;
        }
        // §14.9.3's name, since the sentence is for the person typing.
        let name = field_name_of(document, widget);
        self.left_out.push(format!(
            "{name}: the field is full, so {left} of the characters entered were not taken \
             (ISO 32000-2 §12.7.5.3, Table 231's DoNotScroll and Table 232's MaxLen)"
        ));
    }

    /// What the values entered since this was last asked were cut of, one sentence for each that a
    /// full field did not take whole.
    ///
    /// Beside [`Self::script_reports`], which keeps a sentence once because it states a condition of
    /// the document: this is what happened to one entry, and the second paste cut like the first is
    /// cut as much (ADR 10107). A host that replays its log drops the answer, the entries having
    /// been told of when they were made.
    pub fn take_left_out(&mut self) -> Vec<String> {
        std::mem::take(&mut self.left_out)
    }

    /// Holds an edit for its commit: characters are typed and a choice is selected, and either is
    /// committed later; a clear is whole when it is made. ISO 32000-2 §12.7.5.4, Table 233 bit 27
    /// (`CommitOnSelChange`) makes a selection a value that waits for its commit like typed text
    /// does:
    ///
    /// > If clear, the new value is not committed until the user exits the field.
    ///
    /// and with the bit set a host commits at once, so the commit — and the `/V` validation it
    /// runs — is the same commit either way (ADR 2816). The whole text, before `accepted` cuts it
    /// to the field's room, is XFA's `fullText`.
    fn hold_entered(
        &mut self,
        document: &Document,
        name: &QualifiedName,
        taking: &[ObjectId],
        value: &Entered,
        taken: Option<&str>,
    ) {
        match value {
            Entered::Text(whole) => {
                self.begin_typing(document, name, taking);
                // not a repair: the user's own typed text, or the text a script's key handler
                //   changed it to, not a value the file states.
                let full = scripts::fills(document, taking, whole, taken.unwrap_or(whole));
                self.hold_typing(name, Some((whole, full)));
            }
            Entered::Chosen(_) => {
                self.begin_typing(document, name, taking);
                self.hold_typing(name, None);
            }
            Entered::Cleared | Entered::Selected(_) => {
                self.uncommitted.remove(name);
                self.hold_typing(name, None);
            }
        }
    }

    /// Fills §12.7.5.3's file-select control with a file a person chose.
    ///
    /// Table 231 bit 21 says what such a field is:
    ///
    /// > If the FileSelect flag ( PDF 1.4 ) is set, the field shall function as a file-select
    /// > control. In this case, the field's text represents the pathname of a file whose contents
    /// > shall be submitted as the field's value
    ///
    /// — so this does both halves at once, which is why it is one method rather than
    /// [`Self::set_field`] and a second call: the value becomes the pathname, laid out and drawn
    /// like any other text, and [`ChosenFile::bytes`] are kept beside it for
    /// `crate::submission::compose` to put in §12.7.6.2's body. Setting the value any other way
    /// afterwards drops the contents, so the two cannot disagree.
    ///
    /// **The bytes come from outside and that is the point.** `CLAUDE.md` principle 3 gives this
    /// process no filesystem, and a *document* naming a path would be a document asking to read
    /// an arbitrary file — which `crate::submission` refuses by name and still does. What this
    /// takes is a file a **person** chose, read by whoever ran the chooser, which is the same
    /// division `viewer_host::policy::read_import` draws one clause over (ADR 1216).
    ///
    /// Returns how many widgets took the value, and **zero where the field is not a file-select
    /// control**: the flag is what makes a pathname a value at all, so a field without it takes
    /// nothing here rather than taking the pathname as ordinary text.
    pub fn choose_file(
        &mut self,
        document: &Document,
        name: impl FieldAddress,
        chosen: ChosenFile,
    ) -> usize {
        let name = name.addressed();
        if !is_file_select(document, &name) {
            return 0;
        }
        let applied = self.set_field(document, &name, &Entered::Text(chosen.pathname.clone()));
        if applied == 0 {
            return 0;
        }
        self.chosen.insert(name, chosen);
        applied
    }

    /// The file a person chose for one field, or `None` where nobody chose one.
    ///
    /// Asked by `crate::submission::compose`, which is the one clause the contents are for.
    #[must_use]
    pub fn chosen_file(&self, name: &str) -> Option<&ChosenFile> {
        // not a repair: a name no field was given a file under is the lookup's answer.
        self.chosen
            .iter()
            .find_map(|(key, chosen)| key.eq_text(name).then_some(chosen))
    }

    /// What one field's value is *now*, as §12.7.4.3 would lay it out.
    ///
    /// The four statements about a value in their own order — what a person typed, what §12.7.8's
    /// import replaced it with, what §12.7.6.3's reset put back, and Table 226's `/V` — which is
    /// the order [`ViewState::annotation`] already resolves them in, asked here by *field* rather
    /// than by widget because §12.7.4.1 makes a value shared by all of a field's widgets.
    ///
    /// `None` means the field's value is **not text** — a button selects an appearance, a
    /// signature holds a dictionary — and `Some("")` means a text field with nothing in it. A host
    /// deciding where to send the keyboard needs those to be two answers, which is why an empty
    /// field is not folded into the absent one.
    ///
    /// A field a person **cleared** and one that never had a value both answer `Some("")`: the
    /// difference between them is a fact about the edit log rather than about what is on the page,
    /// and a host asking "what does this field say" is asking the second question.
    ///
    /// **Why a host needs this at all.** Since ADR 0197 a field carrying §12.7.5.3's `DoNotScroll`
    /// takes only as much of a value as fits its rectangle, so a host that kept its own buffer of
    /// what it had typed would diverge from the field on the first character past the edge. A host
    /// that reads this back after every keystroke cannot: the value it appends to is the value the
    /// document has.
    ///
    /// **And the string may not be the field's characters**, which is what the second half of the
    /// answer is for. Table 231 bit 14 — *"\[c]haracters typed from the keyboard shall instead be
    /// echoed in some unreadable form, such as asterisks or bullet characters"* — makes a password
    /// field answer with bullets, and a host obeying the paragraph above would then write those
    /// bullets back as the next value. [`ShownValue::obscured`] is `true` for exactly that string,
    /// so the exception is something a caller reads rather than something it has to know. ADR 0247.
    #[must_use]
    pub fn field_value(&self, document: &Document, name: impl FieldAddress) -> Option<ShownValue> {
        let table = widgets_by_field_name(document);
        let widget = table.widgets_of(&name.addressed())?.first().copied()?;
        let object = document.value_of(widget);
        let dict = object.as_dict()?;
        // The same `Field::read` the appearance takes, so that a host is told what will be drawn
        // rather than a second reading of the same four statements.
        crate::appearance::field_text_value(document, dict, self.annotation(widget).value)
    }

    /// Where the caret sits in whatever is at a point, as a segment in **default user space**.
    ///
    /// **Two kinds of thing answer**, and §12.5.6.6 is why the second does: a widget whose field
    /// §12.7.4.3 lays text out for, and a free text annotation a person added, whose own clause
    /// sends it to that same subclause. The rest of this comment is written of a field because
    /// that is where it started, and every word of it holds for the other.
    ///
    /// `[x0, y0, x1, y1]`: the end on the descent side of the baseline, then the end on the
    /// ascent side. Two points rather than a rectangle because a caret has no width — how thick
    /// it is drawn is a platform's convention and not a fact about the document — and because a
    /// widget's `/R`, its appearance's `/Matrix` or a `/DA`'s `Tm` can turn it, and a rectangle
    /// could only describe the cases where none of them does.
    ///
    /// The offset is a byte offset into the value [`Self::field_value`] answers with, clamped to
    /// its length: the two are the same string by construction, so a host that appends a
    /// character to what it read back can ask where the next one goes without translating
    /// anything. An offset inside a character counts that character as still to come.
    ///
    /// `None` where no widget covers the point, where the field is not one §12.7.4.3 lays text
    /// out for, and where the value could not be laid out at all — which is the same condition
    /// that makes the page report the field.
    ///
    /// **The standard states no caret.** §12.5.6.11's caret *annotation* is a different object
    /// entirely; what this is derived from is where §12.7.4.3 puts the next glyph, and what a
    /// cursor looks like is the host's. ADR 0211.
    #[must_use]
    pub fn caret_at(
        &self,
        document: &Document,
        page: &crate::Page,
        x: f32,
        y: f32,
        offset: usize,
    ) -> Option<[f32; 4]> {
        let (id, dict) = self.typeable_at(document, page, x, y)?;
        crate::appearance::caret(document, &dict, self.annotation(id), offset)
    }

    /// Which byte of a field's value a point inside it falls nearest, as an offset into it.
    ///
    /// [`Self::caret_at`]'s inverse, and what a click inside a value needs: that one takes an
    /// offset and answers a place, this takes a place and answers an offset. Both are computed
    /// inside §12.7.4.3's own layout walk, so an offset this answers with, handed straight back to
    /// [`Self::caret_at`], puts the cursor where the click was.
    ///
    /// `at` names the widget, in default user space, exactly as [`Self::caret_at`]'s point does;
    /// `point` is the place inside it to measure, in the same space. They are the same point on a
    /// click and different ones during a drag, which is the whole reason there are two: a drag
    /// that leaves the widget's rectangle is still a drag inside that field's value.
    ///
    /// **The answer is the nearest boundary and never a refusal**, which is a choice: a point past
    /// the end of a line answers that line's end and a point below every line answers the last.
    /// A press a host has already decided is a press into a field has to leave the cursor
    /// somewhere. ADR 0225.
    ///
    /// `None` in exactly the cases [`Self::caret_at`] answers `None` in — no widget under `at`, a
    /// field §12.7.4.3 lays no text out for, or a value that could not be laid out.
    #[must_use]
    pub fn offset_at(
        &self,
        document: &Document,
        page: &crate::Page,
        at: (f32, f32),
        point: (f32, f32),
    ) -> Option<usize> {
        let (id, dict) = self.typeable_at(document, page, at.0, at.1)?;
        crate::appearance::offset_at(document, &dict, self.annotation(id), point)
    }

    /// The shapes covering a byte range of a field's value, in **default user space**.
    ///
    /// One quadrilateral per line the range touches, `[x0, y0, … x3, y3]`, between the same ascent
    /// and descent the caret stands between — so a host draws a highlight the height of its own
    /// cursor. Four corners rather than a rectangle for the reason [`Self::caret_at`] answers two
    /// points: Table 192's `/R`, an appearance's `/Matrix` and a `/DA`'s `Tm` can each turn it.
    ///
    /// **Not two carets**, and that is the whole reason this exists: §12.7.5.3's Table 231 bit 13
    /// lets the layout break a value into lines a caller cannot see, so the lines *between* the
    /// two ends of a selection are this crate's to name. ADR 0225.
    ///
    /// The two offsets are into the value [`Self::field_value`] answers with, in either order, and
    /// the range covers `from` up to but not including `to`. Empty where it covers no glyph.
    #[must_use]
    pub fn field_selection(
        &self,
        document: &Document,
        page: &crate::Page,
        at: (f32, f32),
        range: (usize, usize),
    ) -> Option<Vec<[f32; 8]>> {
        let (id, dict) = self.typeable_at(document, page, at.0, at.1)?;
        crate::appearance::selection(document, &dict, self.annotation(id), range)
    }

    /// Where each character of a field's value is drawn, in **default user space**.
    ///
    /// The positions §12.7.4.3's layout gave the glyphs while it wrote the widget's appearance — the
    /// same walk [`Self::caret_at`] and [`Self::field_selection`] are answered from — so a
    /// platform's text interface can say where one character is without laying the value out a
    /// second time. One [`FieldGlyph`] per glyph, line by line and in the order each line is
    /// displayed: a right-to-left run comes left to right, as a page's own readback does (ADR 1501).
    ///
    /// `widget` names the widget annotation, which is what an accessibility node holds rather than
    /// a point. `None` for a widget whose field §12.7.4.3 lays no characters out for — a button, a
    /// list box, a signature — and for a value that could not be laid out at all.
    #[must_use]
    pub fn field_glyphs(&self, document: &Document, widget: ObjectId) -> Option<Vec<FieldGlyph>> {
        let object = document.value_of(widget);
        let dict = object.as_dict()?;
        let glyphs = crate::appearance::glyphs(document, dict, self.annotation(widget))?;
        Some(
            glyphs
                .into_iter()
                .map(|glyph| FieldGlyph {
                    line: glyph.line,
                    bytes: glyph.bytes,
                    quad: glyph.quad,
                })
                .collect(),
        )
    }

    /// Forgets what a person typed into one field, leaving whatever the file and the actions say.
    ///
    /// Deliberately not "set it back to the old value": the old value may have been the file's
    /// own, and re-stating that as an edit would make every later save carry a change nobody
    /// made. That distinction is the reason this exists and it is invisible until a document is
    /// *written*, which is why `saving.rs` is where it is asserted.
    ///
    /// **This is not what this tree's undo uses.** `viewer_core::Open` makes undo a *replay* rather
    /// than an inverse — the log is cleared with [`Self::clear_all_fields`] and re-applied up to
    /// the cursor — so forgetting one field is what a replay does by not reaching that entry, and a
    /// second route to the same state is not what a host is missing. What is left here is the
    /// per-field operation itself, for a caller that wants it without a log.
    pub fn clear_field(&mut self, document: &Document, name: &str) -> usize {
        let table = widgets_by_field_name(document);
        let Some(widgets) = table.get(name) else {
            return 0;
        };
        for widget in widgets {
            self.edited.remove(widget);
        }
        self.uncommitted.retain(|key, _| !key.eq_text(name));
        self.recalculate_scripts(document, &table, name);
        widgets.len()
    }

    /// Forgets every value that has been given a field since the document opened — typed, reset,
    /// imported or set by a script — leaving the file's own.
    ///
    /// What a replay of the edit log starts from: an undo re-applies the log's surviving prefix
    /// rather than inverting its last entry, so the state it applies to has to be the one before
    /// any of it. See `viewer-core`'s `Open::replay` for why replaying beats inverting.
    pub fn clear_all_fields(&mut self) {
        self.edited.clear();
        self.imported.clear();
        self.reset.clear();
        self.uncommitted.clear();
        // §12.7.5.3's contents go with the pathnames they belong to: a replay that put one back
        // without the other would submit a file nobody chose.
        self.chosen.clear();
    }

    /// Every field a person has typed into or chosen among, by widget, in object order.
    ///
    /// What a host asks to know whether there is anything to save. The value is the statement
    /// [`ViewState::annotation`] would answer with, which is the one the appearance is drawn from
    /// — so a caller looking at this and a caller looking at the page are looking at one reading.
    pub fn edits(&self) -> impl Iterator<Item = (ObjectId, FieldValue<'_>)> {
        self.edited.iter().map(|(widget, entered)| {
            (
                *widget,
                entered.as_field_value(self.imported_flags(*widget)),
            )
        })
    }
}

/// An imported value read back from the terms a submission exports it in, so that this program's
/// export and its import are inverses (ADR 3968).
///
/// The two clauses `crate::submission::choice_export` and `crate::submission::button_export`
/// apply, read the other way:
///
/// - §12.7.5.4: an `/Opt` pair's first element is "the export value that shall be used when
///   exporting interactive form field data from the document", while `/V` names the second, the
///   option's text. A string that is an option's export value is that option's text; one that
///   is no export value is left as stated, so a file that states the text is read as it was.
/// - Table 230's `/Opt` for a check box or a radio button: "\[e]ach entry shall be a text string
///   representing the on state of the corresponding widget annotation". A text string that is
///   the entry at a widget's position among `siblings` — the field's widgets, in the order the
///   export counts them — is that widget's on state's name, which is what `/V` holds. A name is
///   already a state and is left as stated.
fn in_the_fields_terms(
    document: &Document,
    widget: ObjectId,
    siblings: &[ObjectId],
    value: Object,
) -> Object {
    use crate::appearance::{Field, FieldKind};

    let object = document.value_of(widget);
    let Some(dict) = object.as_dict() else {
        return value;
    };
    let field = Field::read(document, dict, FieldValue::Stored);
    match field.kind {
        Some(FieldKind::Choice { .. }) => {
            let options = crate::form::options(document, &field);
            let text_of = |item: Object| -> Object {
                let Object::String(bytes) = &item else {
                    return item;
                };
                let stated = pdf_syntax::text_string(bytes);
                options
                    .iter()
                    .find(|option| option.export.as_deref() == Some(stated.as_str()))
                    .map_or(item, |option| {
                        Object::String(
                            pdf_syntax::text_string::encode_text_string(&option.label).into(),
                        )
                    })
            };
            match value {
                Object::Array(items) => Object::Array(items.iter().cloned().map(text_of).collect()),
                other => text_of(other),
            }
        }
        Some(FieldKind::Button { toggling: true }) => {
            let Object::String(bytes) = &value else {
                return value;
            };
            let stated = pdf_syntax::text_string(bytes);
            let options = field
                .chain()
                .into_iter()
                .map(|source| document.get_key(source, "Opt"))
                .find(|options| options.as_array().is_some());
            let position = options
                .as_ref()
                .and_then(Object::as_array)
                .and_then(|options| {
                    options.iter().position(|option| {
                        document
                            .resolve(option)
                            .as_string()
                            .is_some_and(|text| pdf_syntax::text_string(text) == stated)
                    })
                });
            position
                .and_then(|position| siblings.get(position))
                .and_then(|sibling| {
                    let object = document.value_of(*sibling);
                    crate::appearance::on_state(document, object.as_dict()?)
                })
                .map_or(value, Object::Name)
        }
        _ => value,
    }
}

/// The field a widget belongs to: the nearest dictionary of its `/Parent` chain, itself first, that
/// states §12.7.4.2's `/T` — "\[a] field dictionary that does not have a partial field name ( T
/// entry) of its own shall not be considered a field but simply a Widget annotation" — or the
/// widget itself where none does, or where the chain returns to a field it has passed.
pub(super) fn named_field(document: &Document, widget: ObjectId) -> ObjectId {
    for (id, current) in crate::inheritance::ancestors_of(document, widget) {
        // A parent written inside its child has no object to name it by.
        let Some(id) = id else {
            break;
        };
        if current.get("T").is_some() {
            return id;
        }
    }
    widget
}

/// Why nobody but its own maker gives this field a value, where that is so: asked once for a person,
/// a script, an import and a reset alike (ADR 9973).
///
/// §12.7.5.5 makes a signature field a form field "that contains a digital signature", whose `/V` is the
/// signature dictionary: any other value written over it, or its removal, would take the signature off
/// a signed document, and only signing puts one there. §12.7.5.2.2 says of a push button that "it shall
/// not use the V and DV entries in the field dictionary".
pub(super) fn has_no_value(document: &Document, widget: ObjectId) -> Option<&'static str> {
    use crate::appearance::{Field, FieldKind};

    let object = document.value_of(widget);
    match Field::read(document, object.as_dict()?, FieldValue::Stored).kind? {
        FieldKind::Signature => Some("a signature field's value is its signature (§12.7.5.5)"),
        FieldKind::Button { toggling: false } => Some("a push button has no value (§12.7.5.2.2)"),
        FieldKind::Button { .. } | FieldKind::Text | FieldKind::Choice { .. } => None,
    }
}

/// What §12.7.6.3's reset did to a field's `/V`.
enum Reset {
    /// Nothing: the document's value is the default already.
    Unchanged,
    /// Set it to the field's `/DV`.
    Default,
    /// Removed it: "\[i]f no default value is defined for a field, its V entry shall be removed".
    Removed,
}

/// What a reset did to the `/V` of `widget`'s field, asked of the document's two values as
/// [`ViewState::save`] asks it.
fn reset_value(document: &Document, widget: ObjectId) -> Reset {
    let Some(dict) = document.value_of(widget).as_dict().cloned() else {
        return Reset::Unchanged;
    };
    let read = |value| crate::appearance::Field::read(document, &dict, value).value;
    let default = read(FieldValue::Default);
    if read(FieldValue::Stored) == default {
        Reset::Unchanged
    } else if default.is_some() {
        Reset::Default
    } else {
        Reset::Removed
    }
}

/// Whether a field of `widget`'s type can take `value` from a person at all.
///
/// Three of §12.7.5's types refuse what [`Entered`] can carry:
///
/// - §12.7.5.2.2's push-button and §12.7.5.5's signature field take nothing, a clear included
///   ([`has_no_value`]);
/// - §12.7.5.4's list box, and its combo box whose Table 233 bit 19 Edit is clear ("if clear, it
///   shall include only a drop-down list"), hold one or more of their own options, so typed
///   characters are a value of theirs only where they are one of the options' labels.
///
/// One more refuses a value of its own type: Table 229 bit 15 `NoToggleToOff`, "(Radio buttons
/// only) If set, exactly one radio button shall be selected at all times", so a radio set with the
/// flag takes only the on-state name of one of its buttons, `taking`: §12.7.5.2.3's `Off`, a clear
/// and any name no button answers to would each leave none selected. The
/// hosts' `viewer_host::form::toggling` refuses the click first; this is the core's own refusal,
/// which a host sending the value directly meets as well.
///
/// Every other shape is the field's own, and what the field then does with it is
/// [`ViewState::set_field`]'s.
fn takes(
    document: &Document,
    taking: &[ObjectId],
    widget: ObjectId,
    scripted: &[Property],
    value: &Entered,
) -> bool {
    use crate::appearance::{FLAG_EDIT, FLAG_NO_TOGGLE_TO_OFF, FLAG_RADIO, Field, FieldKind};
    if has_no_value(document, widget).is_some() {
        return false;
    }
    let object = document.value_of(widget);
    let Some(stored) = object.as_dict() else {
        return true;
    };
    let annotation = crate::appearance::with_rewritten_options(document, stored, scripted);
    let field = Field::read(document, &annotation, FieldValue::Stored);
    match (field.kind, value) {
        (Some(FieldKind::Button { toggling: true }), Entered::Text(_) | Entered::Cleared)
            if field.flags & FLAG_RADIO != 0 && field.flags & FLAG_NO_TOGGLE_TO_OFF != 0 =>
        {
            let Entered::Text(text) = value else {
                return false;
            };
            taking.iter().any(|button| {
                let button = document.value_of(*button);
                button
                    .as_dict()
                    .and_then(|button| crate::form::on_state(document, button))
                    .is_some_and(|name| name == *text)
            })
        }
        (Some(FieldKind::Choice { combo }), Entered::Text(text))
            if !(combo && field.flags & FLAG_EDIT != 0) =>
        {
            crate::form::options(document, &field)
                .iter()
                .any(|option| option.label == *text)
        }
        _ => true,
    }
}

/// What [`ViewState::set_field`] takes of `value` from a person, or `None` where it takes nothing.
///
/// [`Entered::Selected`] becomes its widget's on-state name, returned with the widget; a widget
/// that is not one of the field's toggling buttons is no edit. Then [`takes`] judges the shape.
fn admitted<'s>(
    document: &Document,
    taking: &[ObjectId],
    value: &Entered,
    scripted: impl Fn(ObjectId) -> &'s [Property],
) -> Option<(Option<Entered>, Option<ObjectId>)> {
    let (selection, selected) = match value {
        Entered::Selected(widget) => (
            Some(Entered::Text(selected_state(document, taking, *widget)?)),
            Some(*widget),
        ),
        _ => (None, None),
    };
    // not a repair: the user's own typed text, or the text a script's key handler changed it to,
    //   not a value the file states.
    let shape = selection.as_ref().unwrap_or(value);
    match taking.first() {
        Some(widget) if !takes(document, taking, *widget, scripted(*widget), shape) => None,
        _ => Some((selection, selected)),
    }
}

/// Whether `widget` is on after a person selected `chosen`: the button selected, and the buttons
/// answering to its name where the set is not [`exclusive`].
fn goes_on(document: &Document, chosen: ObjectId, widget: ObjectId) -> bool {
    chosen == widget || !exclusive(document, widget) && answers_alike(document, chosen, widget)
}

/// The on-state name of `widget`, where it is one of `taking` and a toggling button's: the name
/// of its `/AP` `/N` that is not `Off`, as [`crate::form::Widget::on_state`] gives it.
fn selected_state(document: &Document, taking: &[ObjectId], widget: ObjectId) -> Option<String> {
    if !taking.contains(&widget) {
        return None;
    }
    let object = document.value_of(widget);
    let dict = object.as_dict()?;
    if !toggles(document, dict) {
        return None;
    }
    crate::form::on_state(document, dict)
}

/// Whether `widget`'s button is one of a set at most one of which is on: §12.7.5.2.3's "If it is
/// not set, at most one radio button in a field shall be set at a time", for a radio button
/// whose field has `RadiosInUnison` clear.
fn exclusive(document: &Document, widget: ObjectId) -> bool {
    use crate::appearance::{FLAG_RADIO, FLAG_RADIOS_IN_UNISON, Field};
    let object = document.value_of(widget);
    object.as_dict().is_some_and(|dict| {
        let field = Field::read(document, dict, FieldValue::Stored);
        field.flags & FLAG_RADIO != 0 && field.flags & FLAG_RADIOS_IN_UNISON == 0
    })
}

/// Whether two widgets answer to the same on-state name, and so go on together where the set is
/// not [`exclusive`]: Table 229 bit 26's buttons that "use the same value for the on state will
/// turn on and off in unison", and §12.7.5.2.3's "the same behaviour" for check boxes.
fn answers_alike(document: &Document, one: ObjectId, other: ObjectId) -> bool {
    let state = |widget: ObjectId| {
        let object = document.value_of(widget);
        object
            .as_dict()
            .and_then(|dict| crate::form::on_state(document, dict))
    };
    state(one).is_some_and(|name| state(other) == Some(name))
}

/// §12.7.5.4's selection, turned into the `/V` and the `/I` the clause says it is.
///
/// `None` where the field is not one of §12.7.5.4's — an index into Table 234's `/Opt` names
/// nothing there, and Table 230's entry of the same name is a *button's* export values, so
/// resolving against it would write an export value where §12.7.5.2.3 wants an appearance-state
/// name. A caller that sends [`Entered::Chosen`] to a text field or a check box has made a mistake
/// this refuses rather than reinterprets.
///
/// The widget is any one of the field's: §12.7.4.1 makes `/Opt`, `/Ff` and the value the *field's*,
/// so every widget of it walks to the same ancestry. `scripted` is what scripts set on it, read so
/// that an index names an option of the list a script rewrote (ADR 1737).
pub(super) fn chosen(
    document: &Document,
    widget: Option<ObjectId>,
    scripted: &[Property],
    indices: &[usize],
) -> Option<Entry> {
    let object = document.value_of(widget?);
    let stored = object.as_dict()?;
    let annotation = crate::appearance::with_rewritten_options(document, stored, scripted);
    let field = crate::appearance::Field::read(document, &annotation, FieldValue::Stored);
    if !matches!(
        field.kind,
        Some(crate::appearance::FieldKind::Choice { .. })
    ) {
        return None;
    }
    let options = crate::form::options(document, &field);
    let mut wanted: Vec<usize> = indices
        .iter()
        .copied()
        // An index past the end of `/Opt` names no option, and Table 234 makes the array the whole
        // list of them: "[i]f this entry is not present, no choices should be presented to the
        // user".
        .filter(|index| *index < options.len())
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    // Table 233 bit 22: "if clear, at most one item shall be selected".
    if field.flags & crate::appearance::FLAG_MULTI_SELECT == 0 {
        wanted.truncate(1);
    }
    let labels: Vec<Object> = wanted
        .iter()
        .filter_map(|index| options.get(*index))
        .map(|option| {
            Object::String(pdf_syntax::text_string::encode_text_string(&option.label).into())
        })
        .collect();
    Some(match labels.len() {
        // "The default value of V is null , indicating that no item is currently selected."
        0 => Entry {
            value: None,
            indices: None,
            on: None,
        },
        // "V is a text string representing the selected item, as given in the field dictionary's
        // Opt array."
        1 => Entry {
            value: labels.into_iter().next(),
            indices: Some(wanted),
            on: None,
        },
        // "If multiple items are selected, V is an array of such strings."
        _ => Entry {
            value: Some(Object::Array(labels.into())),
            indices: Some(wanted),
            on: None,
        },
    })
}

/// What a field that takes at most `limit` characters holds once `new` is entered over `old`: the
/// end of the run entered left out, and everything around it kept ([`ViewState::set_field`]).
///
/// For a host that is told only how many characters a password field took.
#[must_use]
pub fn entered_at_most(old: &str, new: &str, limit: usize) -> String {
    cut_run(old, new, Some(limit), |_| None)
}

/// The part of the text `new`, entered over `old`, that a field of these widgets has room for: the
/// room §12.7.5.3's Table 231 bit 24 leaves in each widget, and `limit` characters.
///
/// `new` differs from `old` by one run, and the run is what is cut, from its end. The shortest any
/// widget accepts, and the whole where none constrains it —
/// `crate::appearance::accepted_run` answers `None` for a widget the flag does not bind.
pub(super) fn accepted(
    document: &Document,
    widgets: &[ObjectId],
    (old, new): (&str, &str),
    limit: Option<usize>,
) -> String {
    cut_run(old, new, limit, |run| {
        let rooms = widgets.iter().filter_map(|widget| {
            let object = document.value_of(*widget);
            crate::appearance::accepted_run(document, object.as_dict()?, new, run.clone())
        });
        rooms.min()
    })
}

/// `new` with the run by which it differs from `old` ended where both `limit` characters and
/// `room`, asked with that run's bytes, leave room for it.
fn cut_run(
    old: &str,
    new: &str,
    limit: Option<usize>,
    room: impl FnOnce(std::ops::Range<usize>) -> Option<usize>,
) -> String {
    let std::ops::Range { start, end } = scripts::edit_between(old, new).entered;
    // not a repair: the run is a range of `new` itself, so there is always a text there.
    let inserted = new.get(start..end).unwrap_or_default();
    let cut = limit.map_or(end, |limit| {
        let over = new.chars().count().saturating_sub(limit);
        let kept = inserted.chars().count().saturating_sub(over);
        let kept: usize = inserted.chars().take(kept).map(char::len_utf8).sum();
        start.saturating_add(kept)
    });
    let cut = room(start..end).map_or(cut, |room| cut.min(room));
    // not a repair: a cut of the user's own text at a limit; text within the limit stays whole,
    //   not a value the file states.
    let mut taken = new.get(..cut).unwrap_or(new).to_owned();
    taken.push_str(new.get(end..).unwrap_or_default());
    taken
}

/// Whether one field is §12.7.5.3's file-select control — Table 231 bit 21, inherited.
///
/// The flag belongs to the *field* and §12.7.4.2 makes a field a name, so any of its widgets
/// answers for all of them: `/Ff` is inheritable, which is why this walks `/Parent` the way
/// `is_read_only` does. A name the document has no field for is not one.
///
/// Public because [`ViewState::choose_file`] takes nothing for a field without the flag, and a
/// caller owes a person a sentence rather than a silent nothing (trap 5) — `viewer_core` asks
/// this before it logs the edit.
#[must_use]
pub fn is_file_select(document: &Document, name: impl FieldAddress) -> bool {
    let table = widgets_by_field_name(document);
    let Some(widget) = table
        .widgets_of(&name.addressed())
        .and_then(|widgets| widgets.first())
    else {
        return false;
    };
    document.value_of(*widget).as_dict().is_some_and(|dict| {
        Inherited::of(document, dict)
            .integer(document, "Ff")
            .is_some_and(|flags| flags & crate::appearance::FLAG_FILE_SELECT != 0)
    })
}

/// Whether a widget belongs to one of §12.7.5.2's two toggling buttons: Table 226's `/FT` `/Btn`,
/// inherited, without Table 229 bit 17's `Pushbutton`, which "holds no value".
pub(super) fn toggles(document: &Document, widget: &Dictionary) -> bool {
    let inherited = Inherited::of(document, widget);
    let kind = inherited
        .name(document, "FT")
        .map(|name| name.as_bytes() == b"Btn");
    // Table 226: `/Ff` is "Default value: 0"; one of another type is read as that default and
    // logged (`FIELD_ENTRY_UNUSABLE`).
    let flags = inherited.integer(document, "Ff").unwrap_or_else(|| {
        if !inherited.get(document, "Ff").is_null() {
            crate::form::field_entry_unusable(document);
        }
        0
    });
    kind == Some(true) && flags & (1 << 16) == 0
}

/// A toggling button's value as §12.7.5.2.3's name: the state name the edit carries as text.
pub(super) fn state_name(value: &Object) -> Object {
    match value {
        Object::String(bytes) => Object::Name(Name::new(
            pdf_syntax::text_string::text_string(bytes).as_bytes(),
        )),
        other => other.clone(),
    }
}

/// How many characters the text field of `widget` holds at most: `live`, where the document's own
/// script set a `charLimit` on it, or Table 232's `/MaxLen`. `None` where neither is stated, and for
/// a field that is no text field.
fn char_limit(document: &Document, widget: ObjectId, live: Option<u32>) -> Option<usize> {
    let object = document.value_of(widget);
    let inherited = Inherited::of(document, object.as_dict()?);
    let is_text = inherited
        .name(document, "FT")
        .is_some_and(|kind| kind.as_bytes() == b"Tx");
    if !is_text {
        return None;
    }
    // not a repair: a script's `charLimit` is a `u32`, and `usize` holds it.
    let live = live.and_then(|limit| usize::try_from(limit).ok());
    live.or_else(|| {
        // A negative `/MaxLen` is no length: read as absent, logged as
        // `FIELD_ENTRY_UNUSABLE`.
        let stated = inherited.integer(document, "MaxLen")?;
        let limit = usize::try_from(stated).ok();
        if limit.is_none() {
            crate::form::field_entry_unusable(document);
        }
        limit
    })
}

/// A text field's value held to Table 232's `/MaxLen`, whoever states it (`doc/questions/A834`).
///
/// ISO 32000-2 §12.7.5.3, Table 232:
///
/// > The maximum length of the field's text, in characters.
///
/// The entry states the *field's* text, not what a keyboard may add to it, so a value set through
/// the model — a script's assignment, an FDF or XFDF import, a template page's fields — is cut to
/// its first `/MaxLen` characters before any widget takes it (ADR 2816 section 1, ADR 2840). What a
/// person enters among text already there is cut by [`accepted`] instead (ADR 10052). `/MaxLen` is
/// inheritable (Table 226's "Additional entries common to all fields" are read up `/Parent`), and
/// it binds only Table 226's `/FT /Tx`: a choice field's `/V` names an option, which a cut would
/// turn into a value no option states. A value that is no text string — a rich-text stream, a
/// name — is left whole, since only a text string is counted in characters.
///
/// `live` is a `charLimit` the document's own script set on the widget, which is what the entry
/// says now: a later value is held to it rather than to the file's `/MaxLen` (ADR 2980).
pub(super) fn held_to_max_len(
    document: &Document,
    widget: ObjectId,
    live: Option<u32>,
    value: Option<Object>,
) -> Option<Object> {
    let Some(Object::String(bytes)) = &value else {
        return value;
    };
    let Some(limit) = char_limit(document, widget, live) else {
        return value;
    };
    let text = pdf_syntax::text_string::text_string(bytes);
    if text.chars().count() <= limit {
        return value;
    }
    let cut: String = text.chars().take(limit).collect();
    Some(Object::String(
        pdf_syntax::text_string::encode_text_string(&cut).into(),
    ))
}

/// Whether Table 227's `ReadOnly` reaches this widget: the file's `/Ff` up the `/Parent` chain,
/// under `imported`, the change Table 249's entries of an import made to it, which stands over the
/// file's flags here as it does for the drawing (ADR 3965). ISO 32000-2 §12.7.4.1, Table 227:
///
/// > If set, an interactive PDF processor shall not allow a user to change the value of the
/// > field.
///
/// The bound on the walk is this module's own: a `/Parent` chain in a hostile file can be a
/// cycle, and a field nobody can reach the root of is refused rather than followed for ever.
fn is_read_only(
    document: &Document,
    widget: ObjectId,
    imported: crate::forms_data::FlagChange,
) -> bool {
    document.value_of(widget).as_dict().is_some_and(|dict| {
        // not a repair: absent is Table 226's default of 0, which the form's own reading logs
        // where it is of another type.
        let stated = Inherited::of(document, dict)
            .integer(document, "Ff")
            .unwrap_or_default();
        imported.applied_to(stated) & 1 != 0
    })
}

/// The name a note to a person calls the field a widget belongs to: [`FieldName::shown`]'s —
/// Table 226's `/TU`, else §12.7.4.2's qualified name — or the widget's own object.
///
/// ISO 32000-2 §14.9.3:
///
/// > An alternative name may be specified for an interactive form field (see 12.7, "Forms")
/// > which, if present, shall be used in place of the actual field name when an interactive PDF
/// > processor identifies the field in a user-interface.
///
/// Every caller writes a sentence for the person saving or typing, so the alternative name is
/// the one this answers.
///
/// A save is not a hot path and this walks the field tree to invert it, which is the honest way
/// to answer a question the edit log does not hold: the log is keyed by *widget*, because
/// §12.7.4.1 shares one value among a field's widgets and a replay has to reach each of them.
/// The fallback names the object rather than saying nothing, because a note a person cannot act
/// on is worse than a number they can look up.
pub(super) fn field_name_of(document: &Document, widget: ObjectId) -> String {
    super::field_of_widget(document, widget).map_or_else(
        || format!("the field of object {}", widget.number),
        |(qualified, _)| {
            FieldName {
                qualified,
                alternative: alternative_name(document, widget),
            }
            .shown()
            .into_owned()
        },
    )
}

/// The field §12.7.4.2's fully qualified name `qualified` names, with Table 226's `/TU`: what
/// [`FieldName::shown`] answers for a sentence to a person that a program composed with the
/// qualified name. `alternative` is `None` where no field of the document has that name.
///
/// Walks the field tree, so it is for a question put once — a script question, a report — and
/// not for a loop over fields.
#[must_use]
pub fn field_name(document: &Document, qualified: &str) -> FieldName {
    let table = widgets_by_field_name(document);
    let Some((name, widgets)) = table.get_key_value(qualified) else {
        return FieldName {
            qualified: QualifiedName::parse(qualified),
            alternative: None,
        };
    };
    FieldName {
        qualified: name.clone(),
        alternative: widgets
            .first()
            .and_then(|widget| alternative_name(document, *widget)),
    }
}

impl FieldName {
    /// The name §14.9.3 says a user interface shall show, which is `/TU` where there is one.
    ///
    /// Borrowed where it is `/TU`; the qualified name's text is made for the call where it is not.
    #[must_use]
    pub fn shown(&self) -> std::borrow::Cow<'_, str> {
        // not a repair: ISO 32000-2 §14.9.3, as the doc comment says: the name shown is /TU where
        //   there is one, else the field's own name.
        self.alternative.as_deref().map_or_else(
            || std::borrow::Cow::Owned(self.qualified.to_string()),
            std::borrow::Cow::Borrowed,
        )
    }

    /// [`Self::shown`] in at most `bytes` bytes, made without writing out more of the name than
    /// is kept: what a host hands an assistive technology for every control it places (ADR 4926).
    ///
    /// A name that fits is the whole name. A longer qualified name keeps the partial names nearest
    /// the field — its own and as many of its ancestors' as fit, read upwards from the field's own
    /// link — after an ellipsis standing for the levels above them: `….total` for `a.b.total`
    /// where only `total` fits. A longer `/TU`, or an own partial name longer than the bound, keeps
    /// its beginning and ends in an ellipsis. §14.9.3 asks that the name identify the field "in a
    /// user-interface" and states no length; the bound is this program's choice, because a
    /// field's qualified name joins every ancestor's partial name, and on review 2496's B01 chain
    /// one name per control written whole was about 512 GiB.
    ///
    /// A `bytes` too small to hold the ellipsis (three bytes) answers the empty string.
    #[must_use]
    pub fn shown_within(&self, bytes: usize) -> std::borrow::Cow<'_, str> {
        /// U+2026 HORIZONTAL ELLIPSIS, standing for what was left out.
        const ELLIPSIS: &str = "\u{2026}";
        // The longest beginning of `text` that leaves room for the ellipsis after it.
        let beginning = |text: &str| -> String {
            let mut end = bytes.saturating_sub(ELLIPSIS.len()).min(text.len());
            while !text.is_char_boundary(end) {
                end = end.saturating_sub(1);
            }
            if bytes < ELLIPSIS.len() {
                return String::new();
            }
            // not a repair: `end` is a character boundary inside `text`, found above, so the
            //   default is never taken.
            format!("{}{ELLIPSIS}", text.get(..end).unwrap_or_default())
        };
        if let Some(alternative) = self.alternative.as_deref() {
            if alternative.len() <= bytes {
                return std::borrow::Cow::Borrowed(alternative);
            }
            return std::borrow::Cow::Owned(beginning(alternative));
        }
        if self.qualified.len() <= bytes {
            return std::borrow::Cow::Owned(self.qualified.to_string());
        }
        let own = self.qualified.partial();
        // The ellipsis, a PERIOD, and the field's own partial name.
        let mut used = ELLIPSIS.len().saturating_add(1).saturating_add(own.len());
        if used > bytes {
            return std::borrow::Cow::Owned(beginning(own));
        }
        // The partial names kept, nearest the field first, and the bytes `….` and they take.
        let mut kept = vec![own];
        let mut link = self.qualified.parent();
        while let Some(name) = link {
            let partial = name.partial();
            let more = partial.len().saturating_add(1);
            if used.saturating_add(more) > bytes {
                break;
            }
            used = used.saturating_add(more);
            kept.push(partial);
            link = name.parent();
        }
        let mut text = String::with_capacity(used);
        text.push_str(ELLIPSIS);
        for partial in kept.iter().rev() {
            text.push('.');
            text.push_str(partial);
        }
        std::borrow::Cow::Owned(text)
    }
}

/// Table 226's `/TU` for the field a widget annotation belongs to.
///
/// **Not inheritable**, which decides where to look: Table 226 marks `/FT`, `/Ff`, `/V` and
/// `/DV` inheritable and does not mark this one, so it belongs to the *terminal field* and to no
/// ancestor of it. That field is the widget's own dictionary where §12.5.6.19's merge applies,
/// and its `/Parent` where the widget is a kid with no `/T` — which is the same distinction
/// `walk` makes one level up, from the other end.
pub(crate) fn alternative_name(document: &Document, widget: ObjectId) -> Option<String> {
    for (id, dict) in crate::inheritance::ancestors_of(document, widget) {
        // A parent written inside its child is no field §12.7.4.1 would have, which is indirect.
        id?;
        if matches!(document.get_key(&dict, "T"), Object::String(_)) {
            let Object::String(bytes) = document.get_key(&dict, "TU") else {
                return None;
            };
            return Some(pdf_syntax::text_string(&bytes));
        }
    }
    None
}

/// The name of the form field at a point in default user space, where there is one, as the file
/// alone states it.
///
/// A widget Table 167 withdraws — `Hidden`, `NoView` — is no field under the pointer, and a
/// `NoRotate` widget is found where §12.5.3 turns it. A widget of a read-only field *is* named:
/// Table 227 withholds a response to the click, and a host names the field in refusing it rather
/// than dropping the click (trap 5). The file alone is the state a document opens in,
/// [`ViewState::of`]: §8.11.4.3's default configuration, under which a widget on a layer that is
/// off is no field under the pointer, as it is to [`field_at_in_view`] (ADR 9321); and no
/// magnification, so `NoZoom` moves nothing. [`field_at_in_view`] is the same test under a
/// state a session has changed (ADRs 3413, 3414).
#[must_use]
pub fn field_at(document: &Document, page: &crate::Page, x: f32, y: f32) -> Option<FieldName> {
    field_at_in_view(document, page, &ViewState::of(document), x, y)
}

/// [`field_at`] under what a view state says: a hide action, an import's flags, and the
/// magnification §12.5.3's `NoZoom` is held against — the test a host's click
/// on a field takes, so that the field it names is the one drawn under the pointer.
#[must_use]
pub fn field_at_in_view(
    document: &Document,
    page: &crate::Page,
    view: &ViewState,
    x: f32,
    y: f32,
) -> Option<FieldName> {
    named(document, page, &widgets_at(document, page, view, x, y))
}

/// The field the last of `widgets` belongs to that §12.7.4.2's tree names.
fn named(document: &Document, page: &crate::Page, widgets: &[ObjectId]) -> Option<FieldName> {
    let mut names: BTreeMap<ObjectId, QualifiedName> = BTreeMap::new();
    // The pointer is over this page, so this page's omitted roots are the ones it can reach.
    for (name, widgets) in field_table(document, Omitted::OnPage(&page.dict)) {
        for widget in widgets {
            names.insert(widget, name.clone());
        }
    }
    let mut found = None;
    for id in widgets {
        found = names.get(id).map(|qualified| (qualified, *id)).or(found);
    }
    found.map(|(qualified, id)| FieldName {
        qualified: qualified.clone(),
        alternative: alternative_name(document, id),
    })
}

/// Every widget annotation on the page a point in default user space reaches.
///
/// In `/Annots` order, which is the order §12.5.2 has them drawn in — so the last one is the one
/// on top where two overlap, and a caller wanting one takes the last. Split out of [`field_at`]
/// because a caret needs the widget itself rather than the name of the field behind it, and two
/// walks would be two hit tests that could disagree. The test is `super::annotations::reaches`,
/// at [`super::annotations::Gate::Present`], and the active area every hit test shares; a caller
/// that acts on the widget asks [`super::annotations::Gate::Responds`] of the one on top
/// (ADRs 3413, 3414).
pub(super) fn widgets_at(
    document: &Document,
    page: &crate::Page,
    view: &ViewState,
    x: f32,
    y: f32,
) -> Vec<ObjectId> {
    let annotations = crate::annotation::page_annots(document, &page.dict);
    let Some(annotations) = annotations.as_array() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for annotation in annotations {
        let Some(id) = annotation.as_reference() else {
            continue;
        };
        let resolved = document.resolve(annotation);
        let Some(dict) = resolved.as_dict() else {
            continue;
        };
        if document
            .get_key(dict, "Subtype")
            .as_name()
            .is_none_or(|subtype| subtype.as_bytes() != b"Widget")
        {
            continue;
        }
        if super::annotations::reaches(
            super::annotations::Gate::Present,
            document,
            page,
            view,
            (Some(id), dict),
            (x, y),
        ) {
            found.push(id);
        }
    }
    found
}
