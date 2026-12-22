# 9829 — A comparison of two revisions reads each entry the file states once

Status: accepted. Session 3236. Review 3235 findings C01 and C06. Clauses: ISO 32000-2 §12.5.5, §12.7.4.1, §12.8.2.2.2,
§12.8.2.4. Builds on ADRs 9701 to 9703.

## Context

The signature report compares the signed revision with the file, and a file chooses how many fields, kids, pages,
annotations and appearances it holds and how often it names each. An added signature field's `/Kids` were followed for
eight levels with no memory of what had been entered: nine objects whose arrays name the next one thirty times are 30^8
paths, and the report did not end. Four more walks cost the product of two such counts.

## Decision

1. **Each object is entered once, and its entries are read once, however many arrays name it.** The kids below every added
   signature field are walked together; what holds a new signature is then followed back up to the fields it hangs under.
   The cost is the number of kids stated, which the file's own bytes bound. So the walk has no depth bound and is never
   cut, and there is no cut to report: §12.7.4.1 forbids limiting the range of inheritance, and a signature ten levels
   down is now found.
2. **An appearance dictionary many annotations share is one node.** The walk keeps the annotations beside the dictionary
   and not beside each state it holds. Which appearances an annotation outside a given set shows is then one pass.
3. **A field's parts are followed forward, once for each question a `/FieldMDP` transform asks**, the fields in their
   order. The first field to reach an object decides, which is the answer the set of all its owners gave.
4. **Membership in an array is asked of a set.**
5. **The tests count entries read, not time** (`revision/steps.rs`, nothing outside a test build): twice the file, twice
   the count.
6. **A bounded walk does not decide what a signature was.** The walk that lists the signed revision's signatures stops at a
   depth and a number. A signature below it that an update rewrote was called a new one, and permitted at level 2; the
   signed dictionary itself is now asked.

## Consequences

The steps counted at 100 and 200 members, before: 20 400 and 80 800 for fields that share an appearance's fonts, 20 100 and
80 200 for annotations added to a page, 10 200 and 40 400 for timestamps that share an appearance dictionary. Each now
at most doubles, within the tests' margin of a quarter. The answers for the 1 345 signed files at hand did not change.

Still the product of two counts, each needing its own fix: many changed pages that name one `/Annots`, `/Kids` or
`/Contents` array; many fields of the form that name one `/Kids` array; many fields whose `/V` is one signature, whose
octets are copied for each.
