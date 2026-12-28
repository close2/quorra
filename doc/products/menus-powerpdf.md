# Tungsten Power PDF: menus, ribbon, panels, settings

Power PDF 5.1.1 for Windows and 5.1.0 for Mac. Read on 2026-12-28 in the maker's help:

- **W**, <https://docshield.tungstenautomation.com/PowerPDF/en_US/5.1.1-x2ki7a3ycc/help/PowerPDF_help/> (*User Interface* and the pages below it, *Options*, *Keyboard guide*, *Panel bar*);
- **M**, <https://docshield.tungstenautomation.com/PowerPDFforMac/en_US/5.1.0-178hqwaru8/help/PowerPDF_help/> (*Menus*, *File menu*, *Panel bar*, *Options overview*, *General options*).

Not run. The help has no page that lists a whole context menu: what it mentions in passing is below, the rest is **not found**.

## The window (Windows, W)

Title bar with the **Quick Access Toolbar** (Open, Save, Undo, Redo, E-mail, Touch/Mouse Mode, and a menu to change the row); under it the **ribbon**, with a **Find a Tool** box at its top right;
a **panel bar** at the left edge with Hand and Select always on top; the page; a **view bar** at the foot (page navigation, zoom, two full-screen modes). Several documents: tabs, or one window each.
F9 hides and shows ribbon and tab names together; Ctrl+F1 or a double click on a tab name hides the ribbon's content. The help says twice that a document may arrive with the ribbon hidden (its own *Initial View*)
and that F9 brings it back: a question asked often enough to be answered twice.

## File menu (W: a full page, not a drop-down)

| entry | what stands there |
|---|---|
| Info | description, security summary; buttons to the properties |
| New | From File (single, several to several, several combined, overlaid); Blank PDF; From Clipboard; Create PDF Portfolio; From Scanner (new, append); From Web Page |
| Open | Recent Documents; Recent Places; **Revisions**; Revert to Last Save; cloud and document systems; Browse. Files and folders can be pinned |
| Save (Ctrl+S) | |
| Save As (Shift+Ctrl+S) | Computer; **Save revision** (a named state in the same file); connectors; Browse |
| Print (Ctrl+P) | printer; Document and Comments, Document Content, Form fields only; Imposition |
| Export | MS Office; image; text; PDF (Searchable, MRC, PDF/A, PDF/X, PDF/E, Grayscale); WordPerfect |
| Share | Fax via e-mail; E-mail |
| Close, Close All | |
| Properties (Ctrl+D) | description, protection, initial view, fonts, language |
| Options (Ctrl+K) | the settings |

## Ribbon (W)

| tab | groups and commands |
|---|---|
| Home | **Pages**: Extract and Insert, Delete, Document Assembly. **Create**: Combine Files, From File, From Scanner, Combine All. **Page Rotate**: Right, Left, by range (the file). **Convert**: Word, Excel, PowerPoint, Other, Make PDF Searchable. **Tools**: Edit Text, Typewriter, Reduce, Split. **Search**: Search Current, Search Multiple. **Trial** |
| Edit | **Convert**: Advanced Editor. **Basic**: Undo, Redo, Delete, Select Area, Select All, Deselect All. **Clipboard**: Cut, Copy, Paste. **Modify**: Crop, Edit Text, Edit Object, Typewriter. **Insert**: Headers and Footers, Bates Numbering, Link, Movie, Sound, 3D. **Tools**: Alignment, Measure, JavaScript |
| View | **Zoom**: Zoom In, Zoom Out, Loupe View, Dynamic Zoom, percentage. **Page View**: Scroll Options, Page Fit Options, Full Screen, Rotate View, Previous View, Next View. **New**: New Window. **Display Theme**: Change Skin. **Current Window**: Horizontal, Vertical, Quad Split. **All Windows**: Cascade, Tile, Close All |
| Comment | **Annotate**: Note, Text Box, Callout, Check Spelling. **Markup**: Highlight (text, area), Draw Tools, Cross-out, Underline, Search and Markup, Active Markup. **Comment Processing**: Import/Export, Create Comment Summary, Search Comments. **Attachments**: File, Audio |
| Advanced Processing | **Process**: Flatten File, Index, Reduce, Split, Compare. **File**: Previous, Next (in the folder), Scan Inbox, Favorites. **Batch**: Convert Assistant, Sequencer, Batch Converter, Watched Folder. **Read Aloud**: Current Page, To End, To File. **Export**: Export Area |
| Security | **Redaction** (Advanced only): Mark, Apply, Search and Redact, Properties. **Sign and Certify**: Sign & Mark, Sign, Time Stamp, Certify, Document Signatures, DocuSign, SignDoc. **Security**: Clean Document, Remove Elements, Secure Delivery, Manage Security. **IDs and Certificates**: Digital, Trusted Identities. **DRM**: RMS, Purview. **Panels**: Signatures, Security, Sign/Certify |
| Forms | FormTyper; Button, Text Field, Check Box, Radio Button, List Box, Combo Box, Digital Signature; Set Field Calculation Order, Highlight Fields, Reset Fields, Set Tab Order; Import/Export Data |
| Connectors | a group for each service: Open, Save, Properties (OneDrive, Google Drive, Box, Dropbox, Evernote, SharePoint, iManage) |
| Help | Help; Web Resources; updates; About |
| in *Advanced Editor* | File, Home, Insert, View, Track, Help: a word processor's ribbon in place of the reader's |
| only while it applies | Comment Format (Font, Paragraph, Colour Style, Shape Style, *Set Default*), Header & Footer, Typewriter Format, Text Format, Stamp Format, Tools |

