# 2970 — A recompressed image costs its samples once per write, and rich text's reader invents no text

2026-12-16, `pdf-viewer-lane5`, `round-2970` on `58f86bba8`, a fuzz round. ADRs 7965, 7966 (7967–7972 and Q2471 unused).

- **The slow unit** `ee349680…` (`assembly`; 12.3 s under `perf`): an ImageMagick page whose one
  image is `DeviceGray` 2216 × 3074, `/LZWDecode`, 169 286 bytes. `perf --call-graph dwarf`: 92.5%
  in `Assembly::resolved` → `serialize::recompressed` → zlib-rs `deflate_slow`, under the target's
  two **optimize** plans (plain and linearised); the LZW decode is 4.7%. **Proportional** (ADR
  7965): each write decodes the image once (6 811 984 bytes, exactly what it states) and deflates
  it once; `through` resolves under `Carry`, `optimize::run` writes once. C zlib over the same
  samples: level 9 1.50 s → 129 288 bytes, level 6 0.17 s → 179 893, larger than the LZW stream,
  so ADR 0842's level 9 is what makes recompression save anything here. No change, no budget (the
  per-stream `max_stream_len` and the object count already bound it), no test: a time is not a
  property (ADR 5021).
- **2366-Z02's second property** (ADR 7966): no new public item. `pdf_model::span::spans` is public
  already and reads the markup through the same `xfa_form::rich_text` readers the layout is fed by;
  `rich_text` now reads each UTF-8 input through it and asserts the runs' characters, white space
  left out, are a subsequence of the markup's with each reference's character offered before its
  `&`. Seeds pass (1 184); 300 s beyond them, cov 11 376 → 11 755, no crash. `doc/verify.md` says so.
- **Seeding** (`fuzz/seeds.sh` over `corpus-cache`, `doc/corpora`, pdf.js — 100 410 documents —
  under `tools/bounded.sh --lock --long`, into the round's scratch): seven seeders side
  by side, then four, reached the second lane's 6 GiB tree ceiling (each about 1.5 GiB, page cache
  of mapped files included) and were killed with nothing written; run two at a time. `open`
  12 256 seeds (was 1 537) in 1 640 s: cov 38 963 on round 2946's seeds, 48 749 after 900 s over
  both (the union still loading: 18 execs/s). `to_unicode` 693 (was 574) in
  7 228 s: cov 800 → 822, the 120 s spent loading. Left unseeded:
  `timestamp_token`, `crypt` (the hour a recipe).
- **Found, not fixed** (`open`, both units kept in the round's scratch): a slow unit (20.6 s
  alone) and a timeout (90.7 s alone; it ends). The profile is 98% in `pdf_model::image`'s
  `unpack_each_sample` → `sample_rgba` under the interpreter's walk-ahead; the unit places a
  1240 × 211 image 36 times, the timeout's content stream (5.5 MB) states 2 044 `Do`. Whether a
  placement's unpack is owed once per placement or once per image is `pdf-model`'s question, and its
  reverse-dependency gates did not fit this round's budget.
- **Runs beyond the seeds** (round 2946's seeds, 120 s, artefacts into scratch): `document` 5 901 →
  6 206, `object` 825 → 860, `serialize` 5 945 → 6 312, `linearize` 8 817 → 9 288, `signed_document`
  8 340 (its 1 621 seeds took the whole 120 s to load). No crasher in any run.
- Ledger: no clause touched. Teaching: no stamped stage's files changed. Owner audit files: none.

**Gates.** `final.sh` (`-p conformance`: no workspace crate changed; plus the fuzz workspace, `rich_text` and `assembly` over their corpora): fmt 0, clippy 0, bins 0, windows 0, doc 0, conf 0, fuzz_fmt 0, fuzz_clippy 0, fuzz_build 0, rich_text 0, assembly 0.
