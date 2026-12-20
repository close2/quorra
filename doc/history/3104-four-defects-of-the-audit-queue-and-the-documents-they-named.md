# 3104 — Four defects of the audit queue, and the documents they named

2026-12-20, `pdf-viewer-lane5`, branch `round-3104` on `main` `82cab6873`. ADRs 9030 to 9033 (9034 to
9037 unused); no question. Lane 5, the audit queue from the back: Q087.

- **2313-S10, held for UTF-16BE and UTF-8 text** (PDFDocEncoding's byte 0 already reads as U+FFFD):
  `copy_out` and `copy_name_out` write U+0000 as U+001A SUBSTITUTE, one byte for one, so `strlen + 1
  == needed` and every byte offset the header hands out still holds; the header's new TEXT paragraph
  says so (ADR 9030). Test `viewer-ffi`'s `text_with_a_nul`, red before (`strlen` 1, `needed` 88).
- **2313-S08, held for a palette only**: hayro checks a codestream's component count against the
  colour space except where a `pclr` box is stated. The budget is priced by the larger of colour plus
  alpha and `SIZ`'s `Csiz` (ADR 9031). Test `hostile_codecs`' palette over 64 components, which before
  decoded all 64 planes.
- **2317-C05**: the compose watcher hears the drawing's end from a drop guard, so a panic reaches the
  join (ADR 9032). **2317-C06**: each of the pipeline's producer, lex and piece tasks holds an
  `Unwinding` guard that sends `Event::Panicked` while it unwinds (ADR 9033); the review's open
  question, the lexes' and pieces' spawns, had the same shape and is answered. Each test waited its
  thirty-second guard out with the guard's send removed.
- **2312-A05**: `pdf-syntax`'s crate comment names its writers. **A06**: the two crate-map
  sentences are true (`memmap2`; `decoded` for `looked at`). **A09**: `tools/god-census.py` keys a
  type by its defining file; a `--self-test` and `conformance`'s `god_census` hold it. **A14**:
  `pdf-font`'s two memos carry a measured build and recall each; `cached_image` the cache's argument.
- **A13 in part**: `pdf-syntax`'s row 2 543 → 572 characters, its detail moved to the crate comment's
  `Where things are`. The other long rows each move into a crate comment another lane owns today.
- **Left**: A04 (`pdf-render`'s one public surface), A13's remaining rows, and renaming the generic
  `Walk`s A09 names.
- **Teaching**: re-read whole and stamped — the page walk's whole walk and Stage 3, the form walk's
  whole walk, the text walk's whole walk, Stage 3 and Stage 5; Stage 5 now says the copy's readback
  writes U+0000 as U+001A. **Ledger**: no row moves.

**Gates.** `final.sh` over the seven library crates this round edits and every reverse dependency
of `pdf-sandbox` (40 crates; `conformance` is its own stage), on the final source, both stamps equal: fmt 0, clippy 0, bins 0, Windows
lint 0, nextest 0 (11 503 of 11 503, 92 skipped), rustdoc 0, conformance 0 without `records` (563 of
563), `pdf-model`'s corpus 0 (974 documents), raster_golden 0 and drawn_while_read 0 under the gates
profile, fuzz 0, audit difference 0 (`expected-failures-current.json` names none of these crates and
stays as it is). Then `records` alone, on this paragraph: exit 0.
