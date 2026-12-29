# 11204 — The ribbon crosses the C interface as the row does, and on Windows it stands first

Status: accepted, 2026-12-29. Builds ADRs [11127](11127-the-tools-come-in-two-forms-large-with-words-or-small-in-a-row.md) and
[11188](11188-the-ribbon-is-the-same-table-drawn-large.md) for the window behind the C interface, on
[11173](11173-the-row-of-tools-crosses-the-c-interface-as-places.md). Clause: ISO 32000-2 §12.2 (`/HideMenubar`, `/HideToolbar`). Context:
`doc/questions/A2948`. Code: `crates/viewer-ffi/src/ribbon.rs`, `src/abi/ribbon_calls.rs`, `hosts/windows/Quorra.App/Ribbon.cs`, `RibbonTable.cs`,
`Named.cs`, `Faces.cs`, `Chrome.cs`.

## The question

`viewer_host::ribbon` says what the ribbon holds and what gives way. What of it does a C caller get, what does WinUI bring itself, and what does the window
show before page one, when the ribbon is what a person meets first there?

## Decision

1. **Lists of places, as for the row.** The line of tabs, the *File* menu, and the large, the small and the seldom commands of each group are lists of the same
   places. A window measures; `quorra_ribbon_fit` and `quorra_ribbon_fit_line` say what gives way. Nothing of the ribbon is written down in C#.
2. **How the ribbon stands is three numbers the library changes.** The form, the open tab, and whether the groups stand under the tabs, are folded away or are
   over the page: `quorra_ribbon`. A window names a step and gets the next state. Without a document it keeps the numbers itself, and hands them to the first
   document it opens, so that opening one does not turn the tools back.
3. **On Windows the ribbon is the first form**, as point 6 of 11127 has it, and the menu bar is out of sight while the ribbon is in it: the tabs and *File*
   hold every command. In the plain row the menu bar is back; so it is where a person hid the tools, or the document asks for `/HideToolbar`.
4. **Before page one only its room is kept.** The height follows from the size of text chosen in Windows and from nothing that must be measured, so the page
   does not move when the ribbon comes. The tabs, the open tab's groups and the menus are made once the first frame is on the screen. A document that shows no
   page, being locked or broken, has them once the window rests. `ToolRooms.MayBeFilled` decides it and `Quorra.Chrome.Tests` holds it.
5. **The fields go from form to form**, being the same elements; the typed text, the caret and the keyboard go along. Their width grows with the size of text chosen in Windows, and
   what then has no room gives way in the order it always does. A button that goes with its form leaves the keyboard to the page.
   **Words half typed in the page's field are a fact of the field**, and not of who has the keyboard: they differ from what the window last wrote there. They stay while a menu is open,
   while the form changes and while something else turns the page. They end when Enter turns the page by them, with Escape, when another document comes to the front, and when the person
   goes on with the page itself, by a key or a press on it: the field then says again which page that is, since a number nobody is typing any more would be read as the page's. A name that is refused stays, to be mended. The size's field keeps the same rule: [11233](11233-the-size-field-on-windows-is-a-box-and-a-list.md).
6. **Alt's letters are the library's and their display is WinUI's own.** Each tab is a scope of access keys, so Alt shows the letters of *File* and the tabs, and
   a tab's letter shows those of its commands. What WinUI cannot show, the letter of a tab behind the one button of a narrow window, and V, G and H, the window
   answers itself. The letters of the line stand in one line at the lower edge of their buttons; a command's letter stands on its own picture and a group's on its mark, since the
   place WinUI chooses by itself is often over another button. A tip in sight goes when the letters come or another tab opens.
7. **What a screen reader is told**: the line is a list of tabs with the chosen one, each group a toolbar with its name. WinUI's `TabView` and `Pivot` bring those
   roles with a look and a width of their own; three lines of a peer bring them to plain buttons.
8. **Ink comes from the theme's own names** through styles, so dark and high contrast change it while the window stands. Which tab is open is a line under it and
   not a colour alone.
9. **A tip has the name, the keys and the sentence**, in either form: a picture without words is otherwise nameless to the person who points at it.

## What it costs

Eight functions and a structure. A group is made in each of its shapes, as in GTK and Qt. The form is forgotten with the window. A group that has become one button
is reached by its digit and its commands then by the arrows, not by letters.

## Not chosen

*The row first and the ribbon by choice, as in GTK and Qt*: the person who sees the program for the first time on Windows would have to know that there is a ribbon.
*Making the ribbon before page one, since it is in sight*: its pictures and words are some fifty elements that the page would wait for. *A struct with the whole ribbon in it*:
strings owned by whom, and a layout that a new column breaks.
