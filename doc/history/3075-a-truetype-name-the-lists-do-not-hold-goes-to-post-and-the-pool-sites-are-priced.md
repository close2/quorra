# 3075 — a TrueType name the lists do not hold goes to `post`, and the pool sites are priced

2026-12-19, `pdf-viewer-lane5`, branch `round-3075` on `main` `393cd96e5`. ADRs 8797 to 8802; no
question. Lane 5, audit: queue Q091's remainder from the back. The first build was cold (the lane's
target had been deleted for the disk quota). Two parts, with a handover.

- **N01** (ADR 8797): `truetype.rs::named_glyph` takes the `(3, 1)` character route only for a
  name `encoding::is_listed` holds; every other name — `o.sc` and also `uni0041` — goes to `post`,
  then the charset, and the derivation is the last recovery. Test
  `a_derived_glyph_name_reaches_the_post_table_before_its_derived_character` fails without it.
- **N02** (ADR 8798): `Code::takes_word_spacing` also asks `in_codespace`; a one-byte 0x20 that
  §9.7.6.3's recovery returned is no code the `CMap` defines. cmap test and pdf-model
  `text_state::word_spacing_does_not_reach_a_recovered_one_byte_code_32` (a `CMap` with a gap at
  0x20), each failing without it.
- **N03** (ADR 8799): a scalar `bfrange` destination is cut at the last byte 255 as the sequence
  form already was; `a_scalar_destination_stops_at_255_as_a_sequence_does` fails without it.
  `pdf-archive`'s private-use test held a span carrying out of its last byte and now holds one inside
  the area (the carrying one reports nothing).
- **N05** (ADR 8800): the hinting interpreter's bound, `skrifa` 0.47's, is stated on `hinting` and
  held at its edges by three tests (300/301 backward jumps, 32/33 calls, about 557 k/1.1 M instructions).
- **H11** (ADR 8801): six parallel sites priced against one thread. Only the per-pixel pass lost on a
  small input; written twice, it is one `strips::finish_rows` with a floor of 2¹⁷ pixels; the other five carry their figure.
- **H07** (ADR 8802): `raster-gpu::device_objects` counts a frame's buffers, bind groups and
  textures and the time in the create calls. RX 580: median page 4 buffers and 2 bind groups (3 to
  5 % of a repeat frame), image page 36 and 34 (13 to 14 %), layered 38 and 36 (3 to 4 %). The cache
  is earned for the image page and is **not built**; it is the next change.
- **Callgrind** (the cost of N01, ADR 8797): ISO 32000-2 pages 101 to 110, median 916.8 M to
  945.7 M instructions (+3.2 %), nearly all in `named_glyph`'s extra `is_listed` lookup; a
  TrueType-with-`/Differences` page +0.035 %. Output identical on every page compared. A cheaper
  reading of the same rule is named in the ADR, not built.
- **Ledger**: §9.3.3, §9.6.5.4, §9.7.6.3, §9.10.3 `implemented` before and after; no owner audit file edited.
- **Teaching**: re-read whole and stamped, the glyph walk's stages 1 to 4 and whole walk, the page
  walk's stages 3 and 5 and whole walk. Changed: glyph stages 1, 2 and 4 (the `(3, 1)` route for a
  listed name only; the hinting bound; `Tw` and the codespace), page stage 5 (`finish_rows`).

**Gates.** A first run went red on this round's own work (the `pdf-archive` test above; rustdoc links to
private items), both fixed; the run on the final source: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (13 599 of 13 599; audit-diff 0, failed 0, expected 0), rustdoc 0,
conformance 0, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0; the two stamps are equal. Conformance
alone, rerun on this paragraph: exit 0 (563 of 563).
