# 3190 — What the merge reads is found and bounded

2026-12-22, `pdf-viewer-lane7`, branch `round-3190` on `round-3181` `c84602fb6`. ADRs 9613 to 9620; no question. Lane 7,
XFA: review 3173's groups G1 and G4, and review 3169's group G2. Each finding had a test red on the old source, or for
G4 on the new source with the fix taken out.

- **S01, S06** (ADR 9613): an `exData`'s markup is held once however deep it nests; a prefix is resolved as it is read.
- **S02** (ADR 9614): inheritance is bounded in bytes. A sibling: a copied or inheriting `exData` lost its markup.
- **X04** (ADR 9615): the merge's lookups and the writer's moves are linear; steps and the values' text are bounded.
- **X07** (ADR 9616): a data group named as an exclusion group is its long format (Example 4.61), read and written.
- **X08** (ADR 9617): a data value enters the form through its bind picture (pages 176 and 527), so a saved one reads
  back.
- **X09** (ADR 9618): a page background's field binds by `dataRef` or `global`, after the foreground, from which it
  would otherwise have taken the value (page 271). A redaction counts such a field among those showing a value.
- **S07, S08, S16** (ADR 9619): a PNG is judged by its header's grid; a page decodes a picture once and all of them
  under one budget; a TIFF's `Orientation` turns it.
- **S11** (ADR 9620): the presence reading reads each text once and is bounded. Siblings: comment removal searched to
  the text's end at each comment, and the calls were followed by recursion.
- **Census** (`xfa_page_one_census`): the same documents generated and held before and after; in one, the order of
  three lines naming withheld scripts moves, since a page set's contents are now merged last. With every command of the
  56 converted documents compared, two move: `xfa_issue13679` and `xfa_issue13994`. In each the field `PageCount` in
  the page background binds `$.PGCOUNT`, so the data's one digit is drawn where the template's `##` stood (X09). Both are held to
  their producer's page, before and after.
- **Left.** `bindItems` compares stored text as written with a field's converted value; the writer writes a choice
  list's and a check box's value without the bind picture; a picture whose decoding fails is charged nothing; Exif
  orientation in a JPEG or a PNG.

**Gates.** `final.sh` over `xfa-form`, `pdf-model` and every reverse dependency (33 packages), on `round-3181`
`c84602fb6`, not on `main`'s tip, which that unlanded commit parts it from; the stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (10447 of 10447), rustdoc 0, conformance without `records` 100 (571 of
572), fuzz 0. The one red, `teaching`'s stamps, was red before the first edit and names the same stages now, none of
which rests on a file this round changed. `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read` with their
ignored walks: 0. Then `records` alone: exit 0.
