# 3194 — Six rounds read together, as changes, before they land

2026-12-22, `pdf-viewer-audit3194`, `round-3194` at `3680f3633`. Read-only. No ADR and no owner question (Q2694 unused).

- **Subject.** `b6a9ddc40..3680f3633`: rounds 3181, 3184, 3182, 3180, 3190 and 3191.
- **Result.** `doc/reviews/3194-trains-n-and-o-read-as-changes-audit.md` and its `findings.json`: ten findings, none
  high, five medium, five low, in four fix groups that share no file.
- **The two that come from rounds meeting other code.** The XFA redaction resolves one name in a template read in the
  configured views and in a `form` packet read in all of them (O01), and compares bindings by equality now that a group
  can bind an element holding others (O02).
- **The three other medium ones.** A membership dictionary written directly hides content from its own file's reader
  and not from the archive's (O03). `same_value` remembers pairs of references, which two files can avoid giving (O04).
  The class map descriptions in the redaction's report have no bound (O05).
- **Read.** The source changes of all six commits outside tests, the ADRs, the ledger's changed notes and the changed
  documents. **Not read whole:** the new tests; only those beside a finding.
- **Tried and dropped.** Buttons of a named group in the redaction's kept fields (they are refused by name), a page
  background's order after a trial is taken back, and a prune counted twice where it costs nothing.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown
by a run. No gate ran (0 of 0).
