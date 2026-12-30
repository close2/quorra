# 11390 — The wait for signatures is an entry of its document

Status: accepted, 2026-12-30. Follows [11307](11307-notices-has-one-entry-for-each-thing-its-answer-first.md) and [10232](10232-a-signatures-report-is-made-beside-the-document.md). Code: `viewer_host::message_line::kept`, `told`.

## What was wrong

That a document's signatures are still being checked reaches *Notices* twice, once from the status line and once with the report, and the second was left out only where it met the first as the last thing kept. The list is one for the process, and
another thread or another window can say something between the two. Nor did the entry say which document it was about, so that two signed files gave the same sentence twice and nobody could tell them apart, a person or a test.

## Decision

The entry is the document's: it carries the document's name as every entry of a report does, and it takes the place of the sentence the status line left, wherever in the list that stands. There is one for each document. A later check of the same
document makes it the newest again and does not count it.

`Kept::keep_whole` does the replacing, as it did for a line above the page and its longer word; what the terminal was given of the entry's own sentence is now a third thing it replaces.

## What it costs

A sentence the terminal was given word for word before an entry with that sentence stands once in the list and not twice.
