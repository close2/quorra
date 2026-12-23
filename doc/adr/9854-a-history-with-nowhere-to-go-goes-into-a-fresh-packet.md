# 9854 — A history with nowhere to go goes into a fresh packet

Status: accepted, built in `prepare/metadata.rs` and `with_a_packet_that_takes_the_history`
in `crates/pdf-archive-convert/src/lib.rs`.
Context: finding 3239-M16; ISO 19005-2 section 6.6.6, ISO 19005-4 section 6.7.5; ADRs 3141, 9853.

## The question

A repair that loses something is written into the document packet's `xmpMM:History`. A packet may be
well formed, and refused by no row, and still give that entry no place: the history is text and not a
sequence, a sequence is written self-closing, the packet has no element an entry could stand in. The
document was then refused although every repair it needed was authorised, and no answer in any profile
could change it.

## The ways

- **Refuse.** The worst outcome, for the want of a place this program needs and the file does not.
- **Convert without the entry**, naming it in the report alone. The file no longer says what was done
  to it, which the parts ask for where a file is changed; a reader of the file never sees the report.
- **Rewrite the producer's history as a sequence.** What a history that is not a sequence says cannot
  be read as events, so its entries would be invented.
- **A fresh packet that states what this conversion determined and wrote, the entry in it**, chosen.
  What the producer's packet said and the fresh one does not is a metadata loss, and there is already
  a row, a loss and an answer for it: a packet that cannot be used at all.

## Decision

1. Where what cannot take the entry says nothing (a packet with no property, an empty history), it is
   replaced by one that can, under every profile: nothing was said, so nothing is lost.
2. Otherwise the document is decided a second time with the well-formed-packet row held as failed, and
   that row's answer applies: `metadata-packet` discarded, or the packet kept on a page or as an
   attachment. The report's `because` names the properties the fresh packet does not carry.
3. The second decision stands only where it converts what the first refused. A document whose packet
   takes its entries is decided once.

## What is left of ADR 9818

Its five rewrites were made without their entry where the packet took none. Two of the three shapes it
names say nothing (a History that is an empty element, once or twice), so point 1 gives them their
entry and the report no longer has to say it is absent. What is left is a History that says something
in no sequence. There the five still stand without their entry, named in `absent_from_the_history`: the
fresh packet would hold the entry and cost the producer's metadata, which ADR 9818 weighed and refused,
and a document that converts without that loss is not made to take it.

## Per profile

| profile | before | now |
|---|---|---|
| `as-shown`, `at-least-a-scan` | refused | converts; the packet on a page, or dropped by name where no page can carry it |
| `state-every-loss`, `no-data-loss`, `keep-everything`, `only-metadata-loss` | refused | converts; the packet kept as each profile's row states |
| `refuse-any-loss`, `derive-attachments`, `factur-x` | refused | refused, naming `metadata-packet`: none of them takes that loss |
| all nine, where point 1 applies | refused | converts, no loss |

## Cost

The decision stage runs twice for such a document and once for every other. The well-formed row is
printed as answered for a packet that is well formed; the reason beside it says what the packet could
not do.
