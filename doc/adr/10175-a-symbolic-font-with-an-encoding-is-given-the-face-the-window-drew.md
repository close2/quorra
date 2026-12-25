# 10175 — A symbolic font with an encoding is given the face the window drew

> **Amended by ADR 10221**: a machine's face that cannot be given its cmap gives way to the shipped one.

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.6.5.4; ISO 19005-2 section 6.2.11.6; ADRs 2744, 6685, 10018 and 10103. Code:
`crates/pdf-archive-convert/src/fonts.rs` (`owed_route`), `fonts/truetype_cmap.rs` (`codes_drawn`, `restate_one`). Tests:
`tests/archive_held_face_corpus.rs`, `a_symbolic_font_with_an_encoding_is_given_the_face_the_window_drew`;
`tests/archive_machine_face_renamed.rs`, `a_machines_face_given_a_cmap_for_a_symbolic_font_names_no_face`.

## The question

A `TrueType` font may state the Symbolic flag and an `/Encoding` beside it. While no program is embedded, the window reads the
code by the encoding's name in the face of the machine. Once that face is embedded, §9.6.5.4 reads the code through the face's own
`cmap`, and code 233 is another letter there. The font was refused the face, and a profile that accepts no loss refused the file.
The same file was written on a machine without the face: the shipped face has had its `cmap` written for the codes since ADR 6685.

The walk over the held faces found it on its first run, in five fonts of three files.

## Decision

**The machine's face takes the same route as the shipped one.** Where the read-back reaches another glyph, the font is owed a
`cmap` that sends each code to the glyph the window drew. The table it is written from is the window's own: the machine's face, and
the glyphs the window reached in it. The font is written only if that `cmap` is prepared, and it is read back glyph by glyph.

**A face whose `cmap` is written is a modified copy**, at its own widths too. It keeps none of the names its licence may reserve
(ADR 10018). This holds for a shipped face, whose reserved name goes, as for a machine's.

## What it costs

A font that a resource dictionary states directly has no object to write the `cmap` for. It is refused the face, as before.
