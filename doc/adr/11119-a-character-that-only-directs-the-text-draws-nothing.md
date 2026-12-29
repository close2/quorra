# 11119 — A character that only directs the text around it draws nothing in the interface

Session 3466. Status: **accepted**. Context: ADR 8271 (a question isolates the strings a document
chose), the window drive's step 89.

A question puts U+2068 and U+2069 round every string that came out of a document. The two windows
that draw their own interface looked each character up in a face, and a face without a glyph for the
isolates answered with the missing-glyph box: the file's name in a card stood between two boxes until
the machine's faces had been searched.

**The directional marks, embeddings, overrides and isolates, and the zero-width characters, are
blank and take no room**, decided before any face is asked. Their work is done by the time a glyph is
chosen (`pdf_font::shaping`), and the Unicode Standard calls them default ignorable: a renderer shows
nothing for one it has no other use for.

This is the interface's own text. What a page draws is by its codes and its own font, and is not
touched.
