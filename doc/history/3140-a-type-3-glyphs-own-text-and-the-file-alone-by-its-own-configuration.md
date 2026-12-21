# 3140 — A Type 3 glyph's own text places no entry, and the file alone is read under its own configuration

2026-12-21, `pdf-viewer-lane5`, `round-3140` on `main` (04b25a283), an audit-queue round (lane 5), Q079 from the back.
ADRs 9318 to 9322.

- **2386-J03 (ADR 9322).** `place_in_text_layer` is gated on `glyph_depth`, as ADR 3356 gates the readback. A
  description that shows text no longer adds empty spans to the layer. This also brings the layer to one entry per code
  the page shows, which is the count redaction's walk checks before it cuts. The new test failed with `["A", "", ":"]`.
  The old readback test's fixture keyed `/CharProcs` by names that `/Differences` no longer used, so no description ran
  and it passed whatever the gate did. Its fixture is now keyed by the new names.
- **J04, J05 (ADR 9322).** `/FontMatrix` takes six positional numbers or refuses as `NoFontMatrix`. A longer array is
  read from its first six under `model/type3-font-matrix-long`. A `/Resources` that is not a dictionary, or a
  `/CharProcs` value that is not a stream, is drawn as if absent and recorded. A null value is absent. `pdf-archive`
  maps the three new classes to section 5.1 alone.
- **2387-Y11 (ADR 9318).** The page-label bound is checked against `Pages::new(document).len()`. Before, a root with no
  `/Count` ended the last range at zero pages.
- **Y12 (ADR 9321).** `field_at` is `field_at_in_view` under `ViewState::of`, so it reads the `/D` configuration.
  `passes`, `reaches` and `widgets_at` take `&ViewState`.
- **Y22 (ADR 9319).** Optimise and redact drop `/DSS` with a §12.8.4.3 warning, as split and merge do.
  **Y23.** A by-difference test: `/ExamplePrivate` is named by split and by merge.
- **Y26.** The launch and turn band parsers refuse a key stated twice in one scope, and name the line.
  **Y27.** `physical_cores.rs`'s counting is now pure (`cores_among`, `ceiling`) and is tested with exact counts.
- **Y28 (ADR 9320).** The three ways the lazy `Matrix2D` differs from the eager binding are kept, stated and pinned.
  The write-before-read test now checks that the write leaves a data property.
- **Y03 stale**: fixed by 1f442995d (ADR 7134). **Y34 left open**: a face that holds `Confined::canceller` needs a wall
  deadline. `pdf_transform::Budget` has none, and `Vfs` holds a `Box<dyn Worker>`. Choosing the value is a decision for
  `pdf-fuse`, `pdf-projfs` and `pdf-vfs-ffi` together.
- Ledger: §9.6.4, §12.4.2, §8.11.4.3 and §12.8.4.3 stay `implemented`, and each gains this round's tests. §9.6.4's note
  states both gates and the three classes.
- Teaching: I re-read and stamped twelve stages. The form walk's Stage 1 now says `Query::FieldAt` asks
  `field_at_in_view`, which it already did. The selection walk's Stage 1 now says a description's code places no
  `Placed`. The other ten were still true as written.

**Gates.** `final.sh` ran on the final source at `main` 0a75eb617, and its start and end stamps match
(`2e2bfabb11111914`): fmt 0; clippy `-D warnings --all-targets` over the 32 crates 0; worker bins 0; Windows lint 0;
nextest `--lib --bins --tests` 0 (9689 run, 9689 passed, 85 skipped); rustdoc `-D warnings --document-private-items` 0;
conformance without `records` 0 (563 passed); pdf-model `corpus` 0; `raster_golden` 0 (held 974, moved 0); `drawn_while_read`
0; `fuzz` `cargo check --bins` 0; `audit-diff` 0 (failed 0, expected 0, so `expected-failures-current.json` is
unchanged). An earlier run failed rustdoc (an unescaped `[t]`) and the names check (two doc paths to macro constants);
both are fixed, the stage they touched re-stamped. After this paragraph was written, `records` ran alone: 0.
