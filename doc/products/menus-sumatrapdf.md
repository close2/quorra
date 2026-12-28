# SumatraPDF: menus, toolbar, panels, settings

Version 3.7 (in development on that day; 3.6 is the released one the settings page describes), Windows. Read on 2026-12-28:

- **S**, the maker's source, <https://github.com/sumatrapdfreader/sumatrapdf>, `src/shared/MenuDefs.cpp` (every menu is a table there) and `src/SettingsDialog.cpp`;
- **K**, <https://www.sumatrapdfreader.org/docs/Keyboard-shortcuts>; **P**, `/docs/Command-Palette`; **T**, `/docs/Customize-toolbar`;
- **A**, <https://www.sumatrapdfreader.org/settings/settings3-6>.

The menus are those of the source, so an entry that appears only for some documents or with another program installed is listed too. Not run.

## The window

Tabs, then the toolbar; the menu bar may be hidden (F9; Alt shows it for a moment). The toolbar has three states, shown, overlay and hidden (F8, K).
The sidebar holds Bookmarks (F12), Thumbnails and Favorites. With no document open a start page lists the files read before. **Ctrl+K opens a command palette (P)**: a list of every command by name, and with a first character
of other things: `>` commands, `@` open tabs, `#` files read before, `$` favourites, `%` contents, `&` page thumbnails, `*` annotations,
`=` settings, which are changed right there. *Customize Toolbar…* (T, 3.7) is a dialogue with two lists.

## Menu bar (S; shortcuts K)

| menu | entries in order |
|---|---|
| File | New Window (Ctrl+N); Open ▸ (Open… Ctrl+O; the two file pickers; Open from URL…; Next/Previous Document; Browse Documents…; Next/Previous File in Folder Ctrl+Shift+→/←; Browse Files in Folder…); Close (Ctrl+W); Show in Folder; Save As… (Ctrl+S); Convert to PDF…; Export to Word…, Excel…, Structured JSON…; Save Shortcut…; Rename… (F2); Delete; Print… (Ctrl+P); Link SumatraPDF Web… — Open Directory in (Explorer and others found); Open in (Adobe Reader, Foxit Reader, PDF-XChange, when found); Send by E-mail… — Properties… (Ctrl+D) — recent files — Exit (Ctrl+Q) |
| Edit (PDF only) | Undo (Ctrl+Z); Redo (Ctrl+Shift+Z) — Edit PDF; Edit Page Content; Find and Replace… — Add Annotation ▸; Annotations ▸ — Pages ▸; Bookmarks ▸; Sign ▸; Document ▸ — Save Changes (Ctrl+Shift+S); Save to New File…; Discard Changes |
| · Add Annotation | Text; Free Text; Add Comment… — Highlight (a); Underline (u); Strike Out; Squiggly — Line; Polyline; Square; Circle; Polygon — Ink; Highlighter; Ink Eraser — Stamp; Caret; Image from File…; Image from Clipboard; File Attachment — Redact |
| · Annotations | Edit Annotation Text; Cut; Copy; Paste; Delete Annotation — Find Annotation; Show Annotations — Save/Use Annotation Preset…; Review Annotations…; Find and Redact…; Apply Redactions; Export Annotations… |
| · Pages | Insert Blank Page; Insert, Replace, Interleave Pages…; Extract Pages…; Delete Pages from PDF… — Rotate Page Left/Right in PDF; Adjust PDF Pages… — Multiple Pages per Sheet…; Create Booklet…; Resize Pages…; Add Margins… — Crop This Page/Pages to Selection — Edit Page Labels…; Add Page Numbers…; Add Watermark… |
| · Bookmarks | Add PDF Bookmark…; Generate Table of Contents |
| · Sign | Sign Document…; Sign with Image; Show Signatures |
| · Document | Merge PDF…; Compress…; Decompress…; Encrypt…; Decrypt…; Remove PDF Permissions…; Bake PDF… — Save as Searchable PDF…; Run PDF Script… |
| View | Command Palette (Ctrl+K); All Tools… — Vertical Tabs; Page Display ▸; Columns ▸ (1 to 8, Automatic, Configure…); Rotate ▸ (Left `[`, Right `]`, Mirror Pages); Trim ▸; Show ▸ — Presentation (F5); Fullscreen (F11); Automatically Scroll; Read Mode; Split View Side by Side / Top and Bottom, with Next Tab, Switch, Close; Compare ▸; Reading Bar; Night Light; Measure; Mouse Mode ▸ — AI Chat ▸ |
| · Page Display | Single Page (Ctrl+6); Facing (Ctrl+7); Book View (Ctrl+8) — Show Pages Continuously (c); Step One Page; Manga Mode; Uniform Page Width; Auto-Rotate Wide Pages — Read Columns; … Show Whole Page — View as Hex |
| · Trim | empty margins; top and bottom; headers and footers (also by hand); to selection; crop; Preview Crops; Show Whole Pages — Save Trimmed Pages As… |
| · Show | Sidebar; Bookmarks (F12); Thumbnails; Favorites; Toolbar ▸; Menu Bar (F9); Caption; Auto-Hide Sidebar — Find Annotation; Highlight Form Fields; Citation Hover; Transparency Grid; Page Grid; Configure Page Grid… |
| · Compare | Compare with PDF…; Compare PDFs; Next/Previous Change — Revision Overlay and its opacity, alignment, Save Overlay as PDF… — Close Comparison |
| Go To | Next Page (n); Previous Page (p); First Page (Home); Last Page (End); Page… (Ctrl+G); Navigate Thumbnails; Next/Previous Chapter — Back (Alt+←); Forward (Alt+→) — Find… (Ctrl+F); Find in Files… (Ctrl+Shift+F); Find and Replace…; Find and Redact…; Auto OCR; Search Scanned Pages; Choose OCR Language… |
| Zoom | Fit Page (Ctrl+0); Actual Size (Ctrl+1); Fit Width (Ctrl+2); Fit Height; Fit by Orientation; Fit Content (Ctrl+3); Fit Visible; Shrink to Fit; Custom Zoom… (Ctrl+Y); To Selection (Ctrl+4) — 6400% to 8.33% in 13 steps |
| Selection | Copy to Clipboard (Ctrl+C); Show Selected Text; Translate With ▸; Search With ▸ (Google, Bing, Wikipedia, Google Scholar); Select Current Page; Select All (Ctrl+A) |
| Read Aloud | Stop Reading; Start Reading from Top |
| Favorites | Add to Favorites… (Ctrl+B); Remove from Favorites; Show Favorites; Show Favorites in Tab; Edit Favorites… — Tab Groups ▸ (Save…, Restore…) |
| Settings | Settings…; Advanced Settings…; Open Advanced Settings File; Configure Restricted Use…; Configure Enforced Settings…; Change Language…; Customize Toolbar…; Manage Stamps…; Theme ▸; Install…; File Associations… |
| Help | Manual (F1); Keyboard Shortcuts (?); Manual on Website; Visit Website; Check for Updates; Report Bug; Request Feature; two entries for its developers — About… |

