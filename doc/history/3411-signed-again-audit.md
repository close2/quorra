# 3411 — What goes with a signature, read by somebody else

2026-12-27, `pdf-viewer-audit3411`, `round-3411` at `799e4546e`. A read-only audit; no code changed.

- **Subject.** Round 3410 (`799e4546e`), ADRs 10594 to 10596, and its join with train AA.
- **Result.** [Review 3411](../reviews/3411-signed-again-audit.md), `3411-C01` to `C05`: 0 high, 1 medium, 4 low.
- **C01.** A field that waited for its signature may gain table entries that are empty strings, a name and a language among them.
- **C02.** The new kind says "shown at more than one place" of a signature that is shown at one.
- **C03 to C05.** A `/V` that is no signature with a `/DV` like it, a value that fields below take, and tests that need no fix.
- **The refusal** of one signature with two seals stands by the clause's reason and Table 257's closed list.
- **The join** for train AA keeps both rounds' rules.
- **Question.** None (Q2906 not used).
- **Not covered.** What the review lists as not read.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
