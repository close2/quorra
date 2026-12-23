# 3214 — A font is asked the clause's next step

2026-12-23, `pdf-viewer-lane4`, `round-3214`. A draft of review 3203's fourteen findings, 3202-L05 and 3242-C01, written
without a build, was merged onto train P, compiled, corrected and shown red without each fix. ADRs 9709 to 9714 and 9716.

- **Fonts.** 3203-F02 an empty `cmap` slot sends the name to `post` (9709); F05 a CID past the last glyph is CID 0 (9710);
  F03 a literal Type 1 encoding array (9711); F07 coverage by font, not by name (9712); F06 `/ToUnicode` by bisection
  (9714); F08, F10, F11, F13 and F14 without an ADR.
- **Replaced text.** F01, F09 and 3242-C01 (9713). §14.9.4 replaces, so an inner `/Alt` is not spoken, and an element whose
  text went with the section speaks through its next item. A form's section lies in the item its page has open.
- **Reals.** 3202-L05 (9716): every entry that decides what a page shows; the queue names the rest.
- **The draft was wrong in four places.** F02 also passed an empty slot on to this reader's own readings, and code 1 of
  Liberation Sans drew `fi`; three converter tests caught it. F05 silenced the embedding rule on a CID past the program.
  F01's clamp read the whole page at each section. Its F04 is dropped: ADR 9764 had fixed it.
- **Verdicts.** Only F05 changes one: a code past the program is now also a `.notdef` reference (ISO 19005-2 section
  6.2.11.8, ISO 19005-4 section 6.2.10.9, ISO 14289-1 section 7.21.8), in a file the embedding rule failed already.
- **Held out.** F12 draws every style of Times New Roman and Courier New from the carried face. It moves two lines of
  `raster_golden`, `issue12706` page 1 and `issue6127` page 1, so its patch is in Q2715. Nothing else moves a line.
- **Launch path.** The rows F07 touches stay in band. `xfa_filled_imm1344e`, base then this tree: open 169.6 to 169.8 thousand
  instructions, first frame 3213 to 3234, live heap 12.78 to 12.77 MiB. Every other document's instructions stay within 0.7 %.
- **Tests changed.** Four that held a real to be no integer now ask a fraction (`filters`, `ccitt_bound`, two of `metrics`).
- **Teaching.** 21 stages re-read and stamped. The stages still stale rest on files this round did not touch.

**Gates.** The `final.sh` stages over `pdf-font`, `pdf-model` and every reverse dependency (37 packages), on the source with F12
out, in parts because one job outlived its two hours: fmt 0, clippy 0, bins 0, Windows lint 0, engine 0, rustdoc 0, fuzz 0,
`corpus` 0, `raster_golden` 0 (974 held), `drawn_while_read` 0, `turn_path` 0. nextest 100: 13040 of 13041, the one
`viewer-gtk`'s `page_one_s_marks_are_drawn_on_the_graphics_device`, which waits two minutes for a window. It failed alone too, both
times while another program held the graphics device, and passed in 2 s with the device free. Conformance without `records` 100:
590 of 591, the teaching stamps, red on the base. `launch_path` 101, then 0 on the same source: `peak_anon_mib` of
`xfa_filled_imm1344e` read 3.133 against a band ending at 3.000, then 2.945; an earlier run of this round read 2.406 and the base
2.480, with the live heap within 0.3 MiB in all. The band was not touched. Then `records` alone: exit 0.
