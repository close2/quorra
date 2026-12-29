# 11281 — Going to a change is a command of its own

Status: accepted, 2026-12-29. Belongs to ADR [11280](11280-what-i-changed-stands-under-about-and-each-line-holds-what-can-be-done-to-it.md). Code: `crates/viewer-core/src/viewer/navigation.rs`,
`crates/viewer-core/src/open/past.rs`. Clause: ISO 32000-2 §12.3.2.

## The question

A click on a line goes to the place. A window has the page's number in the line; is that enough?

## Decision

**`Command::ShowChange(Moment)` names the line, and the core finds the place.** A page's number brings the page's top, and a note at its foot is then under the edge of the window. The core knows the rectangle
of the field, the mark or the note, in the state it has now, and brings the place to the middle of the window.

- **It is a place looked at**, so *Back* goes where the person was, and it is no edit: it is in no log and clears no redo.
- **What is gone is looked for where it was**: the place the file has for a thing deleted, and else its page. What is on no page, a file attached to the document, moves nothing.
- **It is named by the moment and not by its place in the list**, for a script's answer can put a line in between the click and the command (ADR 11257).

## Not chosen

*The rectangle in the list*: asked for every line at every edit, to be used for the one that is clicked, and stale after the next move of the thing.
