# 3398 — What a redaction leaves

2026-12-27, `pdf-viewer-audit3398`, `round-3398` at `b16ff4e67`. A read-only audit; no code changed.

- **Subject.** Round 3380 (`b16ff4e67`), with ADRs 10450 to 10456.
- **Result.** [Review 3398](../reviews/3398-what-a-redaction-leaves-audit.md), `3398-C01` to `C10`: 3 high, 5 medium, 2 low. The
  patch should not be gated before C01 to C04 are mended.
- **C01.** A form cut on the page and also held by a clear tiling cell or a Type 3 font stays whole and is no longer named.
- **C02.** A kept placement at alpha 0, in a hidden group or in a mask's own group counts as shown, so the original is unsaid.
- **C03.** The same where a later mark covers the kept placement: marked samples can stay in the file without a word.
- **C04.** Two placements cut differently draw a warning that the marked samples stayed. They went.
- **C05, C06.** What was marked stays unsaid in a copy nobody sees, and in a form with a hidden section of its own.
- **C07, C08.** Hashing and decoding per placement, and measuring a glyph per line width, are charged to no bound.
- **C09, C10.** Array readers written twice and half tested, and a structure tree brought in by a link's /SD.
- **Held.** The cuts themselves, the masks, the thumbnail, earlier revisions, other pages, and the refusal of a cell needing a copy.
- **Question.** None.
- **Not covered.** What the review lists as not read; the ledger's quotations among it.
- Three fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
