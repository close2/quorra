# 10420 — A profile is read where the transform a colour takes is whole, and refused where it is not

Status: accepted. Session 3376. Findings 2344-I07, I06, I09 and I10. ISO 32000-2 §8.6.5.5; ICC.1:2022 clauses 8.10.2, 10.6 and 10.10 to
10.18. Amends ADR 5958's decision 2: a tone curve past its bound refuses the profile, where it was read as the identity. Amends ADR 6245: a
kept profile is charged for its tables.

Code: `Profile::parse_reporting`, `states_a_table`, `body_of`, `lut_of`, `Profile::as_the_table_stated` (`crates/pdf-colour/src/icc.rs`), classes
`colour/icc-profile-unusable` and `colour/icc-table-passed-over`; `Profile::held_bytes`, `Profiles::keep`
(`crates/pdf-colour/src/colour/profiles.rs`), `IccSpaces` (`crates/pdf-model/src/content/icc_spaces.rs`).

## Context

A matrix profile without a tone curve was read with a straight line in its place. The result looks like a picture with the wrong
contrast, which nobody can tell from the picture the producer meant. A table was evaluated whatever its own header said of its inputs and
outputs, so one of three inputs under a four-component space dropped a component.

## Decision

**What a colour is taken through must be whole.** That is the three matrix columns with their three curves, the grey curve, or the
colorimetric table. A curve that is absent, of a type that is no curve, shorter than it says or past this reader's bound refuses the
profile, and so does a table whose inputs are not the profile's components or whose outputs are not three. Table 65 then says what is
drawn. The same holds for a table whose tag points outside the file: the profile states a table, and its matrix is not that table.

**What a colour is not taken through may be damaged.** A table for another intent, or into the profile's space, that does not fit is
passed over as though the profile did not state it, which is what ICC.1 has a reader do for one that is absent. That is said.

**The way back undoes what the way out did.** A colour taken into a blending space and out again went through the black point
compensation once and back through none of it when the profile was a matrix one. Its media white, under the absolute intent, was undone
twice. Both are now undone once, in one place.

**A kept profile is counted at what it holds.** The tags of a profile may overlap, and each is copied and parsed for itself, so a profile
can hold many times its stream. The document's table of profiles counted the stream alone, and what one page's interpretation kept was
not counted. Both now count the tables too, and each keeps 64 MiB. Which profiles are kept inside that is [ADR 10475](10475-equal-profiles-are-one-and-the-oldest-leaves.md)'s.

## What it costs

- A profile whose curve this reader did not know drew nearly right and now draws its alternate.
- A table is judged while the profile is read, by the sizes it states and without reading a value. One whose body ends early is passed over
  and said, as one whose header does not fit is. One past this reader's table bound is a cut on the document's channel, and no departure of
  the file's. Neither is judged again where the table is parsed, at the first colour that asks for it and far from the document.
- A page that names more than 64 MiB of different profiles in turn, one mark after another, reads each of them again at each mark. Nothing
  bounds that work but the length of the content: the document's budget for decoding counts the decodes it refuses, and not those it runs.
