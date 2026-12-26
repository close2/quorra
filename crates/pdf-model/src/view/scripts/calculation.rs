//! Calculation-order walks and the values and formatting they update.

use super::{
    CalculationOrder, Displayed, Document, Entry, Instant, Object, ObjectId, ScriptEvent,
    ScriptSite, Site, Trigger, ViewState, calculation_order, site, supplied_script,
};

impl ViewState {
    /// Walks Table 224's `/CO` whole, every script's `/C` through the runner, then every format the
    /// runner runs: what a host calls when a runner arrives for a document whose values were set
    /// without one, so that a calculated field shows what its script computes from the values
    /// already there (ADR 1616).
    pub fn recalculate_with_runner(&mut self, document: &Document) {
        if self.runner.0.is_none() {
            return;
        }
        // A runner arrives as the document opens, so the walk asks the calculation order's own
        // entries for the roots `/Fields` omits rather than every page (ADR 1653 section 4).
        let table = crate::view::field_table(document, crate::view::Omitted::Calculation);
        self.recalculate_scripts(document, &table, "");
        self.refresh_formatted(document, &table);
    }

    /// Walks Table 224's `/CO` once a field's value has changed — at a commit, at a whole entry a
    /// person makes with no commit to follow, at a reset, an import, or a script that asked: each
    /// entry's one-call `/C` and each script's `/C` through the runner, at the same point, with
    /// `event.source` the field that changed (ADRs 1603, 7654).
    ///
    /// Table 199 performs `/C` "when that of another field changes" and `/V` "when the field's
    /// value is changed": one phrase, and the change it names is the commit, where `/V` runs. A
    /// character typed is `/K`'s moment and changes no value yet, so typing calculates nothing, of
    /// either kind (ADR 7654).
    ///
    /// In the array's order and once — "the calculation order in which their values will be
    /// recalculated" — so a calculation that changes a field earlier in the array does not restart
    /// the walk; Adobe's reference is silent on that re-entrancy and running the order once is what
    /// the array states (ADR 1579). A calculated value is the document changing its own value,
    /// like §12.7.6.3's reset, so Table 227's `ReadOnly` — a bar on the *user* — does not stop it.
    /// A field being typed into is left alone: what a person is typing is not overwritten under
    /// them.
    ///
    /// The script's `event.value` is the value the field takes and `event.rc` set false leaves the
    /// field's value as it was. Every sentence a script's run owes is reported with the entry's
    /// position in the order, so a calculation stopped by its budget names where in the chain it
    /// was; the walk as a whole is held to [`Self::sequence_budget`]. An order cut at
    /// [`super::MAX_CALCULATIONS`] says so, and so does a form whose fields calculate with no `/CO`
    /// to order them (ADR 7655).
    pub(in crate::view) fn recalculate_scripts(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        source: impl crate::view::FieldAddress,
    ) {
        // Adobe's "Doc properties" page: while `calculate` is false, no calculation is performed
        // for the document — `calculateNow` among them (ADR 1724).
        if self.scripting.calculations_off {
            return;
        }
        let source = source.addressed();
        let Some(order) = self.order_to_walk(document, table) else {
            return;
        };
        let count = order.len();
        let started = Instant::now();
        for (index, field) in order.into_iter().enumerate() {
            let position = index.saturating_add(1);
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "the calculation order was stopped at entry {position} of {count}: the walk \
                     ran longer than its budget of {} ms, and the entries from there on were not \
                     recalculated (ADR 1603)",
                    self.sequence_budget.as_millis()
                ));
                return;
            }
            let Some(dictionary) = document.value_of(field).as_dict().cloned() else {
                continue;
            };
            let widgets = crate::view::widgets_under(document, [field]);
            let name = table
                .iter()
                .find(|(_, held)| widgets.iter().any(|widget| held.contains(widget)))
                .map_or_else(
                    || format!("the field of object {}", field.number),
                    |(name, _)| name.to_string(),
                );
            match site::of_field(document, &dictionary, Trigger::Calculate) {
                Site::Absent => {}
                Site::NotRun(sentence) => {
                    if widgets.iter().any(|widget| self.is_editing(*widget)) {
                        continue;
                    }
                    // `event.source` is the changed field's name as text, made for a field
                    // whose calculation runs (ADR 4933).
                    let source = source.to_string();
                    // not a repair: a field stating no value reads to a script as the empty
                    //   text, the value it holds before anything is entered (Table 226's
                    //   `/V` is optional).
                    let value = widgets
                        .first()
                        .and_then(|widget| self.text_of(document, *widget))
                        .unwrap_or_default();
                    let script = supplied_script(document, &dictionary, Trigger::Calculate);
                    let ran = script.as_deref().and_then(|script| {
                        self.run_event(
                            document,
                            table,
                            ScriptEvent {
                                script,
                                value: &value,
                                source: &source,
                                ..ScriptEvent::at(ScriptSite::Field(Trigger::Calculate), &name)
                            },
                        )
                    });
                    match ran {
                        None => self.report(format!("{name}: {sentence}")),
                        Some((result, _)) => {
                            self.report_each(
                                &format!(
                                    "{name} (entry {position} of {count} in the calculation \
                                         order)"
                                ),
                                result.report,
                            );
                            if result.rc
                                && let Some(calculated) = result.value
                            {
                                self.set_calculated(document, table, &name, &widgets, &calculated);
                            }
                        }
                    }
                }
                Site::Library(call) => {
                    let result = {
                        let mut values =
                            |listed: &str| self.terminal_values(document, table, listed);
                        call.calculate(&mut values)
                    };
                    match result {
                        Ok(text) => self.set_calculated(document, table, &name, &widgets, &text),
                        Err(refusal) => self.report(format!(
                            "{name}: the field's calculate script {} did not run: {refusal}",
                            call.function.name()
                        )),
                    }
                }
            }
        }
    }

    /// The entries of Table 224's `/CO` a walk takes, each sentence the order owes said first: the
    /// cut at [`super::MAX_CALCULATIONS`], or the missing array (ADR 7655). `None` where no field
    /// is to be recalculated.
    fn order_to_walk(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
    ) -> Option<Vec<ObjectId>> {
        let (entries, stated) = match calculation_order(document) {
            CalculationOrder::NoForm => return None,
            CalculationOrder::Missing(how) => {
                self.report_unordered(document, table, how);
                return None;
            }
            CalculationOrder::Listed { entries, stated } => (entries, stated),
        };
        let walked = entries.len();
        if stated > walked {
            self.report_stop(format!(
                "the calculation order lists {stated} fields, and a walk takes its first \
                 {walked}: the fields from entry {} on were not recalculated (ADR 7655)",
                walked.saturating_add(1)
            ));
        }
        Some(entries)
    }

    /// Says that the fields stating Table 199's `/C` were not recalculated because the form
    /// dictionary orders none of them (ADR 7655); a form none of whose fields calculates owes no
    /// sentence.
    ///
    /// Table 224 makes `/CO` "(Required if any fields in the document have additional- actions
    /// dictionaries containing a C entry …)", and Table 199's `/C` hands the order to it: "The
    /// order in which the document's fields are recalculated shall be defined by the CO entry".
    /// With no array there is no order and no list of the fields that calculate, so none does, as
    /// a field a present `/CO` omits does not; choosing an order the producer did not write would
    /// compute a chain's values in an order of this program's. The sentence names the first few
    /// fields, so a reader whose totals do not move is told why.
    fn report_unordered(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        how: &str,
    ) {
        /// Most fields the sentence names; the rest are counted.
        const NAMED: usize = 4;
        let calculating: Vec<String> = table
            .iter()
            .filter(|(_, widgets)| {
                widgets.first().is_some_and(|widget| {
                    document
                        .value_of(*widget)
                        .as_dict()
                        .is_some_and(|dictionary| {
                            site::terminal_action(document, dictionary, "C").is_some()
                        })
                })
            })
            .map(|(name, _)| name.to_string())
            .collect();
        if calculating.is_empty() {
            return;
        }
        let mut named = calculating
            .iter()
            .take(NAMED)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let more = calculating.len().saturating_sub(NAMED);
        if more > 0 {
            named = format!("{named} and {more} more");
        }
        self.report(format!(
            "{named}: the field states a calculate action, and the interactive form dictionary \
             {how}, which Table 224 requires of such a form to order the calculations; with no \
             order stated, no field was recalculated (ADR 7655)"
        ));
    }

    /// Runs every format script the runner runs whose field's value has changed since it last ran,
    /// and keeps what each displayed.
    ///
    /// Adobe's "Form event processing" formats after the calculations, and RFC 0008 section 6.5
    /// formats every field whose value changed: a field is re-formatted where its value differs
    /// from the one its kept display was made from. A field being typed into is left as typed.
    /// What a format's own edits change is applied after it, and the walk does not restart for
    /// them (RFC 0008 section 6.5's re-entrancy rule).
    ///
    /// The walk is a sequence of scripts, so it is held to [`Self::sequence_budget`] as every
    /// other sequence is (ADR 3469): once the budget is spent it stops before the next script and
    /// says so, and a field it did not reach keeps no display, so the next walk — at the next
    /// commit, timer or action that changes a value — formats it (review 2483's J02, ADR 4390).
    pub(in crate::view) fn refresh_formatted(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
    ) {
        if self.runner.0.is_none() {
            return;
        }
        let started = Instant::now();
        for (name, widgets) in table {
            let Some(first) = widgets.first().copied() else {
                continue;
            };
            if self.is_editing(first) {
                continue;
            }
            let Some(widget) = document.value_of(first).as_dict().cloned() else {
                continue;
            };
            if !matches!(
                site::of_widget(document, &widget, Trigger::Format),
                Site::NotRun(_)
            ) {
                continue;
            }
            // A field with a format script to run is named as text, for the script and its report.
            let name = name.to_string();
            let name = name.as_str();
            let Some(shown) = self.field_value(document, name) else {
                continue;
            };
            if shown.obscured
                || self
                    .scripting
                    .formatted
                    .get(&first)
                    .is_some_and(|displayed| displayed.value == shown.text)
            {
                continue;
            }
            if started.elapsed() > self.sequence_budget {
                self.report_stop(format!(
                    "the format walk was stopped at the field {name}: it ran longer than its \
                     budget of {} ms, and the fields from there on keep their values unformatted \
                     until the next walk (ADR 4390)",
                    self.sequence_budget.as_millis()
                ));
                return;
            }
            let at = shown.text.len();
            let commit_key = self
                .scripting
                .committing
                .as_ref()
                .filter(|(field, _)| field == name)
                .map(|(_, key)| *key);
            let event = ScriptEvent {
                value: &shown.text,
                selection: (at, at),
                commit_key,
                ..ScriptEvent::at(ScriptSite::Field(Trigger::Format), name)
            };
            let Some(result) = self.run_field_script(document, table, &widget, event) else {
                continue;
            };
            self.report_each(name, result.report);
            let displayed = Displayed {
                // not a repair: a script that sets no value leaves the shown text as it was,
                //   nothing is replaced.
                shown: result.value.unwrap_or_else(|| shown.text.clone()),
                value: shown.text,
            };
            for widget in widgets {
                self.scripting.formatted.insert(*widget, displayed.clone());
            }
        }
    }

    /// The values of every terminal field a name in `AFSimple_Calculate`'s list names.
    ///
    /// The field itself where it is terminal, and every field below it where it is not — a name
    /// followed by `.` in §12.7.4.2's qualified names — one value per field, read from its first
    /// widget, since §12.7.4.1 makes a field's value shared by all of them.
    fn terminal_values(
        &self,
        document: &Document,
        table: &crate::view::FieldTable,
        listed: &str,
    ) -> Vec<String> {
        // The table is ordered by name, so the field itself is one lookup and its descendants one
        // contiguous run — a calculation is walked at every value change, and a scan of the whole
        // table per listed name is quadratic in the form's size.
        table
            .get(listed)
            .into_iter()
            .chain(table.below(listed).map(|(_, widgets)| widgets))
            .filter_map(|widgets| widgets.first())
            // not a repair: a field stating no value reads to a script as the empty
            //   text, the value it holds before anything is entered (Table 226's
            //   `/V` is optional).
            .map(|widget| self.text_of(document, *widget).unwrap_or_default())
            .collect()
    }

    /// Puts a calculated value into a field's widgets, where it differs from what they show and
    /// the field's own validation takes it.
    ///
    /// ISO 32000-2 §12.6.3's Table 199 performs `/V` "when the field's value is changed", and a
    /// calculation changes it; Adobe's "Event type/name combinations" page says of
    /// Field/Calculate that the recalculated fields "may in turn generate additional
    /// Field/Validate" events. So the value is validated before it stands — a one-call `/V` as
    /// Tier 0 runs it, any other script through the runner — and a value the validation refuses
    /// leaves the field as it was, as a refused commit does, with a sentence naming the refusal
    /// (ADR 7590). A validation that waits on a person's answer keeps what the field showed, so a
    /// late refusal puts it back.
    pub(in crate::view::scripts) fn set_calculated(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        name: &str,
        widgets: &[ObjectId],
        text: &str,
    ) {
        if widgets.iter().any(|widget| self.is_editing(*widget)) {
            return;
        }
        let differs = widgets
            .iter()
            .any(|widget| self.text_of(document, *widget).as_deref() != Some(text));
        if !differs {
            return;
        }
        let before = self.shown_before(document, widgets);
        if let Some(refusal) = self.calculated_refusal(document, table, name, widgets, text) {
            self.report(format!(
                "{name}: {refusal}, so the calculated value \"{text}\" was not taken and the field \
                 keeps what it showed"
            ));
            return;
        }
        self.write_text(document, widgets, text);
        self.hold_before(name, &before);
    }

    /// What the field's own `/V` says of a calculated value: `None` where it takes it, or where
    /// nothing validates it, and the refusal's words where it refuses (ADR 7590).
    fn calculated_refusal(
        &mut self,
        document: &Document,
        table: &crate::view::FieldTable,
        name: &str,
        widgets: &[ObjectId],
        text: &str,
    ) -> Option<String> {
        let first = widgets.first().copied()?;
        let widget = document.value_of(first).as_dict().cloned()?;
        match site::of_widget(document, &widget, Trigger::Validate) {
            Site::Absent => None,
            Site::Library(call) => match call.validate(text) {
                Ok(message) => message,
                Err(refusal) => {
                    self.report(format!(
                        "{name}: the field's validate script {} did not run: {refusal}",
                        call.function.name()
                    ));
                    None
                }
            },
            Site::NotRun(sentence) => {
                // As at a commit, a value the script writes into `event.value` is not taken: the
                // event validates a value, it does not produce one (ADR 1603).
                let event = ScriptEvent {
                    value: text,
                    selection: (text.len(), text.len()),
                    will_commit: true,
                    ..ScriptEvent::at(ScriptSite::Field(Trigger::Validate), name)
                };
                match self.run_field_script(document, table, &widget, event) {
                    None => {
                        self.report(format!("{name}: {sentence}"));
                        None
                    }
                    Some(result) => {
                        self.report_each(name, result.report);
                        (!result.rc)
                            .then(|| "the field's validate script refused the value".to_owned())
                    }
                }
            }
        }
    }

    /// Writes a text value into widgets as an edit, the latest of the four statements about it.
    ///
    /// A script's value is held to Table 232's `/MaxLen` like any other (A834, ADR 2840).
    pub(in crate::view::scripts) fn write_text(
        &mut self,
        document: &Document,
        widgets: &[ObjectId],
        text: &str,
    ) {
        let refusing = widgets.iter().find_map(|widget| {
            Some((
                *widget,
                crate::view::fields::has_no_value(document, *widget)?,
            ))
        });
        if let Some((widget, why)) = refusing {
            let name = crate::view::fields::field_name_of(document, widget);
            self.report(format!(
                "{name}: a script set the value of a field that takes no text, so it keeps what it \
                 holds: {why}"
            ));
            return;
        }
        let written = Some(Object::String(
            pdf_syntax::text_string::encode_text_string(text).into(),
        ));
        let entry = Entry {
            value: match widgets.first() {
                Some(widget) => crate::view::fields::held_to_max_len(
                    document,
                    *widget,
                    self.script_char_limit(*widget),
                    written,
                ),
                None => written,
            },
            indices: None,
            on: None,
        };
        if widgets
            .iter()
            .any(|widget| self.text_of(document, *widget).as_deref() != Some(text))
        {
            self.forget_chosen_file(document, widgets);
        }
        for widget in widgets {
            self.reset.remove(widget);
            self.imported.remove(widget);
            self.edited.insert(*widget, entry.clone());
        }
    }

    /// Forgets the file a person chose for the field of these widgets, whose value is about to be
    /// another: §12.7.5.3's file goes with the pathname that names it, or the page would show one
    /// name and the submission carry another file.
    pub(in crate::view::scripts) fn forget_chosen_file(
        &mut self,
        document: &Document,
        widgets: &[ObjectId],
    ) {
        if self.chosen.is_empty() {
            return;
        }
        let table = crate::view::widgets_by_field_name(document);
        self.chosen.retain(|name, _| {
            !table
                .widgets_of(name)
                .is_some_and(|held| held.iter().any(|widget| widgets.contains(widget)))
        });
    }
}
