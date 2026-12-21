# 9192 — An untagged page's text is in the catalog's language

Session 3124. Status: **accepted, built** (`viewer-core`'s `DrawnText::language`; `viewer-confined`'s
`encode_drawn`/`decode_drawn`; `viewer-accessibility`'s `build_noted`; test
`tree::an_untagged_pages_text_carries_the_catalogs_language`). Review 2481's A06. Context: ADRs 3993,
8950.

## The question

§14.9.2.3 makes the catalog's `/Lang` "the default natural language for all text in the document".
A tagged page's elements are seeded with it. An untagged page's text (A1193) is runs directly under
the page node, each line's languages told against the catalog's `/Lang` (ADR 8950) — so a line
wholly in the default language stated none, and nothing above it stated the default either. A German
untagged document was read in the screen reader's default voice.

## The decision

- `DrawnText` carries `language`, the catalog's `/Lang` its lines were told against, across the
  confined wire as an optional string after the lines.
- The page node states it, and AccessKit inherits it down to the runs and to the page's unreached
  widgets, as an element's runs inherit the element's. A catalog stating none states none here.
- Changes of language inside the text stay with 2325-Y09's runs (ADR 8950).
