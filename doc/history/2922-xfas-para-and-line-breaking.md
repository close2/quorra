# 2922 — XFA's `para` and line breaking: a fixed-width value wraps

2026-12-15, `pdf-viewer-lane7`, branch `round-2922` on `main` `eb65efa39`. ADR 7581; ADRs 7582 to 7588 and
Q2423 are unused.

- **Line breaking** (`xfa_form::layout::text`, pages 56 and 58): a record breaks after a run of white space
  (UAX #14's LB18) at the width the object may not pass — a fixed `w`, a `maxW` (page 278), a caption's
  `reserve` (page 644), less margins, a caption beside it and the paragraph's indents; a word wider than the
  region breaks between characters, a character wider than it extends beyond. A field wraps only where its
  `textEdit` states `multiLine="1"` (page 866; `Container::multi_line` is new). A broken record holding a
  character whose UAX #14 class is not read here is declined by name.
- **`para`**: `justify` and `justifyAll` (pages 59–60, a spread line a `TextRun` a unit; `HAlign::Other` is
  replaced by `Justify`, `JustifyAll`, `Radix`), alignment by units with trailing white space beyond the
  margin (page 59), `textIndent` (58), `lineHeight` as the greater of font and stated (61), the greater of
  `spaceAbove`/`spaceBelow` between paragraphs only (61). `radix` and tabs are declined by name.
- **Changed by page**: the space between paragraphs is no longer added above the first and below the last
  (page 61; no earlier test held it); `a_line_too_wide_for_its_container_is_declined` is replaced by
  `a_word_wider_than_its_line_breaks_between_characters`, since page 58 now breaks that word. No extent of an
  earlier test changed.
- **Tests**: thirteen in `layout/tests.rs`, each naming its page. Calibrated: the spaces summed fails
  `paragraphs_lie_apart_by_the_greater_of_their_spaces`; wrapping every field fails the `multiLine` test.
- **Docs**: ADR 7581 (the choices: LB18 only, a taller line's space above the glyphs, no space at the
  block's edges, `justify`'s last line the paragraph's, breaking between `char`s); `doc/todo/78` §4b.
- **Left**: §4b's flowed layout next; `radix`, tab stops, hyphenation, UAX #9 and the rest of UAX #14.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz added, a public type changed; pdf-model is not
edited, so its `--profile gates` walks are not owed): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9361 run,
9361 passed; audit-diff: 0 failed, 0 expected), fuzz 0, doc 101 (a module comment linked the private `text` module),
conf 100 (this paragraph's placeholder alone). The comment fixed: doc 0 with and without private items, clippy 0
and fmt 0 on `xfa-form`; this paragraph written, then conf rerun on the final source: conf 0.
