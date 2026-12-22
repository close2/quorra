# 3239 — Every conversion problem and its mitigations

2026-12-22, `pdf-viewer-audit3239`, `round-3239` at `cecdfcbed`. Read-only. No ADR, and Q2740 is unused.

- **Subject.** The PDF/A converter, its tables and the nine files of `doc/profiles/`, against the owner's three messages of the day.
- **Result.** `doc/reviews/3239-every-conversion-problem-and-its-mitigations-audit.md` and its `findings.json`: 24 findings, seven high,
  14 medium, three low, in nine fix groups. The catalogue, the plan, the definition's draft and the page for the owner are under
  `~/scratch/agent/r3239/`.
- **The departure.** `as-if-printed` asks what paper would have carried, so it stops at three sites `as-shown` drops (M01), removes
  visible annotations by their Print flag (M05) and moves colours to a press (M07).
- **The last resort.** The picture of a page is granted at one site, answers eighteen rows and overrides a `stop` elsewhere (M02). The
  document as pictures does not exist (M12).
- **The differences.** Eleven between the two profiles, by a script over the parsed files; two are kept.
- **Four stops stay.** No password, no page, no PDF, a dynamic form not laid out.
- **Decided from the owner's words.** The name `at-least-a-scan` with the old one as an alias, the display mitigation in every shipped
  profile, the wider amendment's wording, and Q2691 (yes).
- **Not shown by a run.** That a page tree of zero pages is archived as a file of no page (M15): the code was read and the test named.
- **Read.** The profiles, the decision tables, the photograph and ISO 19005-2 sections 5, 6.1 to 6.3 and 6.7 to 6.11; three sweeps listed
  the refusals, the rows and the paragraphs, and the lines a finding cites were read again. The long documents were read in part.

**Gates.** The round changes no code and its brief allows no build, so nothing could be gated and no finding was shown by a run.
No gate ran (0 of 0).
