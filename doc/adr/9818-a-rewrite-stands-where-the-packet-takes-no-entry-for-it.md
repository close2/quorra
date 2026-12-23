# ADR 9818 — A rewrite stands where the packet takes no entry for it, and the report says so

Status: accepted, 2026-12-23. Narrows ADR 9278 for five rewrites; amends ADR 8677's condition and ADR 1964's.
**Narrowed by ADR 9854**: an empty History takes the entry now, so this stands only for one that says something in no sequence.

## The problem

A conversion names its rewrites in the file's own `xmpMM:History`. Some packets take no entry: one whose History is
an empty element, or stated twice. ADR 9278 withdraws the rewrite then, and the document is refused. Its holder has no
archive at all, because the archive would have said one thing less about itself.

## The decision

1. **These rewrites are made all the same**: a language tag kept without the bytes that stand for no character (ADR
   9814), a damaged font program no page shows (ADR 9815), a destination profile moved or replaced (ADR 9816), a
   transfer function whose record the archive holds as a file (ADR 9431), and an annotation at the loss
   `hidden-on-hover` (ADR 8677).
2. **The report names each one the history does not**, in `absent_from_the_history` and in words. The entry is not
   replaced by silence: the losses are named as they are anywhere, and the status is 3.
3. **`hidden-on-screen` keeps its own answer** (ADR 9848). There the entry says that the archive shows what the window
   did not, so without it the annotation goes. An annotation hidden only under the pointer was drawn at rest; it stays
   where it was drawn, and what is lost is a flag.

## What was weighed

- **A fresh packet** would hold the entry and cost the producer's metadata, which no failed requirement asks for.
- **Writing into the empty History** keeps everything and is the better answer for every rewrite that names itself.
  `xmp::record` adds to a sequence it finds and makes one where there is none; it does neither for these three shapes.
  It is not built here, because it changes the writer every conversion goes through.
- **The other conditions of ADR 9278** stay. Each is a rewrite whose entry was made its condition by its own decision,
  and the writer above would answer them all at once.
