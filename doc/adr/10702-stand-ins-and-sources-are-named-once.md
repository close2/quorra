# 10702 — What a page was made from is named once, and its separations too

Status: accepted. Session 3441. Review 3440's C09 to C12. Clauses: ISO 32000-2 §12.5.6.23, §8.10.4, §9.6.4, §12.7.7, §12.10.5, §14.10, §14.11.4.
Amends ADRs 10678 and 10683. Code: `redact/proxies.rs`, `redact/kept.rs` (`glyph_taken`), `redact/frames.rs`.

## Decision

1. **What is true of many pages is one line with their numbers**: pages made from a named page, one line for each such page, and pages captured from the Web.
2. **The other separations of a marked page are named** where no region is on them. Each prints the same page in another ink (§14.11.4), so
   what was marked may be on it. They are not cut: the marks of a person are on one page, and which ink holds the word is the person's to see.
3. **What the shape of a character that was taken draws is asked for stand-ins too** (§9.6.4). The shape stays in the font, and the line says which file it leads to.
4. **A form whose box meets a region loses `/PtData`** whether or not it lost a mark. The data are of all its area, as those of a viewport are.
