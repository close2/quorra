# 10840 — The past is a list in plain words, and everything is in it

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3459. Clauses: ISO 32000-2 §7.5.6. Follows ADRs 0100, 0120 and 1787.
Built by ADRs 11256 to 11258, 11280, 11281; what each leaves open stands in it.

## Context

**Elsewhere.** Two arrows. Nitro and Bluebeam: an arrow beside them opens the past as a list, newest on top; choosing the fifth takes back five
[N-undo] [B-menu]. Foxit keeps 10 000 [F-manual].

**How it goes wrong.** Deleting pages is outside it (Foxit [F-manual], Tungsten [T-pages]), flattening layers too (Acrobat [A-flatten]); one release
of Acrobat recorded nothing at all [U-undo]. After a save it is empty in Bluebeam (*unsaved operations*).

**Better in a specialised tool.** Picture programs keep a panel of steps, and one looks at an earlier state by a click before deciding. No PDF program
was found that does.

**Ours.** Better below than anybody's: one log of all edits, undo and redo a replay of it (`crates/viewer-core/src/open.rs:424`, `open/edits.rs:269`).
In the window two words in a menu and two keys, `z` and `y`. **Ctrl+Z, which is what people press, means nothing on the page**: the table for Control
has no row for it (`crates/viewer-host/src/keys.rs:785`).

## Decision

1. **Ctrl+Z and Ctrl+Shift+Z work**, beside `z` and `y`, in every window. (Which keys at all is 3458's.)
2. **The menu says what**: *Undo: page 3 deleted*. Each edit has a sentence: *"30 May" to "3 June" on page 4*, *Note on page 2*.
3. ***What I changed***, in the Edit heading: the sentences with pages, newest on top, a small picture under the pointer. **A click goes to the
   place** and changes nothing. *Back to here* takes back all above it, pale until something new is done.
4. **Taking out one in the middle** is offered where nothing later rests on it; since undo is a replay, it is the log without that entry. If something
   rests on it the row says what.
5. **All edits are in it**: pages, layers, title, forms. **A rule**: no edit is added to the windows without its undo. What cannot be undone, a clean
   copy, is a new file and not an edit.
6. **Saving does not empty it.** The point of the save is a line in the list.
7. The list can be written out as text, for the person who has to say what was changed.

**Systems.** macOS: Cmd+Z, Shift+Cmd+Z.

**Beneath.** A sentence for each edit, in `viewer-host`. **Size:** 2 rounds.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Keeping the list in the file*: it would tell everybody what one thought better of. (The *old bytes* do stay in it: 10842.) *Branches of the past*:
for the few.
