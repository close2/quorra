# 3339 — One answer in every order, and characters nobody stated

2026-12-25, `pdf-viewer-lane3`, `round-3339` off `681b5c3f7`. ADRs 10270 to 10274.

- **CI's `miri (pdf-syntax)` ends again** (ADR 10270). One test made four files of 20 000 overlapping objects, which the interpreter could not walk
  inside the job's ceiling. It writes 60 under Miri, and with the bound it judges taken out it fails at 60 as at 20 000.
- **What an object reads as is the file's, whatever was asked first** (ADR 10271). Streams that need each other to be read are now asked for in every
  order: 64 files of three streams, 720 orders each. An answer withheld because the reading allowance was spent is never a silent one. The mending
  itself was already on `main`; both tests fail with it taken out.
- **An encoding this converter writes names no character for the file** (ADR 10272, 3279-L01). A subset numbered from 0x21 whose font states no
  encoding was archived reading as punctuation nobody stated. A `/ToUnicode` map goes beside the encoding written: what the source states of each
  code, and U+FFFD where it states nothing. The other mitigations and their costs stand in the ADR.
- **Content a reader left unread stops the survey short** (ADR 10273, 3279-L02). A content stream past a reader's bound left the survey saying it
  had seen everything, so a row could be called met over marks nobody had looked at.
- **Marks two pages list are kept on both** (ADR 10274, 3278-L01). An annotation listed by two pages was drawn into the picture of one alone.
- **3279-L03 was already mended**, by ADR 10023; its test stands. Both reviews' findings carry their status.
- **Each new test was seen red** with the place it holds put back, but for the one on the answer a spent allowance withheld, of which no red run is kept.

**Gates.** fmt, clippy with every target, bins, the Windows lint, the engine run, rustdoc, fuzz, the release programs, `raster_golden`,
`drawn_while_read`, the corpus walk, `text_extraction`, `pdf-signature`'s two crawl tests, `archive_corpus`, `archive_held_face_corpus`,
`pdf-archive`'s corpus and both `pdf_ua_claim` walks: exit 0. Nextest over the thirty-seven crates exit 100: 13861 passed, 250 failed, each of them a
device test the hang marker refused. `archive_corpus` prints what it printed for round 3328, line for line: no file is newly refused by a survey
that stopped short, and none is newly written. Conformance exit 100 on teaching stamps alone, of stages other rounds' files left stale; `records`
alone exits 0. `accessibility_census` and `selection_census` exit 101, and nothing this round changed is on their path, whose crates differ from the
base in tests and in a survey neither asks for. The first answers `issue15716.pdf`'s page with no structure entry. The second finds four documents whose
whole selection is not the page's text: `issue11144_reduced.pdf`, `issue18823.pdf`, `issue269_2.pdf` and `visibility_expressions.pdf`. Neither was run
on the base. Under Miri the whole of `pdf-syntax`'s library passes, 191 run and 14 declined, in 1580 s of the interpreter's clock; CI's last healthy run
read 1560. Here that was 86 minutes of a loaded machine. Owed for the marker: the 250 device tests, `turn_path` and `launch_path`.
