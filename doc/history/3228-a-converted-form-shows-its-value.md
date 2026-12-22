# 3228 — A converted form shows its value, and a clean file costs one walk

2026-12-22, `pdf-viewer-lane7`, `round-3228` on land-P `cb17aea80`. The converter's findings of review 3219 and 3194-O03.

- **Forms (C01, ADR 9773).** Under `/NeedAppearances true` a stated appearance is written with its field's value laid out
  by the function the window uses. ADR 1257 section 2's second bullet is superseded. The test that held the old reading,
  `a_widget_the_producer_gave_an_appearance_keeps_the_producer_s_bytes`, is now
  `a_stored_appearance_without_a_value_region_keeps_its_marks_beside_the_value`.
  A `q` or `Q` the replaced region held is put back; the first corpus run found that, on pdf.js's `issue19389.pdf`.
- **Costs (C02, C04, C05, C06, C11, C15, C17; ADR 9774).** Packet reads for 240 packets 144 240 to 960; program loads for
  64 fonts 2 080 to at most 256; comparisons for 80 claims 3 319 to at most 320; property lists and the pages' reach grow
  with the file and not with its square. Thirty fonts restating one program alike name one stream, not thirty.
  A default written on pages that inherit a direct dictionary is refused past 32 MiB of copies.
- **Stream writers (C03, C10; ADR 9775).** A CID-keyed program is made from whatever else restated it, and a re-encoded
  metadata stream keeps its packet's edits.
- **Report (C07, C08; ADR 9776).** The conversion names where a reading stopped, and a loss asks for its own rewrite.
  C08's consequence was partly wrong: the settling conversion had repaired the image, and only the report was silent.
- **Structure (C13, C14, C16, C18; ADRs 9777, 9778).** No role map entry for a type the namespace leaves unmapped; one
  action object has one tail; a recovered page inherits from the nodes the reader came through; a `/K` array that is an
  object is read.
- **Derived pages (C09, 3194-O03).** An annotation's `/BM` paints its appearance on an appended page, and a membership
  dictionary written in place hides what one that is an object does.
- **Siblings fixed.** `compact_reals` (C03); `value_pages`, `bound_name_pages` and `as_drawn`'s proof (C17); a survivor
  followed by itself (C14); a direct page naming another parent (C16); indirect integer leaves (C18). The other `/K`
  walks, in `languages` and `removed_structure`, already read an array that is an object.
- **Red first.** Every new test failed on the old code, except C07's, whose fields it does not have, the procedures'
  bound, whose function is new, and tests that hold behaviour that did not change.
- **Teaching.** `how-a-document-becomes-pdfa.md` was read whole and its example run again; stages 3 and 5 gained a
  sentence for ADRs 9773, 9775, 9776 and 9777. Its stamps wait for the merged tree: they also cover files land-P changed.
- **Not done.** 3219-C12 was not in the brief. No owner question (Q2729 unused); ADRs 9779 and 9780 unused.

**Gates.** One run of `final.sh` on the final source: fmt, clippy, bins, the Windows lint, nextest (5 788 passed, 52
skipped), rustdoc, fuzz check, both archive corpora, both `pdf_ua_claim` and `turn_path` 0; the audit difference failed 0,
expected 0. Conformance 100: 571 of 572, the one failure the teaching stamps named above. `launch_path` 101, and 101 on the
base: five rows stand outside their bands on both at the same counts, and the sixth, a resident high-water of 13.496 MiB
under a floor of 13.500, moves between runs (13.555 on the base). Against the base no line of either archive corpus moves.
The `records` test alone 0.
