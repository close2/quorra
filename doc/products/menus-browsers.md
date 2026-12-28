# The browsers' own readers: Firefox, Chrome, Edge

Read on 2026-12-28. One toolbar, a side panel and one overflow menu; the browser's menus are not the reader's.

- **Firefox**: its reader is pdf.js. `web/viewer.html` and the English texts `l10n/en-US/viewer.ftl` of <https://github.com/mozilla/pdf.js>, branch `master`. Mozilla's help page for it answered with a
  challenge for browsers and was not read.
- **Chrome**: `chrome/browser/resources/pdf/elements/viewer-toolbar.html` and `.ts`, texts `components/pdf_strings.grdp`, of the Chromium source.
- **Edge**: <https://learn.microsoft.com/en-us/deployedge/microsoft-edge-pdf>. It does not list the toolbar entry by entry; what it names is below. Its context menu: only the entries named here were found.

## Firefox

| place | entries |
|---|---|
| toolbar, left | side panel toggle; Find; Previous Page, Next Page; page number *of n* |
| toolbar, middle | Zoom Out, Zoom In; zoom list: Automatic Zoom, Actual Size, Page Fit, Page Width, and nine percentages |
| toolbar, right | signature properties (when signed); Comment; Add signature; Highlight; Text; Draw; Add or edit images; Print; Save; Tools ☰ |
| each tool's own small panel | Highlight: colours, thickness, show all; Text: colour, size; Draw: colour, thickness, opacity; Signature: saved ones, Add new signature (type, draw, image) |
| Tools ☰ | Open; Print; Save (the last two when the window is narrow); Presentation Mode; Current Page (an address with the page) — Go to First Page; Go to Last Page — Rotate Clockwise; Rotate Counterclockwise — Text Selection Tool; Hand Tool — Page, Vertical, Horizontal, Wrapped Scrolling — No, Odd, Even Spreads — image alt text settings — Document Properties… |
| find bar | Highlight All, Match Case, Match Diacritics, Whole Words; count; says when it went round the end |
| side panel | one list at a time, chosen from a menu: pages, outline, attachments, layers. The pages can be ticked and then copied, cut, deleted or exported: organising in the panel, with an Undo there |
| on selected text | a small floating button: Highlight, Comment |
| after a deletion | a bar with Undo |

## Chrome

| place | entries |
|---|---|
| toolbar, left | Toggle sidebar; the document's title; page number / count |
| toolbar, middle | Zoom out, level, Zoom in; Fit to page or Fit to width (one button that changes); Rotate counterclockwise |
| toolbar, right | Add text annotations; Draw (Pen, Highlighter, Eraser; size, colour); Add signature; Undo, Redo; Save to Google Drive; Download (*With your changes* / *Without your changes*); Print; More ⋮ |
| More ⋮ | Two page view; Annotations (show or hide); Present; Document properties |
| side panel | Thumbnails, Document outline, Attachments |

## Edge

A toolbar at the top that can be pinned: contents, page view (one or two pages), zoom, rotate, fit to page or width, jump to a page, search, ink with colour and width, highlight, Read aloud. Where print and save stand was not found on the page.
On selected text, right click: Highlight with colours, Add Comment. F7: caret browsing. It checks certificate signatures. No settings of the reader were found on the page.

## What is worth noticing

- Three makers who share no code arrived at the same row: panel, page number, zoom, fit, rotate, marks, save, print, *more*. This is what most people know as "a PDF reader".
- Chrome asks at *Download* whether the marks go along. Firefox's *Save* writes a file with them.
- None of them has a menu bar entry, a settings page or a context menu of its own worth the name; a person who comes from there looks at the top edge and nowhere else.
