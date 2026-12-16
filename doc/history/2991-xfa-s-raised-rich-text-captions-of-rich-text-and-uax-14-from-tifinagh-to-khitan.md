# 2991 — XFA's raised rich text, captions of rich text, and UAX #14 from Tifinagh to Khitan

2026-12-16, `pdf-viewer-lane7`, branch `round-2991` on `main` `978b6ecb9`. ADRs 8133 to 8135;
ADRs 8136 to 8140 and Q2492 are unused.

- **Raised and lowered rich text** (page 1199, ADR 8133): a run is "raised for a positive
  measurement or lowered for a negative measurement in relation to the calculated baseline for
  the surrounding line of text", its size unchanged. Each span and segment carries its rise; the
  run's `TextRun::baseline` is the line's less it, and the line reaches as far as each run's
  shifted ascent and descent (page 1191's "tallest object"). `sub` and `sup` (pages 1204–1205)
  ride on the same field. The decline "raises or lowers rich text" is gone. Test: Example 27.17's
  shape and a `sup`, each baseline and the line's height derived by hand.
- **Captions of rich text** (pages 643, 708, ADR 8134): an `exData` of `text/html` in a caption is
  read and measured over the caption's own `font` and `para`, and set in the caption's region by
  the rich block. Declined by name: an inline caption of rich text, and a caption holding an image,
  a figure or an unlisted element. Test: a left caption in its reserve, a top caption of 20
  points, and the two declines.
- **The look.** Page one of `xfa_issue13584` and `xfa_bug1718741` was generated and rendered by a
  throwaway example, deleted before the gates. On the first, the footnote marks "1", "2" and
  "OBSERVATIONS\*" stand raised, and the check-box captions sit beside their boxes. The second is
  now generated whole, its captions in their reserves.
- **UAX #14** (page 56, ADR 8135): `text::classes` grows to 146 blocks with Tifinagh, Vai, Bamum and
  its Supplement, the three Tangut blocks, Khitan Small Script, Ideographic Symbols and
  Punctuation, Osmanya, Pahawh Hmong, Miao, Nyiakeng Puachue Hmong, Wancho and Adlam: 1 195 ranges,
  8 983 new code points, all in classes already read. The check covers 193 105 code points with 0
  disagreements and named a planted U+16FE4 as `GL`. The unread example is now Glagolitic.
- **Census**, against round 2986's final census: the corpus loses its 18 caption declines, and the
  linked set its 272 caption and 31 raise declines. `xfa_bug1718741` is now generated. Nothing new
  is declined. `xfa_issue13584` stays `producer`, held back by a bounded flow that overflows (page
  280) and an `exData` that is not `text/html` (page 708).
- Left: the ✃ on `xfa_issue13597` is a font gap (no Zapf Dingbats face), not layout.
- Ledger: no ISO 32000-2 clause touched, no row moved. Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its 32 reverse dependencies; fuzz; pdf-model's walks; the
census), one run on the final source, the stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (9697 of 9697; audit-diff: 0 failed, 0 expected), doc 0, conf 100, fuzz 0, corpus 0,
raster_golden 0, drawn_while_read 0, audit_diff 0, census 126 (its script lacked the execute bit).
conf's one failure was this paragraph's placeholder. The census was rerun alone on the same stamp:
census 0, equal to the census above. This paragraph written, conformance rerun: conf 0.
