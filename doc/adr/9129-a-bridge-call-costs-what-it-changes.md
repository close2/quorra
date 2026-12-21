# 9129 — A bridge call costs what it changes, not what the document holds

Session 3116. Status: **accepted, built** (`pdf-script`'s `engine/annotations.rs` `write`,
`engine/members.rs` `switch`, `engine/choices.rs` `rewrite`, `engine/mod.rs` `Table::annotation_at`,
`Table::layer_at`, `index_of`; tests `pdf-script` `tests/bridge_cost.rs`). Review 2487's H06.
Context: ADR 1700, ADR 1626, ADR 5927, `CLAUDE.md` principles 2 and 3.

## The question

The wall check runs between a script's slices, so a native call doing work in proportion to the
document is invisible to it until the call returns. Every write of an annotation's `hidden`,
`popupOpen` or `contents` cloned the document's whole annotation list, and every `OCG.state` write
the whole layer list, though only the run's first copy was kept; each then searched the list for its
item. `setItems` mapped the old selection to the new list with a search of the list per selected
label.

## The decision

- **The list as it was is copied only for the run's first change**, which is the copy the rollback
  keeps; the run asks the record first whether it already holds one.
- **The item is found by an index** of the list by (object number, generation), made at the first
  write that needs it and dropped whenever the realm is told the document again; the rollback
  restores the same items in the same order, so the index stays true of the list it restores. The
  first place wins where two items share an identity, as the search from the start did.
- **`setItems` indexes the new list by label once**, keeping each label's first place.

The tests compare the loop that writes with the same loop reading, and the rewrite of a full
selection with the rewrite of an empty one, and ask within three times and 20 ms, as ADR 5927 did.
The review's figure — the loop finishing inside a field event's 100 ms — is not the claim, because on
this machine `getAnnots` of 20 000 annotations takes about two seconds and a bare loop of 20 000
iterations more than 100 ms: the interpreter's cost, which no bridge change reaches. Plant, on the
bridge before the change: hiding 20 000 annotations took 62.2 s against 0.66 s of reads, switching
20 000 layers ran past the widened 120 s wall, and the full rewrite took 2.63 s against 52 ms. After:
656 ms against 576 ms, 133 ms against 484 ms, and 50 ms against 56 ms.

## Cost

Two optional maps on the realm's table and a helper that builds one.
