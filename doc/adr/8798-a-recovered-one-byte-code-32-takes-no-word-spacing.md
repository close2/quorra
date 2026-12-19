# 8798 — A recovered one-byte code 32 takes no word spacing

Session 3075. Status: **accepted, built** (`pdf-font`'s `Code::takes_word_spacing`). Audit 2331
finding N02.

## The decision

ISO 32000-2 §9.3.3 applies word spacing to "every occurrence of the single-byte character code 32 in
a string when using a simple font (including Type 3) or a composite font that defines code 32 as a
single-byte code". §9.7.6.3 calls a code whose bytes "do not match any codespace range in the CMap"
invalid, and its recovery only chooses how many bytes to consume. A one-byte 0x20 recovered that way
— the first byte matches no range and the shortest range is one byte long, or the string ends
mid-code — is therefore a code the `CMap` does not define, and `Tw` does not apply to it.
`takes_word_spacing` now asks `in_codespace` too; a simple font's code is always in its codespace
(`Code::single_byte`), so nothing changes there.

## Proof

`cmap::tests::a_recovered_one_byte_code_32_takes_no_word_spacing` (codespace `<00> <1F>` and
`<8000> <FFFF>`: `next_code(b"\x20")` is value 32, one byte, outside every range, and takes no word
spacing; it failed before the change) and `pdf-model`'s
`text_state::word_spacing_does_not_reach_a_recovered_one_byte_code_32` (`/F6`, a composite font
whose embedded `CMap` has that codespace: `<208041> Tj` places the glyph after the 0x20 at the same
point under `50 Tw` as under `0 Tw`).
