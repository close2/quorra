# 9972 — What proves a signature changes no locked field

Status: accepted. Session 3273. Review 3272 finding C07. Clauses: ISO 32000-2 §12.8.2.4, §12.8.4.3, §12.8.5, §12.8.2.2.2.

## Context

An archive time-stamp is a signature field with a value, so a lock of `/All` saw a new covered field and called the document changed,
though §12.8.2.2.2's Table 257 leaves the document security store and the document time-stamp out of what is a change at any
level of certification. Every signature with such a lock then broke as soon as it was preserved.

## Decision

**What ADRs 9797, 9951 and 9970 leave out of a certification's account is left out of a lock's**: a store and what only it
reaches, and a time-stamp's field that shows nothing. A new field with any other value is covered by a lock that covers it.

## Not chosen

Leaving out every new signature field: a visible signature under a lock of `/All` is what the lock was set against.

## Consequences

A time-stamp whose field shows something is a change under a lock of `/All`, as it is at level 1.
