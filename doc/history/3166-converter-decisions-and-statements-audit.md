# 3166 — The converter's decisions, profiles and statements, audited against ISO 19005

2026-12-21, `pdf-viewer-audit3166`, `round-3166` off `9a33122af` (round 3161). A read-only audit; no code changed.

- **Subject.** `pdf-archive-convert`'s decisions, remedies, configuration, statement page and report, and the
  nine shipped profiles, read against ISO 19005-2, ISO 19005-4 and ISO 32000-2.
- **Result.** [Review 3166](../reviews/3166-converter-decisions-and-statements-audit.md), `3166-A01` to `A14`:
  1 high, 8 medium, 5 low. The high one: a forbidden annotation its producer hid has its marks drawn on the page,
  because the relocation reads no flags and no `/OC`.
- **Also found.** The appended page states losses that did not happen; one row's `discard` overrides another's
  `stop`; as-shown recolours a twice-defined ink; no-data-loss removes hidden annotations with their text; a second
  pass's loss is hidden; the printed report omits thirteen lists; field walks stop at 32 levels in silence.
- **The base.** The audited commit lacks main's round 3135 (ADR 9278), so whether a loss is named in the file's
  history was read from main's copy, and nothing was filed on it.
- **Not covered.** Most of `pdf-archive`'s table rows and the font family; the review lists what was not read.
- **Question.** Q2666: should a conversion that took a loss exit 3, as the other verbs do?
- Five fix groups, the first four with files of their own.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
