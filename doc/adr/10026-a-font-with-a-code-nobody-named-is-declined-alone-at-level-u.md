# 10026 — A font with a code nobody named is declined alone at Level U

> **Amended by ADR 10021**: under a profile that accepts `unknown-character` such a font is written, its unnamed codes as U+FFFD.
>
> **Amended by ADR 10098**: a placeholder leaves the code to the file's next source before it leaves it out of the map.

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/redrawn.rs` (`draw_each`) and
`redrawn/written.rs` (`characters_of`).
Context: ISO 19005-2 section 6.2.11.7.2; ADRs 2294, 8485, 9901, 10001, 10005.

## The question

ADR 10001 writes no character the file does not state. ISO 19005-2 section 6.2.11.7.2 asks one of every
code shown, at Level U and A. A redrawn font with one code nobody named therefore fails there. Two
things were wrong with how that came out:

1. **The font was redrawn all the same**, with every other font asked about, and the first conversion
   tried with all of them failed. The document lost the redrawing of the fonts that do name their codes,
   and the report gave a requirement and not the font.
2. **A placeholder counted as a character.** Where a producer's `/ToUnicode` sends a code to U+0000,
   U+FEFF or U+FFFE, the value was copied, and both parts refuse it as a value. A part 4 document, which
   may leave any code unmapped, was refused for a character nobody meant.

## Decision

1. At a target that asks a character of every code, a font that states none for one of them is not
   redrawn, and `not_redrawn` names it with that reason. The other fonts go on.
2. A placeholder is no character: the code has no entry in the `/ToUnicode` written, as ADR 2294 has it
   where the producer's own map is restated.

## What the document then does

The rest of its answer stands. If the font was asked about only because a list of findings was cut
short, the document can convert. If its own fault stops the document, the document is refused at Level U
and A, where no page is kept as a picture either. Level B and part 4 convert it.

Refusing is the worst outcome for the person holding the file, and Level U admits more than this
converter offers. `doc/todo/72` section 4 states the mitigations. They concern every font with such a
code, redrawn or not, so they are a remedy of their own and not a step of the redrawing.
