# 8550 — A stand-in set by a standard face's published widths is kerned by that face's pairs

Session 3043. Status: **accepted**. Narrows ADR 8445 section 4's decline. Context: ADR 8445
declined `kerningMode="pair"` in "a face this program chose for a typeface the document does not
supply", because its pairs "are another typeface's" (ADR 1916 choice 1). After ADR 8521 that
decline alone holds `xfa_issue13500` (typefaces `Arial` and `Arial Black`, neither in `/DR`), and it
holds `xfa_dhl_shipment` and `xfa_annual_expense_report` with others. Code:
`crates/pdf-font/src/loading/advances.rs` (`LoadedFont::stand_in_pairs`),
`crates/pdf-model/src/xfa/form_fonts.rs` (`FormFonts::pairs`).

## What the pages state

Page 742: `kerningMode` "pair", "Pair kerning is applied"; the version 2.8 change list: "Kerning
based purely on the two adjacent glyphs (pair kerning)". Page 58: "When the XFA processor is unable
to supply the requested font it substitutes whatever font is available that it considers the best
match." Neither page names a source of pairs other than the font, and the font the text is set in,
after page 58's substitution, is the substitute: its glyphs are the "two adjacent glyphs".

## What a stand-in is set with here

A stand-in for a typeface no document number describes — the font dictionary this program builds
for page 58 states no `/Widths` — is laid out by the published widths of one of §9.6.2.2's fourteen,
the one its request resembles (`metrics::simple_widths`, `SuppliedWidths::standard`): every line of
it is measured with Adobe's AFM file for that face. The same file states the face's `KPX` pairs
(ADR 1916). ADR 1916 choice 1's objection — the clone's pairs are another typeface's numbers beside
the document's — has nothing to stand beside here: no number in the run is the document's, and
the widths it is set with are already that file's.

## Decision

1. **Such a stand-in is kerned by the pairs published with the widths it is set with.**
   `LoadedFont::stand_in_pairs` gives them for a substituted simple font that states no `/Widths`
   and is not one of the fourteen by name (those keep `pairs`); the form's layout asks it where
   `pairs` answers `NotTheDocuments`. A face whose file states no pairs (Courier, Symbol,
   ZapfDingbats) is kerned by none, and nothing is said (ADR 1916 choice 3).
2. **A substitute for a font whose widths the document states keeps the decline**: those widths are
   the document's typeface's, and the stand-in's pairs would be another's beside them. The decline's
   message now says so.
3. **Not for an annotation's rich text** (ADR 1916 stands there): that run is the document's own
   appearance construction, and page 58's substitution is XFA's, not §12.7.4.3's.

## Consequences

Plain and rich text in a stand-in kern alike; a lent glyph still pairs with nothing (ADR 8445).
Nothing is read at load: the pairs are `static` data, looked up when a run asks for `pair`.
Tests: `a_stand_in_set_by_published_widths_is_kerned_by_their_pairs` (pdf-font) and
`a_stand_in_the_template_asks_to_kern_is_kerned` (pdf-model).
