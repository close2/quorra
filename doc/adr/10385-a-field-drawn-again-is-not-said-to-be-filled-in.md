# 10385 — A field drawn again is not said to be filled in, and a value is one the field may hold

Status: accepted. Session 3363. Found by the table of ADR 10378; review 3363 files what is left. Clauses: ISO 32000-2 §12.5.5,
§12.7.4.1 Table 226, §12.7.5, §12.8.2.2.2 Table 257. Amends ADR 3938.

## Context

Filling in a field writes `/V`, `/AP`, `/AS` and `/M`, and a change of any of them alone was told as "a form field filled in". An
update that gives a field another appearance and leaves its value draws another amount on the page, and the sentence said a person had
typed something. A dictionary written as a text field's value passed the same way.

## Decision

1. `Kind::FieldDrawnAgain` is a field whose value, inherited or its own, is as it was. Level 2 permits it as before: programs that fill
   in one field draw the others again. The report says that no value came with it, and that whether it shows its value is not asked.
2. A field that is no signature field holds a name, a string, a stream, or an array of plain values (§12.7.5.2 to §12.7.5.4). An update
   that writes a dictionary there did not fill it in, and it is a change.

## Consequences

Whether an appearance shows its value is still not compared, for a field filled in as for one drawn again (3363-N01).

Two held files draw fields again without a value, `PDFBOX-4323-0.pdf` and `PDFBOX-4907-0.pdf`. Neither is certified.

Test: `revision::tests::every_change_is_permitted_or_reported`.
