# 8487 — An embedded CMap's two write modes stay the operator's to choose between

Session 3035. Status: **accepted**.
Context: ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3; ISO 32000-2 §9.7.4.3,
§9.7.5.1, §9.7.5.3 (Table 118); ADR 1286 §4 (the `supply`), ADR 8486.

## Context

`fonts/embedded-cmap-states-its-own-write-mode` refuses veraPDF's `6-2-11-3-3-t02-fail-a` and `-b`
(2b) and `6-2-10-3-3-t02-fail-a` and `-b` (4) unless the operator supplies `write-mode`. Read
against the witnesses: `-a`'s stream dictionary states `/WMode 1` and its program `/WMode 0 def`;
`-b` the reverse. The question here is whether the file itself decides, as the program's `ROS`
decides the collection (ADR 8486).

It does not. The standard names each statement as the authority once:

- Table 118: "The value of this entry shall be the same as the value of WMode in the CMap file" —
  the entry is defined by reference to the program, and §9.7.5.1 has the CMap specify the mode.
- §9.7.4.3: vertical writing "is selected by the WMode entry in the associated CMap dictionary".

No third statement settles it: the `CIDFontType0`s state neither `/W2` nor `/DW2` (whose absence
§9.7.4.3 fills with a default, so it says nothing), the CMap's name carries no `-H` or `-V`
(Table 116's NOTE is about the predefined names), and the `CFF` program states no writing mode.
This reader refuses a font whose two statements disagree, so there is no page as drawn to keep.

## Decision

The `supply` stays as ADR 1286 built it, and the refusal's sentence now cites both clauses rather
than saying the standard is silent. Choosing either value moves every glyph of the font between a
line across the page and one down it; that is the operator's statement about one producer's output.

## Consequences

- `WRITE_MODE_DISAGREEMENT` and `config.rs`'s `WriteMode` comment name §9.7.4.3 beside Table 118.
- Reopened by a file holding a third statement of the mode — vertical metrics stated for the font,
  or a program whose glyphs are the vertical forms of a collection's.
