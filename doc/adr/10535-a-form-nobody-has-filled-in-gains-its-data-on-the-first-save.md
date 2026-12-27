# 10535 — A form nobody has filled in gains its data on the first save

Status: accepted. Session 3397. Finding 2318-X10. Clauses: ISO 32000-2 §12.7.8, §K.2; XFA 3.3 pages 138, 172 and 1041.

## Context

A blank hybrid form may state no `datasets` packet, or one without its `xfa:data`. The reader called the whole resource unreadable, so a
person's values were saved in the fields' `/V` alone, and §K.2's "[t]he XFA field values shall be consistent with the corresponding V entries of
the PDF field objects" was not met. An XFA reader opened the saved form empty.

## Decision

1. Such a resource is read with an empty packet in it. A merge with no data is the empty merge that XFA 3.3 page 172 describes.
2. A save that changes a field writes the packet. In the array form a new stream is named under `datasets`, before the last pair, and
   the array is written back where it stood, in an object of its own, in the form dictionary, or in the catalog. In the stream form
   the element goes in before the root's end tag, and a packet that is there gets the `xfa:data`.
3. The last pair is where §K.2 has it: "[t]he first and last packets represent the XDP preamble and postamble, begin and end tags of
   the xdp:xdp element". What a producer calls them decides nothing. That the first and last packets are those two tags is asked by
   parsing them around one empty element, so the packets joined in the array's order are one XDP after the save as before it.
4. Some forms cannot take the packet: an array whose first and last packets are not those tags, for no place in it is inside the XDP; an
   array that names a `datasets` packet that is no stream; and a form whose `/XFA` is reached through a catalog or a form dictionary that
   no update can restate. The save writes the person's value in `/V`, leaves the resource as it was, writes no stream nothing names, and
   says each field and the reason in `Written::xfa_unkept`.
5. A save that changes no field writes nothing of it.
6. A redaction that reaches such a form still removes the resource whole: it has no packet to cut.

## Consequences

`Resource::datasets_stated` says which of the three a file has. Where it has no packet, `datasets_stream` is object 0, which is no object.

What the comparison of a signed file's revisions makes of this packet is ADR 10602.

Tests: `a_blank_hybrid_form_gains_its_data_on_save` over eight shapes, `a_form_with_no_place_for_its_data_says_so_and_keeps_the_value`,
`a_blank_hybrid_form_saved_untouched_gains_nothing`,
`a_resource_without_data_is_read_with_an_empty_one`.
