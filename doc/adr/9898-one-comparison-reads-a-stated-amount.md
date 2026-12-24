# 9898 — One comparison reads a stated amount, and what is past it is not permitted

Status: accepted. Session 3251. Review 3236 findings S02 and S03. Clauses: ISO 32000-2 §12.7.4.2, §12.8.2.2.2, §12.8.5.
Extends ADR 9829.

## Context

ADR 9829 has each entry read once. Some are read once for each object that names them. One `/Annots` array may be named
by every changed page, one `/Kids` array by every field, one `/Contents` string by every signature. The product of the
two counts is the file's to choose, and grows with the square of its size. A field's fully qualified name repeats its
parent's at each level, which is the same product.

Separately, the signatures the signed revision held were listed by a walk with bounds. One past a bound was then "new"
when an update gave it a field, and the update passed for a signing.

## Decision

- **What can be shared is read once.** A `/Kids` array of its own is entered for the first field that names it, a
  signature dictionary is read once in each state, and its octets are shared rather than copied.
- **What is asked anew for each page has an allowance.** One comparison reads 2^30 bytes of page content, or 2^24
  members of arrays, or a mixture. After the first refusal nothing more is read, so the answer does not depend on which
  of two arrays is longer.
- **Names have a total** of a thousand bytes for each field the walk admits, and signatures one of 2^28 octets.
- **A total that was reached is a cut**, which no level and no right permits.
- **A signature is new only where the signed revision's own object of that number states none**, whatever the walk
  listed.

## Consequences

A signed file past a bound is answered as one whose changes could not all be judged. The bounds were set by what they
let a hostile file cost, and the census of signed files (ADR 9829) has to show that no honest one meets them. The
resources an added page shares with a template are still compared once for each pair, which remains to be bounded.
