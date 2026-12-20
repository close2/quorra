# 9030 — A NUL inside document text crosses to C as SUBSTITUTE, one byte for one

Session 3104. Status: **accepted, built** (`viewer-ffi`'s `abi/shared.rs`: `copy_out`,
`copy_name_out`, `substitute_nul`; `include/quorra.h`'s TEXT paragraph; test
`crates/viewer-ffi/tests/text_with_a_nul.rs`). Review 2313's S10. Context: ADRs 0247, 4933; ISO
32000-2 §7.9.2.2, Annex D (Table D.2).

## The question

Every string entry point writes through `copy_out` (or `copy_name_out` for §12.7.4.2's qualified
names), and the header promised only that the text is NUL-terminated. A document's text can hold
U+0000: a UTF-16BE or UTF-8 text string carries it as a character, and a `/ToUnicode` map can
produce it. (PDFDocEncoding cannot: Table D.2 leaves the byte 0 undefined and `pdf-syntax` already
reads it as U+FFFD.) Copied verbatim, a title `a`, U+0000, `b` reached a C host as `a` — what
`strlen` reads — while `needed` counted all three characters. Not memory-unsafe, but a hostile
document could show a host one string while the viewer held another. Refuse, replace, or report?

## The decision

- **Replace, in the copy, once.** Each U+0000 is written as U+001A SUBSTITUTE, the control
  character Unicode keeps for a character that cannot be represented. A NUL-terminated string
  cannot represent U+0000, which is exactly that case.
- **One byte for one byte.** `needed` stays the text's length plus one, so `strlen(out) + 1 ==
  needed`, and every byte offset the header hands out into the same text — a search step's `from`
  and `to` into the readback, a readback span — still holds. U+FFFD, which `pdf-syntax` uses for an
  undecodable byte, would cost three bytes and move every offset after it; that is why it is not
  used here.
- **The header says it** in a TEXT paragraph at the top: UTF-8, NUL-terminated, `needed` counts the
  NUL, and the substitution. No new constant: the byte is named in prose, and a C host has nothing
  to pass it to.

## What was not chosen

- **Refusing** (a status for "text holds a NUL") would cost the reader the whole title, field value
  or readback for one character, and every string entry point a new refusal for its caller to handle.
- **Handing lengths** (a byte buffer, as `quorra_event_bytes` does for files) changes every string
  entry point's contract for the sake of a character no reader wants to see; the bytes idiom stays
  for content that is not text.

## Cost

A host cannot tell a document's own U+001A from a substituted U+0000. Both are control characters
no page means a reader to see, and the viewer's own copy keeps the original.
