# 10223 — A glyph nothing reads is said, whatever its code reads as

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.10.2 and §9.6.4; ADRs 0520, 2586, 10023; finding 3296-C11. Code:
`crates/pdf-model/src/content/text/show.rs`, `crates/pdf-font/src/loading/drawing.rs`. Tests:
`crates/pdf-model/tests/unreadable_glyphs_are_said.rs`.

## The question

A code that draws nothing and reads back as a space is taken for a space, which is meant to draw nothing. A code inside a Type 3 glyph
description reads back as nothing at all, and is passed over for that. Both hid a glyph whose description the program holds and this reader
cannot read. A `ToUnicode` map that answers every code with a space is a fault real files have, and then a page of missing letters was
reported as whole.

## Decision

The refusal is asked for before the readback decides. A font answers first whether it has refused any glyph, which is one load, so that a page
of text whose glyphs all draw pays nothing for each of its spaces. A glyph the program describes as empty is still the program's answer.
