# 10967 — Files are combined by laying their pages in one field

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §7.7.3. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Combine opens a field of tiles, one for each file, dragged into order, opened into pages, with a choice of size, a portfolio
instead of one file, and going on when one fails [A-combine]. Nitro starts from the file manager's menu [N-combine]. It goes wrong on form fields of
the same name, and when a tick has the originals deleted [A-combine].

**In special tools.** PDF Arranger is nothing else: all pages of all files in one field, moved, turned, removed by hand, with undo [Z-arranger].

**In ours.** The hard half: merging with page ranges, alternating two piles, turning, deleting, reordering (`crates/pdf-transform/src/merge.rs:258`,
`crates/pdf-transform/src/pages.rs`), by command line. The Pages panel shows pages and changes none (`crates/viewer-host/src/panel.rs:2167`).

## Decision

Yes; for ordinary people it is the feature after reading and commenting.

1. **Document > Combine…**, or files dropped on the Pages panel, opens a field with every page. A file's pages have one coloured edge and can be
   folded to one tile.
2. Drag to move, a key to turn, Delete to take out, Undo for all of it.
3. **Front and back sides** joins two piles from a scanner, and turns the second round when asked.
4. **Save as…** writes a new file; no original is ever changed or deleted.
5. The report says what was joined: bookmarks as one group for each file, fields of the same name that were renamed, signatures that are no longer
   valid.
6. Taking pages out into a file of their own is the same field with the rest removed.

**By system.** The file manager's entry differs: a desktop file on Linux, a registered verb on Windows, a service on macOS (3462).

**Beneath the window.** The transform verbs in their worker; tiles from the panel's pictures.

**Scope.** None of `CLAUDE.md` needs to change: assembling is in scope.

**Size.** Four rounds.

**Left to the owner.** How page changes to the open file itself work is 3459's.

**In charge.** This ADR for *Combine…*. The grid is ADR 10822, clashing field names ADR 11058, taking pages out ADR 10823.

## Not chosen

- Shrinking pages to one size by default: it changes what a producer specified.
- A separate program.
