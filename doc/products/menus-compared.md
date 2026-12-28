# The menus compared: where people look first

By round 3458, 2026-12-28. Drawn from the pages beside this one: [Acrobat](menus-acrobat.md), [Foxit](menus-foxit.md), [PDF-XChange](menus-pdf-xchange.md), [Nitro](menus-nitro.md), [PDFelement](menus-pdfelement.md),
[Power PDF](menus-powerpdf.md), [Preview](menus-preview.md), [Okular](menus-okular.md), [Papers and Evince](menus-papers-evince.md), [SumatraPDF](menus-sumatrapdf.md), [browsers](menus-browsers.md).
Their addresses are the evidence here too; an address stands below only where it is not on one of those pages. Ours: [`our-windows.md`](our-windows.md). What we propose: the maps ([Windows](menu-map-windows.md), [macOS](menu-map-macos.md), [GNOME](menu-map-gnome.md), [KDE](menu-map-kde.md), [plain window](menu-map-winit.md)) and ADRs 10750 to 10761.

## Four ways to hold the commands

| way | who | good at | bad at |
|---|---|---|---|
| menu bar and toolbars | Okular, SumatraPDF, Preview, PDF-XChange (classic), Acrobat (classic), all on macOS | everything is in one list, each with its key; learnt once | long; nothing shows what is worth trying |
| ribbon | Foxit, Nitro, Power PDF, PDF-XChange (new) | tools for one task lie side by side, large | takes height; a command sits in one tab and one has to know which |
| task list and changing toolbar | Acrobat (new), PDFelement | short bars; a newcomer sees tasks, not commands | the old place is gone; one click more each time |
| one row and *more* | Chrome, Firefox, Edge; Papers with two menus | known to everybody; nothing to learn | ends at about twenty commands |

No editor keeps to one way: each has a search box beside it, which is an admission.

## What nearly all have, and where

| command | where most have it | exceptions |
|---|---|---|
| Open, Save, Print, Close, Properties | File, first menu or page | browsers: in the row; Papers: the document menu |
| Open recent | File, and a start page | Papers: neither found |
| Undo, Redo | Edit; in ribbon programs the small bar at the top | |
| Find | Ctrl+F; a field at the top right, or a line | Okular: line below the page |
| Page number, previous, next | a field in the row or the status bar | Papers: a field reached by Ctrl+L |
| Zoom level, fit width, fit page | View, and in the row or status bar | |
| Rotate the view | View | browsers: in the row; Preview: rotates the page |
| One page, two pages, continuous | View ▸ Page Display or Layout | PDFelement: right sidebar |
| Contents, thumbnails, comments, attachments, layers, signatures | one panel, left; its own row of buttons | Acrobat (new) and PDFelement: right |
| Highlight, underline, strike out, note, text, shapes, stamp | Comment | Papers and browsers: in the row |
| Insert, delete, extract, rotate, crop, split pages | Organize or Pages, **and** the menu of a thumbnail | Preview: dragging |
| Header, footer, watermark, Bates | with the pages (Foxit, PDF-XChange, Nitro) or with editing (Acrobat, PDFelement) | the clearest disagreement |
| Password, redaction, signature | Protect | Acrobat: three tools; Okular, Papers: signing in the main menu |
| Form fields | Form | |
| Full screen, presentation | View | |
| Settings | File in ribbon programs; application menu on macOS; own *Settings* menu in Okular and SumatraPDF | Papers, browsers: none |

## The keys

| | nearly all | disagreement |
|---|---|---|
| file | Ctrl+O, S, P, W; Ctrl+Shift+S save as | SumatraPDF: Ctrl+S is Save As |
| editing | Ctrl+Z, C, X, V, A, F | redo: Ctrl+Y or Ctrl+Shift+Z; the careful ones take both |
| view | Ctrl++, Ctrl+−; **Ctrl+0, 1, 2** for page, actual size, width in Foxit, PDF-XChange, PDFelement, Power PDF and SumatraPDF | GNOME's rule: Ctrl+0 is normal size; Acrobat's and Nitro's pages list none |
| go to page | none: Ctrl+Shift+N, Ctrl+G, Ctrl+L, no key | Ctrl+G is *find next* in GNOME, macOS and Acrobat |
| back, forward | Alt+Left, Alt+Right | |
| pages of the file | Ctrl+Shift+I insert, D delete, T blank | |
| properties, settings | Ctrl+D in four, Ctrl+K in five of the editors on Windows | Alt+Return on Linux; Ctrl+, and ⌘, by the systems' own rules |
| letters alone | off as delivered in Acrobat and Foxit; on in Papers and SumatraPDF | |

## The same thing under two names, and two things under one

