# Adobe Acrobat and Reader: menus, tools, panels, settings

Acrobat on the desktop (the rolling release; Help pages dated September 2025 to September 2026), Windows and macOS. Read on 2026-12-28:

- the maker's *Acrobat desktop Help*, <https://helpx.adobe.com/acrobat/desktop.html>: 231 of its pages, each at `https://helpx.adobe.com/acrobat/desktop/<section>/<page>.html`. The main ones:
  [workspace](https://helpx.adobe.com/acrobat/desktop/get-started/learn-the-basics/workspace.html),
  [viewing preferences](https://helpx.adobe.com/acrobat/desktop/view-and-navigate-pdfs/change-how-pdfs-are-displayed/viewing-pdfs-viewing-preferences.html),
  [shortcuts](https://helpx.adobe.com/acrobat/desktop/get-started/preferences-and-settings/keyboard-shortcuts.html),
  [switch the interface](https://helpx.adobe.com/acrobat/desktop/get-started/preferences-and-settings/switch-new-acrobat.html),
  [toolbar](https://helpx.adobe.com/acrobat/desktop/get-started/preferences-and-settings/customize-toolbar.html),
  [side panels](https://helpx.adobe.com/acrobat/desktop/get-started/preferences-and-settings/customize-side-panels.html);
- the maker's forum, for what people say (addresses in [`menus-compared.md`](menus-compared.md)).

Not run: the Windows machine we have shows nobody a desktop. **Acrobat's Help does not list its menus.** The trees below hold every entry its pages name; an entry that no page names is not here.

## Three layouts of one program

| | new interface, Windows | new interface, macOS | classic interface |
|---|---|---|---|
| menus | one **Menu** button at the top left (three bars) that folds File, Edit, View, Window and Help into one | the system's menu bar: Acrobat, File, Edit, View, Window, Help | a menu bar on both |
| tools | **global bar** (All tools, Edit, Convert, E-sign; Search, Save, Print, Share); pane at the left with the open tool | the same | toolbars under the menu bar, tools pane at the right |
| at the page | floating **Quick action toolbar** | the same | none |
| panels | right edge: comments, bookmarks, thumbnails, articles above; rotate, page display, zoom, page number below | the same | left edge |

The change is *Menu ▸ Disable new Acrobat* on Windows, *View ▸ Disable new Acrobat* on macOS, *View ▸ Enable new Acrobat* back, each with a restart.
The start page (**Home**) shows recent and starred files, storage, agreements and recommended tools. **All tools** lists every tool in groups, with *View more* at its end.

## Menus

On Windows in the new interface each of these stands under *Menu*; on macOS under the title given.

| menu | entries the Help names |
|---|---|
| Acrobat (macOS) | Preferences…; Hide Others; Quit |
| File | Open; Create ▸ (PDF from file, PDF from clipboard, Blank page); Combine files; Save; Save as; Save as Other ▸ (Optimized PDF, Reduced Size PDF, Reader Extended PDF); Export a PDF ▸ (… PostScript); Share; Close; Document properties…; Print…; Advanced search (macOS; on Windows *Menu ▸ Search ▸ Advanced search*) |
| Edit; on Windows *Undo, Redo & more* ▸ | Undo; Redo; Copy; Copy file to clipboard; Take a snapshot; Check spelling ▸ (in Comments and Fields, Edit Dictionary) |
| View | Rotate view ▸ (right, left); Page navigation ▸ (First, Previous, Next, Last page, Go to page, Previous view, Next view); Page display ▸ (Single page, scrolling, Two page view, Two page scrolling, Show cover page in two page view, Automatically scroll); Zoom ▸ (levels, Loupe zoom, Pan & zoom); Show/Hide ▸ (Side panels ▸, Menu Bar, Customize toolbar, Rulers & Grids ▸ Rulers, Grid, Snap To grid, Guides, Line Weights; Cursor Coordinates); Display theme ▸ (System, Light grey, Dark grey); Display Size Mode ▸ (Small, Standard, Large); Read Mode; Full Screen Mode; Tracker; Disable new Acrobat |
| Window | New window; Split, Spreadsheet split, Remove split; Tile ▸ (Vertically, Horizontally) |
| Help | Check for updates; user guide (F1) |
| Preferences (Windows) | stands in *Menu* itself |

## All tools

The Help names: Edit a PDF; Create a PDF (file, web page, clipboard, scanner); Combine files; Export a PDF; Organize pages; Prepare a form; Fill & Sign; Request e-signatures; Use a certificate; Protect a PDF; Redact a PDF; Scan & OCR; Add comments; Add a stamp; Measure object; Compare files; Use print production (Preflight); Use guided actions; Use JavaScript.

What the left pane shows when a tool is open:

| tool | in the pane |
|---|---|
| Edit a PDF | *Add content*: Text, Image, Header and footer, Watermark, Link ▸ (Add or edit a link), More ▸ (Attach file, Background, Bates numbering …) |
| Organize pages | Insert ▸ (file, blank page, clipboard, web page), Delete, Extract, Replace, Split, Rotate page left, right, Crop, Page labels, Page transitions |
| Protect a PDF | Protect with password; *Advanced options*: Encrypt with Password; *Advanced properties*: Set security properties |
| Redact a PDF | Redact text and images; Find text and redact; Set properties; Apply; Sanitize document |
| Use a certificate | Digitally sign; Certify; Timestamp; validate |
| Use guided actions | *Add and manage*: Actions (New action, Import), Custom commands (New, Manage) |
| Prepare a form | *Add content*: Text, the field types; *Align* and *Center* |

## Quick action toolbar

Select; add comment; highlight and its neighbours; draw; type text; sign; and, at its foot, *Add, remove, or reorder tools ▸ Customize toolbar*. It floats over the page at the left. As of September 2026 it can be edited but, by the maker's own answer, not hidden or minimized
(<https://community.adobe.com/questions-9/feedback-on-adobe-acrobat-ux-1640801>).

## Side panels

Comments, Bookmarks, Page thumbnails, Articles, Attachments, Layers, Destinations, Signatures, Fields, AI Assistant, Generative summary. A right click on the edge opens the list to tick, with *Reset side panels*.

## Context menus (entries named; no complete list found)

| on | entries |
|---|---|
| the page | Page Display Preferences; Paste; Cancel Measurement while measuring |
| a comment, a stamp | Properties; a status; Group; Delete; Edit Identity (stamp) |
| a link | Properties; Copy Link Location; Open Weblink as New Document; Append to Document; Use Current Appearance as New Default |
| a thumbnail | Insert Pages ▸ (Blank Page …); Copy; Paste |
| a bookmark, a destination | Print Page(s); Set Destination; Properties |
| a form field | Properties; Duplicate Across Pages; Create Multiple Copies; Set Fields to Same Size; Use Current Properties as New Defaults; Cut, Copy, Paste, Delete; Select All |
| an attachment | Open Attachment; Edit Description; Delete |
| a signature | Add Verification Information |
| a ruler | Clear All Guides; Clear Guides on Page |

## Preferences (Ctrl+K; ⌘,)

A list of categories with a page each. Pages the Help describes option by option:

| category | options |
|---|---|
| Documents | restore last view; cross-document links in the same window; layer state by user information; **allow documents to hide the menu bar, toolbars and window controls**; file name as title; number of recent files; remember the tools pane; save to a temporary file every N minutes; Save As optimizes for fast web view; reduce files over 10 MB; PDF/A mode (never, only for PDF/A); remove hidden information on closing, on sending; redaction names |
| Full Screen | this document only; one page at a time; **alert when a document asks for it**; monitor; Esc exits; navigation bar; click to turn; loop; advance every N seconds; background; mouse cursor; transitions |
| General | **single-key accelerators (off)**; links from addresses; hand tool selects, reads articles, zooms by wheel; select tool prefers images; **quick actions on text selection**; online storage when opening, when saving; open last session's files; tabs in one window; warn before closing several tabs; starred files; snapshot resolution; thumbnails in Explorer; touch mode; scaling; reset warnings; messages from the maker; only certified plug-ins; default program |
| Page Display | default layout, zoom; resolution; smooth text, line art, images; local fonts; thin lines; page cache; 2D acceleration; large images; page boxes; transparency grid; logical page numbers; document size; overprint preview; blending space; reference XObjects |
| Signatures | verification; creation and appearance; identities and trusted certificates; document timestamping |
| Security (Enhanced) | protected mode at startup; protected view; privileged locations |
| Named without a list of options | Forms (auto-complete), Language, Measuring (2D), Multimedia, Trust Manager, Units & Guides, Updater. More exist; their list was **not found** |

## Shortcuts

| for | Windows | macOS |
|---|---|---|
| find; next | Ctrl+F; F3 or Ctrl+G | ⌘F; ⌘G |
| go to page | Ctrl+Shift+N | ⇧⌘N |
| pages | Left, Right; Ctrl+Page Up, Down; Home, End | the same with ⌘ |
| zoom | Ctrl+=, Ctrl+− | ⌘=, ⌘− |
| full screen | Ctrl+L; Esc | ⌘L |
| menu bar; tools pane | not listed; Shift+F4 | ⇧⌘M; ⇧F4 |
| next pane | F6, Shift+F6 | the same |
| documents | Ctrl+Tab; Ctrl+F4 | ⌃Tab; ⌘F4; ⌥⌘W closes all |
| pages of the file | Ctrl+Shift+I insert, T blank, D delete | ⇧⌘I, T, D |
| preferences | Ctrl+K | ⌘, |
| single letters, when switched on | H hand, V select, Z zoom, S note, U highlight, D drawing, X text, K stamp, C crop, L link, F field, T edit text, R select object | the same |

Keys cannot be changed (the maker's answer in the thread above).

## What is worth noticing

- The menus did not go away on Windows: they moved one level down, so *View ▸ Page display* became *Menu ▸ View ▸ Page display*. Each entry costs a click more.
- The Help must write every path twice (Windows, macOS) since the change; before, one sentence served.
- *Go to page*, *first*, *last* and exact zoom are what people miss first in the new window.
- The document can hide the menu bar only if a setting of the reader lets it.
