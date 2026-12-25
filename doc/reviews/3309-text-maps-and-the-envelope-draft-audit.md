# Review 3309 — The draft on text maps and the envelope

2026-12-25. A read-only audit of the draft of round 3300: one local commit, `2dd8baa68`, on `975a02a2b`, with ADRs 10098 to 10101,
10103 and 10104. It answers review 3296. It was read in the worktree `pdf-viewer-audit3309`. Nothing was built or run; the findings
rest on the code read, and each names the test a fix round writes first.

**The patch should not be gated as it stands.** C01 has to be repaired first, and it is a small change. C04 should be repaired before
its line in `tools/batch.sh` counts as a gate. The rest can follow.

| id | severity | what | group |
|---|---|---|---|
| 3309-C01 | high | A collection's own placeholder counts as a stated character: U+FFFD is written unsaid, or the document is refused | G1 |
| 3309-C02 | medium | Taking a placeholder out of a map brings back the value of its base that it had replaced | G1 |
| 3309-C03 | low | A base map that was not read at all is still reported as a file that states no character | G1 |
| 3309-C04 | medium | The new gate over real files cannot fail on two of its three conditions | G2 |
| 3309-C05 | low | A shown code that only a published base maps to U+0000 is said by nobody | G1 |
| 3309-C06 | low | The loss's text promises every character the file states, also where the map was cut | G1 |
| 3309-C07 | low | A test says the refusal names the operator's program and asserts only that there is no output | G2 |

## What a character is (3296-C01, C02, C03, C05)

The order is now stated once, in `LoadedFont::stated_text`, and the converter asks it. That is the right construction, and it repairs
3296-C01 for a simple font and for a composite font of the Identity collection. One source does not follow the rule: a registered
collection answers without being asked whether its answer is usable (C01). Adobe's tables do hold U+FFFD, and the Korean one U+0000.
On the base commit such a code was named as a loss, so for these fonts the draft is a step back, and a silent one.

A map and its base are read together everywhere that was looked at, and `as_one_map` keeps the child's value where both state one. The
exception is C02. A map cut by a bound is now said to be cut; three other ways of not reading a map are not (C03).

## The embedded face, its licence, and the owner's answer A2746 (3296-C06, C07)

No finding in the code. `--font` works for a font without a descriptor: the descriptor is written from the face, proved by glyphs and
metrics, and the licence rests on the operator's authority as ADR 1209 has it. A licence that bars a face and an outline format this
program cannot write are told apart. The window's face is still the first choice of every converting profile, as A2746 asks.

## The envelope (3296-C09, C10)

No finding. The name is cut on whole characters with its extension kept. One envelope holds one file, so two equal cut names cannot
meet. The fourth sentence, for a file that states pages and holds none, is said only where the count stated is above zero. All words
are fixed or computed from the bytes or the name, so the ratified boundary holds and no reopening trigger is met.

## The gate over real files (3296-C08)

It judges less than it says (C04). The converter already refuses to write an output that fails the check, so the walk repeats a check
that has passed, and a face embedded wrongly shows up only as one more refusal in a count. Its time should be affordable: 976 files
of 125 MB and 601 of 568 MB, under one profile and one target, against 1192 s in the last log of `archive_corpus`, which reads the
same files under several. That is an estimate from sizes, not a measurement.

## The draft's own doubts

| doubt | verdict |
|---|---|
| 1. The gate of C08 was never run | Confirmed, and it is worse than the draft says: C04 |
| 2. Part 4 now writes characters read from the program | Right, by ADR 10098: the file states them. How often it happens is to be read off a run |
| 3. The checker calls no code unmapped where the map was cut | A stated choice, and the report shows the cut. Accepted; what it leaves out is C03 |
| 4. A published base is not asked for placeholders | Right for a code nobody shows. For a shown one it is C05 |
| 5. The CFF2 redrawing has no test over a real face | Stands: no test covers that change in `redrawn/written.rs` |
| N1. A code shown only under `/ActualText` counts as unknown | Confirmed. In the queue as medium; not filed again |
| N2. A Type 3 font's text can end in a guess | Confirmed. In the queue as medium; it should be high, see below |
| N3. A glyph named `uni0000` hides the program's `cmap` entry | Confirmed. In the queue as low; not filed again |

