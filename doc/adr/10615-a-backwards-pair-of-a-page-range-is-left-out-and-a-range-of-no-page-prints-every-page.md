# 10615 — A backwards pair of a page range is left out, and a range of no page prints every page

Status: accepted, 2026-12-27. Extends ADR 9441 to every reader of the entry. Clause: ISO 32000-2 §12.2, Table 147, `/PrintPageRange`. Context: review 3414, C06.
Code: `crates/pdf-model/src/viewer_preferences.rs`, `crates/print-windows/src/job/steps.rs` (`select_plan_pages`).

## The question

Table 147 makes `/PrintPageRange` an array of pairs of pages and says that the first page is 1. It says nothing of a pair whose last
page comes before its first, and nothing of an array that names no page of the file. ADR 9441 chose for the first in the hosts' dialogs.
The reader below them had come to drop the whole array for one such pair, so `[1 3 6 5]` printed every page.

## Decision

Both are choices, and neither is the clause's word.

1. **A backwards pair is left out and the other pairs stay**, now where the entry is read, so every host has the same pages.
2. **Where the document's range names none of its pages, a silent job prints every page and says so.** A range the person asked for that
   names none is still a usage error.

An array with a page below 1 is still read as stating nothing at all: such a producer counted from 0, and then every pair is in doubt.

## What it costs

A document whose only pair is backwards reads as one that states no range. It prints every page, and the report does not say why.
