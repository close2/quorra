# 9979 — Only past what one usable file holds is a picture less sharp

Status: accepted, 2026-12-24; built in `fonts/photographed/pictures.rs` (`shares`, `Pictures::of`). Context:
ADRs 9977, 9978. Tests: `pictures_tests.rs`.

## The question

With no count of pages and no size of page, something else has to end the work a file can ask for, and a file
of many gibibytes helps nobody.

## Decision

1. **The pictures of one document are held to 2^34 pixels and to 512 MiB once compressed.** The first is some
   two thousand Letter pages at 300 dots to the inch, and bounds time. The second bounds the output, which is
   held in memory while it is checked, and is answered as a copy by a confined worker of 4 GiB.
2. **Past either, the resolution is lowered and the document converts.** The largest pages give first: the
   small ones keep 300 dots to the inch, and the large ones share what is left evenly.
3. **Bytes are known only once drawn**, so a document past 512 MiB is drawn again with as many fewer pixels
   as the bytes were too many, and a tenth less. It is asked eight times at most.
4. **The report, the packet's history and the statement page state each page's resolution**, and each
   profile's file says when it falls.

## Rejected

**Refusing the document**, which gives up everything for the sharpness of some pages. **Compressing with a
loss.** JPEG would hold a photograph in a tenth of the bytes, and puts marks round every letter; for a page
that is one photograph it is a mitigation still to be weighed.

## Cost

A document past the bytes is drawn more than once. ADR 9977 measures what one drawing takes: 300 pages of
text come to 302 MiB, so some 500 pages of dense text keep 300 dots to the inch. 600 such pages are past the
bytes: they were drawn until they fitted and came to 485 MiB, in 62 minutes on a machine three times
oversubscribed and 1916 MiB of memory at most. Letters shrink by less than the pixels do, so it takes
several drawings. Such a document is slow and converts.
