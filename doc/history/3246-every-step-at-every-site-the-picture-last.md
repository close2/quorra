# 3246 — Every step at every site, the picture last

2026-12-23, `pdf-viewer-lane5`, `round-3246` off `5056fd4a0`. ADRs 9869 to 9874; Q2747, Q2748. Findings 3239-M02, M03, M06, M11,
3240-S02 (its half on annotations), 3245-C03 to C06, 3247-C05, C06, 3262-C01 to C06.

- **An answer belongs to its site (M03).** A loss is admitted where the failing row's own answer admits it. An older profile is told, once and
  in every face, which site to name and the line to add (ADR 9869).
- **The picture is the last step (M02).** `picture:page` is a step any row a page can answer may end in, asked where every step before it
  failed, in the decisions or in the written file (ADR 9870). It is passed over at 2u and 2a.
- **A forbidden annotation's marks (M06, S02).** Page, then picture, then the drop. ADR 9871 lists every way the first two fail. Level A
  keeps the refusal (A1011). Q2748 asks whether `as-shown` may give up a page's text for a mark.
- **Flags (C03, C04).** What the window draws at rest stays, whatever `Print` says; `state-every-loss` answers by shape (ADR 9872).
- **Said as it is (C05, C06, 3247-C05, C06).** A named press is stated (ADR 9873). A walk that stopped is no answer of "none", and a font
  that leaves with its photographed page is no loss (ADR 9874).
- **What proving the draft found.** The picture was decided and never drawn; a row answered by the picture kept its annotation; a page
  with only annotations took no picture; a cut walk was read as absence; a departure's file was made twice. Each has its test.
- **Red first.** Four rounds of the suite on source with one part of the fix undone each: 36, 97, 14 and 20 failures. Three tests stayed
  green in all four: a stop beside the font row's picture (the base had a test asserting the opposite, so it is red there), the inline
  LZW image and the movie written in the array, which guard what already held.
- **Expectations changed.** Malformed `/F` and 258 are read as the window reads them; the `CMap` chain, the overprint mode and
  the transfer function are pictured at 2b and 4; 2u takes marks as an artifact (A1023); a `Sound` with no appearance has the icon the
  window draws, so the case with no marks is a movie's poster. Each is the owner's rule that the output shows the screen, or that answer.
- **Against the base.** 4485 documents, eight profiles, 2b and 4: no conversion is lost and 111 are gained, `at-least-a-scan` 99 by the
  picture at the failing row, `as-shown` 5 and `state-every-loss` 7. At 2a and 4f `state-every-loss` gains 8 and none is lost.
  The sweep found one document losing ten more pages of text than before; a row another's picture answers now gives its own back.
  Its test failed before that. veraPDF passes 17 gained files, one for each row and profile at 2b.
- **The audit of these changes (3262).** All six held, each with a test red on the source before. A row given a picture on no page pictured
  every page a walk passed (C01). A picture for an annotation's marks was not asked at that annotation's site what it may take (C02, with a
  structure tree that is an object of its own). Marks blended in four components lost their picture to another row's (C03). A needless one
  stayed where marks were drawn (C04) and where two rows failed for one font (C05). A page's list was read again for each annotation
  that left it, 8000000 entries for 4000 (C06).
  Swept again over the 1921 conversions that can meet these: `GhentPDFOutputSuite50_ReadMes.pdf` is gained at 2b and 4 by C03, and three refusals say
  why no picture was taken. A first fix of C05 cost 435321.pdf ten pages of text; the row on the most pages is asked first now.
- **Cost.** A document that needs no picture decides once: 0.4915 G and 1.678 G instructions on 500 and 2000 pages, with and without
  the step; one that needs it 0.643 G and 2.199 G.
- **Left.** Marks at 2a through the source's structure tree. `state-every-loss` where its statement page cannot be written. A
  picture asked by the output's own check has no document that shows it end to end. One ink with two definitions (S02).

**Gates.** On the final source: fmt, clippy, bins, the Windows lint, rustdoc and fuzz exit 0; nextest 0 over 16 crates (5394 passed). Conformance
exits 100: 590 of 591, the one being stages of five other teaching walks stale before this round, none on a file it changed. The three walks (`archive_corpus`, both `pdf_ua_claim`) exit 0; no floor or baseline moved.
