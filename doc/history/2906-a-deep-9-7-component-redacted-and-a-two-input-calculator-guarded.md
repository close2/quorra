# 2906 — A deep 9-7 component redacted, and a two-input calculator function guarded

2026-12-14, `pdf-viewer-lane3`, branch `round-2906` off `main` `6ef38c3fd`. The owner's A2395, both
items with option 1 (ADRs 7453, 7357, 7358).

- **The pin.** The three `close2/hayro` pins move from `5184ea7b` to its child `e491c583`, whose diff
  is `hayro-jpeg2000`'s alone, `decode_exact` unchanged; `Cargo.toml` and `deny.toml` say so.
- **The 9-7 refusal ended.** `pdf-sandbox`'s `exact_interleaved` calls `decode_reconstructed`.
  `a_32_and_a_38_bit_9_7_jpx_component_are_reconstructed_cleared_and_written_back`, red on
  `decode_exact`, reads E-6's integer outside the region, and
  `a_deep_9_7_jpx_image_in_the_region_leaves_no_sample_in_the_file` finds every image sample 0 and no
  coded or reconstructed one. Fixture: `pdf-jpx-write`'s restated 9-7 (`tests/support/irreversible.rs`).
- **No departure for a reconstruction** (ADR 7453 §2): E.1.1.2 makes any conforming one the image's
  samples, and below twenty-four bits nothing was ever said.
- **The guard** (`redact/located/guard.rs`, ADR 7358 accepted with A2395's words): region rectangles
  mapped back through each placement in `f64`, four normalised half-planes a quadrilateral,
  `{ 2 copy <test> { pop pop 0… } { <body> } ifelse }` with the producer's dictionary, the body copied
  between the program's own braces with §7.2.4's comments respected. Refused by name only with no
  `/Range`, no single procedure, no inverse, past 64 quadrilaterals or the reader's budget.
  `a_two_input_calculator_function_under_the_region_is_refused_by_name` is replaced by three tests
  (axis-aligned; rotated with two `/QuadPoints` quadrilaterals and a brace in a comment; refusals) and
  five unit tests; sampled by `Function::eval`, the device only checked to be handed it.
- **Ledger.** §12.5.6.23 departed → departed, now on two refusals by name: a 38-bit 0 outside the
  region (A2246) and a script restating an emptied field (ADR 7341). The note's JPX and calculator
  sentences, tests and code list follow, as do `state-of-play.md` and `todo/65`.
- `how-text-is-selected-and-copied.md` Stage 1 re-read whole; unchanged; stamped. No audit file edited.

**Gates.** `final.sh` (every reverse dependency of `pdf-sandbox`, `pdf-transform`, `hayro-jpeg2000`;
added `fmt_touched`, `deny`, `corpus`, `raster_golden`): fmt 1 (main's `pdf-archive` `table/fonts.rs`,
not this round's), fmt_touched 0, clippy 0, bins 0, windows 0, nextest 100 (10 227 of 10 229),
audit-diff 0 (expected 0, failed 2, both conformance), doc 0, conf 100, fuzz 0 (it moved
`fuzz/Cargo.lock` to the pin, so the end stamp differs), deny 0, corpus 0, raster_golden 0. The two
were this record's placeholder and three ISO/IEC 15444-1 table citations without the standard's name;
after them, fmt, clippy and rustdoc over the two crates reran 0, and conformance alone on the final
source: exit 0. Manifest unchanged (nothing in it).

**Left, in order.** (1) The upstream offer beside `LaurenzV/hayro#1970` (the owner's). (2) A device
sampling of the guard against the processor's (`raster-gpu`'s function tests are where one fits).
(3) The 38-bit 0 and the restating script stay (A2246, ADR 7341). Trap: a fixture a decoder cannot
be handed by any encoder here can still be built by restating two marker segments of one it can.
