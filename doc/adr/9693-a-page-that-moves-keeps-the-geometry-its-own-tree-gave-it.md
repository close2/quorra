# 9693 — A page that moves keeps the geometry its own tree gave it

Session 3209. Status: **accepted**, built in `crates/pdf-model/src/page_tree_edit.rs` (`inheritance`, `inherited_from`,
`state_defaults`, `supplies`), used by `crates/pdf-transform/src/{update,merge,split,pages}.rs`.
`crates/pdf-archive-convert/src/recovered.rs` takes `supplies` and the list of four from it, and
`crates/pdf-syntax/src/linearize.rs` holds the push-down's half. Answers review 3199's D01 and review 3242's C03.

## Context

§7.7.3.4 gives a page an ancestor's `/Resources`, `/MediaBox`, `/CropBox` and `/Rotate` where it states none, and only
then Table 31's default. A page put under another `/Parent` leaves one line of ancestors and gains another, so there are
two questions: what did it take where it stood, and what would it take where it goes. Three writers answered the first,
each with a copy of one walk, and none answered the second. An in-place insertion or replacement therefore turned or
cropped a page to the holder's root node, and said nothing.

The copies also read "states none" as "holds no such key". The page reader passes over a null, a crop box enclosing no
area and a rotation that is no integer, and reads the ancestor's (ADR 7861). A page of that shape was written upright, or
uncropped, although it had been shown turned or cropped.

## Decision

1. **One function says what a page takes from its ancestors**, `inheritance`, by the page reader's own test of each value,
   over the page reader's own depth. Every writer that gives a page a new `/Parent` calls it before the page moves.
2. **A page joining an existing tree has its defaults written where that tree would answer for them**, `state_defaults`:
   `/Rotate` 0, `/CropBox` the page's medium, `/Resources` the empty dictionary Table 31 names. Only there: a default
   nothing contradicts stays unstated, a root that states `/Rotate 0` included, so the update of an ordinary document is
   what it was, byte for byte. Over the 947 pinned files under 1 MiB one insertion and one replacement moved, into the
   file whose root states `/Rotate 180` (`issue8125.pdf`).
3. **A missing `/MediaBox` is written as the sheet the page was shown on**, where the new tree states one. The entry is
   required and has no default; the choice is this reader's own substitute, already documented (ADR 0389), rather than
   another document's paper.
4. **`merge` and `split` need no defaults.** Each writes one tree node of its own, and that node states none of the four.
5. **The push-down of §F.3.10 asks the same test.** It works over object slots, below `pdf-model`, so it holds its own
   copy (`linearize.rs`, `supplies_attribute`). It takes the four from every node, so a page whose own entry is unusable
   lost the ancestor's value altogether.
6. **A rebuilt page's ancestors are the nodes it was reached through** (ADR 9778), so `recovered.rs` keeps its own walk
   and asks `supplies` along it. A page two nodes hold takes its entries from the node it is reached through first: the
   walk records a page's node when it arrives at the page, not when it reads the `/Kids` that lists it. A page written
   directly in `/Kids` has no number to record, so the values the reader resolved are stated on it, whatever its
   `/Parent` names; the resources pages share are still written once.

## Not done

A page whose node lists it in `/Kids` and which names no `/Parent`, or another one, is shown with the values of the node
that lists it and carried with those of the node it names. Table 31 requires the entry, and no witness is known.
