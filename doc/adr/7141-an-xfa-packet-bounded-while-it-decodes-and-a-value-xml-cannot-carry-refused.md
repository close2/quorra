# 7141 — An XFA packet bounded while it decodes, a value XML cannot carry refused, and a picture's match bounded by its value

Session 2867. Status: **accepted**, built in `crates/pdf-model/src/xfa.rs` (`decoded_within_bound`),
`crates/xfa-form/src/packet.rs` (`PacketError::DecodesPastBound`), `crates/xfa-form/src/xml.rs` (`first_unwritable`),
`crates/xfa-form/src/datasets.rs` (`keep_one`) and `crates/xfa-form/src/picture.rs` (`MAX_VALUE`, `MAX_STEPS`).
Context: review 2318 findings X02, X07 and X16; ADR 5687 (`Document::decoded_within`); ISO 32000-2 §K.2; XFA 3.3
pages 126, 417 and 1177.

## X02: the packet bound is held while the packet decodes

`MAX_PACKET_BYTES` (32 MiB) is a decompression-bomb bound, and it was compared after `decoded_stream_data` had inflated
the packet to the document's own stream bound, a gibibyte. A packet now decodes through `Document::decoded_within`
with the bound as its ceiling, and the array form's packets each within what the whole has left. A decode stopped
there has no known length, so it is a variant of its own, `DecodesPastBound { packet }`, not `TooLarge { bytes }`,
whose number would be invented. The length check after the decode stays: the document's memo hands out a decode it
already holds whatever its length. The ceiling is the filter chain's, which charges every stage's output (ADR 3949),
so a chain of a hexadecimal and a Flate stage stops a little before the inflated bytes reach 32 MiB: the bound is on
the work, which is what principle 3 asks of it.

## X07: a value outside XML 1.0's `Char` is named, not written and not replaced

XFA 3.3 page 417 restates XML 1.0 §2.2's `Char` production and says a value holding anything else "cannot be loaded
from or saved to an XML data document"; a character reference is held to the same production, and page 126 forbids NUL
outright. So no spelling exists. Writing it raw leaves a packet no conforming reader opens, which loses every field's
XFA data, not one. Replacing it (U+FFFD, or dropping it) writes a value other than the field's `/V`, which §K.2 asks
the packet to agree with, and does so silently. The derived answer is the writer's existing one for a value it cannot
write: the field is listed in `Kept::unkept` with a sentence naming the character, the other fields are written, and
the packet stays well-formed. This is a reading, not a choice; it is recorded here because the replacement is the
convention a reader may expect.

## X16: the match is bounded by the value, not only the picture

The picture is held to 512 bytes; the value, a field's `/V`, was not. Three bounds, each a hostile-file bound and not
a reading (principle 3), each refused with a sentence that becomes the field's unkept reason:

- **`MAX_VALUE` = 4 096 characters** at `canonicalize`'s entry. A picture's value is a date, a time, a number or a short
  mask; a value past four thousand characters under a picture is not one a person entered. Cost: a field that really
  holds such a value under a picture is unkept, said by name, rather than written.
- **`MAX_STEPS` = 2^20 positions** of the backtracking walk. A date or time clause's failures cannot be remembered
  by position (its validity is decided once the whole clause is read), so a dozen `*`s against forty spaces would
  try some 10^10 splits. A numeric or text clause, memoised, needs at most tokens × characters × eight positions, far
  below the budget for any picture and value inside their own bounds that a form uses.
- **A predefined body** (`date.medium{}`) comes from the `localeSet` and is held to `MAX_PICTURE` as a picture is.

Page 1177's expanding `8` reads every fraction digit there is; it was a recursion of one frame chain per digit, and
is now a loop over the run of digits, longest first, each length then taking the token's own choices, which is the
order the recursion tried them in.
