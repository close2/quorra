//! Script-event dispatch, runner replies and resumed events.
//!
//! The events are ISO 32000-2 §12.6.3's trigger events and the scripts §12.6.4.17's ECMAScript
//! actions; what a script may reach is RFC 0008's and the reader's level, never this module's.

use super::{
    Act, Applied, Arc, BTreeSet, Dictionary, Displayed, Document, DocumentState, FieldState, Late,
    MAX_PENDING, Pending, Resumed, Runner, ScriptEvent, ScriptResult, ScriptRunner, ScriptSite,
    Told, Trigger, ViewState, changed_keys, spells_words, supplied_script,
};

impl ViewState {
    /// Hands every script Tier 0 does not run to `runner`, or, with `None`, to nothing — RFC 0008
    /// section 6.3's level `off`, which is where every view state starts.
    ///
    /// The one place a host's level for scripts reaches this crate (ADR 1591): what the runner may
    /// reach, and whether it asks first, is the host's and the runner's, never decided here. A new
    /// runner holds a new realm, so the next event tells it of every field again (ADR 1602).
    pub fn run_scripts_with(&mut self, runner: Option<Arc<dyn ScriptRunner>>) {
        self.runner = Runner(runner);
        self.scripting.told = None;
        self.scripting.formatted.clear();
        // The runs the last runner held end with it: kept, one would be taken for the next run of
        // its field, whose answer would then go under the wrong act.
        self.scripting.pending.clear();
    }

    /// Hands a field event to the runner with the field's own script for its trigger, where there
    /// is a runner and the trigger's action is one ECMAScript action whose text can be read: the
    /// trigger is a key of ISO 32000-2 §12.6.3's Table 199, and the action §12.6.4.17's, whose
    /// Table 221 `/JS` is "\[a] text string or text stream containing the ECMAScript script to be
    /// executed".
    pub(in crate::view::scripts) fn run_field_script(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        widget: &Dictionary,
        event: ScriptEvent<'_>,
    ) -> Option<ScriptResult> {
        let ScriptSite::Field(trigger) = event.site else {
            return None;
        };
        self.runner.0.as_ref()?;
        let script = supplied_script(document, widget, trigger)?;
        self.run_event(
            document,
            table,
            ScriptEvent {
                script: &script,
                ..event
            },
        )
        .map(|(result, _)| result)
    }

    /// Hands one event to the runner, telling it of every field whose state changed since it last
    /// heard, and applies the edits its result carries.
    ///
    /// `None` where no runner is supplied. The result's `value`, `change` and `rc` are the
    /// caller's to read, because what they mean is the site's.
    pub(in crate::view) fn run_event(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        event: ScriptEvent<'_>,
    ) -> Option<(ScriptResult, Applied)> {
        let runner = self.runner.0.clone()?;
        if self.pages_moved_since_told() {
            // Another document to the realm: its pages, its fields and their names are told anew.
            self.scripting.told = None;
            self.scripting.fields_moved = true;
            if self.scripting.words.is_some() {
                self.read_words(document);
            }
        }
        if self.scripting.words.is_none() && spells_words(event.script) {
            self.read_words(document);
        }
        self.read_outline_for(
            document,
            event.script,
            matches!(event.site, ScriptSite::Outline { .. }),
        );
        let (fields, whole) = self.tell(document, table);
        let rich_value = match event.site {
            // The reference makes the pair a field event's, so a cursor crossing a widget reads no
            // rich text string.
            ScriptSite::Field(_) if !event.field.is_empty() => {
                table.get(event.field).and_then(|widgets| {
                    widgets
                        .first()
                        .and_then(|widget| self.rich_value_of(document, *widget))
                })
            }
            _ => None,
        };
        let page = match event.site {
            ScriptSite::Field(_) => self
                .field_page(document, table, event.field)
                // not a repair: the page of the field where this viewer knows it, else the page
                //   the event names, not a value the file states.
                .unwrap_or(event.page),
            _ => event.page,
        };
        let result = runner.run(&ScriptEvent {
            fields: &fields,
            page,
            pages: self.pages_of(document).len(),
            dirty: self.unsaved(),
            document: whole.as_ref(),
            view: self.window_view(document),
            keys: self.scripting.keys,
            // not a repair: a script's rich value where it set one, else the event's own, not a
            //   value the file states.
            rich_value: rich_value.as_deref().unwrap_or(event.rich_value),
            ..event
        });
        if runner.waiting() && self.scripting.pending.len() < MAX_PENDING {
            self.scripting.pending.push(Pending {
                site: event.site,
                field: event.field.to_owned(),
                before: None,
                act: self.scripting.act,
            });
        }
        let applied = self.apply_edits(document, table, &result.edits);
        Some((result, applied))
    }

