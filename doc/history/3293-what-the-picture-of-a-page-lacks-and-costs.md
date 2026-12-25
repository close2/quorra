# 3293 — What the picture of a page lacks and costs

2026-12-24, `pdf-viewer-lane3`, `round-3293` off `d9c4ea820`: round 3291's draft (`8ab893bb3`), built here for the first time whole, and
review 3292's seven findings mended over it. ADRs 10058, 10059 and 10061 to 10064 are the draft's, 10066 to 10070 this round's.

- **C01, C05: what a page says of its text belongs to one run of it, and says why a mark is missing** (ADR 10066). A page whose group is
  `DeviceCMYK` is run twice, and the first run's replaced sections laid stray characters. Text of an image this reader cannot draw is laid
  where the image would be; text with no place is counted and named as that, and not as clipped away.
- **C02: a replaced section looks its glyphs up** (ADR 10068). 3000 of them took 4.5 million looks and take 6000.
- **C03, C04: vertical runs and drawn initials** (ADR 10069). A replacement down a column is one em wide. An initial in mid page stands on the
  line of its word.
- **C06: the state in the picture of a check box without `/AS`** is the one the page draws, by the interpreter's own rule (`shown_state`, ADR
  10063 point 3).
- **C07: an embedded file too large to keep comes to the same end each time** (ADR 10070, which corrects ADR 10062).
- **The clip's own path decides what it leaves of a text**, not its rectangle, in at most 33 million steps a page (ADR 10067).
- **Shown red with the fix taken out**: 3291's C02, C09 and C12, and the seven above. `kept_tests.rs` had stayed green without C09's fix, and
  so had the bound on drawings in `tests/archive/redrawn.rs`; both now go red.
- **Measured** (ADRs 10059 and 10070). 600 generated pages of dense line drawing: 2 decisions, 3000 drawings, 32 minutes on a loaded
  machine, 167 dots to the inch. The held document with the most embedded PDFs has five and takes 38 seconds.
- **The sweep.** All 4485 held documents under all eight profiles at 2b, 2u, 4 and 4f, and at 2a and 4e the 124 a picture is taken of; each
  one refused was converted on the base too. No conversion is lost. `picture-incomplete` is named for 18 documents, all in profiles that
  take it, so no profile refuses a document for it. No held picture lacks a single glyph of a font that is drawn: 12 lack all text of a font this reader
  cannot load, three a form and one an inline image whose filter it cannot run, two a content stream it cannot decode. Three were compared by eye with
  another reader's drawing (`027613.pdf` page 33, `189478.pdf` page 12, veraPDF's `6-2-11-3-3-t02-fail-a`): each lacks what its report names,
  and the last is a blank page for it.
- **Found by the counted rows.** The draft asked every shown string whether there is a ledger, inside the asking: page 101 of ISO 32000-2, drawn for
  a window, took 19 214 thousand instructions, and `turn_path` allows 19 167. The question now stands before the call, and the page takes
  19 045. No line of the check moved.
- **Left.** Dense pages go down in resolution step by step, up to eight drawings each; a photograph stored as JPEG (ADR 9979) would spare it.

**Gates.** On the final source, one chain: fmt, clippy, the workers' build, the Windows lint, nextest (11 844 passed over 33 crates), the engine feature,
rustdoc and fuzz exit 0. Conformance: 597 passed and one red, 14 teaching stages stale by files this round did not touch; the 13 its own files made stale
were read whole and stamped. The counted rows of `turn_path` and `launch_path` are in band, exit 0. Seven walks exit 0: `raster_golden` with no line moved,
`drawn_while_read`, the model corpus, `archive_corpus` over both corpora, the validator's and both `pdf_ua_claim`. After the chain one number in a comment of
`text/show.rs` was corrected, and fmt, clippy of `pdf-model` and conformance were run again. A first chain was red at `turn_path`, exit 101, as told above.
