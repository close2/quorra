# 3272 — The signed-change fixes, attacked

2026-12-24, `pdf-viewer-audit3272`, `round-3272` at `140dc45f6`. A read-only audit; no code changed.

- **Subject.** Rounds 3268 and 3271's written fixes, from the attacker's side: a changed signed document that reads as unchanged, and
  a redacted file that still holds what was covered.
- **Result.** [Review 3272](../reviews/3272-the-signed-change-fixes-attacked-audit.md), `3272-C01` to `C20`: 11 high, 6 medium,
  3 low. All by reading.
- **The first to fix.** C01: an update files an object in an object stream whose stated place is the old object's. The comparison
  sees no change at any level. The base refused such an update; ADR 9961 leaves it out.
- **Signatures.** C02 to C04: three more ways for unchanged places to hold changed content. C05: a timestamp's widget that paints
  the page. C06 and C07: a lock that misses the form's defaults, and one the archive timestamp breaks.
- **Redaction.** C08 to C10: a pattern's image stays where a stencil shows it, where a form paints it, and under a stroke that
  sets the clip. ADR 9964's own measure held.
- **Field values.** C12: an import takes a signature off, as a script did before ADR 9965.
- **Second pass, redaction.** C13: an annotation drawn outside its `/Rect` stays. C14: what the removal restated is not searched for
  the removed words. C15 to C17: a header cell's `/Short`, a removed note's words, a mesh with extra `/Decode` pairs.
- **Second pass, signatures.** C18: a store that costs the comparison a product. C19 and C20: three tests that pass without their
  fix, and eight sentences of the records with no test. None of nine high findings was refuted when attacked again.
- **Policy rules.** No finding.
- **Question.** None.
- **Not covered.** The FormCalc and XFA data changes past their diff.
- Six fix groups; two pairs share a file and go one after the other.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
