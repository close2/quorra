# Review 3235 — train P read as changes, before it lands

2026-12-22. A read-only audit of four commits: `7f083587d` (round 3197, redaction and merge), `081f243cb` (3196, the
PDF/A validator), `3b38c934f` (3210, signatures) and `587502d03` (3204, printing on Windows). It was worked in the
worktree `pdf-viewer-audit3235`. Nothing was built or run. Each finding is evidence from reading the code, and each
names the failing test a fix round writes first.

Findings: [`3235-train-p-read-as-changes-audit/findings.json`](3235-train-p-read-as-changes-audit/findings.json),
`3235-C01` to `C10`: **10 findings: 2 high, 4 medium, 4 low.**

**C01 is new in round 3210 and holds the train.** C02 is as serious and older: the main line has it already.

## The question

Does a redaction leave what it was asked to take, or change what it was not? Does a signature's verdict rest on what
the update says of itself? Does a validator row pass a file its clause fails? Is a cut, a refusal or a cancelled print
job left unsaid? And do the four commits, or one of them and the branch they land on, meet in one function?

## Where the findings gather

- **A walk bounded by depth and not by count** (C01, C06). Round 3210 gave the search for signatures a visited set and
  a cut that is said. The new question beside it, whether an added field holds a signature further down, has a depth of
  eight and nothing else.
- **The update's word about an object the signed file already named** (C02, C07). The commit records every way the
  signed revision reaches an object, and then asks for them in one branch of two.
- **An exception that holds for an empty list** (C04), and an accessor that answers for two types (C03). Both tests
  beside them pass because the fixture has the one thing that hides the case.
- **A promise to name what stays** (C05, C09). It is kept for forms and images, and not for the other owners of files.

## The findings

| id | severity | what |
|---|---|---|
| C01 | high | An added signature field's kids are walked with no visited set: nine objects cost 6.5e11 visits. |
| C02 | high | An object the signed catalog named and left undefined can be supplied by an update as a timestamp, and is disregarded even at `/P 1`. Not new. |
| C03 | medium | A 3D stream an annotation names directly is no longer judged unless it states its optional `/Type`. New in 3196. |
| C04 | medium | A shading cut whole leaves its emptied replacement for a second paint outside the region. |
| C05 | medium | Files associated with an emptied element, a removed annotation, the catalog or a part stay, and are not named. |
| C06 | medium | Four walks of the comparison cost the product of two counts of the file. |
| C07 | low | A page counted as an instantiated template may carry annotations and actions the template lacks. |
| C08 | low | A form's own shading is noted under the page's key, and an unused producer's shading stays. |
| C09 | low | ADR 9665 and state-of-play say a page's files are taken; the code keeps and names them. |
| C10 | low | An XPS job is not cancelled where the connection that watches it fails. |

## Where the commits meet

`git merge-tree` was asked for the four in the order 3197, 3196, 3210, 3204 on `785c5dae7`.

- 3197 and 3204 merge clean.
- 3196 conflicts in `doc/conformance/ledger.toml`, in the note of §7.11.4.2, with a change the branch already has.
- 3210 conflicts in `doc/teaching/stamps.tsv`, which is stamped again.
- No source function is touched by two of the four, and none of the conflicts is between two of them.
- `crates/pdf-archive/src/repairs.rs` merges by itself and is right: each side adds different names to `CUTS`.

No clash of meaning was found with what the branch gained since the older bases. Only a build of the merge proves that.

## What holds

- **Signatures.** Revocation is held to each certificate's own time. The extended key usage refuses what it excludes. An
  OCSP answer is its own authority's. A signature walk that was cut is said, and what was not examined is called that.
- **Redaction and merge.** The graphics state's walk, clips of recorded paths, segments without a current point, and
  the merge's defaults for each source.
- **The validator.** Damaged content exempts nothing, a page's own content is charged for its length, and structure,
  outline and related-files walks say where they were cut.
- **Printing.** The length of a DEVMODE is checked before it is trusted, on the broker's side too. Paper, orientation,
  the pages selected and the tickets of each page agree with one another.
- **The tests.** Those of 3210, 3196 and 3204 that were read would fail with their fixes taken out. C03 names a case two
  of them do not reach.

## What was read, and what was not

Read whole: the source changes of all four commits, the tests of 3210, most of the tests of 3196 and 3204, the
continuous integration file 3204 changes, and the ADRs of 3197, 3196 and 3210.

**Not read whole.** 3197's tests, only those beside a finding; the ends of some of 3196's and 3204's test changes;
`revision.rs` before line 910, outside the change. Whether a host puts a time budget round the signature report was not
looked for. Round 3193 belongs to round 3219 and was left.

## Fix groups

1. **G1-signatures** (C01, C02, C06, C07): `pdf-signature`'s `revision.rs` and `revision/{signing,form,reach}.rs`. C01
   goes first, and alone if the train waits for it.
2. **G3-archive** (C03): `pdf-archive`'s `table/interaction.rs`. One line and a test; worth taking
   before the train lands.
3. **G2-redaction** (C04, C05, C08, C09): `pdf-transform`'s `redact.rs` and `redact/{located,shading,frames,traces}.rs`;
   `doc/state-of-play.md`.
4. **G4-print** (C10): `print-windows`' `abi/mod.rs`.

No two groups share a file, so they can run beside each other.
