# 10428 — What a window asks its worker is held gesture by gesture

Status: accepted. Session 3377. On ADRs 10426 and 10427.

Code: `crates/viewer-ui/tests/confined_path.rs`, `crates/viewer-ui/tests/confined_sequence/mod.rs`, `doc/checks/confined-path.toml`.

## Decision

**One row for each document the launch gate has, one figure for each thing a person does**: the open, page one, a turn, a turn back, a turn onto a
page read ahead, a move of the pointer, a letter in a field, a step of a search, a save. For those that bring a page: round trips, bytes each way,
instructions of the host and of the worker. For the others: round trips and bytes. For the document: the memory of both processes.

**`frame` is counted from the open on, at the size of the launch gate's window**, so that its two instruction counts stand beside
`launch-path.toml`'s `frame_kinstructions`.

**What is sent is a window's own list.** `confined_sequence::exchange` sends a command and then asks what the confined GTK window asks after
every command. `examples/confined_against_in_process.rs`, which times the two shapes, includes the same file.

**A save is held over a small form and over a form in a file of 300 MiB**, which the gate writes itself and which occupies almost nothing on disk.
A save that sent the file and not its update would fail the second row by five orders of magnitude.

**The worker is let come to rest before each gesture.** What it does beside its answers would otherwise fall into one gesture or the next as the machine is loaded.

**A round trip's band is one number.** Bytes are the observed range widened by one per cent, instructions by one per cent or a thousand,
whichever is more, and memory by five per cent below and eight above, each rounded outwards. They are first bands, from three equal runs. **Every figure taken needs a line**, and one without fails, so that
a new figure cannot go unjudged.

**It is no clock gate and brings up no graphics device.** It runs at every merge under any load.

## What it costs, and what it does not hold

- `exchange` is a copy of a list that lives in a window. A question added only to a window is not seen here. When one interface stands in every
  window (`Q2871`), `exchange` becomes a call of it, and this gate holds what is shipped.
- The frames' marks are decoded on the host and not drawn. Drawing them is the same work in both shapes and `turn-path.toml` holds it.
- A document without a field that can be typed into has no `key` and no `save`, and one of one page has no turn.
