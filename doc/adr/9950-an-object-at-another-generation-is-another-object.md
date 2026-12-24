# 9950 — An object at another generation is another object

Status: accepted. Session 3268. Found while audit 3266's C07 was fixed. Clauses: ISO 32000-2 §7.3.10, §12.8.2.2.2.

## Context

§7.3.10 identifies an indirect object by its object number and its generation number together. The comparison of two
revisions read numbers alone. An update could define an object again, word for word, at the next generation. Every
reference the signer saw then names nothing and reads as null, and the comparison said the object was restated and
nothing had changed. At any level, certification included, an annotation, a field or a page's content could be made to
vanish so. Likewise `/Annots [6 1 R]` in place of `[6 0 R]` kept its member as far as the comparison saw.

## Decision

1. **A changed object whose generation differs between the two revisions is unclassified.** No level permits it and it
is    never "restated". 2. **The arrays that list pages, fields and annotations are compared by both numbers.** A
member named at another generation    is one lost and one gained.

## Not chosen

Following each reference to see whether anything still names the old generation. An object nothing names is harmless
either way, and a writer that updates incrementally has no reason to raise a generation without freeing the number first
(§7.5.4).

## Consequences

A file that frees a number and uses it again in a later update is reported as changed beyond what can be read. The
signed revision named the first object, so that is true.