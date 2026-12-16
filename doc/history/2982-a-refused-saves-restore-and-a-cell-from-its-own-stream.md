# 2982 — A refused save's restore, and a tiling cell from its own stream

An audit round, lane 6: queue Q041, review 2384's C01, C02 and C03 (content operators) and review
2386's J01 and J02 (Type 3 fonts). All five still held on main; all five are fixed, C02 and J01 as
one mechanism.

- **C01** (ADR 8061): a `q` past `MAX_STATE_DEPTH` saved nothing and its `Q` popped the level
  outside's state. `Machine::refused_saves` counts the refusals open; a refused `q`'s `Q` restores
  nothing (§8.4.2's "former value" is the state the bound declines to hold), so every other `Q`
  stays paired. Tests `a_refused_saves_restore_leaves_the_level_outside_it_in_force`,
  `every_level_outside_a_refusal_restores_its_own_state`.
- **C02, J01** (ADR 8062): `run_cell` clears `uncoloured` and `shape_only_glyph` for a coloured
  (`/PaintType 1`) cell and restores them after: §8.6.8 restricts streams the `d1` description
  invokes, and the cell is invoked by the glyph's colour, which §8.7.3.2 makes the cell's own.
  Tests `a_d1_glyph_painted_with_a_coloured_pattern_shows_the_cells_own_colour` and its image-mask twin.
- **C03** (ADR 8063): `Tiling::starts_from` takes the parent stream's beginning state at the `scn`,
  beside `to_page`, so a pattern selected on a page and painted in a form starts from the page's
  state (§8.7.3.1). Tests `a_cell_painted_in_a_form_starts_from_the_page_that_selected_it`,
  `a_cell_painted_in_a_form_fills_with_the_pages_beginning_colour`.
- **J02** (ADR 8064): a Type 3 font refused for `NoCharProcs` or `NoEncoding` keeps
  `Type3Font::metrics_only` (its `/Widths` through its `/FontMatrix`), so §9.4.4's advance runs
  through `advance_through_a_refused_font` and the refusal is still said. No `/FontMatrix`, or one
  with no inverse, keeps no advance: a stated choice. Tests in `tests/type3_refused_advance.rs`.
- Each new test failed on main's source but the strengthened `every_level_outside_…`, reasoned only.
  Ledger rows §8.4.2, §8.6.8, §8.7.3.1, §8.7.3.2, §9.4.4 `implemented`, unchanged; tests added.

**Gates.** `final.sh` on the final source (stamps equal at start and end), the -p set pdf-model and
every reverse dependency: fmt 0, bins 0, windows 0, nextest 0 (9282 passed, 85 skipped; audit-diff:
failed 0, expected 0), doc 0, corpus 0, raster_golden 0, drawn_while_read 0, fuzz 0. clippy 101 on
an sccache server that shut down mid-build (`futures-core` and three other dependencies failed to
compile); the stage alone rerun on the same stamp: clippy 0. conf 100: this paragraph's placeholder
alone; the paragraph was written and conformance alone rerun on it: exit 0.

Re-read whole and stamped: the page walk's stage 3, the form walk's stage 5 and the glyph walk's
stages 1 and 3 (unchanged); the selection walk's stages 1 and 2 (stage 1 now says a Type 3 font
with no `/CharProcs` or no `/Encoding` is refused to metrics only).

**Left.** A `d1` written inside a coloured cell painting a glyph is still honoured as a glyph's
(`glyph_depth` is kept so the cell's text stays out of the readback); Table 111 confines `d1` to
`/CharProcs`, so it is a malformed cell, and ADR 8062 says so. Nothing else of Q041.
