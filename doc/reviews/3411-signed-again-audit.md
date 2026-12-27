# Review 3411 — What goes with a signature, read by somebody else

2026-12-27. A read-only audit of round 3410 (`799e4546e`; ADRs 10594 to 10596) and of its join with train AA. Worked in
`pdf-viewer-audit3411`. Nothing was built or run: the findings rest on the code read, and each names the test a fix round writes first.

Findings: [findings.json](3411-signed-again-audit/findings.json). **0 high, 1 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3411-C01 | medium | A field that waited may gain empty table entries: `/T ()`, `/Lang ()`, `/Lock ()` and others are "a signature applied" | G1 |
| 3411-C02 | low | "Shown at more than one place" is said of a signature shown at one, and beside "a signature applied" | G2 |
| 3411-C03 | low | `/DV` is asked to equal `/V`, and `/V` is not asked to be a signature | G1 |
| 3411-C04 | low | Fields below a signed field take its signature as their value, and nothing is said (stood before) | G1 |
| 3411-C05 | low | Two assertions and nine names no test needs, and two attributions that are wrong | G1 |

**The patch may be gated as it stands.** C01 is the one thing it opens that `aac262a28` refused. Its mend is one condition in
`goes_with_the_signature`, so it is better made before the gate than after.

## The doors

- **`/DV`.** The same reference as `/V`, or the same words where both are written in the field. A copy of the signature in another
  object is refused, and so is a `/DV` on a widget that states no `/V`. The signature as another field's `/DV` is refused where the update
  writes it there. By inheritance it does arrive below, but a reset leaves the same without the `/DV` (C04).
- **`Place::Value` for `/DV`.** It is reached only for a field already admitted, whose `/DV` is its `/V`. An annotation or an appearance
  named there is taken back.
- **`/DR`.** An added object it names has to be drawn by the seal, and an annotation, a page or a signature named there is taken back.
  This program reads the form's `/DR` and never a field's.
- **Empty entries.** Tables 166, 191, 226, 228, 230, 232, 234 and 235 were compared name by name with the three lists. Every name is in one
  of them, or is `/V`, `/DV`, `/Lock` or `/SV`. The lists are complete for an added field. For one that waited only `OF_NO_SEAL` is asked (C01).

## The refusal it keeps

The clause's letter is about a field and its annotations, and ADR 10596 says so. Its reason, "The location of a signature within a document
can have a bearing on its legal meaning", is about the signature, and two fields of one value defeat it as one field with two widgets does.
Table 257 permits "signing" and closes its list. Together that is enough to refuse, and no question for the owner arises.

A widget that shows nowhere is not counted. A field listed twice in `/Fields` is one object and not counted twice. A value and its copy are one
signature, rightly. One widget on two pages keeps the kind without a name. The cases where the words are wrong are C02.

## Honest updates

None was found that `aac262a28` permitted and this refuses, but for an added field whose `/DV` is not its signature, which is the ADR's
purpose. A `/DV` that stood on a waiting field and is left alone does not move, and the field is signed as before.

## The join for train AA

`on-AA.patch` applies to `f70d0fdbc`, checked against an index of its own. Its changed lines in the three source files are those of the
commit. 3391's rules hold: `INHERITED` already has `/DV`, so a locked field that takes one from above is followed to it. `Part::of_an_annotation`,
asked first in `of_an_entry`, has neither `/V` nor `/DV`. `place_what_stood` leaves a signature field's value alone.

## Whether the tests are red with their fix taken out

By reading: the `/DV`, `/DR` and `/ImgSrc ()` cases and the name of the kind are. The null cases are green without it (C05). The draft
says itself that `a_new_signature_is_no_other_fields_default_value` was green before. The arm in `written` may be taken out unseen.
The five quotations of the ADRs from clauses 12.7.4.1 and 12.7.5.5 and Annexes E.1 and I.3 are verbatim.

## Read and not read

Read whole: the diff; `claim.rs`, `part.rs`, `signing.rs`, `form.rs`, `defaults.rs`; of `revision.rs` lines 520 to 632, 1284 to 1625, 2190 to
2640, 2807 to 3120, 3225 to 3345, 4086 to 4812; the new test file; 3391's changes to `form.rs` and `claim.rs`. In part: `filling.rs`,
`reach.rs`, `what_a_change_was.rs`, `notes.rs`, 3391's changes to `revision.rs` and `part.rs`. Not read: `view.rs`, `packet.rs`, `dates.rs`,
`declared.rs`, `reading.rs`, the timestamps' code, the held files, the logs and verdict lists of round 3410.
