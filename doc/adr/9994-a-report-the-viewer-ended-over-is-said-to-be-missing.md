# 9994 — A report the viewer ended over is said to be missing

Status: accepted. Session 3278. Review 3276 finding C03. Amends ADR 9942 point 3. Clauses: ISO 32000-2 §12.8.3.4.5. Code:
`kept_edits::REPORT_UNANSWERED`, `KeptEdits::worker_died`, `viewer_host::report::Due`.

## Context

`Command::Report` has every signature verified. A document whose signatures end the viewer ends it there, before the answer. The new
worker was told that the report had been said, so the person saw a signed document and no word on its signatures.

A worker that died before its document opened had the same effect: nothing had been asked, and the next worker was told it had been.

## Decision

1. **Where the viewer ended with a report unanswered, the window says that it was not finished**, and that the document says nothing
   about its signatures.
2. **It is not asked for again.** The same bytes would end the next viewer in the same place, and a second death gives the edits up.
3. **Only a report that was asked for counts as asked for.** A worker that ended before the document opened, or before page one was on
   the screen, leaves both the opening sequence and the report owed.

## Consequences

A viewer that ended for another reason while a report was out leaves a report unsaid that would have worked. The sentence tells the
person, and opening the document again asks for it.
