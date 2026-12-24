# 9897 — An XPS object of two portions states its opacity once

Status: accepted. Session 3251. Review 3207 finding S01. Clauses: ISO 32000-2 §11.6.2; ECMA-388 section 18.5.

## Context

The XPS writer writes a fill's area and its §10.7.4 marks as two elements, and a stroke's rest and its §8.5.3.2 dots
likewise. Each stated the paint's `Opacity`, so where they cross the opacity applied twice. §11.6.2: "Portions of an
object shall not be composited with one another".

## Decision

**An object written as more than one element, and translucent, stands in a canvas that states the opacity; the elements
inside state none.** ECMA-388 composes a canvas on a surface of its own and then applies its opacity. An opaque object,
and an object of one element, are written as before.

## Consequences

The canvas appears only for the objects that need it, so the size of a page hardly changes.
