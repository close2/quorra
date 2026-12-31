# 10750 — One list of commands, and each system's own way to hold it

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3458. Reopens the headings of ADR 4140 and its menu bar in the GTK header; keeps its table and its guard. Touches ADRs 0526,
1145, 6189, 8632.
Built by ADR 11172; what each leaves open stands in it.

## Context

**Elsewhere.** Four ways to hold a hundred commands ([`menus-compared.md`](../products/menus-compared.md)): a menu bar with toolbars (Okular,
SumatraPDF, everything on macOS), a ribbon (Foxit, Nitro, Power PDF), a list of tasks with a changing toolbar (new Acrobat, PDFelement), one row and
*more* (browsers, Papers). The editors that left the menu bar put a search box beside the ribbon.

**How it goes wrong.** A command stands in one tab of a ribbon and the person must know which; in a menu bar nothing shows what is worth trying. New Acrobat moved what people had learnt; the forum
thread about going back has 351 answers. Okular shortened its menu behind three bars, and a KDE designer wrote that most users would never find
signing there.

**Better in a specialised tool.** Nothing found: every specialised program read here takes one of the four.

**Ours.** One table for all windows, `viewer_host::menu::ENTRIES` (`crates/viewer-host/src/menu.rs:182`), under *Document, Edit, View, Go*. Qt shows
it as a menu bar, GTK as a menu bar inside the header bar, WinUI, the plain window and the confined one not at all
([`our-windows.md`](../products/our-windows.md)). *Document* holds fifteen entries from Open to fetching trust lists; highlighting stands in *Edit*.

## Decision

1. **One table stays the source**, with a heading, a name, a key for each system, and the ADR 4140 guard that every meaning has an entry. A window
   takes its menus, its ribbon and its row from it and invents none (11127).
2. **The headings are nouns, in this order: File, Edit, View, Go, Comment, Pages, Form, Sign, Document, Help.** A noun says what one works on, so a person who knows neither the
   program nor its words can guess it; the first four and the last are where every system's own programs have them. *File* is what today's *Document*
   mostly is; *Document* becomes the work on the whole of it: combine, split, make smaller, archive, check, attachments, earlier states. A new command
   goes under its noun, so nothing that stands moves.
3. **The bar is the system's**, in the plain form of the tools and, on KDE and macOS, in both (11127): menu bar on Windows, KDE and macOS; on GNOME two menus in the header bar, the first opening the same headings as its
   pages; in the windows that draw themselves a list of commands (10761). The maps are the full text: [Windows](../products/menu-map-windows.md),
   [macOS](../products/menu-map-macos.md), [GNOME](../products/menu-map-gnome.md), [KDE](../products/menu-map-kde.md),
   [plain](../products/menu-map-winit.md).
4. **A heading appears with its first command**, never empty and never as an advertisement. An entry that cannot be used now is dimmed, and its tip
   says why.
5. **The restriction menus** (ADR 1145) become one entry, *What This Document May Do ▸*, in *Document*, with the same ten questions and four levels.
   `/HideMenubar` still takes the menus and leaves the levels (ADR 6189): then the entry moves to the row's *more*.
6. **A place once given is a promise.** Moving an entry between headings needs an ADR, and for one release the command search (10751) answers under
   the old place too.

**Systems.** Above. Only the holder and a few words differ (*Settings…* on macOS, *Configure Quorra…* on KDE).

**Beneath.** Nothing but `viewer-host`'s table and the four hosts; GTK's wait for page one (ADR 8632) holds for the new menus. **Size:** 3 rounds:
table and Qt with GTK; WinUI's menu bar; macOS's.

**Scope.** None.

**Answered.** *Document* becomes *File*, and *Document* holds the work on the whole file (`doc/questions/A2948`, item 10).

## Not chosen

*A ribbon alone*: it takes height from the page and hides six of seven groups, so it is one of two forms (11127). *One menu for all systems*: GNOME and Apple both say otherwise in plain words.
*A list of tasks alone*: good beside a menu, bad instead of one. *Tools* as a heading: in every product read it is where things go that found no
noun.
