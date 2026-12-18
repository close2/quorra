# 8597 — A stand-in whose stated widths are the published ones is kerned by that face's pairs

Session 3049. Status: **accepted**. Narrows ADR 8550 decision 2. Context: ADR 8550 kerned a stand-in
stating no `/Widths` by the `KPX` pairs of the AFM file whose widths it is set with, and kept the
decline for a substitute whose widths the document states, "those widths are the document's
typeface's, and the stand-in's pairs would be another's beside them". That decline alone of the
kerning reasons holds `xfa_dhl_shipment` and `xfa_annual_expense_report`, whose `/DR` fonts state
`/Widths` and embed no program. Code: `crates/pdf-font/src/loading/advances.rs`
(`LoadedFont::stand_in_pairs`, `set_at_published_widths`), `crates/pdf-model/src/xfa/form_fonts.rs`.

## What the widths a document states commit the layout to

ISO 32000-2 §9.2.4: "The width information for each glyph shall be stored both in the font
dictionary and in the font program itself." and "These widths shall be consistent with the actual
widths given in the font program." A stated width is the document typeface's own advance, and the
run is laid out with it whatever face draws the glyph (Table 109's `/Widths`; §9.7.4.3 says the
same of a CIDFont's `/W`). XFA 3.3 adds nothing to the numbers: page 742's `pair`, "Pair kerning is
applied", and the 2.8 change list's "Kerning based purely on the two adjacent glyphs (pair
kerning)" name the font's pairs, and page 58's substitute is the font the text is set in.

A `KPX` line is stated against its own file: Adobe's AFM files give each pair in the units of the
`WX` advances beside it, so a pair places the second glyph at the first's published advance plus
the pair. That is what kerning the two adjacent glyphs means in the face whose pairs they are.

## The three answers the brief asked about

1. **Applied, where the numbers are the file's.** Where every code selecting a glyph a pair of the
   face names is stated at the width the same file publishes for it, the run is set with exactly
   the advances the pairs were stated against: the same numbers ADR 8550 kerns, and nothing of the
   document's that differs from them stands beside a pair. `ArialMT`, `Arial-BoldMT` and
   `Arial-ItalicMT` in both documents state Helvetica's, Helvetica-Bold's and Helvetica-Oblique's
   width for every glyph a pair names; they differ at five glyphs no pair names (`macron`,
   `plusminus`, `mu`, `periodcentered`, `divide`).
2. **Adjusted: no.** A pair scaled by the ratio of a stated to a published advance, or by any other
   rule, is a number no file states and no clause derives: it would be fitted, not read.
3. **Declined, where one differs.** `MyriadPro-*`, `Tahoma*` and `MinionPro-Regular` depart from the
   resembled face at 100 to 108 glyphs a pair names. A pair beside a departing advance would place a
   glyph where neither the document nor the file puts it. The decline stays, and now says that the
   stated widths are not the published widths the pairs were stated against.

## Decision

`LoadedFont::stand_in_pairs` answers for a simple substitute whose widths the document states where
`set_at_published_widths` holds: every single-byte code whose selected glyph a pair of the face names
and whose width the face publishes advances by that width, compared to the thousandth of an em — a
choice: it is every AFM metric's unit, and §9.2.4's note 3 says a `/Widths` array converted from a
TrueType program can differ from it by rounding. A code selecting no glyph a pair names is not asked.
A composite substitute is not kerned by published pairs: they name glyphs, it selects by CID. The
face's resemblance is kept at load (`Resemblance`, beside the published pairs of a face named by
the clause's spelling; `StandardFont::for_request` is a `match`); the
comparison runs only when a run asks for `pair`, once per face.

## Consequences

The Arial faces of both documents kern; their Myriad, Tahoma and Minion faces stay declined, so
whether a document is generated is the census's to say. Tests:
`a_stand_in_stating_the_published_widths_is_kerned_by_their_pairs` (pdf-font and pdf-model) and
`a_stand_in_beside_the_documents_widths_is_not_kerned_and_is_said`.
