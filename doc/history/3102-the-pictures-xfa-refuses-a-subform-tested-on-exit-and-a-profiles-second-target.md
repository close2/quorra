# 3102 — The pictures XFA refuses, a subform tested on exit, and a profile's second target

2026-12-20, `pdf-viewer-lane5`, branch `round-3102` on `main` `5ce637868`. ADRs 9014, 9015 and 9016
(9017 to 9021 unused); no question. Lane 5, the audit queue's Q088 from the back.

- **2318-X17 and X18, the picture reader** (ADRs 9014, 9015): a clause closes at the first `}`
  outside quotes (page 1157); `*`, `+` and a literal space read page 1152's break spaces, not
  `char::is_whitespace`; page 1181's three number-picture requirements and page 1171's adjacent
  one-letter date symbols are refused by name; a month beside a day of the year must be its month.
  X17 (b) is a contradiction in the text: page 1177 gives `Z` "a single digit or a space", page 1179 says
  `Z` and `z` differ only in output, so `Z` keeps reading a digit, a space or nothing, as a choice.
- **2318-X15, Rule 1** (page 405): a subform's or exclusion group's script test no longer runs at
  the entry inside it; the kept `Validity` holds it awaiting the focus leaving, and the move out runs
  it just before that container's `exit`, innermost first (page 382, page 406's EXAMPLE 10.17). The
  module comment cites Rule 1. `cascade`'s entry test no longer expects `Inner` at the entry.
- **2318-X06, partly**: page 189's "descendants of the data group are never bound to form nodes which
  are not descendants of the subform" rules out the audit's own witness (a member's group below
  another group); a test pins that. Left: a member matched only through its contents, which needs a
  trial merge per member that the task loop cannot run inside `chosen`.
- **2320-L10**: tests for both mitigation sites (`SetOCGState` discarded at 2b and 4 under the
  interactive loss, kept at 4e; an incomplete `/CharSet` and `/CIDSet` removed), and the
  `associated-file-media-type` entry's status line corrected to the built `supply`.
- **2320-L12**: stale — `253691598` (ADR 2541, ADR 8533) already resolves the default per stream.
- **2320-L13** (ADR 9016, amending ADR 2498's R06b): `[profile] or-else-to` names the second
  target; the CLI reads it as it reads the flag, the flag outranking it. Left: the window.
- **XFA census** (`xfa_page_one_census`, debug build, 4 387 inputs) before and after: identical, 7
  documents with `/NeedsRendering`, 4 generated whole. No archive verdict can change, so no archive
  corpus walk. **Ledger**: no row moves (K, K.1, K.2 implemented; 0 `unreviewed` before and after).
- **Teaching**: the PDF/A walk's whole walk and stages 1 and 5 re-read whole; stage 1 names
  `[profile] or-else-to` (ADR 9016), stage 5 says a profile's key asks what the flag asks; the whole
  walk unchanged; all three stamped.

**Gates.** `final.sh` on the final source over the five edited crates and every reverse dependency
(34 crates): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10 082 of 10 082; audit-diff failed
0, expected 0), rustdoc 0, conformance 0 without `records` (562 of 562), `pdf-model`'s corpus 0,
raster_golden 0 and drawn_while_read 0 under `--profile gates`, fuzz 0; the two stamps are equal.
Then `records` alone, on this paragraph: exit 0.
