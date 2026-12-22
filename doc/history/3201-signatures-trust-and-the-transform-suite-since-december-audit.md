# 3201 — Signatures, trust and the transform suite audited as written since December

2026-12-22, worked in the worktree `pdf-viewer-audit3201`, on `d836292e2`. This is a read-only
audit of `pdf-signature`, `pdf-pki`, the signature notes, `pdf-transform` outside its converter,
and the `quorra-transform` command line, read against ISO 32000-2 and CLAUDE.md's principles.

Review: `doc/reviews/3201-signatures-trust-and-the-transform-suite-since-december-audit.md`.
Findings: `doc/reviews/3201-signatures-trust-and-the-transform-suite-since-december-audit/findings.json`
(`3201-T01` to `T31`: 8 high, 11 medium, 12 low). The high ones:

- an update to a certified file is ranked by the `/Type` it gives itself, or by the `/AP` of a field
  it fills, so a changed page passes at `/P` 1 or 2 (T01, T02);
- FieldMDP misses a locked field's indirect value and appearance, and the field's removal (T04);
- an update that rewrites the signature's dictionary, or breaks its own cross-reference section,
  takes the certification off and the answer is Valid (T07, T08);
- an authority revoked after the signature hides that the signer was revoked before it (T12);
- the redaction's walk does not save the text state at `q` or `Do`, so kept text moves or loses its
  font (T15), and drops a curve appended after `h`, which stays under a reported redaction (T20).

What holds: the revocation lists' own rules, the byte-range binding, the redaction's whole rewrite
and its refusal that writes nothing, split, reorder and optimise, and the command line's staging of
outputs and its guard on inputs.

None was reproduced. RFC 5280, 6960 and 3161 are not held in the tree; the three findings resting
on them say so and are low. Seven fix groups are named with their files; three follow round 3197.

No question was filed. No ledger row moved.

**Gates.** None ran. The brief makes this round read-only with no `cargo` command of any kind, and
it changed no code. No gate ran (0 of 0).
