# 3996 — The photograph answers four more page faults at PDF/A-2b and PDF/A-4

> **Amended by ADR 10629**: content nested too deep is painted from form XObjects, and the picture answers only for what cannot be moved.

Session 2357. Status: **accepted**. Context: the owner's answer A1176 (Q1176, Option 1); review
2320 findings L01, L02 and L03; ADRs 2394, 2516, 2803, 3193; A694 item 1.

`as-if-printed` photographs a page whose content stream fails a row nothing repairs on the page
(`fenced::ROWS`). A1176 widens that set at PDF/A-2b and PDF/A-4, the refusal kept at 2u and 2a
(`photographed::offered` already holds that line), to:

- an inline image under `LZWDecode` or `Crypt` (ISO 19005-2 section 6.1.10, ISO 19005-4 section
  6.1.9);
- an `ri` operand naming no intent Table 69 lists (ISO 19005-2 section 6.2.6), where ADR 3997's
  rewrite did not write it;
- a composite font whose CMap is neither embedded nor predefined, and an embedded CMap building on
  one that is not (ISO 19005-2 section 6.2.11.3.3, ISO 19005-4 section 6.2.10.3.3): the places
  name the font or the CMap stream, so the pages are every page whose resources reach it, as the
  Type 3 width row's are, and the object is then in no page of the output;
- a content stream nesting `q` past ISO 19005-2 section 6.1.13's limit. Part 4 states no limits.

**Not yet**: a value written in a content stream past section 6.1.13's bounds. `integer_reals`
answers its integers losing nothing (ADR 3533) and is prepared after the photographed pages are
chosen, so photographing for that row would take pages the lossless rewrite keeps. A limit an
object exceeds keeps `NotThisTarget`.

The refusal sentences of the inline-image, `ri` and nesting rows now say what answers them and at
which targets; their kinds are unchanged (L01's retyping is left to fix group G1).

**Cost**: a page holding one of these faults loses its text layer under `as-if-printed`, stated as
`page-as-image` per page, where it was refused before.

Tests: `pdf-transform --test archive`'s `content_stream_photographs` module, each fault at 2b, 4
where the row binds, 2u and 2a.
