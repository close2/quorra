# 11355 — A bar comes beside marked words and goes by itself

Status: accepted, 2026-12-30. Builds point 1 of ADR 10829. Clauses: ISO 32000-2 §12.5.6.10. Code: `crates/viewer-host/src/marked_bar.rs`, and the windows' halves beside ADR 11354's.

## Decision

1. **What it offers**: *Highlight* in the last colour, *Underline*, *Wavy Underline*, *Strike Out*, *Note* and *Copy*, each only where the document and the window have it. They are the menu's
   entries, so that name, key and picture are the same everywhere. *Link* is not there, because there is no machinery that makes one.
2. **Where**: the free place nearest to where the button was let go that touches no marked word, nothing of the window's own above the page, and not the pointer. **Where there is no such place, there is no bar**: the
   keys, the menu and the right click have all of it.
3. **It hinders nobody who only copies.** It takes no keyboard: Ctrl and C do what they do. It goes when the pointer is ninety pixels away, with a scroll, a press or any key, and Escape puts it away first.
   So there is no setting for it.
4. **By key**: after *Select All* it stands at the end of the marking until a key or a scroll, since the pointer has nothing to do with it. The tab key goes into it, whoever brought it; the arrows
   go along, *Enter* presses, Escape leaves.
5. **The letters**: `u` underlines, `j` draws the wave, `n` makes a note, beside `h` and `k`. A field, a box or a bar that has the keyboard keeps them for itself.

Ninety pixels is a choice: a hand that goes on reading has left it, one that goes for the bar has not.

## Not chosen

- **A fade.** Something half gone can be neither read nor pressed, and a person who asked for no movement would need another way.
- **A bar over the text where there is no room.** It would hide the words it is about.