- **Rotate.** The view or the page in the file. Foxit, PDF-XChange, Power PDF and Acrobat have both, in two places, with the same verb. Nitro says *Temporarily Rotate View*, SumatraPDF *in PDF* beside the one that writes. Those two are clear.
- **Delete, erase, redact, whiteout.** Whiteout covers and leaves; redaction removes. They stand beside each other in Nitro's *Erase*.
- **Sign.** A picture of a signature, and a signature by certificate. Acrobat splits them over *Fill & Sign*, *Request e-signatures*, *Use a certificate*. Rounds 3460 and 3461 settle ours.
- **Save, Save As, Duplicate, Export, Optimize.** Five entries that write a file, told apart only by experience.

## What people complain about

| complaint | where | what it teaches |
|---|---|---|
| The place of everything changed with an update. 351 answers, over 220 000 readers | [Adobe forum, 1283123](https://community.adobe.com/questions-9/choosing-between-the-current-and-previous-acrobat-interfaces-1283123/index9.html) | a place, once given, is a promise |
| No zoom to a number, no first and last page to be found; more clicks for the same | [Adobe forum, tool buttons](https://community.adobe.com/t5/acrobat-discussions/new-acrobat-pro-and-reader-tool-buttons-have-been-hidden-relocated-or-completely-removed/m-p/14691333) (20 998 readers) | page number and zoom stay in sight, always |
| Tools to the left, page controls to the lower right; F9 does not bring the menu back | [Adobe forum, 1504424](https://community.adobe.com/questions-12/restore-tool-bar-and-menu-1504424) | what belongs together stays together |
| A bar that floats over the page and can be neither hidden nor made small; keys that cannot be changed; "D" gives a speech bubble and never the pen | [Adobe forum, 1640801](https://community.adobe.com/questions-9/feedback-on-adobe-acrobat-ux-1640801), September 2026 | nothing of ours over the page unasked; the last tool comes back |
| "Nothing can be found anymore" after a reinstall | [Adobe forum, 1621004](https://community.adobe.com/questions-9/what-a-design-failor-1621004), January 2026 | |
| A row of controls vanished by a stray click on an unmarked handle | [Adobe forum, page control tools](https://community.adobe.com/t5/acrobat-discussions/missing-page-control-tools-from-toolbar/td-p/15450273) | what can be hidden says how it comes back |
| *Digitally Sign* lies so deep in the shortened menu that "most users will never find it" | [KDE bug 470752](https://mail.kde.org/pipermail/okular-devel/2023-June/044566.html), by a KDE designer | a short menu needs the full one within reach |
| Entries nested three deep behind the three bars; keys are no answer for what one does once | [KDE Discuss, long menus](https://discuss.kde.org/t/bring-back-the-long-menus/40656) | the menu bar stays the default where there is much to hold |
| Papers shows no recent files and has no bookmarks | [It's FOSS on Papers](https://itsfoss.com/news/gnome-papers-hands-on/) | leaving out has a price too |

Not found: complaints about the ribbons of Foxit, Nitro or Power PDF. Apple's and MacRumors' threads on the missing *Save As* refused to be read, so nothing is claimed of them.

## Settings: what is worth having

Counted roughly: Foxit 33 pages, PDF-XChange 34, Power PDF 17, Acrobat (its list was not found), Okular 7, Preview 4, SumatraPDF one dialogue of ten options and a text file, Papers and the browsers none.
The systems' own advice agrees: Apple, "Minimize the number of settings you offer" (<https://developer.apple.com/design/human-interface-guidelines/settings>); Microsoft, four or five in all (<https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings>); KDE, a switch that only turns a feature on or off is a warning sign (<https://develop.kde.org/hig/powerful_when_needed/>).

| worth having | why |
|---|---|
| how a document opens: last place, layout, zoom | all but the browsers and Papers have it; people differ |
| recent files kept or not | a matter of privacy |
| name on comments | written into files |
| what a document may do: links, scripts, attachments, full screen, forms sent | security; ours already has it, with four levels |
| signatures: whom to believe, when to ask the net | round 3460 |
| language of the window, of typing, of reading aloud | |
| page colours, thin lines | eyes and screens |
| single letters choose tools | the products disagree, so do people |
| keys and toolbar | only where the system has a place for it (KDE), and in our file otherwise |

| not worth a setting | what to do instead |
|---|---|
| pop-ups' twenty options, colours of fields, thickness of borders | one good look; the last one used comes back |
| smoothing, page cache, graphics acceleration | the program decides by measuring |
| turn off this advertisement, that assistant, this message | do not have them |
| what a tool does | on the tool's own bar |
| units, grids | with the tool that measures or draws |

## What this says for us

Evidence of what people meet, never the reason for a place: ADR 11126 has the order of reasons (`doc/questions/A2948`).

1. The row the browsers share (panel, page number, zoom, fit, find, marks, print, save, more) is what most people know. We lack its middle: number and zoom to type.
2. A full menu bar on Windows, KDE and macOS; the search for a command beside it everywhere.
3. A noun for each menu of tools: *Comment, Pages, Form, Sign*. New commands go to their noun and nothing moves.
4. Every page command also in the menu of a thumbnail, every mark also at the marked words.
5. The conventional keys, which we lack, before any new feature.
