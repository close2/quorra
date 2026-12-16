# 8079 — A `loca` shorter than its glyph count stays refused, by name

Session 2984. Status: **accepted**; no code changes. Context: ADRs 0468, 7679, 8078. Clauses: ISO 19005-2
section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The `loca`, `maxp` and `hmtx`
pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification 1.9.1, read online on
2026-12-16 and paraphrased (`doc/third-party-data.md`).

## The question

Two pdf.js files stop on "the `loca` table is *m* bytes long where its fields take *n*": both texts give
`loca` `numGlyphs` + 1 entries, `numGlyphs` being `maxp`'s.

| file | what the program states |
|---|---|
| `issue14618` | `maxp` 4451 glyphs; `loca`, the last table, 4332 bytes (1083 long entries) and cut by the program's end, 17 808 wanted |
| `bug868745` | `maxp` 77 glyphs; `loca` 272 bytes, 68 long entries ascending to `glyf`'s length, `hmtx` 67 pairs, `maxp` after `loca` |

## Reading

- **`issue14618`**: the entries for glyphs 1083 on are not in the program. Nothing states where those glyphs
  are; there is nothing to restate from (ADR 7679's "a table the bytes do not hold").
- **`bug868745`**: `loca` and `hmtx` both describe 67 glyphs and `maxp` says 77. The program states its glyph
  count twice and the two disagree; writing either — `numGlyphs` lowered to 67, or ten empty glyphs given
  ranges and metrics — chooses which statement is the producer's, and changes what a glyph code 67 to 76
  reaches. `pdf_font`'s drawing repair (ADR 0468) lengthens a `loca` record only where the bytes after it
  are the offsets; here they are `maxp`'s, so it does not apply either.

## Decision

Both stay refused by name under `fonts/sfnt-programs-follow-their-format`, as the judge names them.
