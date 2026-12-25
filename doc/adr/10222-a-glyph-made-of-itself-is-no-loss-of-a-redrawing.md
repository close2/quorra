# 10222 — A glyph made of itself is no loss of a redrawing

Status: accepted, 2026-12-25. Context: ISO 32000-2 Table 124 and the TrueType reference it names; ISO 19005-2 section 6.2.11.4.1; ADRs 1411, 9901,
10003, 10023. Amends ADR 10003. Code: `crates/pdf-font/src/loading/drawing.rs`, `crates/pdf-archive-convert/src/redrawn.rs`,
`redrawn/written.rs`. Tests: `tests/archive/redrawn.rs`.

## The question

Where a font's program breaks its format and cannot be repaired, the font is redrawn from the outlines the window drew. ADR 10003 counts each
glyph the window could not draw as the loss `unreadable-program`, because the producer's program goes and another reader could have drawn the
glyph from it. `no-data-loss` does not accept that loss, so it refused the document.

One kind of glyph has nothing to lose: a composite one of whose components, at some depth, is the glyph itself. A composite is the sum of its
components, so this one is defined by itself and describes no outline (ADR 1411). A reader that draws something for it draws where it gave up,
not what the program states.

## Decision

`OutlineRefused::states_no_outline` tells this refusal from the others. Such a glyph takes no loss beside `program-redrawn`. It is still
said: the report, its JSON (`without_a_shape`), the file's history and the statement page count such glyphs for each font.

A glyph that is cut short, or that meets a defect of this reader's evaluator, stays the loss it was. Another reader may draw it.

## Not taken

- **`no-data-loss` accepting `unreadable-program`.** It would then also lose glyphs somebody else can draw.
- **Drawing the components that are not the glyph itself.** That is a choice of a depth, which the program does not state, and the window does
  not draw them.
