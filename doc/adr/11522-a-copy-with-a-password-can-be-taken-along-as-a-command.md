# 11522 — A copy with a password can be taken along as a command

Status: accepted, 2026-12-31. Builds ADR [11063](11063-a-password-is-asked-for-and-can-be-changed-or-taken-off.md) point 4's *Copy as a command*. Code: `viewer_host::clean::runner::Cleaner::command_of`, `message_line::Reply::CopyTheCommand`.

## Decision

1. **The button stands in the line that says the copy is written**, for a copy with a password and for one without. There the names of both files are settled, and the command is of a copy that was made: it was opened again before the line came.
2. **The line is `quorra-transform protect` with what was ticked and the two files**, onto the clipboard. The next line shows it, so that a person sees what they paste.
3. **No password is in it, and none can be**: the words are made from what was ticked, and the tool has no word for a password. It asks for each in the terminal, typed unseen and typed twice. A shell keeps every line that is typed in it, and other programs can read
   the words of one that runs.
4. The file named is the one the document was opened from. What was changed since and not saved is in the copy the window made, and not in one the command makes.

## Not chosen

*In the dialogue, before the copy*: the place is not chosen there yet, and the person has typed passwords that the command would not have.
