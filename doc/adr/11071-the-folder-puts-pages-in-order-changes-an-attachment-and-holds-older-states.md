# 11071 — The folder puts pages in order, changes an attachment and holds older states

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Clauses: ISO 32000-2 §7.5.6, §7.7.3, §7.11.4. Keys in square brackets are rows of `doc/products/tools-sources.md`.
Built by ADR 11332; what each leaves open stands in it.

## Context

**Elsewhere.** Fuse::PDF can open its files as they were at an earlier state [fuse-pdf]. Nothing else to compare was found. In a zip opened as a folder one
renames, replaces and copies, and that is what a person tries.

**How it goes wrong.** An action that every folder allows answers with *not permitted*. A page moved out with the file manager is deleted from the document, after
the copy; a program that copies first and deletes then does it unasked.

**Ours.** Deleting, putting in and attaching work. Every rename is refused (`crates/pdf-fuse/src/lib.rs:627`); an attachment cannot be saved over, so
opening a table from `attachments/`, changing and saving it fails (`doc/todo/58`). The owner has said yes to order by renaming (`doc/questions/A09`) and
to older states one can copy out (`A08`); neither is built.

## Decision

1. **Order by name**, as A09 has it: pages are `00100.pdf`, `00200.pdf`; `00150.pdf` puts one between. A name that says nothing, or one taken, is refused with
   a sentence.
2. **Saving over an attachment replaces it**, keeping its description and its place; saving over a page replaces its contents as ADR 10826 does. Editors
   that write beside and rename are understood.
3. **`history/`** has each state as a whole document, named by its number and date: `2 before 2026-12-28.pdf`. It can be read and copied, not changed.
4. **A deletion goes by the reader's level** for changing the document. A folder has nobody to ask (`crates/pdf-vfs/src/commit.rs:283`), so under *ask*
   it refuses today; opened from a window (ADR 11070), the window asks and names the page.
5. **Window**: 1 is the page grid, 2 a menu entry *Replace…* at an attachment, 3 *Document > Earlier states…*, a list that opens each beside the present one.
6. **Command line**: `quorra states a.pdf` lists them, `--save 2 -o old.pdf` writes one.

**Systems.** Names the file manager sorts by number or by letter: five digits come out alike.

**Beneath.** `crates/pdf-vfs/src/writing.rs`. A state is the file up to an earlier end mark (§7.5.6), so no writer is needed for it.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** 3 rounds.

**Left to the owner.** Nothing new; A08 and A09 are his.

**In charge.** This ADR for earlier states, in the window, the folder and the command.

## Not chosen

- *Going back by deleting the newest state in the folder*: one slip of the hand would lose an afternoon.
