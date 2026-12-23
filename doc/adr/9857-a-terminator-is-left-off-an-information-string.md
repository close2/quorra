# 9857 — A terminator is left off an information string, and an undefined byte is named

Status: accepted, built in `crates/pdf-archive-convert/src/prepare/text_bytes.rs` and
`prepare/metadata.rs`. The owner decided the zero bytes in `doc/questions/A2691`.
Context: finding 3239-M22; ADRs 9625, 2681, 3238, 2358, 1269.

## The question

At part 4 the document information dictionary moves into the packet. ISO 32000-2 §7.9.2.2 gives a
text string three encodings, and each leaves some bytes without a character. A string holding one is
no text string, so its value could not move: the document was refused, or the whole value dropped.
The commonest such byte is a zero at the end, which a program writes as its own terminator.

## The ways

- **Refuse.** The packet never differs from the dictionary. A document is lost for a byte that shows
  nothing.
- **Drop the whole value.** A title goes for its terminator.
- **Carry a replacement character.** The packet then holds a character the file does not.
- **Leave zero bytes at the end off, and count them.** No character is lost. The packet's value is
  not, byte for byte, the dictionary's.
- **Leave any other undefined byte out**, and state it in hexadecimal on the appended page, or count
  it in the report. The text that is defined is kept. What the producer meant by the byte is not
  known, and where the text once had something reads as if it had nothing.

## Decision

1. **Zero bytes at the end of a `PDFDocEncoding` string are left off, and the rest moves into the
   packet**, under every profile (`doc/questions/A2691`). The report and the packet's history say how
   many and of which key. No key of a profile asks for it and none stops it.
2. A zero byte anywhere else, a U+0000 ending a string under a Unicode prefix, and any other byte with
   no character stay the profile's `unreadable` answer. Where that answer does not refuse, the byte is
   left out and the rest moves: `append-statement` writes each byte in hexadecimal with its offset, up
   to 64 of them, and counts the rest; `discard` counts them.
3. A string with no defined byte left has no text, and is answered whole as before.
4. A date is an instant or is none: only the zeros at its end are left off. A byte inside it, a value
   that is no date and a value that is no string are answered whole, and `append-statement` states them.
5. A `/ModDate` the clause keeps in the dictionary stays as its producer wrote it.
6. Both the keys of Table 349 and the keys carried under this converter's namespace are read so.

## Per profile

| profile | zero bytes at the end | another undefined byte |
|---|---|---|
| `as-shown`, `at-least-a-scan`, `only-metadata-loss` | left off, counted | left out, counted |
| `state-every-loss` | left off, counted | left out, in hexadecimal on the page |
| `no-data-loss`, `keep-everything`, `derive-attachments`, `factur-x`, `refuse-any-loss` | left off, counted | refused |
