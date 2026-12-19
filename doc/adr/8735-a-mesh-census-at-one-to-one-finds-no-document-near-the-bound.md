# 8735 — A mesh census at 1:1 finds no document near the bound

Session 3067. Status: **accepted**. Amends ADR 8512, whose consequences owed "a census of mesh demand over the
corpus at 1:1". `MAX_MESH_POINT_TESTS` stays 2^32; no code changes.

## Context

ADR 8512 sized the bound on a time ratio, not on what documents ask for. `group_cost`'s 2^35 was sized by a census,
and this is the same census for meshes: how much do the meshes real files paint ask of `Triangle::paint`?

## Method

- **The documents.** Every file under the corpus cache (`safedocs`, `openpreserve`, `tika-issue-tracker`), the
  veraPDF corpus, pdf.js's test files and `doc/corpora` whose bytes contain `/ShadingType 4` to `7`, found by `rg`.
  Types 4 to 7 are streams, and a stream's dictionary is never inside an object stream, so the scan misses none.
  616 candidates.
- **The run.** A throwaway binary on `main` at 4151a132f opened each one, interpreted each page (the first 40 of
  longer files; 98 files were longer) and drew it with `render-cpu` at 1:1. `admit_mesh` printed each demand it was
  asked to admit, so what is counted is what `mesh_demand` counts, `/AntiAlias` bands included. 180 s and two
  threads per document, six at a time.

## Result

| | |
|---|---|
| documents walked | 616: 615 finished, 1 timed out (`safedocs` `0300751.pdf`, at 180 s) |
| documents painting a mesh | 548 (278 `safedocs`, 259 `tika-issue-tracker`, 62 pdf.js, 1 `openpreserve`, 1 `doc/corpora`) |
| meshes painted | 33 906 |
| median, p90 | 83 241, 796 246 |
| largest | 8 325 190 (`safedocs` `1284179.pdf`): 1.94 × 10^-3 of 2^32 |
| within 1/16 of the bound (past 2^28), past it | 0, 0 |

The five largest demands are all under 2 × 10^-3 of the bound. No document in the set was refused, and the
largest mesh any file asks for is about 500 times smaller than the bound.

## Decision

The bound stands. The census does not size it, as it sized `group_cost`: nothing real comes near it, so it rests on
ADR 8512's time argument, and that argument holds because the bound's only work is refusing hostile meshes. A
lower bound would be a guess tuned to this set; a larger one would let a hostile stream run for minutes.

## Consequences

- ADR 8512's owed census is done; its consequences carry the amendment line.
- The figure is at 1:1. A zoomed page scales the demand by the square of the zoom, so the largest real mesh reaches
  the bound near 22× zoom. That is the same choice `GroupsTooCostly` made, and it is not changed here.
- The timed-out file is not counted. It drew eleven pages without asking for a mesh and ran out of time on the
  twelfth; it was neither refused nor measured.