    /// Whether the pages an import added are others than the realm was last told of.
    fn pages_moved_since_told(&self) -> bool {
        self.scripting
            .told
            .as_deref()
            .is_some_and(|told| told.pages != *self.pages)
    }

    /// Every field whose state differs from what the realm was last told, read now, and the
    /// document as a whole where it differs too; the realm counted as told of both.
    ///
    /// Where the pages an import added have moved, `table` may be one page's and says nothing of
    /// a field it lacks, so the whole form is read once: every field of it is told, and the names
    /// of all of them, by which the realm drops a field that went with its page (ADR 10229). The
    /// names are told with the document from then on, since a runner keeps the last document it
    /// was told and no other.
    fn tell(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
    ) -> (Vec<FieldState>, Option<DocumentState>) {
        let every = self
            .scripting
            .fields_moved
            .then(|| crate::view::widgets_by_field_name(document));
        let table = match (&every, &self.scripting.told) {
            (Some(every), None) => every,
            _ => table,
        };
        let annotations = self.annotation_states(document);
        let words = self.scripting.words.is_some();
        let outline = self.outline_read();
        let whole = match self.scripting.told.as_deref() {
            Some(told)
                if told.optional_content == self.optional_content
                    && told.annotations == annotations
                    && told.words == words
                    && told.outline == outline =>
            {
                None
            }
            _ => Some(DocumentState {
                annotations: annotations.clone(),
                fields: every
                    .as_ref()
                    .map(|every| every.keys().map(ToString::to_string).collect()),
                ..self.document_state(document)
            }),
        };
        let names: BTreeSet<&crate::view::QualifiedName> = match self.scripting.told.as_deref() {
            None => table.keys().collect(),
            Some(told) => {
                let mut widgets = BTreeSet::new();
                changed_keys(&self.edited, &told.edited, &mut widgets);
                changed_keys(&self.imported, &told.imported, &mut widgets);
                widgets.extend(self.reset.symmetric_difference(&told.reset).copied());
                widgets.extend(self.hidden.symmetric_difference(&told.hidden).copied());
                widgets.extend(self.shown.symmetric_difference(&told.shown).copied());
                let mut changed: BTreeSet<&crate::view::QualifiedName> = BTreeSet::new();
                let mut properties = BTreeSet::new();
                changed_keys(&self.scripting.overrides, &told.overrides, &mut properties);
                // A property is set by a name as text, so each one is looked up in the table
                // rather than every name made into text.
                changed.extend(
                    properties
                        .iter()
                        .filter_map(|property: &String| table.get_key_value(property))
                        .map(|(name, _)| name),
                );
                for (name, held) in table {
                    if held.iter().any(|w| widgets.contains(w)) || !told.names.contains(name) {
                        changed.insert(name);
                    }
                }
                changed
            }
        };
        if names.is_empty() && whole.is_none() {
            return (Vec::new(), None);
        }
        let pages = self
            .scripting
            .pages
            .get_or_insert_with(|| self.pages.after(document).indices())
            .clone();
        let mut told_names = self
            .scripting
            .told
            .as_deref()
            .map_or_default(|told| told.names.clone());
        told_names.extend(names.iter().map(|name| (*name).clone()));
        let states = names
            .into_iter()
            .filter_map(|name| {
                // The realm is told each name as text.
                self.field_state(document, &name.to_string(), table.widgets_of(name)?, &pages)
            })
            .collect();
        self.scripting.told = Some(Box::new(Told {
            edited: (*self.edited).clone(),
            imported: (*self.imported).clone(),
            reset: (*self.reset).clone(),
            hidden: self.hidden.clone(),
            shown: self.shown.clone(),
            overrides: self.scripting.overrides.clone(),
            optional_content: self.optional_content.clone(),
            annotations,
            names: told_names,
            words,
            outline,
            pages: (*self.pages).clone(),
        }));
        (states, whole)
    }

    /// Applies every run the runner held and has since finished, as the outcome of the trigger
    /// that ran it arriving late, and answers whether anything a page draws changed (ADR 1627).
    ///
    /// **What a host calls once a person has answered a script's question** — after it hands the
    /// answer to the runner — and it may call it after any command, since with nothing finished it
    /// does nothing. A run held on a person changed nothing when it was handed over, so its whole
    /// outcome is applied here, in the order the runs finished: every edit as an edit, every
    /// sentence reported. The event's own answer is applied where its trigger can still take it: a
    /// commit's keystroke or validation that refuses puts back what the field showed before the
    /// typing began, unless a person has begun typing into it again; a commit's keystroke that
    /// rewrites the value writes the rewrite; a calculation's value is set; and a format's text is
    /// what the field displays. Every other site takes its edits alone, as it would have at once.
    /// ISO 32000-2 §12.7.3's Table 224 `/CO` is walked again where a value changed.
    pub fn apply_resumed(&mut self, document: &Document) -> bool {
        let mut changed = false;
        while let Some(late) = self.apply_next_resumed(document) {
            changed |= late.changed;
        }
        changed
    }

