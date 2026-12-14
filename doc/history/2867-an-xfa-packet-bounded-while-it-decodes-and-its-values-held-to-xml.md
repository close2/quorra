# 2867 — An XFA packet bounded while it decodes, its written values held to XML's characters

Lane 6 (audit), in `pdf-viewer-lane6`, branch `round-2867` from `main` at `1f9c91d5b`. A conformance flake and three
medium findings of review 2318 (Q025): X02, X07, X16.

**The flake.** `hostile_shapes::a_body_past_its_processor_time_is_named` spun 400 ms of wall time and expected more
than 50 ms of processor time; a child scheduled less than an eighth of the processor fails it. Reproduced pinned to one
processor beside eight spinners: 5 of 5 failed ("400 ms of spinning is past 50 ms"). The body now spins on the
harness's own clock (`processor_time`, made crate-visible, `/proc/self/stat`) until 250 ms of processor time, five
times the bound; where the platform gives none the body returns and the assertion is not reached. After: 20 of 20
pass under the same pinned load.

**X02 (ADR 7141).** `decoded_packet` and the array form's concatenation decode through `Document::decoded_within`,
the packet bound as ceiling (each array packet within what the whole has left). A decode stopped there is the new
`PacketError::DecodesPastBound { packet }`; the length is unknown, so not `TooLarge { bytes }`. The length check stays
for a decode the memo already held. Test `xfa::tests::a_packet_that_inflates_past_the_bound_is_stopped_while_it_decodes`
(a 33 KB hex+Flate stream inflating to 32 MiB + 1, both forms; half the bound decodes, the control).

**X07 (ADR 7141).** XFA 3.3 page 417: a value outside XML 1.0's `Char` "cannot be loaded from or saved to an XML data
document". `xml::first_unwritable` holds the production; `keep_one` names such a field in `unkept` with its code point
before resolving its binding. Not replaced: a replacement writes a value other than `/V` (§K.2). Test
`datasets::tests::a_value_xml_cannot_hold_is_named_not_written` (U+0001, U+FFFE named; a tab beside them written).

**X16 (ADR 7141).** `MAX_VALUE` (4 096 characters) at `canonicalize`'s entry, `MAX_STEPS` (2^20 walk positions,
refused by name), a predefined body held to `MAX_PICTURE`, and page 1177's expanding `8` a loop over the digit run,
longest first, in the recursion's order. Tests `picture::tests::{a_date_clause_of_spaces_ends_in_bounded_work,
an_expanding_eight_reads_a_long_fraction_without_recursion (256 KiB stack), a_predefined_body_is_held_to_the_picture_bound}`.

**Queue.** 2318-X02, X07, X16 FIXED r2867 (ADR 7141; tests above). §K.2 stays `implemented`, five tests added.
No stamp owed; no owner audit file edited.

**Gates.** `final.sh` over `xfa-form`, `pdf-model`, their 31 reverse dependencies and `conformance`, one run, stamps
equal: fmt 0, clippy 0, clippy_support 0 (the support file's other includers), bins 0, windows 0, nextest 100 (9683 of
9687), audit-diff 0, doc 0, conformance 100, fuzz 0, model_corpus 0, raster_golden 0, drawn_while_read 0. Nextest's
four and conformance's were conformance alone: this placeholder, and three citation gates on new comments (XFA 3.3
quoted in `xml.rs`, `/V` and §K.2 in `xfa-form`), rewritten as paraphrase. Recheck on the final source, stamps
equal: fmt 0, clippy 0 (`xfa-form`, `pdf-model`), `xfa-form` nextest 0, doc 0, conformance 100 (this placeholder
alone, 539 of 540). Conformance reran on this record.

**Left.** (1) `picture::format`'s value is not held to `MAX_VALUE`. (2) X10, the rest of G4.
