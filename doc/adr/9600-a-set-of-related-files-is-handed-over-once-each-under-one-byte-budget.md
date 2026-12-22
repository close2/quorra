# 9600 — A set of related files is handed over once each, under one byte budget

> **Amended by ADR 9604**: the budget is one command's, over every file its events carry, and not one
> extraction's.

Status: accepted. Session 3187. Amends ADR 9399, decision 3 and its Consequences. Answers review 3185's K08
and K09. Clause: ISO 32000-2 §7.11.4.2. Code: `hand_over_related` in `crates/viewer-core/src/viewer/media.rs`.

## Context

ADR 9399 hands every pair of `/RF` to the host beside the file. Two things were wrong with it.

**The set had no bound in bytes.** Each stream is bounded by `Limits::max_stream_len` and the pairs by
`MAX_ATTACHMENTS`, and the product of the two bounds nothing: the pairs may all name one stream. A file of
about 100 KB could ask the window for thousands of copies of one decode, held in one event list before a host
saw the first, and the window went down with its unsaved edits.

**The named file was handed over twice.** ADR 9399 read `/RF` as "the other files of a set". The clause says
"The file specification explicitly names only one of the files", and its EXAMPLE's array begins
`[(Sunset.eps) 31 0 R`: the array is the whole set of five, the named file its first pair, under a stream that
is not the one `/EF` gives the specification. A host wrote that file a second time under the next free name.

## Decision

1. **One budget for one extraction: the document's own `max_stream_len`, the named file included.** No second
   number is chosen. Each related stream is decoded by `Document::decoded_within` what is left, so the events
   and the decodes behind them together cost what one stream decoded to the bound costs.
2. **The first file that would pass the budget ends the set.** Going on to look for smaller ones would decode
   up to the remainder once for each pair, which is the work the budget is there to stop. One sentence says how
   many of how many were not handed over, from which name on, and the bound.
3. **A stream is decoded once under one extraction**, whatever its answer, and handed over under each name that
   shares it: the clause does not forbid two names of one stream, so a set within the budget is whole.
4. **A pair under the named file's own name is passed over.** The name is what identifies it, because the
   EXAMPLE's two streams for `Sunset.eps` are two objects. `attachment::related` still answers the whole array,
   which is what the clause states; the caller that has already handed the named file over is what skips it.

## Consequences

A set whose files total more than the budget (a gibibyte by default) is handed over in part and said to be; its
files past the cut are reachable only where another file specification names them. A file whose filter chain has
a stage longer than what is left is cut there too, though its last stage might have fitted. The bound is one
extraction's: a click on an annotation carrying many files is one extraction for each.
