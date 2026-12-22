# 9592 — Each writer of a page starts from what the last one wrote

Status: accepted. Session 3184. Review 3168 findings R01, R02, R12. Clauses: ISO 32000-2 §7.7.3.2, §7.7.3.3, §7.8.2, §7.8.3. Builds on ADRs 1014, 1123, 2394, 9551.

## Context

One object of the source may be changed by several remedies of one conversion. Three of them replaced an entry with
a value computed from the source, so whatever an earlier remedy had written there was lost, and both were reported
as done:

- The page tree root's `/Kids`, extended by an appended page, was then written again by the repair that drops a kid
  naming nothing. The appended page was in the file and in no page tree.
- Marks relocated onto a page that was also photographed replaced the photograph's `/Contents` with the source's.
- A `/Resources` entry a removal had taken out came back with the relocation's own copy of the resources.

## Decision

**Either an object's entry has one writer, or each writer starts from what the last one wrote.** The page tree's
count and its kids are repaired before the appended pages are added. A relocation is kept as what it *adds* (two
streams and the names they use), and the rewrite puts those around the `/Contents` and into the `/Resources` the
page's dictionary holds by then.

**A relocation closes the content the output keeps, not the source's.** The number of open `q` operators is read
from the content as this conversion writes it, so a `q` balanced in its own stream (ADR 9511) is not closed twice.
That reading is bounded as a page's assembled content is.

**Not taken: a plan that owns every entry of every object.** It would make the rule unbreakable by construction, and
it is a rewrite of a file of nine thousand lines to fix three entries. The order is stated in the code beside the
steps that depend on it.

Tests: `the_last_writer::` (four of its seven).
