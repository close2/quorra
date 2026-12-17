# 8326 — A machine's Dingbats face is reached through Table D.6's characters and its own charset

Session 3015. Status: **accepted and built** in `crates/pdf-font/src/substituted.rs`
(`fill_substitute_table`). Context: ADR 0318 (Table D.6's `CHAR` column is a route to a character),
ADR 2880 (the substitute face's `post` table), ADR 0133 (the compiled-in faces). Clauses: ISO
32000-2 §9.6.2.2, §9.6.5.2, §9.9.1, Annex D.6.

## The cause

`xfa_issue13597`'s template sets ✁ and ✃ in `ITC Zapf Dingbats Std`. That is not one of §9.6.2.2's
fourteen names, so the stand-in is asked for the family by name and the machine's face is preferred
to the compiled-in one (`substitute::find_styled`): here URW's `D050000L`. Its encoding names are
Table D.6's (`a1`, `a202`), but an `sfnt` face was reached only through the Adobe Glyph List, which
holds none of them, and then the face's `post` table, which a CFF-flavoured face leaves without names.
Every Table D.6 code reached nothing, so the layout recorded both scissors and ✗ as unset and the page
drew none of them. Under the standard name `ZapfDingbats` the compiled-in face answers by name and
all three draw.

## The decision

1. **Table D.6's own column, where the list does not hold the name.** A name the Adobe Glyph List
   cannot map goes, for a substitute of the `ZapfDingbats` family, through Table D.6's `CHAR` column,
   which is the route `LoadedFont::text` already takes for the same name (ADR 0318), and then to the
   face's `cmap`.
2. **The face's CFF charset, where its `cmap` does not reach the name.** §9.9.1 has a Type 1 font
   whose program is an OpenType face with a `CFF ` table read through §9.6.5.2, by name in the
   charset. A substitute face stands in for that program, so a name neither route reaches through the
   `cmap` is looked up there before the `post` table. `D050000L` maps its own codes 0x20 to 0xFE in
   its `cmap` and names `a202` only in its charset; read lazily, only when a name needs it.
3. **At the face, for every document.** Nothing is keyed to the template or the typeface's spelling:
   any unembedded font whose name says `ZapfDingbats` and any face this machine offers for it.

## What it costs

A substitute face with a CFF table and a name its `cmap` missed parses that table's charset once per
font. The look: page 3 of `xfa_issue13597` drew neither scissors before and both after.
