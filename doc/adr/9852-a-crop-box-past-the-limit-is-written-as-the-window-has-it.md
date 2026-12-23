# 9852 — A crop box past the limit is written as the window has it

Status: accepted, 2026-12-23; the built parts are `boundaries.rs` (`within_the_limit`, `removal`) and
`rewrite/page_structure.rs`.
Context: ADRs 0947, 1210, 2888, 9847, 9849; `doc/profiles/README.md`.

## The question

ISO 19005-2 section 6.1.13 holds each page boundary to between 3 and 14 400 units. ADR 1210 answers a
crop box outside the range by removing the entry, so that ISO 32000-2 section 14.11.2.1's default, the
media box, stands. With `page-boundary` granted by four shipped profiles that shows more of the page
than the window did: a page cropped to `[0 0 20000 90]` on a media box 200 units square is shown 90
units high and would be archived 200 high.

## Decision

1. **What is written is what the window uses.** The clause has a processor treat a crop box past the
   media box "as its intersection with the media box", and this reader's window does. That box, where
   it is within the limit and narrower than the media box, is written as the page's `/CropBox`. Nothing
   a reader computes moves, so nothing is authorised and no profile is asked.
2. **A crop box under 3 units is widened to the least whole-unit box around it**, inside the media box.
   No box the limit admits is the window's, and this is the nearest one. It is the loss `page-boundary`,
   and the report gives both rectangles.
3. **A box that comes to the media box is removed**, as before.
4. **It is written on the page that failed**, never on the ancestor the entry may be inherited from
   (section 7.7.3.4), so no other page is touched for it.

## What was not chosen

Restating the page in smaller units, `/UserUnit` below 1, would keep a crop box under 3 units exactly.
It is the media box's mechanism (ADR 2888) turned round, and is owed to whoever meets such a page.

## Consequences

A document whose only fault is an over-sized crop box that narrows a page converts under every profile
and with none; before, it was refused where `page-boundary` was not granted.
