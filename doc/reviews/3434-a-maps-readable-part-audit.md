# Review 3434 — A map's readable part, read as a change

2026-12-27. A read-only audit of round 3409 (`40aea24ea` on train AA), which mends review 3408, and of `r3409/for-3392.patch`, which goes on top
of it. It was worked in the worktree `pdf-viewer-audit3434`. Nothing was built and no test was run: the findings rest on the code read, and each
names the test a fix round writes first.

Findings: [findings.json](3434-a-maps-readable-part-audit/findings.json). **0 high, 1 medium, 5 low.**

| id | severity | what | new here | group |
|---|---|---|---|---|
| 3434-C01 | medium | A source's judgement laid over the copy has its places renumbered and not `named`, which the repairs read | no, but said to be mended | G1 |
| 3434-C02 | low | What was not read of a map past the first stretch of its chain is not said | in part | G2 |
| 3434-C03 | low | Past the reader's depth, a placeholder no longer replaces what the base states | no | G2 |
| 3434-C04 | low | A string object, or a string in an object not sought, still passes for an unread writing | yes | G3 |
| 3434-C05 | low | Without `for-3392.patch` the statement page names two rows' losses without font or count | yes | G4 |
| 3434-C06 | low | A number written in a finding's words is not translated | no | G1 |

**The patch may be gated as it stands.** Nothing found makes a file come out worse than before it, but for the vaguer statement page of C05, which
`for-3392.patch` mends. C01 is 3408-C05 half mended, so that finding should not be closed until C01 is.

## 3434-C01, the one that matters

A judgement holds what failed twice: the first thirty-two places, for a person, and `named`, every object and place, for the repairs. `renumbered`
translates the first. `sites::objects_named` and `sites::places_failed` read the second. So the report is right and the repair still
goes to the source's number in the copy, where another object stands. The test fills the first list only and cannot see it.

A place whose object the copy does not hold now names none. Several rows read "no object" as "in the page, or in the trailer", and
`untyped_metadata` refuses on it. The mend has to keep the two apart.

## What of review 3408 is mended

| 3408 | verdict |
|---|---|
| C01, a map not read whole is not kept in silence | mended for the first stretch of a chain; C02 is the rest |
| C02, an unreadable newer writing | mended; C04 is honest files it still refuses |
| C03, a chain read once for each font | mended: each stretch is kept for the file, and a ring ends |
| C04, the output intent's memory | mended |
| C05, the file written whole | the reading back is sound; the numbers are half done, C01 |
| C06, the sentence for a supplied profile | mended |

## Attacked and held

- **The reading back of a file written whole.** Reals, names, strings, null entries, references to null, `/Length`, the `/Crypt` stage, links,
  and an information dictionary written directly or moved. No honest file was found that fails it.
- **The memory of the output intent.** Its key holds the resources' map, the intent, the CMYK group, the grey, the separations and the entry itself.
  It lives for one interpretation, and an imported page takes it away and puts it back, so no other page or intent can answer.
- **The chain.** It ends at a ring, at a null and at both bounds, and the bounds are said.
- **Text shown in mode 3 under a stand-in face.** The stand-in gives measures only, and widths and texts are compared for all 256 codes after it.
- **The replaced destination profile.** Whose profile was written, and whether the marks decided, are said only where they are so.
- **The profiles.** Three take the counted character and four stop by default and say so. `derive-attachments` and
  `factur-x` say nothing of any font row, as before.

## The draft's own doubts

1. **An operator's own profile without an answer at the refiling row now refuses.** Sound: every new loss of a document is
   treated so, and the refusal names the loss and the font.
2. **Which font meets the 64 MiB depends on the order of the fonts.** Acceptable: the order is the file's, the answer is the same each time, and what was
   not read is said.
3. **An entry that leads to no header.** Sound against §7.5.6, "the most recent copy of each object shall be the one accessed from
   the PDF file": what is found elsewhere is believed unless an unreadable writing stands after it.
4. **`picture:page` after `discard` at the refiling row.** Unchanged behaviour. No test has it for a counted character.

## The tests

Read, not run. Three are weaker than they look: the test of the renumbered judgement (C01);
`what_looks_like_a_header_after_an_object_is_no_newer_writing`, which holds the dictionary case only (C04); and nothing asks for the statement
page at the refiling and embedding rows (C05). A chain that is a ring, and an unread entry past the first stretch, have no test.

## What the other rounds must know (3417, 3422)

- A repair reads `judgement.named`. Until C01 is mended, its numbers are the source's wherever a judgement was laid over a file written whole.
- `UnknownByRow::at` answers nothing for a row it does not list. A new row with `unknown-character` goes there and in `CONDITIONAL`.
- `map_beside` answers for a map that was not read whole; `DerivedMaps.bases_left_out` is now `said`; a producer's map is a `chain::Stated`.
- `NamedSpace::told` is an `Option<Arc<[Told]>>`, and `named_spaces.rs` keeps the intent's answers by the `/ColorSpace` entry.

## Fix groups

- **G1**, the numbers of the copy (C01, C06): `numbered.rs`, `pdf-archive/src/finding.rs`, ADR 10388.
- **G2**, the chain and what is said of it (C02, C03): `to_unicode/{chain,beside_encoding,unknown}.rs`, ADRs 10390 and 10514. After G4.
- **G3**, a string that looks like a header (C04): `pdf-signature/src/revision/unread.rs`, its test file, ADR 10499.
- **G4**, what the two rows say (C05): land `for-3392.patch`, then one test under `state-every-loss`.

G2 and G4 both change `to_unicode/unknown.rs`, so they run one after the other. No other two share a file.

## Not read

ADRs 10388, 10390, 10499, 10514, 10523 and 10527 but for their changed lines and what a finding needed; `sites.rs`, `rewrite.rs`,
`prepare.rs`, `numbered.rs` and `to_unicode.rs` outside the changed functions and their callers; `font_maps/`; the teaching stages. No corpus file
was converted.
