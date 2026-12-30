# 11322 — The list of changes crosses the C interface as rows of a panel

Status: accepted, 2026-12-30. Gives the Windows window ADRs [11256](11256-a-deed-is-told-as-a-value-and-worded-in-the-host.md) and [11280](11280-what-i-changed-stands-under-about-and-each-line-holds-what-can-be-done-to-it.md). Code: `viewer_ffi::window::changes`,
`viewer_ffi::abi::change_calls`, `hosts/windows/Quorra.App/Panels.cs`.

## Decision

1. **The list is rows beneath the document's information**, where the other windows have it, read by the calls every panel is read by. Four kinds of row are new: show the change, *Back to Here*, take it out, copy the
   list. What a row is about crosses as two counts, `edits` and `acts`, which the caller hands back and never reads.
2. **How a line stands is a word and not a look**: done, taken back, taken out. The window makes the last two pale and struck through, and the sentence says it for whoever hears it.
3. **A caller says whether the list is in sight.** While it is not, nothing is built, whatever is edited, and a caller that never says so has no list. In sight, it is built again when it has moved, and the Windows window
   changes the rows that differ, so the keyboard stays where it was.
4. ***Undo* and *Redo* have their words from the window and not from the table**, by a call of its own; a flag names the two rows, so that a caller asks again for them alone.
5. **The search for a command shows the same words.**

## Not chosen

*A structure for a line*: its size would be part of the interface for good. *The sentences built in C#*: they would be written twice.
