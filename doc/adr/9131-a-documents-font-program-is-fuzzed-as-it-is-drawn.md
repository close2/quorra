# 9131 — A document's font program is fuzzed as the loader draws it

Session 3116. Status: **accepted, built** (`fuzz/fuzz_targets/font_draw.rs`, its `fuzz/seeds.sh` arm and
`doc/verify.md` line). Review 2492's U16. Clause: ISO 32000-2 §9.9 (Table 124). Context: ADR 4325,
ADR 1439, `CLAUDE.md` principle 3 (fuzzing from the first parser commit).

## The question

The fuzz targets covered the sfnt repairs, the CMap readers, shaping and the font writers. None
loaded a program the way a page does — `LoadedFont::load` choosing a reader by the descriptor's key,
the loader's repairs, §9.6.5's code-to-glyph mapping — and drew a glyph from it, which is where a seac
naming itself or a Private DICT every Font DICT shares does its work. The review asked for that
target and for a deterministic suite planting those shapes. The suite exists: `pdf-font`'s
`tests/hostile_programs.rs`, which the review's groups' fixes added, runs each shape in a child under
a processor-time and a counted memory bound.

## The decision

`font_draw` builds a three-object file around its input — font, descriptor, program — with the first
byte choosing the key and the subtypes: `/FontFile` Type 1, `/FontFile2` TrueType, `/FontFile3` as
`/Type1C`, `/FontFile3` as `/OpenType`. It loads the font, and for each of the 256 one-byte codes asks
the outline, its refusal and its advance; it holds that loading and every answer return, and that the
outlines kept stay within `MAX_OUTLINE_BYTES`. An outline and a refusal are not compared, because a
glyph refused and drawn as `.notdef` answers both (ADR 4027). The seeds are the programs the `sfnt`,
`cff_write` and `type1_write` recipes find, each without its target's request bytes and behind the byte
that selects its key.

## Cost

One target, one recipe arm.
