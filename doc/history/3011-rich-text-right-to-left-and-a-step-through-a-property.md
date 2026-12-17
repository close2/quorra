# 3011 — Rich text right to left, and a step through a property

2026-12-17, `pdf-viewer-lane7`, branch `round-3011` on `main` `6dba7b484`. ADRs 8293 and 8294; ADRs
8295 to 8300 and Q2512 are unused.

- **Right-to-left rich text** (XFA 3.3 pages 56–60, 153, 281–282, 1215–1219; UAX #9; ADR 8293). The
  object's locale (a draw's own, now read, else its container's, else the prevailing one) sets the
  paragraph level; which locales flow right to left is a choice (script subtag, else CLDR's
  right-to-left languages with `iw`/`ji`). A `p` is resolved whole by `unicode-bidi` (ADR 1413's
  crate, newly a dependency of `xfa-form`, `doc/stack.md` updated), rule L1 per line, rule L2 over
  the line's runs; a right-to-left line starts at the right margin, its first-line indent there, an
  unstated alignment right (page 282), `justify`'s last line right (page 60), spread lines' blank
  regions reordered with their white space. Lists mirror (page 1219), the tag ordered by UAX #9.
  `TextRun::right_to_left` tells the host; `pdf-model` draws such a run last character first,
  mirrored by `pdf_font::shaping::mirrored` (rule L4). A line holding a tab in such a paragraph is
  declined by name and set as before.
- **A step through a property** (pages 97–103, 360; ADR 8294): a property followed by `parent` is
  the node holding it (`$.border.parent`, `occur.parent`), in all four walks; anything else under a
  property stays `Construct::Property`.
- **Tests**: page 57's paragraph (a Latin phrase in a Hebrew one, stated `left`), a Hebrew phrase in
  a left-to-right paragraph, a draw's inherited and own locale, page 60's right-to-left `justify`,
  page 1219's list, the tab decline; L1 and L2 units; the property steps and their declines. **The
  look** (throwaway `xfa_look` example, deleted before the gates): Latin text forced right to left
  by U+202E, since the stand-in face has no Hebrew code — right-aligned lines, the first word
  rightmost, mirrored parentheses, "123" kept in order, justify spread with its last line right,
  list tags right of their content, a forced phrase reversed inside an English paragraph.
- **Census** (linked; corpus): 970 and 96 lines before and after, byte-identical. The only linked
  document naming a right-to-left locale, `xfa_issue13611`, states `ar_SA`/`fa_IR` on two rich-text draws of a designer stylesheet subform,
  not on page one, whose drawing is unchanged.
- Left: Arabic joining in `pdf-model`'s XFA conversion (a face's `GSUB` is not read there); plain
  text right to left; a right-to-left line holding a tab; the tiled-flow direction (the owner's).
  Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, for three public
structs' new fields; pdf-model's walks; the census), one run: fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (9762 of 9762; audit-diff: 0 failed, 0 expected), doc 0, conf 0, fuzz 0, corpus 0,
raster_golden 0, drawn_while_read 0, audit_diff 0, census 0 (byte-identical to the census above). The
stamps differ by `fuzz/Cargo.lock` alone, which the fuzz stage's `cargo check` wrote (`xfa-form` now
depends on `unicode-bidi`) and which belongs to the change. This paragraph was restated from the run
afterwards, and conformance alone rerun on it: conf 0 (559 of 559).
