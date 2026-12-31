# 11497 — A close names what each button does

Status: accepted, 2026-12-31. Narrows ADR 10054's question and carries ADR 11126's fourth sentence to it. Clauses: none. Code: `crates/viewer-host/src/unsaved.rs`, `crates/viewer-host/src/restriction.rs`.

## Context

Every window asked before a close with *Go ahead* and *Do not*, and a second paragraph explained the two in quotation marks. The sentences began small, since they were made to follow a colon in the log. Over a file that was saved
with places still marked to be blacked out, the title asked about saving, which was not the matter.

## Decision

1. **The buttons say what they do**: *Close Without Saving* and *Keep Open*. Over a saved file with marks in it: *Close with nothing removed yet?*, with *Close Anyway* and *Keep Open*. Escape and the dialogue's own cross are
   *Keep Open*.
2. **Whole sentences**: what would be lost or can still be read, with the names of the files, and then one line on how to go on.
3. **What a question is about has its title and its two buttons** (`viewer_host::Subject`), and every window takes both from there: Qt, GTK, this program's own card, and over the C interface `quorra_owed_question_label`. All
   other questions keep *Go ahead* and *Do not*, whose texts explain the levels a person set.

## Not chosen

- **A third button that saves.** The first save asks where saves go, and a copy may be offered instead; the close would have to wait for all of it. *Keep Open* and then the save is two steps that a person can see.
