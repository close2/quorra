# Review 3288 — A page found from notes, and the draft of round 3286, read as changes

2026-12-24. A read-only audit of round 3275 (`f627f358b`, ADRs 9985 to 9988) and of round 3286's ungated draft (`a5d89a94e`, ADRs 10034
to 10041), which round 3287 builds. It was worked in the worktree `pdf-viewer-audit3288`. Nothing was built or run. The findings rest on
the code read; each names the test a fix round writes first.

Findings: [findings.json](3288-a-page-found-from-notes-read-as-changes-audit/findings.json). **2 high, 2 medium, 1 low.**

| id | severity | what | from | group |
|---|---|---|---|---|
| 3288-C01 | high | Two lookups at once file page notes against the wrong entries, and later lookups answer another page | 3275 | G1 |
| 3288-C02 | high | A signed revision that asks for a password opens as the current file, editable, under the signed title | older | G2 |
| 3288-C04 | medium | Two pages a sheet are shrunk, and the report says that they print at actual size, enforced or not | the draft | G4 |
| 3288-C05 | medium | A document a link opens is not asked about its requirements, and now performs its whole open action | older, widened by 3275 | G2 |
| 3288-C03 | low | The PDF/UA-2 check drops the bound on the header search, which ADR 10037 says does not reach it | the draft | G3 |

## The two high ones

**3288-C01.** A lookup asks once how many of a node's entries are noted, and then passes as many as are noted when it comes to pass them.
If another thread noted more in between, the steps it reads itself begin further on than it tells the notes. They are filed too early, and
stay so while the document is open. Drawing pages on several threads asks one `Pages` in exactly this way. The moment is short, but the
file is valid, the wrong page comes silently, and it comes to every later lookup beyond that place. A tree whose nodes hold unequal numbers
of pages is what shows it; a flat list of pages cannot. One thread alone was attacked at length and holds.

**3288-C02.** The signed bytes are opened without the password the document in front was opened with. The question for it forgets that
this was a signed revision, and the answer opens the whole current file in the tab that says it is the signed one. The draft mends the same
loss at the other question, of requirements (ADR 10041). This one matters most to the person who compares the two versions, who is then
shown the same version twice.

## What was attacked and held

- **The page lookup in one thread.** A `/Count` too high, too low or changing with the way down, a node with two parents, a cycle under one
  of them, entries that are no page, the visit bound inside a run, notes that are full, descending order, and a scanned document. The places
  are ways down the tree and not object numbers, which is what keeps two parents apart. The 8 MiB of the comment is not strict: walked entries,
  growth and the cost of a place are counted low, by a small factor.
- **Typing finished with as its page leaves** (ADR 9986), in the GTK, Qt, C and confined windows. A second commit finds nothing typed. A page
  turned by an event inside the commit, a document replaced, another in front, and a field of the same name on the next page were followed.
- **The open action of a document an action opens** (ADR 9987). No loop: go-to, launch, embedded go-to and thread actions into files are taken out.
- **Imports** (ADRs 10034, 10040). A primary and its subordinate replaced together in either order, a second import over the first, undo, and
  an FDF with fields beside pages, which asks both questions.
- **The writer** (ADR 10035) chains to the section the reader opened by. A rebuilt file is still refused, and the bytes signed stay.
- **The submission** (ADR 10036) sends no deleted annotation, and the moved or rewritten one as a save writes it.
- **XPS.** Every way back to a page's start now empties its dictionary. **The C session** reads the levels of the document in front.
- **Scripts at a save.** What a script before or after the save changes is drawn again, and what the save wrote is marked before the later script runs.
- **The arrays of numbers** (ADR 9988). The fourteen readers stop at the first element that is no number. The readers in `pdf-transform`'s
  redaction still close the gap. The queue's row 3231-S01 names them and has to stay open for them; no loss of a mark's removal was found.
- **The tests.** The new tests read would each fail with its fix taken out; none was run so. Two holes: no test asks the page notes from
  two threads, and none was found for the change in `viewer/printing.rs`, a script before printing that changes a page.

## What was read, and what was not

Read whole: `page/passed.rs`, `viewer/opening.rs`, `viewer/signed_revision.rs`, `view/form_import.rs`, `print-windows`' `arrange.rs` in its
decisions, the ADRs named above, and nearly all changed hunks of both commits. Read in the functions around the
change: `page.rs`, `interact.rs`, `viewer/outcomes.rs`, `viewer/editing.rs`, `structure.rs`, `submission.rs`, `view/comments.rs`,
`view/markup.rs`, `view/writing.rs`, `view/pages.rs`, `view/script_sites.rs`, `xref.rs`, `write.rs`, `native_window.rs`, the windows' `react.rs`,
the C surface's `window.rs`, and `xps/write.rs`.

Not read: the rest of those large files, `xps/read.rs` beyond its change, `xfa/generated.rs`, the C# host beyond its constant, the dialogues
of the Qt window, and whether each ledger row touched still says what is true. The draft's own list of doubts is known to round 3287 and is
not repeated here; C03 and C04 make two of them concrete.

## Fix groups

In this order; no two share a file.

1. **G1, page notes**: `crates/pdf-model/src/page.rs`, `page/passed.rs`, `tests/page_lookup.rs`. C01.
2. **G2, documents taken in**: `crates/viewer-core/src/viewer/opening.rs`, `signed_revision.rs`, `outcomes.rs`, `interact.rs` and their tests;
   `crates/viewer-host/src/native_window.rs`, `documents.rs`; `crates/viewer-ui/src/arrivals.rs`, `dispatch.rs`. C02, C05.
3. **G4, the print scale said**: `crates/print-windows/src/job/arrange.rs`, `job/steps.rs`; `crates/viewer-host/src/printing.rs`;
   `crates/print-job/src/sheet.rs`. C04.
4. **G3, table headers**: `crates/pdf-model/src/structure.rs`, `structure/tests.rs`, `pdfua/headers.rs`. C03.

G3 and G4 correct the draft and can go into round 3287 itself.
