# Review 3353 — New numbers, and the guard at saving

2026-12-26. A read-only audit of round 3351 (ADRs 10334 to 10338), read whole at `fb116d3bf` in the worktree `pdf-viewer-audit3353`. Nothing was
built or run: every finding rests on the code read, and each names the test a fix round writes first. A test named here has not been seen red.

Findings: [findings.json](3353-new-numbers-and-the-guard-at-saving-audit/findings.json). **0 high, 4 medium, 4 low.**

| id | severity | what | since | group |
|---|---|---|---|---|
| 3353-C01 | medium | Where `/Annots`, `/AcroForm` or `/Names` names an object that is itself a reference, a save puts a new value in its place and the producer's annotations, fields or names are gone from it | older; rewritten here | G1 |
| 3353-C02 | medium | An update's cross-reference stream can take the number of an object in use, in a file with numbers above 7 340 032 | this commit | G2 |
| 3353-C03 | medium | A mark on an added page of a file whose pages were found by searching: the guard refuses every save and offers no copy | this commit | G3 |
| 3353-C04 | medium | An added page whose content is in no structure element leaves the PDF/UA claim standing | older | G1 |
| 3353-C05 | low | An imported annotation keeps the other document's `/StructParent` | older | G1 |
| 3353-C06 | low | The bound on a new number is not asked of a long file | the bound is this commit's | G2 |
| 3353-C07 | low | The guard's words are wider than what it asks | this commit | G3 |
| 3353-C08 | low | Rows of the table of saves that pass when what they name breaks | this commit | G4 |

**No third high was found.** C01 is the nearest: it loses other people's notes in silence, on a file the standard allows. It is medium because no such
file was found among 4 651 on this machine. That search saw objects written plainly in the file; the standard forbids the shape inside object streams.

## 1. The number of a new object

Every caller, from `next_object_number`, `next_number`, `past_every_stated_number`, `ObjectId::new` and `ObjectId {`:

| caller | asks | right |
|---|---|---|
| `pdf-model` `view.rs` `next_number`, and through it `allocate`, `Update::beside`, `Supplying`, `found_pages::rooted` | the search where pages were found by searching, otherwise `next_object_number` | yes, but C06 |
| `pdf-syntax` `write.rs` `cross_reference_stream` | `next_object_number`, or one past the update's highest | **C02** |
| `pdf-syntax` `write.rs` `size_of_document` | what is stated, for `/Size` alone | yes |
| `pdf-signature` `store_update.rs` | `next_object_number`, of the file just saved | yes |
| `pdf-transform` `update.rs` (four), `attachments.rs` (two), `redact.rs` | the search | yes |
| `pdf-archive-convert` `Spare::of`, `numbered.rs`, `redrawn.rs` | the search; `Spare` asks each number again | yes |
| `serialize.rs`, `linearize.rs`, merge, split, optimise | number the whole output | yes: a lost object is written as null |

Cases put to the search:

- **Longer than 1 MiB.** Trusted only with a whole table of its own and a `/Size` past every number stated. A rebuilt, cut or part-read table is searched.
- **Hybrid, linearised, a wrong `/Size`.** All sections are asked for their highest number, `/XRefStm` among them, and the larger of that and `/Size` counts.
- **Encryption.** A reference is never encrypted; object streams are decoded by the document's key.
- **`12 0 R` in a string, a comment or a page's content.** The first two are tokens of their own, and the reading of an object stops at `stream`. A header found inside a stream's data only takes numbers out of use.
- **Generation above 0.** The number alone is taken, so no generation of it is given away.
- **Hostile numbers.** Above 32 bits they are passed over; a lone one far out moves nothing; decodes that fail are bounded by the document's own allowance.
- **Cost.** Once a document, at the first edit, on the thread that carries out the command.

## 2. The guard

It runs over the same objects the writer was given, after the writer. For healthy saves these were followed and none is refused: marks undone or deleted, a note
with its window, replies, a page read in part, a deletion on a damaged page, an `/Annots` of its own, files in a deep name tree, a file attached and taken out again.
What it refuses with no way out is C03. What it does not ask is C07.

What a person is told: the refusal names the page or file, and says that nothing was written. It does not say what to do next.

## 3. Marks on template and imported pages

Followed by hand for a note, a text box, a markup, an attached file, an imported annotation and an answer, through add, move, resize, retype, delete,
undo, redo, save, a second save and a reopening:

