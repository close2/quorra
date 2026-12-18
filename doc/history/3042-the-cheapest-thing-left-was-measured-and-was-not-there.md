# 3042 — The cheapest thing left was measured, and was not there

2026-12-18, `pdf-viewer-lane3`, branch `round-3042` on `main` `121f5331d`. ADR 8541 (8542 to 8548
unused); no question. Lane 3, general, bottom-up from `doc/todo/`. No crate changed.

- **Passed over**, lowest first: 00 (queue empty, standing), 01 (a reading task, not a build), 03
  (corpus taking), 05 (an instrument for the interactive surface, host side); 10 (road A unchosen;
  the owner ordered D, B, C); 11 (item 2 unwitnessed and a coverage buffer per tiling, item 9's rest
  is `QUORRA_FEEDBACK` §51, item 7's floor is ADR 1374's); 12, 14 (nothing owed); 13 (`SampleAlpha::Both`
  is a residue neither answer of which is the clause's, ADR 1255); 15 (host windows); 16 (a rewrite
  that waits for roads B and D's numbers); 21 (each open half waits for a witness); 22, 25, 26, 28
  (nothing owed); 23 (the grey blending space's conversion is a choice between §10.4.2.1's *should*
  and §11.3.5.3's own round trip, and taking §10.3 moves every grey group's pixels: a decision with
  golden lines behind it, not a construction).
- **Taken**: `doc/todo/40`'s "cheapest thing left" — skip `convert::path` for a chain step whose
  rectangle contains the whole surface, ADR 0656's question asked of the surface before conversion
  (§10.7.4: "the set of pixels that would be included by a fill operation"). Built whole in
  `render-cpu`'s `mask_cache.rs`, the step bounding the chain by its rectangle so ADR 6381 held, with a
  unit test of four chains on a page, a strip and a window against converting every step, byte for
  byte; planting `Some(rectangle)` failed it and ADR 0656's own test.
- **Measured**: `callgrind_rasterise bug1721218_reduced.pdf 1 5`, release, `main` against the change:
  150 297 280 642 → 150 228 566 796 instructions, **−0.046%**, ink sum unchanged — where the todo had
  priced it at a few per cent. **Declined** (ADR 8541): the code is withdrawn, the figures stay, and
  todo 40 says so; its chain-sharing half is what is left.
- **Premise that did not hold**: the todo's "a few per cent", which no figure in it stood behind.
- **Ledger**: no row touched; §10.7.4 stays `departed`. **Teaching**: no stamped stage reads the files.
- **Next, by the same walk**: 42 §7 (Annex F's `/N` and `/O` for page one, gated on the `L` test),
  then 74 §16 (a long function split with its proof).

**Gates.** `final.sh` with `-p render-cpu`, the crate whose change was measured, on the final source,
stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (341 of 341; audit-diff failed 0,
expected 0), rustdoc 0, conformance 100 (558 of 559: this paragraph's placeholder). The withdrawn
construction's own gates before its withdrawal: its test and `mask_cache`'s eleven passed, clippy 0,
conformance 0. Conformance alone was rerun on the record after this paragraph.
