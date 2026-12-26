# 10241 — A file whose table was rebuilt is saved as a whole copy

> **Amended by ADR 10326**: a file whose `/Root` names no catalog is copied under a catalog of the copy's own, which holds the page tree and nothing else.

Status: accepted, 2026-12-25. ISO 32000-2 §7.5.4, §7.5.5 (Table 15), §7.5.6, §12.8.1; the owner's `doc/questions/A2805` (option 1 of
Q2805). Amends ADRs 4172, 5933 and 10116; extends ADR 4219. Code: `SaveError::offers_fresh_copy` in `crates/pdf-model/src/view.rs`,
`crates/viewer-core/src/viewer/editing.rs`, `crates/viewer-host/src/saving.rs`. Tests: `crates/viewer-core/tests/fresh_copy.rs`,
`crates/pdf-model/tests/save_round_trip.rs`.

## Context

An update chains to the table of the file it follows. A file whose table this program rebuilt by searching has none to chain to, so its
save was refused and a person's edits stayed in the window. The project's corpus holds 88 such files: 65 state a `/Root` past their own
`/Size` (ADR 5933), and the rest state no table that can be read.

## Decision

- **The refusal `UpdateError::Recovered` offers the copy that `UnstatedIdentifier` offers** (ADR 4219): the same event, the same command, the same
  question in every window. The core's two questions about a save, and where a restriction is asked, are unchanged.
- **The words are this refusal's own.** "A copy holds what this program found by searching the file for its objects, which may not be all its
  producer wrote" is added to the refusal, so it reaches a C caller and a .NET caller with the text they already get. The question all windows
  share now also says that a digital signature does not cross.
- **Encryption is carried as ADR 4219 has it.** The copy of a file in the clear is in the clear, and the question says so. The copy of an
  encrypted one opens with the passwords the file did, or with new ones if the person asks. A file that is both rebuilt and
  keyed on no identifier is one refusal and one offer.
- **The original is not touched.** The copy goes to `<name>.fresh-copy.pdf`, or the next free name. A person who says no keeps the edits unsaved in the window. The
  window stays on the original, so a second save asks again and writes a second copy.
- **No shape of the C ABI or of the confined protocol changes.**

## What was counted

`save_round_trip` writes the copy of each of the 88 and holds it to three things: it opens by its own table, it has the same pages, and every page
of it draws what that page drew under the unsaved edits, with the same reports but for objects' numbers. Then this tree, poppler and mupdf look for
the edit in it. 87 pass, and so does the copy of `issue15893_reduced.pdf`, which is saved only where the reader sets its restrictions aside. The lists of the refused became lists of the copied, the floors count saves again and rose, and none was lowered.

One is refused still, by name: `poppler-742-0-fuzzed.pdf`. Its only `/Root` names an object that is not Table 15's catalog dictionary. The
viewer shows its pages, but a copy stating that `/Root` is a file no reader need open, and naming another object as the
catalog would be this program's guess written as the producer's statement. The person is told so after answering the offer.

`issue15590.pdf` can be read by neither poppler nor mupdf before or after, so this tree alone judges its copy, and the list of such files names it.

## Consequences

The gate now draws pages, so it needs the sandboxed decoder and runs each document on a thread of its own (ADR 3941). It takes about two minutes
where it took seconds.
