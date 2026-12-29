# 11113 — A time stamp is nobody's signature, and says why its time is not known

Status: accepted. Session 3465. Findings F3, F5 and F6 of session 3460. Clauses: ISO 32000-2 §12.8.5, §12.8.1 (Table 255); RFC 3161 section 2.3.

## Context

The report went over a document time stamp as over a person's signature: *signed by an unnamed signer*, and then *not called valid*, because
the certificate's extended key usage names only time stamping. RFC 3161 section 2.3 demands exactly that of it. Every long-term file ended so on
a refusal. Where the stamp's authority was not among those named, the reason given was that nobody had named one. And each instant was
said in seconds after the epoch.

## Decision

1. A time stamp is introduced as an authority's word about a moment. What its digest and its key come to is said as before.
2. **The verdict is not asked of it.** Whether its authority is one to believe is asked once, for the purpose its certificate has, among
   the document's time stamps.
3. Where the outermost stamp establishes no instant, the step that did not hold is said. *None of those timestamps* is said only where none does.
4. An instant is said as a date and time of day in UTC. The count of seconds stands beside it where a verdict or a key's end is told, since
   a certificate's validity is reckoned in it.

Tests: `a_document_time_stamp_is_not_judged_as_a_persons_signature`,
`a_time_stamp_of_an_authority_nobody_named_is_not_said_to_lack_any` and `the_instant_of_a_verdict_is_a_date` in
`viewer-core/tests/signature_binding.rs`.
