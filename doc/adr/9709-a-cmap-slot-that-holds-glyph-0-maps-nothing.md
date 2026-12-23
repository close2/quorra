# 9709 — A `cmap` slot that holds glyph 0 maps nothing

Status: accepted. Session 3214. Review 3203 finding F02. Clauses: ISO 32000-2 §9.6.5.4.

## Context

§9.6.5.4 sends a glyph name to the "post" table when the "cmap" subtable does not reach it, and a symbolic font's code
through more than one range. A subtable that has a slot for a character and glyph 0 in it was read as an answer: the code
drew `.notdef`, and the `post` name, the next range and the next subtable were never asked. The TrueType specification
gives glyph 0 to every character a font does not have, so such a slot says what an absent slot says.

## Decision

- **A slot with glyph 0 is remembered and not taken.** The next route of the clause is asked. `Reached` in `truetype.rs` is the
  three answers: nothing, an empty slot, a glyph.
- **A code no route takes to a glyph draws `.notdef` where a slot held 0, and nothing where no slot existed**, as before.
  Only a code that a later route does reach changes.
- **The readings this reader chooses are not asked for a code with an empty slot.** The program has said it has no glyph for
  it. The code as a character of the private-use range would find Liberation Sans's `fi`, U+F001, for code 1.

## Consequences

- A page moves only where a font has an empty slot and another route holds the glyph. Each such code drew `.notdef`.