**N1.** The survey records a code replaced by `/ActualText` and one under a property list that cannot be read in the same way, as
painted, and `map_of_every_code` counts both.

**N2.** `pdf-model/src/type3.rs` ends its `text` in `text_from_the_code`, and `read_from_the_file` in `content/text/show.rs` takes that
as what the file says. Its comment says a Type 3 font has no program to guess by. A guess can so be laid under a page kept as a
picture as the file's own text, which is a character the file does not state.

**N3.** `program_characters` lets a name from `post` overwrite the entry from the `cmap` (`codes.rs:508-532`), so the order its own
comment gives is not kept. The known character is then named as unknown, which is a loss that is said.

## The record and the tests

The sentences quoted from ISO 32000-2 in the parts read are verbatim in `doc/md/`. ISO 19005's text is not in the repository, so its
quotations could not be checked. ADR 10098 and the note of ledger row 9.10.2 are untrue of a registered collection until C01 is
repaired. ADR 10103 and its line in `doc/todo/02-every-round.md` claim more than the walk does (C04). ADRs 10099 and 10100 are half
applied (C02, C03).

The draft names three tests it never saw red: `a_face_the_operator_named_that_lacks_a_shown_code_is_refused` (C07),
`a_composite_font_names_the_licence_that_kept_the_windows_face_out` and `a_licence_that_permits_no_outlines_is_said_as_the_licence`. No
test takes a character from a registered collection through `stated_text`, which is why C01 went unseen.

**Text elsewhere.** `LoadedFont::text`, which selection, search, copying and extraction read, gives the same answer as before for each
source read. Only `stated_text` changed: the converter's maps, the redrawn fonts and the text under a page kept as a picture.

## Tried and not filed

- A restated map that still lacks a shown code the producer never mapped: the second pass repairs it.
- A `/UseCMap` cycle ends in an empty base and not in a loop.
- The private-use filter at Level A keeps what the producer wrote, as ADR 10021 has it.
- `redrawn/written.rs` asks only whether outlines are permitted: argued in ADR 10101.

## Read and not read

Read whole: the draft's six ADRs, `envelope.rs`, `described/from_operator.rs`, `archive_held_face_corpus.rs`. Read at the changed parts
and around them: `codes.rs`, `stated.rs`, `tounicode.rs`, `loading.rs`, `to_unicode.rs`, `unknown.rs`, `placeholders.rs`,
`font_maps/to_unicode.rs`, `from_machine.rs`, `machine_bar.rs`, `fonts.rs`, `embed.rs`, `table/fonts.rs`, and the changed tests. Read as
a difference only: `decision.rs`, `report.rs`, `statement/fonts.rs`, `rekeyed.rs`, `preserve.rs`, `pdf-transform`, the ledger rows.

Not read: `by_code.rs`, `machine_cid.rs`, `pack.rs`, `composite.rs` beyond what a search showed, most of `described.rs`, the survey's
walk beyond N1, the photographed pages beyond part of `text_layer.rs`, and vertical metrics. No real file was converted.

## Fix groups

- **G1, what a character is** (C01, C02, C03, C05, C06): `pdf-font`'s `loading/codes.rs`, `loading.rs`, `stated.rs`, `tounicode.rs`;
  `pdf-archive-convert`'s `to_unicode.rs`, `to_unicode/unknown.rs`, `to_unicode/placeholders.rs`, `decision.rs`, `tests/archive.rs`;
  `pdf-archive`'s `table/fonts.rs`; seven profile files; ADRs 10098 to 10100; ledger row 9.10.2.
- **G2, the gate** (C04, C07): `tests/archive_held_face_corpus.rs`, `tests/archive_machine_face_renamed.rs`, ADR 10103,
  `doc/todo/02-every-round.md`, `tools/batch.sh`.

The two share no file.
