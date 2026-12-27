# 10444 — Every list of a worker's message is counted by the memory it takes here

Status: accepted. Session 3379. Finding 3208-B06. Builds on ADR 9759. Clause: ISO 32000-2 §14.7.2.

Code: `crates/viewer-confined/src/protocol.rs` (`MOST_LISTED`, `MOST_DRAWN`), `protocol/wire.rs` (`Reader::run`, `Element`),
`crates/pdf-script/src/wire.rs` (`Reader::count`),
`protocol/panels.rs` (`MOST_LEVELS`), `crates/viewer-accessibility/src/tree.rs` (`MOST_REPORTS`).

## Context

A list on the confined wire was refused only where it claimed more elements than the message had bytes left. A message may hold two
gibibytes, and an element of a few bytes on the wire is a structure of up to hundreds here: a message well inside its bound could ask
the host for more memory than the machine has. The accessibility elements also had no bound on their depth. The host builds nested nodes from them, and
`viewer-core`'s own limits on both were the worker's to keep.

## Decision

- **All the lists of one message are counted together, each element at its size in memory, and a gibibyte is the most.** The count is
  made before the list is read. This is one place, `Reader::run`, the one loop over a number the other side chose, so every list has the
  bound, and an event read inside a message counts against the message's. An element that owns more than itself is counted with it: a
  field's name is a link of its own, and a glyph's outline its segments. A test reads the protocol's sources and refuses another loop.
- **What a page draws is counted apart, and four gibibytes is the most** (`MOST_DRAWN`): twice what the interpreter holds of one display
  list. The tables of a list were bounded by their bytes alone, and a path's closing step is one byte there and tens here, so a message
  of two gibibytes could ask for over fifty.
- **A list grows as it is read**, by doubling and never past its count, so a count that is a lie costs what was sent and not what was said.
- **One page is in a frame once.** A second is refused, as no honest frame has it.
- **A script call is held the same way** in `pdf_script::wire`, where each list had a bound and a list of lists had their product.
- **An accessibility answer holds at most `StructureCut::NODES` elements, at most `StructureCut::DEPTH` + 1 deep.** They are
  `viewer-core`'s limits. The one more level is ADR 9759's: a set of widgets under one element is an element each below it.
- **At most 1000 of a page's reports become nodes** for a screen reader, and one line says how many more there are. The reports had the
  same shape, one node each with no bound.

A refusal ends the worker, as every malformed answer does. No byte of the format moves, so the greeting stays `PDFVCF40`.

## What it costs

- What an element owns beyond its own structure (a string's bytes) is counted by the bytes of the message, not by the gibibyte.
- **While a list is moved to a larger place both are held**, so the peak is up to one and a half times what is counted.
- A gibibyte is a choice. The largest honest answer is a form's: two million fields, each with a widget and a name, still pass (a test says
  so), and the structure of a hundred full pages does. A worker may still make its host take that much once.
- `viewer-core` reads the tab order of at most 4096 annotations on a page and says nothing of the rest. That was so before.
