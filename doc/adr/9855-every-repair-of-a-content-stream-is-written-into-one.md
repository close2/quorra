# 9855 — Every repair of a content stream is written into one

Status: accepted, built as `crates/pdf-archive-convert/src/content_edits.rs` and `fenced.rs`.
Context: findings 3239-M16 and 3245-C01; ISO 32000-2 §7.8.2; ADRs 0816, 2638, 2907, 3373, 3533, 8453. Retires the
part of each of the last five that refuses a stream another repair also writes.

## The question

Seven repairs write into content streams: assumed hexadecimal digits, languages in property lists,
what this reader drew, an inline image's `/I`, its LZW data, a Type 3 width, and integers as reals.
Each started from the producer's bytes, so where two needed one stream the second refused the
document, although both were authorised. An LZW inline image that states `/I true` was enough.

## The ways

- **Refuse.** No answer in a profile could change it.
- **Convert the output again for what is left.** One pass per repair in the worst case, and the
  first pass must first agree to write a file it knows is wrong.
- **Collect every repair's edits against the producer's bytes and merge them.** Two edits may touch
  one image, and the data one repair cuts is data another decodes, so spans would overlap and the
  merge would have to know every pair.
- **Each repair in turn, from the bytes the last one left**, chosen. No pair is known to any repair,
  and each keeps the proof it already made, now about the bytes it really replaces.

## Decision

1. The order is stated, with its reasons, at the head of the module: digits, languages, as drawn,
   `/I`, inline data, Type 3 widths, the damaged streams decoded, integers as reals.
2. **A photograph is what is left when no edit reaches a page.** A page with an LZW inline image or
   `/I true` became a picture under the two profiles that allow one, though a rewrite answered both and
   kept the text. The rewrites are made first, and only a page holding an image they cannot write is
   photographed; the others are written, in the same document.
3. A stream only photographed pages show is not written, counted or named in the history: its page
   shows the picture. A repair whose row the caller departed from is not made, also where another
   repair writes the same stream. A page's contents that are at the same time an XMP packet are
   never written here, since their bytes are the document's metadata.
4. The output writes the last repair's stream; each repair is counted and named as before.
5. A profile that does not grant `content-as-drawn` or `type3-width-as-drawn` gets neither edit into
   any stream, whatever else is written there.
6. A repair of strings, names or numbers that comes later takes a place in the order and reads
   through the same editor. The module says how; nothing is built for one.

## Cost

A stream two repairs write is decoded and compressed twice. A stream one repair writes costs what it
did. No loss is added; these documents convert, and pages
that were pictures keep their text.
