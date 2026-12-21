# 9471 — A threshold screen and a halftone origin are kept as files at 4f and 4e

Status: accepted. Session 3159. A follow-on to ADR 2034, ADR 9431 and ADR 9447. Clauses: ISO 19005-2 and ISO
19005-4 section 6.2.5 (paraphrased: a halftone is of type 1 or 5, and part 4's graphics state states no `HTO`),
ISO 19005-2 section 6.8, ISO 19005-4 section 6.9 and Annexes A and B (paraphrased: only a PDF/A-4f or PDF/A-4e
file holds an embedded file of any type); ISO 32000-2 §10.6.5.3 to §10.6.5.5, Table 57, §7.11.3 Table 43,
§7.11.4.1 Table 45, §14.13.2.

## Context

`keep-everything` answers `graphics/halftone-type-is-one-or-five` and
`graphics/no-halftone-origin-in-a-graphics-state` `preserve` with `keep = "attach"`. ADR 9447 read `keep` at the
name row alone, so the other two stayed among `Configuration::unbuilt`'s answers and their witnesses were
refused at the row: veraPDF `6-2-5-t03-fail-a` (its `PDF_A-2b` and `PDF_A-4` copies) for the type, and
`PDF_A-4`'s `6-2-5-t01-fail-b` for the origin.

## What the held texts say

**None defines a file format for a halftone or an origin.** §10.6.5.3 to §10.6.5.5 state a threshold screen
only as a halftone dictionary or stream whose data is `Width` × `Height` thresholds of one or two bytes (two
rectangles for type 16, a square pair for type 10); Table 57 states `HTO` only as a graphics state's array.
§14.13.2 asks of an embedded file a valid MIME type, `application/octet-stream` where it is not known.

## Decision

**The format is ADR 9431's choice, made again.** `threshold-screens.txt` holds one line for each graphics
state whose `HT` the removal writes `Default`: `graphics state 6 0 R: /HT 7 0 R, where 7 0 obj << … >> decoded
data <…>`, the entry as stated and every object it reaches, a stream's data decoded and in hexadecimal, an
object two states reach written once. `halftone-origins.txt` holds `graphics state 6 0 R: /HTO [0 1]`. Both are
filed under their row, `Source`, `application/octet-stream`. `transfer.rs`'s statement writer is the one writer,
now taking its bounds and a `seen` set from the caller.

**The size is the producer's.** A threshold array has no size the standard limits, and every byte of the file
is a threshold the producer wrote, two hexadecimal digits a byte; the attachment writer chooses no compression
(ADR 0814). The file's bound is principle 3's, not a reading: 16 MiB of decoded data, four type 16 halftones of
two 1 024 × 1 024 sixteen-bit rectangles, past which the halftone is not replaced, with a sentence saying so.

**The removal still happens, and the decision says so.** The decision is `Configured` with the loss's rewrite
(`HalftoneWrittenDefault`, `HalftoneOriginRemoved`); `PRESERVED_THRESHOLD_SCREEN` and
`PRESERVED_HALFTONE_ORIGIN` say a press now screens with its own halftone, or at its own origin, and that
nothing a screen shows moves. A halftone the removal cannot reach refuses the file and the removal together, and
a document with no `/ModDate` is refused by Table 45 (ADR 2820). `keep` is read at all three halftone rows;
`keep-everything` states the two rows' answer at 4f and 4e and `stop` elsewhere.

## Consequences

`keep-everything`'s unbuilt answers fall by one at 2b, 2u and 2a and by two at 4f and 4e. The three witnesses
state no `/ModDate`: at 4f and 4e each is now answered at the row and refused by Table 45, and at the other
targets refused by `stop`. Each with a `/ModDate` added converts at 4f and 4e, veraPDF passes all six, and the
file holds the producer's type 6 halftone (written as a dictionary, as the witness wrote it) or its `HTO [0 1]`.
