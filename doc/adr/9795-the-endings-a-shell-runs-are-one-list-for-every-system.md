# 9795 — The endings a shell runs are one list for every system

Status: accepted. Session 3230. Review 3226 finding J08. Extends ADR 2171. Code:
`crates/viewer-host/src/policy/launched.rs`.

## Context

ADR 2171 hands a launched document to this machine's handler at the reader's level and never a program. Its
fifteen endings were those of the systems this program was then built for. The C interface's window and the
Windows application hand the same path to a Windows shell, which runs many more.

## Decision

1. **The list is the union over the systems**, thirty-seven endings, and is not chosen by target. A file
   named so is no document anywhere, and a library cannot know which shell its host calls.
2. **A shortcut is on it** (`lnk`, `url`, `scf`): opening one starts what it names.
3. **Trailing full stops and blanks are no part of an ending**, because Windows opens `a.exe.` as `a.exe`.

A document format that can carry macros is not on the list: the program that opens it asks about them.

## What this costs

It is a list, and a system can add an ending tomorrow. The level still stands in front of it: *ask* is the
default, and the question shows the path. A `.js` or `.reg` file somebody wants to read is opened by hand.

## Tests

`what_follows_an_ending_does_not_hide_it`, `the_endings_are_in_order_and_named_once`, and the list each
Windows ending is asked of in `crates/viewer-host/tests/every_question_escapes.rs`.
