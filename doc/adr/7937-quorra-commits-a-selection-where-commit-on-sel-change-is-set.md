# 7937 — quorra commits a selection at once where CommitOnSelChange is set

Session 2966. Status: **accepted and built** (`App::chose` and `App::commits_on_selection` in
`crates/viewer-ui/src/bin/quorra/typing/choices.rs`; test
`a_selection_commits_at_once_where_commit_on_sel_change_is_set`). Answers
`doc/reviews/2375-form-interaction-audit` F07.

ISO 32000-2 Table 233 bit 27, `CommitOnSelChange`: "If set, the new value shall be committed as
soon as a selection is made (commonly with the pointing device). In this case, supporting
applications should not wait for the user to exit the field. If clear, the new value is not
committed until the user exits the field." GTK and Qt read the bit; quorra's open list sent
`Edit::SetField` and nothing else, so its `/V`, `/CO` and `/F` waited for a blur.

Every selection the open list makes (a press on a row, an arrow on a single-selection list, Space
or Shift and an arrow on a multiple-selection one, ADR 7938) now goes through one function, which
sends `Command::CommitField` with `Committing::Unstated` after the edit where the field's
`ChoiceControl::commit_on_selection` is set. The focus stays on the field, so a hybrid form's
change-and-exit events are the ones ADR 2707 gives a commit with the focus held. With the bit clear
nothing changes: the focus leaving the field commits it. `quorra-confined` has no choice list (ADR
1592 section 4 gives it single-line text alone), so the bit does not reach it.
