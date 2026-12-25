# 3305 — A page's picture and a named colour space are kept while they stand

2026-12-25, `pdf-viewer-lane5`, `round-3305` at `2297c125a`. Builds 3303-P02, P14 and P06 of
[review 3303](../reviews/3303-performance-evaluated.md). ADRs 10122 and 10123.

- **P02, confirmed and built.** A pointer move over two still pages copied 4 199 664 bytes in `quorra-gtk` and
  4 297 216 in `quorra-qt`; it copies none now. A page's pixels state a serial (`viewer_core::PagePixels`), and a
  window keeps the picture it made of them until the serial is another.
- **P02's second half, declined.** A premultiplied image in Qt gives the same picture and saves nothing for a page at
  its own size. ADR 10122 has the times.
- **P14, built.** The C interface's window reads no pixel of a page whose serial it has digested.
- **The other hosts.** The C# window already copied only what the library calls new, and needed no change.
- **P06, built.** 4 000 marks that each name their colour space cost 308 512 thousand instructions to interpret and
  cost 34 115 now. `named_space_kinstructions` in `doc/checks/turn-path.toml` is new and holds it. No other band moved.
- **The windows were looked at.** Both toolkit windows, before and after, gave the same screen to the pixel at each of
  thirteen steps: page turns, scrolls and a resize.
- **What still copies.** Posters, a clip's picture and its controller bar are made anew at each refresh.
- **The toolkit launch has no counted rows**: `doc/checks/toolkit-launch.toml` holds clocks only, and none was taken.
- **Seen in passing.** `cargo doc --document-private-items` over `conformance`'s own binaries stopped with thirty-two
  `rustdoc` processes asleep, and was ended after ten minutes. This round's documentation stage leaves that package out.
- **A launch row stands at its ceiling, and this round's share is noise.** `opt_demo.pdf`'s `open_kinstructions` read
  313.037 to 313.067 in four runs against 306 to 313. Counted side by side, the base's open executes 313 089 and
  313 114 instructions and this tree's 313 150 twice; the 61 are one string scan of a library's, and no function of
  this program differs. The band did not move.
- **Question.** None. Q2808 is unused.

**Gates.** One run of the whole chain. Exit 0: fmt, clippy, bins, the Windows lint, the `engine` tests, doc, fuzz,
`turn_path` with every row inside, `raster_golden` (974 held, 0 moved), `drawn_while_read` and `corpus`. Exit 100:
nextest, 13 806 of 13 807, where this round's texture test read the wrong byte; the test is mended, and its module,
fmt and clippy over `viewer-gtk` ran again after it with exit 0. Exit 100: conformance, 599 of 602. Two of the three
are the base's: `evidence` for review 3303 (`313147e75`) and `repair_census` for `appearance.rs` (`97e12811d`). The third is the teaching
stamps, where each stage this round's files made stale was stale by the base's too. Exit 101: `launch_path`, for the
one row above and four times. The `records` test ran alone after this paragraph, exit 0. No clock was taken.
