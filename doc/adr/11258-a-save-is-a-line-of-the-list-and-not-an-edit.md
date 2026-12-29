# 11258 — A save is a line of the list and not an edit

Status: accepted, 2026-12-29. Builds point 6 of ADR [10840](10840-the-past-is-a-list-in-plain-words-and-everything-is-in-it.md). Follows ADR 9822.
Code: `crates/viewer-core/src/open/past.rs`, `crates/viewer-core/src/open/edits.rs`, `crates/viewer-core/src/saves.rs`. Clause: ISO 32000-2 §7.5.6.

## The question

After a save the past goes on. Where does the point of the save stand, what does an undo do at it, and when does the title say that there is something to save?

## Decision

1. **Saves stand beside the log**, each with the place it was made at, and the list shows them as lines of their own kind: *Saved*. As an entry of the log one press of Ctrl+Z would do nothing a person
   can see.
2. **An undo goes past it.** The document is then as it was before that save, and the next save appends what puts the file there (§7.5.6).
3. **The line stands once the bytes are on the disk**, not when they are handed over: a save that failed is no line.
4. **The title's mark compares what a save would write with what the disk holds**, so it stands on both sides of the save and is gone at it, whichever way a person came there.
5. **A save goes with its branch.** Undone past and followed by something new, it is a state nobody can go back to, and its line goes with the lines around it.

## Not chosen

*The save as an edit*, above. *Emptying the list at the save*, which is what others do and what ADR 10840 was written against.
