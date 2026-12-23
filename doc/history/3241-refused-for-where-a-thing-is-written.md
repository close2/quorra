# 3241 — A conversion is not refused for where a thing is written

2026-12-23, `pdf-viewer-lane5`, `round-3241` at `4ca297248`. ADRs 9853 to 9858. Findings 3239-M16, M22, M23, 3242-C02, 3245-C01, 3233-S01.

- **Written inside its parent (M16).** What a repair finds by number is given one first: annotations, fields, outline items, chained
  actions, structure elements, fonts, graphics states, halftones, file specifications, property lists, inherited resources. An encrypted
  or rebuilt source keeps its damage, its encryption and its signatures in the report (ADR 9853).
- **Default colour spaces (C02).** Pages that inherit a direct dictionary name one object. A form an inherited dictionary names was
  left to a second conversion of the output; the first writes its default now.
- **A history that takes no entry (M16, S01).** The entry goes into a fresh packet; an empty history is replaced at no loss (ADR 9854).
- **One editor (M16).** Seven repairs of content streams follow one another. What is not wanted is not written or named (ADR 9855).
- **Text before a photograph (C01).** A page whose inline image a rewrite answers keeps its text at the two profiles that photograph.
- **Past 4096 places (M16).** They are answered in rounds. A place left for a later round was counted twice; it is counted once (ADR 9856).
- **Zero bytes and other undefined ones (M22, A2691)**, and values that are no date or no string, no longer stop a profile that states its losses (ADR 9857).
- **PostScript and OPI (M23)** go at the loss `postscript-for-print` (ADR 9858).
- **Red without the fix.** Twenty-three changes were undone in five builds; every new test failed in the build that undid its fix, and
  the one guard with no fix of its own (what `refuse-any-loss` keeps refusing) failed when it was let go.
- **The corpora.** `archive_corpus` against the base: no profile it walks loses a conversion. `state-every-loss` gains 7 outputs of pdf.js and 14 of the
  other corpora, `as-shown` 2, `no-data-loss` 1. A person who authorises nothing is refused 7 more test files, for `postscript-for-print`.
- **What `postscript-for-print` moves.** Of the 20 files that state one, `refuse-any-loss` now refuses 14 at 2b and 7 at part 4 and
  `only-metadata-loss` 15 and 7. `UMURF-Issue04_2007`, `issue9940` and the Isartor and veraPDF test files are those; every other profile
  converts what it converted. One statement page is added under `no-data-loss` (11 outputs) and `state-every-loss` (17); `027613` gains
  the seven pages of a statement the base could not compose.
- **Every refused row again.** Of 18477 rows of the base's sweep (each it refused, one in eight it wrote; eight profiles, 2b and 4) 90 are
  now written and 5 no longer are, all 5 for `postscript-for-print`.
- **Cost.** Instructions for a source with no such dictionary, base and now: 608.9 M and 609.6 M; 1053.9 M and 1054.7 M; 251.3 M and 252.1 M.
- **Left.** A configuration inside an `/OCProperties` `/Configs` array that is an object of its own is still refused. A statement past 32 objects
  or 16 pages is still not composed. A History that says something in no sequence
  keeps ADR 9818's answer.

**Gates.** One stamp before and after. fmt, clippy (the converter, the validator and every crate that depends on them), the Windows lint, rustdoc and the fuzz
targets exit 0. Nextest over the same crates: 6058 passed, 52 skipped, exit 0. Conformance: 590 of 591, exit 100: the stages of four other
walks were stale before this round; the six of `how-a-document-becomes-pdfa.md` were read whole, corrected and stamped. `archive_corpus` and
both `pdf_ua_claim` walks exit 0; the base has no log of the one in `pdf-transform` to compare.
