# 3240 — The profile that keeps at least what a scan would

2026-12-23, `pdf-viewer-lane5`, `round-3240` at `7a3534cb2`. ADRs 9845 to 9852. Findings 3239-M01, M04, M05, M07, M19, M24 and A2683.

- **Definition and name (M04).** `doc/profiles/README.md` holds the owner's definition. `as-if-printed` is `at-least-a-scan`; the old
  name is resolved wherever a name is read (ADR 9845).
- **The answers (M01, M05, M07, M19, M24).** The lowest bar takes what no window draws, keeps an annotation the window showed, and
  assumes no press; three other profiles take mitigations that existed unnamed; a key nothing reads is not stated (ADRs 9846 to 9850).
- **`hidden-on-screen` (A2683).** Printed and kept off the screen is a flag shape of its own, shown and named (ADR 9848).
- **The differences.** A test lists every one between `as-shown` and `at-least-a-scan` with its reason (ADR 9851).
- **What the six doubts found in the draft.** A popup lost its parent. A shape answered `discard` was ignored beside a site that keeps
  or stops. A history taking no entry refused the file; it costs the annotation now. A crop box past the limit was replaced by
  the media box; it is written as the window has it (ADR 9852). The overprint mode's loss beside a `/DefaultCMYK` was on no page.
- **What the walk over documents found.** A check box with no appearance lost the border and background the window draws, under each
  profile that grants the loss, and the draft had carried that to a fourth. Its states now draw the box, and a loss the row
  itself does not grant is stated under the row that took it (ADR 9849).
- **Against the base.** 4485 documents, eight profiles, 2b and 4: no conversion is lost and 341 are gained. `no-data-loss` 127,
  `state-every-loss` 152, `as-shown` 46, `at-least-a-scan` 16; the other four move five crop boxes each.
- **Pictures.** The first pages of the 758 moved outputs were drawn beside their sources: 62 outputs of the Ghent files that moved off the press now
  match the window. What differs is the annotation A2683 shows, smoothing given up and stated, and two files whose page group is
  grey, where a `DeviceCMYK` mark is up to 20 levels off.
- **veraPDF.** 749 of those 758 pass; the nine fail a rule their file fails at the base or, for three at `as-shown`, under
  `at-least-a-scan` at the base.
- **Left.** A fresh packet where a history takes no entry. The grey page group. `Hidden` with `ToggleNoView`, which `as-shown`
  refuses. A packet stating one property twice, which our checker passes and veraPDF does not.

**Gates.** On the final source: fmt, clippy, bins, the Windows lint, nextest (5136 passed over 16 crates), rustdoc and fuzz exit 0;
`archive_corpus` and both `pdf_ua_claim` walks exit 0. Conformance exits 100: 575 of 577, the two being teaching stages stale before this
round (Stage 1 of the PDF/A walk is re-read and stamped) and 3239's record and review citing a path outside the tree.
