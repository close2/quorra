# 7534 — The `datasets` writer binds through the merge and writes its Data DOM

Session 2916. Status: **accepted**, built in `crates/xfa-form/src/datasets.rs` (`Datasets::keep`, `Datasets::replay`,
`Datasets::edits`, `Datasets::rendered`, `Datasets::declarations_kept`, `through_merge`) and
`crates/xfa-form/src/template.rs` (`Template::merge_mode`). Amends ADR 2396's decisions 3 and 6; the rest of 2396
stands, and so do §7.5.6's incremental update and `pdf_syntax::Document`'s immutability: the packet is a new stream in
the update, never a change to the document read. Context: XFA 3.3 pages 136, 175, 199, 202–210 and 891; ADRs 2396,
7437, 7533. Tests: `xfa-form` `datasets::tests::a_written_packet_merges_to_the_same_bindings` (the round trip) and
`a_splice_changes_the_values_named_and_nothing_else`, whose expected packet changed (below); `pdf-model`'s
`forms_suite` hybrid saves (`xfa_datasets`, `xfa_saved_values_audit`) unchanged.

## Decision

1. **The writer binds through the merge.** `keep` merges the template with the packet under the form's own
   `mergeMode` (now kept by the template), `record`, `range` and `adjustData`, and writes a changed field's value to the
   data node the merge bound it to once re-normalisation is done (`FormDom::data_of`), in the first record's Form DOM
   (ADR 7501: the layout shows the first). ADR 2396's own direct path stays for what the merge cannot answer: a merge it
   refuses (`matchTemplate`, where page 175's direct match is the only one), an empty merge (no record, page 136), and
   a container the merge made more than one form node of, whose instance only the field's name picks.
2. **A packet written is the merge's Data DOM.** Page 205: "If the re-normalized Data DOM is subsequently written out
   in XML", the data takes the template's structure. The merge's `DataDom` lists every node appended to a group — made
   by page 199 or page 210, or one of the packet's elements moved by pages 206–209 — in the order appended; the writer
   replays it onto its overlay, a made node as new markup (a value holding the field's default, ADR 7533), a moved
   element cut from its place and its own text, with any change inside it, written after its new group's children.
   Every other byte stays the producer's, and a save that changes no field still writes no packet (ADR 2396).
3. **What it cannot write is named, not guessed** (trap 5): a field the merge bound to an attribute (page 202), which
   would need the start tag rewritten; a field the merge binds to nothing with re-normalisation off (page 891's `0`),
   where appending a value would alter the Data DOM the config forbids altering; and a move out from under a namespace
   declaration the element's new ancestors do not make, which its text may need and the splice does not carry. Each is
   named in `Kept::unkept`.

## What changed in an earlier test, by page

`a_splice_changes_the_values_named_and_nothing_else` saved `name`, `city` and `size` of a form whose data lacks `city`,
`total` and `size`. The packet now also holds `<total></total>` before `<size>L</size>`: page 209 makes a value for every
field the data lacks, in the Form DOM's order, and page 205 writes the Data DOM as re-normalised. Its `dataRef`
`$data.codes.code[1]` no longer leaves a made `codes` group: page 199's `[1]` under a group just made lies past the next
instance and is declined, its made groups taken back (ADR 7533 reading 6).

## Cost

Step 4 runs inside the merge, which runs beside the bring-up (ADR 3918), so it is priced there: `examples/xfa_merge_cost`,
release builds of `main` and of this change, over the 57 XFA documents of `doc/todo/78` section 1 this machine holds,
the least of three runs each, on a machine shared with other lanes. The merge alone has a median of 0.16 ms before
and 0.19 ms after over the 50 with a `datasets` packet; the slowest, `xfa_bug1722030_1` (18 620 nodes), 7.2 ms before
and 7.8 ms after. No form's node count or bound count changed. The writer's merge runs at a save, off the launch path.
