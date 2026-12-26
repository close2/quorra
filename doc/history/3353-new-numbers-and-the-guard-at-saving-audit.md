# 3353 — New numbers, and the guard at saving

2026-12-26, `pdf-viewer-audit3353` at `fb116d3bf`. A read-only audit; no code changed.

- **Subject.** Round 3351 whole: the number of a new object, the guard every save answers to, marks on added pages, what a copy leaves
  out, and the table of saves (ADRs 10334 to 10338).
- **Result.** [Review 3353](../reviews/3353-new-numbers-and-the-guard-at-saving-audit.md), `3353-C01` to `C08`: 0 high, 4 medium, 4 low.
- **C01.** An entry that names an object which is itself a reference is followed by the readers and not by the writers, so a save drops the
  producer's annotations, fields or names from it.
- **C02.** An update's own cross-reference stream can take a number in use, in a file with very high numbers. New in this commit.
- **C03.** The guard refuses a save that a whole copy could make, and offers no copy.
- **C04.** A page an import adds leaves the PDF/UA claim standing though nothing tags its content. The draft's own doubt, a mark on such
  a page, is decided: there the claim is taken out and said.
- **C05 to C08.** A foreign `/StructParent`, a bound a long file escapes, a guard that says more than it asks, and four rows of a test.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Four fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
