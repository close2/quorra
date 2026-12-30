# 11387 — A place is shown as a person writes it

Status: accepted, 2026-12-30. Code: `viewer_host::place`.

## What was wrong

On Windows the system answers the full path of a file in its long form, `\\?\C:\Letters\May.pdf` or `\\?\UNC\server\share\May.pdf`. The program opens and compares files by that form, and it stood in what a person read: where a file was
saved, where a conversion went, which file is open already, what was left unsaved. No person writes a path so, and the file manager refuses some of them.

## Decision

`viewer_host::place::shown` is what a sentence, a label or a list says of a path: the drive's form or the share's, without the prefix. It is for reading only. What is opened, compared, kept in a file of this program or handed to another
one stays the path the system gave.

A path whose rest is no drive and no share, a volume by its number for instance, is shown as it is, because without the prefix it names nothing.

It is compiled and tested on every system, and changes nothing where no path begins that way. The places it is used are those whose path went through `canonicalize`; an argument somebody typed is shown as typed.