- The page's number is taken when the page is added, stands while the page does, and is the same after an undo and a redo. A step that adds a page is a step of its own, so nothing undone before it is redone after it.
- A replay puts an import's pages back before its annotations, the order of the first run.
- Two pages made of one template keep their marks apart. An answer to the template's own note answers the copy on its page.
- A second save starts from the file as it was opened, so it holds the first save's work once.
- A confined window stops keeping edits at an import, and says so. The new numbers therefore reach no list that is sent to another worker.
- Readers that ask the document for a page by its object (tab order, the accessibility tree, submission, destinations) were followed. For the new number they get no structure, which is right for a page that has none.

## 4. What a copy leaves out

ADR 10336's table is whole for what a save replaces. Of the objects the unsigning detaches, only those a signed field's `/V` and the catalog's `/Perms` name are
excepted; the field, the form and the catalog are reached and asked for. The merge, split, optimise and redaction writers do not ask the question: they are given no person's edits.

## 5. The PDF/UA doubt

Decided from the code. **With a mark on the added page the claim is taken out and said**: the page has no object yet when the mark is filed, so the filing answers that it cannot, and
the save records it. **With no mark the claim stays**, and that is C04. An imported annotation that states a `/StructParent` slips past the first case; that is C05.

## 6. The table of saves

`every_edit_is_saved.rs` reads the saved bytes and compares the marks, the count of pages and the field's value, which is what makes it worth having. Four of its rows do not test
what they name (C08).

## Doubts not filed

- A rebuilt file of some hundred megabytes is searched at the first edit, on the viewer's thread. The author measured up to 226 ms on 19 MB; nobody has measured a larger one.
- A file longer than 1 MiB that names a number past a sound `/Size` is ADR 10334's stated remainder, and was not filed.

## Fix groups

No two share a source file. All four can run beside each other.

- **G1, what a save adds to** (C01, C04, C05): `pdf-model` `view/writing.rs`, `view/writing/template_widgets.rs`, `attachment/filing.rs`, `forms_data.rs`, `submission.rs`;
  `viewer-core/tests/pdf_ua_claim_on_save.rs` and a new `pdf-model/tests/save_through_a_reference.rs`.
- **G2, numbers near the end** (C02, C06): `pdf-syntax` `write.rs`, `document/numbering.rs`, `tests/update_numbering.rs`.
- **G3, the guard** (C03, C07): `pdf-model` `view/writing/unheld.rs`, `view/pages.rs`, `view.rs`; `viewer-core/tests/fresh_copy.rs`.
- **G4, the table of saves** (C08): `viewer-core/tests/every_edit_is_saved.rs`.

G1 meets the open entries 3329-C07 and 3332-C05 in `view/writing.rs`.

## What was read, and what was not

Read whole: `document/numbering.rs`, `view/writing/unheld.rs`, `view/added_pages.rs`, `view/writing/template_widgets.rs`, `view/writing/found_pages.rs`, `view/attachments.rs`,
`every_edit_is_saved.rs`, `update_numbering.rs`, ADRs 10334 to 10338, and the commit's changes in `pdf-syntax`, `pdf-model` and `viewer-core`.

Read in part: `write.rs` 640–1640; `xref.rs` 225–480 and 3846–3960; `serialize/unsigning.rs` 1–470; `document/object_streams.rs` 160–860; `document.rs` 440–520;
`view/writing.rs` 100–2330 less 840–860 and 1065–1074, and 2682–2850; `view.rs` 1190–1640; `view/markup.rs` 60–1010; `view/comments.rs` 1–960; `view/pages.rs` 1–470; `view/pages/supplied.rs` 1–420;
`view/fields.rs` 33–330; `page.rs` 985–1420; `pdfua/filing.rs` 25–265; `open/edits.rs` 1–760; `viewer/editing.rs` 120–460; `kept_edits.rs` 1–180 and 820–1190. In the
transform, signature and archive crates, only the lines around each number taken.

Not read: the change to the ledger beyond its first lines; the archive tests the commit touched; the window hosts, but for the kept edits; `every_edit_is_saved.rs` was not run. Earlier
reviews were searched by file name and not read whole. Rounds 3335, 3345, 3346, 3347, 3352 and 3354 work beside this one and their trees were not read.