## Panels (W, M)

As delivered: Attachments, Auto Recovery (W), Bookmarks, Clip Art, Graphics (M), Comments, Pages, Stamps, Security.
On demand, by a right click on the bar: Collaboration, Compliance (W); Destinations, Envelope, Form Controls, Layers, Signatures, Sign/Certify, Tag, Watermarks; Model Tree (W). *Reset Panels* restores the first set.
A signed document therefore does not show its *Signatures* panel until the reader turns it on, although the ribbon has a button for it.

## Context menus (W, mentions only)

Panel bar: the list of panels, Reset Panels. A selected text block: "additional commands", not named. A selected area: copy, stamp from it, link, export, declare it a table. A drawing under the Hand tool: its properties. Pages panel: insert, replace, extract. Shift+F10 opens any of them.

## Options (W)

| page | options |
|---|---|
| Accessibility | document colours; reading order and range for the screen reader |
| Automation | scan inbox, watched folders (Advanced) |
| Collaboration | server |
| Comment | keep the comment tool active (on as delivered); font and alignment of text boxes; author from the log-in name or typed; pop-ups at the page's edge; copy covered or marked text into the note; when notes open; Reset Comment Defaults |
| Connectors | accounts |
| Copilot | keys and model |
| Document | Advanced Editor; redaction; OCR; when to call *Remove Document Elements* |
| Edit Object | external image editor |
| Forms | calculate; focus rectangle; highlight fields and when; hover text; colours; auto-complete |
| General | *Startup*: splash, start screen, view as the document says or as last left, documents in tabs, language, default program. *Page Display*: smoothing, grey small text, cache, logical page numbers, default zoom. *Units & Grids*. *Identity*. *Full Screen*: advance, loop, Escape, clicks, bar, cursor. *Miscellaneous*: restore last view, links in the same window, layers by user, maintain revisions, Select instead of Hand, Reset All Warnings. *Printer*. *Save Location*. *Recent Documents*. *Fax*. *File Storage*. *Integrations*. *Scanner setup*. *Auto Save* |
| JavaScript | on or off |
| Movie | player, subtitles |
| New Document | font, margins, size; e-mail conversion |
| Read Aloud | language, voice, volume, rate, use tags |
| Security | servers; import and export of settings; European trusted lists; rights management |
| Signatures | creation and appearance; verification (on opening: off as delivered); time; Windows store; identities; time stamp servers |
| Spell Check | on typing; colour; dictionaries |

## Shortcuts (W)

Ctrl+O, S, P, W, Q, N, Z, Y, X, C, V, A as everywhere. Ctrl+F search panel, Shift+Ctrl+F search window; Ctrl+D properties; Ctrl+K options; Ctrl+L full screen; Ctrl+M zoom to; Ctrl+B new bookmark; Ctrl+R rulers; Ctrl+U grid; Ctrl+J script console;
Ctrl+0 fit page, 1 actual size, 2 width, 3 visible content, 4 height; Ctrl++/−; Ctrl+Home/End, Ctrl+PgUp/PgDn; Alt+←/→ views; F6 next pane; F7 spelling; F9 ribbon; Shift+Ctrl+ D delete pages, I insert, X extract, R rotate, P replace, C crop; Shift+Ctrl+Tab previous document. **Go to page: no key found.**

## Mac (M)

Five menus stand in the system's menu bar next to a ribbon in the window: **File** (New ▸, Open, Open Recent Documents, Save, Save As, Save Revision, Open Revision, Revert to Last Save, Make File Searchable, Reduce File Size, DocuSign, Export, Share, Print, Close, Close All, Properties),
**Edit** (editing commands, spelling, search), **View** (scroll, rotation, zoom, common panels, rulers and grid, full screen, theme, toolbar), **Window**, **Help** (whose search finds commands). Options stand in the application's menu and have eight pages: Comment, Document, Forms, General, JavaScript, Security, Signatures, Spell Check.
The help does not list the entries of Edit, View and Window one by one.

## What is worth noticing

- *Find a Tool* on Windows, the Help menu's search on the Mac: the same need, met by each system's own means.
- Rotation stands twice, *Home ▸ Page Rotate* for the file and *View ▸ Rotate View* for the view, and the help has to explain it at both places.
- *Document Assembly* and *Advanced Editor* are modes that replace the screen; everything else is a tool that ends with Esc.
