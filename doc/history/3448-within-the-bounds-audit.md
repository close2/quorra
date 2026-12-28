# 3448 — What a document says, written within the bounds: an audit

2026-12-27, `pdf-viewer-audit3448`, `round-3448` at `4e5a59907`. A read-only audit; no code changed.

- **Subject.** Round 3417 (`4e5a59907`), with ADRs 10626 to 10631.
- **Result.** [Review 3448](../reviews/3448-within-the-bounds-audit.md), `3448-C01` to `C10`: 1 high, 5 medium, 4 low.
- **C01, high.** A pattern selected in a part moved into a form is placed by the form's space (ISO 32000-2 §8.7.2), so a gradient under a
  `cm` moves, in every profile, and the archive says that nothing was lost. To be mended before the patch is gated.
- **C02.** An integer in a number tree, or one that is an object of its own, is written as a real and called lossless.
- **C03.** A number changed in a page's content is not in the file's history.
- **C04.** Past 256 KB of old names the document is refused, with no word of the bound.
- **C05, C06.** The size of the forms and the comparisons of inks are not bounded.
- **C07 to C10.** Two places that keep an old name, a refusal with a wrong reason, two strings under one key, and the simulated press.
- **Held.** The profiles' choices, the counted characters, the envelope, and the tests that changed.
- **Question.** None.
- **Not covered.** What the review lists as not read, and the merge onto train AB.
- Three fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
