# 7695 — The UTF-8 marker is the Unicode prefix Table 246 excepts, and `/RV` is not under `/Encoding`

Session 2936. Status: **accepted**. Supersedes ADR 1648 on one point: `/RV`'s decoding. Context:
review 2343's C07, ADR 2983 (`utf_8` and `utf_16`). Reads ISO 32000-2 §7.9.2.2.1 and Table 246.

## The reading

Table 246's `/Encoding` governs "any FDF field value or option ( V or Opt in the field dictionary;
see …) or field name that is a string and does not begin with the Unicode prefix ZERO WIDTH NO-BREAK
SPACE (U+FEFF)". §7.9.2.2.1 spells that prefix two ways. Of 254 255 it says "These two bytes
represent the Unicode byte order marker, ZERO WIDTH NO-BREAK SPACE (U+FEFF)", and of 239 187 191
"These three bytes represent the Unicode byte order marker indicating that the string is encoded in
the UTF-8 encoding scheme specified in Unicode". Both are U+FEFF; the table names the character,
not one of its encodings.

So a string beginning with either marker is §7.9.2.2's text string whatever `/Encoding` says. Under
`utf_8` the marker was decoded as a leading U+FEFF and carried into the name (which then matched no
field) or the value; under a registered set such as `Shift_JIS` a marked UTF-8 string was refused
although the table exempts it. `Encoding::decode` now tests both markers.

## `/RV`

The table lists `V`, `Opt` and the field name. `/RV` is none of them, so it is read as a text
string (or text stream) under every `/Encoding`; under `utf_8` a PDFDocEncoding `/RV` with a byte
above 7Fh was refused as malformed. ADR 1648 sent `/RV` through `/Encoding` "as the value is"; that
point is superseded, and the two `/RV` refusal sentences are gone with the case.

## Tests

`forms_data.rs::a_utf_8_marker_is_the_unicode_prefix_and_rv_is_a_text_string`: a marked name and
value under `utf_8`, a PDFDocEncoding `/RV` under `utf_8`, and a marked name and value under
`Shift_JIS`.
