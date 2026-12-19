# 3074 — Seven phases of the preparations are structs, and each arm runs its own worker

2026-12-19, `pdf-viewer-lane3`, branch `round-3074` on `main` `5fd6d845a` (3072's merge; begun on
`0a4cf12d6`, carried over 3070's and 3072's). ADR 8789 (8790 to 8796 unused); no question. Lane 3.
3072's rename of the flag method and its walk sentences merged by hand; walk restamped after.

- **`prepare.rs::of`, seven more phases** (ADR 8789): `Destinations` (`replaced`, `restated`,
  `intent`, `supplied`, `assumed_press`), `Surveyed`, `Definitions`, `ColourDefaults`,
  `StreamRepairs`, `InlineRepairs` and `PacketEdits`, each a struct with an `of` that
  `Prepared::of` calls in order, destructured once no later phase reads it whole. `Prepared::of`
  goes from 1 582 lines to 1 208 and keeps its `too_many_lines` expectation, the preparations after
  the packet editors still reading each other in long chains. The hexadecimal repair moved after
  the colour defaults: it reads the document and the survey and takes no `Spare`. `Surveyed` keeps
  a `struct_excessive_bools` expectation with `Authorisations`'s reason.
- **Proved**: `quorra-transform archive` from `main`'s `prepare.rs` and from the change after the
  third, sixth and seventh cut, over the 38 pdf.js files to 2b and 4 and the veraPDF corpus's
  `PDF_A-2b` (986) and `PDF_A-4` (487) directories to their targets: 1 549 conversions, 1 165
  written and 384 refused with exit 4 in every arm; all 2 714 outputs and messages identical once
  dates and identifiers are masked, the 74 raw differences the same 74 as two runs of one build.
  Callgrind of `convert` in process, five runs an arm: median 651 325 362 to 651 384 610 after the
  third cut (+0.009%, spread 0.0095%), 651 361 167 to 651 371 269 after the seventh (+0.002%,
  spread 0.018%). Rerun after the rebase, `main` `5fd6d845a` against the change: 2 714 identical.
- **Trap, in the proof rather than the code**: the conversion runs in `quorra-transform-worker`,
  which the command finds beside itself. Two arms copied into one directory beside one worker
  compare that worker with itself, and 3071's script did so. Each arm here ran from a directory of
  its own, and 3071's cut was rerun so (`c52a84aea`'s `prepare.rs` against `main`'s, 38 files to 2b
  and 4): 130 of 130 identical, so its result stands.
- **Found, not changed**: `assumed_press` is always `Some`, so `cmyk_by_supply`'s
  `plan.profile.is_some() || assumed_press.is_some()` is always true (ADR 8789).
- **Ledger**: no row moves; the 14 rows naming `prepare.rs` cite the file. **Teaching**: the PDF/A
  walk's whole walk and stages 2, 3 and 5 re-read whole; stage 2's step 3 names the phases and its
  note ADR 8789; the rest unchanged; stamped.

**Gates.** `final.sh` on the rebased source over `pdf-archive-convert` and its 14 reverse
dependencies: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (3 738 of 3 738; audit-diff 0,
failed 0, expected 0), rustdoc 0, fuzz 0, conformance 100 (this paragraph's placeholder alone; 562
of 563); the two stamps are equal. Then conformance alone, rerun on this paragraph: exit 0 (563 of 563).
