# 3478 — Signed forms, redaction and slow files

2026-12-29, `pdf-viewer-lane4`, `round-3478`, on `a4b37efbe`. Ten findings that were open, in the order the brief gave them.

- **A field an update left showing other words than its value is said** in the signature's report, and refuses nothing (3378-N01, the rest
  of 3363-N01; [ADR 11180](../adr/11180-a-field-an-update-left-showing-other-words-than-its-value-is-said.md)). Of 481 widgets in 1345
  signed files, 480 show their value; the one other shares its name with a signature, and each widget is asked by its own type since.
- **An outline that clips is cut under a redaction** as a fill is; a rectangle that clips stands (3406-N01;
  [ADR 11181](../adr/11181-an-outline-that-clips-loses-its-part-under-a-redaction.md)).
- **The operators that placed what a redaction took go** where nothing left rests on them (3420-N01;
  [ADR 11182](../adr/11182-the-places-of-what-a-redaction-took-go-with-it.md)).
- **A list's `/I` or `/TI` in an object of its own** is judged by the field's value (3383-N01;
  [ADR 11185](../adr/11185-the-items-chosen-may-be-an-object-of-their-own.md)).
- **Forty forms that only set a colour are decided once each** (3392-N01, in part;
  [ADR 11184](../adr/11184-a-form-that-only-sets-a-device-colour-marks-nothing.md)).
- **A large page that cannot be divided is not planned**, and shows its share from the start: 200 MB of `0 g` took 25 to 29 s and takes 14
  ([ADR 11183](../adr/11183-a-stream-without-a-q-is-not-planned.md)).
- **Two supplied documents that import each other** are cut where the chain closes (3392-N02;
  [ADR 11186](../adr/11186-an-imported-page-is-known-again.md)).
- **Text in a tiling cell** is kept in a pictured page by the cell's own clips (3436-C10;
  [ADR 11187](../adr/11187-text-in-a-cell-is-asked-of-the-cells-own-clips.md)).
- **A name a mount lists is cut to 255 bytes**, its extension and number kept (3401-N02), and `tools/batch.sh gates --list` works where
  `scratchpad/` exists (3401-N03).
- **Left.** Letters drawn as shapes in a field are not read back. A `cm` outside a `q … Q` stays after a redaction, and nothing in a tiling
  cell is asked. A fan-out of forms with `cs`, `gs` or marked content in them still ends only when the person stops it. A stream with a `Q`
  that cannot be divided still shows no share while it is planned. The seams of a cut clip were looked at on the processor's renderer
  alone.
- **Question.** None; Q2959 is unused.

**Gates.** The whole tests of `pdf-model`, `pdf-signature`, `viewer-core`, `pdf-transform` and `pdf-vfs` ran once: 7324 green and one red, a
test whose fixture relied on `0 g` being read at every placement. The fixture was changed, and `viewer-core` and `pdf-transform` are green
whole after it (1961). 281 tests of `pdf-archive-convert`, chosen by subject, green; the engine's tests green. Clippy with warnings as
errors, rustdoc, the Windows lint, the format check and the fuzz targets' check exit 0. Conformance ran 609, four red. Two were this
round's and are green. `every_citation_names_a_clause_that_exists` names §12.7.4.4 in `form_subset.rs`, untouched here, and is red.
The teaching stamps are red for stages that were stale before; the sixteen that this round's product code touches were read and stamped.
`launch_path` ran once: 46 of 48 figures in their bands, and the first frame's instructions of `PDF20_AN001-BPC.pdf` (9451, band 9764 to 9962)
and `xfa_filled_imm1344e.pdf` (3031, band 3131 to 3195) below theirs, the two rows Q2949 asks about. Its first try had waited ten
minutes for the graphics device in vain. Seven of the new tests were seen red on the old code and an eighth never ended there; the one for
a field's words was not run against it. No other walk ran.
