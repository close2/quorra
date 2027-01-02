# 11658 — What can be done with a written file stands in the line that says so

Status: accepted and built in GTK, Qt and `quorra`'s own window. Session 3555. Carries out ADR 11130, point 3.
Clauses: none.

## Context

Every command that writes a file ended in a sentence of its own with a button of its own: *Open the Copy*, *Open the New File*, or none.

## Decision

**One ending for all of them**, `viewer_host::errand::ending`: *Written: letter-small.pdf, 1.2 MB (was 14 MB).* and *Open · Show in Folder · Send… · Next…*. A copy whose sentence says something only it can say (what was taken out, that it opens only with the password) keeps its sentence and gets the same
four. The line stays until it is closed. The open document stays what it was.

**What a system cannot do is not there.** *Show in Folder* asks the file manager over the session bus and falls back on opening the folder; *Send…* is `xdg-email` with the file attached. Each is looked for once, when the line is made, and nothing is started to find out. Where a program
cannot be started the line says so, and where one ended with an error the notices do.

***Next…* is a list of the errands that make sense with this file.** One that was just done is not offered with its own result. Three cases have a shorter list or none:

- **An archive file has none.** Each of the three would write a file that is an archive file no longer.
- **A copy locked with a password** has only *Make Smaller…*, which asks for the password.
- **A copy for certain people** has none, because this program holds no key to open it with.

**From a document's window the next errand begins in a window of its own**, started beside this one, since the open file stays what it was. From the window without a document it is done there.

## Not chosen

- *A share sheet of this program's own on Linux*: `xdg-email` is the desktop's own way to the mail program.
- *Keep These Steps…*: it writes a task of ADR 11050, and those are not there yet.
