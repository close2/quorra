# 3282 — The window's font first, and the unknown character said

2026-12-24, `pdf-viewer-lane5`, `round-3282` off land-V. ADRs 10018 to 10023, answers A2746 and A2750, findings 3290-C05,
3290-C06 and 3279-L03, question Q2783.

- **Every profile embeds first the face the window drew** (ADR 10018, superseding 2774). The shipped face goes in only where the licence or
  the form bars the other, and the report names the font and which of the two it was. A font without a descriptor takes the machine's face
  too (ADR 10019). Each profile file states the cost beside the problem: two machines may write two archives, and `--font` names one face
  for both. `archive_corpus` takes the machine's faces away before it converts, so it judges alike everywhere.
- **A shown code the file names no character for reads as U+FFFD** (ADR 10021), at the loss `unknown-character`. `at-least-a-scan`,
  `as-shown` and `state-every-loss` accept it; the other four promise the text and stop, naming 2b. An embedded program's own Unicode
  `cmap` is read first. A composite font gets its map too.
- **A page lacks a character only where a shown code has none** (ADR 10020): not for a code in a layer that is off, not under an
  `/ActualText`, and not because a report about a font was made.
- **An envelope for a file nobody can open** (ADR 10022): `[profile] unopenable-source`, at 4f alone, taken by no shipped profile. The
  document still needs a person and the exit status is 5. A document whose page tree holds no page, which became an archive of no page,
  is refused.
- **Found by a test.** The three rows about characters accepted the loss, and a page pictured for another row's fault was still refused over
  it at 2u: the loss belongs to those rows whichever site needs it, and is asked of them now.
- **A TrueType glyph that cannot be read is said not to be drawn** (3279-L03, ADR 10023): a `glyf` description that names itself, or ends
  early, was called blank, and the page was archived without a word. The report now names the glyph and why it was not read.
- **The sweep.** Every held document, base against end, on one machine with its faces: the three profiles that take a picture at the five targets
  2b, 2u, 4, 2a and 4f, four more at 2u alone, `derive-attachments` not at all. 872 conversions are new. `at-least-a-scan` at 2u: 389 of 4485
  were refused and 116 are, one more than at 2b (`issue15053.pdf`). `state-every-loss` 253 and `as-shown` 212 at 2u, 24 each of the three at 2a,
  two more in `state-every-loss`; the four that promise the text 60 at 2u, by the program's own `cmap`. **One is lost, and rightly**:
  `recursiveCompositGlyf.pdf` under `no-data-loss` at 2u was written without a glyph and without a word, and is refused by the loss
  `unreadable-program` now. veraPDF passes 512 of the 523 outputs read. Ten fail at 2u, over seven documents whose archive at 2b has the same fault on the
  base, and one at 4f, for an embedded file's missing `/Subtype`.
- **Found by sweeping.** `219789.pdf` takes 8 minutes of processor time at 2u for 21 pictures. A profile of the walk shows drawing
  and deflating; that a picture is drawn again at each decision, 3290-C02, is the likely cause and was not proved here.
- **Left.** 3279-L01: a required predefined encoding on a non-symbolic TrueType font names characters nobody stated. It needs a loss of its
  own and a decision at each profile, so it is a round's work and not a hunk of this one. Q2750's ways 1 and 2 were not asked for here.

**Gates.** On the final source: fmt, clippy, the workers' build, the Windows lint, rustdoc and fuzz exit 0. nextest over 33 crates: 11 788
of 11 789 passed, and the engine feature had one test red; both read as wall-clock bounds missed on a loaded machine (`a_c_program_drives_a_window_…`,
and a script's 100 ms), and each passed when run again alone. Conformance: 597 passed and one red, teaching stages that other rounds' files
made stale; Stages 4 and 5 of `how-a-document-becomes-pdfa.md` are read and stamped here. Seven walks exit 0: `archive_corpus` over both
corpora, the validator's, both `pdf_ua_claim`, the model corpus, `drawn_while_read` and `raster_golden`, which was red first at one line:
`recursiveCompositGlyf.pdf` reports its glyph now and draws the same pixels, and its entry is regenerated. The counted rows of `launch_path`
were not run.
