# 9677 — Whether a page drew is asked in one place, and a page left out of the spool sends nothing

Status: accepted. Review 3170 finding C07. Extends ADR 8269 to the press's route; follows ADRs 9142 and 9206.

## Context

A drawn sheet carries its marks in one of three forms: the screen's raster, a raster in the press's inks (ADR 9142), or
the press's components converted on the page's own thread, which is what a page with ISO 32000-2 §10.5's transfer
functions comes back as (ADR 9206). The press's route decided whether a page had drawn by looking for the first two. A
page of the third kind had drawn, and the job stopped on it, saying that it had not.

The spool had the opposite fault. A page it could not hold was noted, and the job went on without it, which is the
printout ADR 8269 refuses.

## Decision

1. `PrintedSheet::drew` answers whether a page has marks to print, by naming every field of the sheet. A fourth form does
   not compile until it has said which side it is on.
2. A page the spool cannot take ends the job. `SpoolingJob::left_out` holds the reason, no further page is asked for, and
   the last word is "nothing was sent to *queue*: *reason*".

## Consequences

One undrawable or unspoolable page prints nothing on either route, and the reason names it, so the person can print
around it with the ranges.
