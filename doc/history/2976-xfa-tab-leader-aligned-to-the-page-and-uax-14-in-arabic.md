# 2976 — XFA's tab leader aligned to the page, and UAX #14 in Arabic, Syriac and Thaana

2026-12-16, `pdf-viewer-lane7`, branch `round-2976` on `main` `9e170352b`. ADRs 8013 and 8014;
ADRs 8015 to 8020 and Q2477 are unused.

- **The page-aligned leader** (XFA 3.3 page 65, ADR 8013): "aligned as though it started at the
  right edge of the page". Each `Leader` says its own `to_page`, and `Para::leader_to_page` is gone.
  A page-aligned leader of any pattern is one run across its room, carrying a crate-private
  `PageLeader`. `page_aligned::align` runs after `paginate`, when every node is on its page. It lays
  a text leader's whole cycles on a grid anchored at the page area's right edge, through the
  `tabs::repetitions` the margin grid shares. A rule keeps its run, and `LeaderRule::from_margin`
  becomes `from_grid` (negative from the page's edge), which `pdf_model::xfa::generated` counts
  from. Rotated content keeps the margin's grid and is declined by name. Rich text's page note is no
  longer declined by the layout; a field's appearance still notes it. Tests: Example 2.17 with
  `page` (dots at 7, not 5), two margins lining up, padded `use-content`, a rule, rich text,
  rotation, and the host's dashes. Each test was seen to fail with the origin forced to the margin.
- **UAX #14 in Arabic** (page 56, ADR 8014): `text::classes` grows by the same script outside the
  tree to 110 blocks. The 11 new ones are Arabic and its Supplement, Extended-A, -B and -C,
  Presentation Forms-A and -B, and Mathematical Alphabetic Symbols; Syriac and its Supplement; and
  Thaana. That is 1 033 class ranges, checked against `LineBreak.txt`, `EastAsianWidth.txt` and
  `emoji-data.txt` 18.0.0: 181 992 code points, 0 disagreements. The check was calibrated by
  planting a wrong class, which it named. No new class and no new rule. The tests are Arabic
  examples of `LB9`, `LB13`, `LB14`, `LB18`, `LB25` and `LB28`. The tests' unread example moves to
  Armenian.
- **Census** (before on `main`, after on this branch): one document moved. `xfa_issue13597`
  (Form 941) states `leader (dots page 12pt)` in 22 rich-text stops, each declined before under
  rich text's generic property message. All 22 are now placed, and no other decision changed. Its
  page was drawn by a probe outside the tree and looked at: the dots line up down the column.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz, since public types
changed; pdf-model's walks; the census), one run on the final source: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (9654 of 9654; audit-diff: 0 failed, 0 expected), doc 0, conf 100,
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0, census 0 (equal to the after
census); stamps equal. conf's one failure was this paragraph's placeholder; written, conf rerun:
conf 0.
