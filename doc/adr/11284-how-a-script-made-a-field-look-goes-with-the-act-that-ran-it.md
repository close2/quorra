# 11284 — How a script made a field look goes with the act that ran it

Status: accepted, 2026-12-29. Replaces the third row of ADR [11256](11256-a-deed-is-told-as-a-value-and-worded-in-the-host.md)'s table. Follows ADRs 10051, 10106, 10146, 1603 and 1617.
Code: `crates/pdf-model/src/view/looks.rs`, `crates/viewer-core/src/open/edits.rs`. Clauses: ISO 32000-2 §12.6.4.11, §12.6.4.17.

## The question

A person chooses *Married*, and the form's script shows the fields for a spouse. They press Ctrl+Z. The choice went back and the fields stayed, because an undo is a replay of the log onto a state that was
cleared of values and not of looks. What has to be kept so that both go back?

## Decision

1. **What was said is kept, in order: assignments and not states.** Two scripts may each set another property of one field, and a person may take back one of the two acts. A copy of the field's state beside the
   second would bring back what the first had said. Said again in their order, without those that were taken out, the assignments give the look the rest of them gave.
2. **A replay begins with no look at all** and comes to one through the entries, whose scripts run again, and through what stands beside them.
3. **A look goes with the entry where the act that ran the script made that entry**, or where the script moved values too, which are the entry's already or a step of their own.
4. **A look alone makes no step, and stands.** A button that only shows another part of the form, a colour that follows the keyboard from field to field, §12.6.4.11's hide action: nobody calls them a change,
   and *Undo* would be full of them. They discard no redo either. An undo of the edit before leaves them where they are, and so does an edit that takes the place of what was undone.
5. **Bounded.** A later assignment to the same thing takes the place of the earlier one beside the same entry, so a timer that turns a colour all day leaves one.

An import's new options for a list (Table 249's `/Opt`) are kept the same way and go with the import.

## Not chosen

*A copy of all looks at each entry*: a form with a thousand scripted fields and a day of typing. *A button that only hides being a step*: it was weighed against point 4, and a person who wants the part shown
again presses the button that shows it.
