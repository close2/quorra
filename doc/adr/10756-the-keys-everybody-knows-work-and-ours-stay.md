# 10756 — The keys everybody knows work, and ours stay

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Reopens ADR 8887 (three chords for attached files) and adds to ADRs 0526, 1192, 4191.

## Context

**Elsewhere.** Nearly all agree on Ctrl+O, S, P, W, Z, X, C, V, A, F, + and −; most on Ctrl+0, 1, 2 for page, actual size and width; Alt+Left and
Right for back and forward; Ctrl+Shift+I, D, T for inserting, deleting and empty pages. Letters alone choose tools in Papers and SumatraPDF; Acrobat
and Foxit have them switched off as delivered ([`menus-compared.md`](../products/menus-compared.md)).

**How it goes wrong.** One types into a field that has lost the keyboard, and seven letters strike out a line and delete a comment. Two programs give
one chord to two commands. A person on a German keyboard has no `[`.

**Better in a specialised tool.** Okular, and every KDE program by its system's rule: each action has a key or can be given one, in one list.

**Ours.** Letters do nearly everything (`crates/viewer-host/src/keys.rs:620`). Ctrl+Z, Ctrl+Y, Ctrl+A, Ctrl++, Ctrl+0, F3, F11, Alt+Left and F1 do
nothing ([`our-windows.md`](../products/our-windows.md)). Ctrl+D attaches a file to the document, Ctrl+Shift+D to a page.

## Decision

1. **The usual chords are added** as the maps give them, before any new feature. The reason is that they are the systems' own: a person's fingers do Ctrl+Z and Ctrl+S
   in every program of the day, whichever PDF program they had before. It is the cheapest gain of this study.
2. **Our letters stay and stay on.** One switch, *Letters alone choose tools*, turns off those that change something: Z, Y, H, K, T, E, U, N, Del
   keeps its meaning. The first time a letter alone changes a document in a session, the message line says what was done and *Undo*.
3. **Ctrl+D and Ctrl+Shift+D leave the attachments.** ADR 8887 gave them because Ctrl+D was free in our table. A chord hit by mistake should open
   something to look at or something one sees and can undo; one that writes a file into the document does neither, and attaching is too seldom for two chords. New: *Details…*, beside the systems' own
   Alt+Return, and *Delete Pages*; most editors read here agree. The attachments keep their entries in menus and panel, and
   Ctrl+Del.
4. ***Preferences…* is Ctrl+,** and keeps Ctrl+Shift+P for those who learnt it.
5. **Actual size, page, width**: Ctrl+1, 0, 2 on Windows. On GNOME and KDE Ctrl+0 is *normal size* by GNOME's rule and Okular's neighbours; the page
   is Ctrl+9 there. The letters 0 and W stay.
6. **A field or a line being typed in has the keyboard first**, as ADR 4140 has it: chords are shown in menus and not installed as shortcuts. What a
   field does not use (Ctrl+S, Ctrl+P, Page Down) goes on to the window.
7. ***Keys*** shows the whole table, printable, by heading. A key of one's own is set there; one already taken names its holder.

**Systems.** macOS: ⌘ for Ctrl, ⌘I for *Details…* (Apple's own list), ⇧⌘Z for redo, no function keys. KDE: *Configure Keyboard Shortcuts…* is the
system's dialogue.

**Beneath.** `Key` learns the function keys, comma and digits (`keys.rs:156`); `Modifiers` learns Alt for four rows. **Size:** 1 round for the chords,
1 for keys of one's own.

**Scope.** None.

**Answered** (`doc/questions/A2948`). Letters are on as delivered; the two chords of ADR 8887 are given up.

## Not chosen

*Letters off as delivered*: people who chose this program lose what they have. *Asking at the first letter*: a question in the middle of
reading. *Copying one product's whole key list*: ours are few and learnt, and it would take them away.
