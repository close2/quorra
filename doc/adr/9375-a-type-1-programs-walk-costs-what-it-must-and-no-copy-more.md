# 9375 — A Type 1 program's walk costs what it must, and no copy more

Session 3147. Status: **accepted**. Context: `CLAUDE.md` principle 2 and its rule that an
optimisation is justified by a benchmark and explained by a comment; ADR 4027 (the walk that finds
the interpreter's defects first); review 2471 finding M04. Code:
`crates/pdf-font/src/type1_glyphs_given.rs` (`eexec_plain`, `agrees_with_reader`).

## Context

ADR 4027's cost section says page one pays nothing where the walk can find nothing, and that a
glyph holding neither byte 10 nor byte 12 is not walked. Finding M04 read that the charstrings
the walk reads (`Stored::of`) are built before any glyph's bytes can be looked at: a second eexec
decryption of the private section, a scan of its `CharStrings`, and a name-by-name comparison
with `read-fonts`, on the first glyph drawn from every embedded Type 1 font.

## Measurement

Instructions under callgrind, a release build, three whole URW base-35 programs (NimbusRoman
Regular, C059 Bold, NimbusSans Regular; 383 KB together), each parsed and then read for the walk:

| | parse (`Program::parse`) | read for the walk (`Stored::of`) |
|---|---|---|
| before | 12.83 M | 8.14 M |
| after | 12.80 M | 6.54 M |

The reading was 63% of a parse, and is 51%. The finding's reading is right: page one pays it
for every embedded Type 1 font whose glyphs it draws, and an embedded subset pays in proportion
to its size. The launch gate's banded `frame_kinstructions` rows hold bands about 2% wide on
frames of 3 M to 90 M instructions, so a page one with several such fonts can see it.

## Decision

The two copies that were only read once are gone: the comparison with `read-fonts`' names
reads them where they lie instead of copying out a `String` each (1.62 M to 0.43 M), and a
binary eexec section is decrypted from the program's bytes instead of a copy of them.

The rest — decrypting the section and scanning its dictionary — stays on the first glyph
drawn. The byte check cannot come first, because the bytes it checks exist only once the
section is decrypted, and `read-fonts` 0.44 decrypts the same section without exposing the
charstrings. ADR 4027's sentence holds for the walk and not for the reading it needs.

## Reopening

A `read-fonts` release that exposes a Type 1 glyph's charstring removes the second decryption:
`Stored` then reads each glyph's bytes from it, and the byte check runs before anything else.
