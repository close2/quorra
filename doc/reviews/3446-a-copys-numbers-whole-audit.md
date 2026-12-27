# Review 3446 — A copy's numbers whole, and what is a header

2026-12-27. A read-only audit of round 3437 (`f845e0c2a` on train AA), which mends review 3434's C01, C04 and C06. It was worked in the worktree
`pdf-viewer-audit3446`. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix round
writes first.

Findings: [findings.json](3446-a-copys-numbers-whole-audit/findings.json). **4 high, 0 medium, 3 low.**

| id | severity | what | new here | group |
|---|---|---|---|---|
| 3446-C01 | high | An object without a value takes the next header's number for it, and hides that object's damaged writing | yes | G1 |
| 3446-C02 | high | An unclosed `<` hides a damaged writing up to its own `>>` | yes | G1 |
| 3446-C03 | high | A stream inside an array hides what stands in its data | yes | G1 |
| 3446-C04 | high | A "header" in a stream's data or in a comment opens a string that hides a real one | yes | G1 |
| 3446-C05 | low | Past thirty-two places, what the copy leaves out is still counted | yes | G2 |
| 3446-C06 | low | A catalog or information dictionary named through a link is taken for left out | in part | G2 |
| 3446-C07 | low | Two parts of the patch have no test that fails without them | yes | G2 |

**The patch may not be gated as it stands.** C01 to C04 each make a signed file with a damaged newer writing read as unchanged, where the code
before the patch refused it. Either G1 is mended first, or the change to `revision/unread.rs`, its call in `revision.rs`, its tests and the
paragraph in ADR 10499 are taken out. Without them 3434-C04 is open again, which is low: an honest update refused. The converter's half may land.

## One hole, four ways in

The rule says that a header inside an object that was read to its end is a string's or a comment's. That holds only where the reader read what
the syntax says. This reader also repairs, and each of its repairs moves the end of an object:

- a missing `endobj`, with the next number as the value (C01);
- bytes in a hexadecimal string that are no digits (C02);
- a stream that is not an indirect object (C03).

C04 is the same mistake at the other end: the hiding object is itself no object.

In all four the attacker writes the signed object again unchanged, sets its entry three bytes off, and writes the damaged version further on.
This program shows and compares the unchanged one. A program that rebuilds the file and repairs the object shows the other. That is the case
ADR 10499 was written for.

A mend that holds for all of them: a header is hidden only where the token around it is a string or a comment. `Parser::repairs` already
notes C02 and C03, an integer can hide nothing, and an object that begins in a stream's data or in a comment hides nothing. Whatever is in
doubt counts as `Alone`, which refuses.

## Attacked and held

- **A string that nothing closes**, and one with escaped or nested brackets: read as §7.3.4.2 has it.
- **A stream at the top of an object**, whatever its `/Length` says: it hides nothing.
- **A comment without an end of line** runs to the end of the file, as the clause has it.
- **An entry that leads exactly to a damaged header** is refused before any distance is compared.
- **The lists a repair reads.** `Named` is translated whole. Every reader of "no object" in `sites.rs` that was read gets a true answer.
- **A row met by writing the file whole.** The judgement is laid over only where the copy meets the row, so nothing that still fails is skipped.
- **The signature widget rows**, decided from other rows: their annotations are found through the pages, so none of them is left out.
- **The operator's language, reported as supplied:** its places name a page or the file, so the row is never left out.

## The draft's doubts

1. **A header line inside another object's string.** Sound: by §7.3.4.2 it is part of a string. But a `)` in a later comment is enough to close
   a string opened long before, so the guard for open strings stops only a careless writer. The ADR says what is left.
2. **What was left out is not said.** Acceptable: the document does not lead to it. The count beside it is wrong past 32 places, C05.
3. **The rule of the nearer entry refuses some honest files.** Sound: it errs to refusing, and needs an entry far off.
4. **Lists cut at their bound.** Sound: refused as a list cut short.
5. **"The file" for a cut, and "byte N" of the source.** Acceptable, wording only.
6. **The work.** Linear. Each header is read to the next one, so these readings together are the updates once. The second readings are paid from one
   allowance of the file's length, and the last may pass it by one more length. It is done once for each comparison, however many entries are off.

## The tests

Read, not run. The two new signature tests hold what they say, and neither tries a repaired object. In the end-to-end test of the converter, taking out
the four lines in `decision_for` would show; taking out the filter in `prepare.rs` would not (C07). C06 of review 3434 is mended, and no test
of its three rows would notice if it were undone.

## What the other rounds must know (3444, 3417)

- **3444**: `UnreadHeaders::of` reads every object of the updates, and `has_one_after` takes the entry. G1 changes both; do not build on `Stands`
  before it lands.
- **3417**: a failed row can have a total and no places. Ask `Judgement::is_left_out` before reading "no places" as "a list cut short", and
  prepare from `FailedRows`, not from `input.failures()`.

## Fix groups

- **G1**, what may hide a header (C01 to C04): `pdf-signature/src/revision/unread.rs`, `tests/what_reads_otherwise.rs`, ADR 10499.
- **G2**, the numbers of the copy (C05 to C07): `pdf-archive/src/{finding,report}.rs`, `pdf-archive-convert/src/numbered.rs`,
  `numbered/{read_back,links}.rs`, `tests/archive/numbered.rs`, ADR 10691.

They share no file.

## Read and not read

Read whole: the diff, `unread.rs`, ADRs 10499 and 10691, `document/repair.rs` but for its tests, and the scan in `xref.rs`. Read in part:
`revision.rs` 1920-2060, 2180-2480 and 2960-3030; `parser.rs` 275-975; `lexer.rs` 436-480 and 735-890; `numbered.rs` from line 60 but for the end
of the walk; `read_back.rs` 8-208; `links.rs` 1-190; `finding.rs` and `report.rs` around the change; the places in `lib.rs`, `prepare.rs`,
`decision.rs`, `sites.rs`, `remedies.rs` and `prepare/appended_pages.rs` that read failed rows.

Not read: the readers of failed rows in `fenced.rs`, `font_files.rs`, `redrawn.rs`, `transcode.rs`, `jpeg2000.rs`, `actions.rs` and `halftones.rs`
beyond the lines a search showed; the teaching stages; ADR 10388 beyond its changed lines. No file was converted or compared.
