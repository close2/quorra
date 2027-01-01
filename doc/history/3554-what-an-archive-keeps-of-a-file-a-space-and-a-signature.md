# 3554 — What an archive keeps of a file, a space and a signature

2027-01-01, `pdf-viewer-lane5`, `round-3554` on `4f8135757`. ADRs 11649 to 11653.

- **A colour space that names no stream** (ADR 11649). `[/ICCBased 9 0 R]` with no object 9 stopped the conversion. It is written as the device
  family the window draws it in, where every use in the document asks for the same one; where two uses differ, the page is kept as its picture or the
  conversion is refused, as the profile says.
- **3171-C01** (ADR 11650). A space over the output intent's own profile is not written `DeviceCMYK` on a page whose `DefaultCMYK` is another profile.
- **3248-M04, inside the archive** (ADR 11651). `attached-pdf = "convert"`: an attached PDF is converted by the same converter and stays a file
  with its name, in `as-shown`, `at-least-a-scan`, `state-every-loss` and `no-data-loss`. One that cannot be converted goes to the row's next step.
- **3168-R10** (ADR 11652). A tab in an attached text asks no typeface for a glyph, and a form feed begins a page.
- **3168-R11**. A statement first composed after the appended pages had been laid out again is in the report and is counted.
- **3248-M03, as far as the document holds it** (ADR 11653). A removed signature's issuer, the days its certificate runs and its embedded timestamp are
  kept as stated and not verified, in the report, on the statement page and in the history.
- **3213-E16, E17, E18**. Tests that asked for a decision now ask the written file for the marks, the annotations and the resources they say are
  kept. No fault of the converter was found by them.
- **Seen, not mended.** The validator's exemption for named resources nothing uses takes an indirect `/DefaultRGB` for one of them, though `rg` paints through
  it (§8.6.5.6). A file whose `DefaultRGB` names no stream therefore passes the check (`crates/pdf-archive/src/reach.rs`).

**Gates.** fmt, clippy with warnings as errors over `pdf-archive`, `pdf-archive-convert`, `quorra-transform` and `pdf-transform`, rustdoc of the first
two and the Windows lint exit 0. Tests: 2642 passed over the first two, 1008 passed over the other two, the second after one run in which the confined worker
was older than the tree. veraPDF passes the 20 files the new and the folder tests write (16 at 2b, 1 at 2u, 2 at 4, 1 at 4f) and 26 written from the command line.
The converter's corpus walk exits 0, 8 of 8 in 504 s: every conforming document still conforms, and of 1053 failing ones 9 are refused by name.
Conformance: 611 of 613. One of the two was this paragraph, and `records` passes with it. The other is the teaching stamps of
`how-a-page-lands-on-the-screen.md`, `how-a-form-field-is-filled.md` and `how-a-signature-is-verified.md`, stale on the base: no file they name was
changed here. `how-a-document-becomes-pdfa.md` was read whole, corrected in Stages 3 and 5, and stamped. No clock was run.
