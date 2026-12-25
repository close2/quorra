# Review 3304 — The reach of a signature, one reading of a damaged file, and redaction, read as a draft

2026-12-25. A read-only audit of the draft of round 3299 (`draft.patch` on `e05648ae1`, 21 files), which answers review 3295. Worked in
the worktree `pdf-viewer-audit3304`. Nothing was built or run: every finding rests on the code read, and each names the test a fix round
writes first.

Findings: [findings.json](3304-a-signatures-reach-and-one-reading-draft-audit/findings.json). **1 high, 5 medium, 2 low.**

| id | severity | what | new with | group |
|---|---|---|---|---|
| 3304-C01 | **high** | in an encrypted file a null met before there is a key stays, so an object reads by what was asked first; an update that restates both passes at level 1 | the draft | G1 |
| 3304-C02 | medium | a locked field still goes from view untold: through a chain of references, with no `/AS`, or with the page's resources | the draft's gap | G2 |
| 3304-C03 | medium | a look-ahead that is taken back is not counted, so one open string avoids both new bounds | the draft | G3 |
| 3304-C04 | medium | a form that does not decode is taken for an unknown keyword, and the annotation stays without a word | the draft's gap | G4 |
| 3304-C05 | medium | the states an annotation does not show now, and what only a layer that is off shows, are not judged | the base's | G4 |
| 3304-C06 | medium | the walk of the signed revision and the ranking have no bound on what is parsed | the base's | G5 |
| 3304-C07 | low | a widget hidden in both states is said to be changed | the draft | G2 |
| 3304-C08 | low | opening the file again is judged by no test | the draft | G5 |

**The patch should not be gated as it stands: C01 first.** Its fix is one line beside the three that are there, and a test. C02 to C04 are
gaps in what the draft sets out to close, not steps back from the base, and can land after it if the records say so. C05 and C06 are older.

## The questions of the brief

1. **The older model's lines.** None is left in the draft. Its test of the extents lost the row of strings. The draft has it back, in
   two forms, with the comment that stood before. What it wrote of streams was true, and that row is red with the fix out (`red2.log`).
   Its comment in `notes.rs` and its paragraph in the README of the forged time are out: the patch does not touch `viewer-core`. 3295-C05 is open.
2. **One reading.** One order is not covered, C01. These hold:
   - *Two threads.* What is being read is kept by thread. Two that read one stream both come to the same answer, and the first is kept.
   - *A row of streams.* A stream needs itself, or too many, by what the file says. The first of a row that is too long is kept, the
     others are not. A cycle and a long row met together may be recorded under either name, and are read with the same nulls.
   - *A rebuilt table.* All three maps are dropped once it gains an object, and nobody holds the document yet. The decoded bytes stay,
     and are compared by their chain when they are asked for.
   - *An object asked for while it is read* gives its value, and a stream gives none. No filter here takes a stream's data as parameter.
   - *Locks.* None is held across a parse. The object cache's is held while the record of what is being read is asked, for a null alone,
     and nothing takes the two the other way round.
   - *An ordinary document* pays what the draft says: an atomic load and an add for each object, some locks for each object stream. By reading.
3. **The bounds.** C03 and C06. The sums saturate. White space before an object on disk is counted. A stream read through growing windows is
   counted for each window, by reading at most about three times over, so an honest file on disk stays below four; the margin is thin.
4. **What a lock covers.** C02 and C07. Its doubt 2 is C07, its doubt 4 is C06. An optional content membership dictionary that changed is
   followed back to its field by `form.rs`.
5. **Redaction.** C04 and C05. The other kinds the draft leaves out do leave a command whose box is judged.
6. **Tests that pass without their fix.** `what_was_read_before_decides_nothing` (C08). For open strings, `not come to` is asked with an end
   the object passes in any case, so it shows nothing there; the count beside it does. In `red2.log` the row of streams fails first, so
   the two rows of strings were not themselves seen red. `one_reading` is red in seven of its tests by the logs, and `hostile_shapes` by reading.

## What the records must state

For whoever writes them. The code cites 10090, 10091, 10092 and 10094; nothing cites 10093, and what C02 decides has no record.

