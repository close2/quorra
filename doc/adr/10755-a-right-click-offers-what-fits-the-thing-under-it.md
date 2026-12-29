# 10755 — A right click offers what fits the thing under it

Status: accepted (`doc/questions/A2948`), in the smaller plan; built for three windows, and points 1, 2, 4 and 6 amended, by [11212](11212-one-menu-under-the-pointer-for-three-windows.md). Session 3458. Follows ADR 10750. Touches ADR 4046 (the Qt page answers the primary button alone).

## Context

**Elsewhere.** All products read have menus under the pointer. Thumbnails: insert, delete, extract, rotate, crop. Marked words: copy, highlight, link,
redact. Papers has one menu whose entries come and go; Okular starts it with a heading, *Page N*
([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** Lists as long as a menu, a command that stands nowhere else (KDE's guidance forbids it), a click beside the word that loses the
marking.

**Better in a specialised tool.** Not found.

**Ours.** None, in any window; the Qt page was made to do nothing on the right button (`crates/viewer-qt/cpp/window.cpp:5555`), so that it does not
mark words. GTK's confined window has three entries about files (`crates/viewer-gtk/src/confined/annotating.rs:285`).

## Decision

1. **What lies under the pointer decides**; the seventeen cases with their entries are in each map. Of several things, the topmost; for others there
   is the list of 10810.
2. **At most ten entries in three groups, one step of submenu.** What cannot apply is left out here, though menus dim it.
3. **Everything here is also in a menu or a panel.** A test compares the two when both are built from the table.
4. **The marking stays** when the click falls on it or beside it on the same line; only a click on another thing takes that thing instead.
5. **The keyboard opens it too** (menu key, Shift+F10), at the thing that has the focus.
6. **At marked words the first line is a row of small pictures** where the system has such a thing: copy, highlight, underline, strike out, note.
7. **The document may add nothing** and take nothing away here.

**Systems.** Windows: a flyout with the row on top. macOS: Control-click, no keys shown, as Apple asks. GNOME and KDE: their own popovers and menus.
Touch and pen: a long press.

**Beneath.** `viewer-core` already answers what is at a point for links, fields and comments; for pictures and things it needs 10810. **Size:** 1
round for the page, words, comments, links, fields, tabs; the others with their panels.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Keys shown beside the entries everywhere*: useful on Windows and Linux and shown there; Apple says no. *A round menu at the pointer*: nobody knows
it, and nothing read aloud can describe it.