    /// The first of [`Self::apply_resumed`]'s runs alone, with the act it was handed over in, or
    /// `None` where none has finished.
    ///
    /// The runs that finish together need not have begun together: one question waits behind
    /// another, and each run's outcome is part of the act that raised it. The scripts its outcome
    /// sets off belong to that act too.
    pub fn apply_next_resumed(&mut self, document: &Document) -> Option<Late> {
        // Asked after every command, so nothing is read until a run has finished: the table walks
        // every page, and an open must not (ADR 1653 section 4).
        let resumed = self.runner.0.as_ref()?.take_resumed()?;
        let table = crate::view::widgets_by_field_name(document);
        let pending = self
            .scripting
            .pending
            .iter()
            .position(|held| held.site == resumed.site && held.field == resumed.field)
            .map(|at| self.scripting.pending.remove(at));
        let act = pending.as_ref().map(|held| held.act);
        let now = self.scripting.act;
        // not a repair: a run past the most this keeps a record of has no act of its own left, and
        //   goes under the one being carried out.
        self.scripting.act = act.unwrap_or(now);
        let subject = if resumed.field.is_empty() {
            "a script that waited on an answer".to_owned()
        } else {
            resumed.field.clone()
        };
        self.report_each(&subject, resumed.result.report.clone());
        let applied = self.apply_edits(document, &table, &resumed.result.edits);
        let mut changed = applied.values;
        changed |= self.apply_late_event(document, &table, &resumed, pending);
        changed |= applied.calculate;
        if changed {
            self.recalculate_scripts(document, &table, "");
            self.refresh_formatted(document, &table);
        }
        self.scripting.act = now;
        Some(Late {
            act: act.map(|act| act.0),
            changed,
        })
    }

    /// Says which act of a person's or of the document's the scripts run from here on belong to,
    /// by a number the host chooses, so that a run held on a question can be told by it when it
    /// ends ([`Self::apply_next_resumed`]).
    pub const fn runs_for(&mut self, act: u64) {
        self.scripting.act = Act(act);
    }

    /// The part of a late outcome that is its event's answer: what [`Self::apply_resumed`] says
    /// each site takes. Answers whether a value or a displayed text changed.
    fn apply_late_event(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        resumed: &Resumed,
        pending: Option<Pending>,
    ) -> bool {
        let ScriptSite::Field(trigger) = resumed.site else {
            return false;
        };
        let name = resumed.field.as_str();
        let Some(widgets) = table.get(name).cloned() else {
            return false;
        };
        let typing = widgets.iter().any(|widget| self.is_editing(*widget));
        let before = pending.and_then(|pending| pending.before);
        let result = &resumed.result;
        match (trigger, before) {
            (Trigger::Keystroke | Trigger::Validate, Some(before)) if !result.rc => {
                if typing {
                    self.report(format!(
                        "{name}: its script refused the value once its question was answered, and \
                         the field is being typed into again, so what is typed stands"
                    ));
                    return false;
                }
                self.revert(document, before);
                self.report(format!(
                    "{name}: its script refused the value once its question was answered, so the \
                     field shows what it showed before"
                ));
                true
            }
            (Trigger::Keystroke, Some(_)) => match &result.value {
                Some(rewritten) if !typing => {
                    self.write_text(document, &widgets, rewritten);
                    true
                }
                _ => false,
            },
            (Trigger::Calculate, _) => match &result.value {
                Some(calculated) if result.rc => {
                    self.set_calculated(document, table, name, &widgets, calculated);
                    true
                }
                _ => false,
            },
            (Trigger::Format, _) => {
                let Some(shown) = self.field_value(document, name) else {
                    return false;
                };
                let displayed = Displayed {
                    // not a repair: a script that sets no value leaves the shown text as it was,
                    //   nothing is replaced.
                    shown: result.value.clone().unwrap_or_else(|| shown.text.clone()),
                    value: shown.text,
                };
                for widget in &widgets {
                    self.scripting.formatted.insert(*widget, displayed.clone());
                }
                true
            }
            _ => false,
        }
    }
}
