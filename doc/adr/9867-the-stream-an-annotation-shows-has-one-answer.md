# 9867 — The stream an annotation shows has one answer, for the converter too

Status: accepted. Follows from ADR 9798. Session 3244. Review 3243 finding C08. Clauses: ISO 32000-2 §12.5.5, §12.7.5.2.3, Table 166.

## Context

ADR 9798 has a check box or radio button with no `/AS` show the state its field's value names. The page asked one function
for it. The converter's copy of a derived page read `/AS` itself, so a box on by `/V` alone was left out of the archive with
no word.

## Decision

`pdf_model::shown_appearance` answers the normal appearance stream an annotation shows, and the object it is. It is the
page's own choice, asked by whoever writes what the page shows. The derived page asks it, and so does the search for the
widgets whose value a reader lays out again.

Four readers of `/AS` keep their own reading, because what they ask is another question:

- `toggle_state` names the state for a widget whose `/N` is one stream, where nothing is chosen (ADR 6797);
- `blank_states` names the states of a widget that draws nothing in any;
- `selects_no_appearance` and the history entry beside it leave buttons out, and record what the file states;
- the redaction that writes `/AS /Off` acts on a state the file states. Where it states none, the value it takes away was
  the only one, and the button is then off (§12.7.5.2.4).

## Consequences

An annotation other than a button that names no state is still left out of a derived page, as the page draws nothing for it.
