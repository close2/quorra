# 10510 — A page's destination profile is held to what the catalog's is, and restated as it is

Status: accepted. Session 3392. Findings 3171-G07 and 3171-G08. Clauses: ISO 19005-4 section 6.2.3; ISO 32000-2 §14.11.5,
§7.3.7, §7.3.10; the ICC editions' tag and `Profile ID` clauses.

## Context

Part 4 defines a PDF/A output intent once, with a valid ICC profile stream, and lets it sit in the catalog or on a page. Two
rows judged the catalog's profile for its required tags and its `Profile ID`; the page's was judged for class and colour
space only, so a page's profile without a copyright tag passed. Apart from that, two rows read a reference to an object that
is not there as an entry: a `Colorants` entry naming one counted as a definition, and a `BM` naming one as an undefined mode.

## Decision

- `graphics/page-output-intents-have-the-same-shape` asks a page's profile the same two questions, through the same
  functions. One row and one answer for the page's array, as that row already is for its other rules.
- The converter's remedy for the catalog's profile serves the page's: a header that misstates the profile is restated as what
  its bytes are, every tag and colour unchanged, under `Rewrite::PageSharedDestinationProfile`. A profile short of a tag under
  its own edition is refused, as the catalog's is.
- An entry whose value is null or names no object is no entry (§7.3.7, §7.3.10), in the two rows and in the converter's
  reading of `Colorants`.

## Consequences

A part 4 file whose page states such a profile no longer passes. A file whose graphics state names a missing `BM` object
passes, and one whose spot colour is defined by a missing object does not.

Tests: `pdf-archive`'s `unwitnessed` (four, from `a_page_level_profile_without_a_tag_its_class_requires_fails` on);
`pdf-archive-convert`'s `a_pages_own_colours_kept` (two about the page's profile).
