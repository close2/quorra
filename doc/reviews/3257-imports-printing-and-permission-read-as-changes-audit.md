# Review 3257 — Imports, printing and permission, read as changes

2026-12-23. A read-only audit of two rounds of train S before they land: round 3244 (`bc15e90fd`, ADRs 9861 to 9868, an import leaves
typed text alone and a reversed job prints the pages chosen) and round 3230 (`7e3a63e0c`, ADRs 9789 to 9796, what a person allowed
reaches the document it was asked for). It was worked in the worktree `pdf-viewer-audit3257`. Nothing was built or run; every finding
rests on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3257-imports-printing-and-permission-read-as-changes-audit/findings.json). **0 high, 2 medium, 3 low.**

| id | severity | what | new with |
|---|---|---|---|
| 3257-C01 | medium | an FDF field's `/RV` is decoded before it is charged, and a text of language escapes alone is charged nothing | 3244 |
| 3257-C02 | medium | every reply to a file attachment decodes the attachment's whole text to learn whether it is empty | 3244 |
| 3257-C03 | low | quorra's own window: a list held for an answer is not shown where another document came to the front meanwhile | 3230's claim, unmet |
| 3257-C04 | low | quorra's own window: a file that arrives during a print takes the front, and the job stops | older; 3230 states the rule |
| 3257-C05 | low | quorra's own window: a yes kept during a print outlives the file that asked, where that file is replaced | 3230 |

**Nothing holds train S.** C01 and C02 need a file made to do harm, and cost time, not data. In C04 nothing wrong is printed. C01 is
the one to fix first: it leaves open the bound round 3244 was written to close.

## The questions, answered

1. **Started, read, sent or passed without leave.** No order of question, tab change, close and answer was found that starts a
   program, sends a file or passes a restriction the person did not allow. A path comes from the document asked about. C05 is the one
   answer that can act on another file: a yes to full screen.
2. **The C interface.** The changed calls refuse a null, a zero and an impossible length as `quorra.h` says. No path frees twice. A
   question answered twice is answered by its number, and the second answer is told there is none.
3. **Typed content.** Clear, typed, reset and imported values above and below one another end as ADR 9861 states. An undo that erases
   an import is 2375-F02, already filed.
4. **A print job.** The spool was worked through by hand for odd, even, listed and reversed pages, one side and both. No page is
   missing, doubled or on the wrong side, and a blank back is a page of the spool. Nothing sends a job twice.
5. **The connection to a printer.** Headers and answers are bounded, a redirect is refused, and a stop before the last chunk leaves an
   incomplete request. One narrow case is under *Not settled*.
6. **A hostile file.** C01 and C02.
7. **Windows that differ.** C03, C04 and C05 are all quorra's own window against the shared rule.
8. **Tests.** Those read would fail without their fixes. No window has a test of a held list after a tab change, which is what hid C03.
9. **What the rounds left** is in their records and is not filed again.

## Looked wrong, and holds

- Qt looks a held list up by the place of its control. The change of tab is drained and refreshed first, so the place is the arriving
  document's, and the window rebuilds its controls before it reads the place.
- A `no` to Table 22's bit 12 counts as granting a print: it asks how a job is printed, not whether.
- Two answers kept during one print, each starting a print, go one after the other.
- A script of a closing document may ask for a relative link, which is resolved beside the document in front. It can only become a
  `file:` address, which no window hands over.
- A list a yes may open is held during a print although it might open none: the answer cannot know.

## Not settled

- Over TLS the connection's limits are counted for each read of the socket's data. A printer that sends bytes one by one inside one
  TLS record may keep a job waiting past the minute ADR 9868 states. This was read in part of the library alone and is not filed.
- Where only a template's list was cut, the report's sentence says the field values were not imported.
- Between the asking of a path's kind and its opening the file can change; ADR 9790 states it.

## Fix groups, in order

| group | findings | owns |
|---|---|---|
| F1 | C01 | `crates/pdf-model/src/{forms_data,variable_text,named_page}.rs`, `crates/pdf-model/tests/hostile_forms.rs` |
| F2 | C02 | `crates/pdf-model/src/popup.rs`, `crates/pdf-model/tests/hostile_walks.rs` |
| F3 | C03, C04, C05 | `crates/viewer-ui/src/bin/quorra/{app,arrivals,dispatch,presentation}.rs`, `typing/choices.rs`, `window/headless.rs`, `window/headless/replaced_file.rs` |

No two groups share a file, so they can run beside each other.

## What was read, and what was not

Read whole: ADRs 9861 to 9868 and 9789 to 9796, both records, every source diff of both rounds, `native_window/requests.rs`, quorra's
`printer.rs`, and Qt's print dialogue function. Read around the changes: `forms_data.rs`, `popup.rs`, `print_route.rs` and its panel,
`print_submission.rs` and its connection, `native_window.rs`, `policy.rs`, quorra's `app.rs`, `dispatch.rs` and `arrivals.rs`, the GTK
and Qt hosts' tabs, forms and printing, the C interface's window, and the Windows application's question, launch and text paths. The
test diffs of both rounds were read.

Not read: the ledger and teaching diffs, the parts of the files above that lie outside the changes and their callers, and the TLS
library beyond the functions the connection calls. The C# was read and not compiled. No subagent was used.
