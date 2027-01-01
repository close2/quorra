# 6870 — An annotation's `/BM /Normal` taken off

Superseded in part by ADR 11613 (another mode than `Normal` is drawn into the appearance).
Superseded in part by ADR 11581 (what is not restated is kept at a loss).
Session 2833. Status: **accepted**. Context: ADRs 4718, 6853, 6869. Clauses: ISO 32000-2 Table
166's `/BM` "(PDF 2.0)" and §11.3.5; ISO 19005-2 sections 5.1 and 6.1.2 (paraphrased, ADR 0187).
Code: `crates/pdf-archive-convert/src/lowering.rs` (`normal_blends`), `src/rewrite.rs`
(`Rewrite::NormalBlendModeRemoved`). Test: one in `crates/pdf-archive-convert/tests/archive.rs`.

## Context

Table 166 gives an annotation a `/BM` in PDF 2.0, and the same row says:

> If this key is not present, blending shall take place using the Normal blend mode.

A PDF 2.0 source holding one was refused at part 2 by `file-structure/file-header`.

## Decision

1. **`/BM /Normal` is taken off.** The annotation is painted as one stating nothing, so nothing
   drawn changes.
2. **Any other blend mode stays refused**, named: a PDF 1.7 reader would paint it as `Normal`.
3. **Only annotations the pages' `/Annots` list, as objects, and only where they are as many as the
   places the survey read the key at.** Otherwise one reached elsewhere would keep a key the
   lowered header does not admit, and the key stays refused rather than half taken off.

## Consequences

veraPDF's `6-2-9-t02-pass-c` reaches it; `6-2-9-t02-fail-c` (`/Multiply`) keeps its refusal.
