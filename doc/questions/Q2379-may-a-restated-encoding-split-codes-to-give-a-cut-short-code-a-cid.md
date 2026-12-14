# Q2379 — May a restated encoding re-split codes no page shows, to give a cut-short code a CID of its own?

Source: round 2878; ADR 7232; ADR 3237; ADR 2622; `doc/questions/A48`, `A694` item 3.
Status: **open**. It is answered when `A2379-may-a-restated-encoding-split-codes-to-give-a-cut-short-code-a-cid.md` exists beside this file.

## What was found

`6-2-11-4-1-t02-fail-e` (PDF_A-2b) and `6-2-10-4-1-t02-fail-e` (PDF_A-4) show `(#)` in an
`Identity-H` font over a `CIDFontType2`. `Identity-H` has one codespace range, two bytes long, and
the string holds one byte. ISO 32000-2 §9.7.6.3 takes the range `#` begins, finds too few bytes,
calls the code invalid and draws the glyph for CID 0: the CIDFont's `.notdef`, which ISO 19005-2
section 6.2.11.8 and ISO 19005-4 section 6.2.10.9 forbid a text-showing operator to reference.

ADR 3237 sends an invalid code to a fresh CID by adding a codespace range of exactly its bytes. That
leaves every other code split as before only because the new range is as long as the ranges its
bytes begin. A cut-short code is shorter than all of them. A one-byte range `<23>` beside `Identity-H`'s
two-byte range would make every two-byte code beginning with `#` (`<2300>` to `<23FF>`) read
differently. Both witnesses are refused, and the refusal now says this (ADR 7232).

## Why it needs the owner

The construction that would work restates the encoding as an embedded CMap with the two-byte range
split around the cut-short byte (`<0000>`–`<22FF>`, `<23>`, `<2400>`–`<FFFF>`) and a `cidchar`
sending `<23>` to a fresh CID given a copy of glyph 0 at CID 0's width. It invents no mark: the page
draws what it drew. But it also changes how codes the pages never show are read. The 256 codes
`<2300>`–`<23FF>` would no longer select their CIDs, and a later fill or annotation in this font
would not reach them. No earlier answer covers changing the meaning of codes the producer did not
show.

## The question

May a conversion restate a font's encoding so that codes no page shows are split differently, in
order to give a code a string cuts short a CID of its own?

- **(a) Refuse, as now.** Cost: both files, and any file whose last string of a composite font is
  cut short, convert under no profile. The report says why.
- **(b) Build it, only where no string any page shows holds a code beginning with the cut-short
  bytes**, proved by splitting every shown string again with both fonts, and named under a loss
  (for instance `unshown-codes-re-split`) in the report and in `xmpMM:History`, listing the ranges
  that no longer read as they did. Cost: the font's encoding is no longer the producer's for those
  codes.
- **(c) (b) without a loss**, as an interpretation like ADR 3237's. Cost: it hides a change to the
  font's meaning beyond the page.

**Suggested answer: (b).** Every mark stays the producer's, and the change it makes is to codes no
page reaches. A loss names that change, so a reader of the archive can see it.

**Meanwhile** both stay refused under their own sentence. Nothing was built for this.
