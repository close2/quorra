# 9402 — An untagged page's drawn text reads the document's threads once and finds its artifacts by search

Status: accepted. Answers review 2388's Y04.

## Context

ADR 3993 made the accessibility tree compute an untagged page's drawn text at every tree build, and
a window rebuilds the tree at every page turn once its bridge is up. Two costs rode on each build:
`Articles::read` walked every thread and bead of the document — and was walked fresh by a thread
followed and by `Query::Articles` too — and each glyph scanned every declared artifact, glyphs times
artifacts per page.

## Decision

1. `Open::articles` reads §12.4.3's threads at their first use and holds them in a `OnceLock`, as the
   outline and the page indices are held (ADR 1543): a function of the file alone, read again only
   where the document is replaced after a credential.
2. The page's declared artifact ranges are sorted once per build, with a running end, and each glyph
   is found among them by a binary search: covered exactly where some range starting at or before it
   ends after it, which is the scan's answer.

## Consequences

The answer is unchanged; the build costs a sort of the page's artifacts instead of their product with
its glyphs. Not measured on `turn_path`: no corpus row is a threaded untagged document, and the cost
removed is stated by its complexity rather than a clock.
