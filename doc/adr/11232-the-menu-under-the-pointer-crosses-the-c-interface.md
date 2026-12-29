# 11232 — The menu under the pointer crosses the C interface

Status: accepted, 2026-12-29. Builds ADRs [10755](10755-a-right-click-offers-what-fits-the-thing-under-it.md) and [11212](11212-one-menu-under-the-pointer-for-three-windows.md) for the window
behind the C interface, on [11173](11173-the-row-of-tools-crosses-the-c-interface-as-places.md). Context: `doc/questions/A2948`. Code: `crates/viewer-ffi/src/window/context_menu.rs`,
`src/abi/context_menu_calls.rs`, `hosts/windows/Quorra.App/PointerMenu.cs`, `RestingPress.cs`, `MainWindow.xaml.cs`.

## The question

`viewer_host::context_menu` says which lines fit a thing and what a line does. What of it does a C caller get, who remembers the thing the menu was opened at, and what does WinUI bring itself?

## Decision

1. **A menu is opened, read as places, and answered.** `quorra_window_context_menu` opens it and says how many groups there are and how many of them are small pictures; the lines are places in the
   library's table of commands, as in the row and the ribbon. Nothing of it is written down in C#. A command that stands in a menu inside a menu says that one's name first, *Rotate View Left*:
   the caller puts the two words of the row together.
2. **The window behind the interface keeps the open menu, and with it the thing.** A caller names a line only. A line that is not in the open menu does nothing, and neither does one whose document is
   no longer in front. One menu is open at a time, and choosing ends it.
3. **Four ways to ask**: at a point, with the keyboard, at a tab, and in a field whose control has a menu of its own. The last is for WinUI's text boxes, which know that they are asked but not where on
   the page: they keep *Cut*, *Copy* and *Paste* and get our lines beneath, as 11212 point 8 has it.
4. **WinUI's one event for all of it.** `ContextRequested` comes for the right button, a long press, the menu key and Shift+F10. A finger's or a pen's press waits as 11212 point 11 says;
   `RestingPress` decides it without XAML, so `Quorra.Chrome.Tests` holds it.
5. **Small pictures at marked words**, in a `CommandBarFlyout`, which is what Windows' own programs show there; a plain `MenuFlyout` elsewhere. Keys stand beside the lines, and in a picture's tip.
   The flyout stands whole from the start, without WinUI's button "…". WinUI gives the words beneath a picture a room that does not grow and breaks a longer word anywhere, so with
   large text the pictures stand without words, which their tips and names still have.
6. **Asked with the keyboard, the menu stands beside the thing**, whose corners the library gives, and in the upper middle of the page where there is none. Under a finger it stands above.
   At marked words it stands along the marked line that was pointed at and not over it, from the pointer too: they are what the person is about to change. A line that is turned has it at the pointer.
7. ***Find…* at marked words** opens the find bar with those words in it; `quorra_window_find_needle` gives them.
8. ***Find a Command…* is left out**, since this window has a field and a menu for it.
9. **Nothing is made before a person asks**, and a flyout goes when it closes.

## What it costs

Seven functions. The tab's menu is there and tested behind the interface, and cannot be seen: the Windows window has no strip of tabs yet. In an open note's window the text has WinUI's own menu, and the
comment's lines are at its title bar.

## Not chosen

*The thing handed to the caller and back*: a caller could then ask for a line about a thing it was never offered for. *Words and pictures of the lines over the interface*: the caller has them by place already.
*A menu of our own in a field*: it would lose what WinUI knows about the clipboard and the spelling.
