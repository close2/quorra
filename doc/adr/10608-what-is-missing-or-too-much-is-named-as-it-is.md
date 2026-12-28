# 10608 — What is missing or too much is named as it is

Status: accepted. Session 3412. Findings 3223-T22, 3223-T09, 3223-T23. Clauses: ISO 32000-2 §7.9.5, §12.11.2 (Table 275), §13.2.2, §13.2.6.

## Context

- §13.2.2 makes a media object non-viable where its `MH` dictionary holds an entry the reader does not recognise. The screen parameters'
  entries were read by name and the others passed over, so a clip was played that the document says must not be.
- §7.9.5 states a rectangle as an array of four numbers. A page box of five was read by its first four without a word.
- The reasons for Table 275's `Markup` and `AttachmentEditing` denied what this program does.

## Decision

1. An undefined entry in the screen parameters' `MH` makes the clip non-viable, and so does one in the `/F` that `MH` states where the window is
   a floating one: §13.2.6 has those entries count as the `MH`'s own. In `BE` it is ignored, as §13.2.2 has it.
2. A page box of more than four numbers is a repair, `model/page-boundary-past-four`, logged at the page that uses the box. It is a class of its own, because
   `model/page-boundary-unusable` says that the box was read as absent. A conversion writes the box as it was drawn.
3. The two reasons name the part of the requirement that is not met and nothing else.

## Consequences

The `/BBox` of a form or a pattern is read elsewhere and is not covered by 2.
