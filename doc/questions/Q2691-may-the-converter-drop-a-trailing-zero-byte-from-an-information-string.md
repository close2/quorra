# Q2691 — May the converter drop a trailing zero byte from an `/Info` string?

Source: round 3191's corpora; ADR 9625; Q2645 asks the like of a language identifier.
Status: **open** — answered when a file `A2691-…` exists beside this one.

## What was found

A string under a Table 349 key is a text string, and `PDFDocEncoding` defines no character for the byte 0. Some real
files end such a string with one zero byte, as a program does that writes its own string terminator: `0000490.pdf`
and `PDFBOX-3042-003177-p2.pdf` in the corpora. ADR 9625 reads the value as no text string, so the row's
`unreadable` answer decides it. Under `state-every-loss` the two files are now refused, and they converted before with
a replacement character in the packet that the file does not hold.

## What the tree does meanwhile

The conversion stops and names the key, unless the operator answered `unreadable` with `discard`. Then the whole value
is left out and the report names it.

## The ask

May zero bytes at the end of such a string, and only there, be dropped, the rest carried into the packet, and the
report say so? **Recommended: yes.** The rest of the value is defined text, no character is lost, and refusing the file
or dropping its title for a terminator helps nobody. The cost is that the packet then states a value which is not, byte
for byte, what the file holds. A zero byte elsewhere, or any other undefined byte, stays with `unreadable`.
