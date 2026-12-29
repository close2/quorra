# 10751 — A command is found by typing what one wants

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. The list is built, and point 4 amended, by ADR 11166; the field stands in the ribbon and not in the row (ADR 11188). Follows ADR 10750. Touches ADR 1192 (a modifier the table does not know).

## Context

**Elsewhere.** Foxit has a box in its title bar (Alt+Q), Nitro one on its first page, Power PDF *Find a Tool* beside the ribbon, PDF-XChange *Quick
Launch*. SumatraPDF opens a list on Ctrl+K. On macOS the Help menu's field finds every entry of the menu bar and points at it.
([`menus-compared.md`](../products/menus-compared.md), and the pages it lists.)

**How it goes wrong.** None of the pages read says that a box knows other words than the program's own, so who types "shrink" may never meet
*Optimize*. Foxit's finds commands, words in the document and help in one list, which mixes three questions.

**Better in a specialised tool.** SumatraPDF: a list of every command over the window, by one key.

**Ours.** Nothing of the kind. The names and keys are all in one table (`crates/viewer-host/src/menu.rs:182`), which is the hard half.

## Decision

1. ***Find a Command…*, Alt+Q**, in *Help* and as a field at the right of the row. A list opens beneath; typing narrows it; Enter runs; Esc closes and
   gives the keyboard back to where it was.
2. **Each line**: the name, the way to it (*Pages ▸ Rotate Pages ▸ Left*), its key. A dimmed command is found too, with the reason. That way the
   search teaches the menu.
3. **Other people's words lead there.** Beside each name the table keeps the words other programs and people use: *optimize, compress, shrink, reduce*
   → *Make Smaller…*; *organize* → *Pages*; *whiteout* → *Redact…*, whose line says that it takes the words out; *properties* → *Details…*; *settings,
   options* → *Preferences…*. The product pages of this study are the first source of them.
4. **Nothing typed yet**: the last five used, then *Preferences…* and *Keys*. The five are kept in memory only.
5. **It searches commands, nothing else**: not the document (that is *Find…*), not the net, not an assistant.
6. **The row can be changed** where the system has a way (KDE's *Configure Toolbars…*, macOS's *Customize Toolbar…*); elsewhere through *Change the
   Row…* on a right click. *As Delivered* puts it back.

**Systems.** macOS: the system's search in Help is the feature and is not built twice; it cannot know other words, so those are missing there. ⇧⌘/
opens it. Elsewhere Alt+Q; Ctrl+K belongs to links (ADR 10818).

**Beneath.** The key table learns the Alt modifier for this row alone, since ADR 1192 lets it through as nothing today. **Size:** 1 round for the list
in four windows, 1 for the changeable row.

**Scope.** None.

**Left to the owner.** Nothing.

## Not chosen

*Ctrl+K*: taken by links in all word processors and by 10818. *Ctrl+Shift+P*, as programmers know it: ours is *Preferences…* there, and GNOME gives it
to the print preview. *The box as the only way*: who does not know that a thing exists cannot type it.
