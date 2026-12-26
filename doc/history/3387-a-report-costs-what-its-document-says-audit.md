# 3387 — A report costs what its document says, read by somebody who did not write it

2026-12-26, `pdf-viewer-audit3387`, `round-3387` at `12f655c89`. A read-only audit; no code changed.

- **Subject.** Round 3383's first commit (`12f655c89`), ADRs 10466 to 10468, which answer 3382-C01, C02 and C07.
- **Result.** [Review 3387](../reviews/3387-a-report-costs-what-its-document-says-audit.md), `3387-C01` to `C06`: 0 high, 2 medium, 4 low.
- **C01.** An update that takes a certification out need not write the catalog, and then shows none of the signs.
- **C02.** Shared values and options are still read once for each field, and the new tests do not count it.
- **C03, C05.** A signed document is not always looked through; one function still ends a revision at `%%EOF`.
- **C04.** `quorra`'s title speaks of signatures in a file nobody signed.
- **C06.** A check box that takes its value from the field above is no longer asked.
- **Held.** An unsigned file's report reads nothing that grows with the file on the thread that draws; a late report is dropped or said once;
  no honest file is accused; the lint mends change nothing.
- **Gating.** It may be gated as it stands; C01 is worth taking with it.
- **Question.** None; Q2883 was not used.
- **Not covered.** What the review lists as not read. The draft had no notes file, so its doubts were taken from the ADRs.
- Three fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
