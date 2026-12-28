# 10980 — A page can be read as flowing text

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §14.8. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Reflow puts the text in one column of the window's width, for large letters [A-reading, F-manual]; SumatraPDF opens it as a tab
of its own that can be closed [S-read]; PDFelement has a reading mode with its assistant [W-read]. It goes wrong with tables, formulas and columns
read in the wrong order.

**In ours.** No (`crates/pdf-model/src/view/script_model.rs:1352` says so). The parts are there: structure, text by section, pictures.

## Decision

Yes; it matters most to people who need large letters, for whom a page twice as wide as the window is no page.

1. **View > As text** changes this tab and keeps the place; the same key goes back to the same place.
2. One column, a size and a line distance of one's own, dark or sepia. Headings, lists, tables, pictures and links; a formula or table we cannot
   follow is shown as a picture cut from the page.
3. The page numbers stand in the margin, so that somebody can still be told where.
4. Without tags the first line says that the order is a guess.
5. Finding, marking, copying and reading aloud work; a highlight made here is on the page.

**By system.** GTK and Qt could use their own text widgets; one drawn view would look the same in all and share the marks.

**Beneath the window.** A layout of text on the screen, from §14.8's structure or our order. It writes nothing.

**Scope.** `CLAUDE.md` excludes a layout engine under authoring. This lays out for the eye and composes no page; a clause saying so would remove the
doubt.

**Size.** Five rounds.

**Left to the owner.** The sentence under Scope.

## Not chosen

- Saving the flowing text as a PDF.
- Columns, justified lines, hyphens: a book reader's work.
