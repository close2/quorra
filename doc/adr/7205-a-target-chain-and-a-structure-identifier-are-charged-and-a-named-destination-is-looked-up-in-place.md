# 7205 — A target chain and a structure identifier are charged, and a named destination is looked up in place

Session 2875. Status: **accepted** and **built**. Context: ADR 7166 (its consequences name this as the
next step), ADRs 7133 and 4455; ISO 32000-2 §12.6.4.2, §12.6.4.3 (Table 203), §12.6.4.4 (Tables 204,
205), §12.3.2.4. Code: `crates/pdf-model/src/action.rs` (`stated_string_bytes`, `target_chain_bytes`),
`crates/pdf-model/src/destination.rs` (`Destination::named`), `crates/pdf-syntax/src/object.rs`
(`Dictionary::get_bytes`). Tests: `pdf-model` `syntax_suite` `hostile_walks::a_target_chain_*`,
`a_shared_structure_identifier_*`, `a_destination_named_by_every_action_*`.

## Context

ADR 7166 left two strings per action outside the walk's `model/action-name-bytes` allowance: a
`GoToE`'s `/T` chain and a destination named by string. Read against the code, they are three cases,
and they are not alike:

- **The `/T` chain is held.** `child_step` decodes each `/R /C` step's `/N`, or its `/P` and `/A`, into
  the `TargetStep` the action keeps, and a chain has up to `MAX_TARGET_DEPTH` (32) steps — already
  bounded: a chain still going at the 32nd step is refused, never shortened. So one action holds up to
  32 strings, and 255 actions naming one chain of mebibyte names held 255 × the chain.
- **A `GoToR`'s `/SD` identifier is held.** `remote_go_to` copies the first entry of Table 203's `/SD`
  into `structure_destination`. ADR 7166 did not list it; it is the same shape.
- **A destination named by string is not held.** A `GoTo`'s `/D` is looked up (§12.3.2.4) and the
  resulting `Destination` keeps a page reference and a view, no byte of the key. A `GoToR`'s or
  `GoToE`'s `/D` is kept as the file's `Object`, whose string shares the parsed bytes (`Arc`) rather
  than copying them, for the target document to resolve. The one copy was transient: the catalog
  `/Dests` lookup built a `Name` from the key before asking the dictionary.

## Decision

1. **The chain is charged as it is decoded**: `target_chain_bytes` follows `/T` exactly as far as
   `embedded_go_to` does — at most `MAX_TARGET_DEPTH` steps, stopping at a step whose `/R` it cannot
   read — and charges each `/R /C` step's `/N` where it is a string, else its `/P` and `/A` strings.
   The depth bound stays the one the reader already has; the charge adds no second one.
2. **The `/SD` identifier is charged** its stored bytes, beside the `GoToR`'s `/F`.
3. **A named destination is charged nothing, and its one copy is removed.** ADR 7166's third decision
   is the rule: a charge for bytes not decoded is not this allowance's unit. The `/Dests` lookup now
   borrows the key (`Dictionary::get_bytes`, a lookup by a name's decoded bytes, which need not be
   UTF-8), so no byte of it is copied, at any of `MAX_INDIRECTION`'s hops either. The name-tree
   lookup already compared the key in place.

## Consequences

- Every string an action reads into what it keeps is now charged to the walk's one allowance; what is
  left uncharged is compared, never held.
- The comparison itself is processor time, bounded by `MAX_ACTIONS`, `MAX_INDIRECTION` and the name
  tree's own walk, and not by this allowance.
- Tests: with `target_chain_bytes` and the `/SD` charge reverted, each child aborted at its 64 MiB
  counted ceiling; the named-destination test performs all 255 go-to actions with no cut.
