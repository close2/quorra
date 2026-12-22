# 9775 — A stream two rewrites reach is written with both edits

Status: accepted and **built**. Extends ADR 3446's order of the stream writers.
Context: `crates/pdf-archive-convert/src/rewrite/streams.rs`, `src/cid_keyed_programs.rs`,
`src/compact_reals.rs`; findings 3219-C03 and C10.
Clauses: ISO 32000-2 §9.7.4.3, §7.4; ISO 19005-2 sections 6.2.11.3.2, 6.6.2.

## 1. What was wrong

A stream's bytes are written by the first writer in a list that claims its object. Two pairs of
writers claimed one object without knowing of each other, and the second edit was lost:

- A name-keyed CFF written CID-keyed, and the same program restated for its widths, its charset or
  its real operands. The restatement won, the program stayed name-keyed, and the `CIDFont` had lost
  its `/CIDToGIDMap` all the same.
- A metadata stream whose ASCII filter data or damaged data is written again as this reader decoded
  it, and the same stream with an edited packet. The re-encoding won and the packet's edits were
  dropped, while the report listed them.

## 2. The decision

The writer that depends on another's bytes is made from them and is asked first. A CID-keyed program
is made from whichever restatement writes at its object, and counts that restatement too. A packet's
writers are asked before the two re-encodings: they edit the decoded packet, so what they write has
already left the damaged data behind, and the re-encoding is counted as carried.

## 3. What was weighed

A general composition, every writer a function from bytes to bytes applied in turn, would make the
question impossible to ask wrongly. The writers do not all take bytes: several write a dictionary
entry with the data, and two are refused by what the other wrote. The two orders are stated where
the list is, with the reason each holds.
