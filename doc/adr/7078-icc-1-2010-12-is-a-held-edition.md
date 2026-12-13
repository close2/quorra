# 7078 — ICC.1:2010-12 is a held edition, standing for ISO 15076-1:2010

Session 2859. Status: **accepted**, built in `crates/pdf-archive/src/table/graphics.rs` (`IccEdition::TwentyTen`,
`missing_required_tags`, `icc_tag_shortfall`). Context: ADR 0950 (a profile's version is not part 2's question), ADR
0964 (the header's version selects the edition), `doc/questions/A2310` (the text fetched). Clauses: ISO 19005-2
sections 6.2.3 and 6.2.4.2, ISO 19005-4 sections 6.2.3 and 6.2.4.2; ICC.1:2010-12 sections 7.2.4, 7.2.18 and 8.
The ICC text is cited and paraphrased, and stays out of the tree (`doc/ICC1v43_2010-12.pdf`, local only).

## The question

Part 2 section 6.2.4.2 names four ICC texts, the last ISO 15076-1, which its clause 2 ties to the edition based on
ICC.1:2010. The tree held ICC.1:1998-09 and ICC.1:2001-12 whole and ISO 15076-1:2010 only as a front-matter
preview. A2310 fetched ICC.1:2010-12, which the ICC states is technically identical to ISO 15076-1:2010.

## The reading

- **Version.** Section 7.2.4 states 4.3.0.0 as the number consistent with the text, so a header stating 4.3.0 is
  judged by it where the rows key on the version (the destination profile's tags and Profile ID at 6.2.3, part 4's
  `ICCBased` tags at 6.2.4.2, a JPEG 2000 `colr` profile).
- **Profile ID.** Section 7.2.18 states the MD5 method with the flags, rendering intent and ID fields zeroed: the
  method ICC.1:2022 states and `pdf_model::icc::computed_id` computes.
- **Required tags.** Clause 8 states for the display and output classes the lists ICC.1:2022's clause 8 does: 8.2's
  description, copyright and media white point; 8.4's three display forms; 8.5's two output forms. The conditional
  `chromaticAdaptationTag` and the xCLR-only `colorantTableTag` stay unchecked, as for ICC.1:2022.
- **Part 2's disjunction** now has three held disjuncts. ICC.1:2010-12's lists ask at least what ICC.1:1998-09's do
  of each class read, and its section 7.2.4 further asks the version field to state the version complied with, so
  the third disjunct admits nothing the first refuses: no part 2 tag verdict changes. It is there because the
  clause names it.

## What stays

ICC.1:2003-09 (4.1.0) is not held: the ICC's request page offers no form. Version 4.2.0's text is not held either.
`pdf-colour`'s ICC reader keeps no required-tag list; it reads tags by type, so it has nothing to extend.
