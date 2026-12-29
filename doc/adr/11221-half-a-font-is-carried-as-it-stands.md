# 11221 — Half a font is carried as it stands

Status: accepted. Session 3483.
Clauses: ISO 32000-2 §7.3.10, §7.4.4.1, §9.9.

## Context

A mended copy should need no mending. The plain way is to unpack every damaged stream as far as it goes and pack that anew. For the painting of a page it is right: the
marks that are left are drawn, and the copy's stream ends where its data ends.

For a font it is wrong, and the comparison of pages showed it. A reader that meets the damage in a font program does not use it and draws the text with another font. Packed
anew, half a font is a sound stream, so the reader takes it for the font, finds no outline for most letters and draws none: the copy lost text the damaged file showed.
The same holds for data that comes out to its end and fails its check value (RFC 1950's Adler-32): packed anew it passes, and nobody learns that it is in doubt.

## Decision

1. A stream that **stops early** is packed anew as far as it goes, except a font program and a colour profile, which a reader uses whole or not at all.
2. Those two, and every stream whose **bytes are in doubt** (`Damage::questions_the_bytes` without `stops_short`), cross byte for byte. The account calls them *incomplete* or
   *perhaps altered*, and says that they are left so.
3. A stream **nothing comes out of** crosses byte for byte too: that this reader cannot unpack it does not prove that none can.
4. An object that **cannot be read or is not there** is left out, which §7.3.10 makes the null object, and is named. A stream the file's encryption does not give up is left out as well,
   since what is there cannot be told from its ciphertext.

## Consequences

A copy can still hold something a reader mends, and the account names it. The alternative was a copy that looks sound and is not.

## Not chosen

- *Leaving half a font out*: the drawing would be the same, and the copy clean. But the letters that are there would be gone for good, and a better reader may use them.
