# 3288 — A page found from notes, and the draft of round 3286, read as changes

2026-12-24, worked in `pdf-viewer-audit3288`, `round-3288` at `a5d89a94e`. A read-only audit; no code changed.

- **Subject.** Round 3275 (ADRs 9985 to 9988) and round 3286's ungated draft (ADRs 10034 to 10041), which round 3287 builds.
- **Result.** [Review 3288](../reviews/3288-a-page-found-from-notes-read-as-changes-audit.md), `3288-C01` to `C05`: 2 high, 2 medium, 1 low.
- **The first to fix.** Two threads that look for pages at once can file the notes of the page tree against the wrong entries. Every later
  lookup past that place then answers another page, on a valid file and without a word. One thread alone holds.
- **The second.** A signed revision of a document with a password opens as the current file, editable, under the title of the signed one.
  It is older than the draft, which mends the same loss at another question.
- **Also found.** Pages that share a sheet are shrunk while the report says they print at actual size; a document a link opens is not
  asked about its requirements; a bound on the header search is told to nobody.
- **Question.** None.
- **Not covered.** The parts of large files the review names, and whether each ledger row's status still holds.
- Four fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate to judge. No gate ran (0 of 0).