- **ADR 10090, one reading.** A stream that needs itself, or needs one that does, is read with null for all its dictionary names in an
  object stream; so is one that needs a row of more than `MAX_REFERENCE_DEPTH`, which is a cut and not a cycle. §7.5.7 forbids it of `/Length` alone and
  says nothing of the rest: the null is a choice, built on §7.3.10. An object at an offset is read for its value and leads to no other. A
  chain of streams as lengths is now a repair at the second and no cut. All is dropped after a rebuild, and after the key (C01).
- **ADR 10091, the comparison.** Both documents and every reader of the walk are asked at the end; one state is not. The file is opened again
  where the document at hand is in doubt, which a file under a password is not. It amends ADR 9959 decision 1. The comments in
  `reading.rs` on a cycle that reads null from wherever it was entered describe the old reader.
- **ADR 10092, the bound.** Four times the file, for the pass and for each reader of a pair; what it counts; that past it the pass answers
  no and the pair ends the comparison; that the walk has none (C06). It amends ADR 9958's one parse of the file.
- **ADR 10093, the layers of an appearance.** `/OC` on the appearance is a change, what it draws is undecided, and which appearance is asked (C02).
- **ADR 10094, the annotation drawn in part.** Which kinds count as a mark left out, and that it is said and not removed. It extends ADR 9975.
- **Ledger rows**: 7.3.10, 7.3.8.2, 7.5.7, 7.5.8.3 (the new stream role), 7.6.2 (with C01), 8.11.3.3, 12.5.5, 12.5.6.23, 12.8.2.2.2 and 12.8.2.4.

## Looked wrong, and is not filed

- A stream that is both an object stream and an embedded file is decrypted by the way it was reached first. ADR 3241 states that choice.
- A reader that panics while it reads leaves its thread marked as reading. No panic was found on the way.

## Not settled

- C01 was followed through the code and not run. The figure of C03 is arithmetic.
- The cost of launch is still not measured.

## What was read

Whole: `crates/pdf-syntax/src/document/{objects,object_streams,parsing,extents,repair}.rs`; `crates/pdf-signature/src/revision/{defaults,view,reading,reach}.rs`;
`crates/pdf-transform/src/redact/annotations.rs`; `draft.md`, `written-by-4.8.diff`, review 3295.

In part, by line: `encryption.rs` 30 to 429 and 596 to 830; `parser.rs` 330 to 714 and the draft's changes; `lexer.rs` 345 to 584 and 718 to 862;
`revision.rs` 960 to 1400, 1428 to 1607 and 1959 to 2101; `form.rs` 60 to 190 and 428 to the end; `file.rs` 451 to 540; in `pdf-model`,
`annotation.rs` 1500 to 1600 and 1928 to 2000, `content/annotations.rs` 560 to 700, and where `Unsupported::Operator` is noted. Of the tests: the draft's changes, `one_reading.rs`
by its helpers, its names and its last two.

**Not read**: the rest of those files; the bodies of the other tests of `one_reading.rs`; `decoding.rs` and `cache.rs` beyond the draft's lines and the memo's key; the rest of the redaction; the ledger's notes;
the ADRs, but for the decisions the code and review 3295 cite.

## Fix groups, in order

No two share a file.

| group | findings | owns |
|---|---|---|
| G1-before-the-key | C01 | `crates/pdf-syntax/src/document/encryption.rs`, `crates/pdf-syntax/tests/one_reading.rs` |
| G2-the-appearance-that-is-shown | C02, C07 | `crates/pdf-signature/src/revision/{defaults,view}.rs`, `src/revision/tests/what_a_lock_covers.rs` |
| G3-what-was-read | C03 | `crates/pdf-syntax/src/{parser,lexer}.rs`, `src/document/extents.rs` |
| G4-annotations | C04, C05 | `crates/pdf-transform/src/redact/annotations.rs`, `tests/redact.rs` |
| G5-the-walk | C06, C08, and C01's signed test | `crates/pdf-signature/src/revision.rs`, `src/revision/{reach,reading}.rs`, `src/revision/tests/what_reads_otherwise.rs` |