An OCR menu (recognise a region, a page, pages; save as searchable; language, engine) stands in the context menu.

## Context menus (S)

| on | entries |
|---|---|
| the page | selection ▸ (copy, copy as image, save as image…, print selection…, zoom to, trim, crop, count words, translate, search with), annotations ▸ (Find; Create from Selection ▸; Create Under Cursor ▸ of thirteen kinds; edit, cut, copy, paste, delete; apply redactions; save changes), OCR ▸, Read Aloud ▸, document operations ▸ (some forty entries, the whole of the tools) |
| an image | Copy to Clipboard; Save…; Crop…; Resize…; Replace Image…; Edit Image in Another App; Convert… |
| a tab | save, save to new, discard changes — Document Properties…; Show in Folder; Copy File Path; Duplicate ▸; Change Tab Color… — Close, Close Other Tabs, … to the Right, … to the Left, All — tab groups — Vertical Tabs |
| the contents panel | expand and collapse in nine ways — open or save embedded files; add or remove favourite — Add PDF Bookmark…; child; Rename…; Set to Current Page; Move Up/Down; Indent/Outdent; Delete, Delete Selected…, Delete All… |
| a file on the start page | Open Document; Open Another Copy; Show in Folder; Pin Document — Remove from History; Delete File |

## Settings

**The dialogue (S)** has few options: Default Layout; Default Zoom; Show the bookmarks sidebar when available; Remember these settings for each document;
Use tabs; Automatically check for updates; Remember opened files; the inverse-search command (when enabled); file associations and Windows' thumbnails and search.

**The settings file (A)** has the rest, a text file with a page of explanation: colours of page and text, margins between pages, zoom steps, Esc to leave, session
restore, reload of changed files, annotation colours, font sizes and default author, external viewers with their own keys, shortcuts of one's own. 3.7 puts a
searchable *Advanced Settings…* dialogue and the palette's `=` in front of it (P).

## What is worth noticing

- The dialogue stays at about ten options and everything else stays reachable by searching. No other product read here does this.
- Two entries that would confuse are kept apart by their words: *Rotate* in View turns the view, *Rotate Page Left **in PDF*** in Edit ▸ Pages changes the file.
- `Ctrl+S` is *Save As*; writing into the open file is *Save Changes*, Ctrl+Shift+S.
- Undo, redo, cut, copy and paste of annotations came with 3.7 (K): even the smallest reader now has the editors' five keys.
