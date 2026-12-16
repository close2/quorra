# 2978 — An image stream this reader declined is not called malformed

2026-12-16, `pdf-viewer-lane3`, branch `round-2978` on `main` `35a4a74fe`. ADR 8029 (8030 to 8036
unused); no question. Lane 3, general bottom-up work from `doc/todo/`.

- **Chosen by reading** (`doc/todo/01`, `10`, `11`, `12`, `14`, re-derived on `main`):
  `12` and `14` state nothing owed (`14`'s one line is `doc/todo/41`'s); `11`'s open parts are priced
  and declined constructions (a conflation-free rasteriser, a group's second render) or `quorra`'s
  ask (section 9), none a base layer's and none buildable in a round; `01` is the standing reading,
  whose owed items are sweep programs rather than the base. `10` §3 held three residues: the image
  path's reason (taken), a window of nothing but white space growing to the file's end
  (`pdf-syntax`'s `file.rs` beside lane 6's `parser.rs`, no witness outside a fixture), and
  `RasterCache`'s linear probe (owes a census first, and performance work waits on a gate).
- **The defect**: `pdf_model::image::dispatch::image_source` kept one bit of
  `image_stream_reported`'s refusal, so an image refused at `max_stream_len` read
  `Im0: malformed image: stream did not decode` — the filter and the bound gone, and the corpus walk
  and the converter both reading "malformed" as the file's fault.
- **Built** (ADR 8029): `ImageError::NotDecoded { why }` for the refusals that are this reader's —
  a bound (`TooLarge`, `Cut`), a filter it does not run, data in another file — each naming the filter
  or the bound with its figure; `Malformed` kept for the stream as written (bytes, chain, parameters,
  encryption). The corpus walk's `an_image_refusal` places it under `Whose::ThisReader`; the
  converter's `not_decoded` reaches it through its wildcard (`NOT_DECODED`), no converter file changed.
- **Held by** `hostile_budgets.rs::an_image_past_its_stream_bound_is_declined_by_name_and_not_called_malformed`:
  a `/Predictor 12` grey image of 65 792 decoded bytes against a bound of 16 384 reads exactly
  `Im0: its stream was not decoded: /FlateDecode decoded past this reader's bound of 16384 bytes`, is
  not the image's fault, and the default bound draws it with nothing reported.
- **Ledger**: §7.4.1 stays `implemented`; `dispatch.rs` added to its code, the test to its tests, one
  sentence to its note. `doc/todo/10` §3's bullet rewritten as what is.
- **Stamped**: `how-a-page-lands-on-the-screen.md` Stage 1, re-read whole (it names `image.rs`); nothing
  in it rests on an image refusal's wording, so no sentence changed.
- **Left** in `doc/todo/10` §3: the white-space window, then `RasterCache`'s census.

**Gates.** `final.sh` (`-p pdf-model`; nextest also over `pdf-archive-convert` and `pdf-transform`, the
crates that read `ImageError`; the corpus walk, `raster_golden` and `drawn_while_read` in the `gates`
profile), stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (5454 of 5454; audit-diff
failed 0, expected 0), rustdoc 0, fuzz 0, corpus 0 (no slow entry, `slow_release` not needed),
raster_golden 0, drawn_while_read 0; conformance 100, its one failure this paragraph's placeholder
(`every_record_since_the_rule_states_its_gates`). Conformance alone, rerun on this record: 0 (559 of 559).
