# 2926 — XFA's pagination: content areas, pages, breaks and `keep`

2026-12-15, `pdf-viewer-lane7`, branch `round-2926` on `main` `ec0eaa5fb`. ADR 7613; ADRs 7614 to 7620 and
Q2427 are unused.

- **Overflow** (`xfa_form::layout::paginate`, pages 290–295): the flowing root subform is laid out once as a
  galley and cut, each cut the top of what the next content area holds — the next of the page, then a new
  page (294). Text splits below a line (291); a widget, image, figure, barcode or rotated text never; no cut in
  a margin; a container only where its members agree (294's consensus); an unsplittable object moves whole,
  and one too tall for the empty content area and the next overrides the boundary (295).
- **Pages** (296–308): `orderedOccurrence` by `occur` (each page area's maximum, the set's renewal, minimums,
  pure boilerplate limited to one, exhaustion warned); `simplexPaginated` and `duplexPaginated` by
  `pagePosition`, `oddOrEven` and `blankOrNotBlank`, with termination's `last` and `only`.
- **Breaks** (269–270, 296, 305, 360–362): `breakBefore`, `breakAfter` and the deprecated `break` to a content
  area, a page area, an odd or an even page, by `#` target and `startNew`, a filler page between pages of the
  wrong parity; the start from the root's or its first subform child's before break.
- **`keep`** (291–292, 311–314): `intact` with page 292's defaults, `next` and `previous` adhesion.
- **Template** (`template::pagination`, new): `Keep`, `Break`, `Paging` on each container (`Container::paging`),
  `Draw::keep`, `ContentArea::id`; public fields added, none changed.
- **Declined by name**: leaders and trailers (314–326), a nested page set (309), a break in a positioned or
  tiled container or on a subform set, a SOM target, a scripted break. The former "content past the content
  area" decline is lifted; content past a bounded height stays declined.
- **Changed by page**: `flowing_past_a_height_or_a_content_area_is_declined_by_name` becomes
  `flowing_past_a_bounded_height_is_declined_by_name`; the root overflow it checked is now placed
  (`an_object_taller_than_any_content_area_overrides_its_boundary`).
- **Tests**: nineteen in `layout/tests/paginated.rs`, each naming its page or example. Calibrated: adhesion
  off fails `adhering_objects_are_placed_together`; line splitting off fails `text_splits_between_its_lines`
  and `a_container_splits_where_all_its_members_agree`.
- **Docs**: ADR 7613 (the choices: galley and cuts, margins on each fragment, the descender split, the root
  not intact, page 296 over Example 9.22, `startNew`, an ordered break backwards, `only` falling to `last`, the
  overriding cut, a boilerplate run); `doc/todo/78` §4b; the module comment.
- **Left**: leaders and trailers with occurrence counts and space reservation, nested page sets, tables;
  `orphans` and `widows`; adhesion through subform sets (357); sibling page sets by `relevant`.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz added, public fields added; pdf-model is
not edited, so its `--profile gates` walks are not owed), stamps equal at start and end: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9415 run, 9415 passed; audit-diff: 0 failed, 0 expected), doc 0, fuzz 0, conf 100 (this
paragraph's placeholder alone: 539 of 540 passed). A first run had also failed conf's repair and reservation
censuses on the new module; marked and resized, then the whole script ran again. This paragraph written, conf rerun
on the final source: conf 0.
