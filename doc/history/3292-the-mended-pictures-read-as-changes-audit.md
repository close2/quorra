# 3292 — The mended pictures, read as changes

2026-12-24, `pdf-viewer-audit3292`, `round-3292` at `8ab893bb3`. A read-only audit; no code changed.

- **Subject.** Round 3291's draft on `7978efbbe`, with ADRs 10058, 10059 and 10061 to 10064, which mends review 3290.
- **Result.** [Review 3292](../reviews/3292-the-mended-pictures-read-as-changes-audit.md), `3292-C01` to `C07`: 0 high, 4 medium,
  3 low.
- **C01.** A page composited in DeviceCMYK is run twice into one ledger, and a replaced section of the first run can leave stray
  characters under the picture.
- **C02 to C04.** The text under the picture: a step whose cost is sections times glyphs, a vertical replacement laid as large as its
  run, and a drawn initial joined to its word only where no text comes before it.
- **C05 to C07.** Two reasons in the report that are not so, and embedded files past 64 MiB, which are converted again.
- **Tests on the base.** By reading, 3290-C12's is red there; those of C02 and C09 do not compile there, and are red with their fix
  taken out. C09's wiring is held by the count of drawings in the archive's font test and by nothing in `kept_tests.rs`.
- **Question.** None.
- **Not covered.** What the review lists as not read, 3290-C05 and C06, which round 3282 has, and ISO 19005's own text, which the tree
  does not hold.
- Four fix groups; no two share a source file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
