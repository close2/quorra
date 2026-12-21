# 9153 — The join at a repeated point is the one between the segments either side of it

Status: accepted. Session 3119. Answers review 2477's D01. Builds on ADR 0398 (`mitre_wedges`).
Clauses: ISO 32000-2 §8.4.3.4, §8.4.3.5, §8.5.3.1, §8.5.3.2.

## Context

`mitre.rs`'s `for_each_join` took a join's incoming direction from the previous segment's own two
points. Where that segment is a repeated point (`100 0 l 100 0 l 0 1 l`) no direction exists, the
join was skipped, and the caller — told to stroke every join with a bevel — drew a bevel where the
file's `333 M` admits a mitre about 200 widths long. `outline.rs`'s walk had the same structure,
though there a missing direction falls back to the limit's reach and stays a bound.

## Decision

§8.5.3.1 paints a stroke "along a path", and a segment that never leaves its starting point is no
part of that line: the path traces the same line with the repeated point removed. §8.4.3.4 makes
join styles "significant only at points where consecutive segments of a path connect at an angle";
the segment of no length has no direction to connect at one, its neighbours do. So both walks pass
over a line to the current point and a cubic all of whose points are the current point
(`mitre::passes_through`), and the join is taken between the segments either side. A whole subpath
of no length stays §8.5.3.2's case in `degenerate.rs`. The test derives the ratio as `1 / sin(φ/2)`
and the tip's reach as `(w/2) × ratio` from §8.4.3.5.

## Consequences and what is left

A repeated point no longer costs a mitre; the bound in `outline.rs` is the exact join box there
rather than the limit's square.
