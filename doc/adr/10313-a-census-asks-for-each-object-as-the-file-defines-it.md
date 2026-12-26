# 10313 — A census asks for each object as the file defines it

Status: accepted, 2026-12-26. Context: ISO 32000-2 §7.3.10, §7.9.4; ADR 4015. Code: `crates/pdf-model/tests/dates.rs`,
`crates/pdf-model/tests/actions.rs`.

## The question

The census of date strings was red: 1510 strings conform to §7.9.4 where its floor is 1514. No date is read differently than it was. Four dates are
no longer reached, for two reasons, and both changes were right:

- **Three, since commit `da62480cb`.** §7.3.10 names an object by its number and its generation, and a reference at another generation is a
  reference to null. The census asked for every object at generation 0. `freetexts.pdf` defines object 1, and `issue12337.pdf` object 997, at
  generation 2.
- **One, since commit `68a097fd0`.** A rebuild steps over stream data (ADR 4015). `poppler-742-0-fuzzed.pdf` spells one `endstream` wrongly, so the
  data runs to the next one and the object between them, with its date, is part of it. The standard says nothing of a file damaged like this.

Looking for the four showed a larger hole. The census asked for the objects from 1 to the *number of entries* in the table. A file whose numbers
have gaps has objects above that, and an update puts its own there. They had never been read.

## Decision

The census asks for the numbers the table holds, each at the generation the file defines it at (`Document::defined_id`). It reads 1674 strings
instead of 1541: 1642 conform and 32 do not. The floor goes from 1514 to 1642. The ceiling goes from 31 to 32 over 133 strings more: the new one is
`D:-001-1-1-1-1-1-00'30'` in `inks.pdf`, whose fields hold minus signs where §7.9.4's layout has digits.

The counts of page and annotation triggers in `actions.rs` are taken over the same objects.

## What was not done

The floor was not lowered to 1510. That would have recorded the holes as the truth.
