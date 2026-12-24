# 9894 — A name tree read in part is not written back

Status: accepted. Session 3251. Review 3201 finding T25. Clauses: ISO 32000-2 §7.7.4, §7.9.6.

## Context

Attaching a file, and taking one off, writes the `/EmbeddedFiles` tree again from the entries read. The walk stops at a
bound on nodes, entries and depth, and nothing said so. A tree past a bound was written back without the files filed
after the cut.

## Decision

**The walk says that it was cut, and a writer refuses.** The edit is refused with the reason; the document is not
written. A reader keeps the entries it has, since showing some is better than showing none.

## Consequences

A document with a tree past the bound cannot be edited here in that respect. The writers in `pdf-transform` and
`pdf-archive-convert` refuse. The viewer's own attach and detach use the same walk and do not ask its flag yet; they
have to.
