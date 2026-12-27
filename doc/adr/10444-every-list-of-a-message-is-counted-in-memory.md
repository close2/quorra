# 10444 — Every list of a worker's message is counted by the memory it takes here

Status: accepted. Session 3379. Finding 3208-B06. Builds on ADR 9759. Clause: ISO 32000-2 §14.7.2.

Code: `crates/viewer-confined/src/protocol.rs` (`MOST_LISTED`), `protocol/wire.rs` (`Reader::list`, `list_of_at_most`),
`protocol/panels.rs` (`MOST_LEVELS`), `crates/viewer-accessibility/src/tree.rs` (`MOST_REPORTS`).

## Context

A list on the confined wire was refused only where it claimed more elements than the message had bytes left. A message may hold two
gibibytes, and an element of a few bytes on the wire is a structure of up to hundreds here: a message well inside its bound could ask
the host for more memory than the machine has. The accessibility elements also had no bound on their depth. The host builds nested nodes from them, and
`viewer-core`'s own limits on both were the worker's to keep.

## Decision

- **All the lists of one message are counted together, each element at its size in memory, and a gibibyte is the most.** The count is
  made before the list is read. This is one place, `Reader::list`, so every list has the bound, and an event read inside a message
  counts against the message's.
- **An accessibility answer holds at most `StructureCut::NODES` elements, at most `StructureCut::DEPTH` + 1 deep.** They are
  `viewer-core`'s limits. The one more level is ADR 9759's: a set of widgets under one element is an element each below it.
- **At most 1000 of a page's reports become nodes** for a screen reader, and one line says how many more there are. The reports had the
  same shape, one node each with no bound.

A refusal ends the worker, as every malformed answer does. No byte of the format moves, so the greeting stays `PDFVCF40`.

## What it costs

- What an element owns beyond its own structure (a string's bytes) is counted by the bytes of the message, not by the gibibyte.
- **The display list's tables are not counted by it.** Each is bounded by the bytes left over the least its record takes on the wire,
  so a hostile one costs the ratio between the two, which is small for those records.
- A gibibyte is a choice, past the structure of a hundred full pages. A worker may still make its host take that much once.
- `viewer-core` reads the tab order of at most 4096 annotations on a page and says nothing of the rest. That was so before.
