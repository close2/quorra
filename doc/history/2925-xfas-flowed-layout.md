# 2925 — XFA's flowed layout: `tb`, `lr-tb` and `rl-tb`

2026-12-15, `pdf-viewer-lane7`, branch `round-2925` on `main` `dab43b942`. ADR 7605; ADRs 7606 to 7612 and
Q2426 are unused.

- **Flow** (`xfa_form::layout`, page 280): a subform's members are laid out as before, then moved into the flow
  as the subform closes — their `x`, `y` and anchor ignored — and the subform's content is what the flow fills.
  `tb` stacks them at the left edge (280); `lr-tb` tiles them into lines as tall as their tallest, a member that
  will not fit the line's remaining width starting the next, one wider than the line on its own (281, Example
  8.7); `rl-tb` mirrors the lines from the right (282). A line ends at a fixed `w` or a `maxW`; an unbounded
  width is one line. A member grown by its data moves the next (284–285, Examples 8.14–8.15).
- **Alignment and nesting**: a member of a `tb` parent aligns by its own `hAlign` (845, Examples 8.10 and 8.13;
  `BoxModel::h_align` is new); flows nest in positioned containers and the reverse; an exclusion group takes its
  parent's flow unless it states a `layout` (268, 280, 714; `BoxModel::layout_stated`); an `area` stays positioned.
- **Declined by name**: tables and rows (327) and an unlisted `layout` (846), as before; a member's `hAlign`
  against a tiled flow (283–284 show it only in figures), `justify`/`justifyAll`/`radix` on a `tb` member, a
  rotated member (286; `BoxModel::rotate` is new), and content past a fixed height or the content area (280's
  split, page 290: pagination's slice), the members still placed.
- **Changed by page**: `a_flowed_subform_is_declined_by_name` is replaced by
  `a_table_and_an_unlisted_layout_are_declined_by_name`, since `tb` is now placed. No extent of an earlier test
  changed.
- **Tests**: nineteen in `layout/tests/flowed.rs`, each naming its page. Calibrated: wrapping on an exact fit
  fails `left_to_right_keeps_a_member_that_exactly_fills_the_line`; not mirroring fails the three `rl-tb` tests.
- **Docs**: ADR 7605 (the choices: a new line below the line's tallest member, where a line ends, an exclusion
  group's stated `layout`, the container's own `hAlign` and not its `para`'s); `doc/todo/78` §4b.
- **Left**: §4b's pagination slice next (splitting, the next content area and page, breaks, `keep`); `hAlign`
  in tiled flows; rotation in either layout.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz added, `BoxModel` gained three public
fields; pdf-model is not edited, so its `--profile gates` walks are not owed), stamps equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (9386 run, 9386 passed; audit-diff: 0 failed, 0 expected), doc 0,
fuzz 0, conf 100 (this paragraph's placeholder alone: 539 of 540 passed). This paragraph written, conf rerun on
the final source: conf 0.
