# 2980 — A format 4 last segment reaching outside its subtable, written as the missing glyph's

2026-12-16, `pdf-viewer-lane4`, `round-2980` (`main` at 2443ee750), a normal round (lane 4). ADR 8045.

- **The census** (`fonts/sfnt-programs-follow-their-format`, 22 files in round 2971's final `archive_corpus`
  run, the latest on a quiet machine: this round's stood at a load of 77, so its baseline was not run; causes
  from `quorra-transform archive` on `main`'s source): a format 4 `idRangeOffset` outside the subtable 6;
  glyph 0 past its `loca` range 4; `loca` shorter than its offsets 2; a `loca` offset past `glyf` 2; a table
  past the program's end 2 (`435321`, `issue8480`); one each `498264`, `issue19182`, `issue3025`, `issue7544`,
  `recursiveCompositGlyf`; `507676` stops on the base-standard fence under every shipped profile.
- **ADR 8045, the largest cause.** All six depart only in the **last** segment: 0xFFFF to 0xFFFF, `idDelta`
  1, `idRangeOffset` 0xFFFF (five) or 256, two bytes past the subtable (`ThuluthFeatures`' (1, 4)). Both
  `cmap` pages give that segment as the one mapping 0xFFFF to glyph 0 (the Manual's example: `idDelta` 1);
  with `idRangeOffset` 0 the producer's `idDelta` states it. The field is written as 0
  (`sfnt_followed.rs`: `terminal_sites`, `terminals_cleared`); every code 0 to 0xFFFE is asked of the
  subtable through `read-fonts` before and after, 0xFFFF must reach glyph 0 (`CmapTerminalDraws`), every
  other `cmap` byte is proved the source's and the program judged again. Another segment, or another
  `idDelta`, stays refused (ADR 7678). The cost, a /uniFFFF or U+FFFF `/ToUnicode` route, is in the ADR.
- **The six convert** at both parts under `as-if-printed`; veraPDF passes all twelve outputs. Page 1 renders
  byte for byte as its source's in `UMURF-Issue04_2007`, `bug894572`, `freeculture`, `issue2931`; in
  `ThuluthFeatures` the page is photographed (every converting profile), in `issue16091` an Arial is embedded
  (11 pixels one level apart): neither output draws a restated program, and writing the producer's offset back
  into `issue16091`'s output renders it byte for byte as the output.
- **Next, not taken**: glyph 0 past its range — `bug1175962`, `issue8424` a 10-byte zero-contour glyph 0 with no
  `instructionLength` (restating it writes a glyph description: its own ADR); `issue13211`, `499039` otherwise.
- **Corpus** (against round 2977's final run, `main`'s source, sorted): only the sfnt row moves — pdf.js 12
  where 17, `doc/corpora` 2 where 3 (3 where 4 with `435321`). Converted, pdf.js: `as-if-printed` 906→911,
  919→924; `as-shown` 878→882, 891→895; `no-data-loss` 718→720, 746→749; `state-every-loss` 857→860, 882→886;
  `doc/corpora` +1 at both parts of `as-if-printed` and `as-shown`, at part 4 of the other two. The validator's corpus: no change.
- Tests: three in `sfnt_followed_tests.rs`. Converter sentence (`sfnt_format.rs`) names it, and its lost line
  continuation (`written      as zero`) is restored. Ledger: §9.9 note and tests, implemented → implemented.
  `doc/third-party-data.md`'s OpenType paragraph cites ADR 8045. Teaching: no walk rests on the files changed.
  Audit files: none.

**Gates.** `final.sh` (both stamps 276363ea554f79cd), `-p` set `pdf-font` and its 32 reverse dependencies: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (10 007 of 10 007, 85 skipped), audit-diff 0 (failed 0, expected 0), doc 0,
fuzz 0, gates bins 0, `pdf-model`'s corpus 0, raster_golden 0, drawn_while_read 0, the validator's corpus 0 and
unchanged, the converter's corpus 0 with the lines above changed; conformance 100 (557 of 559): this paragraph's
placeholder, and `cmap_offset`'s moved `.ok()` without its `// not a repair:` line. The line added, then fmt,
clippy of `pdf-font` and conformance rerun on the final source: 0, 0 and 0 (559 of 559).
