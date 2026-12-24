# 9903 — The loss `program-redrawn`, and the profiles that take it

> **Amended by ADR 10003**: a font holding a glyph this viewer could not draw takes `unreadable-program` beside `program-redrawn`.

Status: accepted, 2026-12-23; built in `crates/pdf-archive-convert/src/decision.rs`, `config.rs`,
`statement.rs` and `doc/profiles/`.
Context: ADR 9901; ADRs 2829, 2830, 4942.

## The question

A page written with a redrawn font shows and reads as the window did. What is lost is the producer's
program and its hints. Is that a loss, and who takes it?

## Decision

It is a loss of its own, `program-redrawn`, stated by the document (ADR 9921), and is named with each
font in the report, in the JSON report (`redrawn_fonts`) and in `xmpMM:History`. It does not ride on
`machine-face`, which is a face other than the drawn one put in its place. Where the file holds no
program that can be read, the outlines are those of the face the window drew: a loss beside this one,
`stand-in-outlines` (ADR 9922).

**It does not cover a reading.** Where the file says nothing a reader can use and this viewer chose,
a redrawn font states the choice as the file's, as every other route does. That stays the loss it
already was, is asked for beside `program-redrawn`, and is named with the font:
`layout-from-this-viewer` for widths the file does not state, `glyphs-from-to-unicode` for a glyph
of another face chosen through `/ToUnicode`, `font-maps-as-read`, `cid-to-gid-map-as-read` and
`refused-map-as-drawn` for a map. A caller who withheld one keeps the refusal.

| profile | answer | why |
|---|---|---|
| `as-shown` | `discard` | nothing the screen showed moves |
| `at-least-a-scan` | `discard` | a page with its text is worth more than its picture |
| `no-data-loss` | `append-statement` | hints are presentation, and no text or shape goes; the losses named beside it keep their stop |
| `state-every-loss` | `append-statement` | every loss is taken and stated |
| `keep-everything` | none | the producer's bytes are kept or the document is refused |
| `only-metadata-loss` | none | a font program is no metadata |
| `refuse-any-loss` | none | a loss is a loss |

A document refused for its fonts alone where nobody authorised this loss says so in its report, so
that a reader of the refusal learns of the answer.
