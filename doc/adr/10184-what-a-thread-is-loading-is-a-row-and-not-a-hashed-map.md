# 10184 — What a thread is loading is a row and not a hashed map

Status: accepted. Session 3322.
Code: `Readings` in `crates/pdf-syntax/src/document/objects.rs`; `crates/pdf-syntax/src/document/object_streams.rs`.
Clauses: ISO 32000-2 §7.3.10, §7.5.7.

## What was found

`opt_demo.pdf`'s `open_kinstructions` stood at its ceiling: 313.1 of 306 .. 313. Counted by function between `main` at
`0ebbc722a` (311 801 instructions) and the train at `a463145b2` (313 101), the difference is many small causes:

| cause | instructions | commit |
|---|---|---|
| the furthest byte an object's reading took, kept while tokens are given back | +954 | `8221750bc` |
| the count of objects parsed, and a stream's stated length held to its data | +744 | `8221750bc` |
| the record of what a thread is loading, beside what the object cache gave back | about -200 in all, +924 in the record | `8221750bc` |
| the notes of what a page lookup passed, for the next lookup | about +500 | `dcfd4c28b` |
| what the viewer does around an event and an open: unsaved work noted, a page that left let go | about +450 | `a216ca898`, `a08f73cf5`, `dcfd4c28b` |

The rows of one commit are given together where the compiler moved work between functions, so they do not add up to the
last instruction. Each is what a requirement costs, and none was taken back.

What could be won was under the third. The record is a map from the thread to what it is reading. It is asked three
times for every object loaded, and each question hashed the thread's identity: 420 instructions of a load.

## Decision

The record is a row of pairs, searched from its start. It holds an entry for each thread that is inside a load at that
moment, which is one entry or none for nearly every load, and never more than the threads there are. Comparing one
identity is a few instructions.

What the record answers is what it answered: a reference that reaches itself is told from a reference another object's
reading makes, on each thread by itself.

## What it is worth

`opt_demo.pdf` opens in 307 217 instructions, 5 884 fewer. The other small form, `xfa_filled_imm1344e.pdf`, went from
172 133 to 169 345. `bug1815476.pdf` fell by 1.3 % and the larger
documents by less than half of one per cent.

A page lookup loads one object, so `find_page_kinstructions` in `doc/checks/turn-path.toml` fell from 16.17 to 15.62, under
its band's floor of 15.93. No band was moved; Q2821 asks.

## What it costs

A search that grows with the threads loading at once. At thirty-two of them it compares thirty-two integers under a
lock that is held for that long; a hash of one identity costs more than that.
