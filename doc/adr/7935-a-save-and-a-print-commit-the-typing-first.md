# 7935 — A save and a print commit the typing in progress first

Session 2966. Status: **accepted and built** (`viewer_core::viewer::editing::commit_every_typing`,
called from `Viewer::save` and `Viewer::print`'s `Printing::Start`; test
`a_save_commits_the_typing_in_progress`). Answers `doc/reviews/2375-form-interaction-audit` F05.

## Context

`Viewer::save` ran Table 200's `/WS` ("before saving the document") and wrote `ViewState`'s edits,
which include typing nothing has committed. The file got the raw keystrokes: Table 199's `/K` in
its commit form, `/V`, the `/CO` calculation and `/F` had not run on them, so a value a validation
would refuse reached the file and a total depending on the field was written stale. The `/WS`
scripts read the uncommitted value. A print drew it without its format. Command::Save is reachable
while a field holds typing (a close prompt, the FFI, a host whose control keeps the keyboard).

## Decision

Before the save asks the reader's level and runs `/WS`, and before a print is asked, every field the
log has filled up to the cursor is committed with the same commit a `/Bl` makes (ADR 1592). Every
filled field is asked, not only the one this crate's focus is on, because a toolkit host's own
control can hold typing where this crate's focus is not (ADR 1592 section 1); a field with nothing
typed commits nothing and logs nothing. **No `/Bl` is raised and the focus does not move**: the
person has not left the widget and goes on typing after the save. A commit that a script refuses
puts the field back and says so, as at a blur, and the save writes what stands.
