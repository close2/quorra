# 3169 — XFA's data merge, layout and text, against XFA 3.3

Round 3169, read-only, on main at `a7599dc94`, worked in the worktree `pdf-viewer-audit3169`. It
audited what `crates/xfa-form` and `pdf-model`'s `xfa/generated` gained since 2026-12-04 against XFA
3.3, cited by printed page. The findings are in
[`findings.json`](3169-xfa-merge-layout-and-text-audit/findings.json): 20, of them 2 high, 15 medium
and 3 low. Nothing was fixed and no `cargo` command ran, so each is a reading of code and clause; the
tests named in the findings are what would show them.

**Reach.** The generated page is wired into no product: `generated::page_one` is called by examples
and tests. The layout findings are therefore owed before `doc/todo/78`'s next slice wires the switch.
The merge is on a product path today (X04, X07, X08, X09).

## The findings, by what they cost

**A template that does not end.** X01 (high): an overflow whose target is too small for its object,
and a nested page set of boilerplate only, each lay pages for ever. X02: page and leader occurrence
counts of four thousand million are walked before a budget is asked. X03, X04 and X05: pagination and
tables, the merge's lookups over the data nodes it makes, and line breaking each do more than linear
work under budgets that count nodes.

**Radio buttons.** X06 (high): a group bound in the short format, the ordinary shape of such data,
draws every button off, and the switch would call the page whole. X07: the long format does not bind
for Example 4.61's own data, though a test, an ADR and the todo say it does.

**Values.** X08: the bind picture is used to write data and never to read it. X09: a page-background
field with an explicit data reference is never bound. X11: a date or number with no format picture is
drawn canonically, where Rule 4 (page 165) gives it the locale's default. X18: null and zero pictures
miss an absent value and `0.00`.

**Things dropped without a word.** X12 (a subform set's bookend and overflow), X13 (the font's
underline, line through and overline), X14 (`relevant`, where the configuration names a view), X16
(rich text's orphans, widows and page breaks).

**Order and place.** X10 (an unordered set laid out in template order), X15 (list margins added, and a
first-line indent on list items), X17 (a rich-text draw that never splits), X19 (no back page after a
duplex form's last front), X20 (an exclusion group in a table's row declined as a row outside a table).

## What held

- **The merge's order**: direct, ancestor, then sibling; `dataRef` creation; records and `range`;
  re-normalisation (pages 203–210); setProperty's and bindItems' grammar, each decline said.
- **Pagination**: ordered page sets, nested and at their maximums; qualified ones by position and
  parity; `only` tried before `last`; keep and adhesion past a content area (page 312); start breaks.
- **Tables**: column widths, `colSpan`, `-1` columns and right-to-left rows.
- **Text**: UAX #14's rules in the order the code states them; tab stops, leaders and their page
  alignment; justification; UAX #9's rules L1 and L2; turns.
- **Pictures**: every symbol of pages 1152–1183 not read is named; output refuses rather than drops a
  digit (ADR 2434), and the code writes Examples 26.25 to 26.27 as printed.
- **Prototypes**: loops, chains and copies are bounded, and matching follows pages 229–232.
- **A computed value with no script run** shows the data's or the template's value. That is
  `doc/todo/78` section 5's decision, with the window saying the scripts did not run; only a script
  setting a presence holds the page back (`doc/questions/A2569`).

## Looked at and not filed

- Margins of a rich text's body, paragraph and `para` that add, a stated zero not told from none, and
  the first family name alone taken: ADR 7798 states each as a choice. X15 asks for the first to be
  re-read; page 1201's family list as a search path is a reason to re-read the third.
- What `doc/todo/78` declares unbuilt, what round 3163 is changing (the sibling-match label, data
  with no data group, inherited presence, match templates), and the open 2318, 2374 and 2489 items.

## What was read

Whole, without their tests: `merge.rs`, `merge/renormalise.rs`, `merge/properties.rs`, `layout.rs`,
`layout/{paginate,table,leaders,tabs,text,turn,page_aligned,direction}.rs`, `picture.rs`,
`picture/format.rs`, `locale.rs`, `template/prototype.rs`, `template/drawing/widget.rs`, and `pdf-model`'s
`generated/{switch,drawing/check}.rs`.

In part: `layout/rich.rs` (nearly all), `rich_text/markup.rs` (to the list-tag
tables), `rich_text/style.rs` (480–900), `datasets.rs` (1–1336), `config.rs` (all but its last
accessors), `template.rs` (130–760 and 860–1640), `template/geometry.rs` (40–830 in the main),
`template/drawing.rs` (nearly all),
`template/pagination.rs` (100–332), `canonical.rs` (320–362), `generated.rs` (to the signature walk),
`generated/drawing.rs` (to the corner paths), `generated/scripted.rs` (its documentation and
`presence_scripts`, not the script reader below it), `form_fonts.rs` (to `pairs`).

Not read: `layout/text/classes.rs` (a table), `layout/barcode.rs`, `template/som.rs`,
`som/properties.rs`, `prototype/by_som.rs`,
`template/event.rs`, `xml.rs`, `xml/tokens.rs`, `generated/drawing/{picture,barcode}.rs`, and
`xfa/{bmp,gif,tiff}.rs`. FormCalc and the barcode symbologies were not compared with review 2480.

Of the specification: pages 36–69, 152–213, 264–333 and 333–367 in the main, 1150–1223, and single
pages of the template and configuration references. No subagent was used.

## Fix groups, in order

1. **G1-pagination-bounds** (X01, X02, X03, X17, X19): `layout/paginate.rs`, `layout/leaders.rs`,
   `layout/table.rs`. Before the switch is wired.
2. **G3-layout-content** (X06, X10, X11, X12, X18, X20): `layout.rs`, `picture/format.rs`. X12 also touches
   `layout/paginate.rs`, so after G1.
3. **G2-merge-binding** (X04, X07, X08, X09): `merge.rs`, `merge/properties.rs`, `datasets.rs`. After
   round 3163, which is changing the same files.
4. **G4-template-reading** (X13, X14): `template.rs`, `template/geometry.rs`, `config.rs`. X13 needs a
   line in `layout.rs`, so after G3.
5. **G5-text** (X05, X15, X16): `layout/text.rs`, `layout/rich.rs`, `rich_text/markup.rs`,
   `rich_text/style.rs`.
