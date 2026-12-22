# 3195 — A redacted XFA value leaves every packet

2026-12-22, `pdf-viewer-lane7`, branch `round-3195` on `land-O` `90b3c2fb6`. ADRs 9645 to 9652; no question. Lane 7, XFA:
review 3194's O01, O02 and O07, review 3173's S04, S05, S12 and S13, and what round 3190 left. The tests that ask old
code's own functions were run on the old source and failed there; those of S05 and S13 ask for what the old source lacks.

- **O01** (ADRs 9645, 9646): a field's name has to be one field in every packet, or the XFA resource goes whole: views that
  leave part of the template out, other siblings in the `form` packet, a counted instance, another instance kept, a nameless
  field the path misses. After the splice each removed value is looked for in the rest: `form` text the template does not
  state, data no field shows, a second `value`, `variables`, comments, and every other packet in both forms of `/XFA`.
- **O02** (ADR 9647): two bindings share data where one element holds the other, so a field bound to a button's value is
  seen; a field with no widget is asked as well.
- **O07** (ADR 9651): the attribute matches run before the page background is merged.
- **S04, S13** (ADR 9648): an unstated index is that of the step's own level (Example 3.41); `.*` is refused by name, and a
  relative index in a qualified path. `FormError` has two variants more: `PDFVCF31`, `PDFSCW05`.
- **S05** (ADR 9649): one bound for a form's lookups, a packet's prototype references, and a layout's targets.
- **S12** (ADR 9650): `\.` and `\-` are read as part of the name by one splitter; a stray backslash is refused by name.
- **Left by 3190** (ADR 9652): bound items' values, several choices and every chosen value a save writes go through the bind
  picture; a picture that does not decode is charged to its page's budget, and a GIF what its images drew.
- **Census** (`xfa_page_one_census`, corpus and linked): 86 documents, its output the same before and after, byte for byte;
  every command of the 56 documents that convert is the same too. No line moves.
- **Cost.** A redaction now loses the XFA resource where it was spliced before: a listed view that leaves something out,
  and a short value ("1", "Yes") that stands elsewhere by chance. The report says why.
- **Left.** An empty `<some/>` under a multiple-selection list binds no group, so a save leaves it and appends a second
  (3195-S1); Exif orientation in a JPEG or a PNG.

**Gates.** `final.sh` over `xfa-form`, `pdf-model` and every reverse dependency (33 packages), on `land-O` `90b3c2fb6`, not
on `main`'s tip; the stamp equal at start and end: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10599 of 10599),
rustdoc 0, conformance without `records` 100 (571 of 572), fuzz 0. The one red is `teaching`'s stamps, red on the base:
the one stage that rests on files of this round, `how-a-page-lands-on-the-screen.md` Stage 7, is red for five others as
well, and none was restamped. `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read` with their ignored walks: 0.
Then `records` alone: exit 0.
