# 10510 — A page's destination profile is held to what the catalog's is, and restated or replaced

Status: accepted. Sessions 3392 and 3422. Findings 3171-G07, 3171-G08, 3421-C06 and 3421-C07. Clauses: ISO 19005-4 section 6.2.3; ISO 32000-2 §14.11.5,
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
  its bytes are, every tag and colour unchanged, under `Rewrite::PageSharedDestinationProfile`.
- **A valid profile is asked of a PDF/A intent, and of every entry of an array that holds more than one**, on a page and in
  the catalog: those are the clause's two sentences that say *valid*. A lone `GTS_PDFX` entry answers to its own standard.
  The class and the colour space are asked of every entry, as before.
- **A page's profile no header makes valid is replaced** by the shipped one of its colour family: sRGB for grey and RGB, the
  inks this reader assumes for CMYK. The page's device colours are drawn through that, the loss
  `destination-profile-replaced`, which `as-shown`, `at-least-a-scan` and `state-every-loss` take and the others do not. Where
  no page draws a device colour nothing is lost. The report and the file's history name the profile and the page. This
  holds for a class or colour space the clause does not admit, and a stream that does not decode, as for a missing tag.
- Not chosen: the producer's profile as the page's default colour space beside an admitted intent (ADR 9816). An `ICCBased`
  space is held to the same tags, so a profile short of one is no more admitted there. Supplying the tag would be writing
  the producer's profile for them (ADR 2021).
- An entry whose value is null or names no object is no entry (§7.3.7, §7.3.10), in the two rows and in the converter's
  reading of `Colorants`.

## Consequences

A part 4 file whose page states such a profile no longer passes. A file whose graphics state names a missing `BM` object
passes, and one whose spot colour is defined by a missing object does not.

Tests: `pdf-archive`'s `unwitnessed` (five, from `a_page_level_profile_without_a_tag_its_class_requires_fails` on);
`pdf-archive-convert`'s `a_pages_own_colours_kept` (three about the page's profile).
