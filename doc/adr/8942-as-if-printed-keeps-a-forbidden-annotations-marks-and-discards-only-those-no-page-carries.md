# 8942 — `as-if-printed` keeps a forbidden annotation's marks, and discards only those no page carries

> **Amended by ADR 9358.** `as-if-printed` now takes `tagging-of-preserved-marks`, so decision 4 below no longer
> holds at PDF/A-2b and part 4: a tagged document's marks stand on an appended page outside its tree (`doc/questions/A2596`).

Status: accepted. Session 3093. Extends ADR 2536's per-object `on-failure = "discard"` from the embedded-file rows to
the four forbidden-annotation rows, and applies ADR 1942's first decision to `doc/profiles/as-if-printed.toml` at those
rows. Clauses: ISO 19005-2 and ISO 19005-4 section 6.3.1, ISO 19005-2 section 6.3.3 (paraphrased: a conforming file
holds no annotation of the subtypes they list, and every annotation it holds states an appearance dictionary); ISO
32000-2 §12.5.5, §14.8.2.2.

## Context

`doc/todo/72` section 3 owed this item first: `as-if-printed` answered `annotations/subtype-defined-in-iso-32000-1`,
`…-32000-2`, `…/three-dimensional-only-in-engineering-files` and `…/file-attachment-only-in-embedded-file-files` with
`discard`, so the annotation went and so did everything it drew. `as-shown` keeps the drawing with `preserve` (ADRs
1099, 1123): the producer's normal appearance, placed where §12.5.5 places it, back on the producer's page or on an
appended one. ADR 1942's first decision is the owner's rule for every shipped profile: a profile is a lower bound on what
may be lost, so where the standard leaves a lossless answer and a lossy one, the profile picks the lossless one even
inside its bound. A printed page carries what an annotation drew wherever its Print flag is set, so `discard` lost marks
the profile's own yardstick keeps.

`preserve` alone could not replace `discard` there. A `preserve` that cannot compose an annotation's marks refuses the
whole conversion: an annotation stating no appearance stream of the producer's (`doc/questions/A48` forbids keeping a
picture this program drew), one stating no rectangle §12.5.5 can map onto, one on a page whose boxes cannot be read,
and every annotation of a tagged document whose profile does not take `tagging-of-preserved-marks` (ADR 3509). Each of
those converted under `discard`. And `on-failure` at these rows took only `stop`.

## Decision

1. **`on-failure = "discard"` at the four rows, per annotation.** Where the row keeps marks by `preserve` with
   `placement = "append"`, `discard` as the second step (`on-failure`, or `try = ["preserve:append", "discard"]`) takes
   the annotation whose marks no page can carry, named in the report on its own line of removed annotations with the
   sentence of the condition that failed, and in `xmpMM:History`; every other annotation's marks are kept as before.
   This is ADR 2536's construction: the alternative is taken for the object, never for the site. A row whose every
   annotation took it composes nothing and is answered by the removal, as an embedded-file row whose every file took
   `discard` is. `append-statement` after the keeping step stays refused by name, since the statement page lists no
   marks it did not keep.
2. **The row grants the removal's loss.** A row with that second step authorises `forbidden-annotation` as a `discard`
   row does, because the step takes the annotation itself. So section 6.3.3's appearance-dictionary row, which an
   annotation stating no `/AP` also fails and whose rewrite is the same removal, is answered by the same removal, as it
   was under `discard`. The row's own site is still answered by its `preserve` first.
3. **`as-if-printed` answers the four rows `preserve`, `placement = "append"`, `on-failure = "discard"`.** Its file
   attachment row keeps `keep-attachment = true`. `as-shown` keeps `stop`: its yardstick is the window, which drew the
   marks, and the cases the step takes are ones where the window drew something no page of the output would hold.
4. **The tagged document.** Without `tagging-of-preserved-marks`, which `as-if-printed` does not take, no page this
   level admits carries the marks outside the structure tree (§14.8.2.2), so each annotation of a tagged document takes
   the step with that sentence as its reason.

## Consequences

- An `as-if-printed` archive now carries the marks a forbidden annotation drew, back where the producer had them, and
  names the annotations whose marks it could not keep. The report's warning at the row says both.
- `RemovedAnnotation` gains `marks_not_kept`, a public field; the JSON report writes it as `marks_not_kept`.
- Taking `tagging-of-preserved-marks` in `as-if-printed`, so a tagged document's marks stand outside its tree on an
  appended page at 2b and part 4 rather than going, is left: it is a second loss the profile would grant, and paper
  carries no structure tree either, but it is a separate answer to argue.
- Tests: `tests/archive/marks_no_page_carries.rs`. The corpus verdicts are `doc/history/3093`'s.
