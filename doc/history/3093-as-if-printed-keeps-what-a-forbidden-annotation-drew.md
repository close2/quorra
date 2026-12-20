# 3093 — `as-if-printed` keeps what a forbidden annotation drew

2026-12-20, `pdf-viewer-lane4`, `round-3093` stacked on `round-3088` (e726638b6), a normal round (lane 4). ADR 8942.

- **The choice.** `doc/todo/72` section 2 has no `not-built-yet` site left at any target over pdf.js, `doc/corpora` or
  the veraPDF corpus; what it ranks is `the-fence` (an argued amendment each) and `not-this-target`. Section 3's first
  owed item was buildable from the clauses and ADR 1942's rule alone: `as-if-printed` discarded the four
  forbidden-annotation rows, losing marks a print carries, where `preserve` keeps the producer's appearance where
  §12.5.5 had it. No owner's question was needed.
- **Built (ADR 8942).** `on-failure = "discard"` (or `try = ["preserve:append", "discard"]`) at the four rows, per
  annotation, ADR 2536's construction: an annotation whose marks no page can carry (no producer's appearance stream, no
  rectangle, no page boxes, a tagged document without `tagging-of-preserved-marks`) goes with them, named on its report
  line (`RemovedAnnotation::marks_not_kept`, JSON `marks_not_kept`) and in `xmpMM:History`; the rest keep theirs. The
  row grants `forbidden-annotation`, so section 6.3.3's appearance row for the same annotation is answered by the same
  removal, as under `discard`. `append-statement` after the step stays refused. `as-if-printed` now answers the four
  rows so; `as-shown` keeps `stop`.
- **Tests** (`tests/archive/marks_no_page_carries.rs`, 5): both forms at 2b and 4, `stop` unchanged, `as-if-printed`
  at 2b and 4, its tagged document, `append-statement` refused. veraPDF 1.30.3 passes all seven fixture outputs.
  `tagging_of_preserved_marks.rs`'s profile test is renamed for what `as-if-printed` now does.
- **Corpus.** `archive_corpus` (gates worker and test binary rebuilt before each arm): both sweeps' lines equal
  before and after, no verdict moved under either profile. CLI under `as-if-printed --to 2b` over veraPDF's five
  §6.3.1 witnesses (`6-3-1-t01-fail-a` … `-e`: RichMedia, 3D, Sound, Screen, Movie): each converts with its marks put
  back on page 1, and veraPDF passes each.
- `doc/todo/72` section 3, `doc/pdf-a-mitigations.md`'s two annotation entries, both profiles' comments and
  `SECOND_STEP_UNBUILT` say what is.
- Ledger: no row changed (§12.5.5 and §14.8.2.2 are `implemented`; ISO 19005 rows are not in it). Teaching:
  `how-a-document-becomes-pdfa.md` The whole walk and Stages 1–5 re-read whole and stamped; Stage 1's `authorised`
  sentence and Stage 3's item 4 gained the step, the rest stood.
- Left: whether `as-if-printed` takes `tagging-of-preserved-marks` at 2b and 4; the text report's "drew marks the
  page no longer carries" also counts marks a `preserve` relocated.

**Gates.** Before the run: fmt 0, clippy `pdf-archive-convert` 0, doc 0, teaching stamp check 0. `final.sh` on the final
source, at `round-3088` e726638b6 (stamps equal at start and end): fmt 0, clippy 0, bins 0, windows 0, doc 0,
conformance 0 (`records` left out), fuzz 0; nextest 100 (3751 passed, 11 failed, 45 skipped), audit-diff exit 0 with 11
new against an empty manifest: all 11 are `viewer-device` renderer tests whose hardware section refused on the shared
card's hung marker (`gpu_lock.rs`), none in a crate this round touched; the manifest is unchanged. After this paragraph
was written, `cargo nextest run -p conformance --test records` was run alone: 0 (3 passed).
