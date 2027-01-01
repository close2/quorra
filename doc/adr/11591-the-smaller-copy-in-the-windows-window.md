# 11591 — *Make Smaller…* in the Windows window

Status: accepted and built. Session 3547. Draws ADR 11588's rows with WinUI's controls, as ADR 11587 has them in the other windows.
Clauses: none.

## Decision

1. **The dialogue is a `ContentDialog` that its own buttons do not close.** *Choose Where…* and *Stop* are its first two buttons, and both presses are cancelled: the library takes the dialogue down once the file is written. Only *Close* and Escape are the person's.
2. **A row's control is found by the library's number and changed where it stands.** Rows that came are put between the others. Where that moves the row with the keyboard down, it is brought into sight again, but only if it was in sight before. Where that row goes, or *Stop* can no longer be pressed, the keyboard goes to the way that is chosen.
3. **The arrows choose among the ways, and Tab comes to each.** A group of choices usually has one stop for Tab. Here each has a size, which one wants to hear without choosing it, since a choice changes what is worked out next.
4. **A share says that it opens.** It is a button whose automation peer has the expand pattern; WinUI's own `Expander` would hold its rows, and here they are rows of the dialogue like all others.
5. **What is typed counts when Enter is pressed.** WinUI says that a line changed after it has drawn it, which can be after Enter. What the library has not heard is told first, and nothing is saved by that press: the file it would have saved is the one for the size before.
6. **The size stands under the name of its way in a narrow window or with large text**, and where there is hardly room for the rows, what is said under them is the first of what scrolls.

## Not chosen

- *A window of its own*: every other question of this window is a `ContentDialog`, which keeps the keyboard and a screen reader inside it.
- *The library's whole line for a screen reader* (`QUORRA_SMALLER_ALOUD`): WinUI's controls say themselves whether they are chosen, ticked or open, and it would be said twice.
