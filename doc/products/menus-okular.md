# Okular: menus, toolbars, panels, settings

Okular 26.04 on KDE Plasma. Read on 2026-12-28:

- **H**, the handbook, <https://docs.kde.org/trunk_kf6/en/okular/okular/> (pages *The Menubar*, *Configuring Okular*, *Annotations*, *Bookmark Management*, *Signatures*);
- **S**, the maker's source, branch `master` of <https://invent.kde.org/graphics/okular>: `part/okular.rc` (menu bar and toolbars),
  `shell/okular-shell.rc`, `part/part.cpp` and `part/pageview.cpp` (context menus and the hamburger menu).

Not run. Where the two differ the source is newer, and the row says so.

## The window

One menu bar, one toolbar under it, the page, a side panel on the left. The menu bar may be hidden; a hamburger button at the end of the toolbar
then carries a shortened menu (below). Bars above the page announce embedded files, forms and signatures, each with a button that opens the
matching place (H).

**Main toolbar (S):** Show Sidebar | Zoom In, Zoom Out, a zoom box, View Mode, page number | Browse, selection tools (one button that keeps the last
tool chosen), quick annotations | hamburger menu. KDE's *Configure Toolbars…* changes every toolbar.

**Annotation toolbar (S, F6, hidden until asked for):** Highlighter, Underline, Squiggle, Strike Out, Typewriter, Inline Note, Pop-up Note, Freehand Line,
geometrical shape (Arrow, Straight Line, Rectangle, Ellipse, Polygon), Stamp | line width, colour, fill colour, opacity, font, advanced settings |
add to quick annotations, *keep the tool active after use*, hide the toolbar. Keys 1 to 9 choose a tool. A second, *quick* annotation toolbar
can stand at the right edge instead (H, settings).

**Side panel (F7):** Contents, Thumbnails, Layers, Bookmarks, Annotations, Signatures (H). Each appears when the document has something for it.

## Menu bar

| menu | entry | shortcut | what it does | seen in |
|---|---|---|---|---|
| File | Open… | Ctrl+O | file dialogue | H S |
| | Open Recent ▸ | | list | H |
| | Import PostScript as PDF… | | converts and opens | H S |
| | Undo close tab | Ctrl+Shift+T | reopens the last closed tab | H S |
| | Save | Ctrl+S | writes changes into the file | H S |
| | Save As… | Ctrl+Shift+S | dialogue; also the document archive | H S |
| | Reload | F5 | | H S |
| | Print… | Ctrl+P | system dialogue with *PDF Options* | H S |
| | Print Preview… | | | H S |
| | Open Containing Folder | | file manager | H S |
| | Properties | Alt+Return | dialogue with *Fonts* tab | H S |
| | Embedded Files… | | dialogue: view, extract | H S |
| | Export As ▸ | | Plain Text…, Document Archive | H S |
| | Share ▸ | | the system's list | H S |
| | Quit | Ctrl+Q | | H |
| Edit | Undo / Redo | Ctrl+Z / Ctrl+Shift+Z | annotations and field contents | H S |
| | Copy | Ctrl+C | | H S |
| | Copy without line breaks | not found | | S |
| | Paste annotation | not found | | S |
| | Select All | Ctrl+A | in *Text Selection* only | H S |
| | Select All Text on Current Page | | | H S |
| | Find… / Find Next / Find Previous | Ctrl+F / F3 / Shift+F3 | bar **below** the page | H S |
| View | Presentation | Ctrl+Shift+P | one page at a time, own bar at the top | H S |
| | Full Screen Mode | Ctrl+Shift+F | hides menu bar and toolbar | H |
| | Zoom Out / Zoom In / Zoom to 100% | Ctrl+− / Ctrl++ / not found | | H S |
| | Fit Width / Fit Page / Auto Fit | | check entries | H S |
| | View Mode ▸ | | Single Page, Facing Pages, Facing Pages (Center First Page), Overview; Continuous; right-to-left (S) | H S |
| | Orientation ▸ | | Rotate Left, Rotate Right, Original Orientation: the view only | H S |
| | Trim View ▸ | | Trim Margins, Trim To Selection | H S |
| | Show/Hide Forms | | | H S |
| Go | Previous Page / Next Page | | | H S |
| | Beginning / End of the document | Ctrl+Home / Ctrl+End | | H S |
| | Back / Forward | Alt+Shift+Left / Right | where the reader came from | H S |
| | Go to Page… | Ctrl+G | dialogue | H S |
| Bookmarks | Add/Remove Bookmark | Ctrl+B | the reader's own, not written to the file | H S |
| | Rename Bookmark, Previous Bookmark, Next Bookmark | | | H S |
| | (the bookmarks of this document, or *No Bookmarks*) | | | H |
| Tools | Browse, Zoom, Area Selection, Text Selection, Table Selection, Magnifier | Ctrl+1 … Ctrl+6 | the mouse's mode | H S |
| | Annotations | F6 | annotation toolbar | H S |
| | Digitally Sign… | | certificate, then a rectangle | H S |
| | Speak Whole Document, Speak from Current Page (S), Speak Current Page, Stop Speaking, Pause/Resume Speaking | | system speech | H S |
| Settings | Color mode ▸ | | the colour changes of *Accessibility* | S |
| | Show Sidebar | F7 | | H S |
| | Show Page Bar | | bar at the foot | H S |
| | Configure Backends…, Configure Okular… | | settings dialogue | H S |
| | the common KDE entries (Show Menubar, Configure Keyboard Shortcuts…, Configure Toolbars…) | Ctrl+M for the first, not checked here | | H names the KDE manual |
| Help | the common KDE entries, About Backend | | | S |

