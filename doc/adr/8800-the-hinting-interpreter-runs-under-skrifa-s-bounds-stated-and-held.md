# 8800 — The hinting interpreter runs under `skrifa`'s bounds, stated and held

Session 3075. Status: **accepted, built** (`pdf-font`'s `loading/drawing.rs`, `LoadedFont::hinting`;
three tests in `loading.rs`). Audit 2331 finding N05; ADRs 0657, 0727, 2572.

## The decision

The TrueType bytecode interpreter runs for every face `skrifa` places in the hint-reliant family,
which is decided by the face's name, so any document reaches it. `HintingInstance::new` takes no
budget: the bound is the dependency's. That is acceptable for the same reason `cff`'s operation
budget is (ADR 2572) — provided the tree states it and a test holds it, so that a bump which moved
it is seen. `skrifa` 0.47 ends a run (of `fpgm`, `prep` or one glyph's program) at 1 000 000
instructions and at 32 nested calls; for `fpgm` and `prep` at `300 + 22 × (cvt entries)` backward
jumps or loop-call iterations (a glyph's run takes its count from its points); and it refuses a jump
that loops in place. Each is a typed error, so the program is refused by name
(`font/truetype-instructions-unstarted`) and its glyphs are drawn from their stated outlines. Its
memory is sized by `maxp`'s sixteen-bit counts and the `cvt` table's length.

The bound is per run, not per page: a page showing many glyphs whose programs each run long spends
time once per glyph (an outline is built once per font and kept). That is spent rather than refused,
as `pdf-model`'s list budget states the project's position — a page's time is the person's to stop
(ADR 0657) — so no budget of this project's is added on top.

## Proof

Three tests plant a program at each edge, probed first to confirm `skrifa` refused each for the
named reason: a counted loop of 300 backward jumps runs and 301 are refused, and an endless `JMPR`
is refused (`ExceededExecutionBudget` at `JROT`/`JMPR`); a function recursing 32 calls deep runs and
33 are refused (`CallStackOverflow`); a binary tree of calls with only forward jumps, about 557 000
instructions at depth 15, runs and about 1 114 000 at depth 16 are refused (`ExceededExecutionBudget`
by the run count). Each refused font draws its square from `glyf` and logs the one class.
