# 8918 — A link whose page a rewrite leaves behind loses its destination

Session 3090. Status: **accepted, built** (`pdf-transform`'s `merge.rs`:
`annotation_destination_page`, `remove_destination`, `Merge::goes_outside`; `split.rs`:
`Piece::goes_outside`). Todo 81 section 4 step 3; review 2505's "Not read" list (the go-to `/SD`
structure destinations through `split` and `merge`); ADRs 0862 (split's navigation), 4357 (the
claim through the rewriting verbs), 4581 (the corpus gate), 4767 (part 2 section 8.8 read), 7469
(an update's deleted page, which this does not change); RFC 0002 section 6.1.

## Context

The corpus gate walks every verb over 238 inputs and finds no third outcome, but every split
piece it makes holds whole documents' pages, so no link in it ever points out of its own
output. A hand-built part 2 fixture with a tagged link on page 1, whose go-to states `/SD` naming
page 2's element, showed the case the corpus cannot: `split` (piece 1), `merge` of page 1 alone
and `pages --delete 2` each wrote `/A << /S /GoTo /D [null /Fit] /SD [null /Fit] >>` and kept the
PDF/UA claim. Section 8.8 makes "[a]ll destinations … whose target lies within the same
document" structure destinations, and a null is no structure element, so each output claimed a
part it did not meet. A part 1 `/Dest [null /Fit]` meets section 8.8's silence there but is still
a destination Table 149 does not describe: its first entry "shall be an indirect reference to a
page object", and null is none.

## Decision

An annotation whose destination — Table 176's `/Dest`, or the destination of a go-to action in
its `/A` (§12.6.4.2, `/SD` before `/D`) — names a page of its source that the rewritten output
does not hold crosses without that entry. Table 176 makes `/A` and `/Dest` alike optional and
permits `/Dest` only where no `/A` is present, so the one stated is the one removed. Each output
names how many annotations lost a destination in a warning, which is RFC 0002 section 6.1's
"dropped with a warning (exit 3), not silently".

This is the answer `split` already gave an outline item whose destination leaves the piece
(`build_outline_item`), for the same reason; `merge` keeps an outline item's null because
removing the item would rebuild a chain the source stated, and removing an annotation's entry
rebuilds nothing. The reading is one function both verbs (and `pages`, which is `merge`'s
engine) ask. A destination this reader cannot place — a remote page number, a name nothing
defines — is carried as written.

**Not changed**: `update DeletePage` frees the page, and every referrer reads §7.3.10's null by
ADR 7469; the structure element a `/SD` names is unlinked from the tree, not freed, so the check
reads the link as a structure destination still. Whether a destination naming an element no
longer in the tree meets section 8.8 is left to that ADR's referrer count.

## Consequences

The three outputs keep the claim and meet the part; the test
`a_link_whose_page_stays_behind_loses_its_destination_and_keeps_the_claim` holds both parts through
all three. A file with a link out of
its output is now written with the annotation rebuilt rather than copied, so its objects may
number differently from before; no other file changes.