**The hamburger menu (S)**, used when the menu bar is hidden: Open, Open Recent, Save, Save As | Browse, selection, Copy, Copy without line breaks, Find,
Show Sidebar, Annotations, Undo, Redo | Print, Print Preview | Digitally Sign, Properties, Open Containing Folder, Share | zoom box, View ▸ (full screen,
presentation, view mode, orientation, trim, forms), Speak ▸, Settings ▸ and the rest. The source gives the rule beside it: "Simple by default, powerful when needed".

## Context menus (S)

| on | entries |
|---|---|
| the page (Browse tool) | heading *Page N*; Sync Thumbnail with Page (when the two are not linked); Add Bookmark or Remove Bookmark; Fit Width; Paste Annotation (when one is on the clipboard); Previous Bookmark, Next Bookmark; when the menu bar is hidden, a *Tools* heading with the way to bring it back; Exit full screen |
| selected text | Copy Text, Copy Text (Without line breaks), Speak Text, Search for '…' with ▸ (web), Search for '…' in this document, Go to '…' when the text is an address |
| an area drawn with Area Selection | *Text (n characters)*: Copy to Clipboard, without line breaks, Speak Text; *Image (w × h pixels)*: Copy to Clipboard, Save to File… |
| a table | Copy Table Contents to Clipboard |
| a link | Follow This Link, Stop Sound, Copy Link Address |
| an annotation | Properties, Delete (H), open its pop-up note |
| the contents panel | Expand Whole Section, Collapse Whole Section, Expand All, Collapse All, and the page entries |
| a bookmark | go to, Rename this Bookmark, Remove this Bookmark |

## Settings (H)

| page | options |
|---|---|
| General | smooth scrolling; show scrollbars; link thumbnails with the page; show hints; notify about embedded files, forms or signatures; document title in the title bar (or file name, or full path); custom background colour; open new files in tabs (off as delivered); switch to an existing tab; **obey DRM limitations**; reload on file change; ask which backend; right-to-left reading; continuous by default; continue from last viewed page; wrap the cursor at screen edges; items in recent history; overview columns; Page Up/Down overlap; default zoom |
| Accessibility | border around links; change colours: Invert, Paper Colour, Dark & Light Colours, Black & White (threshold, contrast), Invert Lightness, Invert Luma (sRGB Linear), Invert Luma (Symmetric), Shift Hue Positive, Shift Hue Negative; speech engine, speech voice |
| Performance | transparency effects; memory Low / Default / Aggressive / Greedy; text antialias, graphics antialias, text hinting |
| Presentation | advance every n seconds; loop; touch navigation (sides, anywhere, disabled); background colour; mouse cursor; progress indicator; summary page; transitions on or off and default; which screen; pencil colours |
| Annotations | which annotation toolbar; author; the list of tools (Add, Edit, Remove, Move Up, Move Down) |
| Editor | the program for inverse search, and its command |
| backends: PDF | enhance thin lines (No, Solid, Shape); signature certificate database |
| backends: PostScript, Markdown | platform fonts; SmartyPants |

## What is worth noticing

- One mode for the mouse and a menu for it (*Tools*): text is not selectable until *Text Selection* is chosen, and *Select All* works only there (H).
- A colour change of the page stands under *Accessibility*, eleven ways of it, and only the newer menu entry makes it reachable without the dialogue.
- *Obey DRM limitations* is a switch: the reader decides.
