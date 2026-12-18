# 8573 — Annex F's parameter dictionary stays declined, because what it removes from page one is one object

Session 3046. Status: **accepted; measured and declined**. Row: §6.3.2.1 (`implemented`, its note
pointed here). Context: ADR 1225 (the recommendation declined and priced), ADR 1622 (a declined
`should` departs from nothing), ADRs 7485 and 7486 (the cross-reference index that reads one record a
lookup, and the launch bands it moved), `doc/todo/42` item 7.

## The question

`doc/todo/42` item 7 keeps two parts of Annex F that need no hint table, gated on Table F.1's `L`
test: `/N` and `/O` in place of the page-tree walk, and a lazy `/Prev` chain. It asks that whoever
takes it run the census first, because ADR 1225's figures were taken before ADR 7485 changed what an
open reads.

## What the census prints now

`linearised_census` over `doc/corpora`, `doc/pdf.js/test/pdfs` and `doc/specs`, built `--release`
from `main` `fa082cc3e`; the cold run (`LINEARISED_CENSUS_COLD`, quickest of seven opens of a copy
whose pages were dropped) at a load average of 27.6:

| | ADR 1225 | now |
|---|---|---|
| documents, stating `/Linearized` in F.3.3's window | 1507, 355 | 1591, 408 |
| of the measured, failing Table F.1's `L` test | 80 of 343 | 82 of 398 |
| the rest, reading more than `E` before page one | 227 of 263 | 241 of 316 |
| bytes before page one against `E`, that population | 19.2 MB, 17.4 MB | 21.5 MB, 37.1 MB |
| resolving an object at or beyond `E` | 256 of 263 | 308 of 316 |
| reading a second cross-reference section | 326 of 343 | 379 of 398 |

The shape ADR 1225 found holds: the page-one walk still leaves the first-page region, and the open
still follows `/Prev` to the main table. What the walk does there is small: it resolves two to four
objects, and **297 of the 398 resolve exactly one at or beyond `E`** — the page tree node §F.3.10
puts in part 9 — 78 resolve two, 14 three or four, and 9 none; on the documents below that is ten
to thirteen read calls and 5 to 17 KB.

## What `/N` and `/O` would remove

That object, or those few. Page one's object is still resolved, and §F.3.7 makes it
self-sufficient, so the route saves those cold resolutions and no more. The cold figure for locating page one, the whole walk
the route would shorten, on the three launch-path rows that are linearised and on the largest
documents:

| document | page one located, cold |
|---|---|
| `PDF20_AN001-BPC.pdf` (a launch-path row) | 0.131 ms |
| `Well-Tagged-PDF-WTPDF-1.0.pdf` (a launch-path row) | 0.258 ms |
| `bug1815476.pdf` (a launch-path row) | 0.080 ms |
| `XFA-3_3.pdf`, 1584 pages | 1.028 ms |
| `PDF-HUL-117/me450f12project10_report.pdf`, 247 pages | 0.375 ms |
| `PDF-HUL-136/42828.0001.001.pdf`, 314 pages | 0.392 ms |
| across the 393 timed, median and largest | 0.047 ms, 1.742 ms |

The largest, `facct2025-final168.pdf`, resolves nothing at or beyond `E`, so the route would save it
nothing. On the launch-path rows the ceiling is a quarter of a millisecond, against
`first_page_ms` bands on this machine of 72.4 .. 109.6 ms and 84.0 .. 131.5 ms (RX 580, Vulkan) —
under one per cent of a band's width, which no run of the gate can see.

## The decision

**Declined, unchanged.** The first part costs a second route to page one, gated on `L` with its own
tests, to save one object read inside a band forty milliseconds wide; F.1 prices the recommendation
in efficiency, and this is its efficiency. The lazy `/Prev` chain is the larger saving in bytes —
the main table is most of the 74 to 120 KB an open reads — and stays what ADR 1225 says it is: not a
local change, owed its own argument and gate. Reopen on a figure: `linearised_census` with
`LINEARISED_CENSUS_COLD` printing a launch-path row whose page one is located in a measured share of
its band.
