# 9579 — A font's underline, line through and overline are drawn

Session 3181. Status: **accepted**, built in `crates/xfa-form/src/template/geometry.rs` (`Decoration`), `layout.rs`,
`layout/rich.rs` and `crates/pdf-model/src/xfa/generated.rs`. Context: review 3169's X13; XFA 3.3 pages 59 and 742–744;
ADRs 1634 and 7845.

The six attributes of `font` were read nowhere. Each line now has a count of none, one or two and a period, and every
run set in the font carries them: text, combs, captions, barcode legends, and rich text whose markup states no
decoration (ADR 9576).

A period of `all` "extends across word breaks" (page 744), and a spread line replaces its white space by a blank
region (page 59). So the region is a run of no text, as wide as the blank, that carries the lines whose period is `all`;
a period of `word` leaves it out. Chapter 27's underline crosses it the same way.

**A choice, not a reading.** No page states where a line lies or how thick it is. The underline and the line through
keep ADR 7845's places. A second line through lies a tenth of an em above the first, an overline 0.85 em above the
baseline, and its second line a tenth of an em above it.
