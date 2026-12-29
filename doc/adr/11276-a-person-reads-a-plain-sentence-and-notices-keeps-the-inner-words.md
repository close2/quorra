# 11276 — A person reads a plain sentence, and Notices keeps the inner words

Status: accepted, 2026-12-29. Session 3490.
Code: `quorra_notices_keep`, `Library.CheckStillThere`, `MainWindow.Broke`. Test: `tools/check-winui-window.ps1`.

## Context

On a document without page labels the Windows window's list of pages did not open, and the foot of the window said "quorra_window_page_label: there is nothing to answer with (5)". Two things were wrong. `QUORRA_NO_ANSWER` was taken for a failure where it is an ordinary answer, and the words of
a failure inside the program were put before a person, who can do nothing with them.

## Decision

1. **Nothing to answer with is an answer** in every call where the header says it may come: a page without a label is shown by its number, and a question, a password or an attachment that has gone since is no longer there. Every other status is still a failure.
2. **What goes wrong inside the window is said in one plain sentence**: "Something in this window did not work. Notices has the details." Where the cause can be named in a person's words, that is said instead: Windows has no program for a file, or a part of the program is missing.
3. **The name of the function and its status go to the log and to *Notices***, so that whoever is asked for help can read them. `quorra_notices_keep` is how a caller's own words get into that list, which until then held only the library's.

## Not chosen

*Hiding the failure altogether.* Something the person asked for did not happen, and silence would leave them to find that out.

*A sentence of its own for every call.* Most of these cannot fail unless the program is wrong, so the sentences would never be read and could not be checked.

## What it costs

One function of the C interface.
