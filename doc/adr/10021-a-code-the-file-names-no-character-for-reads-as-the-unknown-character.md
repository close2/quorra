# 10021 — A code the file names no character for reads as the unknown character

> **Amended by ADRs 10098 and 10100**: a placeholder in one source does not hide what another states, and a map this reader cut is not called the file's silence.
>
> **Amended by ADR 10219**: a replacement text under a picture loses only the characters no map may state.
> **Amended by ADR 10626**: a code whose character is only counted on to is given that character, not U+FFFD, in every shipped profile but `refuse-any-loss`.

Status: accepted, 2026-12-24. Context: ISO 19005-2 sections 6.2.11.7.2 and 6.2.11.7.3, ISO 19005-4 section 6.2.10.7;
ISO 32000-2 §9.10.2 and §9.10.3; `doc/todo/72` section 4 item 7. Amends ADRs 8485, 9981 and 10026. Code:
`crates/pdf-archive-convert/src/to_unicode/unknown.rs`, `to_unicode/by_code.rs`, `fonts/photographed/text_layer.rs`. Tests:
`tests/archive.rs`, `tests/archive/the_picture_is_always_had.rs`.

## The question

Levels U and A of part 2 ask that every code shown map to a character. Some files show codes and state nowhere what they
mean: a font whose glyphs are named `g12`, a composite font's bare CIDs. No character can be derived, and the whole document was
refused for it, though its pages were drawn and all its other text was good.

What does part 2 ask of the value? That there be one, and that it be none of U+0000, U+FEFF and U+FFFE. U+FFFD is the
character Unicode defines for a character that is unknown, and it is none of those three.

## Decision

**A shown code the file states no character for is mapped to U+FFFD, at a loss of its own, `unknown-character`.** The
requirement is met. What it is there for, text a person can search and copy, is not met for that code, and so it is a loss and is
named as one: the report and its JSON list each font, how many of its codes read so, out of how many shown.

- What the file does state comes first: its `/ToUnicode`, its glyph names, an embedded program's own Unicode `cmap`. Only the
  rest reads as unknown.
- Under a page kept as its picture, such a code lies as U+FFFD at its place.
- `at-least-a-scan`, `as-shown` and `state-every-loss` accept it. The first two bars are what a scan would keep and what the
  window shows; a scan has no text at all, and the window shows no character value.
- `refuse-any-loss`, `only-metadata-loss`, `no-data-loss` and `keep-everything` stop. Each promises that the text is kept, and an
  archive that says "unknown" at a letter has not kept it. Each says so at the problem, with `--or-else-to 2b`, which asks nothing
  of text and loses nothing.
- Part 4 recommends the mapping and requires none. There the code stays out of the map and nothing is lost.

It is not written into `xmpMM:History`. That records what was done to the file, and the map itself says U+FFFD at each such code.

## Not taken

- **A private-use character for each code.** Equal codes would stay equal, but the values mean nothing outside the file and look
  like text that means something. At Level A section 6.2.11.7.3 also asks an `/ActualText` of each.
- **This reader's guess**, where it has one. It reads afterwards as the producer's word (ADR 10001). A guess is never written.
- **A table the operator supplies.** It keeps everything where somebody knows the characters. Nobody has asked for it, and it is
  not barred: it would come before the loss.
