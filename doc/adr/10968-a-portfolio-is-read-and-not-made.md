# 10968 — A portfolio is read and not made

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §12.3.5, §7.11.4. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A portfolio carries files of any kind with a cover page, a list and columns [A-portfolio, X-portfolio, N-portfolio]. It goes
wrong in readers that show the cover only; Power PDF says of its own batch runs that they do not reach the files inside [T-batch].

**In ours.** Shown with its columns, order and folders (`crates/pdf-model/src/collection.rs:75`), and its files are opened. Files can be attached to a
document (`menu.rs:246`).

## Decision

**No to making one**, yes to getting out of one.

1. **Save all files…** in the Files tab writes everything into a folder, with its folders.
2. **Combine its PDFs…** hands them to ADR 10967.
3. Somebody who wants several files in one envelope can attach them, which any reader understands, or make an archive file.

A portfolio asks its reader for something many readers lack; making them would create the trouble that people come to us to be rid of.

**Beneath the window.** Reading §12.3.5 is done; saving is the transform suite's attachments with a folder.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** One round.

## Not chosen

- Making portfolios because three products do: none of the pages read praises them.
