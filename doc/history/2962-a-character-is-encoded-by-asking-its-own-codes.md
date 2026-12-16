# 2962 — A character is encoded by asking its own codes, and `fuzz/` is clippy-clean

2026-12-16, `pdf-viewer-lane5`, `round-2962` on `6d13d2a91`, a fuzz round. ADR 7901 (7902–7908 and Q2463 unused).

- **The slow units** (round 2951's three `assembly` inputs, each plan timed by a probe, then `perf`):
  - `c00aaa4f…`: **merge**, 5.87 s (every other plan ≤ 11 ms). Merge's `appearances::plan` builds a
    widget's appearance → `variable_text::lay_out` → `LoadedFont::code_for`, whose table asked
    *every* code the `CMap` states (to 2^17) which glyph it reaches; for a substituted composite
    font each character the stand-in face lacks is a search of the machine's fonts (ADR 3067). Not
    proportional: the codespace times the catalogue, for a field of a few characters. **Fixed**
    (ADR 7901): the table keeps every code by what it means, in walk order, and `code_for` asks only
    the asked character's codes for a glyph — the same answer by construction. Merge 5.87 s →
    0.052 s, the same 237 589 bytes written; the fuzz binary replays it in 0.40 s. No budget: a walk
    that no longer happens needs none. **Test** (a count, ADR 5021):
    `borrowed_face.rs::encoding_a_character_searches_the_machine_for_that_character_alone`, the fixture
    broker asked for no character the tests do not show; calibrated, the old table asks for 15 279.
  - `dcceb75a…` (24 s in 2951) and `f27ace4f…` (15 s): **not reproduced**. On `main` the probe's
    slowest plan is 12 ms and 127 ms; the fuzz binary takes 0.21 s and 1.56 s, alone and after 400
    corpus inputs in one process. `f27ace4f…` is coverage callbacks and `deflate_slow` under the
    optimise plans, proportional to its streams; neither builds a field. No change, no test.
- **Clippy in `fuzz/`**: `cff_conformance`, `sfnt_conformance` and `type1_conformance` added
  `departures.len() + beyond`; each now states `Some(count()) == len.checked_add(beyond)`.
- **Left**: seeding 2946's targets from the corpus cache (an hour a recipe, trap 111), not started;
  `ee349680…`, a slow unit the gate's replay found (12 s there, 5.5 s alone, in the round's scratch),
  the shape of `f27ace4f…`, not judged further.
- Ledger: §12.7.4.3 stays `implemented`, gains `loading/codes.rs`, the test and a sentence. Teaching
  re-read whole, unchanged, stamped: text-selection walk (whole, 1), glyph walk (whole, 1–4).
  Owner audit files: none. `expected-failures-current.json` unchanged (empty).

**Gates.** `final.sh` (`-p` set `pdf-font` and its 32 reverse dependencies; fuzz fmt, clippy, build and
the `assembly` binary over round 2951's 8 096-file corpus, `-runs=0`): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (9 972 passed, 85 skipped), audit-diff 0 (failed 0, expected 0), doc 101, conf 100
(this paragraph's placeholder), fuzz_fmt 0, fuzz_clippy 0, fuzz_build 0, assembly 0 (8 100 inputs,
2 591 s), archive validator corpus 0, archive_corpus 0, pdf-model corpus 0, raster_golden 0,
drawn_while_read 0. The stamps differ only by the slow-unit file libFuzzer wrote into the tree (moved
out). doc's one error, a public comment linking the private `MAX_ADDRESSABLE_CODES`, was unlinked;
doc and conformance were then rerun on the final source: doc 0, conformance 0.
