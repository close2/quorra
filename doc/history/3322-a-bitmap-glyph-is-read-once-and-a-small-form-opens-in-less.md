# 3322 — A bitmap glyph is read once, and a small form opens in less

2026-12-25, `pdf-viewer-lane5`, `round-3322` at `a463145b2`. ADRs 10184 and 10186; 10185 and 10187 to 10191 are unused.

- **The open's instructions.** `opt_demo.pdf` opened in 311 801 instructions on `main` (`0ebbc722a`) and 313 101 on the
  train. Counted by function, the difference is several requirements' prices from `8221750bc`, `dcfd4c28b`, `a216ca898`
  and `a08f73cf5`; ADR 10184 has the table. None was taken back. What was won is the record of what a thread is
  loading, which hashed the thread's identity three times for each object: 307 217 now,
  and the other counted opens fell with it. The first frames fell
  as well, but for ISO 32000-2's, which is 0.1 % higher and inside its band.
- **`repair_census`.** The default in `appearance.rs`'s `accepted_run` is gone. The place it cuts at is always a
  character boundary of what was typed, so there was nothing to repair and no value to substitute.
- **3303-P16, built.** A Type 3 glyph's description is read on its second show and drawn from that reading on every
  later one: 31 700 instructions a show before, 11 950 after. The reading holds a closed list of operators and is kept
  under the description's object and the resources it was read with. The same display list, text, reports and charges
  come out, and a test holds that over twenty-one descriptions (ADR 10186).
- **A counted row is new.** `bitmap_glyph_kinstructions` in `doc/checks/turn-path.toml`: 4 000 shows of twenty-six
  letters, 44 951 thousand instructions. No other band moved. The first gate run found
  `named_space_kinstructions` over its ceiling, because the compiler had stopped inlining two functions the new reader
  shares with the interpreter's loop; each reader has its copy now.
- **What is not remembered**: a description that sets a colour, a graphics state or a clip, strokes, shows text, does
  `Do`, or opens marked content is interpreted at every show, as before. So is every glyph of a page read for a ledger.
- **Question.** Q2821: finding a page got cheaper with the loading record and reads 15.62, under the floor of its band,
  15.93 .. 16.37. `turn_path` is red for that one row until the owner answers.

**Gates.** The whole chain ran once, and what the copies of the two functions touch ran again after them. Exit 0: fmt,
clippy, bins, the Windows lint, nextest over the crates and all that depend on them (13 882 of 13 882; after the copies
5 687 of 5 687 over `pdf-model`, `pdf-syntax` and `viewer-core`), `engine`, doc, fuzz, `launch_path`, `raster_golden`,
`drawn_while_read` and `corpus`. Exit 101: `turn_path`, for Q2821's row alone. Exit 100: conformance, 600 of 602, and both
are the base's: `evidence` for review 3303 (`313147e75`), and the teaching stamps, where the one stage only this round
made stale was read again and stamped. The `records` test ran alone after this paragraph, exit 0. No clock was taken.
