# 8104 — A piece that leaves a field behind leaves the XFA packet

Session 2987. Status: **accepted**, built in `crates/pdf-transform/src/split.rs` (`carry_form`, `build_catalog`,
`name_what_was_left`). Clauses: ISO 32000-2 Annex K.1; §12.7.3. Context: the owner's `doc/questions/A1227`, ADR 4023,
ADR 3970, `merge`'s §K.1 reading. Answers review 2388's Y16. Test: `pdf-transform`
`form_subset::a_piece_of_a_hybrid_form_carries_no_packet_holding_the_fields_it_left`.

## Context

Split prunes Table 224's `/Fields` and `/CO` to the fields a piece's pages show (ADR 4023), so that unselected pages'
form values are never carried (A1227). The `/XFA` packet still crossed whole: a hybrid form's `datasets` holds every
field's value, so a piece of page 1 carried page 2's values, and its two copies of the form disagreed about which
fields exist.

## Decision

Where `/Fields` loses a field, the piece's interactive form dictionary carries no `/XFA`, and the catalog no
`/NeedsRendering` (a claim about the packet), with one §K.1 warning. Annex K.1 makes the AcroForm the copy that
stands — "the other entries in the interactive form dictionary shall be consistent with the information in the XFA
resource" — which is the reading `merge` already takes when it drops the packet. A piece that keeps every field
keeps the packet. `name_what_was_left` no longer names a `CARRIED` entry the piece left on purpose; it was said where
it was left.

## Consequences

Pruning the packet's own `datasets` and `template` nodes was the other way. It rewrites the producer's XML, and a
template can name a field the AcroForm no longer holds, so the two copies would still need reconciling; it is not
taken. A dynamic form (`/NeedsRendering true`) split by pages loses its XFA rendering in the piece, which the
warning says.
