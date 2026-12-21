# 3116 — The back of Q085: attributes and bridge calls charged, a map that does not decode said, a stream held once

2026-12-20, `pdf-viewer-lane5`, branch `round-3116` on `main` `6d0ed4587`. ADRs 9126 to 9131 (9132 and
9133 unused); no question. Lane 5, the audit queue from the back.

- **Stale on `main`**: 2496-B14 and B15 (ADRs 5926 and 5927, commit `b17b0028b`), and Y08's image half
  (ADR 6349: the decode writes its raster into the `Arc`).
- **G08** (ADR 9126): every attribute is charged to the entry budget before its value is made, in the XML
  reader and in the policy canonicaliser. Tests in `hostile_xml.rs` and the canonicaliser's budget test.
- **G09** (ADR 9130): X.690 §8.1.2.4's high-tag-number form refused by name (`DerError::HighTagNumber`), at
  a value and inside an indefinite length; before, `9F 1F 01 00` came back `Truncated`.
- **U13** (ADR 9127): a `/ToUnicode` stream that does not decode, or a `/UseCMap` naming no published map, is
  noted under its own class; `pdf-archive` maps both to the base standard. Three tests in `hostile_cmaps.rs`.
- **Y08's predictor half** (ADR 9128): both predictors write into the `Arc` they return. Peak over a 64 MiB
  output, counted: 134.19 MB before, 67.10 MB after, for either predictor (`tests/predicted_once.rs`).
- **H06** (ADR 9129): an annotation's or a layer's write copies the list only for the run's first change and
  finds its item by an index; `setItems` indexes the new list once. The review's test (finish within a field
  event's 100 ms) cannot hold on this machine, where `getAnnots` of 20 000 takes two seconds, so
  `tests/bridge_cost.rs` compares each with its reading control (within 3× and 20 ms). Before: 62.2 s against
  0.66 s; the layers past a 120 s wall; `setItems` 2.63 s against 52 ms.
- **U16** (ADR 9131): `fuzz/font_draw` loads arbitrary bytes under each of Table 124's keys and draws every
  one-byte code; seeded from the `sfnt`, `cff_write` and `type1_write` recipes. The deterministic half was
  already on `main` (`pdf-font`'s `tests/hostile_programs.rs`).
- **Ledger**: §9.10.3, §7.4.4.4 and §9.9 are `implemented` before and after.
- **Teaching**: ten stamped stages re-read whole: the signature walk's stage 2 names the one-octet
  identifier and stage 4 the attribute charge; the page walk's stage 1, the form walk's stage 4, the
  signature walk's stage 3 and the glyph walk's stages 1 to 4 stood as written. All stamped.

**Gates.** `final.sh` over the 38 packages that depend on `pdf-pki`, `pdf-syntax` or the other crates
changed: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (12 247 of 12 247), rustdoc 0, fuzz check 0,
`raster_golden` 0, `drawn_while_read` 0; conformance 100, the reservation census naming the predictor's
retired `vec!` reservation; the corpus walk 137, killed by the wrapper's 6 GiB tree ceiling while it
compiled `pdf-model`. The census entry was removed and its reasoning moved beside the code (a comment in
`filter.rs`, after which the page walk's stage 1 was stamped again), and those two stages ran again on
the final source: conformance without `records` 0, the corpus walk 0 (its test built first, outside the
ceiling; 71 documents under a ceiling of 71). Nothing in `expected-failures-current.json` names these
crates, so the audit difference is empty. Then `records` alone, on this paragraph: exit 0.
