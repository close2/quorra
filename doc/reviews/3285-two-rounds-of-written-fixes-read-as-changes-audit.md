# Review 3285 — Two rounds of written fixes, read as changes

2026-12-24. A read-only audit of round 3261 (`360a5bf10`, ADRs 9910 to 9913 and 9925 to 9934), which built the patches rounds 3255
and 3259 had written. It was worked in the worktree `pdf-viewer-audit3285`. Nothing was built or run: the findings rest on the code
read and on the bytes of corpus files, and each names the test a fix round writes first.

Findings: [findings.json](3285-two-rounds-of-written-fixes-read-as-changes-audit/findings.json). **0 high, 2 medium, 0 low.** Nothing
here holds the train.

| id | severity | what | group |
|---|---|---|---|
| 3285-C01 | medium | An import that replaces a comment group's primary deletes the group's other members | G1 |
| 3285-C02 | medium | A file the reader opens cannot be saved, because the writer looks for `startxref` in the last 2048 bytes only; the new list of refusals records a reason that is not true | G2 |

## The findings

**3285-C01.** ADR 9912 says that an annotation arriving under the `/NM` of another takes the place of one member, and the group stays.
The code follows every `/IRT` that names the replaced annotation and does not read `/RT`. A subordinate names its primary in that
entry, so where the primary is replaced the subordinate goes as a reply would. The round's test replaces the subordinate, which nothing
names. The fault is older than the round; the statement that it does not happen is the round's.

**3285-C02.** `scan-bad.pdf` stands in the writer's list of refused files as having no `startxref`. It has one, eleven kilobytes
before its end. The reader looks through the whole file for it (ADR 0379); the writer has a function of its own that does not. A
person can therefore edit such a file and not save it.

## What was attacked and held

- **Redaction and the transforms.** Integers written as reals: sequence identifiers at both ends, pattern types, parent-tree keys in
  merge, split, insert and delete. Keys are restated before objects are renumbered. An unknown pattern type is refused by name.
- **The lists of refused files.** A new refusal turns each walk red, and so does one that stops, since both are held by name. The
  stated reason was looked for in the file's bytes for thirteen names. It is plain there for `issue15716.pdf`, `issue9105_other.pdf`
  and `poppler-67295-0.pdf`, and false for `scan-bad.pdf` (C02). For the other nine the bytes alone do not settle it.
- **Comment groups.** Move, resize and deletion from either member, a locked member, a widget that writes the entries, a member of
  another page, a reply, and undo.
- **A value past `/MaxLen`** in the GTK and Qt controls, line and multi-line, through a refresh, a refused character and a paste. An
  edit that is made is cut to the limit by the model, which ADR 9929 states. `quorra`'s own window still sends a character typed into a
  longer plain field, and the end of the value is lost; that is 2375-F03, already filed.
- **A password typed during a print**, in the shared window code and in `quorra`: it is kept with its document, tried once and
  forgotten with it.
- **The bounds.** Each decode bound and the megabyte of field text is named where it cuts. The cut text was not found to reach a save.
- **The walk lock** (ADR 9933). No order was found that runs two heavy walks together or starves one. One remark, not a finding: at a
  grant the queue's lock is given back before the gate's, where the ADR says the other order; nothing depends on it.
- **Print options.** Those the job states itself are left out whatever their letter case. An hour the toolkit has not put in the
  queue's form is refused.
- **The joins.** `git range-diff` of the round before and after its rebase differs in two ledger rows, §9.6.5.2 and §9.8.2, where
  both sides' code and test entries were joined. No code hunk differs.

## What was read, and what was not

Read whole, as changes: the ADRs; `tools/bounded.sh`; the diffs of `pdf-syntax`, `pdf-model`, `pdf-transform`,
`viewer-core`, `viewer-host`, `viewer-confined`, `viewer-accessibility`, the C interface, the GTK, Qt and Windows hosts and `quorra`,
with their tests; `doc/todo/49` and `65`.

Read in part: the ledger's changed rows, by the words that changed and not against each clause; the source round the changes, where a
question led there.

Not read: the changed teaching documents and their stamps. Not checked: RFC 8011's text, which the tree does not hold; the
corpus files listed as rebuilt by scanning, whose reason needs a run; and the behaviour of WinUI's controls.

## Fix groups

- **G1-the-replaced-primary**: `crates/pdf-model/src/view/comments.rs`, `crates/pdf-model/src/view/markup.rs`,
  `crates/pdf-model/tests/rearranging.rs`.
- **G2-the-writers-startxref**: `crates/pdf-syntax/src/write.rs`, `crates/pdf-syntax/src/xref.rs`,
  `crates/pdf-transform/tests/writer_corpus.rs`, `crates/pdf-model/tests/save_round_trip.rs`.

No two share a file.
