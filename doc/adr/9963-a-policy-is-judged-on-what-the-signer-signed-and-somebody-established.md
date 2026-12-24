# 9963 — A policy is judged on what the signer signed and somebody established

Status: accepted. Session 3271. Audit 3270 findings C10 to C15. Clauses: ISO 32000-2 §12.8.3.4.4; ETSI EN 319 122-1 clauses
5.2.9, 5.2.10 and 5.3; ETSI TS 119 172-2 clauses 4.13, 4.22 and 4.24; ETSI EN 319 102-1 clause 5.2.6.4. Amends ADRs 2714
and 2781.

## Context

A signature policy's constraints are reported one by one as met, broken or not evaluated, and a broken one withholds the
word *valid*. Six of the answers rested on something nobody had signed, or on part of what there was to read.

## Decision

1. **The signing period, the timestamp delay and the caution period are judged at a signature timestamp's time only once
   the host has established the token** (`timestamp::signature_timestamp_established`): its signature verifies and its
   authority leads to an anchor. The attribute is unsigned. Until then the constraint is not evaluated, and says which
   time the token states. The same time stands in for a host's clock only on the same condition.
2. **Each distinct set of trust points is searched for itself.** Two signing-certificate rules that name different trust
   points are two conditions. At most four sets are searched for one signature; a rule past them is not evaluated. What
   constrains the algorithms along a path is judged on the first rule's.
3. **The full path is carried where the signature carries each certificate of it**, the trust point aside. A trust point
   may state the path itself, and a path built from the policy's certificates says nothing of the signature's.
4. **The policy store is held as its own result.** It is unsigned, so one that cannot be read is reported as that, and the
   identifier, the notices and the signer's qualifiers stand. Where both name a specification, the signer's is said; the
   store's is what its own document is read by.
5. **An attribute not found among attributes read only in part is undecided**, whether the policy requires it, prohibits
   it or selects its rules by it.
6. **Every status an OCSP response states of one certificate is an instance of its own**, and the latest issued decides,
   as between two responses.

## What the standard leaves open

TS 119 172-2 does not say which path an algorithm constraint is about where two signing-certificate rules apply. If either
is broken so is the policy, so the first is as good as any for the rest.

## Not chosen

Reporting a broken signing period on an unestablished timestamp, as the stricter answer: anybody can add a token that
states 1990 to an honest signature.

## Consequences

With no trusted authority supplied, no signing period is met or broken, and a policy's path has no instant to be validated
at unless the host gives one.
