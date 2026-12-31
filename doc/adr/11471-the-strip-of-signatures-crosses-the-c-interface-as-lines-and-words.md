# 11471 — The strip of signatures crosses the C interface as lines and words

Status: accepted, 2026-12-31. Follows [11427](11427-a-strip-beside-the-page-says-who-signed.md) and [11428](11428-a-card-says-who-signed-or-that-nobody-did.md) for the window behind the C interface.
Code: `viewer_ffi::window::signatures`, `viewer_host::signature_strip::edge`, `hosts/windows/Quorra.App/SignatureStrip.cs`.

## Decision

The window behind the C interface owes its caller one record, `QUORRA_OWED_SIGNATURE_STRIP`, whenever the strip or what is drawn over the page for it is another. The caller then reads the whole as it is now, a `quorra_signature_strip`: how wide the strip is, its plates from the top with their words, and every line that is to be drawn, as points with a thickness, a dash and a colour. The lines are the edge of a plate, the shape on it, and the frames and leaders over the page. While a card is up it also says how dark the page is and which place stays light.

**What a plate is of does not cross.** A caller names the plate that was pressed by its place in what it read, and the library knows what that was, even if the strip is another by then. So a change marked beside a signature, on a plate of another outline, needs no new function, no new number and no work in the caller.

**The card is the box of a note**, which has crossed since ADR 11421. It has one more button, `QUORRA_BOX_BUTTON_SHOW_SIGNED`.

*Is This Signed?* and *Signature Layer* are carried out by the window itself. No act is new.

## Why lines and not a kind

The other way is a number for each kind of plate, drawn by the caller. Every new kind would then be a change of the header and of each caller, and a caller that did not know a number would have to leave a warning out. Lines cost a few hundred floats at a frame in which something moved.

An edge has a colour too, a quiet one, so that a caller needs none of its own.

## What the Windows window does

- The strip is a column beside the page's area, so the page is told its smaller size as at any other change of size. The line above the page and the bar of a task lie over the page alone and hide no plate; where they leave the page less room, the plates begin as far down as the page does.
- A plate is a button named by its whole sentence, with its place among the others, in a group named *Signatures on this document*. F6 comes to the strip after the page; Tab and the arrows go from plate to plate.
- A plate keeps its height in large text, as in the other windows. From one and a quarter times the size on the lower line has one line, and from 1.6 times none; the tip and the card have all of it.
- In high contrast the shapes, edges and words have the system's colour for what stands on a button, since shape and dash tell the kinds apart without colour. The frames over the page keep their own colours: paper is light in every look.

## What stays out

The confined windows are not told how signatures stand, and still say so.
