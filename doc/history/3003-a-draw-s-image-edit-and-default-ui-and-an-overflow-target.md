# 3003 — A draw's image edit widget and default UI, and an overflow target by an XML ID

2026-12-17, `pdf-viewer-lane7`, branch `round-3003` on `main` `b7d005b60`. ADRs 8229 and 8230;
ADRs 8231 to 8236 and Q2504 are unused.

- **The tally.** Round 2999's 764 page-877 declines held two widgets only: `imageEdit` (403) and
  `defaultUi` (365); no draw's `checkButton`, `choiceList`, `button`, `signature` or `passwordEdit`.
- **`imageEdit`** (pages 54, 491, 753, 877; ADR 8229): a draw "merely" presents its content through
  its `ui`, as a non-interactive field does; its image is drawn inside the widget's margin and
  border, as an `imageEdit` field's is. A value that is no image is declined by name (page 491).
- **`defaultUi`** (pages 490–491, 673, 877; ADR 8229): the widget is chosen by the value's element
  through page 490's table — `text` a `textEdit`, the numbers a `numericEdit`, the dates and times a
  `dateTimeEdit`, `image` an `imageEdit`; a `defaultUi` holds no border or margin, so it frames
  nothing. Declined by name: a figure or rich text, which the table pairs with no widget and page
  877 leaves to the application (drawn as itself, as before), and a `boolean`, whose check box a
  draw holds no `items` to give an on value (page 759). `doc/md/XFA-3_3.md` lost the table's rows
  after page 490's break; the PDF holds them.
- **The look.** A throwaway example (deleted before the gates) drew a page of an `imageEdit` draw
  with a blue border and a 6-point margin, `defaultUi` draws of text, an integer, an image and a
  line: the image lies inside the margin, the others unframed, the line drawn.
- **Overflow target** (pages 366–367 and 791, ADR 8230): a target named by `#` and an XML ID is the
  next layout container — the named content area later on the page, else a new page of its page
  area — for the innermost subform the cut crosses that states one; one naming nothing is warned
  of. A `pageArea` keep reads the target's page. Test: Example 9.28. Every one of the census's 68
  targets is a SOM expression (`Page1`, `MasterPage1.MainContentArea`), still declined by name.
- **Census** (linked and corpus): page 877's decline 692 + 73 → 0; `defaultUi`'s figure or rich
  text 302 + 61; page 791's decline 68, reworded.
- Left: SOM-named break targets, leaders and overflow targets — a SOM evaluator in layout needs the
  Form DOM and the page set's instances as a SOM tree, resolved at the moment of the cut; the
  tiled-flow direction (a reading for the owner); issue13597's ✃.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, since
`template::Paging` changed a field's type; pdf-model's walks; the census), one run on the final
source, the stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9732 of 9732;
audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0, raster_golden 0,
drawn_while_read 0, audit_diff 0, census 0. conf's one failure was this paragraph's placeholder.
This paragraph written, conformance rerun alone: conf 0 (559 of 559).
