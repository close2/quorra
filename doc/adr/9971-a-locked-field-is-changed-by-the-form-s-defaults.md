# 9971 — A locked field is changed by the form's defaults where it takes them

Status: accepted. Session 3273. Review 3272 finding C06. Clauses: ISO 32000-2 §12.7.3 Table 224, §12.7.4.3, §12.8.2.4.

## Context

A field lock covers the fields it names. A field may leave its `/DA` and `/Q` to the interactive form dictionary, take its font
from the form's `/DR`, and have its appearance built where `/NeedAppearances` asks for it. An update that changed only
the form dictionary changed what a locked field shows, and no covered object had changed.

## Decision

1. **A changed `/DA` or `/Q` of the form changes each covered field that has none of its own**, on itself or above it.
2. **A changed font of the form's `/DR` changes each covered field whose `/DA` names it and whose appearance the reader builds**: one
   with no stored appearance that shows text, or any one under `/NeedAppearances`.
3. **A changed `/NeedAppearances` leaves a covered field with a value and a stored appearance undecided**: whether the built
   appearance shows what the stored one does is not known without drawing both.

## Not chosen

Refusing every change of the form dictionary: adding a signature field writes `/Fields` and `/SigFlags`, which a lock permits.

## Consequences

A form filler that drops `/NeedAppearances` after it wrote the appearances leaves the locked fields "undecided", which is told as
such and not as a break.
