# 3181 — In rich text the innermost value applies

2026-12-22, `pdf-viewer-lane7`, branch `round-3181` on `round-3177` `8ee99f374`. ADRs 9575 to 9580 (9581, 9582
unused); no question. Lane 7, XFA: review 3173's group G2, the second half of review 3169's X15, its X16, and its
group G4. Each finding had a test red on the old source first.

- **S03** (ADR 9575): inherited lists of tab stops and font families are shared and bounded; `xfa-tab-count`, a
  sibling found beside them, is bounded too.
- **X15, S10** (ADR 9576): nested margins do not add, the innermost applies (page 1214), and what the markup states,
  a zero included, stands in the `para`'s place (page 45); a `body` in an `html` frames the text. A sibling: Example
  27.14's `text-valign` on a `p`.
- **S09, S18, S19** (ADR 9577): an empty item keeps its tag; end tags that name another element are noted; a prefix
  is the namespace it is bound to.
- **X16** (ADR 9578): a rich paragraph's `orphans`, `widows` and `page-break-inside` govern its split; a page break
  before or after it is declined by name.
- **X13** (ADR 9579): a font's underline, line through and overline are drawn, across a spread line's blanks too.
- **X14** (ADR 9580): a template is read in the views its configuration lists, by page 69's steps; page 70's table
  contradicts itself.
- **3186-M03**, a regression of round 3177 (`layout/text.rs`): a line ends at a soft hyphen that fits though the next
  letter, wider than the mark, does not.
- **`xfa_bug1721600`**: the command round 3177 gained is the mark of the group `Sex`'s first button. The data gives
  the group `M`, that button's on value, and page 196 has the group's value decide it.
- **Census** (`xfa_page_one_census`): 28 of 53 fetched and 4 of 7 held generated whole, line for line the same before
  and after. With every command compared, ten fetched documents move and no held one: the font lines of X13 appear in
  `xfa_bug1717668_3`, `xfa_bug1718521_2`, `xfa_bug1720888` and `xfa_dhl_shipment`; a `text-decoration:none` clears an
  inherited underline in `xfa_bug1717668_4` and a link's in `xfa_bug1718521_3`, whose stated zero indent also
  replaces its `para`'s; `xfa_bug1998843`'s margins replace its `para`'s; a `p`'s `text-valign` places the text of
  `xfa_hsbc_closure`, `xfa_issue13213` and `xfa_issue13556`. Four of the ten are shown generated: `xfa_bug1998843`,
  `xfa_hsbc_closure`, `xfa_issue13213`, `xfa_issue13556`. No document lists a view.
- **Left.** `page-break-before` and `page-break-after` inside one object's text; a subform set's break; review 3169's
  G2 (merge).

**Gates.** `final.sh` over `xfa-form`, `pdf-model` and every reverse dependency (33 packages), on `round-3177`
`8ee99f374`, not on `main`'s tip, which that unlanded commit parts it from; the stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (10290 of 10290), rustdoc 0, conformance without `records` 0 (566 of
566), fuzz 0. `pdf-model`'s `corpus`, `raster_golden` and `drawn_while_read` with their ignored walks: 0 the second
time; the first, 101, was `corpus`'s 30 s clock on one document at a load of 150. Then `records` alone: exit 0.
