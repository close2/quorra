# 9711 — A Type 1 program's `/Encoding` may be a literal array

Status: accepted. Session 3214. Review 3203 finding F03. Clauses: ISO 32000-2 §9.6.2.1 Table 109, §9.6.5.1.

## Context

A font dictionary with no `/Encoding` uses the program's own. This reader took a program's codes from `dup code /name put`
alone, so a program that writes the array out, `/Encoding [ /.notdef /A ... ] def`, was given no code at all, and every
glyph of it was lost.

## Decision

- **An array of names assigns each name to its place in it**, and `.notdef` assigns nothing.
- **A custom array in neither form keeps the map the program resolved to**, for the codes that reach a glyph other than 0:
  the program states an encoding, and this reader's list of who assigned what is what is missing.

## Consequences

- A page moves where it shows such a font: glyphs appear. The scan runs once, when
  the font loads, and only where the program's encoding is its own.
