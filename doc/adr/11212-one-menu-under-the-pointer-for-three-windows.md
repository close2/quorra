# 11212 — One menu under the pointer for three windows

Status: accepted, 2026-12-29. Session 3482. Builds ADR [10755](10755-a-right-click-offers-what-fits-the-thing-under-it.md) for the Qt, the GTK and the own-drawn window, and
amends it (points 1, 2, 4 and 6). Keeps ADR [4046](4046-the-qt-page-answers-the-primary-button-and-its-toolbar-has-names.md): the second button still presses nothing. Clauses: ISO 32000-2 §12.5.1, §12.5.6.5, §12.5.6.14,
§12.6.4.8. Context: `doc/questions/A2948`. Code: `crates/viewer-host/src/context_menu.rs`, `crates/viewer-gtk/src/host/context_menu.rs`, `crates/viewer-qt/cpp/context_menu.cpp`,
`crates/viewer-qt/src/host/context_menu.rs`, `crates/viewer-ui/src/chrome/context_menu.rs`, `crates/viewer-ui/src/bin/quorra/context_menu.rs`.

## The question

10755 says what stands under the pointer. What does one model have to say so that three windows, and later a fourth over the C interface, open the same menu, and what does
a line mean when the thing it is about is neither held nor focused?

## Decision

1. **`viewer_host::context_menu` asks, offers and carries out, and holds names of the table alone.** `under` and `focused` give the thing, `offer` its lines as places in the table of
   commands, `carry_out` what a chosen line comes to. A name that is not in the table is no line, so nothing can stand here that stands nowhere else. Things are small values and lines are
   numbers, which a C interface carries.
2. **A line is about the thing the menu was opened at.** *Delete* on a comment deletes that comment, held or not, and *Hold a Thing* takes hold of it. In the menus of the window the same commands
   wait for a held thing; here they do not, and are not dimmed for it.
3. **What the reader's levels refuse is left out**, by the same question the command itself is asked (`Viewer::refuses`), a locked annotation's own `Locked` flag with it. *Ask* and *warn* leave the line there: the question comes when it is chosen.
4. **Marked words come before what lies under them, and after what lies beside them.** On the marking the marking is meant, even over a link. Beside it on the same line, up to six heights of the line
   away, it is meant where nothing else is there. The six is a choice: about two words. The line is found along the quadrilateral's own edges, so a turned page is no exception.
5. **A comment that covers a link is what is meant**, though a click goes on following the link: who points at a comment sees the comment. An open note's window counts as its comment.
6. **A new command, *Follow the Link***, in *Go*. 10755 wants every line in a menu too, and there was none for this one. In the menu under the pointer it is a click where the person pointed, since
   §12.6.4.8's `/IsMap` sends the point along; in *Go* it activates the link the keyboard is on.
7. **Small pictures at the head only in GTK.** GNOME's programs have such a row in their menus; no KDE program does, and there the same lines stand as words with their pictures. The own-drawn
   window does as KDE does. A picture has its name in its tip and for a screen reader.
8. **A field that is typed into keeps the menu of its toolkit**, with *Cut*, *Copy* and *Paste*, and has our lines beneath. The own-drawn window has no toolkit, so it has those three itself: they are the
   field's keys and not commands of the table.
9. **Where nothing fits a thing, the page's menu opens.** No answer at all looks like a program that did not hear.
10. **In the own-drawn window *Find a Command…* moves from the button to the page's menu.** 11166 put the list on the second button since that window has no menus; it is now one step further, and still in
    reach of a mouse alone.
11. **A long press asks, for a finger and a pen, and is not told to the page.** A press takes the marking away, so the press of a finger or a pen waits until it moves or is lifted. It then counts from where it began. A mouse's
    press is told at once, as before.
12. ***Close Tab* on a tab behind closes that one** and leaves the one in front in front. A document with unsaved work comes to the front with its question.
13. **Nothing of it is made before it is asked for**, and it goes when it closes. A test in each window says so.

## What it costs

A tap is told to the page as the finger lifts and not as it lands, so a button of the document lights up later under a finger. The own-drawn window hears no touch at all, and so no long press. In Qt a long
press on a tab does nothing.

## Not chosen

*Dimming what cannot apply*: 10755 decided it. *Marking the word under a right click where nothing is marked*, as some programs do: ADR 4046 and 10755 have the second button change nothing.
*Lines the maps have and no command does*, shown dimmed: they come with their commands.

## Left

- With their commands: *Paste* on the page, *Note*, *Reply*, *Done*, *Copy Its Words*, *Copy the Address*, *Copy as*, *Rotate View*, *Suggest Changes*, *Link…*, *Redact…*, *Reset This Field*, *Close the Others*, *Show in
  File Manager*, *Copy the Path*, *Split*. No line has a submenu yet.
- With their panels: small pages, contents, layers, attached files, comments in the panel, the rows' own menus.
- With what `viewer-core` does not say about a point yet: a picture or a thing on the page (10810), a signature apart from another field.
- The two confined windows. The Windows window has it over the C interface: [11232](11232-the-menu-under-the-pointer-crosses-the-c-interface.md).
