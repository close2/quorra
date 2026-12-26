# 3362 — What may change after a signature, read as somebody who hides a change

2026-12-26, `pdf-viewer-audit3362`, `round-3362` at `6d87f11da`. A read-only audit; no code changed.

- **Subject.** Round 3357 (`6d87f11da`), with ADRs 10356 to 10360, and the files of the comparison that review 3356 had not read.
- **Result.** [Review 3362](../reviews/3362-what-may-change-after-a-signature-audit.md), `3362-C01` to `C16`: 3 high, 9 medium, 4 low.
- **C01, high.** A catalog written in the trailer replaces the document's, and a date in the same trailer takes its place in the report.
- **C02, high.** A page written in `/Kids` itself is dropped by the comparison and shown by the reader.
- **C03, high.** A widget that only a page names is "a signature applied" with any look, and no window lists that signature.
- **C04 to C07.** More than signing told as signing; an added page that is not its template's; a changed field told as an annotation; a widget
  taken off its page.
- **C08 to C11.** Revocation lists: a forged one is still reported, a genuine one can be lost, copies of a certificate multiply the work.
- **C15, C16.** A lock does not see its page leave under a new catalog; a certification taken out of the form leaves the report.
- **C12 to C14.** Low.
- **One rule.** The review proposes one for the mending round: what the comparison cannot place is reported.
- **Held.** The mends of ADRs 10356 to 10358 for the cases they name, the carve-out of Table 257, and what an update is written in.
- **Counted.** 1318 signed files, opened with an independent reader: none has a catalog in its trailer or a page in `/Kids` itself, one has
  templates, three show a signature their form does not name.
- **Question.** None.
- **Not covered.** What the review lists as not read.
- Four fix groups; no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
