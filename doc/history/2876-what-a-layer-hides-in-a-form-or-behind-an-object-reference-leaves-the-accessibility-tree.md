# 2876 — What a layer hides in a form or behind an object reference leaves the accessibility tree, and §11.5.3's departure read again

Lane 3, in `pdf-viewer-lane3` (`main` at `f0407f4dd`). A clause round on ADR 7189's recorded limit and §11.5.3's departed row.

**The reading.** Table 93 skips a form whose `/OC` is off "as if there were no Do operator to invoke it"; §8.11.3.1 skips a
`Do` inside a hidden section the same way; §8.11.3.3 hides an annotation whose group is off. Nothing such an object holds is
interpreted, so interpreting it to find its sequences would cut across the drawing's `shall`; what the page can state is the
skipping, by the object skipped — which is what Table 357's `/Stm` and Table 358's `/Obj` name (ADR 7213).

**The construction.** `pdf-model`'s `Interpretation::hidden_objects`: every form or image `XObject`, appearance stream and
annotation §8.11 hid every time the tagged page met it. The interpreter records each meeting, shown or hidden; one shown
meeting makes it shown, in either order. `viewer-core`'s `ContentItem::hidden_on` reads it: a sequence whose `/Stm` names a
skipped object, and an object reference to one, are hidden, and `withhold_hidden` drops an element all of whose items are.
Tree before: `Chapter | Shown | Inside a form | An object | A note`; after: `Chapter | Shown`; `SetGroup` on gives back all
five, the form's `P` named `Inner`. Hosts follow unchanged; nothing new is interpreted, so drawing, extraction and redaction
do not move. Untagged pages record nothing. Left by "stated, never inferred": a form nested in a skipped form, and a sequence
whose `/K` states no `/Stm` though it lives in a form.

**§11.5.3.** Holds as argued. The colorimetric sentence is unexecuted by the owner's A23 (ADR 2552). No record since then
that cites it or the clause retracts, narrows or reopens it, no flag choosing the clause exists, and no erratum touches the
sentence. ADR 5982 says what would close it: the owner's word alone. One sentence of the note was imprecise:
`Press::luminance` has one drawing caller, asked of `device_ink_press`, whose answer is `Luminance::device_ink`. It now says
so. No ADR was written: the argument has not changed.

**Ledger.** 14.8.2.4 stays `implemented`, with ADR 7213 and two tests added. 11.5.3 stays `departed`, with one sentence of
its note corrected. Teaching: these were re-read whole. The selection walk: the whole walk and stages 1–5. The page walk:
the whole walk and stages 2, 3 and 7. The form walk: the whole walk and stages 3 and 5. The glyph walk: the whole walk and
stage 3. The selection walk's stages 2 and 3 were corrected (`hidden_objects`, what `withhold_hidden` reads); all were stamped.
After the doc fix below, the stages resting on `report.rs` were re-read and stamped again: the selection walk's whole
walk and stages 1, 2 and 4, and the page walk's stage 3.

**Gates.** `final.sh` ran over the two crates and their 30 reverse dependencies with one stamp. These stages exited 0: fmt,
clippy, bins, windows, nextest (9059 of 9059), fuzz, `pdf-model` corpus, raster_golden and drawn_while_read. doc exited
101: rustdoc read the `[i]` inside a quotation in `hidden_objects`' doc as a link. It was escaped as `\[i]`, as the file's
other quotations are, and fmt and doc were then rerun on that source: both exited 0. The other stages ran on the source
before that one-character doc-comment change. conformance exited 100, and its one failure is this paragraph's
placeholder. `audit-diff` reports failed 0 and expected 0. Conformance rerun on this record: 0.

**Left, in order.** Following indirect matches in the merge (ADR 7190, waits for lane 6's `merge.rs`). A sequence in a form
nested inside a skipped form (ADR 7213 §3).
