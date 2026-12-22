# 9596 — A file the conversion composes is bounded as one stream

> **Amended by ADR 9601**: the XFDF file has a bound of its own, 16 777 216 bytes read and written together.

Status: accepted. Session 3184. Review 3168 findings R04, R05, R13. Clauses: ISO 32000-2 §12.7.3 (Table 224's `/XFA`), §8.11.4.3 (`/Order`), Table 226. Builds on ADRs 4396, 9407.

## Context

Three constructions had a size that is the product of two counts in the source. An `/XFA` array may name one packet a
thousand times. A thousand fields may inherit one value. An `/Order` completed for each configuration repeats each
missing group in each. A file of a few megabytes asked for gigabytes.

## Decision

**What is composed is held to `Limits::max_stream_len`**, the length this reader allows one decoded stream: the
XFA resource, and the XFDF file both by what is written and by what is read for it. A file no reader here would
open is not worth writing.

**The entries completed into every `/Order` of one conversion are at most 2^20**, the longest one array may be.

Past either, the row is refused by name; nothing is cut short. The memberships asked once an entry (the groups an
`/Order` lists, a Type 3 font's names, the popups taken) are asked of a set.

Tests: one each in `attach` and `sites`; the XFDF file's are ADR 9601's. The set for the popups has no counted test.
