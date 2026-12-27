# 10535 — A form nobody has filled in gains its data on the first save

Status: accepted. Session 3397. Finding 2318-X10. Clauses: ISO 32000-2 §12.7.8, §K.2; XFA 3.3 pages 138, 172 and 1041.

## Context

A blank hybrid form may state no `datasets` packet, or one without its `xfa:data`. The reader called the whole resource unreadable, so a
person's values were saved in the fields' `/V` alone, and §K.2's "[t]he XFA field values shall be consistent with the corresponding V entries of
the PDF field objects" was not met. An XFA reader opened the saved form empty.

## Decision

1. Such a resource is read with an empty packet in it. A merge with no data is the empty merge that XFA 3.3 page 172 describes.
2. A save that changes a field writes the packet. In the array form a new stream is named under `datasets`, before the packet
   that closes `xdp:xdp`; the array is written back where it stood, in an object of its own, in the form dictionary, or in the catalog.
   In the stream form the element goes in before the root's end tag, and a packet that is there gets the `xfa:data`.
3. A save that changes no field writes nothing of it.
4. A redaction that reaches such a form still removes the resource whole: it has no packet to cut.

## Consequences

`Resource::datasets_stated` says which of the three a file has. Where it has no packet, `datasets_stream` is object 0, which is no object.

The comparison of a signed file's revisions knows no XFA packet, so it reports this change of a certified form as it reports the data of
any hybrid form saved after a signature.

Tests: `a_blank_hybrid_form_gains_its_data_on_save` over six shapes, `a_blank_hybrid_form_saved_untouched_gains_nothing`,
`a_resource_without_data_is_read_with_an_empty_one`.
