# 7862 — A page placed before a print is already printed on the print boundaries

Session 2957, an audit round (review 2372, finding R02). Status: **accepted, nothing built** (the
regression test `crates/viewer-core/tests/print_boundaries_follow_the_purpose.rs`).

## The question

Review 2372's R02: a page placed on screen before a print is granted keeps the page object built on
§12.2 Table 147's `/ViewArea` and `/ViewClip`, and a frame or a read-ahead after the grant would
pair the print purpose with those boundaries, so `Query::PrintPage` would place the content against
one box and the annotations and extent against another.

## Evidence

The test opens a page whose crop box is inset 20 from its 400-square medium, with `/PrintArea` and
`/PrintClip` naming the media box, draws it on screen, grants a print, settles the frames the grant
asks for, runs the host's read-ahead (`Viewer::anticipate`) and settles again, and only then asks
`PrintPage(0)`: the raster is 400 square, its marks are where the medium places them, it is
identical to the page asked without the frames, and `PageGeometry(0)` equals `PrintSize(0)`. It
passes on `main` with no change, and a probe adding a rebuild of every placed page on the purpose
change made no difference. `Open::stale` lets go of every replacement at the grant, and
`open::read` re-places only from a replacement kept since, so a print reads a page built by
`Open::page` under the print purpose.

## Decision

Nothing is changed. The test stays, so a later change to the replacement's lifetime that brings the
reported fault back fails it.
