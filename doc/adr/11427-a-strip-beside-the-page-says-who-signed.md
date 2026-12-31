# 11427 — A strip beside the page says who signed

Status: accepted, 2026-12-30. Builds ADR 11102, points 1, 4, 7 and 8, and ADR 11106, points 1, 2 and 4. Clauses: ISO 32000-2 §12.7.5.5, §12.8.1, Table 166. Code:
`crates/viewer-core/src/signature_marks.rs`, `crates/viewer-host/src/signature_strip.rs`, `crates/viewer-gtk/src/host/signature_strip.rs`, `crates/viewer-qt/cpp/signature_strip.cpp`,
`crates/viewer-ui/src/chrome/signature_strip.rs`.

## The question

A page can draw a signature, a tick and a seal, and it cannot draw outside itself. So who signed is told beside the page, tied to the box of the signature. How wide is that place, what stands in it when
there is more than fits, what does a window have to know of it, and what does it cost a person who only reads?

## Decision

1. **The core says what and where, the host says how, a window draws.** `Viewer::signature_marks` answers a list of `SignatureMark`: what it marks, the page, and the corners on the screen. `Strip`
   makes plates, frames and leaders of it, with every word, shape and colour. A window draws `Shown` beside the page and `Over` on it, and tells which plate was pressed.
2. **The strip stands between the page and its scroll bar**, only where something is signed or looks signed. With words it is 176 logical pixels wide, and with shapes alone 44. It has words where the page's
   area and the strip together are 900 wide or more.
3. **A plate stands at the height of its box.** Plates never lie one over another; the one that does not fit goes down. A signature that has no box, or whose page is not in sight, has its plate at the
   foot, and that plate says which. Where the foot is full, the last plate says how many more there are, and a press shows them.
4. **The frame runs three pixels outside the box and is not filled**, two pixels thick at every zoom, and the leader goes from the nearest point of it to the plate. The box stays as its producer drew it.
5. **A box or a plate pressed opens the card and darkens the page** but for that signature. The leader stops at the card.
6. **Each kind has a shape of its own, not only a colour**: a tick, a mark to look at, a cross, a dashed ring. The shapes are lines stated once for all windows. Each colour stands out from its ground by three to
   one.
7. **The page moves once.** Whether a document is signed is known after page one is shown, so the strip appears then and the page is fitted anew. Making room for it in every document, signed or not, would
   take the room from everybody. Nothing of this is read before page one.
8. ***View > Signature Layer* turns it off, for as long as the window is open.** It is on as delivered. It says what it did, and also where there is nothing to show.
9. **F6 goes through the strip** after the line above the page. The arrows go from plate to plate, Enter opens the card. A screen reader hears a list of whole sentences, each with its page.
10. **It is neither printed nor copied nor exported**, and it is not there full screen.

The widths, the 900 and the thickness are choices. 176 holds *signed; an earlier version* at the size a window writes in; 44 is room for a finger (WCAG 2.2, success criterion 2.5.8 asks for 24); under 900
the words would take from the page what a person needs to read it.

**What was changed after signing** (ADR 11102, points 2, 3, 5 and 6) is not found yet. Its place is kept: it is one more kind of `Marked`, its flags are plates of another shape, and the strip, the frame, the leader, the
foot and the card take them as they take these.

## The windows

- **GTK, Qt and the own window** have all of it. Only the own window has no dark look, so its strip has none.
- **`quorra-confined` and the confined GTK window** dim both commands with the reason: their protocol does not carry how signatures stand.
- **The Windows window** dims both with a reason of its own. It needs calls of the C interface for the strip (its width, whether it has words, and of each plate the top, the height, the lines of its shape, the
  colour, whether it is dashed, the two lines and the sentence), for the strokes and the shade over the page, for a plate pressed, for the two commands, for the card's button, and for a click on the page.

## Not done

- A new plate is not announced to a screen reader (ADR 11102, point 9). The list is right when it is asked.
- A document that asks to be shown full screen still gets it (ADR 11106, point 5, left to the owner).
- The dialogue for printing says nothing yet (ADR 11106, point 6).
- The small pages of the panel carry no corner mark (ADR 11102, point 8).

## Not chosen

*A strip in every document*: it says *nothing here* to nearly everybody. *Whether it is on, kept in the settings*: a person who turned it off for one plan would not see it over the next contract. *The strip over the
page's edge*: a page can draw there too.
