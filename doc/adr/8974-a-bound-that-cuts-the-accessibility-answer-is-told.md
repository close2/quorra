# 8974 — A bound that cuts the accessibility answer is told to the person

Session 3097. Status: **accepted, built** (`pdf-model`'s `Tree::identified_children_reading`,
`Tree::page_elements` and `PageElements`; `viewer-core`'s `StructureCut` and `PageStructure::cut`;
`viewer-confined`'s cut byte in `protocol/view_fields.rs`; `viewer-ffi`'s `quorra_structure_cut` and
`QUORRA_STRUCTURE_CUT_*`; `viewer-accessibility`'s `PageNotes` and `tree.rs` `cut_notes`). Review 2325
finding Y05; ADR 8950 (the hops a structure answer crosses, carried the same way); trap 11 (a recovery
is worded as a recovery).

## The decision

§14.7.2 sets no limit on a structure tree's depth or on an element's fan-out, and §14.7.5.4 none on a
parent tree array's length. Every bound the accessibility walk applies is therefore this reader's, and
a page read up to one is a prefix of what its author stated. A screen reader handed the prefix alone
presents it as the page. **A bound that cuts the answer is part of the answer**, so each one is carried
to the person beside the nodes it cut:

- **depth**: an element `MAX_DEPTH` (64) deep that still has children;
- **nodes**: the walk reached `MAX_NODES` (8192) elements with more of the page's subtree ahead;
- **children**: an element's `/K` held more than `pdf-model`'s `MAX_CHILDREN`. `identified_children`
  dropped the flag `bounded_children` already computed. `identified_children_reading` returns it as a
  `Reading`, and `identified_children` remains the prefix-only read for callers that tell nobody;
- **page route**: one of §14.7.5.4's routes from the page to its elements was cut: the parent tree's
  array, `/Annots`, an appearance's states, a form's `/XObject`, forms nested past `MAX_DEPTH`, or
  `unkeyed_widget_owners`' search. `page_elements` keeps the flag, and `elements_on_page` stays the
  set alone;
- **recovered**: the parent tree and the `/K` chain disagree, so the page was read from the whole tree.
  This is a recovery, not a cut, and it is worded as one.

Each flag is set only where its bound bites: depth only when an element past it still has children,
and nodes only when an element of the page's own subtree is still ahead. A page that fits exactly is
read whole, and every flag `false` (`StructureCut::default`) says so.

**Five booleans, not an `Option<Cut>` enum.** The finding proposed `cut: Option<Cut>`, but the five facts
are independent. One page can be both deep and wide, and a recovered reading can meet a bound in turn.
An enum would answer only one of them.

## Each hop

- **The confined protocol** writes one byte after the tagging byte and refuses unknown bits on the host's
  side. The wire's shape changed, so `MAGIC` moves to `PDFVCF26`. The move covers this byte and session
  3094's language runs, which were added without moving it.
- **The C ABI** gains `quorra_structure_cut(structure, entry, *cut)` with five `QUORRA_STRUCTURE_CUT_*`
  bits. It is a new symbol, so `QUORRA_ABI_VERSION` stays where it is. The .NET interop declares both.
- **The AccessKit publisher** adds one sentence per bound to the page's status group, the group that
  already says what was not drawn. Each sentence names what the listener is missing and the bound that
  cut it.

## Cost

One byte on the wire and five booleans on a public type, all `false` in the ordinary case: no tagged
document this project holds reaches any bound. One more length comparison per array the walk reads.
