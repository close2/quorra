# 11183 — A stream without a `Q` is not planned

Status: accepted. Session 3478. Amends ADRs 1880 and 1888. Clause: ISO 32000-2 §8.4.2. Code: `after_the_inflate` in
`crates/pdf-model/src/content/divide.rs`, `Shared::arrive` in `divide/pipeline.rs`.

## The question

A large page is read in pieces cut after a `Q`. A stream without one cannot be cut, and this was found last: the stream was lexed once
as a single segment whose result nobody asked for, lexed again on every processor by the plan, and then read whole. All that time the
window had no share to show.

## Decision

1. **The plan is made only where a `Q` stands between delimiters past the first piece's length.** The scan for the letter is the one the
   pipeline makes already. A `Q` it does not see costs a page its division and never a mark.
2. **A stream with none is read through its window**, whose figure counts the file's own bytes from the start. The copy held for the plan
   is let go first.
3. **A single segment is not lexed.**

## Evidence

200 MB of `0 g` in one stream, the interpretation alone, a machine under load: 25.5 to 28.8 s before and 14.1 s after; processor time 178
to 196 s before and 13.7 s after.

## What is left

A stream with a `Q` that still cannot be divided is planned as before, and shows no share until its reading begins.

Test: `a_stream_with_nowhere_to_cut_is_read_through_its_window`.
