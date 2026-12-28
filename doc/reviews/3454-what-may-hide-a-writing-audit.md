# Review 3454 — What may hide a writing, read by somebody else

2026-12-27. A read-only audit of `9aeaa1400` (round 3444's first half, on train AA), which mends review 3446's C01 to C04. It was worked in the
worktree `pdf-viewer-audit3454`. Nothing was built and no test was run: the findings rest on the code read, and each names the test a fix
round writes first.

Findings: [findings.json](3454-what-may-hide-a-writing-audit/findings.json). **5 high, 1 medium, 2 low.** One fix group.

| id | severity | what | new here |
|---|---|---|---|
| 3454-C01 | high | A later writing this reader can read, but stepped over, is not told | no |
| 3454-C02 | high | A later writing in an object stream no table lists is looked for by nobody | no |
| 3454-C03 | high | A damaged `7 4294967296 obj` or `7 +0 obj` is on no list of headers | no |
| 3454-C04 | high | A damaged writing in a comment of the found object, where the entry leads, is excused | no |
| 3454-C05 | high | Where the signed entry was already off, a damaged later writing is asked of nobody | no |
| 3454-C06 | medium | Each object off its entry walks every `obj` behind a comment, twice | yes |
| 3454-C07 | low | ADR 10499 says four things the code does not do | in part |
| 3454-C08 | low | The passing over of an honest stream, and four guards, have no test | yes |

**The patch may be gated as it stands.** By reading, it closes C01 to C04 of review 3446 and the five ways its writer found. None of the five highs
comes with it: each stood before the train, so holding the patch back protects nobody. They should not wait long: each is a signed file with
another text in it that is told as unchanged. C06 is new with the patch and costs time, not truth.

## The five ways in

All but C05 use the frame of review 3446: the update writes the signed object again unchanged, sets its entry three bytes off, and puts the
other text elsewhere. The new scan is not at fault in any of them. It says what hides a header, and these are writings that were never on the
list, or were on it and not asked after.

- **C01.** The rule takes the last readable writing for the one found. The document's own scan steps over what it takes for a stream's data, so a
  stream with a `/Length` that lies hides a whole, readable object. This is the smallest of the five to build.
- **C02.** An object stream holds objects too (§7.5.7). This project's own rebuild would show the one in it.
- **C03.** The list reads the generation number more narrowly than the parser and the document's scan do.
- **C04.** The value of the found object was compared, and its comments were not.
- **C05.** Only changed objects are asked. One whose entry was wrong when it was signed, and which no later table names, is not changed.

A rule that holds for the first three: **every place past the one found that may state the object counts, unless the scan passed over it** in a
string, a comment, or a stream whose own length ends at its `endstream`. An object stream that may hold the number is such a place.

## Attacked and held

- **Strings.** Nested and escaped brackets, a REVERSE SOLIDUS before a line end, a hexadecimal string with white-space: as §7.3.4 has them. One that
  nothing closes hides nothing.
- **Comments.** They end at a CARRIAGE RETURN or a LINE FEED. A comment between the tokens of a header counts for every number.
- **Streams, for hiding.** A length by reference, said twice, spelled with `#`, or not ending at `endstream` stops the scan.
- **Headers over several lines**, with leading zeros, or at another generation: on the list.
- **Bytes after the last `%%EOF`**, and before the first object of the update: read.
- **An entry of a cross-reference stream** that leads into an object stream: the stream's own place is judged, and its members with it.
- **A hybrid file** (§7.5.8.4). The entries of its `/XRefStm` are merged into the one table before anything is compared, and a test holds it.
- **Bytes before the header** (§7.5.2). Every offset is moved to its place in the file when the table is read, so an entry and a header found by the
  list are counted from the same byte.
- **A free entry, and a `/Prev` that passes over an update.** Each program that goes by the table reads the same; no entry is off. By the ADR nothing is
  looked for there, and that is sound.

## The reverse: honest updates

No honest update was found to be newly told as a change, but for what the ADR names. An attached PDF without compression is passed by its length
or holds readable headers, and neither refuses. The mend of C01 must keep that: a readable header counts only outside data passed by its
length. A producer that writes each length as an object of its own stops the scan at its first stream; that matters only where an entry is off
too. The writer's census of 1345 signed files was not run again, and no copy of its output was read.

## Work

Linear but for C06. The scan reads each byte once; a stream's dictionary and data are read once more by the parser, and a search for `endstream` ends
the scan. The second readings are paid from one allowance. Memory is a few words for each header.

## The tests

Read, not run. Each of review 3446's four ways has a row, and so has each of the writer's five. Every row with a stream expects a refusal, so none
would notice if the scan stopped at every stream (C08).

## What round 3444 must know

- `Stands::Read` will change its meaning with C01, and `has_an_unread_one_after` its name. Do not build on either.
- `HiddenBytes` will have to keep the streams it passed over beside the strings and comments.
- `is_written_unreadably` answers for changed objects only (C05). What a later save left out must not take its `false` for "nobody wrote it".

## Fix group

- **G1** (C01 to C08): `pdf-signature/src/revision/{unread,hidden}.rs`, `revision.rs`, `tests/what_reads_otherwise.rs`, `tests/what_a_change_costs.rs`,
  ADR 10499. C02 may need one more answer from `pdf-syntax/src/document/object_streams.rs`.

## Read and not read

Read whole: the diff, `hidden.rs`, `unread.rs` and its two earlier states, `reading.rs`, ADR 10499, review 3446 with its findings, and
`document/repair.rs`. Read in part: `revision.rs` 1195-1300, 1700-1850, 2200-2480 and 2965-3110; `xref.rs` 3560-3965; `parser.rs` 560-1200;
`lexer.rs` 340-430 and 892-1010; `parsing.rs` 25-85; `objects.rs` 475-570; `object_streams.rs` 150-330 and 730-835; `what_reads_otherwise.rs`
1-140 and 850-1315; the short lists of traps and habits, and the first rules of `doc/environment.md`.

Read in `xref.rs` besides, for the hybrid file and the header: 505-535, 615-700, 1384-1445, 1525-1680, 1940-1960 and 2210-2290.

Not read: the rest of what `tools/round.sh clause` lists (`doc/todo/01` and `02`, the two habit files), the other modules of the comparison, and
`what_a_change_costs.rs` beyond its helper.
