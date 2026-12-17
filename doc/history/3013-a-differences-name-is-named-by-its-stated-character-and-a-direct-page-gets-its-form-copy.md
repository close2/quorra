# 3013 — A /Differences name is named by its stated character, and a direct page gets its form copy

2026-12-17, `pdf-viewer-lane4`, `round-3013` (`main` at 2b38ace69), a normal round (lane 4). ADRs
8309, 8310.

- **ADR 8309, item 8.** `fonts/non-symbolic-truetype-differences-are-listed-names` was not fenced: the
  restated `cmap` (ADR 2520) already answered it by copying the program. ADR 1942's names now come
  first (`OrStated`). A `/Differences` name outside the Adobe Glyph List is replaced at its code,
  shown or not, by the list's own name for the one character the `/ToUnicode` states (§9.10.3). That
  name takes §9.6.5.4's glyph-name route to the glyph this reader drew. The proof reloads the font:
  every shown and renamed code keeps its glyph by the route, and the written array passes the
  validator's own predicate. If any condition fails, the names refuse and the restatement is tried.
  Where both refuse, the names' sentence stands (ADR 2590). The row moved from `truetype_cmap::ANSWERED`
  to `STANDARD_ROUTE_ROWS`, so a font answered by names is not also copied. Tests: three codes
  (one unshown) renamed `A B C` with glyphs and program unchanged; U+E000 (no listed name) goes to
  the restatement. The byte-budget test now reads its sentence at `need-the-unicode-cmap`, the row
  only the restatement answers.
- **ADR 8310, item 5.** The copy per page already existed for a page naming its resources as an
  object (ADR 2523; the todo was stale). Now a page writing its resources in its own dictionary is
  given the copy too. `Edit::Retarget` carries a `Place`, the page's own `/XObject` table names the
  copy, and the copy states the object `share` wrote for that dictionary. Equal dictionaries share
  one copy. A dictionary inherited from the page tree keeps the refusal. Bounds unchanged
  (256 copies, 32 MiB). Test: three pages drawn before and after at 2b and 4, mark for mark.
- **veraPDF** passes the three fixture outputs (2b, 2b, 4).
- **Census** (`archive_corpus`, binaries at `main` and changed): pdf.js and `doc/corpora` under both
  shipped profiles, and the veraPDF corpus. Counts are identical, so 0 documents move. Only the
  standard-route refusal's sentence changed (2 lines). No document is refused at either site
  before or after.
- Ledger §9.6.5.4 and §7.8.3: two tests and one sentence each, implemented → implemented. Teaching:
  pdfa *The whole walk*, *Stage 1*, *2*, *3*, *5* re-read whole, no correction, stamped. Audit
  files: none. `doc/todo/72` items 5 and 8, `pdfa-remedies.md`, `pdfa-blocking-issues.md` updated.
- Left, in order: a form reached from pages inheriting differing dictionaries from the page tree.
  A non-symbolic font whose unlisted name has no single listed stated character, where the
  restatement also refuses.

**Gates.** `final.sh` (stamp 678966154e0d39df, equal at start and end): fmt, clippy, bins, windows,
nextest (3 627 passed), audit-diff (failed 0, expected 0), doc, gates bins, archive_corpus: each 0.
Conformance was 100, 558 of 559, failing only on this paragraph while it was pending. It was rerun
alone after this paragraph was written: see the round's report.
