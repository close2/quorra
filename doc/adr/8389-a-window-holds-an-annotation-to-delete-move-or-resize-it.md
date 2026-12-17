# 8389 — A window holds an annotation to delete, move or resize it

Session 3023. Status: **accepted and built**. Context: ADRs 8125 (deletion), 8126 (move), 8166
(resize and §12.5.5's Algorithm 8.1), 4148 (the free text gesture, the shape this follows), 0526
(one key table for every window). Clauses: ISO 32000-2 §12.5.2 (`/Rect`), §12.5.5, Table 167 bit 8,
§8.11.3.1 NOTE 2, §7.5.6. Held by `viewer-core` `tests/rearranging.rs` and `viewer-host`
`tests/arranging.rs`.

## What existed, and what was missing

`Edit::Delete`, `Edit::Move` and `Edit::Resize` were the core's, logged, undone, saved by §7.5.6's
update and asked at the reader's level for Table 167's bit 8. No window could send one: nothing told
a host which annotation was under the pointer or where one it held now was, and no key or gesture
reached the three edits.

## The decision

- **A question, `Query::Annotation(Holding)`**, by a point or by an object, answered with the object
  and its `/Rect` *as this session shows it* — moved and resized where a person did — in device pixels.
  `pdf_model::view::arrangeable_on` decides what can be taken hold of: an annotation on the screen for
  a person (§8.11.3.1 NOTE 2: "Tools to select and move annotations need to honour the current on-screen
  visibility of annotations"), never a `Popup` or a `Widget`, which the edits refuse anyway. Bit 8 does
  **not** leave one out: it stays the reader's level at the edit, refused by name at `on`.
- **A mode, `e`**, because a press on an annotation is already the annotation's (a link followed, a
  note's window opened): the press that selects cannot be the ordinary press. The state machine is
  `viewer_host::Annotating`'s, shared by the GTK and Qt windows and by the quorra window, which uses it
  for this half alone. A press holds the annotation under it; a drag from inside is `Edit::Move`; a drag
  from within `GRIP` of a corner is `Edit::Resize` keeping the opposite corner; Delete is `Edit::Delete`;
  Escape or `e` lets go. The outline follows a drag before the release sends the one edit.
- **Two keys**, `Key::E` and `Key::Delete`, in the shared table and in each toolkit's translation,
  and two window acts, `Arrange` and `DeleteHeld`. `viewer-ffi` numbers them after the rest
  (`QUORRA_KEY_E` 34, `QUORRA_KEY_DELETE` 35, `QUORRA_ACT_ARRANGE` 29, `QUORRA_ACT_DELETE_HELD` 30)
  and answers the question with `quorra_annotation_at` and `quorra_annotation_quad`; the gesture is
  then the caller's.

## Choices, written down as choices

The key (`a`, `m` and `s` are bound), the handle's size (`GRIP`, 5 device pixels), and that the mode is
a mode: no clause names any of the three. What the edit does to the appearance is not a choice: it is
ADR 8126's translation and ADR 8166's Algorithm 8.1, unchanged.

## Left

The confined GTK window (`--confined`) carries the question across `viewer-confined`'s pipe but does
not yet take the gesture; the Windows host has the two entry points declared and no gesture.
