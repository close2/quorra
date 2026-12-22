# 3219 — The converter's newest rounds read as changes, and the archive writer around them

2026-12-22, `pdf-viewer-audit3219`, `round-3219`. Read-only. No ADR and no owner question (Q2720 unused).

- **Subject.** Rounds 3191 (`8ddb107bf`) and 3193 (`6b5a2e2a1`), and the parts of `pdf-archive-convert` no review since
  December names.
- **Result.** `doc/reviews/3219-the-converter-s-newest-rounds-read-as-changes-audit.md` and its `findings.json`:
  eighteen findings, two high, fourteen medium, two low, in six fix groups that share no file.
- **Round 3193.** Its verdict was given first: no high finding in what it changed.
- **The two high ones.** A form's stale appearance is archived where the window shows the field's value (C01). Past
  the bound on printed findings, each metadata stream costs walks of the whole file's packets (C02).
- **What the output's own check cannot see** is where the rest are: other glyphs at equal widths (C03), a highlight
  over its text on an imported page (C09), a second button given the first one's actions (C14), a rebuilt page without
  its inherited fonts (C16), a photographed page's tags kept with no loss named (C18).
- **How it was read.** Five delegated sweeps read whole files and named candidates; every one filed was read again in
  the code and against its clause, and what did not stand is listed in the review.
- **Tried and dropped.** A direct membership dictionary on an imported page, which is 3194-O03, and the subjects under
  the review's "Weighed and not filed".

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
