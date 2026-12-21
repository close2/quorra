# 3132 — Quotations made exact, outcomes pinned, and a buffer sliced at its length

2026-12-21, `pdf-viewer-lane6`, `round-3132` on `main` (04b25a283), an audit-queue round (lane 6). ADR 9254.
Audit Q064's lows other than the launch-path three, and Q065. Each was re-checked on `main` first.

- **2311-D02, D03, D05.** `articles.rs` quotes Table 163's `/V` row verbatim. `shading.rs` drops the bold it added inside
  §8.7.4.5.4's words. `metrics.rs`'s test states Table 120 as Issue #190 corrects it, without the history.
- **2311-T06.** Linearising PDF 1.0 and 1.1 expects the output, its header raised to §F.3.2's floor. ADR 5670 answered
  the qpdf half. `date_spec_audit` and `pattern_resource_audit` are the owner's audit tests; their edits (pinning the
  refusal and the written file) wait on `doc/questions/Q2610`, held as a patch outside the tree.
- **2311-T07.** One black row in eleven gives 232 (255 × 10 / 11, rounded), pinning ADR 0025's departure from §10.7.4.
- **2311-T10.** The test names ADR 1578's twenty-one functions, and the count is that list's length. Separator styles 2 to 4
  are marked as choices: 2 and 3 come from `util.printf`'s table, and 4 is documented nowhere.
- **2312-A12 (ADR 9254).** The instruments stay in `examples/`, since a move would break the commands in records.
  `examples/README.md` names `render_at` and `readback` as the teaching examples, and both begin "A teaching example:".
- **2313-S04.** `verify_enveloped` refuses more than `MAX_REFERENCES` (8) references before it canonicalises any
  (`XmlSignatureError::TooManyReferences`). A list with 5 000 copies of a valid reference is refused, and eight still digest.
- **2313-S09.** Stale: `552df04f5` (2499-G09, ADR 9130) refuses the high-tag-number form. This round corrects
  `tag_number`'s comment, which still said the value "is read as tag 31".
- **2313-S11.** The five entry points that copy pixels or a file into a caller's buffer now use `copy_bytes_into`. It builds
  the slice at the length written, after the capacity check. `quorra_frame_copy` with a `cap` of `usize::MAX` copies the
  frame, where the old slice tripped the standard library's precondition check. The `with_capacity(count)` half was
  answered by ADR 8829.
- **2313-S12.** Stale: `8ebe64c32` (2501-I11) says a handle is consumed only on `QUORRA_OK`, 2342's two sites included.
- **2313-S13.** `literal()` refuses an array longer than `u16::MAX`, the bound the other readers use, before it reads any
  element. A `Proxy` prototype's trap counts no call at length 65 536 or at 2^32 − 1.
- **2313-S05 stays open.** 2499-G01 (ADR 6005) bounds each `validate` call at `MAX_STEPS`. A budget per document has to be
  threaded through 43 call sites, and the finding asks for a measurement first.
- Teaching: I re-read seven stages whole and stamped them; each stands as written. They are the form walk's Stage 4, the
  text walk's Stage 5, the signature walk's Stages 2 and 4, and the glyph walk's Stages 2 and 4 and its whole walk.
- Ledger: no row's status moves. One test path in a ledger row is renamed. Queue: Q064 D02 D03 D05 T06 T07 T10 A12 and
  Q065 S04 S11 S13 are FIXED r3132, S09 and S12 are stale, and S05 stays open.

**Gates.** `final.sh` ran twice. In the first run, nextest exited 100 on `viewer-ffi`'s `unsafe_position`, which
counts `copy_bytes_into` as a sixth helper, and every other stage exited 0. The second run, on the final source, has
matching stamps (`04b25a283707` + `ef67211a6607`). fmt 0; clippy `-D warnings --all-targets` over the 43 crates 0; worker
bins 0; Windows lint 0; nextest `--lib --bins --tests` 0 (13070 run, 13070 passed, 93 skipped); rustdoc `-D warnings
--document-private-items` 0; conformance without `records` 0; `fuzz` `cargo check --bins` 0; pdf-model `corpus` 0;
`raster_golden` 0 (held 974, moved 0); `drawn_while_read` 0; `audit-diff` 0 (failed 0, expected 0, so
`expected-failures-current.json` is unchanged). After this paragraph was written, the `records` test ran alone: 0.
