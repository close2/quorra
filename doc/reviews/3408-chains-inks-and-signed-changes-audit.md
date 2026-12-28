# Review 3408 — Chains, inks and signed changes

2026-12-27. A read-only audit of rounds 3391 (`73e881f99`; ADRs 10498, 10499 and the corrected 10470 to 10472), 3396 (`0c26da5d4`; ADRs
10522 to 10528) and 3395 (`33db7658b`; ADR 10514 and the corrected 10388 to 10390), in the worktree `pdf-viewer-audit3408` at
`33db7658b`. Nothing was built or run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3408-chains-inks-and-signed-changes-audit/findings.json). **0 high, 1 medium, 5 low.** By reading,
nothing found stands in the way of the gates.

| id | severity | what | group |
|---|---|---|---|
| 3408-C01 | medium | A producer's map with one unread entry switches ADR 10514 off, and the report says nothing | G1 |
| 3408-C02 | low | A last update's damaged array is passed over for an earlier update's object, and nothing is said to have changed | G2 |
| 3408-C03 | low | A long chain of maps is read again for each font that names it | G1 |
| 3408-C04 | low | An image's colour space is parsed at each mark to ask about an unread intent | G3 |
| 3408-C05 | low | Judgements of the source name objects by numbers the file written whole does not keep | G4 |
| 3408-C06 | low | The sentence on a replaced destination names a profile that was not written | G5 |

## The two that matter most

**3408-C01.** ADR 10514 puts a map beside names that select glyphs, so that they do not speak for characters. Where the producer's own
map holds an entry this reader could not read, no map can be written, since that entry may name the code. The function then gives the
same answer as for a font that needs none. Text can read otherwise in the archive than in the source, and the report says nothing.

**3408-C02.** ADR 10499 refuses an object the updates wrote unreadably. It learns of a damaged writing that is newer than the one found
from a list of damaged dictionaries. An array is not in it. With two updates, the first repeating the signed object and the second
writing a damaged array, the comparison finds no change at any level.

## The doubts of the drafts

**3391.** The second parse in `found_at` is acceptable: it is asked only of a changed object that reads as null or was found away from
its entry. The comment on `WAYS_THROUGH` is a matter of wording.

**3395, doubts.**

1. `text-as-image` alone refuses: sound. Each shipped profile that names it also takes the picture's losses, and the refusal names the
   loss.
2. U+FFFD for a code nothing states: right by §9.10.2, and the report names the font. C01 is where it is not reached.
3. A map that nothing references: harmless.
4. The cut at 256: sound as a refusal; its cost over many fonts is C03.

**3395, new findings.** The second is so (`3395-N02`, open): in `redrawn/written.rs:271` a code that only a map past the cut names takes
its glyph name's character, and `lost` does not count it; in `unknown.rs` it becomes U+FFFD and is said. `of_the_nearest` serves both.
The fourth (`3395-N04`, open): by reading, no loss of content was found in `written_whole`. It drops what neither the catalog nor the
information dictionary leads to. A check would be one more pass over the objects, with the assembly's map of numbers. C05 is beside it.

**3396, doubts.**

1. Sound: the clause decides.
2. Not so as written; see C04.
3. Holds for this reader, which composites in no RGB intent. No test shows it.
4. So; see C06.

## Attacked, and held

- **Signed changes.** What an unreadable entry, an honest entry some bytes off, a moved `/Root`, or a file whose catalog is found by a
  scan does to the comparison; `shown_otherwise` only reports and refuses nothing.
- **The update read back.** Numbers, nulls, `/Length`, streams, the encryption dictionary's own entries; chains and rings of references.
- **Fonts.** The retyped font is compared glyph by glyph and advance by advance. The standard fourteen and nonsymbolic fonts do not
  count as assumed, so characters the file states are not replaced by U+FFFD.
- **Colour.** The reserved names agree with §8.6.8 and §8.9.7 in the reader and the survey. Paths, text, stencils, images, shadings,
  uncoloured tilings, group spaces and imported pages all ask the intent. A JPEG 2000 image with no `/ColorSpace` asks nothing, and that
  is consistent: its fallback space is not read under the intent even where the intent is sound.
- **The join.** `repairs.rs`, `decision.rs` and `report.rs` hold what each round added; no silent wrong merge was seen.

## Doubts not filed

- `form.rs:601` (`Above::stated`): in a ring of `/Parent`s, what an inner field is said to inherit depends on which was asked first, and
  a `/Parent` written as a direct dictionary is not followed though the model's reader follows it. Both need a malformed signed file, and
  no wrong verdict was traced from either.
- Whether §7.4.9's fallback to a device space should be read under the intent is older than these rounds.
- Tests that are green without their fix, as the drafts say themselves: the guards of 3394-C07,
  `a_page_that_paints_what_an_unread_intent_decides_is_told` and `a_value_many_fields_inherit_is_followed_once_for_all_of_them`. They
  guard; they do not show the mend.

## What was read, and what was not

Read whole: `revision/form.rs`, `numbered/links.rs`, `numbered/read_back.rs`, `redact/type3.rs`, `document/repair.rs`, and ADRs 10388,
10498, 10499, 10514 and 10522 to 10528. The whole diffs of 3396's source, and of the converter's and `pdf-signature`'s source.

In part: `revision.rs`, `revision/filling.rs` and `reach.rs` around the changes, `numbered.rs` but for 640 to 860,
`to_unicode/{beside_encoding,said,unknown,by_code,added}.rs`, `redrawn/written.rs`, `sites.rs`, `content/colour.rs`, `image/jpx.rs`,
`parser.rs`, `xref.rs`, ADRs 10470 to 10472, and the added tests of 3391 and 3395.

Not read: ADRs 10389 and 10390, the bodies of most of 3396's tests, `archive_machine_face_renamed.rs`, `file_structure_rows.rs`, the
three rounds' history records, the ledger's changed rows, and `doc/pdf-a-mitigations.md` beyond its diff. The long quotations of the
ADRs were looked up in the standard by a script, which found two and both verbatim; short ones and those in code were not.

## Fix groups

No two share a source file.

1. **G1, the map beside the names** (C01, C03; `3395-N02` belongs with it): `to_unicode/beside_encoding.rs`, `to_unicode/added.rs`,
   `font_files.rs`, `font_files/type1_names.rs`, `fonts/assumed_names.rs` and `sites.rs` of `pdf-archive-convert`.
2. **G2, the comparison** (C02): `revision.rs` of `pdf-signature`, `document/repair.rs` of `pdf-syntax`.
3. **G3, the intent heard** (C04): `content/colour.rs` of `pdf-model`.
4. **G4, the file written whole** (C05; `3395-N04` belongs with it): `numbered.rs` and `numbered/read_back.rs` of `pdf-archive-convert`.
5. **G5, the replaced destination** (C06): `rejected_destination.rs` of `pdf-archive-convert`.
