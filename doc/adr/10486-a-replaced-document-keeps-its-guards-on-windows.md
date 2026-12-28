# 10486 — A replaced document keeps its access list and its streams on Windows

Status: accepted. Session 3389. Review 3208 finding B13. Extends ADR 4207.

## Context

A commit writes a new file and renames it over the document. On Unix the new file is given what the old one carried, or the write is refused. On
Windows it was given the attributes and nothing else: an access list somebody set was lost, and so was the stream that says a file came from the Internet.

## Decision

1. **The access list and the integrity label are given to the new file before a byte is written**, and read back. The list is stored as it is, inherited
   entries among them. One that does not read back the same refuses the write by name (`Unkept`).
2. **The named streams are copied**, and one that cannot be refuses the write.
3. **Hidden, system, archive, not indexed and encrypted are set when the file is made.** A document that is encrypted and whose replacement is not refuses
   the write.
4. **The calls are in `windows-sandbox`**, because `pdf-vfs` forbids `unsafe`. That crate now says it holds the Windows calls such crates need.

`ReplaceFileW` was the alternative. It carries more, but it is two renames: a reader can meet the moment between them, and a failure can leave
the document under another name.

## What was not run

There is no Windows on the machine this was written on. The code and its test are compiled and linted for Windows, and the test was not run.

## Not carried

The owner, as on Unix. Compression, extended attributes, object identifiers. On macOS, access lists and extended attributes.
