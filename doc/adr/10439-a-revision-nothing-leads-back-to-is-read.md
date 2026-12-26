# 10439 — A revision nothing leads back to is read

Status: accepted. Session 3378. Finding 3375-C11. Clauses: ISO 32000-2 §7.5.5, §7.5.6. Extends ADR 10384.

## Context

A certification that a later update took out is looked for in the earlier revisions, and those were the ones the `/Prev` chain leads
to. An update whose table lists every object and whose trailer leaves out `/Prev` has none, so a certified document read as one
nobody signed. The signed bytes were all still in the file.

## Decision

1. The report on signatures reads the file's end-of-file markers. Each that follows a `startxref` whose offset holds a section, and
   whose section the chain does not come to, ends a revision, which is opened as it stood and asked like any other.
2. A marker whose offset is no section of this file is another file's, embedded, or a linearised file's first, and is passed over.
3. A revision that opens only by a scan is passed over too: no comparison starts from one (`NotComparable::RecoveredByScan`).
4. At most 4096 markers are kept and 64 such revisions opened. Past either the report says that a signature may be missing.

## Consequences

The report reads the whole file once more. It is asked for by a person or after the page is shown, never on the launch path. One
look is a search for a byte; it has not been measured on a large file.

Test: `notes::tests::a_certification_an_update_took_out_is_still_reported_and_ranked`.
