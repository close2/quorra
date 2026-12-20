# 9038 — A signed range ends only where an update of the file's chain ends

Session 3105. Status: **accepted, built** (`pdf-signature`'s `Signature::signed_end` and
`Signature::an_update_ends_before`). Context: review 2387 finding Y31; ADRs 3230, 3937; ISO 32000-2
§7.5.5, §7.5.6, §12.8.1.

## The question

§12.8.1 ends a signed range "to the end of the "%%EOF" comment, possibly followed by an optional
EOL marker, terminating the incremental update that adds the digital signature dictionary to the
document". `signed_end` asked only the first half: whether the last signed bytes read `%%EOF`. A
string after the signature dictionary holding `%%EOF` and a LINE FEED, with the range stopping just
after them, passed. `covers_its_revision` then excused the tail, `Binding::of_range` found nothing
unbound, and an approval signature with no transform had nothing else to stop the word: the rest of
its revision, the cross-reference section and trailer included, was parsed and under no digest.
A hand-built file confirmed it (`an_end_of_file_marker_inside_a_string_does_not_end_the_signed_revision`).

## The decision

- **A range that leaves a tail must also end after a section of the file's chain.** §7.5.6 has an
  update append its objects, then a cross-reference section, then a trailer, so the marker that
  terminates an update follows that update's section. `an_update_ends_before` asks whether a
  section `xref::sections` names (the chain from the last `startxref` through `/Prev`) begins at or
  after the signature value, where the last `/ByteRange` pair starts, and before the range's end.
  Bytes reading `%%EOF` with no such section between the value and them answer `SignedEnd::Elsewhere`.
- **A range that ends the file is not asked.** Nothing follows it to be unsigned, and a recovered
  file's whole-file signature keeps ADR 8673's reading.
- **The fix is in `signed_end`, not in the comparison's refusals.** The review proposed treating
  `PrefixNotADocument` and `NotARevisionBoundary` as a range shortfall in `viewer-core`. Which of
  those a planted prefix produces depends on where the previous `startxref` falls; the clause's
  condition is about where updates end, and `signed_end` is what every caller (the binding, the
  comparison, the timestamp chain, `pdf-archive`'s check) already asks.

## The cost

The chain is walked again for each range with a tail, under `Limits::default()`: verification, not
the launch path. A file whose chain cannot be walked, or is cut by the default bounds, names no
section, so its range with a tail is refused (`StopsInsideARevision`) rather than believed; the one
who gains from a walk failing is whoever wrote the unsigned bytes. A single-revision linearised
file whose only section past the signature value is missing would be refused the same way.
