# Review 3245 — the profiles round, read as changes

2026-12-23. A read-only audit of round 3240 (`ea7ccbbac`): what a conversion profile is, the lowest bar's new name
`at-least-a-scan`, and the answers of the nine shipped profiles. It was worked in the worktree `pdf-viewer-audit3245`. Nothing was
built or run. Each finding is evidence from reading the code against the profile's words and the clause, and names the failing test a
fix round writes first.

Findings: [`3245-the-profiles-round-read-as-changes-audit/findings.json`](3245-the-profiles-round-read-as-changes-audit/findings.json),
`3245-C01` to `C06`: **6 findings: 1 high, 3 medium, 2 low.**

| id | severity | what | new with 3240 |
|---|---|---|---|
| C01 | high | At the lowest bar a page with an LZW or smoothed inline image becomes a picture, though a rewrite keeps its text. | no |
| C02 | medium | The lowest bar embeds the shipped font where the window drew another (Q2746). | no |
| C03 | medium | An annotation drawn at rest with `/F 256` is removed at the lowest bar and refuses `as-shown`. | no; the comment that hides it is |
| C04 | medium | `state-every-loss` removes visible annotations that fail only for the Print bit. | no |
| C05 | low | Profile files say what the converter does not do. | in part |
| C06 | low | `state-every-loss` over a named press does not state `press-assumed`. | yes |

Round 3240 broke no answer above low. What it did is write the definition of a profile down, and four older answers do not meet it.

## The questions, answered

1. **A loss taken and not said, or said and not taken?** One taken and not on the page that promises every loss (C06). None was found
   said and not taken.
2. **A refusal where the profile promises conversion?** `as-shown` refuses `/F 256`, `/F 288` and an `/F` that is no integer (C03).
3. **A difference between `as-shown` and the lowest bar with no listed reason, or a reason from paper?** The list in
   `tests/profiles.rs` compares what the files say. C01 and C02 differ in what the code does with the same words, which that list
   cannot see. One reason from paper is left in a comment (C05 d).
4. **Drawn differently from the window?** Letter shapes (C02).
5. **Output that does not conform?** None found. Every output is checked again before it is written.
6. **The old name.** `--profile`, `base`, the windows, the runner and the C listing all take it and say the new one.
7. **A user's own file.** Every old key still reads. A file over `base = "as-if-printed"` is told of the name and not that some
   answers under it changed; the report names what each conversion then does.
8. **Known findings.** 3240-S01 to S08 and 3239-M01 to M24 are not repeated. C04 is 3239-M05's fault at another profile.
9. **A hostile file.** The box, popup and flag walks added are linear in the page's objects, with no silent bound found.
10. **A test that would pass without its fix.** None beyond 3240-S08. Three tests assert C01 and C03 as they stand, and are named
    in those findings.

## Looked wrong, and holds

- `state-every-loss` names neither the encryption row nor the packet header's attributes: the first loss is granted by the row it
  does name, and the second loses nothing.
- `no-data-loss` discards an XFA form: what goes is presentation, and the attachment that would keep it is already planned in
  `doc/pdfa-remedies.md`.
- `as-shown` stops at the stand-in face: 3239-M19 has it.
- A key no code reads is ignored in an operator's file without a word: ADR 9850 argues it.
- A box exactly at the minimum of 3 units, off the origin, may be written a rounding error under it. The output check would refuse
  it. Too rare to file.

## Not settled

- `state-every-loss` stops at 4f for a widget's action it cannot carry over, where 2b states and discards. Which actions reach that
  row was not traced.
- A popup made visible beside an annotation kept at `hidden-on-screen` is in the report; whether the file's history names it was not
  traced.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C01 | `fenced.rs`, `prepare.rs`, `decision.rs`, `prepare/font_rewrites.rs`, `inline_smoothing.rs`, `inline_filters.rs`; `content_stream_photographs.rs`, `image_smoothing.rs` |
| F2 | C02, after A2746 and F1 | `prepare/font_rewrites.rs`, `fonts.rs`, `fonts/composite.rs`, `fonts/described.rs`, the font rows of two profiles; `machine_face.rs` |
| F3 | C03, C04 | `config.rs`, `in_place.rs`, `prepare/annotations_and_attachments.rs`, the flag rows of three profiles; `annotation_flags.rs` |
| F4 | C05, C06, after F3 | `lib.rs`, `statement.rs`, `config.rs`, the other comments of `doc/profiles/`; `tests/profiles.rs` |

F1 and F3 share no file and can run together.

## Read and not read

**Read whole:** the nine profiles and their README; ADRs 9845 to 9852; the diff of `src`, of the hosts and of the tests; the added
lines of the documents' diff; `profiles.rs`, `base.rs`, `in_place.rs`, `linked_popups.rs`, `hidden_for_good.rs`, `boundaries.rs`,
`config/steps.rs`. **Read around the changes:** `config.rs`, `lib.rs`, `decision.rs`, `prepare.rs`, `fenced.rs`, `report.rs`,
`appended_pages.rs`, the annotation and font preparations, the hosts' archiving and `pdf-model`'s flags.

**Not read:** `statement.rs`, `overprint.rs`, `supplied_cmyk.rs`, `rewrite/page_structure.rs`, most of `rewrite.rs`, the C
interface's `conversion.rs` beyond the diff, and the removed lines of the documents' diff. ISO 19005's own text was not opened: its
clauses are cited as `pdf-archive`'s requirement table states them.
