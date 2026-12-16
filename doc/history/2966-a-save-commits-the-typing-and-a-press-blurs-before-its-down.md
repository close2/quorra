# 2966 — A save commits the typing, and a press blurs before its down

An audit round, lane 6: queue Q038, review 2375's F05 to F10 (form interaction). All six still held
on main and are fixed; none is answered without a change.

- **F05** (ADR 7935): `Viewer::save` ran Table 200's `/WS` and wrote typing nothing had committed.
  `commit_every_typing` now commits every field the log has filled, the focus kept, before the save
  asks its level and runs `/WS`, and before a print starts. Test `a_save_commits_the_typing_in_progress`
  (the `/CO` total is written as `$5.00`).
- **F06** (ADR 7933, amends ADR 1592 section 2): an undo stops only where `open::steps_at` allows, so
  a field's typing and the commit or Escape that ended it are one step; typing nothing has ended
  keeps one step per keystroke. Test `an_undo_takes_a_committed_typing_whole`; the old test
  `a_commit_survives_the_next_edit_and_an_undo_takes_it_back` now expects the typing to go too.
- **F09** (ADR 7936): Table 197 orders none of `/D`, `/Bl` and `/Fo`. The press now raises `/X`,
  `/Bl` (and its commit), `/D`, `/Fo`, as a stated choice. Test
  `a_press_elsewhere_commits_the_field_before_the_new_widget_s_down`.
- **F07** (ADR 7937): quorra's open list sends `Command::CommitField` after a selection where Table
  233 bit 27 is set. Test `a_selection_commits_at_once_where_commit_on_sel_change_is_set`.
- **F08** (ADR 7938): on a multiple-selection list an arrow moves a cursor (drawn as a ring),
  Space toggles under it, Shift and an arrow adds. Test
  `an_arrow_on_a_multiple_selection_list_keeps_the_selection`.
- **F10** (ADR 7939): `App::leave_field` reads a file-select field's file before a Tab, a press
  elsewhere or a page turn moves the focus, as Enter does. Test
  `a_typed_path_is_read_when_tab_leaves_the_field`.
- `quorra-confined` types only single-line text (ADR 1592 section 4), so F07, F08 and F10 do not
  reach it. Ledger rows §12.6.3, §12.7.4.3, §12.7.5.3, §12.7.5.4: `implemented`, unchanged.
- Re-read whole and stamped: the form walk's stages 2, 3, 6 and its whole walk (2, 3 and 6 each
  gained a sentence), the text walk's stages 2 to 5 and its whole walk, the signature walk's stages
  4, 5 and its whole walk, and the page walk's stage 7. Only the form walk's text changed.

**Gates.** `final.sh` on the final source (stamps equal at start and end): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (2502 passed, 11 skipped; audit-diff: failed 0, expected 0), doc 0, fuzz 0.
conf 100: this paragraph's placeholder, and the form walk's stage 2 naming `typing/aiming.rs`
short of its path; the path was written whole, the stage re-read and stamped, and conformance
alone rerun on both: exit 0.

**Left.** Nothing of Q038. The GTK and Qt hosts' own multiple-selection controls were not read.
