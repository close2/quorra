# 9594 — The report names every object it wrote in and every list it carries

Status: accepted. Session 3184. Review 3166 findings A09, A11, A12. No clause: the report is this program's own.

## Context

A decided row said how many places it changed and not where, though a loss's sentence promised that it named each
object. Of the lists a `Conversion` carries, the page a person reads printed some and passed the others over; each
had been added to the JSON alone.

## Decision

**Each decided row lists the objects its rewrite was written in**, sorted, each once, in the text and as `objects` in
the JSON. The rewriter counts the places it takes per object, so the list is what was written and not a second guess.
A row whose rewrite is in the trailer, or only in objects the conversion added, says none.

**The text prints every list.** `render_records` takes the `Conversion` apart without `..`, so a list added later does
not compile until this page says what it does with it. A list is shown to a bound (32 objects, 240 characters a
value) with the count of what is past it, because a report is read by a person and the JSON holds the whole.

**No sentence holds a run of spaces.** A string continued over source lines had kept its indentation in places; one
test reads every sentence the crate prints.

Tests: `the_report_names::` (six), `report::records` (one, over all sixteen lists).
