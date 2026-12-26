# 3361 — A value put back where it stands

2026-12-26, `pdf-viewer-audit3361` at `7809b31fc`. A read-only audit; no code changed.

- **Subject.** Round 3358 whole: a writer puts a value back at the object that holds it, whatever chain of references names it (ADRs 10362 to 10366).
- **Result.** [Review 3361](../reviews/3361-a-value-put-back-where-it-stands-audit.md), `3361-C01` to `C04`: 0 high, 2 medium, 2 low.
- **The feared fault is not there.** In a file without such chains the name of an object and its place are one, so no set misses what another
  filled. No redaction finds less, and no healthy save loses its PDF/UA claim.
- **C01.** Taking a file out frees it although a formula's `/AF`, a page's, or a second key of the tree still names it. Half the
  documents of the pdf.js corpus with embedded files have that shape. Older than the commit.
- **C02.** The window cannot take out a file whose key is in UTF-16BE, although it lists it. Older than the commit.
- **C03.** Two files under one key make the new guard refuse every save. New in the commit.
- **C04.** Two comparisons still take the reference as written; only a file with a chain loses by them.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Two fix groups; the second follows the first, since both touch `view/writing.rs`.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
