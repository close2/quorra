# 10602 — The data a certified form gains are made again and compared

Status: accepted. Session 3412. Finding 3413-C02. Clauses: ISO 32000-2 §12.8.2.2.2 (Table 257), §K.2. Follows ADR 10535.

## Context

A certified form at `/P` 2 permits filling in. A blank hybrid form gains its `datasets` packet with the first value saved (ADR 10535), so
this program's own save changed `/XFA`, and the comparison of the revisions reported it as a change nobody ranks: a person who
did what the author allowed was told that the document had been altered beyond it.

§K.2 asks for more than it permits here: "[t]he XFA field values shall be consistent with the corresponding V entries of the PDF field
objects". Filling in such a form and leaving the packet out is the wrong save.

## Decision

1. The comparison does not judge the packet's content. It **makes the data again**, from the template, the settings and the locales *as
   they were signed* and from the values the fields of the form hold now (ADR 10717 says which these are), with the function a save uses (`xfa_form::datasets::Datasets::keep`).
   The update wrote filling in where the bytes are the same, and in no other case.
2. The place is held to as closely: the packets the form was signed with are all there, unmoved and unchanged, one pair named `datasets`
   stands before the last, the first and last are the tags of `xdp:xdp`, the new stream states nothing but how it is written, and
   nothing else names it. A packet or an `/XFA` stream written again keeps every other entry and was nothing but the form's.
3. What passes is `Kind::FieldFilledIn`. What does not is reported as it was before: unranked, at every level.
4. A form signed with data in it stays reported when they change. What a script or a person had there before is not known from the
   fields, so there is nothing to make again.

## Not chosen

*Reading the packet and asking whether each value agrees with a field.* A value no field shows, an element beside the data, a comment or an
attribute would each need a rule of its own, and the one forgotten would be the way in.

*Permitting a gained `datasets` packet as such.* An XFA reader shows its values in place of the fields', so whoever could write one could
show another amount under the author's certification.

## Consequences

`pdf-signature` depends on `xfa-form`, which is free of PDF and parses the packets under its own bounds. The signed form is parsed only
where an update left something unranked.

A save by another program that writes the same data in other bytes is reported as before. That says less than could be known, and never
more.

Tests: `crates/pdf-model/tests/xfa_certified_form.rs`: this program's own save over five shapes of form, once and twice; and the changes
of somebody else beside it, each of them reported.
