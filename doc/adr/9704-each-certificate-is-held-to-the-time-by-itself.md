# 9704 — Each certificate of a path is held to the signature's time by itself

Status: accepted. Session 3210. Review 3201 finding T12. Clauses: ETSI EN 319 102-1 clauses 5.2.6.4 and 5.5.4; ISO
32000-2 §12.8.3.4.8, §12.8.5.3.

## Context

A path's revocation answers were folded into the worst one, and the verdict then set that one aside if it postdated the
proven signature time. An authority revoked a day after the signature thereby hid that the signer had been revoked, or
put on hold, a day before it.

## Decision

1. **`Trust::Anchored` and `Time::Established` carry `each`, one answer per certificate**, beside the worst, which stays
   what a report words. The verdict asks every answer whether it withholds the word and takes the first that does.
2. **The instant a revocation counts from is the earlier of the two the issuer states.** An `invalidityDate` after the
   revocation date no longer postpones it.
3. **`Time::usable` is the one reading of §12.8.3.4.8's three cases**, over each certificate, and a hold is a revocation
   for another reason. The best signature time, the document timestamps' chain and the applicability report all ask it.
4. Where a later document timestamp fixed the instant, §12.8.5.3 asks about a compromise "at the time when the new
   timestamp token has been applied to the document", so one dated after that leaves the earlier token usable.

## Consequences

A document timestamp whose authority's key was compromised no longer proves an instant, and the report says why.
