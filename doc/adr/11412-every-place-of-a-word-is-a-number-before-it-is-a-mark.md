# 11412 — Every place of a word is a number before it is a mark

Status: accepted, 2026-12-30. Builds the marking of ADR 10955 for one word. Clauses: ISO 32000-2 §12.5.6.23. Code: `crates/viewer-host/src/blackout/every_place.rs`, `crates/viewer-core/src/redaction.rs`.

## Decision

1. ***Black Out Every Place…* looks for the marked words, or else for what *Find…* was last asked for**, on a thread of its own beside the reading.
2. **It says the number first**: *"Miller" stands in 36 places on 3 pages.* and marks them on *Mark Them*. All of them are one step to undo and one line in *What I Changed*.
3. **It names what was not looked at** in the same line: words that are part of a picture, attached files, names and titles, other spellings.
4. **Past 5000 places nothing is marked and the line says so.** Each mark is an annotation, drawn and made again at each undo, and a word that stands so often is no word to take out by itself.
5. **What was found in a document that was changed since is looked for again** rather than laid on pages that have moved.
6. By mouse it is five steps at most, by key eight, and `tools/drive-windows.sh` counts them.

## What came with it

Closing the find bar gives the keyboard back to the page in GTK and Qt, so that F6 goes on from there. It went to whatever followed the hidden field.

## Not chosen

- **Marking while looking.** A short word marks a thousand places before anybody can stop it.
- **A window of its own with a list of the finds.** The pages show them, and the list of comments has a row for each once they are marked.
