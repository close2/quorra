# 9895 — A file written over another keeps that file's mode

Status: accepted. Session 3251. Review 3201 finding T28. Clauses: none; ISO 32000-2 states nothing about a file system.

## Context

The command line writes a hidden file beside the output and renames it over the name. The hidden file was created with
the process's default mode, so a document its owner kept at 0600 came back readable by everybody.

## Decision

**Where the name holds a file, the hidden file is created for its owner alone, and takes the group and the mode of that
file before the rename.** Where the group cannot be given, the group's bits are cut to what everybody gets, since they
would name another group. A name that held nothing gets the process's default, as before.

## Consequences

Between creation and rename the content is never open to more than the file it replaces. Access lists and extended
attributes are not carried; a rename never carried them.
