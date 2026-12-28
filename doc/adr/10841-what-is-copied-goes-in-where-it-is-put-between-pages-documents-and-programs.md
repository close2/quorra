# 10841 — What is copied goes in where it is put, between pages, documents and programs

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3459. Clauses: ISO 32000-2 §7.8.3, §8.10, §8.11.3, §9.9.2, §12.5.2. Stands on 10810 and 10823.

## Context

**Elsewhere.** Things and marks by Ctrl+C and V; Bluebeam also *in the same place* and as a picture of a region [B-menu]; PDF-XChange over a range of
pages and as a new document or stamp from what is chosen [X-objects]; pages in Acrobat's grid [A-between].

**How it goes wrong.** A pasted field with the same name fills in by itself [A-fields]. Text pasted from a web page brings its look. What was copied
from a page comes out as a picture elsewhere, or as text without its lines.

**Better in a specialised tool.** Bluebeam's *paste in place*, which is what one wants for page after page of a drawing.

**Ours.** Text and nothing else (`crates/viewer-host/src/copying.rs`).

## Decision

1. **Ctrl+C takes what is held**; with nothing held, the marked words, as today.
2. **It is put on the clipboard in several forms at once**: our own for our windows, a one-page PDF for vector programs, a picture, and the words. The
   program that takes it chooses.
3. **Ctrl+V puts it** under the pointer if that is over a page, else in the middle of the view; **Ctrl+Shift+V in the same place** as it came from,
   also on another page or document. It is held afterwards, so it can be moved.
4. **What it brings**: fonts, pictures and colour spaces as `merge.rs` carries them, once; a layer by name, to the layer of that name, else to none.
5. **Marks** come with their person, their date and without their answers. **Fields** get a new name, as in 10834.
6. **Text from elsewhere** takes the look of the line it is put in (10800) or of the last text (10805); *with its own look* is in the menu.
7. **A picture** pasted on the page is a mark lying above (a stamp of kind image), with 10805's switch.
8. The reader's level for *extract* is asked of the document it comes from.

**Systems.** The names of clipboard kinds on each; on Wayland a clipboard dies with its window, so what was copied is given to the desktop at the
close.

**Beneath.** A one-page file from held things: 10826's page as a form, the other way round. **Size:** 3 rounds.

**Scope.** Marks: in scope. Things on the page: content that a document already holds, taken to another; the first amendment covers a *page* of it,
and would be widened as in 10815.

**Left to the owner.** That.

## Not chosen

*Pictures only*, as a region's snapshot: it is one of the forms.
