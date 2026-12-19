# 8831 — `update`'s carry counts nesting and follows references from a work list

Session 3079. Status: **accepted**, built in `crates/pdf-transform/src/update.rs` (`Carry::value`,
`Carry::number_depth_first`, `MAX_NESTING`). Answers review 2500's W13, first half. Test: `update::carry_tests`.

## Context

`Carry::value` brings an incoming document's objects into an incremental update (§7.5.6). It recursed through
references with one depth counter for nesting and reference hops together, cut at 257, which is the parser's nesting
bound. A reference cost two levels, one for the hop and one for the dictionary entry. So a valid chain of about 128
objects (beads by `/N`, replies by `/IRT`, actions by `/Next`) was cut to §7.3.10's null past that point, and nothing
said so.

## Decision

1. **Nesting is counted per object**, from 0, under `MAX_NESTING` (257), which keeps its reason: the parser admits
   nothing deeper inside one object.
2. **References are followed from a work list.** The map of numbered objects is the visited set, so a cycle ends and a
   chain of any length is carried whole, with no stack. The number of objects is bounded by the incoming document's own
   object count, and no separate bound on hops is needed.
3. **The numbering stays depth-first.** A first pass walks the references with its own heap stack and numbers each
   object in the order the recursion did. The rewrite then reads only the map. A breadth-first numbering would renumber
   every carried object, and 412 of 947 corpus insertions changed bytes that way. With this pass, every deterministic
   insertion is byte-identical. The two that differ are encrypted, and they differ between any two runs: random IVs and
   the second `/ID`.

Before: a ring of 2 000 beads carried 129 objects with one cut, and a chain of four objects whose links sit 100 arrays
deep lost its third link. After: 2 000 objects, no cut, and every link.

## Not done

The finding's second half: the carry does not stop at an incoming page or page-tree node outside the inserted block, as
`merge`'s map does (ADR 0821). An annotation's `/P` naming another page carries that page and the incoming tree as
unreachable objects. Before this change the depth cut hid that silently for trees more than about 128 hops deep. It is
now carried whole, which is visible and no worse.
