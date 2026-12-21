# 3149 — A refused role map offers the standard types each type could map to

2026-12-21, `pdf-viewer-lane4`, `round-3149` off `round-3146` (b2a9345ea). ADR 9391 (9392 to 9398 unused).

- **The offer** (round 3146's first leftover). The limits document's section 5.1 step 3 lists beside each
  unmapped type "the standard types it could map to". Each `UnmappedType` now carries `could_map_to`: ISO
  32000-1 section 14.8.4's forty-nine types, written out in `roles.rs` (ISO 32000-2 places `Caption` and `Div`
  elsewhere), less Table 333's twelve grouping types where an element ending at the type holds a content
  item directly, by its section 14.8.4.2's `shall`. Beside it, as facts and never the choice: `same_letters` (`Lbody`
  beside `LBody`, two names by §7.3.5) and `preset_maps_to` (the `pdf-2.0-types` entry, A2218). Tables 336
  and 337's *should*s about where a type sits narrow nothing: reading a type from its parent is the guess
  step 3 refuses. Rendered as a `could map to …` line; JSON `could_map_to`, `holds_content`,
  `same_letters_as`, `preset_maps_to`.
- **The untyped element** (the second). Table 355 makes `/S` required; an element without one states no
  type, so section 6.7.3.4 has nothing of it to map and no entry could be keyed by it. The validator's
  reading is right: `roles::entries` now passes it over too (checked before `/NS`), instead of refusing the
  whole supply. Test `an_element_stating_no_type_does_not_stop_the_role_map_the_operator_supplied`, failing
  with the old `?` (the row refused); `the_role_map_refusal_offers_the_standard_types_each_type_could_map_to`;
  `roles.rs`'s `the_offered_list_is_iso_32000_1s_own` against `pdf_model`'s PDF 1.7 vocabulary.
- **The next site.** `archive_unbuilt` ranks no gap now over either corpus, so the shipped profiles' answers
  not carried out are ranked with `--who`. Past the held ones and role-map, `extension-schema-container-fields`
  was round 3137's (ADR 9294) and the transfer `preserve`s reach one non-`Identity` function; next is
  `forms/no-action-on-widget-or-field` at 4f, `preserve` with `as = "xfdf"` (24 pdf.js and corpora, 6 veraPDF).
  **The judge is right**: a literal predicate (`/A` in a widget or field), no witness built to pass,
  `annotation_hidden_noview.pdf`'s three widgets each holding one. Nothing is restatable (an action is no value
  a part admits; field values stay in `/V`), so the refusal stands by name: the CLI notes the unbuilt
  `preserve` and the row is `interactive-behaviour` unauthorised. Each witness is also refused at 4f for
  holding no embedded file, which the XFDF file would answer.
- Code: `pdf-archive-convert`'s `roles.rs`, `report.rs`, `lib.rs`, `tests/archive.rs`; docs `doc/pdf-a-mitigations.md`,
  `doc/todo/72`; ledger: §14.7.2 stays `implemented`, no row moved; audit files: none. Teaching: the PDF/A
  walk's Stages 1 to 5 and The whole walk re-read whole, Stage 5 gaining the offer and ADR 9391; all stamped.
- Left, in order: the XFDF `preserve` at 4f, from ISO 19444-1's field sections the tree holds (5.5.2, 5.6.2,
  5.6.3, A97) with `/AFRelationship /FormData`; then the transfer function at 4f and 4e.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies on `round-3146` (stacked, not
brought to main), both stamps `3d241cfbfb3f58a1`: fmt, clippy, bins, windows 0; nextest 0 (3 823 of 3 823, 45
skipped); audit-diff 0 (failed 0, expected 0); doc, fuzz, gates bins 0; the validator's corpus 0 and
archive_corpus 0, every line as round 3146's; conformance 100 on two citations writing `§` after ISO 32000-1.
Those rewritten as "section", the source's only change, a rerun (both stamps `45c73f4568b40e3e`): fmt, clippy,
doc, the role-map tests, conformance (records left out, 563 of 563) 0; then `records` alone, after this paragraph: 0.
