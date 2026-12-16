# 2996 — XFA's flow past a bounded height, `exData` of plain text or none, inline captions of rich text

2026-12-16, `pdf-viewer-lane7`, branch `round-2996` on `main` `0a7f21a84`. ADRs 8173 to 8175;
ADRs 8176 to 8180 and Q2497 are unused.

- **A flow past a bounded height** (pages 54, 280–281, 290–292, ADR 8173): page 290 lets an object
  too tall for its region be placed "allowing it to extend past the limits of the region", and page
  54 forbids clipping a printed field's content, so what a fixed-height container flows past its
  extent is placed below it, unclipped, and no longer declined; pagination still cuts it where the
  container's own container splits. On `xfa_issue13584` it is a circle 8.2 mm tall in a 7.261 mm
  cell. Test: two blocks in a one-inch `tb` subform, its extent kept, the second an inch down.
- **`exData` content types** (pages 182, 708, ADR 8174): `text/plain` is "\[u]nadorned text", the
  field's plain default; an `exData` with no content is page 708's null value and shows nothing.
  Every one of the 49 old declines was an empty `exData` of `text/html`, misnamed. Declined by name:
  another type with content, or `text/html` content that is not markup. Tests: an empty one, a
  `text/plain` one with an escaped `<b>`, and a `text/xml` one declined.
- **Inline captions of rich text** (pages 643–644, ADR 8175): placed as a plain inline caption is,
  its earlier lines above and its last on the content's first baseline. `rich::Block::last_line`
  and `set_lines` give the lead, the width and the last line's own baseline. Test: a caption of two
  paragraphs with a bold letter, each run's place derived by hand. No document in either census
  holds one.
- **The look.** Page one of `xfa_issue13584`, `xfa_bug1718053` and `xfa_issue14144` was generated
  and rendered by a throwaway example, deleted before the gates. `xfa_issue13584`'s page is pixel for
  pixel the page before this round; the overflowing cell lies past page one.
- **Census**, against this round's own census on `main`: the linked set loses its 49 `exData`
  declines and its 3 bounded-flow declines; nothing new is declined. `xfa_issue13584` is now
  `generated` (2 438 commands).
- Left: a caption holding an image or a figure; Glagolitic; the ✃ on `xfa_issue13597` (a font gap).
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source, the stamps equal: fmt 0, clippy 101, bins 0, Windows lint 0,
nextest 0 (9701 of 9701; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0,
raster_golden 0, drawn_while_read 0, audit_diff 0, census 0. clippy's 101 was the shared sccache
server resetting its connection while `anstyle` compiled; clippy rerun alone on the same source:
clippy 0. conf's one failure was this paragraph's placeholder. This paragraph written,
conformance rerun: conf 0 (559 of 559).
