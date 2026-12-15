# 7775 — ToUnicode is fuzzed, and seeded from the font's reference

Session 2946. Status: **accepted**. Answers 2366-Z01. Context: ISO 32000-2 §9.10.3, Table 118;
`pdf_font::tounicode`; `fuzz/seed_streams.py`.

## Decision

A target `to_unicode`: the input parsed by `ToUnicode::parse`, then by `parse_on` with that map as
its base (Table 118's `usecmap`), then every one-byte code and every two-byte code the input's byte
pairs spell looked up at unknown and stated lengths through `append`, `states` and `char_for`.
Properties: no panic; a lookup that finds text is one `states` affirms; no code's text is longer
than three bytes for each byte of the stream. A destination is read as UTF-16BE, two bytes giving at
most three of UTF-8 and a lone byte at most U+FFFD's three; the gate's run found a literal-string
destination whose unclosed `(` ran to the end of the stream, which a bound of the stream's own
length had wrongly called invented text.
All 65 536 two-byte codes would be that many lookups an execution, most of codes no input names.

The seeds are what `cmap`'s needle could not find: a ToUnicode stream's dictionary normally states
only `/Length` and `/Filter`, so `seed_streams.py`'s `to_unicode` arm searches for `/ToUnicode n g R`
and reads the stream the reference names, keeping one per `cmap_shape`.
