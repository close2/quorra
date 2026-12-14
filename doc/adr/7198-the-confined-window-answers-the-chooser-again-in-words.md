# 7198 — The confined window answers the chooser again in words, and converts nothing

Session 2874. Status: **accepted** and built. Context: ADR 1954 (Shift+A), ADR 1966 (the choice
kept), ADR 1985 (Ctrl+Shift+A, the chooser again), ADR 2001 (it starts on the held choice), ADR 4444
(the confined window converts in `quorra-transform-worker`). Code:
`crates/viewer-ui/src/bin/quorra-confined/archiving.rs` (`archive_key`, `ArchiveKey`,
`CHOOSE_AGAIN_ON_THE_COMMAND_LINE`), `input.rs`. It cites no clause and moves no ledger row.

## Context

`doc/todo/72` section 1 still owed "choosing again in a window that has chosen". Read against the
code, ADRs 1985 and 2001 had built it in `quorra`, `quorra-gtk`, `quorra-qt`, the GTK confined
window (`archive_key(again)`) and the C ABI (`WindowAct::ChooseArchive`). The one window without it
was `quorra-confined`, the winit window over the worker. It draws no chooser at all, so a first
choice there is `--archive`'s (`CHOOSE_ON_THE_COMMAND_LINE`). Its key handler read `"A"` without
asking about Control, so Ctrl+Shift+A, the other windows' "choose again", converted under the held
choice. That is the conversion the person had just asked to change.

## Decision

1. **Control held with Shift+A never converts in `quorra-confined`.** `archive_key(held, again)` is
   a pure function of the held choice and the key, and it says `CHOOSE_AGAIN_ON_THE_COMMAND_LINE`:
   the held choice stays, and another is chosen by starting the window again with `--archive`.
   With nothing held it says the first-choice sentence it already said.
2. **No chooser is drawn there.** A card would be the first chrome this window draws on the
   worker's frames. The window's process parses no document and holds no profile list beyond what
   `viewer_host` reads, so the card is a design of its own. No request has asked for it, and it is
   not built here.

## Consequences

The todo line is replaced by what each window does. Every window's Ctrl+Shift+A now either puts
the chooser up on the held choice or says why it cannot. None converts under the choice being
changed.
