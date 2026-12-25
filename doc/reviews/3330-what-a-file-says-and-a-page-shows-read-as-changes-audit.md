# Review 3330 — What a file says and a page shows, read as changes

2026-12-25. A read-only audit of train W at `1c6e028a2`: `59182da72` (3294, the owner's answers), `934659178` (3325), `d015a0552`
(3322), `c117c651a` and `1c6e028a2` (3317), and their joins with one another and with train V. Nothing was built or run; the findings
rest on the code read, and each names the test a fix round writes first.

**Nothing here holds the train.** No finding is high. The one medium loses words a file states from under a page kept as its picture,
and it needs an unusual `/ActualText`. The kept Type 3 readings and the loading record are sound as read. The bounded comparison of
signatures never reads as unchanged or permitted. The four answers of the owner are built as they were given.

| id | severity | what | group |
|---|---|---|---|
| 3330-C01 | medium | One U+FEFF in an `/ActualText` takes the whole replacement out of the text under a picture, and the file is said not to state it | G1 |
| 3330-C02 | low | Where the machine's face is owed a `cmap` that cannot be written, the document is refused and the shipped face is not tried | G3 |
| 3330-C03 | low | At Level A a glyph name such as `uniE001` still brings a private-use value into the map, and the output is refused | G2 |
| 3330-C04 | low | A range split around a placeholder maps codes the clause leaves undefined, and the proof does not ask | G2 |

## The questions of the brief

**The joins.** `content.rs`, `run.rs`, `run/graphics.rs`, `run/operands.rs`, `document.rs`, `document/objects.rs`, `show.rs` and
`ledger.rs` are touched by two or more commits. No join was found wrong. A run with a ledger never replays a glyph. Without one, the
text entries come from the show and not from the glyph, so a replayed glyph has the same text.

**Kept Type 3 readings (ADR 10186).** No two shows with one key and two pictures were found. The key holds the glyph's object and the
identity of its resources, and keeps both alive. The closed list of acts was compared with the operator loop, act by act: path
building, `d1`, `q`, `Q`, `cm`, the charge for a fill, the order of admission, nesting and the operation count.

**The alpha source.** No case can matter. No act changes `alpha_is_shape`, and the reading in force when the glyph begins is the
state's. The call only settles a range earlier than `settled_readings` would, by the same join. Both routes make it.

**What a thread is loading (ADR 10184).** A cycle, a load that ends in an error and a load inside a load of another document behave
as with the map before. A caught panic leaves its entry behind, as it did before.

**The bounded comparison (ADR 10160).** `NotReadOneWay` is an error of `Comparison::of`. In the window it becomes `NotCompared` or
`NotExamined`, and the view of the signed revision does not open; neither says unchanged or permitted. If the current document had
read too much for other reasons, a fresh reader is asked once. Large honest files stay inside the bounds: one reading of each object
comes to about the file, and what object streams decode to is counted apart.

**The owner's answers (3294).** A2757, A2715, A2689 and A2768 are met, no narrower and no wider. The bands of A2768 are not taken yet,
and the walk says that it judges no clock until they are.

**The machine's face.** `fsType` is asked before the form, on each route, and a composite font's no-subsetting bit is obeyed. A
modified copy keeps none of the face's names, now also when only its `cmap` changed. Widths are restated and read back.

## Findings of earlier reviews

| item | verdict |
|---|---|
| 3296-C01, C02, C03, C05 | Mended: the sources have one order, and a map is read with its base |
| 3296-C04 | Mended for both sentences. The statement page still counts without naming fonts, which round 3328 has |
| 3296-C06, C07 | Mended: `--font` serves a font without a descriptor, and form and licence are told apart |
| 3296-C08 | Mended by the held-face walk; see 3330-C02 for what it does not call a fault |
| 3296-C09, C10 | Mended |
| 3296-C11 | Open, with round 3328 |
| 3309-C01 to C07 | Mended |
| 3319-C01 to C06 | Mended. 3330-C03 is a neighbour of 3296-C05 |

## Tried and not filed

- `derive_one` writes the shown codes only, so what a producer's map says of codes no page shows is gone without a word. No text of the
  archive changes by it.
- A map rewritten over a base that cannot be read loses its `/UseCMap` unsaid: ADR 10174 states it, and round 3328 has it.
- Two codes for one character at two widths (`twin_codes`) under the machine's face: the read-back is made without the restated
  encoding. The outlines are the same, so it cannot pass a wrong font, and a symbolic one failed under the shipped face too.
- A pattern's cell inside a remembered glyph spends the list's budget: the rest of that one glyph is still drawn, on a page already
  reported as cut.
- `Reading::bytes` does not count nested dictionaries. The bound on what is held is then looser than it says.
- What is read before two states of a signed file are compared has no bound: ADR 10160 says so itself.

## Read and not read

Read whole: `run/remembered.rs`, `text/type3.rs`, `run/steps.rs`, `run/xobject_ops.rs`, `run/graphics.rs`, `run/compat_type3_ops.rs`,
`revision/reading.rs`, `to_unicode/by_code.rs`, `to_unicode/unknown.rs`, `machine_bar.rs`, `from_machine.rs`, `from_operator.rs`,
`photographed/pieces.rs`, ADRs 10018 to 10021, 10074 to 10077, 10098 to 10104, 10150 to 10152, 10160, 10172 to 10175, 10184 and 10186.
Read in large part: `run.rs`, `show.rs`, `ledger.rs`, `readback.rs`, `revision.rs`, `revision/reach.rs`, `loading/codes.rs`,
`tounicode.rs`, `to_unicode.rs`, `placeholders.rs`, `font_maps.rs`, `truetype_cmap.rs`, `text_layer.rs`, `envelope.rs`,
`machine_bands.rs`, `bands.py`, `bands.sh`. Read as a difference only: the other sources of the five commits.

Not read: most changed tests, the profile files, the ledger's rows, the rest of `fonts.rs` and `prepare.rs`, and the four commits of
train W on windows and edits. ISO 19005's text is not in the repository, so claims about it rest on this tree's own reading. No file
was converted, and no licence of a real face was looked at.

## Fix groups

- **G1, the text under a picture** (C01): `photographed/text_layer.rs`, `photographed/pieces.rs`, `the_picture_is_always_had.rs`.
- **G2, the map that is written** (C03, C04): `to_unicode.rs`, `to_unicode/unknown.rs`, `to_unicode/placeholders.rs`,
  `tests/archive.rs`. After round 3328, which works on the rewritten maps.
- **G3, the machine's face with a `cmap`** (C02): `fonts.rs`, `machine_bar.rs`, `prepare.rs`, `archive_held_face_corpus.rs`,
  `archive_machine_face_renamed.rs`.

No two groups share a file.
