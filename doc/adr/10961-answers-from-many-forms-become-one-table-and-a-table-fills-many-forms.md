# 10961 — Answers from many forms become one table, and a table fills many forms

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §12.7.8, §12.7.4. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Acrobat gathers returned forms into a portfolio and exports a table [A-formdata]; PDFelement reads fields, or the same places on
many pages, into a table [W-data]. PDF-XChange goes the other way: a table, columns matched with fields by name, one filled file for each row
[X-fill]. It goes wrong when forms are of two versions, and when a spreadsheet turns a post code into a number.

**In ours.** One form's data can be read and written (`crates/pdf-model/src/forms_data.rs`, `crates/pdf-model/src/submission.rs`). No table, nothing
over many files.

## Decision

Yes: it is the everyday work of clubs, schools and offices, and needs no assistant.

1. **Form > Collect form data…**: choose files or a folder. A table appears with a row for each file, the first column its name, the others the
   fields. Files with other fields are named above the table rather than mixed in.
2. **Save the table…** as CSV with text kept as text.
3. **Fill from a table…** shows columns beside fields, matched where the names agree, and the first row filled in on the page as a proof. Then a
   folder, and a pattern for the names.
4. A value that a field refuses, too long or not in its list, is named by row and left out, and the file is marked in the report.
5. The originals are only read.

**Beneath the window.** A verb of the transform suite each way, with the window as its face, so that a script can do the same (3462). Each file is
read in a confined worker.

**Scope.** None of `CLAUDE.md` needs to change: filling a field is in scope, and its appearance is §12.7.4.3's.

**Size.** Four rounds.

## Not chosen

- A portfolio of answers, as Acrobat makes: a folder is one already.
- Writing a spreadsheet's own format in the first version.
