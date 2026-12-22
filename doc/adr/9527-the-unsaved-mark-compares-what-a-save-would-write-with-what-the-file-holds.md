# 9527 — The unsaved mark compares what a save would write with what the file holds

Session 3175. Status: **accepted**, built in `crates/pdf-model/src/view/work.rs` (`Work`, `ViewState::work`,
`mark_written`, `unsaved`), `crates/viewer-core/src/open/edits.rs` (`mark_moved`, `as_it_opens`, `handing`, `written`)
and `crates/viewer-core/src/viewer/{editing,scripts}.rs` (`say_the_mark`, `say_unsaved_marks`). Answers review 3170's
C02 and C10. Amends ADR 1626 (its `this.dirty` and the host's mark are one comparison now) and ADR 8415 (whose
`Command::Written` stays, and names the work of the bytes instead of a position).

## Context

The mark was `cursor != saved_at`, two positions in the edit log. A new edit after an undo truncates the log and takes
the undone entry's position, so after a save, an undo and a different edit the document called itself saved, and closing
it lost the edit without a question. The position also could not see what is outside the log: the field values an import
states and a form reset by an action, which a save writes (ADRs 1661, 1796).

## Decision

ISO 32000-2 §7.5.6's update is a function of the document, which never changes, and of some entries of the view state.
`Work` is a copy of those entries. The work a save's bytes were made of is kept beside them, `Command::Written` makes
it the work the file holds, and the mark is whether the state's own differs. Nothing has to be told that the log was
cut, and no position is held at all.

- `ViewState::work` takes the state apart by naming every entry, so an entry added to it does not compile until
  somebody decides whether a save writes it. Appended pages, moves and deletions had been left out of `this.dirty`.
- The mark is said where an edit is made, before the edit's consequences, and again after every command for what changed
  elsewhere: an action, a script, a timer.
- **A document's own opening is not work.** What its scripts set in the open sequence becomes the state at opening,
  because the next opening sets it again and no person did it. A script that runs later moves the mark: a save would
  write what it set. That includes Table 200's `/DS`, which runs after the bytes are made.
- The mark is the named document's. `quorra` and the two toolkit windows wrote it on whichever document was in front.

## Rejected

- *Holding `saved_at` as an option, emptied when the log is cut below it* (the finding's own proposal): right for the
  log, and it needs a second flag for each change outside it, which is the site somebody forgets.
- *Comparing the bytes two saves would write*: exact, and a save for every question.

## Consequences

- Putting the same edit back after an undo is saved again, and a commit that changes no value is no longer unsaved work.
- A reset on a form already at its defaults marks the document, though the save writes nothing for it. That is the safe
  direction.
- The comparison is made after every command and costs in proportion to the work in the state, not to the document.
