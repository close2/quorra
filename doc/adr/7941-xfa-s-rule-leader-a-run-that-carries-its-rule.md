# 7941 — XFA's rule leader: a run that carries its rule

Session 2967. Status: **accepted**. Context: ADR 7869 (tabs at their stops), ADR 7926 (the rule
leader declined), ADR 1660 (the same leader in a field's rich text), ADR 1722 (the leaders' grid).
It reads XFA 3.3 pages 63–65 and moves no ISO 32000-2 ledger row.

## What the clause states

`rule(ruleStyle [ruleThickness])` "[d]raw[s] a rule as specified by the parameters. The rule is
drawn in the current text color" (page 63). `ruleStyle` is `dashed`, `dotted`, `none` ("equivalent
to a leaderPattern of space()") or `solid`, and `double`, `groove` and `ridge` "may be rendered as
solid"; `ruleThickness` is "a relative measurement" (page 64). The processor "does not render
these partial cycles", and "[l]eader text has the same baseline as the text that precedes and
follows it" (page 65). No page states where the rule lies against the baseline, how thick it is
where the stop states no thickness, or how long a dash or a dot is.

## The public addition

The smallest one that states what the template says: a field `rule: Option<LeaderRule>` on
`xfa_form::layout::TextRun`, and the struct `LeaderRule { style, thickness, from_margin }`.

- **From–to and the baseline are the run's own.** The room before the stop becomes one run that
  holds no text, from where the text before the tab ends (`x`) across the room (`advance`), on
  the line's baseline, so pagination, moving a node and the text's order carry it as they carry
  every run. A run was preferred to a list of lines on `Node` for that reason: a node's text is
  already cut by line and paragraph wherever a layout cuts it, and a separate list would need each
  cut taught again.
- **The colour is the run's font's** ("the current text color"), so no field states it twice.
- **`style`** is the reader's existing `RuleStyle`; **`thickness`** is the stated one in points,
  taken against the font's size, or `None`; **`from_margin`** is how far the room starts from the
  margin the stops are measured from, so a host can count whole cycles on the margin's grid as the
  text leaders do (ADR 1722) without a field that a node's move would have to shift.

`TextRun` is built only inside `xfa-form`; no other crate writes one, so the field breaks no user.

## The host (`pdf_model::xfa::generated`)

A run that carries a rule is drawn as filled bars beside the glyphs and decorations, by ADR 1660's
choices for the same leader in a field's rich text, so that one leader looks the same in both:
centred on the baseline; an underline's thickness where none is stated; a dash two thicknesses in
a cycle of four, a dot a square one thickness in a cycle of two; whole cycles only, on the grid
from the margin. The constants are `rich_text::layout`'s, shared rather than copied.

## Fixtures

No census document states a rule leader, and no example in the chapter states one: the tests are
Example 2.17 with its `dots()` replaced by each `rule(…)` the grammar allows (`solid`, `dashed
2pt`, `dotted`, `double`, `none`), in plain and rich text, and the host's bars for `solid 1pt` and
`dashed 1pt`, each expected value derived from the pages named.

## Left

The page-aligned leader (`leaderAlignment` `page`, page 65) stays declined; no census document
states one.
