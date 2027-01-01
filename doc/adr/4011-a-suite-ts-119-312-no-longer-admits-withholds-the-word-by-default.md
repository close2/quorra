# 4011 — A suite ETSI TS 119 312 no longer admits withholds the word by default

Session 2361, a clause round. Status: implemented, amended by ADR 11615 (clause 8.4's paragraph under Table 6, and the
words for a method that only ran out). Rows: §12.8.3.4.5. Context: ADRs 1085, 2896,
2834, 4003; `doc/questions/Q1172`, `doc/questions/A1172`; review 2319 finding G09; ETSI EN 319 102-1
clause 5.1.4.3; ETSI TS 119 312 V2.1.1 clause 3.4, Tables 1 to 7 and Annex A's introduction.

## Context

The tree assessed every suite against TS 119 312 (ADR 2896) and printed the result only inside the
EU report, so an MD5, SHA-1 or 1024-bit RSA signature anchored at a company's own authority reached
*locally valid* with no word about its suite. The owner answered Q1172 with option 2: the
assessment beside every anchored signature, a suite phased out by the best signature time refused
by default, and a `TrustPolicy` setting to relax it.

## Decision

- **What withholds** (`ts_119_312::Issue::withholds`): an issue about the signature's own suite —
  Tables 1, 2, 3, 4, 6 and 7 — that is either *not listed* or *phased out by the best signature
  time*. Annex A's introduction says the algorithms of the referenced documents that are weak or
  broken are left out of its tables, which is where MD5, SHA-1, RIPEMD-160 and a modulus under
  1 900 bits stand; so the owner's "phased out" is read as covering an unlisted component too. This
  is a reading, recorded as one: the same introduction says algorithms an issuer or user may add
  are not listed either. A phase-out passed only by the validation instant, clause 7.3's length
  rule and clause 9's periods are reported and do not withhold: the first is a signature made while
  the mechanism was admitted, and the others qualify a recommendation or concern other keys.
- **Where**: `Verdict::under_suites`, after `under_policy`, can withhold and never grant, naming the
  first issue as `Reservation::SuiteNotAdmitted`. `viewer_core::notes` asks `Report::of` for every
  `Valid` before the constraint, so a withheld word still has its assessment said beside it, and a
  locally valid one gets the suite sentence citing TS 119 312 rather than REQ-4.5-01 h).
- **The setting**: `pdf_signature::verdict::SuiteConstraint` (`PhasedOutWithheld` by default,
  `PhasedOutAccepted`) as a new `TrustPolicy::suites` field, not carried beside the lists as ADR
  4003 carried `Rules`: the rules apply only with trusted lists, and this applies to every anchored
  signature. The owner's audit tests write `TrustPolicy` as literals; they gain the field at its
  default, compile-only. It crosses the confined protocol as one byte, an unknown value refused.
  `--accept-phased-out-suites` (every window) and `quorra_settings_accept_phased_out_suites` (the
  ABI) set it, and a relaxed host is said in the anchors' note.

## Consequences

TS 119 312 Table 6 phases a 2048-bit RSA modulus out at the end of 2026, so from 2027 every 2048-bit
signature without a timestamp proving an earlier time is withheld by default. The owner's
`pades_report_spec_audit` runs its fixture at a 2027 clock and expects *locally valid*; it now
fails, and `doc/questions/Q1286` asks which of the two gives way. The token's own suite (a
time-stamp token's signature) is not yet held to the constraint.
