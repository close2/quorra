# 3384 — Damaged profiles and fonts are read by somebody else

2026-12-26, `pdf-viewer-audit3384`, `round-3384` at `bde74c35b`. A read-only audit; no code changed.

- **Subject.** Round 3376's commit: what is said of a damaged colour space, which profiles are refused, and the walk that finds a damaged
  charstring (ADRs 10418 to 10425).
- **Result.** [Review 3384](../reviews/3384-damaged-profiles-and-fonts-audit.md): 0 high, 5 medium, 4 low.
- **C01.** The ledger names a test that does not exist.
- **C02 and C03.** A repaired space is read again at each `cs`; a document past 64 MiB of profiles reads the later ones at each use.
- **C04, C06, C07.** What the page says: an intent's damaged profile not at all, a grey where nothing was drawn, silence after a group.
- **C05.** A refused `DeviceN` at full ink is white.
- **C08.** One narrow file the converter took and now refuses.
- **C09.** What no test holds.
- **Held.** No sound profile is refused and no sound charstring is called damaged, as far as was read. The quotations of ISO 32000-2 are exact.
- **Gating.** Not as it stands: C01 and C02 first, with round 3376's `repairs-mapping.patch`. The cost of the walk is to be measured.
- **Question.** None to the owner.
- **Not covered.** The ICC and Adobe texts, which `doc/md/` does not hold; the rest of the converter; the overprint callers; the fuzz targets.
- **Fix groups.** Four, no two sharing a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate to judge. No gate ran (0 of 0).
