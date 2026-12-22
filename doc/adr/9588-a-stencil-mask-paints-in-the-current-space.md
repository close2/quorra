# 9588 — A stencil mask paints in the current space, the initial one included

Status: accepted. Session 3182. Review 3171 finding G04. Clauses: ISO 32000-2 §8.9.6.2 and §8.4.1; ISO 19005-2
and ISO 19005-4 section 6.2.4.3.

§8.9.6.2 has a stencil mask mark the page with the current non-stroking colour, as a fill does. The survey passed
over it as an image stating no colour space, so a page whose only mark is a stencil under no colour operator was
judged as painting nothing though it paints in the initial DeviceGray. **The survey records the paint a
fill would make**, for an `XObject` and an inline image alike; the rows on overprinting an ICC CMYK space, which
read the same record, see it too.

Test: `a_stencil_mask_paints_in_the_initial_space`.
