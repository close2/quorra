# 7157 — An absent `/CIDToGIDMap` in a PDF 2.0 file is written as this reader read it

Session 2869. Status: **accepted** and built. Amends ADR 2246, whose part 4 half refused a file
labelled 2.0 or with no label. Context: ADR 0955, ADR 2246, ADR 3570 (a font's maps written as
read, at a named loss), ADR 7093 (what the window shows, written); ADR 1094 (a refused program draws
nothing). Clauses: ISO 32000-2 §9.7.4.1 (Table 115), §9.7.4.2, §I.2; ISO 19005-4 section 6.2.10.3.2
(paraphrased, ADR 0187). Code: `crates/pdf-archive-convert/src/sites.rs` (`cid_to_gid_maps`,
`CidToGidSites::as_read`), `decision.rs` (`Loss::CidToGidMapAsRead`, the `CidToGidIdentity` arm),
`decision/fonts.rs` (its `CONDITIONAL` row); `doc/profiles/as-shown.toml`, `as-if-printed.toml`,
`state-every-loss.toml`. Tests: `tests/archive/cid_to_gid_as_read.rs`, and the two controls in
`tests/archive.rs` that refused and now ask for the loss.

## Context

The census at round 2869 put `fonts/cid-to-gid-map-present` at the head of the groups a remedy can
answer under both shipped lower-bound profiles: three witnesses at part 4 and two at 2b, under
each. Read one at a time, they are two cases. `6-2-10-3-2-t01-fail-a` is labelled PDF 2.0 and
leaves the entry out. The other four state a name that is not `Identity`: `/NoIdentity`, `/`,
`/identity`.

ISO 32000-2's Table 115 row reads, verbatim:

> ( Required for Type 2 CIDFonts with embedded font programs ) A specification of the mapping from CIDs to glyph indices.

It states no default. ISO 32000-1's table gave `Identity` as one, and ADR 2246 writes that default
wherever that edition describes the file. For a file labelled 2.0 the absence states nothing.

## Decision

1. **This reader draws an absent entry as the identity**, at every label: `pdf_font::composite`
   reads `Null` and `/Identity` in one arm. So writing `Identity` changes nothing the window drew.
   What it does change is the file. The file stops saying nothing and says what this reader chose,
   which another reader, one that read the absence another way or refused the font, never met.
   That is a loss of the ADR 3570 kind, not a statement: **`cid-to-gid-map-as-read`**.
2. **`CidToGidSites::as_read`** is set where ISO 32000-2 describes the file (a part 4 target with
   a label of 2.0 or none). The decision then is `losing(cid-to-gid-map-as-read)`, and elsewhere
   it is the `Stated` restatement as before. The row is a `PerDocument` conditional, so a
   `discard` at it grants exactly that loss.
3. **Both shipped profiles grant it** (`remedy = "discard"`). Both promise what this reader showed
   on screen or on paper, and the page draws pixel for pixel as it did. `state-every-loss` states
   it on the appended page.
4. **A stated name other than `Identity` stays refused**, by a sentence that now covers only it.
   This reader does not draw the program through such a name. The font is refused with
   `UnsupportedEncoding`, drawn as nothing at its widths (ADR 1094), and the witness's heading is
   blank in the window. Writing `Identity` would show glyphs no reader showed. Whether to write the
   nothing instead is the owner's question, `doc/questions/Q2370`.

## Consequences

- `6-2-10-3-2-t01-fail-a` converts at part 4 under `as-shown` and `as-if-printed`. veraPDF passes
  both outputs, and `--passed` lists the 6.2.10.3.2 check on each, so the font was checked. The
  page drawn before and after is the same raster.
- The four stated-name witnesses keep the refusal, now worded for that case alone.
- `Loss::ALL` grows to 49 and `Authorisations` gains `cid_to_gid_map_as_read`.
