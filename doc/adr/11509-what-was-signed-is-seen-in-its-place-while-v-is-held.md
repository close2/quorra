# 11509 — What was signed is seen in its own place for as long as V is held

Status: accepted, 2026-12-31. Carries out [11102](11102-what-was-changed-stands-on-the-page-in-a-layer-of-the-window.md), point 6, with another letter.
Code: `Command::AsSigned`, `crates/viewer-core/src/viewer/looking.rs`, `Strip::asks_to_look`, `quorra_window_let_go`.

## The question

Two versions side by side ask the eye to go to and fro. Two versions in one place, one after the other, ask nothing: what moves was changed. ISO 32000-2 §12.8.1 NOTE 1 is what allows it: "if the signature is valid, the state of the document can be recreated as it existed at the time of signing".

## Decision

**The letter is V, for *version*, and not S.** S saves the document, and Shift+S shows the separations. A key that saves when it is tapped and shows an old version when it is held would sooner or later write a file nobody meant to write.

**The core does it, and no host learns a second name.** What was signed is a document of its own inside the viewer, opened as *Show What Was Signed* opens it. While it is looked at, only what is asked of *the front* is answered of it, for that is what is on the screen: the frame, the pages in sight, what lies under a point. Everything asked of a document by its name (its facts, whether it is saved, what was edited) is answered of the present one. So a window's tabs, its title, its line and its store of unsaved work do not hear of the look, and cannot take the old version for the new.

**Nothing can happen to the document meanwhile.** Every command but the few that answer a drawing or tell something of the window puts the present state back first, and is then carried out on that. A scroll during the look scrolls the document as it is.

**The page is found by its object, not by its number**, since a page may have been put in before it. Where the page was not there when the document was signed, a sentence says so and nothing changes.

**Which version**: the last signature that is of another version than what one looks at, for the change one is at or last went to, and else for any change. It is the rule by which a card offers *Show What Was Signed*. A signature that does not fit its bytes is never chosen.

**The strip stays, its lines go.** A strip that went would make the page wider, and the page would jump. The violet frame (ADR 11507) and the line above the page say what one sees, and how to get back. That line stands alone meanwhile, for what the others say, *this is not what Anna Berg signed* among them, is of the document as it is; they stand again as they stood once the key is let go.

**The command *Show the Signed Page*** does the same without holding, until it is chosen again: for a person who cannot hold a key, and for a window without one. A window that loses the keyboard while V is held is told that it was let go, for the release goes to another window.

## Costs

The page is drawn anew at each change of version, in both directions, for a host keeps the last picture of a page by the document's name and takes the later state for the one that stands. Until the new one has come the last one is seen, so nothing flashes white. The signed version stays in memory until its document closes: its objects, not its bytes, which the two share.

## By the way

- Under X11 a held key repeats as releases and presses, and Qt takes a release for the last one where the next press has not come yet. The Qt window therefore counts a release only when no press has followed it for 50 ms.
- The GTK window ended with a fault inside cairo when a second card came up in place of a first, where GTK draws without a graphics device: cairo does not survive an odd-even clip in a frame that is drawn again from its record. The dark round a card is made of plain rectangles now, and the lines are clipped by the same.
