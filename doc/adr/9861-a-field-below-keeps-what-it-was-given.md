# 9861 — A value stated of a field above leaves a field below what it was given

Status: accepted. Session 3244. Review 3243 finding C01. Amends ADR 9799's second decision. Clauses: ISO 32000-2 §12.7.4.1,
§12.7.6.3, §12.7.8.3.2.

## Context

ADR 9799 lets an FDF's `/V` and `/Ff` stated of a field above others reach the fields below that state none. Whether one does was
asked of the document alone. A person who had typed into `a.b`, a script that had set it, or an earlier FDF that had stated it
lost the value to an import stating one of `a`, and nothing said so. Saved and opened again first, the same field stated its own
value and kept it.

## Decision

§12.7.4.1 takes a value from the parent where the field's own is "not explicitly specified". What the view holds for a widget
specifies it as much as the document's dictionary does:

| what the view holds for the field | a later value of a field above |
|---|---|
| typed, chosen, or written by a script | does not show; kept under it, and shown if the typing is undone |
| cleared | reaches it: a clear removes the `/V` |
| imported for the field itself, or for one between | does not reach it |
| imported for the same field above, or one further above | replaces it |
| reset, and the field has a `/DV` that is not its value already | does not reach it: a reset sets `/V` to `/DV` |
| reset, and the field has no `/DV` | reaches it: a reset removes the `/V` |
| nothing | reaches it where the document's dictionaries leave it to inherit |

Each row is what the document `ViewState::save` writes at that moment would answer, with one exception below. `/Ff` goes by the
same rows for imports; nothing else in a view writes a field's flags. An import keeps, beside each of the two entries, how many
partial names above the widget's own field it was stated.

The fields that kept a value given here are said in one sentence with the import: how many, and one by name. A document's own
`/V` below the field is not said, as before: the file and the form agree that the field has its own.

## Consequences

The exception is ADR 9799's: a save writes an inherited value into the field itself, not into the parent. So after `a` = one,
save, open again, `a` = two, the field keeps one, where in one session it takes two. Writing it into the parent needs every
field below it to be still inheriting it when the save is made. Not done here.

An FDF's fields are not entries of the edit log. Undoing the typing shows the value kept under it; typing over an import and
undoing that shows the document's value, as before.

An import kept under a typed value is no unsaved work: a save writes the typed value alone, so `ViewState::unsaved` compares of
two imports what a save would write of them.

A typed value that a validating script refuses at the commit puts back what stood before the typing began, and an import that came
between the two is lost with it.
