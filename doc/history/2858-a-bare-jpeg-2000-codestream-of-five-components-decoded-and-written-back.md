# 2858 — A bare JPEG 2000 codestream of five components decoded and written back

2026-12-12, `pdf-viewer-lane7`, branch `round-2858` (2be47df60). A2308's second half (ADRs 7069, 7070).

- **The decode (a wrapper, no patch).** `pdf-sandbox`'s `jpx_under` hands a bare codestream whose
  `Csiz` is five or more to the decoder inside a JP2 signature, file type and header box: I.5.3.1's
  `ihdr` (`NC` = `Csiz`, `C` 7, `UnkC` 1, `BPC` from `Ssiz` or 255 with a `bpcc` box) and no colour
  box. The pinned `hayro-jpeg2000` then reports `Unknown { num_channels }` with no opacity, and
  `pdf-model` sets the count against `/ColorSpace`, which §7.4.9 gives precedence (quoted verbatim
  beside the code, with Table 87's entry). No patch, no Q. One to four components keep the decoder's
  guess (two is already resolved in `pdf-model`; ADR 7069 §3): five and more only, on purpose.
- **The viewer draws it.** `images_suite`'s `jpx_channels::five_channels_under_a_declared_device_n_space_are_all_colour`:
  `pdf_jpx_write::codestream`'s five 8-bit planes (200, 100, 30, 60, 150) under `/DeviceN [/A … /E]
  /DeviceRGB { add add 3 div }`, drawn through the confined worker as (200, 100, 80) ± 1. `pdf-model`
  gains `pdf-jpx-write` as a dev-dependency (the writer has no dependencies, so no cycle).
- **The write-back.** `a_deep_five_component_raw_codestream_the_decoder_cannot_read_is_refused` became
  `a_deep_five_component_raw_codestream_is_written_back_raw`: 17/24/20/32/19 bits, the third signed,
  cleared, a raw codestream again stating each depth and sign, `/DeviceN` carried, one departure
  naming "5 colour components", region zero and every other integer as it was.
- **The message.** `jpx_whole` uses the budget's sentence (with `--image-samples`) only where `SIZ`'s
  area × `Csiz` is past the budget (`past_the_sample_budget`); otherwise "the decoder said …". New test
  `a_jpx_image_the_decoder_refuses_within_the_budget_is_refused_in_the_decoders_words` (COD's
  transformation byte set to 7: "failed to parse COD marker", and no flag).
- **§12.5.6.23 stays `departed`** (Q2357 open). Note and tests current: the five-component refusal is
  gone; an irreversible component past 24 bits, a 38-bit 0 and the two-input shading remain.

Re-read and stamped `how-text-is-selected-and-copied.md#Stage 1` (nothing changed). No owner audit
file edited; manifest unchanged. Ledger: §12.5.6.23 departed → departed.

**Gates.** `final.sh` over `pdf-sandbox`, `pdf-model`, `pdf-transform` and every reverse dependency
(38 crates), with fuzz, the Windows lint, `jpeg2000`, audit-diff and the three drawing gates; one run,
stamps equal: fmt, clippy, bins, windows, doc, jpeg2000, fuzz, corpus, raster_golden, drawn_while_read
0; nextest 100 (9549 passed, 91 skipped, 1 failed: `viewer-gtk`'s
`a_link_clicked_through_the_worker_is_followed_as_in_process`, a hover read `Nothing` before the
worker answered; alone it passed three runs of three); audit-diff 0 (failed 1, expected 0: that
test); conf 100 on the placeholder, then twice on the record's length; on the final record: exit 0.

**Left, in order.** (1) Q2357; nothing of ADR 7053 §3. Trap: read what a decoder does with a
*missing* box before patching it — no box can be the way in.
