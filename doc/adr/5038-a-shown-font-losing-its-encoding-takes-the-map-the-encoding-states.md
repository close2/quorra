# 5038 — A shown font losing its encoding takes the map the encoding states

Session 2604. Status: **accepted**, built in `pdf-transform` (`archive/to_unicode.rs`'s
`from_removed_encoding`, `archive/sites.rs`'s `symbolic_truetype_encodings`,
`archive/fonts/truetype_cmap.rs`'s `CmapRestated::to_unicode`, `archive/rewrite/values.rs`).
Context: ADRs 2520, 4854, 4917; ISO 19005-2 sections 6.2.11.6 and 6.2.11.7.2; ISO 32000-2
§9.6.5.4, §9.10.2, §9.10.3; records 2581, 2589, 2601.

> **Amended by ADR 10302**: the map is written at every target.

## Context

Records 2581 and 2601 left `fonts/to-unicode-present` at levels A and U where a font's
`/Encoding` is removed. Over all 526 PDF/UA samples at 2a and 2u nothing reaches it any more: ADR
4917 answers the font no operator shows, and the four that remain are composite fonts. The
veraPDF corpus at 2a and 2u, never walked at those levels before, has three, all at 2u and all
**shown** fonts, each refused by the output check ("which this document met, so the conversion
broke it"): a symbolic `Wingdings` stating `/WinAnsiEncoding` whose removal the glyph comparison
proved (ADR 4854), and two non-symbolic `ArialMT` fonts the restatement of the program's `cmap`
made symbolic (ADR 2520). ADR 4917 wrote its map only where nothing is shown, and the restatement
wrote none.

## Decision

1. **Where a removal ends the exemption, the shown font takes the map its encoding states**, by
   §9.10.2's second method: the names of the predefined base and its `/Differences`, as ADR 4917
   reads them, or — where the encoding names no predefined base — the names the source font, as
   this reader loads it, selects its glyphs by, which is how §9.6.5.4 reads a `/Differences` array
   over the base the font implies. The source's text was already read by that method; the map
   moves the reading from the entry section 6.2.11.6 forbids into the one section 6.2.11.7.2 asks
   for and asserts nothing new.
2. **Every shown code, or no map.** These codes are referenced, and the clause asks a map of every
   referenced code: a shown code whose name resolves to no character leaves the map unwritten, and
   the output check keeps the refusal, as before. A survey whose shown strings are incomplete
   writes none either.
3. **Both routes**: the symbolic removal's shown branch, and every font the `cmap` restatement
   makes symbolic, each only where the report judges `fonts/to-unicode-present` and the font
   states no `/ToUnicode`.

## Consequences

Fixtures in `tests/archive/truetype_cmap.rs` (one per route), each failing first with the output
check's regression; their 2u outputs pass veraPDF. Census at 2a and 2u, 526 PDF/UA samples and
2 908 veraPDF corpus files, nothing authorised: PDF/UA 2a 127 and 2u 80 refused, unchanged;
veraPDF corpus 2a 2 494 unchanged, 2u 1 066 → 1 063, none newly refused; veraPDF passes the three
new outputs. Levels B and the part 4 target do not judge the row and are unchanged by
construction. The Wingdings map states WinAnsiEncoding's Latin names for pictographs: that is what
the file stated, and §9.10.2 gives a reader of the source the same text.
