# 9830 — An object the signed revision named and did not define is what it named it for

Status: accepted. Session 3236. Review 3235 finding C02. Clauses: ISO 32000-2 §7.3.10, §7.7.3.4, §12.8.2.2.2. Amends
ADR 9701's third decision.

## Context

ISO 32000-2 §7.3.10 has a reference to an undefined object "treated as a reference to the null object". A signed catalog
whose `/OCProperties` names such an object therefore states no layers, and an update that defines the object switches some
off without touching the catalog. The comparison took the update's word for what the object was. Written with a signature
field's entries it was signing, with a timestamp's it was disregarded at every level, with an annotation's it was
annotating.

## Decision

**An added object the signed revision already named is ranked by what it was named for.**

- Named as a member of a page's `/Annots` or a form's `/Fields`, or as a kid of one, it stands where an annotation or a
  field stands. There the update's word is enough, as it is for a member the update adds to the array.
- Named as the `/V` of such a member, it is a new signature or it is refused.
- Named only by the document security store, it is as before.
- Named by anything else, it is unclassified, and no level permits it. That includes the `/Parent` of a page or a field:
  §7.7.3.4 lets a page inherit from it, so what is supplied there is the page's. It includes an instantiated page: a
  page is one §12.7.7 adds only under a number the signed revision never named.
- **The generation counts.** An indirect object is identified by both its numbers, so a reference at another generation is
  still to nothing, and does not make the object awaited.

## Consequences

No answer changed for the 1 345 signed files at hand: none of them rests on such a reference.

Open: an object the signed revision *does* define, and that it reaches both as an annotation's dictionary and as something
else, such as its layers, is still ranked as an annotation when an update changes it. Honest annotations are reached in
other ways as well, through the structure tree and through actions, so that question needs a list of ways and not one test.
