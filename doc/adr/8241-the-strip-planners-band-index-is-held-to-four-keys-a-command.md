# 8241 — The strip planner's band index is held to four keys a command

Session 3004. Status: **accepted**. Finding 2478-E08. Context: ADR 1882 (the bands), ADR 1940 (thirty-two-bit keys),
`crates/pdf-render/src/strips.rs` (`Piece::read`, `KEYS_PER_COMMAND`).

## What was wrong

Each piece of a list keeps, for each band of rows, the keys of the extents that reach it, so that a band sums only those.
A command spanning the page is a key in every band, and there are `SHARES_PER_THREAD` (4) bands per thread: 4 bytes ×
4 × threads a command. A list of page-spanning marks held an index several times its own size, and only the list's
budget bounded it.

## Decision

A piece's index holds at most `KEYS_PER_COMMAND` = 4 keys for each of its commands — sixteen bytes, less than one
`Command`, which a `const` assertion in the test holds. Past it the index is dropped as it already is where a key is past
32 bits, and every band reads every extent of the piece: the same widths summed in the same order, so the same costs,
bit for bit. An index past four keys a command is one whose commands reach most of the bands, where it saves least.
The owner's witness keeps its index: ADR 1940 measured 28.6 MiB of keys over 4 408 405 commands, under 1.7 a command
counting each vector's spare capacity as keys.

## Tests

`strips::tests::an_index_past_four_keys_a_command_is_dropped_and_the_costs_hold`: fifty page-spanning marks on seven
threads hold no index (they held one before) and sum the serial costs; fifty marks a band high keep theirs.
