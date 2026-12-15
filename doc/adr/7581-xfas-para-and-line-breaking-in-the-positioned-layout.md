# 7581 — XFA's `para` and line breaking in the positioned layout

Session 2922. Status: **accepted**. Context: ADR 4278 (the positioned layout), ADR 7549, `doc/todo/78`
section 4b's first slice. It reads XFA 3.3 pages 54, 56–61, 278–279, 644, 800–803 and 866, and
moves no ISO 32000-2 ledger row (Annex K's rows stay `implemented`; the layout is in none of them).

## What is built

`xfa_form::layout` sets a text block by every `para` attribute but `radix`, and breaks its lines:

- **Line breaking** (pages 56 and 58), in `layout/text.rs`: a record goes on lines no wider than the
  width the object may not pass — its fixed `w`, or the `maxW` its growth stops at (page 278, held
  above `minW` as page 277 holds it) — less its margins, a caption beside it and the paragraph's
  indents; a line ends at the last white-space break opportunity whose units fit, keeping the white
  space it ends with (page 58's note); a word wider than the region is broken between characters, a
  character wider than it extends beyond it. A width with no limit grows and holds each record on one
  line. A caption's text wraps in its `reserve` or, above or below, in the content's width (page 644).
- **A field wraps only where its `textEdit` states `multiLine="1"`**: page 866 makes 0 the field's
  default ("The text is limited to a single line"), and page 54 lets a line that does not fit extend
  beyond the field. A `draw` has no `ui` and its default is 1.
- **`hAlign`** places a line by its units, its trailing white space beyond (page 59); `justifyAll`
  spreads every line and `justify` all but a paragraph's last, each breaking white-space character
  between units a blank region of one size (pages 59–60); a spread line is a `TextRun` a unit.
- **`textIndent`** moves a paragraph's first line in from `marginLeft`, or out where negative, and
  narrows its room by as much (pages 58 and 803).
- **`lineHeight`**: the greater of the font's and the stated one (page 61).
- **`spaceAbove`/`spaceBelow`**: the greater of the two between lines of different paragraphs, and
  nothing above the first or below the last (page 61).

## The choices, each a choice

- **Only UAX #14's white-space opportunity (LB18).** Page 56 gives word parsing to UAX #14 and asks
  every implementation for a Basic Latin and Latin-1 locale; no UAX #14 table is in the workspace,
  and a partial one presented as the annex is what principle 5 forbids. A broken record holding a
  character whose class this module does not read — anything but a breaking space, an ASCII letter
  or digit, a Latin-1 letter and `, . : ; ' "` — is declined by name; a hyphen is one of those.
- **A taller `lineHeight` puts its space above the glyphs**: the baseline lies the font's descent
  above the line's bottom. Page 61 says how tall a line is and not where in it the glyphs sit.
- **The extra space between paragraphs is not added at the block's edges.** Page 802 calls
  `spaceAbove` spacing before a paragraph's first line, but page 61 — the text-layout chapter — adds
  only between paragraphs and notes that within plain text it makes no difference which attribute
  supplied the value, which edge spacing would contradict. The earlier layout added both at every
  paragraph, edges included; no test held that.
- **`justify`'s last line is the paragraph's**, so a newline-ended line inside a paragraph is spread:
  page 60 says "[a]ll lines are justified except the last one in the paragraph", and a newline ends a
  record, not a paragraph (page 56).
- **A word is broken between `char`s**, not grapheme clusters: no segmentation table is in the
  crate, and the break only happens in a word wider than its whole region.

## What it does not decide

`radix` (with `radixOffset`), tab stops (`tabDefault`, `tabStops`, page 61), hyphenation (page 65),
UAX #9's reordering (page 58) and right-to-left first-line indents, and rich text's per-paragraph
`para`s are declined or out of this slice. Flowed layout is section 4b's next slice.
