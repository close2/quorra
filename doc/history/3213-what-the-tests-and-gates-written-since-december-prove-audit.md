# 3213 — The tests and gates written since December: what each one would notice

2026-12-22, `pdf-viewer-audit3213`, `round-3213` at `4270a794a`. Read-only. No ADR and no owner question (Q2714 unused).

- **Subject.** The test and gate files changed in `b4fb6627c..4270a794a`, each asked whether it would fail if the fix it
  holds were taken out, and what it says when its input is absent.
- **Result.** `doc/reviews/3213-what-the-tests-and-gates-written-since-december-prove-audit.md` and its `findings.json`:
  thirty-five findings, one high, twenty-one medium, thirteen low, in eight fix groups that share no file.
- **The high one.** The window launch gates print "NOT JUDGED" on a busy machine and pass, and the daily clock run does
  not include them (E01).
- **The widest of the medium ones.** `turn_path` can not fail for want of documents, since it writes one itself (E04).
  The reservation census stops at the first test helper of four large readers (E12). The bound ratchet does not read a
  limit written as a shift (E13). Five counters in the font tests stay low when the slow code returns (E14).
- **Read.** The changed test files, by eighteen helper passes, and every hit again with its production code. **Not read
  whole:** the unchanged parts of the largest test files; the review lists them.
- **Tried and dropped.** The structure containment table against ISO/TS 32005's Table 5 (it agrees), the reservation
  sites the census does not see (those read are bounded), the sandbox pipe's framing, and the panels' layers and
  articles (held by the confined window's tests).

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
