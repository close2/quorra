# 9641 — A changed program is renamed wherever it is named

Status: accepted. Session 3193. Review 3167 findings F12 and F13. Clauses: ISO 32000-2 §9.8.1, §9.9.2. Builds on
ADRs 2302, 2486 and 5517.

## Context

Two routes left a name behind.

- The CJK pack's subset is widened when a second `CIDFont` over its descriptor shows more CIDs, and a widened subset has
  a new tag. The descriptor and the font met last were given it; the fonts met before kept the old one, which Table 120
  does not allow: the descriptor's name is the `/BaseFont` of each font that refers to it.
- A machine's OpenType face with CFF outlines, at widths that are already its own, was given empty glyphs for the codes no
  route reaches (ADR 3493) and written under its own name. ADR 5517 has a modified copy state another, because the
  licences those faces are under ask it.

## Decision

The pack's rename restates every `CIDFont` recorded at the descriptor, each by its own `/Subtype`. The face is renamed
after its last change instead of before one of them.

Tests: `pack::a_widened_subset_renames_every_descendant_that_names_its_descriptor`,
`archive_machine_face_renamed::a_machines_cff_face_given_an_empty_glyph_at_its_own_widths_names_no_face`.
