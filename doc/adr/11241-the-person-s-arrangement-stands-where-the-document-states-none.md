# 11241 — The person's arrangement of pages stands where the document states none

Status: accepted, 2026-12-29. With [11240](11240-what-a-person-chose-is-kept-in-one-small-file.md). Clause: ISO 32000-2 §7.7.2, Table 29 (`/PageLayout`).
Code: `viewer_core::Command::LayoutWhereUnstated`, `crates/viewer-core/src/open.rs`.

## The question

A person who always reads in one continuous column has the layout kept. A document may state its own, and Table 29 gives a default, *SinglePage*, to
one that states none. Which stands?

## Decision

1. **The document's, where it states one**, *SinglePage* by name among them: its producer specified how it opens.
2. **The person's, where it states none.** Table 29's default says what an absent entry means to a reader with no wish of their own; no producer
   asked for anything there.
3. **The core is told once, before the first open** (`Command::LayoutWhereUnstated`), with the reader's other words, and answers `Query::Opening` with
   what it did. So no window decides it again, page one is arranged once rather than twice, and the locked worker gets it as any other command.
4. **A layout chosen in any document is the one kept.** Choosing it over a document's own is still the clearest sign of how a person reads, and it
   disturbs no document that states one.

A window that says "this document asks for the page layout" no longer says it of the person's own.
