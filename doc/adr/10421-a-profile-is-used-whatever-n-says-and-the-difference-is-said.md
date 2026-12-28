# 10421 — A profile is used whatever `/N` says, and the difference is said

Status: accepted. Session 3376. Beside finding 2344-I06. ISO 32000-2 §8.6.5.5, Table 65. Keeps the reading in ADR 1001 that `/N` is read
only where the profile is not, and adds the report.

Code: `ColourSpace::read_profile` (`crates/pdf-colour/src/colour/parsing.rs`), class `colour/icc-components-mismatched`.

## Context

Table 65 says of `/N`: "This number shall match the number of components actually in the ICC profile." It says nothing of what a reader
does where the two differ. The profile was used and nothing was said, so a three-component profile under `/N 4` read the first three of
four numbers in silence.

## Decision

**The profile is used, and a stated `/N` that is not its count is said.** Table 65 gives the alternate for a space whose profile "is not
supported", and a sound profile is supported whatever the entry beside it says. An absent `/N` is not this difference.

## What was not done

**The alternate is not drawn.** The content's operands may have been written for `/N`, and then the alternate is the space they are in. They may
as well have been written for the profile, and nothing in the space says which. The clause ranks the profile first and gives no exception.
ADR 2099 rests on the same reading: the converter restates `/N` from the profile because the page draws the same on both sides of it.

## What it costs

A page whose operands were written for `/N` is drawn through the profile from the first of them, as before. It is said, and content that
gives more numbers than the profile takes is reported on its own as well.
