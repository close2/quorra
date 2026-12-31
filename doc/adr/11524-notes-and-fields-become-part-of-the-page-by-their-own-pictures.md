# 11524 — Notes and fields become part of the page by their own pictures, or stay and are counted

Status: accepted, 2026-12-31. Builds ADR 10842 point 3's second tick and ADR 11330 point 3; uses ADR 1123's construction.
Code: `pdf_model::on_the_page`, `pdf_transform::clean::joined`, `viewer_host::clean`; `quorra-transform clean --notes-into-pages`.

## Context

Whoever sends a filled form or a marked page often wants the other side to see it and to change nothing. ISO 32000-2 §12.5.5 makes what an
annotation shows a form `XObject`, and states the matrix that puts it on the page. So the page's own content can draw it: a `cm` of that matrix and
the form's `Do`. `doc/scope-ratifications.md` has this on the near side of the authoring line, a flattened form field by name: the marks are
their producer's, or the person's who gave them to the open document, and the clause fixes the place.

## Decision

1. **One answer, from the decision the drawing takes.** `on_the_page::Reader` asks the reader's own decision about an annotation, once for the screen
   and once for paper, and says how the page's content draws the same, or why it cannot. Nothing about flags, states, `NoRotate` or `/BM` is
   read a second time.
2. **The page looks the same on the screen and on paper, or the annotation stays one and is counted by its reason**, in the account, in the report
   and in the line above the page:
   - *the file holds no picture of it*: what is seen, a reader made, under §12.7.4.3 or a subtype's own clause. To write that down would be
     to put marks of this program into the page. `/NeedAppearances` makes it so for every text field of a form;
   - *hidden*, and *on the screen only or on paper only* (Table 167): in the page it would be on both. ADR 11521 took the same side for layers;
   - *holds a file or a sound, or marks what is to be blacked out*: the file would be lost, and a mark drawn as part of the page would look like
     a redaction that was carried out, over words that are still there;
   - *waits for a signature*: the place to sign would be gone. The box of a signature that was made goes in every clean copy (ADR 11519);
   - *lies over one of these or belongs to it*: the page's content is under all its annotations, so one painted over another that stays would
     come to lie under it. One after which others are painted keeps its place;
   - *on a page whose content is damaged*: a `Q` without its `q` (§8.4.2), a text object, marked content, a string or a list left open, or a part
     that does not decode. What follows such content is not drawn as what it is. A `q` left open is closed;
   - *of a form that is laid out each time it is opened* (`/NeedsRendering`): its pages are not what is shown.
3. **An annotation's layer goes with it**: `/OC … BDC` and `EMC` around the marks (§8.11.3.2), so that the switch still works. *Without hidden layers*
   is carried out afterwards and finds them.
4. **In a tagged document the element that held the annotation holds the form.** §14.7.5.3 has an object reference name an `XObject` as it names
   an annotation, so its `/Obj` changes and nothing else of the tree; the form gets the annotation's `/StructParent`. No marked content is numbered anew.
5. **The form is drawn as the file holds it.** Where the file leaves out `/Subtype /Form` or a usable `/BBox`, or an element is to hold it, the page draws a copy that
   states them: a `Do` needs what an annotation's appearance is excused.
6. **What belongs to a note goes with it**: its window and the answers nobody sees on the page. What a note says when it is opened stands on no page, and
   the tick says that it is left out. An answer that is seen and stays keeps its note.
7. **A field leaves the form whole**: `/Fields`, `/Kids`, `/CO`, and Annex K's `/XFA`, which states the same fields and what was written in them a second time.
   A form that has no field and no box left goes.
8. **The finished copy is asked again** whether a note or a field in it could be part of its page, as for every other tick.

## Searched and compared

`tests/joined.rs` makes two copies of every document of the pdf.js corpus, one with the tick, and holds each page that lists an annotation to
`raster_compare`, on the screen and on paper: no channel of any pixel is more than one step away. The same was run once over every PDF of
`doc/corpora` and `doc/veraPDF-corpus` and 6 500 files drawn at random from the two large sets kept on the server.

Pages of a dozen of those files differ in a few pixels, always for one reason, and it is this reader's: §8.10.2's `/BBox` clips both ways of drawing the form, and
where it cuts nothing the reader takes the clip off an annotation's appearance and not off a form drawn by `Do`
(`content/annotations.rs`, ADR 0165). A letter or a line that ends on the edge of its box then differs in the shade of that edge. With
that step left out for a trial, all of them were the same to the pixel. The clause makes the two one region.

That run also found the one real mistake: a form whose `/Fields` is empty and whose boxes stand on the pages all the same had been taken for a
form without fields, and with it went its `/NeedAppearances`.

## What it costs

The description a note or a field has for whoever cannot see it, its `/Contents` or `/TU`, goes with it. The text a form draws is read as the page's
text. A picture alone is described no more, unless its element says so itself.
