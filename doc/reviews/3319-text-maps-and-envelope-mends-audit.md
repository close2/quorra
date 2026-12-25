# Review 3319 — The mends on text maps and the envelope

2026-12-25. A read-only audit of the mends of round 3311 on round 3300's draft: two local commits on `975a02a2b`, with ADRs 10098 to
10101, 10103, 10104 and 10150 to 10152. It answers review 3309. It was read in the worktree `pdf-viewer-audit3319`. Nothing was built or run; the
findings rest on the code read, and each names the test a fix round writes first.

**The patch may be gated as it stands. It is better to mend C01 first**: the change is small, and without it documents that converted
before are refused under four profiles. C02 should be mended before the patch lands. No finding is high.

| id | severity | what | group |
|---|---|---|---|
| 3319-C01 | medium | The rule on dingbats' names misses real ZapfDingbats fonts, and the two routes to a character disagree on them | G1 |
| 3319-C02 | medium | A map written again drops the pointer to a base this reader did not read, and does not say so | G2 |
| 3319-C03 | low | U+FFFD from a published base of the font's `/ToUnicode` still counts as the file's word | G2 |
| 3319-C04 | low | A glyph name `uniFFFD` ends the search on the route by names | G1 |
| 3319-C05 | low | An `/ActualText` under a tag that is neither `Span` nor `Artifact` hides a loss | G3 |
| 3319-C06 | low | The rule for code 32 is applied to Type 3 fonts only | G4 |

## The findings of review 3309, and 3300's notes

| item | verdict |
|---|---|
| 3309-C01 | Mended for the registered collection, simple and composite. The same table reached through `/UseCMap` is C03 |
| 3309-C02 | Mended, for ranges over singles and at both parts |
| 3309-C03 | Mended where the map is read once. Where it is written again, the reason is lost: C02 |
| 3309-C04 | Mended: each of the three conditions can now fail, and a plant shows it for each |
| 3309-C05 | Mended in the checker and the converter |
| 3309-C06 | Mended in `decision.rs`; in the profiles the sentence reads the same |
| 3309-C07 | Mended: the test asserts the requirement and the reason |
| N1 | Mended for a sequence of the content; its tag is not asked (C05) |
| N2 | Mended by the hunk; see C06 |
| N3 | Mended for the program's own name; the encoding's name on the other route is C04 |

## One map from two

What was tried and holds: the map on top wins for a single over a range, a range over a single, and a range over a range (the first
in file order answers); targets of several characters and surrogate pairs are written as the reader read them; an entry of the base
that the two together do not answer is left out. Codes of different lengths can make the proof fail, for instance a base with one-byte
codes under a top with two-byte codes. The converter then writes the map of the shown codes, so no wrong character results. Past the
budget of the proof the same happens; only a font whose strings are unknown keeps its base's character, as ADR 10099 says. The one
input found that drops characters unsaid is a base that was not read (C02).

## The losses and the profiles

A document that converted before can now be refused in three ways. For a `dvips` font whose glyph names are labels, and for a U+FFFD out
of Adobe's tables, that is right: the archive would have stated a character nobody stated. For the fonts of C01 it is wrong. A code
that a published base maps to U+0000 is now found at Level U; that is right too. No loss was found named twice.

## The hunk for `show.rs` and the join with round 3293

Round 3293's function skips a Type 3 font at its first line, in a `let` with `Font::Program(program)`. The hunk was made against the
older shape and does not apply to it; the draft says so. The join is to match on the font inside the loop. `text_layer.rs` leaves out a
piece whose code is noted as assumed, so the hunk does what ADR 10152 wants there.

## The draft's own doubts

| doubt | verdict |
|---|---|
| 1. The held-face walk may be red | Stands. `machine_face_left` also names a face no route could write for every shown code, so a red line may be a font whose characters Liberation Sans lacks. Read the reason before judging |
| 2. Numbers of `archive_corpus` may move | Right, and C01 is one cause that is a fault. Look for ZapfDingbats fonts among new losses |
| 3. A rewrite past the budget keeps the base's character | A stated choice, and the smaller harm. Accepted |
| 4. `ProgramText` is larger | Not judged: it is a number to be measured |
| 5. An embedded ZapfDingbats program is known by `/BaseFont` alone | Confirmed, and worse than said: C01 |

## Tried and not filed

- A form shown once inside a replaced sequence and once outside: `TextStart` keeps the two apart.
- Sequences nested past the survey's depth count as not replaced, which errs on the side of a loss too many.
- A name of several characters with a placeholder in it (`uni00000041`) still hides the program's `cmap` entry. No producer is known
  to write one.
- `ToUnicode`'s field comment says the reason kept is the first from the top; it is the deepest. Named under C02.
- At part 2 a code under a replacement text gets U+FFFD at no loss: argued in ADR 10150, and the clause asks a value.

## Read and not read

Read whole: `font_maps/to_unicode.rs`, `to_unicode.rs`, `to_unicode/unknown.rs`, `survey/begun.rs`, `survey/marked_content.rs`,
`archive_held_face_corpus.rs`, `show-hunk.patch`, ADRs 10098 to 10100, 10103 and 10150 to 10152. Read in part: `codes.rs` 1-720 and its
changed tests, `tounicode.rs` 60-1059, `placeholders.rs` 1-468, `font_maps.rs` 28-447, `stated.rs` and `loading.rs` around the
changes, `substitute.rs` 447-462 and 880-989, `machine_bar.rs` 1-140. Read as a difference only: `survey.rs`, `survey/fonts.rs`,
`table/fonts.rs`, `type3.rs`, `report.rs`, `made_symbolic.rs`, `archive.rs`.

Not read: `by_code.rs`, the rest of `settle.rs`, the envelope (3311 did not change it), the ledger rows beyond the changed notes, the
profiles beyond the lines on `unknown-character`, and round 3317's join. ISO 19005's text is not in the repository, so claims about it
rest on this tree's own reading. No file was converted.

## Fix groups

- **G1, what a name states** (C01, C04): `to_unicode.rs`, `loading/codes.rs`, `loading/opening.rs`, `substitute.rs`, ADRs 10098, 10151.
- **G2, one map from two** (C02, C03): `font_maps.rs`, `font_maps/to_unicode.rs`, `to_unicode.rs`, `to_unicode/unknown.rs`,
  `tounicode.rs`, `loading/codes.rs`, ADRs 10098 to 10100.
- **G3, replaced text** (C05): `survey.rs`, `survey/marked_content.rs`, ADR 10150.
- **G4, code 32** (C06): `show.rs` through the hunk, `tests/assumed_text.rs`, ADR 10152.

G1 and G2 share `to_unicode.rs` and `codes.rs`, and all but G4 share `tests/archive.rs`: one round takes them.
