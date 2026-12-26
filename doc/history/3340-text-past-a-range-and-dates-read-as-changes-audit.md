# 3340 — Text past a range's bound, and the dates of kept files, read as changes

2026-12-26, `pdf-viewer-audit3340`, `round-3340` at `681b5c3f7`. A read-only audit; no code changed.

- **Subject.** Round 3328, ADRs 10218 to 10225, and where it meets the other commits of trains W and X.
- **Result.** [Review 3340](../reviews/3340-text-past-a-range-and-dates-read-as-changes-audit.md), `3340-C01` to `C07`: 1 high, 3 medium, 3 low.
- **C01, high.** At PDF/A-4 a map with an identity range is cut at code 0x00FF, and the text past it is lost with nothing said.
- **C02.** At Levels U and A a character this reader has is written as U+FFFD; the other way is not offered.
- **C03.** The archive says the source states no date where it states one this reader cannot take.
- **C04.** The file inside an envelope has no modification date.
- **C05 to C07.** A lost glyph under a space is unsaid; a report line names the wrong map; an example does not show its rule.
- **Held.** The order and bounds of the count, the checker, the account of refused glyphs, the confined route of the date.
- **Question.** [Q2839](../questions/Q2839-may-an-archive-state-a-character-this-reader-counted-on-to.md).
- **Not covered.** What the review lists as not read.
- Three fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
