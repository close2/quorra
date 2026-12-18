# 3056 — a show's once-per-operator decisions are three functions before its loop

2026-12-18, `pdf-viewer-lane3`, branch `round-3056` on `main` `b2230f916`. ADR 8645 (8646 to 8652
unused); no question. Lane 3, general, bottom-up from `doc/todo/`.

- **Premise that did not hold**: `doc/todo/74` item 16 named `run_text_op` and the `BDC` arm; both
  were already split (ADR 2336: Table 50's three groups; ADR 2320: `begin_marked_properties`). The
  item now says so. The text path's long function was `content/text/show.rs::show_text`, 185 lines
  under a `too_many_lines` expect, and that is what was taken.
- **Taken**: what `show_text` decides once per operator became `font_to_show` (§9.3.1 Table 103),
  `painting_of_show` (§9.3.6 Table 104, §11.7.4) and `ShowString::begin` (§14.8.2.5.3, Table 120);
  the loop over the codes stays whole, and the expect is gone. `show_text`'s documentation, which
  sat above `survey_shown`, is back on `show_text`.
- **Measured, because it is a hot path**: callgrind over `interpret` of ISO 32000-2's pages 101 to
  110, three times, `main` against the change under the release profile, five runs an arm (identical
  runs differ by up to 0.18%). The first form returned an `Option<GraphicsState>` and was +0.66%,
  a whole state moved per operator; returning the `FirstBullet` decision instead is −0.29% (median
  914 274 742 to 911 655 221), and `show_text`'s inclusive count is lower in both pairs compared.
- **Proof**: the multiset of code tokens and comment words, before against after — the code tokens
  removed are the expect and the `let vertical =` binding folded into its field; and a probe
  hashing the whole `Interpretation` of every page up to the twentieth of the in-tree corpora, the
  openpreserve cache and 1 592 of every twentieth SafeDocs file, built from `main` and from the
  change with one sandbox worker: 3 380 documents, 16 260 pages, 28 012 138 commands identical, but
  one page whose hash moved once under load and was `main`'s in three runs of each arm (ADR 8645).
- **Trap**: a probe run without a worker differs on every refused image, because the refusal names
  the running executable; two arms are given one worker by `PDF_SANDBOX_WORKER`.
- **Ledger**: §9.3, §9.3.1, §9.4.4, §9.10.2 and §11.7.4.3 name `show.rs` (`implemented`, unchanged).
  **Teaching**: re-read whole and stamped: the glyph walk's whole walk and stages 1, 3 and 4 (stage
  3 now names `font_to_show` as where the owed font report is said), the selection walk's whole walk
  and stage 1 (one sentence names the three functions), the page walk's stage 3 (unchanged).
- **Next, by the same walk**: item 16's `begin_marked_properties` (`run/marked_ops.rs`), which asks
  for the same property list up to three times; not reached here.

**Gates.** `final.sh` over `pdf-model` and its 32 reverse dependencies: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9 471 of 9 471; audit-diff failed 0, expected 0), rustdoc 0, conformance
100 (one failure: this paragraph's placeholder), fuzz 0, `pdf-model` corpus 0, raster_golden 0,
drawn_while_read 0; the two stamps are equal. Then conformance alone, rerun on the record and ADR
after this paragraph: exit 0 (561 of 561).
