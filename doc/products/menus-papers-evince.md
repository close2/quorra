# GNOME Papers and Evince: menus, header bar, panels, settings

Papers 51.0 (GNOME's reader today) and Evince (the reader before it). Read on 2026-12-28 in the makers' source:
<https://gitlab.gnome.org/GNOME/papers>, the interface files `shell/resources/*.blp` (every menu is written there), and
<https://gitlab.gnome.org/GNOME/evince>, `shell/evince-menus.ui`; Evince's help, <https://help.gnome.org/evince/>. Neither was run.

## Papers: the window

A header bar and nothing else: no menu bar, no toolbar row. Side panel toggle at its start, find and edit-mode toggles, the document menu ⋮ and, in the side panel's own header,
the main menu ☰. Zoom is a small group floating over the page. The side panel has Thumbnails, Outline, Annotations, Attachments, Layers.
A banner says *Document has been digitally signed.* with a button *View Signature…*.

| place | entries |
|---|---|
| main menu ☰ | Open…; Night Mode; Keyboard Shortcuts; Help; About Document Viewer |
| document menu ⋮ | Print…; Fullscreen; Present as Slideshow; Sign Digitally…; Manage Signatures…; Open a Copy; Open With…; Save As…; Continuous; Dual; Odd Pages Left; Right to Left Document; Rotate ⤵; Document Properties |
| zoom group | sizing mode (fit page, fit width, automatic); zoom in; zoom out |
| find | previous, next; its menu: Whole Words Only, Case Sensitive |
| edit mode (a toggle in the header bar; a bar with the tools of the task appears) | text (six colours); highlighter (six colours, four widths); pen (seven colours, four widths); eraser (four sizes; Erase Ink, Erase Whole Strokes); signatures as pictures (Add Signature, Manage Signatures…) |
| on selected text | the four markups and six colours |

**One context menu, whose entries come and go with what is under the pointer:** Open Link, Send an Email, Go To, Open in New Window, Copy Link Address, Copy Email Address;
Copy, Select All; Save Image As…, Copy Image; Open Attachment, Save Attachment As…; Annotation Properties…, Remove Annotation; Add Text Annotation.

**Settings:** no preferences dialogue was found in the interface files, and none of the menus opens one. What there is to choose (night mode, continuous, dual) is a check entry in a menu.

**Shortcuts** (from its own *Keyboard Shortcuts* dialogue)

| group | keys |
|---|---|
| File | Open; Open Copy Ctrl+Shift+N; Open With Ctrl+Shift+O; Save Copy Ctrl+S or Ctrl+Shift+S; Print Ctrl+P; Close |
| Window | Fullscreen; Presentation; Side Pane F9; Caret Navigation F7 |
| Selection | Copy Ctrl+C; Select All Ctrl+A |
| Zoom and rotation | Rotate Ctrl+← / Ctrl+→; Zoom + / − with or without Ctrl; Normal Size Ctrl+0; Fit Page F; Fit Width W; Automatic A |
| Navigation | arrows; PgUp/PgDn; Previous/Next Page P/N or Ctrl+PgUp/PgDn; Page Number Ctrl+L; Previously/Next Visited Alt+P/Alt+N; page's ends Home/End; document's ends Ctrl+Home/Ctrl+End |
| Document view | Add/Remove Bookmark Ctrl+D/Ctrl+Shift+D; Night Mode; Continuous C; Dual D; Odd Pages Left O; Properties Alt+Return; Text Annotation S; Highlight H; Strikethrough K; Squiggly Q; Underline U; Digital Signing Ctrl+Alt+S |
| Search | Find Ctrl+F or /; Next Ctrl+G or F3; Previous Ctrl+Shift+G or Shift+F3 |
| General | Help; Menu F10; Keyboard Shortcuts; New Window; Close Window |
| Presentation | black B or full stop; white W |

## Evince: what differs

Its menu file lists a *navigation* menu (First, Previous, Next, Last Page; Back, Forward), a context menu for attachments (Open Attachment, Save Attachment As…) and one for the
reader's bookmarks (Open, Rename, Delete Bookmark). Its main menu is not in that file: **not found**, and not guessed.

## What is worth noticing

- GNOME's own reader has fourteen entries in one menu and no settings at all. What it leaves out (a menu bar, preferences) is not missed by its own design rules; what people miss is in [`menus-compared.md`](menus-compared.md).
- Single letters are tools in Papers too: H highlights and K strikes out, as in ours. Our other letters differ (O, W, S).
- *Rotate ⤵* turns the view.
