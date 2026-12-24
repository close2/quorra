# 9977 — No count of pages stops the picture, and each page is drawn once

Status: accepted, 2026-12-24; built in `fonts/photographed/pictures.rs` (`Pictures`) and `fonts.rs`
(`embed_faces`). Context: ADRs 2394, 9870. Tests: `tests/archive/the_picture_is_always_had.rs`
(`no_count_of_pages_stops_the_picture`), `tests/archive/photographed.rs`
(`fonts_photographed_around_are_bounded_and_the_next_keeps_its_refusal`), `pictures_tests.rs`.

## The question

A document with a fault on 33 pages was refused where one with 32 converted. The picture is the last step a
profile has, so a count that stops it stops the document. The count bounded memory: every page was held as
raw samples until the file was written.

## Decision

1. **A page is compressed as it is drawn**, and no page is held raw. The count is gone.
2. **A page is drawn once for a document.** The converter decides a document many times over, and drew every
   picture again each time. The pictures are now kept, compressed, by page and by the annotations drawn in,
   until the document is done. Where what is kept would pass what one document's pictures may take
   (ADR 9979), all but the newest are given up and drawn again when asked for.
3. **A document is photographed around 256 fonts, not 16.** Each font no route carries costs a pass over the
   fonts, and the bound on passes stopped the picture just as the count of pages did. 256 such fonts on one
   page took a quarter of a second. A bound stays, because the passes are quadratic in what a hostile file
   may state.
4. **Pages are drawn beside one another**, eight Letter pages at a time. A page of text is one part, which
   one thread draws and compresses in some seconds.
5. **A document with more content than one check reads is converted in rounds**, as one that fails at more
   places than a check lists is (ADR 9856). A check reads twenty million tokens. The faults after them were in
   no list, so 60 pages of dense drawing were refused, most of them never read. A page kept as its picture
   is content the next check need not read, so each round's check reads further, and a round that finds as many
   places as the last is progress there.
6. **A compressed picture holds no more than it is.** The encoder reserves half of what it is given, and the
   reservation kept with each picture filled a confined worker's 4 GiB of addresses with 300 pages of text.
   The finished file is held once and shared by every reader of it, for the same reason.

## Cost

Through the confined worker, on a machine under a load of about ninety:

| document | file written | most memory resident | time |
|---|---|---|---|
| 300 pages of text | 302 MiB | 1743 MiB | 215 s |
| 60 pages of 120 000 coloured rectangles each | 206 MiB | 1404 MiB | 242 s |
| one page of 14 400 units a side | 28 MiB | 662 MiB | 122 s |

Without point 6 the first and the last ran out of addresses, and without point 5 the second was refused; the
300 pages took 838 s one after another. The time is mostly zlib at level 9,
which a file that is kept is worth: level 6 is six times as fast and leaves a page of text a sixth larger.
The memory is the pictures, the file made of them, and the pages being drawn. Memory grows with
the compressed pictures and not with the raw pages. A clean document reaches none of this.
