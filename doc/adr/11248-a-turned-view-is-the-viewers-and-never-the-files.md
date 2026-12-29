# 11248 — A turned view is the viewer's and never the file's

Status: accepted, 2026-12-29. Session 3487. Builds point 1 of ADR [10753](10753-one-command-has-one-name-and-turning-the-view-is-not-turning-the-page.md). Clauses: ISO 32000-2
§7.7.3.3 (Table 31's `/Rotate`). Code: `viewer_core::{RotateView, ViewTurn}`, `Open::{page, page_to_print, turn_the_view}`, `Viewing::turned`,
`viewer_host::menu::Does::RotateView`, `viewer_host::TurnNote`. Test: `crates/viewer-core/tests/turned_view.rs`.

## Context

*Rotate View* turns what a person sees by a quarter, for a page scanned lying down. The file must not move, and everything that translates between a place on the
page and a place on the screen must follow: marking, searching, links, fields, comments, measuring, what a reading aid is told.

## Decision

1. **The view's quarters are added to the page's `/Rotate` where the viewer builds the page, and nowhere else.** Table 31 lets `/Rotate` be any multiple of 90, so a turned view is a page
   this program can already show, and every mapping derived from the page object is right without knowing of the turn. `Document` is not changed and `interpret` is still a function of what it is given.
2. **What leaves the program is as the file has it.** A page for a printer is read without the turn; saving and the edits write the page's own space.
3. **The turn belongs to a document open in a window**, for all its pages. It is not saved, is no step of undo, and is forgotten as the document is closed. Going back in the history keeps it, since a
   step is a place and not a way of looking; `Command::View` with a whole `Viewing` restores it, which is how a worker begun again comes back turned.
4. **What stood in the middle stays in the middle.** Pages read before the turn lie the other way and are read again.
5. **It stands as *Rotate View ▸ Left, Right, As in the File* in *View*.** The menu under the pointer holds *Rotate View Left* and *Rotate View Right* on the page, with the submenu's words before the entry's, since "Left" alone says nothing there.
6. **Keys: Ctrl+Left and Ctrl+Right in the GNOME window, none elsewhere.** The plain maps had asked for Ctrl+Shift+Plus and Minus. On many keyboards Ctrl+Shift+= is how Ctrl+Plus is typed, so the key would turn the page of a person who wanted it larger. The cells of the maps are empty.
7. **The first turn in a window says: "Only the view is turned, and the file stays as it is."** One sentence, because it belongs in the line above the page (ADR 10759), among what was just done, which goes by itself. ADR 10753 adds that *Rotate Pages* would turn the file. No window has that command, and a sentence that sends a person to something that is not there is worse than none; whoever builds *Rotate Pages* adds its name here.

## Not chosen

*A turn applied to the finished picture.* Every mapping would have to be told of it one by one, and the one forgotten is found by a person whose click lands elsewhere.

## Cost

The document's search index of places goes cold at a turn, and the pages on the screen are read again: one page's reading, at a person's wish.
