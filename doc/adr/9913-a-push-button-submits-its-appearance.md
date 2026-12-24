# 9913 — A push-button submits its appearance

Status: accepted. Session 3255. Review 3202 finding L02. Clauses: ISO 32000-2 §12.7.6.2, §12.7.8.3.2 (Table 249), §7.3.8.1. Amends ADR 1066.

## Context

§12.7.6.2:

> For push-button fields submitted in FDF, the value submitted shall be that of the AP entry in the field's widget annotation dictionary. If the submit-form action dictionary contains no Fields entry, such pushbutton fields shall not be submitted.

ADR 1066 left the first sentence undone, since an FDF has no object space of this document's. The same ADR gave the FDF writer
stream objects of its own, which is all an appearance needs.

## Decision

- Where the action states `/Fields` and the push-button is submitted, its field in the FDF has Table 249's `/AP`: the widget's own,
  or the one an earlier import put in its place.
- **Each object the appearance reaches is copied once** and given a number of the FDF, however many faces or buttons name it. The
  streams keep their filters. An encrypted document's are decrypted, and the stage of its own crypt filter goes.
- **`/N`, `/R` and `/D` alone go, and only as streams**, which Table 249 requires. A subdictionary of states is named and left out.
- **Bounds**: 4096 objects for one button, 16 MiB of stream data for one submission. They are what the importer follows for one
  entry (ADR 1223), and past either the button is named and its appearance is not sent. It is all of an appearance or none.
- A push-button with no appearance has no value: it is named, and goes by name where Table 240 bit 2 asks for valueless fields.

## Consequences

A form whose submit action names its own button sends that button's artwork to the server. The clause asks for it, and the
reader's level for submissions still decides whether anything is sent. The `/AP` of the annotations bit 8 sends is still left out
and named: its clause is §12.7.8.3.4, and an annotation's `/Popup` needs the same numbering.
