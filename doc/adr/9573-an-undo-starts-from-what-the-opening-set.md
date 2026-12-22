# 9573 — An undo starts from what the document's opening set

Session 3180. Status: **accepted**, built in `crates/viewer-core/src/open/edits.rs` (`replay`, `as_it_opens`) and
`crates/pdf-model/src/view/work.rs` (`ViewState::restart_fields_from`). Answers review 3186's M04. Amends ADR 9527.

## Context

ADR 9527 made what a document's scripts set as it opened part of the state the file is said to hold, because the next
opening sets it again. An undo replays the edit log onto fields cleared to nothing, and those values are no entry of the
log. So undoing everything took the scripts' values off the page and left a clean document marked unsaved.

## Decision

The work as the opening left it is kept beside the work the file holds, taken while the log is empty, and a replay
starts from it. Undoing every edit gives back the document as it opened, on the page and in the mark.

A script that runs later is still outside the log, and an undo still takes its values away: replaying them would mean
running the script again.
