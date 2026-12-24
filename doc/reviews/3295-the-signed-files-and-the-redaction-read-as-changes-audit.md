# Review 3295 — The signed files and the redaction, read as changes

2026-12-24. A read-only audit of round 3269's commit (`d9c4ea820`, 122 files), which builds the patches of 3268, 3271 and 3273 and answers
review 3284. Worked in the worktree `pdf-viewer-audit3295`. Nothing was built or run: every finding rests on the code read, and each
names the test a fix round writes first.

Findings: [findings.json](3295-the-signed-files-and-the-redaction-read-as-changes-audit/findings.json). **1 high, 3 medium, 1 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3295-C01 | **high** | an update that restates every member of an object stream that reads two ways is ranked from the reading the signer did not see, and passes at level 1 | 3269 |
| 3295-C02 | medium | a locked field goes from view with the layer its appearance stream names, and the lock reads as untouched | the base's |
| 3295-C03 | medium | finding how far each object reaches costs the square of the file where streams have no length that holds | 3269 |
| 3295-C04 | medium | an annotation drawn in part stays in a redacted file, and nothing says that a part was not judged | 3269 |
| 3295-C05 | low | the forged time's own rows pass without the fix they are for | 3269 |

**C01 comes first**: a file certified against every change is reported as unchanged and shows another page.

## The questions of the brief

1. **What a changed signed file is said to be.** One way through was found, C01, and one through a lock, C02. An object stream that
   answers two ways is usable as far as this: the comparison refuses it wherever an unmoved object is read in both states, and does not
   where the update restates all its members. Where the update itself brings such a stream, the comparison and the window read through
   one document, so the answer fits what that window shows; another opening may show the other reading. That goes with C01's fix.
2. **What a redaction leaves behind.** C04. `pattern_admits_a_cut`, joined by hand from two rounds, was read as the sum: a tiling pattern
   enters its cell, a shading pattern is asked of the stream that names it, and any other, or one that is not there, refuses the page. The
   sum is right.
3. **Cost.** C03. The scan for damaged headers is linear (ADR 5605) and made once a document. The budget of changes ends the run with the
   slice it is met in, and what a run holds beside it is no more than the table it was told. Two costs are known and stand: the structure
   tree read once an annotation (3284-C11), and the map of layers copied for each interpretation. By the two figures of record 3269
   the second is about 350 instructions times the square of the number, so 100 000 fields, each in its layer, come to 3.5e12.
4. **The three verdicts against a file are right**, each read in the bytes. `poppler-17470-0`: the last update writes `570 2 obj`, its
   table says generation 2, and the page's `/Annots` names `570 0 R`, which §7.3.10 makes null. `GHOSTSCRIPT-702394-1`: the last update
   writes the interactive form with `/SigFlags 3` and its own cross-reference stream, and Table 257's level 1 permits no change.
   `MOZILLA-1040072-0`: the later signature's update also writes the metadata, the information dictionary and a font.
   **The forged time judges something, and not what it is named for**: C05.
5. **Tests and records.** C05. ADR 9959 decision 1 says more than the code does (C01), ADR 9958's "one parse of the file" too (C03).

## Attacks tried that hold

On the signed revision, each ending in a refusal or a change nobody can rank:

- `/P` or `/Pg` that names a free number. The exception is for the page alone, and an appearance state called `/Pg` is judged as an appearance;
- a `/Parent` that names a field nobody defined; a store's or a form's key used as the name of a resource;
- a `/Contents` array that gains a stream, a page node that gains `/Resources`, a shared font written again, a layer switched under a certification;
- a `/Prev` that skips a section, a hybrid `/XRefStm`, a freed object, another generation, an entry nobody can read;
- an object of the store that something else names, and an update's object or cross-reference stream that something shows;
- an encrypted file, which is compared in full, and a damaged header past the signed end.

On redaction:

- a cell that shows text, a shading, a form or an inline image, and one whose graphics state brings a mask: the page is refused;
- a cell kept for another tile: only where that tile is certain to show what the region covers;
- a Type 3 glyph in each mode, a stroke in a colour the form cannot name, a mesh whose `/Decode` is of another length;
- the words of an annotation that goes, looked for in what is copied and in what is restated;
- a page's thumbnail, its private data and its metadata, which go with the redaction; an earlier revision, which a new file does not have.

On scripts and policies: a layer's switches folded under a radio-button collection, a run that catches everything, a policy or a
time anybody could have added unsigned.

## Looked wrong, and is not filed

- What counts as certainly shown does not see a mark painted later or a blend mode that leaves nothing. ADR 9964 names the first as its
  cost; a page with covered content is the same case.
- An update of an XFA packet under a lock on every field is no field's change. The packet's data is what a form shows in a reader that
  draws the template. What this window shows of it was not followed far enough to say.

## Not settled

- C01 was followed through the code and not run. Its file is an existing test's with one more update, so that is a short test.
- The figures of C03 are arithmetic and not a measurement.

## What was read

Whole: `crates/pdf-signature/src/revision.rs` but for its own tests, and `revision/{reach,reading,signing,view,form,defaults}.rs`;
`crates/pdf-syntax/src/document/{extents,object_streams,parsing,repair}.rs`; `crates/pdf-transform/src/redact/{certain,selected,shading,tiling,annotations}.rs`;
`crates/viewer-core/src/viewer/signed_revision.rs`; `crates/pdf-script/src/told.rs`; ADRs 9954, 9955, 9957 to 9961, 9964, 9970, 9975 and 9976; Q2770.

The commit's changes with the functions around them: the rest of `redact.rs` and `redact/`, the non-test code of `cms`, `policy`,
`policy_rules`, `revocation` and `signature`, `pdf-model`, `pdf-script`'s engine, the script worker's client, `xfa-form`, `pdf-syntax`,
`quorra-transform`'s files, and `viewer-core`'s notes.

**Not read**: the image codecs, path cutting, forms, overlay and structure number tree of the redaction beyond what the commit
touches; the ledger rows; the other ADRs beyond their decisions as the code cites them; of the tests, all but the signature's readings, locks and
costs, the time-stamp's and the redaction's names.

## Fix groups, in order

No two share a file, so they can run beside each other.

| group | findings | owns |
|---|---|---|
| G1-one-reading | C01 | `crates/pdf-signature/src/revision.rs`, `src/revision/{reading,reach}.rs`, `src/revision/tests/what_reads_otherwise.rs`, `crates/pdf-syntax/src/document/{objects,object_streams}.rs`, a new ADR |
| G2-layers-under-a-lock | C02 | `crates/pdf-signature/src/revision/{defaults,view}.rs`, `src/revision/tests/what_a_lock_covers.rs` |
| G3-extents | C03 | `crates/pdf-syntax/src/document/extents.rs`, `crates/pdf-syntax/tests/hostile_shapes.rs`, a new ADR |
| G4-annotations | C04 | `crates/pdf-transform/src/redact/annotations.rs`, `src/redact.rs`, `tests/redact.rs` |
| G5-the-forged-time | C05 | `crates/viewer-core/src/notes.rs`, `tests/fixtures/forged_timestamp/` |
