# 3068 — A `glyf` range is read once, and two scans are counted

2026-12-19, `pdf-viewer-lane6`, branch `round-3068` on `main` `70628b88f`. ADRs 8741 to 8744 (8745 to
8748 unused); no question. Lane 6, audit queue Q052 from the front: review 2492's U07, U08 and U11.

- **2492-U07** (ADR 8742): no longer held. Round 2715 built the fix (ADR 5928): disjoint spans,
  bisected. Its test bounded wall time, so it now counts comparisons with a thread-local instrument
  under `cfg(test)`: at most 16 a code over 2^15 ranges, where a file-order walk took 2^15. A new test
  compares the index with a file-order walk on every code of 200 drawn ranges that overlap, nest and
  repeat, with and without a `/UseCMap` laid over them, and every code agrees. Precedence stays first
  in file order, a choice: §9.7.6.2 is silent on overlapping mapping ranges, and TN 5099 is not in
  `doc/md/`. `MAX_RANGES`'s comment no longer says the lookup scans.
- **2492-U08** (ADR 8743): no longer held. Round 2715 fixed it (ADR 5929). Its test now counts tokens
  walked: 2^18 + 1 Private DICT tokens, plus at most 16 for the Top DICT, where the forward search took
  2^35. TN 5176 section 4's nibble meanings are cited at `states_a_digit`.
- **2492-U11**, held, and fixed in two halves:
  - **The writers** (ADR 8741). A `GlyfReads` charges each outline that `closure`, `rebuilt` and
    `with_glyphs_emptied` read against `glyf`'s length. Past the length, the write is refused as
    `Malformed("loca")`. The bound is derived: OpenType's ascending `loca` makes glyph ranges disjoint.
    Review's shape (65 534 glyphs, a 64 KiB `glyf`): about 2.1 GB before (computed), 65 536 bytes
    counted after. Test shape (2^9 over 4 KiB): before, the subset was `Ok` at 1 050 932 bytes.
  - **The loader's order repair** (ADR 8744). Each start is measured once. The rebuild declines past
    the whole program's length, a choice, because the witness `issue7074_reduced` rebuilds 25 300 bytes
    from a 22 676-byte `glyf`. Review's shape: 325 145 bytes copied from a 327 312-byte program, then
    declined, where about 2.1 GB were copied before.
- **Planted**: each new count test fails with its bound switched off. **Callgrind** of
  `cmap_segment_order_census` over both witnesses: 5 473 341 Ir on `main`, 5 491 236 here (+0.33%),
  all of it the start map, which only a font the repair reaches pays for.
- **Teaching**: *how a glyph reaches the screen* Stage 1 re-read whole and stamped; nothing changed.
- **Ledger**: §§9.7.5.4, 9.7.6.2, 9.9, 9.9.1, 9.9.2 stay `implemented`, unchanged. Owner audit files:
  none. **Left of Q052**: none (U09, U10 fixed before; U07, U08 answered; U11 fixed).

**Trap.** `reservation_census` reads a file only to its first top-level `#[cfg(test)]` line. A
test-only `thread_local!` declared mid-file hid every reservation after it. Declare it after the tests.

**Gates.** `final.sh` (`-p` pdf-font and its 32 reverse dependencies; fuzz; pdf-model's walks;
audit-diff), run on the final source with both stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (10271 of 10271; audit-diff: 0 failed, 0 expected), doc 0, conf 100 (562 of 563: the
placeholder in this paragraph), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0. An earlier run found
the trap above. Conformance alone was rerun on this record: exit 0 (563 of 563).
