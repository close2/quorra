# 8832 — `split` reads the name trees once

Session 3079. Status: **accepted**, built in `crates/pdf-transform/src/split.rs` (`NameTrees`, `Landings`,
`carry_name_trees`). Answers review 2500's W11 for the name trees and the catalog `/Dests`. Test:
`split::tests::the_name_trees_are_read_once_per_split`.

## Context

`carry_name_trees` ran for every piece, flattening each of `merge::NAME_TREES`' ten trees again (§7.9.6) and resolving
every destination of `/Dests` and the catalog's `/Dests` to its page (§12.3.2.4). `split --each-page` of a document with
P pages and N destinations therefore cost P × N resolutions, in the worker's rayon pool.

## Decision

`NameTrees::read` runs once per split, before the pieces. It flattens each tree, resolves each destination once, and
indexes the destinations by the page they land on. A piece takes the destinations its own pages own, in the document's
order, so the order in which it carries them, and with it the object numbering, is unchanged. One check still runs per
piece: for each object-valued category, whether the closure walk copied what an entry names. Each piece's warning
names every key it left behind there, so that check is as large as the warning it answers.

Counted on the calling thread, inside a one-thread pool, for 200 pages and 2 000 destinations: before 2 000 tree
flattenings and 400 000 resolutions; after 10 and 2 000. Every piece of every one of the 947 corpus files under 1 MiB is
byte-identical before and after.

## Not done

The rest of W11: `FormSubset::of`, `structure::Carry::plan` and `source_entry` still read the field tree and the
structure tree per piece, and `Piece::map` searches `mine` linearly.
