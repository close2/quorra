# 2887 — §12.5.2's departure read again, and a spike read as the clause

2026-12-14, `pdf-viewer-lane7`, `round-2887` (`main` at de3379847), a clause round: §12.5.2's departed
row read the way rounds 2875, 2880 and 2883 read theirs, then 2883's spike. ADRs 7301 and 7302.

- **§12.5.2 stays `departed`, on ADR 0304's case alone** (ADR 7301). Read: Table 166 in `doc/md/`,
  ADR 0304, and the later ADRs the `departures` binary lists, split among four Sonnet readers. None
  moves the argument, and no owner answer bears on it. The note's closing paragraph still called
  ADR 6093's `/DA` fallback "owed" and "next", though it is built. That paragraph is gone.
- **Two writes left `/AP` off for reasons the departure does not reach. Both are built.** A free text
  annotation a person emptied, and an added one that draws nothing, were written with no appearance
  dictionary and reported nothing owed. They now carry an empty form XObject, as
  `appearance::for_annotation` already wrote for every other annotation that draws nothing.
  `pdf-transform attachments --to-page` wrote its file attachment annotation bare, on the reading
  that a stream would be "a second artwork" (ADR 0803). The stream `for_annotation` constructs is the
  same `pdf_model::icon` figure, so it is now the `/AP`, written only whole. Two new `saving.rs` tests
  fail on the old writer. Two tests pinned the old answer: `writer.rs`'s page attachment asserted the
  bare dictionary, and `variable_text.rs`'s emptied note asserted no `/AP`. They now assert the
  stream and its `/BBox`, and an `/N` that draws nothing.
- **The spike is the clause's answer, not a defect: nothing built, a plan** (ADR 7302). §10.7.4's
  NOTE 1 says a filling region intersects "every pixel through which its boundary passes, even if
  the interior of the filling region is empty". So painting along a zero-width spike is what the
  clause asks. The divergence runs the other way: `aliased::cancelled` drops exactly retraced edges,
  under ADR 2330 §4's departure, and that departure's reason (the cost of recognising a retrace) does
  not reach a whole-pixel converter. Exact collinear cancellation was built and priced (+0.4% of
  instructions per aliased draw, identical pixels on the probe page), then taken back because it moves
  away from the clause. The plan, which reaches §10.7.4's row (not this round's), is in ADR 7302.
- Teaching: `how-a-form-field-is-filled.md` Stage 6 and the whole walk were read whole against
  `writing.rs` and stamped. Nothing in them changed.
- Ledger: §12.5.2 `departed` → `departed` (note; three tests; `pdf-transform/src/attachments.rs`).
  No question was filed. Owner audit files: none edited.

**Gates.** The round's gate script on the final code (stamps equal, 5adfbd4b1e4810f7): fmt 0, clippy 0,
bins 0, windows 0, doc 0, model_corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0; nextest 100
(9084 run, 9083 passed, 85 skipped; audit-diff: failed 1, expected 0). The one failure is `viewer-gtk`'s
`a_form_s_calculations_through_the_worker_are_the_in_process_ones`, which waited 122 s and never heard
the total. This round does not reach scripts or GTK. The test passed in the first run, and three of
three alone. Conformance 100: the placeholder Gates paragraph, and ADR 7302's status, `proposed`
without a question, now `deferred`. Rerun alone on these figures, it exited 0.
