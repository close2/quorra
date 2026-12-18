# 8486 — A CIDFont's collection is restated as the one its own embedded program states

Session 3035. Status: **accepted**.
Context: ISO 19005-2 section 6.2.11.3.1, ISO 19005-4 section 6.2.10.3.1 (as pdf-issues #77
corrects them, ADR 3582); ISO 32000-2 §9.7.3, §9.7.4.2, §9.7.5.3 (Table 118), §9.10.2 step b;
Adobe Technical Note #5176 Table 10 (`ROS`); ADR 2717 (restated where nothing reads it), ADR 8485.

## Context

`fonts/cid-system-info-agrees-with-the-cmap` refuses veraPDF's `6-2-11-3-1-t01-fail-a` and `-b`
(2b) and `6-2-10-3-1-t01-fail-a` and `-b` (4) with `READ_BY_THIS_READER`. At 2b the embedded CMap
states Adobe-Korea1-2 in its dictionary and its program, the `CIDFontType0` states
`(adobe) (Korea1)` or `(Adobe) (China1)`, and this reader holds a CID to Unicode table for Adobe-Korea1, so ADR 2717's
restatement — taken only where no reading reads the collection — would change what a CID means
here. The clause is symmetric between the two dictionaries; ADR 2717 asked which side is meant
and answered "whichever nothing reads".

The file states a third time. §9.7.4.2:

> The CIDFont program identifies the character collection by a CIDSystemInfo dictionary, which
> should be copied into the PDF CIDFont dictionary.

A CID-keyed CFF program does that with its Top DICT's `ROS`. Each of the four witnesses' programs
states `Adobe` `Korea1` `2`. At 2b that is the CMap's collection: the program that defines every
glyph the page draws numbers its CIDs in it, and the CIDFont's entry is a copy that does not match
its source. At 4 the CMap states Adobe-Japan1 and the CIDFont `(adobe) (Japan1)` or
`(Adobe) (China1)`, so the three statements name three collections and none settles the others.

## Decision

Where the requirement fails and the collection is one this reader reads, the CIDFont's
`/CIDSystemInfo` is still restated as the CMap's when the `CIDFont` embeds a CID-keyed CFF program
(`FontFile3`, bare or inside OpenType) whose `ROS` names the CMap's registry and ordering. The
written registry and ordering are then the program's own statement, copied as §9.7.4.2 asks;
nothing is chosen. What changes for a reader that read the CIDFont's label: it now reads the
collection the glyphs are defined in, so §9.10.2's third method and vertical forms may now apply
where they did not. The supplement is the CMap's, as ADR 2717 writes it. A program stating another
collection, no `ROS`, or no program keeps the refusal, by its sentence.

## Consequences

- `collections::restated` reads the `ROS` through `skrifa`; `COLLECTION_RESTATED` names both
  grounds.
- Test: `tests/archive/collection_from_program.rs` (a fixture whose program states Adobe-Japan1,
  and its control whose program states the CIDFont's collection). Fixture outputs veraPDF
  compliant at 2b and 4.
- Witnesses under `as-shown`: both 2b ones convert, veraPDF compliant; both part 4 ones keep the
  refusal, their program naming neither of the other two collections.
- Reopened by a `CIDFontType2`: a TrueType program states no collection, so ADR 2717 alone answers.
