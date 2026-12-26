# 10365 — What the guard at saving asks

Status: accepted, 2026-12-26. ISO 32000-2 §7.5.6, §12.5.2, §7.7.4. Amends ADR 10338. Code: `crates/pdf-model/src/view/writing/unheld.rs`.
Tests: the module's own.

## Context

ADR 10338 says a save looks for every mark. It looked for added annotations, deleted ones and attached files. It did not look for a producer's annotation that
was moved, resized, retyped or answered anew, nor for an attached file that was taken out. A writer that dropped one of those was not caught.

## Decision

**Those are asked too, as far as an answer needs no second copy of the writer.**

- A changed annotation of the file's own: the save writes the object that holds it. That something else was written there is not seen.
- A file taken out: the name tree no longer names it, unless one of the same name was attached since.

**What is not asked, by choice:**

- **What a changed annotation is written with.** The new rectangle or text is what the writer works out. Working it out again could only agree, or refuse a
  save that is right.
- **A field's value**, for the reason ADR 10338 gives.
- **The objects between the structure tree and an annotation.** A tree the writer could not search whole is told in `Written::structure_unsearched`.

`every_edit_is_saved.rs` reads the first two back from the bytes instead.
