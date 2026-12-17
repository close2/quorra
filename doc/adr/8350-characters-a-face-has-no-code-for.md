# 8350 — Characters a face has no code for: the no-break space and a Latin stand-in's encoding

Session 3018. Status: **accepted**. Context: round 3018's census ranked "a character a face has no
code for" first by the documents it held back (33 of 60). Of its 51 statements (one per face and
document), 28 name U+00A0 alone, and in 17 of the 33 documents U+00A0 is every such character; seven
more are accented letters (`é`, `ñ`, `ü`, `Ó`, `ć`) of a `Courier` that `/DR` may not supply.
It reads ISO 32000-2 §9.6.2.2, §9.6.5.2 and Annex D's Table D.2 with its note 6, the Unicode
Standard's chapter 6.2 and UAX #14, and XFA 3.3 page 58; it moves no ledger row.

## What the texts state

- Annex D, Table D.2, note 6: the space "is also encoded as 312 (octal) in MacRomanEncoding and as
  240 (octal) in WinAnsiEncoding. Windows Code Page 1252 associates this character code with the
  non-breaking space (U+00A0) character." A face reached through either encoding therefore
  answers U+0020 for that code, and has no code that means U+00A0.
- The Unicode Standard, chapter 6.2: U+00A0 is a space character with U+0020's width, differing in
  forbidding a line break beside it; UAX #14 gives it class `GL`, which the layout already reads.
- §9.6.5.2: a Type 1 font with no `/Encoding` uses its built-in encoding, `StandardEncoding` for
  the twelve Latin standard faces, and Table D.2 shows `StandardEncoding` gives no accented letter
  a code. XFA 3.3 page 58 lets a processor substitute "whatever font is available that it
  considers the best match" where the requested one cannot be supplied.

## Decision

1. **A no-break space the face has no code of its own for is set with the face's space** (a
   reading of the two texts above), measured and drawn so. A face with a code for U+00A0 uses it.
2. **The stand-in for one of the twelve Latin standard faces states an encoding**, a choice: the
   stand-in is this program's own and no document states one, and §9.6.5.2's default would leave
   every accented letter of the standard Latin character set, which the face's program draws,
   without a code. It is `WinAnsiEncoding` with `/Differences` placing the twelve glyphs of that
   set `WinAnsiEncoding` lacks (`Lslash`, `lslash`, `dotlessi`, `fi`, `fl`, `fraction`, `breve`,
   `caron`, `dotaccent`, `hungarumlaut`, `ogonek`, `ring`) at codes 1 to 12, which no base
   encoding of Annex D uses. `Symbol`, `ZapfDingbats` and every other stand-in keep their own.
3. **Still unset, by name**: a character outside the standard Latin set in such a stand-in (`ć`,
   `ś`, `ź`); a character a `/DR` font — typically a subset — has no glyph for; a character a
   stand-in from this machine's fonts has no code for.
