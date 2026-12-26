# 10378 — Every difference after a signature is placed by one admission or reported

Status: accepted. Session 3363. Findings 3362-C01, C02 and C03. Clauses: ISO 32000-2 §7.5.5 Table 15, §7.7.3.2 Table 30,
§12.5.2, §12.7.5.5, §12.8.2.2.2 Table 257. Keeps ADRs 9701, 9951, 9961, 10342 and 10358; extends 10356.

## Context

Table 257 closes its lists: "other changes shall invalidate the signature". Six readings of the comparison had each found
changes it told as nothing, and each was closed by a condition of its own. The last found sixteen. Three of them were changes
to a certified document told as a permitted save:

- a catalog written in the trailer itself was filed under object number 0, and so was the date of the same trailer, which then
  took its place;
- a page written in the page tree's own array was left out before the arrays were compared, because it is no reference;
- a signature's seal on a page was taken for a signature applied, though the form did not hold its field.

What they share is that a difference was lost on the way to being judged, or was judged as one thing and shown as another.

## Decision

1. **The comparison starts from every difference a reader could show or act on**: every object an update defined, replaced or
   freed, and every entry of the trailer that says what the document is (`/Root`, `/Info`, `/Encrypt`). Each has an identity
   of its own (`Subject`), so no two share a key. A difference inside an object belongs to that object, and one inside the
   trailer to its entry.
2. **Each starts unplaced, and only an admission places it.** `Claims` is made of all of them at once, and its one way to
   change a claim takes the subject and what it is. Forgetting a case leaves it unplaced, which no level and no right permits.
3. **An admission states what it looked at.** It answers every entry that moved from a list of the entries it lets through,
   and it says how the object stands: as a signature's value, as an annotation or a field, as an appearance, as a page or a
   page's content (`Stands`).
4. **An admission clears that and no more.** Once everything is placed, each reference an update wrote is asked where it
   stands. An object named in a place it was not admitted as standing in goes back to unplaced, and so does an annotation two
   pages list. A place this program does not know is one nothing is admitted at.
5. **A list is compared whole.** A member that is no reference is a member, compared by what it says.
6. **A signature applied is the value of a field the form leads to.** A widget outside the form shows a seal over a value that
   no list of the document's signatures holds, so nobody is asked to check it. The same is asked of a timestamp.

A change of the trailer is reported by the entry's name, not as "object 0".

## Not chosen

*A separate check for each finding.* That is what the readings before this one did.

*Judging every reference by the walk of the signed revision.* It says what an object was and cannot see where an update newly
names it.

*Refusing a second name for a container* (a page, the form, the catalog). An annotation names its page and an action its
target; the whole of what changed in a container is judged where it stands.

## Consequences

The other entries of the trailer (`/ID`, `/Size`, `/Prev`, and what a program adds for itself) are not differences: no reader
shows or does anything by them, and ADR 9701 says why `/ID` is not one.

A file whose second signature stands in a field the form does not hold is now refused at every level. Three of the held files
have such a field (3362's count); whether one of them is certified is for the census.

What an emptied store and a trailer that drops `/Info` mean waits for the owner (Q2855). The first is a claim on the store's
own objects, the second one on `Subject::Trailer("Info")`; neither is answered here.

Tests: `revision::tests::what_a_save_says_besides::a_catalog_written_in_the_trailer_is_not_hidden_by_the_date_beside_it`,
`what_an_added_page_is::a_page_written_in_the_node_itself_is_not_an_instantiated_one`,
`what_a_change_was::a_signature_the_form_does_not_hold_is_not_signing`, and `every_change_is_permitted_or_reported`.
