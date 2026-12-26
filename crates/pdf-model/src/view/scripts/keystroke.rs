//! Keystroke and choice-selection verdicts before a value is committed.

use super::{
    Document, Keyed, Keystroke, ObjectId, ScriptEvent, ScriptSite, Selected, Site, Trigger, Typed,
    Verdict, ViewState, site,
};

impl ViewState {
    /// What Table 199's `/K`, in its typing form, makes of the characters.
    ///
    /// The host hands a whole value, and the keystroke is the edit between the field's text and it:
    /// `event.change` the inserted run and the selection the range it replaces ([`Typed`], ADR
    /// 7591). A runner's rewritten `event.change` replaces that selection, so the value the field
    /// takes is the old text with it merged in, as `AFMergeChange` assembles it.
    pub(in crate::view) fn keystroke_verdict(
        &mut self,
        document: &Document,
        taking: &[ObjectId],
        text: &str,
    ) -> Verdict {
        let Some(first) = taking.first().copied() else {
            return Verdict::Stands;
        };
        let Some(widget) = document.value_of(first).as_dict().cloned() else {
            return Verdict::Stands;
        };
        match site::of_widget(document, &widget, Trigger::Keystroke) {
            Site::Absent => Verdict::Stands,
            Site::NotRun(sentence) => {
                let table = crate::view::widgets_by_field_name(document);
                let name = table.field_of(first).map_or_else(
                    || format!("the field of object {}", first.number),
                    |(name, _)| name.to_string(),
                );
                // not a repair: a field stating no value reads to a script as the empty
                //   text, the value it holds before anything is entered (Table 226's
                //   `/V` is optional).
                let current = self.text_of(document, first).unwrap_or_default();
                let typed = Typed::of(document, taking, &widget, &current, text);
                let event = ScriptEvent {
                    value: &current,
                    change: &typed.change,
                    change_ex: &typed.change_ex,
                    field_full: typed.full,
                    selection: typed.selection,
                    ..ScriptEvent::at(ScriptSite::Field(Trigger::Keystroke), &name)
                };
                match self.run_field_script(document, &table, &widget, event) {
                    None => {
                        self.report(format!("{name}: {sentence}"));
                        Verdict::Stands
                    }
                    Some(result) => {
                        self.report_each(&name, result.report);
                        match (result.rc, result.change) {
                            (false, _) => Verdict::Rejected,
                            (true, Some(change)) if change != typed.change => {
                                // The script was handed what the field has room for, so the
                                // rest is left out here and nowhere after (ADR 10148).
                                self.leave_out(document, first, typed.left_out);
                                Verdict::Rewritten(typed.merged(&change))
                            }
                            // A full field takes the change cropped to what fits, which is what
                            // the event handed the script as its change (ADR 1626): cropped where
                            // the value is taken, so that it is said there (ADR 10107).
                            (true, _) => Verdict::Stands,
                        }
                    }
                }
            }
            Site::Library(call) => {
                // not a repair: a field stating no value reads to a script as the empty
                //   text, the value it holds before anything is entered (Table 226's
                //   `/V` is optional).
                let current = self.text_of(document, first).unwrap_or_default();
                let typed = Typed::of(document, taking, &widget, &current, text);
                let event = Keystroke {
                    value: &current,
                    change: &typed.change,
                    selection: typed.selection,
                    will_commit: false,
                };
                match call.keystroke(&event) {
                    Ok(Keyed::Accepted { .. }) => Verdict::Stands,
                    Ok(Keyed::Rejected { .. }) => Verdict::Rejected,
                    Err(refusal) => {
                        let name = crate::view::fields::field_name_of(document, first);
                        self.report(format!(
                            "{name}: the field's keystroke script {} did not run: {refusal}",
                            call.function.name()
                        ));
                        Verdict::Stands
                    }
                }
            }
        }
    }

    /// What Table 199's `/K` makes of a choice field's new selection.
    ///
    /// The entry is performed when the user "modifies the selection in a scrollable list box", and
    /// for a combo box when the user "modifies a character", which a drop-down's pick is the whole
    /// of. The keystroke is the one [`Self::keystroke_verdict`] runs, its change the text a person
    /// sees for the option the selection names and its `changeEx` that option's export value: the
    /// lowest of the indices, which is the option a single selection keeps (Table 233 bit 22), and
    /// empty where nothing is selected. The reference states no change for a selection of several
    /// options, so the first of them is this tree's choice. A script that rewrites the change to
    /// the text of an option selects that option; one that rewrites it to text no option shows is
    /// reported, and the selection stands as made, since a list box holds no value outside `/Opt`
    /// (ADR 1786).
    pub(in crate::view) fn selection_verdict(
        &mut self,
        document: &Document,
        taking: &[ObjectId],
        indices: &[usize],
    ) -> Selected {
        let Some(first) = taking.first().copied() else {
            return Selected::Stands;
        };
        let Some(stored) = document.value_of(first).as_dict().cloned() else {
            return Selected::Stands;
        };
        let annotation =
            crate::appearance::with_rewritten_options(document, &stored, self.scripted(first));
        let field =
            crate::appearance::Field::read(document, &annotation, crate::view::FieldValue::Stored);
        if !matches!(
            field.kind,
            Some(crate::appearance::FieldKind::Choice { .. })
        ) {
            // Not §12.7.5.4's field: `set_field` refuses the choice itself.
            return Selected::Stands;
        }
        let options = crate::form::options(document, &field);
        let change = indices
            .iter()
            .copied()
            .filter(|index| *index < options.len())
            .min()
            .and_then(|index| options.get(index))
            .map_or_default(|option| option.label.clone());
        match self.keystroke_verdict(document, taking, &change) {
            Verdict::Stands => Selected::Stands,
            Verdict::Rejected => Selected::Rejected,
            Verdict::Rewritten(text) if text == change => Selected::Stands,
            Verdict::Rewritten(text) => {
                if let Some(option) = options.iter().position(|option| option.label == text) {
                    Selected::Chooses(option)
                } else {
                    let name = crate::view::fields::field_name_of(document, first);
                    self.report(format!(
                        "{name}: the field's keystroke script changed the selection to \"{text}\", \
                         which no option of /Opt shows, so the selection stands as made"
                    ));
                    Selected::Stands
                }
            }
        }
    }
}
