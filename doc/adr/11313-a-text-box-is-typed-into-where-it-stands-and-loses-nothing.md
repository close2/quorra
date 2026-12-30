# 11313 — A text box is typed into where it stands, needs no pointer, and loses nothing

Status: accepted, 2026-12-29. Amends ADR 4148 (a box is not asked for in a dialogue) and ADR 11298 (what that dialogue lost). Builds sentence 6 of ADR 11126. Clauses: ISO 32000-2
§12.5.6.6, §12.7.4.3. Code: `crates/viewer-host/src/annotating.rs`, `crates/viewer-host/src/annotating/colours.rs`, `crates/viewer-gtk/src/host/text_box.rs`, `crates/viewer-qt/cpp/window.cpp`.

## The question

The toolkit windows asked for the words of a text box in a dialogue. Its *OK* was a step, and Escape threw away what was typed. And no key put a box on the page.

## Decision

1. **The words are typed where the box stands.** The toolkit's own editor lies over the box in the size of the page, and moves with it. It is
   the colour the page is shown in under the box, and its letters are the box's own ink, in a light window and a dark one: the paper is read off the
   pixels, so a coloured page is followed, and so will be a look one gives one's pages (ADR 10979, not built), which must turn the ink with them.
   Its caret and the ground of marked words are the ink too, or black or white where the ink is not seen on the paper. The dialogue is gone.
2. **Every letter is the document's as it is typed**, as in a form field, so that there is nothing left to confirm. An undo takes back the typing as one step, and the box as another.
3. **Escape, a press elsewhere and another tool end the typing and lose nothing.** What one does not want is undone.
4. **Enter with the tool in the hand puts a box in the middle of what is in sight** and opens it. A second one stands below the first. The tool says so when it is taken in the hand. A box is moved and sized
   by its handles or the arrow keys, as every other.
5. **The confined windows keep a dialogue**, since their worker answers a step later than the next letter comes. Its only button is *Done*. That, Escape and the close button all keep the words. The Windows
   window does the same.

## Not chosen

- **To ask before the words are lost.** A question whose answer is nearly always the same.
- **A box where the pointer last was.** Who has no pointer has no such place.
