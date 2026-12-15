# 2933 — XFA's tables, a paragraph's orphans and widows, and adhesion through a subform set

2026-12-15, `pdf-viewer-lane7`, branch `round-2933` on `main` `49b846314`. ADR 7669; ADRs 7670 to 7676 and
Q2434 are unused.

- **Template**: `BoxModel::col_span` (pages 330, 606, 681, 729, 844; zero and junk noted, read as absent),
  `BoxModel::column_widths` (page 844), `Para::orphans` and `Para::widows` (pages 801, 803).
- **Tables** (`xfa_form::layout::table`, new; pages 327–332): laid out at natural sizes, measured into a
  plan (stated or widest-single-cell column widths, rows as tall as their tallest displayed cell), taken
  back, laid out again with each cell allotted its columns' width and its row's height as a fixed `w` and
  `h`; `colSpan` with `-1` and the cells after it not displayed; `rl-row` from the right; a short row as wide
  as the table; a non-row member unadjusted; nested tables measured once per Form DOM node.
- **Pagination**: a row intact by default (page 291); a table cut between rows and adhering like `tb`; a
  row as a table's overflow leader or trailer laid in the table's columns (page 332, a repeated header).
- **Orphans and widows** (pages 67, 291, 801, 803): a short orphan moves the cut above the paragraph, a
  short widow moves it up a line at a time (page 1193's deferred third line).
- **Adhesion through a subform set** (357–358, Example 9.18): already held — a set has no node — now tested.
- **Fixed**: `lay_members` read a leader's or trailer's instance from the Form DOM only, so ADR 7637's
  instances were laid down empty; it now reads them as `lay_container` does (found by the header test).
- **Bounded**: a table's columns stop at 65 536 (a `colSpan` is the file's to make huge; the reservation
  census found three vectors sized by it); spans are summed by prefix edges, linear in the cells.
- **Changed by page**: `a_table_and_an_unlisted_layout_are_declined_by_name` is now
  `an_unlisted_layout_is_declined_by_name`; a row outside a table is declined by name (page 327).
- **Tests**: fifteen in `layout/tests/tables.rs` (Examples 8.47–8.50, 9.18; pages 291, 329, 331, 332,
  1192–1193; the column bound). Calibrated: the header test failed before the `lay_members` fix; the
  orphans, widows and row-keep tests each assert the unconstrained cut beside the constrained one.
- **Docs**: ADR 7669 (allotment as fixed size; page 331's ill-defined column zero and warned; no splitting
  tolerance taken; a header's `-1` columns the table's; a row's `hAlign` as `tb`); `doc/todo/78` §4b; the
  module comments. Ledger: Annex K's rows `implemented` before and after.
- **Left**: drawing (§4b's next slice); a header row laid by a break takes no table's columns.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz added, public types changed; pdf-model
is not edited, so its `--profile gates` walks are not owed), stamps equal at start and end: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 100 (9473 run, 9472 passed; audit-diff: 1 failed, 0 expected — viewer-gtk's
`a_remote_go_to_opens_the_named_file_through_this_side`, a SIGSEGV after "Failed to initialize GTK" under xvfb,
passing 3 of 3 alone), doc 0, fuzz 0, conf 100 (this paragraph's placeholder alone). This paragraph written, conf
rerun on the final source: conf 0.
