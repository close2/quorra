# 9467 — The revision walk and the section listing count from the header the open used

Status: accepted. Session 3158. Answers review 2326's F12. Clauses: ISO 32000-2 §7.5.2 (NOTE 1),
§7.5.6. Builds on ADR 2960.

## Context

`read` looks for the header in the first kilobyte, reads the chain from byte zero where there is
none, and only where that fails looks further in (ADR 2960). `walk_revisions` and `sections` took the
first kilobyte's header or byte zero, so a file with more junk than the window before its header
opened through the far header while its revisions and sections were found nowhere:
`Document::version` and `each_revision` saw no revision, and a validator saw no section.

## Decision

One function, `chain_origin`, answers the origin both walks use, by `read`'s own order: the window's
header; else byte zero where the chain read from there is not empty; else the first header past the
window. `Document::offset_origin` was not used, because a table rebuilt by scanning states zero there
while its chain, where one reads, is counted from the header.

Test: `reader_review_2326.rs::the_revision_walk_counts_from_the_header_the_open_used`.

## Cost

Only a file with no header in the window pays a second read of its chain from byte zero, on two walks
a caller asks for; nothing on the opening path changes.
