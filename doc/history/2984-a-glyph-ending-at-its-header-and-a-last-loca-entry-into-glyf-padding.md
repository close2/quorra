# 2984 — A glyph ending at its header, and a last `loca` entry into `glyf`'s padding

2026-12-16, `pdf-viewer-lane4`, `round-2984` (`main` at 12a25e4cc), a normal round (lane 4). ADRs 8077, 8078, 8079.

- **The census** (`fonts/sfnt-programs-follow-their-format`, round 2980's final `archive_corpus` run, `main`'s
  source; this round's machine stood at a load of 39 to 68, so no baseline was run): pdf.js 12, `doc/corpora` 2 (3
  with `435321`). By cause: glyph 0 past its range 4 (`bug1175962`, `issue8424`, `issue13211`, `499039`); a `loca`
  offset past `glyf` 2 (`issue1249`, `issue4398`); `loca` short 2 (`bug868745`, `issue14618`); a table past the
  program's end 2; one each `issue19182`, `issue3025`, `issue7544`, `recursiveCompositGlyf`, `498264`.
- **ADR 8077, glyph 0.** In all seven programs glyph 0 is ten zero bytes: `numberOfContours` 0 and its box. OpenType's
  `glyf` page asks no data past the header of a glyph without contours, the Manual's none at all: the judge misread
  (`sfnt_conformance.rs`, `GLYPH_HEADER`), nothing is restated. `issue13211` is this cause too.
- **ADR 8078, `loca` past `glyf`.** In all three programs the departure is the last entry, two past `glyf`'s length
  into the two zero bytes padding it, the last glyph's fields ending at that length. Both `loca` pages have the entry
  end the last glyph's data, which is `glyf`'s: it is written as `glyf`'s length (`glyf_end_site`, `loca_ended`),
  the program judged again. `skrifa` reads no glyph whose range runs past its table, so every glyph the source draws
  must draw alike and every other must draw (`as_read::sfnt_draws_alike_or_newly`, `NotFollowed::GlyfEndDraws`).
  In `issue4398` this tree's renderer drew page 1 without its "8" and draws the output with it, as poppler draws both.
- **ADR 8079**: `issue14618`'s `loca` is cut by the program's end; `bug868745`'s `maxp` says 77 glyphs where `loca`
  and `hmtx` say 67. Refused by name.
- **The six files convert** at both parts of `as-if-printed`; veraPDF passes all twelve outputs. Poppler renders
  every page of the five pdf.js files byte for byte as its source's; `499039`'s pages differ where it draws
  unembedded faces, which the conversion embeds, and its glyph-0 programs' tables are the source's byte for byte.
- **Corpus** (against round 2980's final run, sorted): only the sfnt row moves — pdf.js 7 where 12 under every
  profile, `doc/corpora` 1 where 2 (2 where 3 under `as-shown`, `499039` leaving). Converted, pdf.js: `as-if-printed`
  911→916, 924→929; `as-shown` 882→887, 895→900; `no-data-loss` 720→725, 749→753; `state-every-loss` 860→865,
  886→890; `doc/corpora` +1 at both parts of all but `no-data-loss`. The veraPDF corpus and the validator's: no change.
- Tests: one in `sfnt_conformance_tests.rs`, two in `sfnt_followed_tests.rs`. The converter's sentence and module
  comment name ADR 8078; `doc/third-party-data.md` cites 8077 and 8078. Ledger: §9.9 note and tests, implemented →
  implemented. Teaching: no walk rests on the files changed. Audit files: none.
- Left: a table past the program's end (`435321`, `issue8480`), then the singletons; this tree's drawing reader of
  a last glyph whose range runs into `glyf`'s padding (`pdf_font::sfnt`'s repairs), not taken here.

**Gates.** `final.sh` (both stamps 0bd1a3dd8f95720a), `-p` set `pdf-font` and its 32 reverse dependencies: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (10 013 of 10 013, 85 skipped), audit-diff 0 (failed 0, expected 0), doc 0,
fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0 and
unchanged, the converter's corpus 0 with the lines above changed; conformance 100 (558 of 559): this paragraph's
placeholder alone. The record written, conformance rerun alone on it: 0 (559 of 559).
